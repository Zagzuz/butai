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
    export::{ManualEvents, Snapshot},
    fetch::Fetcher,
    opts::{Command, Opts},
    scraper::{ScraperMap, build_scrapers, needs_browser},
    site::ScraperKind,
    utils, yoshimoto,
};

// TODO: move to opts
const CONFIG_PATH: &str = "butai.toml";

pub(super) struct Engine;

impl Engine {
    pub(super) async fn start(opts: Opts) -> Result<(), Error> {
        if let Some(Command::CheckSnapshot { path }) = &opts.command {
            return Snapshot::check(path).map_err(|source| Error::InvalidSnapshot {
                path: path.clone(),
                source,
            });
        }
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
        let local_scout =
            matches!(opts.scout_uri().host(), Some("127.0.0.1" | "[::1]" | "localhost"))
                .then(|| scout.clone());
        let mut browser = if config.sites.values().any(needs_browser) {
            Some(BrowserHandle::new(opts.browser).await?)
        } else {
            None
        };
        let worker = Worker {
            config,
            local_scout,
            scrapers: build_scrapers(
                &ScraperContext { scout },
                browser.as_ref().map(BrowserHandle::browser),
            ),
            fetcher,
        };

        let result = if let Some(Command::Export { output, manual }) = opts.command {
            worker.export(output, manual).await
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
        let mut last_day = None;

        loop {
            i.tick().await;
            info!("Scraping initiated");

            let day = crate::export::tokyo_date(chrono::Utc::now());
            worker.collect(|_| last_day == Some(day)).await;
            last_day = Some(day);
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
    Reuse,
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
    local_scout: Option<ButaiScoutClient<Channel>>,
    fetcher: Fetcher,
}

impl Worker {
    async fn export(
        &self,
        output: std::path::PathBuf,
        manual: std::path::PathBuf,
    ) -> Result<(), Error> {
        let manual = ManualEvents::read(&manual, self.config.sites.values()).map_err(|source| {
            Error::Manual {
                path: manual,
                source,
            }
        })?;
        let export_error = |source| Error::Export {
            path: output.clone(),
            source,
        };
        let previous = Snapshot::read(&output).map_err(export_error)?;
        let today = crate::export::tokyo_date(chrono::Utc::now());
        let outcomes = self
            .collect(|venue| {
                previous
                    .as_ref()
                    .is_some_and(|old| old.attempted_on(venue, today))
            })
            .await;
        let snapshot = Snapshot::build(outcomes, previous, manual, chrono::Utc::now());
        snapshot.write(&output).map_err(export_error)?;
        info!(path = %output.display(), "Exported schedule");
        Ok(())
    }

    async fn collect(&self, attempted_today: impl Fn(&Venue) -> bool) -> Vec<(&Venue, Outcome)> {
        // Keep config order regardless of which host answers first.
        join_all(self.config.sites.iter().map(|(key, venue)| {
            let reuse = venue.allows_fetch() && yoshimoto::matches(venue) && attempted_today(venue);
            async move {
                let outcome = if reuse {
                    Outcome::Reuse
                } else {
                    self.run(key).await
                };
                (venue, outcome)
            }
        }))
        .await
    }

    async fn run(&self, key: SiteKey) -> Outcome {
        // TODO: Deescalate after 1000 stable scrapes

        let venue = &self.config.sites[key];
        if !venue.allows_fetch() {
            return Outcome::Disabled;
        }
        if yoshimoto::matches(venue) {
            let Some(scout) = &self.local_scout else {
                warn!(venue = %venue.id, "Rendering requires loopback Scout");
                return Outcome::Failed;
            };
            return yoshimoto::collect(venue, &self.fetcher, scout).await;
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

    fn cinema_fixture(id: &str, tomorrow: chrono::NaiveDate) -> String {
        let date = tomorrow.format("%m/%d");
        match id {
            "nanagei" => format!(
                r#"<div id="jyoueiyotei"><h2>上映予定</h2>
            <div class="side-box"><p class="inner_day">{date}～</p><p>朝</p></div></div>"#
            ),
            "theater-seven" => format!(
                r#"<div class="content_area nakami"><ul>
            <li><p class="itiran_day">{date}</p><p class="itiran_title">昼</p></li></ul></div>"#
            ),
            "kyoto-cinema" => format!(
                r#"<ul class="main-movie-tab"><li>{}</li></ul>
            <ul class="main-movie-content"><li class="main-movie-content-once">
            <div class="main-movie"><div class="main-movie-once">
            <h2 class="main-movie-title">夕</h2><div class="main-movie-body">
            <table><tr><td>16:00</td></tr></table></div></div></div></li></ul>"#,
                tomorrow.format("%m.%d")
            ),
            "uplink-kyoto" => format!(
                r#"<div class="list-calendar-wrap" id="{}">
            <ul class="list-calendar"><li><h1 class="list-calendar-heading">夜</h1>
            <p class="list-calendar-date">19:00</p></li></ul></div>"#,
                tomorrow.format("%Y%m%d")
            ),
            _ => panic!("missing loopback fixture for enabled venue"),
        }
    }

    #[tokio::test]
    async fn one_shot_collects_the_enabled_catalog_and_manual_file_without_a_browser() {
        let fixture = include_str!("../../scraper/tests/fixtures/hanjotei-synthetic.html")
            .replace("2031", "2098")
            .replace("2032", "2099");
        let (site, requests) = server(vec![response(404, ""), response(200, &fixture)]).await;
        let hidden = r#"<div id="monthList"><ul>
            <li class="noPlan is-hide">現在決まっている予定はありません。</li>
            </ul></div>"#;
        let (kirakukan, hidden_requests) =
            server(vec![response(404, ""), response(200, hidden)]).await;
        let (demachiza, blocked_requests) =
            server(vec![response(200, "User-agent: *\nDisallow: /shows")]).await;
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let tokyo = chrono::FixedOffset::east_opt(9 * 3600).unwrap();
        let tomorrow = chrono::Utc::now()
            .with_timezone(&tokyo)
            .date_naive()
            .succ_opt()
            .unwrap();
        let mut cinemas = Vec::new();
        for venue in config.sites.values_mut().filter(|v| v.allows_fetch()) {
            let local = match venue.id.as_str() {
                "hanjotei" => &site,
                "kirakukan" => &kirakukan,
                "demachiza" => &demachiza,
                id => {
                    let html = cinema_fixture(id, tomorrow);
                    let (local, requests) =
                        server(vec![response(404, ""), response(200, &html)]).await;
                    cinemas.push((id.to_owned(), local, requests));
                    &cinemas.last().unwrap().1
                }
            };
            venue.schedule_url = local.schedule_url.clone();
            venue.official_url = local.official_url.clone();
        }
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out.json");
        let manual = dir.path().join("manual.json");
        std::fs::write(
            &manual,
            r#"[{
            "venue_id": "waratei", "title": "見本の会", "date": "2099-01-02",
            "performers": [], "program": [], "source_url": "https://x.com/yu_luo80998/status/123"
        }]"#,
        )
        .unwrap();
        let opts = Opts::parse_from([
            "engine",
            "--chrome-path",
            "nonexistent-chromium",
            "export",
            "--output",
            output.to_str().unwrap(),
            "--manual",
            manual.to_str().unwrap(),
        ]);
        Engine::run(opts, config).await.unwrap();
        check_requests(requests, &["/robots.txt", "/shows"]);
        check_requests(hidden_requests, &["/robots.txt", "/shows"]);
        check_requests(blocked_requests, &["/robots.txt"]);
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap();
        let venues = json["venues"].as_array().unwrap();
        assert_eq!(venues.len(), 18);
        let find = |id: &str| venues.iter().find(|v| v["id"] == id).unwrap();
        assert_eq!(find("demachiza")["status"], "blocked");
        assert_eq!(find("kirakukan")["status"], "stale");
        assert!(find("kirakukan")["last_success_at"].is_null());
        let active = find("hanjotei");
        assert_eq!(active["lat"], 34.69653);
        assert_eq!(active["lon"], 135.51261);
        assert_eq!(active["coverage"], "partial");
        assert_eq!(active["status"], "fresh");
        assert_eq!(active["last_success_at"], json["generated_at"]);
        let events = json["events"].as_array().unwrap();
        assert_eq!(events.len(), 5 + cinemas.len());
        for (id, local, requests) in cinemas {
            check_requests(requests, &["/robots.txt", "/shows"]);
            assert_eq!(find(&id)["status"], "fresh");
            let event = events.iter().find(|e| e["venue_id"] == id).unwrap();
            assert_eq!(event["date"], tomorrow.to_string());
            assert_eq!(event.get("opening_date_only").is_some(), id == "nanagei");
            assert_eq!(event["source_url"], local.schedule_url.as_str());
        }
        assert!(!json.to_string().contains("motoei"));
        let last = events.last().unwrap();
        assert_eq!(last["venue_id"], "waratei");
        assert_eq!(last["origin"], "manual");
        assert!(last["time"].is_null());
        let waratei = find("waratei");
        assert_eq!(waratei["status"], "manual");
        assert_eq!(waratei["last_success_at"], json["generated_at"]);
        let first = events.iter().find(|e| e["venue_id"] == "hanjotei").unwrap();
        assert_eq!(first["origin"], "scraped");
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
            local_scout: None,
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
