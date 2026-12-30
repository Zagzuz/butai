use common::scraper::ApiScraper;

use crate::site::{Demachiza, Hanjotei, Kirakukan, OrixTheater};

impl ApiScraper for OrixTheater {}

impl ApiScraper for Hanjotei {}
impl ApiScraper for Kirakukan {}
impl ApiScraper for Demachiza {}
