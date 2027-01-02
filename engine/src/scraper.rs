use scraper::site::{
    Demachiza, Hanjotei, HolyMountain, Kirakukan, KyotoCinema, MetaValley, Motoei, Nanagei,
    OrixTheater, TheaterSeven, UplinkKyoto,
};

use crate::macros::define_scrapers;

define_scrapers! {
    plain {
        Hanjotei => "hanjotei",
        Kirakukan => "kirakukan",
        Demachiza => "demachiza",
        Nanagei => "nanagei",
        TheaterSeven => "theater-seven",
        KyotoCinema => "kyoto-cinema",
        UplinkKyoto => "uplink-kyoto",
        MetaValley => "meta-valley",
        HolyMountain => "holy-mountain",
        Motoei => "motoei",
    }
    browser {
        OrixTheater => "orix-theater",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn only_enabled_browser_scrapers_require_chromium() {
        let config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        assert!(!config.sites.values().any(needs_browser));
        let mut orix = crate::test_http::venue("https://example.invalid/");
        orix.id = "orix-theater".into();
        assert!(needs_browser(&orix));
        orix.fetch_enabled = false;
        assert!(!needs_browser(&orix));
    }
}
