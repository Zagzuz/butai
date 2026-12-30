use chrono::{NaiveTime, TimeDelta};
use common::scraper::{EventsByDate, ScrapedEvent, ScrapedSchedule};
use tempfile::tempdir;

use super::*;
use crate::test_http::venue;

fn midnight() -> DateTime<Utc> {
    "2031-12-31T15:00:00Z".parse().unwrap()
}

fn shows(site: &Venue, title: &str) -> Outcome {
    let source_url = site.schedule_url.join("/final").unwrap();
    let mut schedule = ScrapedSchedule::default();
    for date in ["2031-12-31", "2032-01-01", "2032-01-02"] {
        let events = [None, Some(13), Some(13), Some(15)]
            .map(|hour| ScrapedEvent {
                venue_id: site.id.clone(),
                name: title.into(),
                title: Some(title.into()),
                source_url: source_url.to_string(),
                starts_at: hour.and_then(|h| NaiveTime::from_hms_opt(h, 30, 0)),
                performers: vec!["見本".into()],
                program: vec!["演目".into()],
                contact: None,
                price: None,
                details_url: Some("https://tickets.invalid/".into()),
            })
            .into();
        schedule.events_by_date.push(EventsByDate {
            date: date.parse().unwrap(),
            events,
        });
    }
    Outcome::Updated {
        schedule,
        source_url,
    }
}

fn previous(site: &Venue) -> Snapshot {
    Snapshot::build(
        vec![(site, shows(site, "前回"))],
        None,
        midnight() - TimeDelta::seconds(1),
    )
}

#[test]
fn stale_survives_repeated_failures_while_other_venues_refresh() {
    let a = venue("https://a.invalid/");
    let mut b = venue("https://b.invalid/");
    b.id = "other".into();
    let old = previous(&a);
    assert_eq!(old.events.len(), 9);
    let first = old.generated_at;
    let current = Snapshot::build(
        vec![(&b, shows(&b, "新着")), (&a, Outcome::Failed)],
        Some(old),
        midnight(),
    );
    assert_eq!(current.events.len(), 12);
    assert_eq!(current.venues[0].status, Status::Fresh);
    assert_eq!(current.venues[0].last_success_at, Some(midnight()));
    assert_eq!(current.venues[1].status, Status::Stale);
    assert_eq!(current.venues[1].last_success_at, Some(first));
    for event in &current.events {
        assert_eq!(
            event.title,
            if event.venue_id == a.id {
                "前回"
            } else {
                "新着"
            }
        );
        assert!(event.date >= "2032-01-01".parse().unwrap());
    }
    let next = Snapshot::build(
        vec![(&a, Outcome::Failed)],
        Some(current),
        midnight() + TimeDelta::days(1),
    );
    assert_eq!(next.venues.len(), 1);
    assert_eq!(next.venues[0].last_success_at, Some(first));
    assert_eq!(next.events.len(), 3);
    assert!(next.events.iter().all(|e| e.venue_id == a.id));
    assert_eq!(next.events[0].time, None);
    assert_eq!(next.events[1].time.as_deref(), Some("13:30"));
    assert_eq!(next.events[2].time.as_deref(), Some("15:30"));
}

#[test]
fn confirmed_empty_replaces_events_and_removal_drops_the_pin() {
    let site = venue("https://a.invalid/");
    let empty = Outcome::Updated {
        schedule: ScrapedSchedule::default(),
        source_url: site.schedule_url.clone(),
    };
    let current = Snapshot::build(vec![(&site, empty)], Some(previous(&site)), midnight());
    assert!(current.events.is_empty());
    assert_eq!(current.venues[0].status, Status::Fresh);
    assert_eq!(current.venues[0].last_success_at, Some(midnight()));
    let removed = Snapshot::build(vec![], Some(previous(&site)), midnight());
    assert!(removed.venues.is_empty() && removed.events.is_empty());
}

#[test]
fn refusal_and_disabled_collection_clear_history_even_after_a_later_failure() {
    let site = venue("https://a.invalid/");
    for (outcome, status) in [
        (Outcome::Blocked, Status::Blocked),
        (Outcome::Disabled, Status::Disabled),
    ] {
        let current = Snapshot::build(vec![(&site, outcome)], Some(previous(&site)), midnight());
        assert!(current.events.is_empty());
        assert_eq!(current.venues[0].status, status);
        let retry = Snapshot::build(vec![(&site, Outcome::Failed)], Some(current), midnight());
        assert!(retry.events.is_empty());
        assert_eq!(retry.venues[0].last_success_at, None);
    }
}

#[test]
fn replaces_a_complete_file_and_rejects_damaged_or_oversized_history() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data/schedule.json");
    assert!(Snapshot::read(&path).unwrap().is_none());
    let site = venue("https://a.invalid/");
    previous(&site).write(&path).unwrap();
    let old = Snapshot::read(&path).unwrap();
    let current = Snapshot::build(vec![(&site, Outcome::Failed)], old, midnight());
    current.write(&path).unwrap();
    let saved = Snapshot::read(&path).unwrap().unwrap();
    assert_eq!(saved.events.len(), 6);
    assert_eq!(saved.venues[0].status, Status::Stale);
    assert_eq!(saved.events[0].source_url.as_str(), "https://a.invalid/final");
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

    fs::write(&path, b"{").unwrap();
    assert!(Snapshot::read(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{");
    assert!(check_size(MAX_SNAPSHOT).is_ok());
    File::create(&path)
        .unwrap()
        .set_len(MAX_SNAPSHOT + 1)
        .unwrap();
    assert!(Snapshot::read(&path).is_err());
}

#[cfg(windows)]
#[test]
fn failed_windows_replacement_keeps_the_previous_file() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    fs::write(&path, b"previous").unwrap();
    let lock = File::options()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let snapshot = Snapshot::build(vec![], None, midnight());
    assert!(snapshot.write(&path).is_err());
    drop(lock);
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
