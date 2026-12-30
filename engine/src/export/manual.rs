//! Local, facts-only input. URLs are provenance, never fetch targets.
use std::{collections::HashMap, fs::File, io, path::Path};

use chrono::{Datelike, NaiveDate, NaiveTime};
use common::venue::Venue;
use serde::Deserialize;
use tracing::warn;
use url::Url;

use super::{Event, Origin, read_json, venue_source};

const MAX_MANUAL: u64 = 1024 * 1024;

#[derive(Default)]
pub(crate) struct ManualEvents(HashMap<String, Vec<Event>>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    venue_id: String,
    title: String,
    date: String,
    time: Option<String>,
    performers: Vec<String>,
    program: Vec<String>,
    source_url: String,
}

impl ManualEvents {
    pub fn read<'a>(path: &Path, venues: impl Iterator<Item = &'a Venue>) -> io::Result<Self> {
        let rows: Vec<Row> = read_json(File::open(path)?, MAX_MANUAL)?;
        let catalog: HashMap<_, _> = venues.map(|v| (v.id.as_str(), v)).collect();
        let mut manual = Self::default();
        for (index, row) in rows.into_iter().enumerate() {
            let number = index + 1;
            let invalid = |reason: &str| {
                io::Error::new(io::ErrorKind::InvalidData, format!("entry {number}: {reason}"))
            };
            if row.venue_id.trim().is_empty() || row.venue_id.trim() != row.venue_id {
                return Err(invalid("invalid venue_id"));
            }
            // An obsolete row must never keep a removed venue in the output.
            let Some(venue) = catalog.get(row.venue_id.as_str()) else {
                warn!(entry = number, "Skipping manual entry for unknown or removed venue");
                continue;
            };
            if !venue.coverage.allows_fetch() {
                warn!(entry = number, "Skipping manual entry for link-only venue");
                continue;
            }
            let event = row.validate(venue).map_err(invalid)?;
            manual
                .0
                .entry(event.venue_id.clone())
                .or_default()
                .push(event);
        }
        Ok(manual)
    }

    pub(super) fn take(&mut self, id: &str) -> Option<Vec<Event>> {
        self.0.remove(id)
    }
}

impl Row {
    fn validate(self, venue: &Venue) -> Result<Event, &'static str> {
        let date = self
            .date
            .parse::<NaiveDate>()
            .map_err(|_| "expected YYYY-MM-DD")?;
        if !(1..=9999).contains(&date.year()) || self.date != date.to_string() {
            return Err("expected YYYY-MM-DD");
        }
        if let Some(time) = &self.time
            && !NaiveTime::parse_from_str(time, "%H:%M")
                .is_ok_and(|t| t.format("%H:%M").to_string() == *time)
        {
            return Err("expected HH:MM or null");
        }
        for text in std::iter::once(&self.title)
            .chain(&self.performers)
            .chain(&self.program)
        {
            if text.trim().is_empty()
                || text.chars().any(char::is_control)
                || text.chars().count() > 256
            {
                return Err("expected nonblank, single-line facts of at most 256 characters");
            }
        }
        let source_url = Url::parse(&self.source_url).map_err(|_| "invalid source_url")?;
        if !venue_source(venue, &source_url) {
            return Err("source_url must belong to the venue");
        }
        if source_url.host_str() == Some("x.com") && !venue_post(venue, &source_url) {
            return Err("expected a public status URL for the configured X account");
        }
        Ok(Event {
            origin: Origin::Manual,
            venue_id: self.venue_id,
            title: self.title.split_whitespace().collect::<Vec<_>>().join(" "),
            date,
            time: self.time,
            opening_date_only: false,
            performers: self.performers,
            program: self.program,
            source_url,
        })
    }
}

fn venue_post(venue: &Venue, url: &Url) -> bool {
    let Some((account, id)) = url.path().trim_end_matches('/').split_once("/status/") else {
        return false;
    };
    !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
        && [&venue.schedule_url, &venue.official_url]
            .iter()
            .any(|profile| {
                profile.origin() == url.origin()
                    && account.eq_ignore_ascii_case(profile.path().trim_end_matches('/'))
            })
}
