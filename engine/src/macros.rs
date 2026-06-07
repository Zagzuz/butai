macro_rules! define_scrapers {
    ($($ty:ty => $url:literal),* $(,)?) => {
        use common::scraper::{Scraper, ApiScraper, JsScraper, HtmlScraper};

        pub type ScraperMap = std::collections::HashMap<Url, AnyScraper>;

        $(static_assertions::assert_impl_all!(
            $ty: Scraper<Context = scraper::context::ScraperContext>, ApiScraper, JsScraper, HtmlScraper
        );)*

        paste::paste! {
            $(
                static [<$ty:snake:upper _URL>]: std::sync::LazyLock<Url> =
                    std::sync::LazyLock::new(|| url::Url::parse($url).expect("invalid scraper url"));
            )*

            pub enum AnyScraper {
                $([<$ty>]($ty),)*
            }

            impl AnyScraper {
                pub async fn scrape_html(&self, url: &url::Url) -> common::scraper::ScrapeResult
                {
                    match self {
                        $(Self::[<$ty>](s) if url == &*[<$ty:snake:upper _URL>] => {
                            s.scrape_html().await
                        },)*
                        _ => common::scraper::ScrapeResult::unsupported(),
                    }
                }

                pub async fn scrape_js(&self, url: &url::Url) -> common::scraper::ScrapeResult
                {
                    match self {
                        $(Self::[<$ty>](s) if url == &*[<$ty:snake:upper _URL>] => {
                            s.scrape_js().await
                        },)*
                        _ => common::scraper::ScrapeResult::unsupported(),
                    }
                }

                pub async fn scrape_api(&self, url: &url::Url) -> common::scraper::ScrapeResult
                {
                    match self {
                        $(Self::[<$ty>](s) if url == &*[<$ty:snake:upper _URL>] => {
                            s.scrape_api().await
                        },)*
                        _ => common::scraper::ScrapeResult::unsupported(),
                    }
                }
            }

            pub fn build_scrapers(ctx: &scraper::context::ScraperContext) -> $crate::scraper::ScraperMap {
                [$(([<$ty:snake:upper _URL>].clone(), AnyScraper::[<$ty>]($ty::new(ctx))),)*].into()
            }
        }
    }
}

pub(crate) use define_scrapers;
