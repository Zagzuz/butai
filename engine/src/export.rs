//! The published JSON is also the previous run's recovery state.
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::Path,
};

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, Utc};
use common::sellers::Sellers;
use common::venue::{Category, Venue};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tempfile::NamedTempFile;
use url::Url;

use crate::engine::Outcome;

mod manual;
pub(crate) mod tickets;
pub(crate) use manual::ManualEvents;

const MAX_SNAPSHOT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct Snapshot {
    generated_at: DateTime<Utc>,
    venues: Vec<VenueState>,
    events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fany: Option<tickets::Run>,
}

#[derive(Deserialize, Serialize)]
struct VenueState {
    #[serde(flatten)]
    venue: Venue,
    source_url: Url,
    status: Status,
    // A refusal clears recoverable history, but the UI still distinguishes
    // a stopped source from one that never supplied a schedule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    previously_succeeded: bool,
    last_success_at: Option<DateTime<Utc>>,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Fresh,
    Stale,
    Blocked,
    Disabled,
    Manual,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    #[default]
    Scraped,
    Manual,
    Fany,
}

#[derive(Clone, Deserialize, Serialize)]
struct Event {
    #[serde(default)]
    origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ticket: Option<tickets::Ticket>,
    #[serde(default, skip_serializing_if = "Sellers::is_empty")]
    sellers: Sellers,
    venue_id: String,
    title: String,
    // Only the separate poster step may publish this, including on stale rows.
    #[serde(skip_serializing)]
    poster_url: Option<String>,
    date: NaiveDate,
    time: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    opening_date_only: bool,
    performers: Vec<String>,
    program: Vec<String>,
    source_url: Url,
}

impl Event {
    fn key(&self) -> (NaiveDate, Option<&str>, &str, &str) {
        (self.date, self.time.as_deref(), &self.venue_id, &self.title)
    }
}

pub(crate) fn tokyo_date(instant: DateTime<Utc>) -> NaiveDate {
    instant
        .with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap())
        .date_naive()
}

impl Snapshot {
    // Validate against the snapshot's own catalog. The current catalog may
    // legitimately have changed since the last deployment.
    pub fn check(path: &Path) -> io::Result<()> {
        let snapshot: Self = read_json(File::open(path)?, MAX_SNAPSHOT)?;
        let invalid = |reason| io::Error::new(io::ErrorKind::InvalidData, reason);
        if snapshot.venues.is_empty() {
            return Err(invalid("no venues"));
        }
        let mut venues = HashMap::new();
        for state in &snapshot.venues {
            let venue = &state.venue;
            venue.validate().map_err(invalid)?;
            if venues.insert(&venue.id, state).is_some() {
                return Err(invalid("duplicate venue id"));
            }
            if !venue_source(venue, &state.source_url)
                || (venue.allows_fetch()
                    && (crate::yose::calendar(venue).is_some() || crate::calendar::matches(venue))
                    && state.source_url != venue.schedule_url)
            {
                return Err(invalid("invalid venue source"));
            }
            if matches!(state.status, Status::Fresh | Status::Manual)
                && state.last_success_at.is_none()
            {
                return Err(invalid("missing last success timestamp"));
            }
        }
        for event in &snapshot.events {
            let state = venues
                .get(&event.venue_id)
                .ok_or_else(|| invalid("unknown event venue"))?;
            let allowed = match event.origin {
                Origin::Scraped => {
                    matches!(state.status, Status::Fresh | Status::Stale)
                        && state.last_success_at.is_some()
                        && scraped_source(state, event)
                }
                Origin::Fany => tickets::valid_listing(state, event, snapshot.fany.as_ref()),
                Origin::Manual => {
                    matches!(state.status, Status::Fresh | Status::Stale | Status::Manual)
                        && venue_source(&state.venue, &event.source_url)
                }
            };
            if !allowed || !tickets::valid_ticket(state, event, snapshot.fany.as_ref()) {
                return Err(invalid("invalid event source or venue status"));
            }
            if !event.sellers.valid()
                || (event.origin != Origin::Scraped && !event.sellers.is_empty())
            {
                return Err(invalid("invalid ticket seller references"));
            }
            if event.title.trim().is_empty() || !valid_time(event.time.as_deref()) {
                return Err(invalid("invalid event title or time"));
            }
            if let Some(url) = &event.poster_url
                && (state.venue.category != Category::Cinema || !valid_poster(url))
            {
                return Err(invalid("invalid cinema poster"));
            }
        }
        Ok(())
    }

