use common::scraper::Scraper;

use crate::context::ScraperContext;

pub struct OrixTheater {
    #[cfg(feature = "html")]
    pub browser: std::sync::Arc<chromiumoxide::Browser>,
}

impl Scraper for OrixTheater {
    type Context = ScraperContext;

    fn new(_context: &Self::Context) -> Self {
        Self {
            #[cfg(feature = "html")]
            browser: _context.browser.clone(),
        }
    }
}

pub struct Hanjotei {
    #[cfg(feature = "grpc")]
    pub scout: butai_protocol::protos::scout::butai_scout_client::ButaiScoutClient<
        tonic::transport::Channel,
    >,
}

impl Scraper for Hanjotei {
    type Context = ScraperContext;

    fn new(_context: &Self::Context) -> Self {
        Self {
            #[cfg(feature = "grpc")]
            scout: _context.scout.clone(),
        }
    }
}
