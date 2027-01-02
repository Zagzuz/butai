use async_trait::async_trait;
use chrono::{NaiveDate, NaiveTime};
use url::Url;

use crate::venue::Venue;

/// A single, policy-checked schedule shared by all scraper attempts.
/// Never log or persist its contents.
pub struct Document {
    pub user_agent: &'static str,
    pub url: Url,
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrapeResult {
    Ok(ScrapedSchedule),
    Unsupported,
    Error,
}

impl ScrapeResult {
    pub fn unsupported() -> Self {
        Self::Unsupported
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScrapedSchedule {
    pub events_by_date: Vec<EventsByDate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventsByDate {
    /// Calendar date in Asia/Tokyo.
    pub date: NaiveDate,
    pub events: Vec<ScrapedEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrapedEvent {
    pub sellers: crate::sellers::Sellers,
    pub venue_id: String,
    pub performers: Vec<String>,
    /// 演目 in billing order, or film and screening information for cinemas.
    pub program: Vec<String>,
    /// The venue schedule, even when the details link points to a promoter.
    pub source_url: String,
    pub name: String,
    pub price: Option<String>,
    /// One occurrence in Asia/Tokyo. None means the time is unknown.
    pub starts_at: Option<NaiveTime>,
    /// Only the first date of an announced cinema run is known.
    pub opening_date_only: bool,
    pub title: Option<String>,
    pub contact: Option<String>,
    pub details_url: Option<String>,
}

pub trait Scraper {
    type Context;

    fn new(context: &Self::Context) -> Self;

    fn schedule_url(&self, venue: &Venue) -> Url {
        venue.schedule_url.clone()
    }
}

#[async_trait]
pub trait HtmlScraper {
    async fn scrape_html(&self, _venue: &Venue, _document: &Document) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}

#[async_trait]
pub trait JsScraper {
    async fn scrape_js(&self, _venue: &Venue, _document: &Document) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}

#[async_trait]
pub trait ApiScraper {
    async fn scrape_api(&self, _venue: &Venue, _document: &Document) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}
