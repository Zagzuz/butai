macro_rules! define_scrapers {
    ($($ty:ident => $id:literal),* $(,)?) => {
        use common::{
            scraper::{Scraper, ApiScraper, JsScraper, HtmlScraper, ScrapeResult},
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
            pub async fn scrape(&self, venue: &Venue, kind: $crate::site::ScraperKind) -> ScrapeResult {
                use $crate::site::ScraperKind;
                match self {
                    $(Self::$ty(s) => match kind {
                        ScraperKind::Ghost => s.scrape_api(venue).await,
                        ScraperKind::Script => s.scrape_html(venue).await,
                        ScraperKind::Scout => s.scrape_js(venue).await,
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
