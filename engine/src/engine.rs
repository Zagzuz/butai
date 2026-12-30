use std::time::Duration;

use butai_protocol::protos::scout::butai_scout_client::ButaiScoutClient;
use common::{
    scraper::{ScrapeResult, ScrapedSchedule},
    venue::Venue,
};
use futures::future::join_all;
use humantime::format_duration;
use scraper::context::ScraperContext;
use tokio::{
    select,
    time::{MissedTickBehavior, interval},
};
use tonic::transport::Channel;
use tracing::{debug, error, info, warn};

use crate::{
    browser::{BrowserHandle, BrowserResult},
    config::{Config, SiteKey},
    consts::VERSION,
    error::Error,
    export::Snapshot,
    fetch::Fetcher,
    opts::{Command, Opts},
    scraper::{ScraperMap, build_scrapers, needs_browser},
    site::ScraperKind,
    utils,
};

// TODO: move to opts
const CONFIG_PATH: &str = "butai.toml";

pub(super) struct Engine;

impl Engine {
    pub(super) async fn start(opts: Opts) -> Result<(), Error> {
        info!("Starting Butai Engine v{VERSION}...");

        info!("Loading configuration...");
        let config: Config = toml::from_slice(
            &tokio::fs::read(CONFIG_PATH)
                .await
                .map_err(Error::ReadConfig)?,
        )
        .map_err(Error::InvalidConfig)?;
        info!("Configuration loaded, {} websites in total", config.sites.len());
        Self::run(opts, config).await
    }

    async fn run(opts: Opts, config: Config) -> Result<(), Error> {
        let fetcher = Fetcher::new(config.sites.values())?;
        let scout = ButaiScoutClient::new(Channel::builder(opts.scout_uri()).connect_lazy());
        let mut browser = if config.sites.values().any(needs_browser) {
            Some(BrowserHandle::new(opts.browser).await?)
        } else {
            None
        };
        let worker = Worker {
            config,
            scrapers: build_scrapers(
                &ScraperContext { scout },
                browser.as_ref().map(BrowserHandle::browser),
            ),
            fetcher,
        };

        let result = if let Some(Command::Export { output }) = opts.command {
            worker
                .export(&output)
                .await
                .map_err(|source| Error::Export {
                    path: output,
                    source,
                })
        } else {
            select! {
                biased;
                _ = utils::shutdown_signal() => info!("Engine got a shutdown signal"),
                _ = Self::analyze(opts.interval, &worker) => error!("Engine analyzer finished unexpectedly"),
                ret = async { browser.as_mut().unwrap().watch().await }, if browser.is_some() => {
                    match ret {
                        Ok(BrowserResult::Cancelled) => {},
                        Ok(BrowserResult::Exhausted) => error!("Browser event stream exhausted!"),
                        Err(err) => error!(?err, "Browser event task failed"),
                    }
                }
            }
            Ok(())
        };
        drop(worker);
        if let Some(handle) = browser {
            handle.cancel().await;
        }
        result
    }

    async fn analyze(scrape_interval: Duration, worker: &Worker) {
        let mut i = interval(scrape_interval);
        i.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            i.tick().await;
            info!("Scraping initiated");

            worker.collect().await;
            info!(
                "Scraping finished, sleeping for {}...",
                format_duration(scrape_interval)
            );
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Disabled,
    Blocked,
    Failed,
    Updated {
        schedule: ScrapedSchedule,
        source_url: url::Url,
    },
}

struct Worker {
    config: Config,
    scrapers: ScraperMap,
    fetcher: Fetcher,
}

impl Worker {
    async fn export(&self, output: &std::path::Path) -> std::io::Result<()> {
        let previous = Snapshot::read(output)?;
        let outcomes = self.collect().await;
        let snapshot = Snapshot::build(outcomes, previous, chrono::Utc::now());
        snapshot.write(output)?;
        info!(path = %output.display(), "Exported schedule");
        Ok(())
    }

    async fn collect(&self) -> Vec<(&Venue, Outcome)> {
        // Keep config order regardless of which host answers first.
        join_all(
            self.config
                .sites
                .iter()
                .map(|(key, venue)| async move { (venue, self.run(key).await) }),
        )
        .await
    }

