//! The published JSON is also the previous run's recovery state.
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::Path,
};

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use common::venue::Venue;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use url::Url;

use crate::engine::Outcome;

const MAX_SNAPSHOT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct Snapshot {
    generated_at: DateTime<Utc>,
    venues: Vec<VenueState>,
    events: Vec<Event>,
}

#[derive(Deserialize, Serialize)]
struct VenueState {
    #[serde(flatten)]
    venue: Venue,
    source_url: Url,
    status: Status,
    last_success_at: Option<DateTime<Utc>>,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Fresh,
    Stale,
    Blocked,
    Disabled,
}

#[derive(Deserialize, Serialize)]
struct Event {
    venue_id: String,
    title: String,
    date: NaiveDate,
    time: Option<String>,
    performers: Vec<String>,
    program: Vec<String>,
    source_url: Url,
}

impl Event {
    fn key(&self) -> (NaiveDate, Option<&str>, &str, &str) {
        (self.date, self.time.as_deref(), &self.venue_id, &self.title)
    }
}

impl Snapshot {
    pub fn build(
        outcomes: Vec<(&Venue, Outcome)>,
        previous: Option<Self>,
        generated_at: DateTime<Utc>,
    ) -> Self {
        let today = generated_at
            .with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap())
            .date_naive();
        let mut prior = HashMap::new();
        let mut retained = HashMap::<String, Vec<Event>>::new();
        if let Some(snapshot) = previous {
            for state in snapshot.venues {
                prior.insert(state.venue.id.clone(), state);
            }
            for event in snapshot.events {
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
            let mut state = VenueState {
                venue: venue.clone(),
                source_url: venue.schedule_url.clone(),
                status: Status::Disabled,
                last_success_at: None,
            };
            match outcome {
                Outcome::Disabled => {}
                Outcome::Blocked => state.status = Status::Blocked,
                Outcome::Failed => {
                    state.status = Status::Stale;
                    if let Some(old) = prior.remove(&venue.id)
                        && matches!(old.status, Status::Fresh | Status::Stale)
                        && old.last_success_at.is_some()
                        && old.venue.schedule_url == venue.schedule_url
                        && old.venue.official_url == venue.official_url
                        && venue_source(venue, &old.source_url)
                    {
                        state.last_success_at = old.last_success_at;
                        state.source_url = old.source_url;
                        if let Some(rows) = retained.remove(&venue.id) {
                            events.extend(
                                rows.into_iter()
                                    .filter(|e| e.source_url == state.source_url),
                            );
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
                                venue_id: venue.id.clone(),
                                title: show.title.unwrap_or(show.name),
                                date: day.date,
                                time: show.starts_at.map(|t| t.format("%H:%M").to_string()),
                                performers: show.performers,
                                program: show.program,
                                source_url: state.source_url.clone(),
                            });
                        }
                    }
                }
            }
            venues.push(state);
        }
        events.retain(|event| event.date >= today);
        events.sort_by(|a, b| a.key().cmp(&b.key()));
        events.dedup_by(|a, b| a.key() == b.key());
        Self {
            generated_at,
            venues,
            events,
        }
    }

    pub fn read(path: &Path) -> io::Result<Option<Self>> {
        let file = match File::open(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        let mut bytes = Vec::new();
        file.take(MAX_SNAPSHOT + 1).read_to_end(&mut bytes)?;
        check_size(bytes.len() as u64)?;
        Ok(Some(serde_json::from_slice(&bytes)?))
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
        check_size(temp.as_file().metadata()?.len())?;
        temp.as_file().sync_all()?;
        // Same-directory replacement, including MoveFileExW on Windows.
        // Never unlink the previous schedule before the replacement succeeds.
        temp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }
}

fn venue_source(venue: &Venue, url: &Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && (url.origin() == venue.official_url.origin()
            || url.origin() == venue.schedule_url.origin())
}

fn check_size(size: u64) -> io::Result<()> {
    if size > MAX_SNAPSHOT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "schedule exceeds 16 MiB"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
