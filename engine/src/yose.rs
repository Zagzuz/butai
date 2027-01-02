//! Per-collection calendar sharing, including failures. Only configured
//! schedules are eligible. No request goes to an association hall's own site.
use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};
use common::{scraper::ScrapedSchedule, venue::Venue};
use scraper::script::yose::{self, ASSOCIATION};
use tokio::sync::OnceCell;
use url::Url;

use crate::fetch::{Fetcher, Stop};

pub fn calendar(venue: &Venue) -> Option<&'static str> {
    if venue.id == "kadoza" {
        Some("https://www.shochikugeino.co.jp/kadoza_category/shinsaibashi/")
    } else if ASSOCIATION.iter().any(|&(id, _, _)| venue.id == id) {
        Some("https://kamigatarakugo.jp/rakugokai/")
    } else {
        None
    }
}

pub fn source(venue: &Venue, base: &Url, date: NaiveDate) -> Url {
    let mut url = base.clone();
    if venue.id == "kadoza" {
        url.query_pairs_mut()
            .append_pair("yearId", &date.year().to_string())
            .append_pair("monthId", &date.month().to_string());
    }
    url
}

#[derive(Default)]
pub struct Calendar {
    association: OnceCell<Result<BTreeMap<&'static str, ScrapedSchedule>, Stop>>,
}

impl Calendar {
    pub async fn collect(
        &self,
        fetcher: &Fetcher,
        venue: &Venue,
        today: NaiveDate,
    ) -> Result<ScrapedSchedule, Stop> {
        if venue.id == "kadoza" {
            let mut schedule = ScrapedSchedule::default();
            let first = today.with_day(1).ok_or(Stop::InvalidBody)?;
            let next = first
                .checked_add_months(Months::new(1))
                .ok_or(Stop::InvalidBody)?;
            for month in [first, next] {
                let document = fetcher
                    .schedule(venue, source(venue, &venue.schedule_url, month))
                    .await?;
                let page = yose::kadoza(&document, month).ok_or(Stop::InvalidBody)?;
                schedule.events_by_date.extend(page.events_by_date);
            }
            return Ok(schedule);
        }

        let schedules = self
            .association
            .get_or_init(|| async {
                let document = fetcher.schedule(venue, venue.schedule_url.clone()).await?;
                yose::association(&document, today).ok_or(Stop::InvalidBody)
            })
            .await
            .as_ref()
            .map_err(|&stop| stop)?;
        Ok(schedules
            .get(venue.id.as_str())
            .cloned()
            .unwrap_or_default())
    }
}
