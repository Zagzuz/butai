use scraper::site::{Demachiza, Hanjotei, Kirakukan, OrixTheater};

use crate::macros::define_scrapers;

define_scrapers! {
    OrixTheater => "orix-theater",
    Hanjotei => "hanjotei",
    Kirakukan => "kirakukan",
    Demachiza => "demachiza",
}

impl AnyScraper {
    // A failed HTML parse must never turn into a successful empty Scout result.
    pub fn html_only(&self) -> bool {
        match self {
            Self::Hanjotei(_) | Self::Kirakukan(_) | Self::Demachiza(_) => true,
            Self::OrixTheater(_) => false,
        }
    }
}