    pub(crate) fn reusable_on(&self, venue: &Venue, day: NaiveDate) -> bool {
        tokyo_date(self.generated_at) == day
            && self.venues.iter().any(|old| {
                old.venue.id == venue.id
                    && old.venue.allows_fetch()
                    && old.venue.schedule_url == venue.schedule_url
                    && match old.status {
                        Status::Fresh | Status::Blocked => true,
                        // A failed hall is eligible on a later export, even if it
                        // retained older shows. Keep the shared calendars' daily cap.
                        Status::Stale => {
                            !crate::yoshimoto::matches(venue) && !crate::calendar::matches(venue)
                        }
                        Status::Disabled | Status::Manual => false,
                    }
            })
    }

    pub fn build(
        outcomes: Vec<(&Venue, Outcome)>,
        previous: Option<Self>,
        mut manual: ManualEvents,
        generated_at: DateTime<Utc>,
    ) -> Self {
        let today = tokyo_date(generated_at);
        let mut prior = HashMap::new();
        let mut retained = HashMap::<String, Vec<Event>>::new();
        if let Some(snapshot) = previous {
            for state in snapshot.venues {
                prior.insert(state.venue.id.clone(), state);
            }
            for event in snapshot
                .events
                .into_iter()
                .filter(|e| e.origin == Origin::Scraped)
            {
                retained
                    .entry(event.venue_id.clone())
                    .or_default()
                    .push(event);
            }
        }

        // Start from the current catalog. Removed IDs and disabled sources
        // cannot survive merely because they were in yesterday's file.
        let mut venues = Vec::with_capacity(outcomes.len());
        let mut events = Vec::new();
        for (venue, outcome) in outcomes {
            let old = prior.remove(&venue.id);
            let mut state = VenueState {
                previously_succeeded: old.as_ref().is_some_and(|s| {
                    s.venue.schedule_url == venue.schedule_url
                        && (s.previously_succeeded || s.last_success_at.is_some())
                }),
                venue: venue.clone(),
                source_url: venue.schedule_url.clone(),
                status: Status::Disabled,
                last_success_at: None,
            };
            match outcome {
                Outcome::Blocked => state.status = Status::Blocked,
                Outcome::Failed | Outcome::Reuse | Outcome::Disabled
                    if old.as_ref().is_some_and(|s| s.status == Status::Blocked) =>
                {
                    // Only an authorized success can lift a previous refusal.
                    state.status = Status::Blocked;
                }
                Outcome::Disabled => {}
                Outcome::Failed | Outcome::Reuse => {
                    state.status = Status::Stale;
                    if let Some(old) = old
                        && matches!(old.status, Status::Fresh | Status::Stale)
                        && old.last_success_at.is_some()
                        && old.venue.schedule_url == venue.schedule_url
                        && old.venue.official_url == venue.official_url
                        && venue_source(venue, &old.source_url)
                    {
                        if matches!(outcome, Outcome::Reuse) {
                            state.status = old.status;
                        }
                        state.last_success_at = old.last_success_at;
                        state.source_url = old.source_url;
                        if let Some(rows) = retained.remove(&venue.id) {
                            events.extend(rows.into_iter().filter(|e| scraped_source(&state, e)));
                        }
                    }
                }
                Outcome::Updated {
                    schedule,
                    source_url,
                } => {
                    state.status = Status::Fresh;
                    state.last_success_at = Some(generated_at);
                    state.source_url = source_url;
                    for day in schedule.events_by_date {
                        for show in day.events {
                            events.push(Event {
                                origin: Origin::Scraped,
                                ticket: None,
                                sellers: show.sellers,
                                venue_id: venue.id.clone(),
                                title: show.title.unwrap_or(show.name),
                                poster_url: None,
                                date: day.date,
                                time: show.starts_at.map(|t| t.format("%H:%M").to_string()),
                                opening_date_only: show.opening_date_only,
                                performers: show.performers,
                                program: show.program,
                                source_url: show
                                    .details_url
                                    .as_deref()
                                    .and_then(|href| state.source_url.join(href).ok())
                                    .filter(|url| {
                                        selebro_event(venue, url)
                                            || crate::calendar::source(venue, url, day.date)
                                    })
                                    .unwrap_or_else(|| {
                                        crate::yose::source(venue, &state.source_url, day.date)
                                    }),
                            });
                        }
                    }
                }
            }
            if state.status != Status::Blocked
                && let Some(rows) = manual.take(&venue.id)
            {
                if state.status == Status::Disabled {
                    state.status = Status::Manual;
                    state.last_success_at = Some(generated_at);
                }
                // Stable sorting keeps the checked listing on an exact tie.
                events.extend(rows);
            }
            if state.last_success_at.is_some() {
                state.previously_succeeded = false;
            }
            venues.push(state);
        }
        events.retain(|event| event.date >= today);
        events.sort_by(|a, b| a.key().cmp(&b.key()));
        events.dedup_by(|later, first| {
            if later.key() != first.key() {
                return false;
            }
            if first.origin == Origin::Scraped {
                first.sellers.merge(&later.sellers);
            }
            true
        });
        Self {
            generated_at,
            fany: None,
            venues,
            events,
        }
    }

