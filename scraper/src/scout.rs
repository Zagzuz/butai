use common::scraper::JsScraper;
use tonic::async_trait;

use crate::site::{Hanjotei, OrixTheater};

impl JsScraper for OrixTheater {}

#[async_trait]
impl JsScraper for Hanjotei {}
