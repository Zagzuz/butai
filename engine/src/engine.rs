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

        let scout_uri = opts.scout_uri();
        let mut browser_handle = BrowserHandle::new(opts.browser).await?;
        let browser = browser_handle.browser();
        let scout = ButaiScoutClient::new(Channel::builder(scout_uri).connect_lazy());
        let scrapers = Arc::new(crate::scraper::build_scrapers(&ScraperContext { browser, scout }));

        // TODO: serve metrics

        let worker = Worker { config, scrapers };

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

            match toml::to_string(&worker.config.snapshot().await) {
                Ok(config) => {
                    if let Err(err) = tokio::fs::write(CONFIG_PATH, config).await {
                        error!(%err, "Config write failed");
                    }
                }
                Err(err) => error!(%err, "Config serialization failed"),
            };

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
}

impl Worker {
    async fn run(self, key: SiteKey) {
        // TODO: Deescalate after 1000 stable scrapes

        let url = &self.config.sites[key];
        let Some(scraper) = self.scrapers.get(url) else {
            // TODO: Universal scraper fallback
            warn!(%url, "Unsupported website, skipping...");
            return;
        };
        let mut hints = self.config.hints.read().await[key];
        let mut kind = hints.scraper.unwrap_or(ScraperKind::Ghost);

        loop {
            debug!(%url, ?kind, ?hints, "Attempting scraping...");
            let scrape_result = match kind {
                ScraperKind::Ghost => scraper.scrape_api(url).await,
                ScraperKind::Script => scraper.scrape_html(url).await,
                ScraperKind::Scout => scraper.scrape_js(url).await,
            };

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
