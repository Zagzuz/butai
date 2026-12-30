use std::{path::PathBuf, sync::Arc};

use chromiumoxide::{Browser, BrowserConfig, error::CdpError};
use clap::Parser;
use futures::StreamExt;
use thiserror::Error;
use tokio::{
    select,
    task::{JoinError, JoinHandle},
};
use tokio_util::sync::CancellationToken;
use tracing::error;

pub type SharedBrowser = Arc<Browser>;

#[derive(Parser, Clone, Debug)]
pub struct BrowserOpts {
    /// Path to chromium executable
    #[clap(long, env = "BUTAI_CHROME_PATH")]
    chrome_path: Option<PathBuf>,
}

////////////////////////////////////////////////////////////////////////////////

pub struct BrowserHandle {
    token: CancellationToken,
    browser: SharedBrowser,
    handle: JoinHandle<BrowserResult>,
}

impl BrowserHandle {
    pub async fn new(opts: BrowserOpts) -> Result<Self, BrowserError> {
        let token = CancellationToken::new();

        // Chromium only renders documents supplied by the engine.
        let mut builder = BrowserConfig::builder()
            .new_headless_mode()
            .incognito()
            .arg(("user-agent", crate::consts::USER_AGENT))
            .arg(("host-resolver-rules", "MAP * ~NOTFOUND"))
            .arg(("proxy-server", "http://127.0.0.1:0"))
            .arg(("proxy-bypass-list", "<-loopback>"));
        if let Some(path) = opts.chrome_path {
            builder = builder.chrome_executable(path);
        }
        let config = builder.build().map_err(BrowserError::Build)?;
        let (browser, mut handler) = Browser::launch(config)
            .await
            .map_err(BrowserError::Launch)?;

        let t = token.clone();
        let handle = tokio::spawn(async move {
            loop {
                select! {
                    biased;
                    _ = t.cancelled() => {
                        return BrowserResult::Cancelled;
                    }
                    result = handler.next() => {
                        match result {
                            Some(_event) => {},
                            None => return BrowserResult::Exhausted,
                        }
                    }
                }
            }
        });

        Ok(Self {
            token,
            browser: Arc::new(browser),
            handle,
        })
    }

    #[inline(always)]
    pub fn browser(&self) -> SharedBrowser {
        self.browser.clone()
    }

    pub async fn watch(&mut self) -> Result<BrowserResult, JoinError> {
        (&mut self.handle).await
    }

    pub async fn cancel(mut self) {
        if let Some(browser) = Arc::get_mut(&mut self.browser) {
            if let Err(err) = browser.close().await {
                error!(%err, "Failed to close browser while cancelling");
            } else {
                match browser.wait().await {
                    Ok(_status) => {}
                    Err(err) => error!(%err, "Failed to wait for browser exit while cancelling"),
                };
            }
        }

        self.token.cancel();

        if !self.handle.is_finished()
            && let Err(err) = self.handle.await
        {
            error!(?err, "Browser handler task finished with error while cancelling");
        }
    }
}

pub enum BrowserResult {
    Cancelled,
    Exhausted,
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Debug, Error)]
pub enum BrowserError {
    #[error("Browser failed to build, err = {0}")]
    Build(String),
    #[error("Browser failed to launch, err = {0}")]
    Launch(CdpError),
}

#[cfg(test)]
mod tests {
    use common::scraper::{Document, HtmlScraper, ScrapeResult};
    use scraper::site::OrixTheater;
    use tokio::net::TcpListener;

    use super::*;
    use crate::{config::Config, consts::USER_AGENT};

    #[tokio::test]
    #[ignore = "requires a local Chromium executable"]
    async fn orix_renders_offline_with_engine_identity() {
        let config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let venue = config
            .sites
            .values()
            .find(|site| site.id == "orix-theater")
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let document = Document {
            url: "https://sample.invalid/shows".parse().unwrap(),
            user_agent: USER_AGENT,
            html: format!(
                r#"
                <div class="event-content"><p class="artist"></p>
                <table><tr><th>公演日時</th><td>2032年1月1日</td></tr></table></div>
                <script>document.querySelector('.artist').textContent = navigator.userAgent;</script>
                <img src="http://{}/must-not-load">"#,
                listener.local_addr().unwrap()
            ),
        };
        let handle = BrowserHandle::new(BrowserOpts::parse_from(["test"]))
            .await
            .unwrap();
        let result = OrixTheater {
            browser: handle.browser(),
        }
        .scrape_html(venue, &document)
        .await;
        handle.cancel().await;
        let ScrapeResult::Ok(schedule) = result else {
            panic!("render failed")
        };
        assert_eq!(schedule.events_by_date[0].events[0].name, USER_AGENT);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
    }
}
