use scraper::site::{Hanjotei, OrixTheater};

use crate::macros::define_scrapers;

define_scrapers! {
    OrixTheater => "orix-theater",
    Hanjotei => "hanjotei"
}