    pub fn read(path: &Path) -> io::Result<Option<Self>> {
        let file = match File::open(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        read_json(file, MAX_SNAPSHOT).map(Some)
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        {
            let mut writer = BufWriter::new(&mut temp);
            serde_json::to_writer_pretty(&mut writer, self)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
        check_size(temp.as_file().metadata()?.len(), MAX_SNAPSHOT)?;
        temp.as_file().sync_all()?;
        // Same-directory replacement, including MoveFileExW on Windows.
        // Never unlink the previous schedule before the replacement succeeds.
        temp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }
}

fn valid_poster(url: &str) -> bool {
    url.strip_prefix("https://image.tmdb.org/t/p/w185/")
        .and_then(|file| file.strip_suffix(".jpg"))
        .is_some_and(|id| {
            (1..=128).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

fn valid_time(time: Option<&str>) -> bool {
    time.is_none_or(|time| {
        NaiveTime::parse_from_str(time, "%H:%M")
            .is_ok_and(|t| t.format("%H:%M").to_string() == time)
    })
}

pub(crate) fn selebro(venue: &Venue) -> bool {
    matches!(venue.id.as_str(), "meta-valley" | "holy-mountain")
}

// The two rooms share an origin, but never accept one room's links for the other.
fn selebro_event(venue: &Venue, url: &Url) -> bool {
    let index = match venue.id.as_str() {
        "meta-valley" => "https://selebro.co.jp/metavalley/schedule/",
        "holy-mountain" => "https://selebro.co.jp/holymountain/schedule/",
        _ => return false,
    };
    venue.schedule_url.as_str() == index
        && url
            .as_str()
            .strip_prefix(index)
            .and_then(|path| path.strip_suffix('/'))
            .is_some_and(|slug| {
                !slug.is_empty()
                    && slug
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_%".contains(&b))
                    && !slug.to_ascii_lowercase().contains("%2f")
            })
}

fn scraped_source(state: &VenueState, event: &Event) -> bool {
    event.source_url == crate::yose::source(&state.venue, &state.source_url, event.date)
        || selebro_event(&state.venue, &event.source_url)
        || crate::calendar::source(&state.venue, &event.source_url, event.date)
}

fn venue_source(venue: &Venue, url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && (url.origin() == venue.official_url.origin()
            || url.origin() == venue.schedule_url.origin())
}

fn read_json<T: DeserializeOwned>(file: File, limit: u64) -> io::Result<T> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    check_size(bytes.len() as u64, limit)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn check_size(size: u64, limit: u64) -> io::Result<()> {
    if size > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("JSON exceeds {limit} bytes"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
