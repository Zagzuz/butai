use chrono::{Datelike, Local};
use common::scraper::{HtmlScraper, ScrapeResult};
use tonic::async_trait;
use tracing::debug;

use crate::site::{Hanjotei, OrixTheater};

#[async_trait]
impl HtmlScraper for OrixTheater {
    async fn scrape_html(&self) -> ScrapeResult {
        let now = Local::now();
        let url = format!(
            "https://www.orixtheater.jp/event/?yearId={}&monthId={}",
            now.year(),
            now.month()
        );
        debug!(%url, "Scraping OrixTheater");
        let page = self.browser.new_page(url).await.unwrap();
        let source = page
            .wait_for_navigation()
            .await
            .unwrap()
            .content()
            .await
            .unwrap();
        page.close().await.unwrap();

        debug!("{source}");

        ScrapeResult::Ok
    }
}

impl HtmlScraper for Hanjotei {}
