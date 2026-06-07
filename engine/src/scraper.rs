use scraper::site::{Hanjotei, OrixTheater};
use url::Url;

use crate::macros::define_scrapers;

define_scrapers! {
    OrixTheater => "https://orixtheater.jp",
    Hanjotei => "https://hanjotei.jp"
}
