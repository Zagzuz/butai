use async_trait::async_trait;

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
    pub date: String,
    pub events: Vec<ScrapedEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrapedEvent {
    /// The venue schedule, even when the details link points to a promoter.
    pub source_url: String,
    pub name: String,
    pub price: Option<String>,
    /// All dated performance lines for this event, including other days.
    pub starts_at: Vec<String>,
    pub title: Option<String>,
    pub contact: Option<String>,
    pub details_url: Option<String>,
}

pub trait Scraper {
    type Context;

    fn new(context: &Self::Context) -> Self;
}

#[async_trait]
pub trait HtmlScraper {
    async fn scrape_html(&self) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}

#[async_trait]
pub trait JsScraper {
    async fn scrape_js(&self) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}

#[async_trait]
pub trait ApiScraper {
    async fn scrape_api(&self) -> ScrapeResult {
        ScrapeResult::unsupported()
    }
}
