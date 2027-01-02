use common::scraper::Scraper;

use crate::context::ScraperContext;

pub struct OrixTheater {
    #[cfg(feature = "html")]
    pub browser: std::sync::Arc<chromiumoxide::Browser>,
}

impl Scraper for OrixTheater {
    type Context = std::sync::Arc<chromiumoxide::Browser>;

    #[cfg(feature = "html")]
    fn schedule_url(&self, venue: &common::venue::Venue) -> url::Url {
        use chrono::{Datelike, FixedOffset, Utc};
        let jst = FixedOffset::east_opt(9 * 3600).unwrap();
        let now = Utc::now().with_timezone(&jst);
        let mut url = venue.schedule_url.clone();
        url.query_pairs_mut()
            .append_pair("yearId", &now.year().to_string())
            .append_pair("monthId", &now.month().to_string());
        url
    }

    fn new(_context: &Self::Context) -> Self {
        Self {
            #[cfg(feature = "html")]
            browser: _context.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum HanjoteiSlot {
    Morning,
    Night,
    Itsuya,
}

impl HanjoteiSlot {
    pub const ALL: [Self; 3] = [Self::Morning, Self::Night, Self::Itsuya];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Night => "night",
            Self::Itsuya => "itsuya",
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

// Stateless venues parse the checked document and have no fallback clients.
macro_rules! plain_sites {
    ($($site:ident),+ $(,)?) => {$(
        pub struct $site;

        impl Scraper for $site {
            type Context = ScraperContext;

            fn new(_: &Self::Context) -> Self {
                Self
            }
        }

        #[cfg(feature = "grpc")]
        impl common::scraper::JsScraper for $site {}

        #[cfg(feature = "api")]
        impl common::scraper::ApiScraper for $site {}
    )+};
}

plain_sites!(
    Kirakukan,
    Demachiza,
    Nanagei,
    TheaterSeven,
    KyotoCinema,
    UplinkKyoto,
    MetaValley,
    HolyMountain,
    Motoei
);
