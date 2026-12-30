use butai_protocol::protos::scout::{ScrapeRequest, Site, scrape_response::Kind};
use common::scraper::{JsScraper, ScrapeResult, ScrapedSchedule};
use tonic::async_trait;

use crate::site::{Hanjotei, OrixTheater};

impl JsScraper for OrixTheater {}

#[async_trait]
impl JsScraper for Hanjotei {
    async fn scrape_js(&self, _venue: &common::venue::Venue) -> ScrapeResult {
        match self
            .scout
            .clone()
            .scraping(ScrapeRequest {
                site: Site::Hanjotei as i32,
            })
            .await
        {
            Ok(response) => match response.into_inner().kind {
                None => ScrapeResult::Error,
                Some(Kind::Success(_info)) => ScrapeResult::Ok(ScrapedSchedule::default()),
                Some(Kind::Error(_code)) => ScrapeResult::Error,
                Some(Kind::Unsupported(())) => ScrapeResult::Unsupported,
            },
            Err(_err) => ScrapeResult::Error,
        }
    }
}
