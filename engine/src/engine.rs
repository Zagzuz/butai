use std::{sync::Arc, time::Duration};

use butai_protocol::protos::scout::butai_scout_client::ButaiScoutClient;
use common::scraper::ScrapeResult;
use futures::{StreamExt, stream::FuturesUnordered};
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
    fetch::Fetcher,
    opts::Opts,
    scraper::ScraperMap,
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
        let config: Arc<Config> = Arc::new(
            toml::from_slice(
                &tokio::fs::read(CONFIG_PATH)
                    .await
                    .map_err(Error::ReadConfig)?,
            )
            .map_err(Error::InvalidConfig)?,
        );
        info!("Configuration loaded, {} websites in total", config.sites.len());

        let fetcher = Arc::new(Fetcher::new(config.sites.values())?);
        let scout_uri = opts.scout_uri();
        let mut browser_handle = BrowserHandle::new(opts.browser).await?;
        let browser = browser_handle.browser();
        let scout = ButaiScoutClient::new(Channel::builder(scout_uri).connect_lazy());
        let scrapers = Arc::new(crate::scraper::build_scrapers(&ScraperContext { browser, scout }));

        // TODO: serve metrics

        let worker = Worker {
            config,
            scrapers,
            fetcher,
        };

        'l: {
            info!("Butai Engine started");

            select! {
                biased;
                _ = utils::shutdown_signal() => {
                    info!("Engine got a shutdown signal");
                    break 'l;
                }
                ret = Self::analyze(opts.interval, worker) => {
                    error!(?ret, "Engine analyzer finished unexpectedly");
                    break 'l;
                }
                ret = browser_handle.watch() => {
                    match ret {
                        Ok(BrowserResult::Cancelled) => {},
                        Ok(BrowserResult::Exhausted) => error!("Browser event stream exhausted!"),
                        Err(err) => error!(?err, "Browser event task failed"),
                    }
                    // TODO: recovery + backoff
                    break 'l;
                }
            }
        }

        info!("Stopping browser task...");
        browser_handle.cancel().await;
        info!("Browser finished");

        info!("Butai finished!");

        Ok(())
    }

    async fn analyze(scrape_interval: Duration, worker: Worker) {
        let mut i = interval(scrape_interval);
        i.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            i.tick().await;
            info!("Scraping initiated");

            let mut workers = worker
                .config
                .sites
                .keys()
                .map(|key| worker.clone().run(key))
                .collect::<FuturesUnordered<_>>();

            while let Some(()) = workers.next().await {}

            info!(
                "Scraping finished, sleeping for {}...",
                format_duration(scrape_interval)
            );
        }
    }
}

#[derive(Clone)]
struct Worker {
    config: Arc<Config>,
    scrapers: Arc<ScraperMap>,
    fetcher: Arc<Fetcher>,
}

impl Worker {
    async fn run(self, key: SiteKey) {
        // TODO: Deescalate after 1000 stable scrapes

        let venue = &self.config.sites[key];
        if !venue.allows_fetch() {
            return;
        }
        let url = &venue.schedule_url;
        let Some(scraper) = self.scrapers.get(venue.id.as_str()) else {
            // TODO: Universal scraper fallback
            warn!(%url, "Unsupported website, skipping...");
            return;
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
                return;
            }
        };
        let mut hints = self.config.hints.read().await[key];
        let mut kind = hints.scraper.unwrap_or(ScraperKind::Ghost);

        loop {
            debug!(%url, ?kind, ?hints, "Attempting scraping...");
            let scrape_result = scraper.scrape(venue, kind, &document).await;

            match scrape_result {
                ScrapeResult::Ok(data) => {
                    hints.scraper.replace(kind);
                    hints.stable_count += 1;
                    debug!(%url, ?kind, dates = data.events_by_date.len(), "Scraping succeeded");
                    break;
                }
                ScrapeResult::Unsupported => {
                    if !kind.elevate() {
                        warn!(%url, "No scraper implementations found, skipping...");
                        hints.stable_count = 0;
                        // TODO: Universal scraper fallback
                        break;
                    }
                }
                ScrapeResult::Error => {
                    error!(%url, ?kind, "Scraper failed");
                    hints.stable_count = 0;
                    if !kind.elevate() {
                        error!(%url, "Every implemented scraper failed, skipping...");
                        // TODO: Universal scraper fallback
                        break;
                    }
                }
            }
        }

        self.config.hints.write().await.insert(key, hints);
    }
}

#[cfg(test)]
mod tests {
    use scraper::site::Hanjotei;
    use tokio::net::TcpListener;

    use super::*;
    use crate::{
        scraper::AnyScraper,
        test_http::{check_requests, response, server},
    };

    #[tokio::test]
    async fn blocked_schedule_never_reaches_scout_or_mutates_hints() {
        let (site, requests) = server(vec![response(200, "User-agent: *\nDisallow: /shows")]).await;
        let rpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let (key, venue) = config
            .sites
            .iter_mut()
            .find(|(_, v)| v.id == "hanjotei")
            .unwrap();
        venue.official_url = site.official_url;
        venue.schedule_url = site.schedule_url;
        venue.fetch_enabled = true;
        config.hints.get_mut()[key].scraper = Some(ScraperKind::Script);
        config.hints.get_mut()[key].stable_count = 42;
        let scout = ButaiScoutClient::new(
            Channel::from_shared(format!("http://{}", rpc.local_addr().unwrap()))
                .unwrap()
                .connect_lazy(),
        );
        let worker = Worker {
            fetcher: Arc::new(Fetcher::new(config.sites.values()).unwrap()),
            config: Arc::new(config),
            scrapers: Arc::new([("hanjotei", AnyScraper::Hanjotei(Hanjotei { scout }))].into()),
        };
        tokio::select! {
            _ = rpc.accept() => panic!("unexpected Scout fallback"),
            _ = worker.clone().run(key) => {}
        }
        check_requests(requests, &["/robots.txt"]);
        assert_eq!(worker.config.hints.read().await[key].stable_count, 42);
    }
}
