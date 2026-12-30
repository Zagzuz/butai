macro_rules! define_scrapers {
    ($($ty:ident => $id:literal),* $(,)?) => {
        use common::{
            scraper::{Scraper, ApiScraper, JsScraper, HtmlScraper, ScrapeResult, Document},
            venue::Venue,
        };

        pub type ScraperMap = std::collections::HashMap<&'static str, AnyScraper>;

        $(static_assertions::assert_impl_all!(
            $ty: Scraper<Context = scraper::context::ScraperContext>, ApiScraper, JsScraper, HtmlScraper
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

        pub fn build_scrapers(ctx: &scraper::context::ScraperContext) -> ScraperMap {
            [$(($id, AnyScraper::$ty($ty::new(ctx))),)*].into()
        }
    }
}

pub(crate) use define_scrapers;