    async fn run(&self, key: SiteKey) -> Outcome {
        // TODO: Deescalate after 1000 stable scrapes

        let venue = &self.config.sites[key];
        if !venue.allows_fetch() {
            return Outcome::Disabled;
        }
        let url = &venue.schedule_url;
        let Some(scraper) = self.scrapers.get(venue.id.as_str()) else {
            // TODO: Universal scraper fallback
            warn!(%url, "Unsupported website, skipping...");
            return Outcome::Failed;
        };
        // Authorize and fetch once. No fallback can retry a refused page or
        // navigate to a different URL behind the engine's back.
        let document = match self
            .fetcher
            .schedule(venue, scraper.schedule_url(venue))
            .await
        {
            Ok(document) => document,
            Err(reason) => {
                warn!(venue = %venue.id, ?reason, "Skipping schedule");
                return if reason.is_refusal() {
                    Outcome::Blocked
                } else {
                    Outcome::Failed
                };
            }
        };
        let mut hints = self.config.hints.read().await[key];
        let mut kind = if scraper.html_only() {
            ScraperKind::Script
        } else {
            hints.scraper.unwrap_or(ScraperKind::Ghost)
        };

        let outcome = loop {
            debug!(%url, ?kind, ?hints, "Attempting scraping...");
            let scrape_result = scraper.scrape(venue, kind, &document).await;

            match scrape_result {
                ScrapeResult::Ok(data) => {
                    hints.scraper.replace(kind);
                    hints.stable_count = hints.stable_count.saturating_add(1);
                    debug!(%url, ?kind, dates = data.events_by_date.len(), "Scraping succeeded");
                    break Outcome::Updated {
                        schedule: data,
                        source_url: document.url,
                    };
                }
                ScrapeResult::Unsupported => {
                    if scraper.html_only() || !kind.elevate() {
                        warn!(%url, "No scraper implementations found, skipping...");
                        hints.stable_count = 0;
                        // TODO: Universal scraper fallback
                        break Outcome::Failed;
                    }
                }
                ScrapeResult::Error => {
                    error!(%url, ?kind, "Scraper failed");
                    hints.stable_count = 0;
                    if scraper.html_only() || !kind.elevate() {
                        error!(%url, "Every implemented scraper failed, skipping...");
                        // TODO: Universal scraper fallback
                        break Outcome::Failed;
                    }
                }
            }
        };

        self.config.hints.write().await.insert(key, hints);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use tokio::net::TcpListener;

    use super::*;
    use crate::test_http::{check_requests, response, server};

    #[tokio::test]
    async fn one_shot_exports_checked_html_without_a_browser() {
        let fixture = include_str!("../../scraper/tests/fixtures/hanjotei-synthetic.html")
            .replace("2031", "2098")
            .replace("2032", "2099");
        let (site, requests) = server(vec![response(404, ""), response(200, &fixture)]).await;
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        for venue in config.sites.values_mut() {
            venue.fetch_enabled = venue.id == "hanjotei";
            if venue.fetch_enabled {
                venue.schedule_url = site.schedule_url.clone();
                venue.official_url = site.official_url.clone();
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out.json");
        let opts = Opts::parse_from([
            "engine",
            "--chrome-path",
            "nonexistent-chromium",
            "export",
            "--output",
            output.to_str().unwrap(),
        ]);
        Engine::run(opts, config).await.unwrap();
        check_requests(requests, &["/robots.txt", "/shows"]);
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap();
        let venues = json["venues"].as_array().unwrap();
        assert_eq!(venues.len(), 19);
        let active = venues.iter().find(|v| v["id"] == "hanjotei").unwrap();
        assert_eq!(active["lat"], 34.69653);
        assert_eq!(active["lon"], 135.51261);
        assert_eq!(active["coverage"], "partial");
        assert_eq!(active["status"], "fresh");
        assert_eq!(active["last_success_at"], json["generated_at"]);
        assert_eq!(json["events"].as_array().unwrap().len(), 4);
        let first = &json["events"][0];
        assert_eq!(first["date"], "2098-12-31");
        assert_eq!(first["time"], "13:30");
        assert_eq!(first["title"], "年末の会");
        assert_eq!(first["venue_id"], "hanjotei");
        assert_eq!(first["source_url"], site.schedule_url.as_str());
        assert_eq!(first["performers"][0], "星野光");
        assert_eq!(first["program"][0], "星の旅");
    }

    #[tokio::test]
    async fn blocked_schedule_never_reaches_scout_or_mutates_hints() {
        let blocked = check_hanjotei(
            true,
            vec![response(200, "User-agent: *\nDisallow: /shows")],
            &["/robots.txt"],
            42,
        )
        .await;
        assert_eq!(blocked, Outcome::Blocked);
        assert_eq!(check_hanjotei(false, vec![], &[], 42).await, Outcome::Disabled);
    }

    #[tokio::test]
    async fn html_only_ignores_stale_scout_hints_and_never_falls_back() {
        let valid = include_str!("../../scraper/tests/fixtures/hanjotei-synthetic.html");
        let paths = &["/robots.txt", "/shows"];
        let (success, failed) = tokio::join!(
            check_hanjotei(true, vec![response(404, ""), response(200, valid)], paths, 43,),
            check_hanjotei(
                true,
                vec![response(404, ""), response(200, "<h1>error</h1>")],
                paths,
                0,
            ),
        );
        let Outcome::Updated { schedule: data, .. } = success else {
            panic!("expected a schedule")
        };
        assert_eq!(data.events_by_date.len(), 2);
        assert_eq!(failed, Outcome::Failed);
    }

    async fn check_hanjotei(
        enabled: bool,
        replies: Vec<String>,
        paths: &[&str],
        stable_count: u32,
    ) -> Outcome {
        let (site, requests) = server(replies).await;
        let rpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let (key, venue) = config
            .sites
            .iter_mut()
            .find(|(_, v)| v.id == "hanjotei")
            .unwrap();
        venue.official_url = site.official_url;
        venue.schedule_url = site.schedule_url;
        venue.fetch_enabled = enabled;
        config.hints.get_mut()[key].scraper = Some(ScraperKind::Scout);
        config.hints.get_mut()[key].stable_count = 42;
        let scout = ButaiScoutClient::new(
            Channel::from_shared(format!("http://{}", rpc.local_addr().unwrap()))
                .unwrap()
                .connect_lazy(),
        );
        let worker = Worker {
            fetcher: Fetcher::new(config.sites.values()).unwrap(),
            config,
            scrapers: build_scrapers(&ScraperContext { scout }, None),
        };
        let outcome = tokio::select! {
            _ = rpc.accept() => panic!("unexpected Scout fallback"),
            result = worker.run(key) => result,
        };
        check_requests(requests, paths);
        let hints = worker.config.hints.read().await[key];
        assert_eq!(hints.stable_count, stable_count);
        if stable_count == 43 {
            assert!(matches!(hints.scraper, Some(ScraperKind::Script)));
        }
        outcome
    }
}
