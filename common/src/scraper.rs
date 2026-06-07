use async_trait::async_trait;

#[derive(Debug, Copy, Clone)]
pub enum ScrapeResult {
    Ok,
    Unsupported,
    Error,
}

impl ScrapeResult {
    pub fn unsupported() -> Self {
        Self::Unsupported
    }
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
