macro_rules! define_scrapers {
    (plain { $($plain:ident => $id:literal,)* }
     browser { $($render:ident => $browser_id:literal,)* }) => {
        define_scrapers!(@dispatch $($plain,)* $($render,)*);

        pub fn needs_browser(venue: &Venue) -> bool {
            venue.allows_fetch() && matches!(venue.id.as_str(), $($browser_id)|*)
        }

        pub fn build_scrapers(
            ctx: &scraper::context::ScraperContext,
            browser: Option<$crate::browser::SharedBrowser>,
        ) -> ScraperMap {
            let mut map = ScraperMap::from([$(($id, AnyScraper::$plain($plain::new(ctx))),)*]);
            if let Some(browser) = browser {
                $(map.insert($browser_id, AnyScraper::$render($render::new(&browser)));)*
            }
            map
        }

        impl AnyScraper {
            pub fn html_only(&self) -> bool {
                match self {
                    $(Self::$plain(_) => true,)*
                    $(Self::$render(_) => false,)*
                }
            }
        }
    };
    (@dispatch $($ty:ident,)*) => {
        use common::{
            scraper::{Scraper, ApiScraper, JsScraper, HtmlScraper, ScrapeResult, Document},
            venue::Venue,
        };

        pub type ScraperMap = std::collections::HashMap<&'static str, AnyScraper>;

        $(static_assertions::assert_impl_all!(
            $ty: Scraper, ApiScraper, JsScraper, HtmlScraper
        );)*

        pub enum AnyScraper {
            $($ty($ty),)*
        }

        impl AnyScraper {
            pub fn schedule_url(&self, venue: &Venue) -> url::Url {
                match self {
                    $(Self::$ty(s) => s.schedule_url(venue),)*
                }
            }

            pub async fn scrape(&self, venue: &Venue, kind: $crate::site::ScraperKind, document: &Document) -> ScrapeResult {
                use $crate::site::ScraperKind;
                match self {
                    $(Self::$ty(s) => match kind {
                        ScraperKind::Ghost => s.scrape_api(venue, document).await,
                        ScraperKind::Script => s.scrape_html(venue, document).await,
                        ScraperKind::Scout => s.scrape_js(venue, document).await,
                    },)*
                }
            }
        }
    }
}

pub(crate) use define_scrapers;
