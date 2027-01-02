use chrono::{NaiveTime, TimeDelta};
use common::scraper::{EventsByDate, ScrapedEvent, ScrapedSchedule};
use serde_json::{Value, json};
use tempfile::tempdir;

use super::*;
use crate::test_http::venue;

fn row() -> Value {
    json!({
        "venue_id": "synthetic", "title": "見本の会", "date": "2032-01-02",
        "time": "13:30", "performers": ["見本"], "program": ["演目"],
        "source_url": "https://a.invalid/final"
    })
}

fn load_manual(site: &Venue, rows: Value) -> io::Result<ManualEvents> {
    let dir = tempdir()?;
    let path = dir.path().join("manual.json");
    fs::write(&path, serde_json::to_vec(&rows)?)?;
    ManualEvents::read(&path, std::iter::once(site))
}

#[test]
fn merges_manual_facts_once_and_never_restores_deleted_rows_from_history() {
    let site = venue("https://a.invalid/");
    let mut duplicate = row();
    duplicate["title"] = json!("  昼席  ");
    duplicate["source_url"] = json!("https://a.invalid/manual");
    let mut past = row();
    past["date"] = json!("2031-12-31");
    let manual = load_manual(&site, json!([row(), row(), duplicate, past])).unwrap();
    let mixed = Snapshot::build(vec![(&site, shows(&site, "昼席"))], None, manual, midnight());
    assert_eq!(mixed.events.len(), 7);
    assert_eq!(
        mixed
            .events
            .iter()
            .filter(|e| e.origin == Origin::Manual)
            .count(),
        1
    );
    assert!(
        mixed
            .events
            .iter()
            .all(|e| e.source_url.as_str() == "https://a.invalid/final")
    );

    let dir = tempdir().unwrap();
    let path = dir.path().join("snapshot.json");
    mixed.write(&path).unwrap();
    let next = Snapshot::build(
        vec![(&site, Outcome::Failed)],
        Snapshot::read(&path).unwrap(),
        load_manual(&site, json!([])).unwrap(),
        midnight(),
    );
    assert_eq!(next.events.len(), 6);
    assert!(next.events.iter().all(|e| e.origin == Origin::Scraped));
}

#[test]
fn manual_rows_cannot_restore_removed_blocked_or_link_only_venues() {
    let mut site = venue("https://a.invalid/");
    let manual = load_manual(&site, json!([row()])).unwrap();
    let blocked = Snapshot::build(vec![(&site, Outcome::Blocked)], None, manual, midnight());
    assert!(blocked.events.is_empty());
    let manual = load_manual(&site, json!([row()])).unwrap();
    let retry = Snapshot::build(vec![(&site, Outcome::Failed)], Some(blocked), manual, midnight());
    assert!(retry.events.is_empty());
    assert_eq!(retry.venues[0].status, Status::Blocked);
    let mut removed = row();
    removed["venue_id"] = json!("removed");
    site.coverage = common::venue::Coverage::LinkOnly;
    let mut manual = load_manual(&site, json!([row(), removed])).unwrap();
    assert!(manual.take(&site.id).is_none());
    assert!(manual.take("removed").is_none());
}

#[test]
fn validates_manual_schema_dates_times_text_and_source_without_network_access() {
    let site = venue("https://a.invalid/");
    for (field, value) in [
        ("venue_id", json!(" ")),
        ("title", json!(" ")),
        ("title", json!("あ".repeat(257))),
        ("date", json!("2031-02-29")),
        ("date", json!("2032-1-02")),
        ("date", json!("0000-01-01")),
        ("time", json!("24:00")),
        ("time", json!("09:60")),
        ("time", json!("9:00")),
        ("performers", json!([""])),
        ("program", json!(["a\nb"])),
        ("source_url", json!("javascript:void(0)")),
        ("source_url", json!("blob:https://a.invalid/123")),
        ("source_url", json!("https://a.invalid@other.invalid/")),
        ("source_url", json!("https://user@a.invalid/")),
        ("source_url", json!("https://tickets.invalid/")),
        ("synopsis", json!("extra")),
        ("origin", json!("scraped")),
    ] {
        let mut invalid = row();
        invalid[field] = value;
        assert!(load_manual(&site, json!([row(), invalid])).is_err(), "{field}");
    }
    for field in [
        "venue_id",
        "title",
        "date",
        "performers",
        "program",
        "source_url",
    ] {
        let mut missing = row();
        missing.as_object_mut().unwrap().remove(field);
        assert!(load_manual(&site, json!([missing])).is_err(), "{field}");
    }
    for time in [json!("00:00"), json!("23:59"), Value::Null] {
        let mut valid = row();
        valid["time"] = time;
        valid["date"] = json!("2032-02-29");
        valid["title"] = json!("あ".repeat(256));
        assert!(load_manual(&site, json!([valid])).is_ok());
    }
}

#[test]
fn manual_x_sources_require_posts_from_the_configured_account() {
    let site = venue("https://x.com/sample");
    for (path, valid) in [
        ("sample/status/123", true),
        ("sample", false),
        ("other/status/123", false),
        ("sample/status/", false),
        ("sample/status/abc", false),
    ] {
        let mut post = row();
        post["source_url"] = json!(format!("https://x.com/{path}"));
        assert_eq!(load_manual(&site, json!([post])).is_ok(), valid, "{path}");
    }
}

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
                opening_date_only: false,
                performers: vec!["見本".into()],
                program: vec!["演目".into()],
                contact: None,
                price: None,
                sellers: Default::default(),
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
        ManualEvents::default(),
        midnight() - TimeDelta::seconds(1),
    )
}

#[test]
fn kadoza_validates_month_links_and_keeps_them_across_year_end() {
    let mut site = venue("https://www.shochikugeino.co.jp/kadoza_category/shinsaibashi/");
    site.id = "kadoza".into();
    let Outcome::Updated { schedule, .. } = shows(&site, "初席") else {
        unreachable!()
    };
    let fresh = Snapshot::build(
        vec![(
            &site,
            Outcome::Updated {
                schedule,
                source_url: site.schedule_url.clone(),
            },
        )],
        None,
        ManualEvents::default(),
        midnight() - TimeDelta::seconds(1),
    );
    assert_eq!(fresh.events[0].source_url.query(), Some("yearId=2031&monthId=12"));
    assert!(fresh.reusable_on(&site, "2031-12-31".parse().unwrap()));
    assert!(!fresh.reusable_on(&site, "2032-01-01".parse().unwrap()));
    let mut next = Snapshot::build(
        vec![(&site, Outcome::Failed)],
        Some(fresh),
        ManualEvents::default(),
        midnight(),
    );
    assert_eq!(next.events.len(), 6);
    assert_eq!(next.venues[0].status, Status::Stale);
    assert!(
        next.events
            .iter()
            .all(|e| e.source_url.query() == Some("yearId=2032&monthId=1"))
    );
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    next.write(&path).unwrap();
    Snapshot::check(&path).unwrap();
    next.events[0]
        .source_url
        .set_query(Some("yearId=2032&monthId=2"));
    next.write(&path).unwrap();
    assert!(Snapshot::check(&path).is_err());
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
        ManualEvents::default(),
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
        ManualEvents::default(),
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
    let current = Snapshot::build(
        vec![(&site, empty)],
        Some(previous(&site)),
        ManualEvents::default(),
        midnight(),
    );
    assert!(current.events.is_empty());
    assert_eq!(current.venues[0].status, Status::Fresh);
    assert_eq!(current.venues[0].last_success_at, Some(midnight()));
    let removed =
        Snapshot::build(vec![], Some(previous(&site)), ManualEvents::default(), midnight());
    assert!(removed.venues.is_empty() && removed.events.is_empty());
}

#[test]
fn same_day_yoshimoto_exports_retry_only_stale_halls() {
    let config: crate::config::Config =
        toml::from_str(include_str!("../../../butai.toml")).unwrap();
    let halls: Vec<_> = config
        .sites
        .values()
        .filter(|v| crate::yoshimoto::matches(v))
        .collect();
    assert_eq!(halls.len(), 5);
    let now = midnight();
    let day = tokyo_date(now);
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");

    for &hall in &halls {
        for history in [None, Some(previous(hall))] {
            let retained = history.is_some();
            let outcomes = halls
                .iter()
                .map(|&site| {
                    if site.id == hall.id {
                        (site, Outcome::Failed)
                    } else {
                        (site, shows(site, "今日"))
                    }
                })
                .collect();
            let snapshot = Snapshot::build(outcomes, history, ManualEvents::default(), now);
            snapshot.write(&path).unwrap();
            Snapshot::check(&path).unwrap();
            let restored = Snapshot::read(&path).unwrap().unwrap();
            assert_eq!(restored.events.iter().any(|e| e.venue_id == hall.id), retained);
            for &site in &halls {
                assert_eq!(restored.reusable_on(site, day), site.id != hall.id);
            }
            let recovered = Snapshot::build(
                vec![(hall, shows(hall, "再取得"))],
                Some(restored),
                ManualEvents::default(),
                now + TimeDelta::hours(1),
            );
            assert!(recovered.reusable_on(hall, day));
            assert!(!recovered.reusable_on(hall, day.succ_opt().unwrap()));
        }
        let blocked =
            Snapshot::build(vec![(hall, Outcome::Blocked)], None, ManualEvents::default(), now);
        assert!(blocked.reusable_on(hall, day));
        assert!(!blocked.reusable_on(hall, day.succ_opt().unwrap()));
    }
}

#[test]
fn repeat_calendar_exports_reuse_todays_attempt_without_refreshing_facts() {
    let mut site = venue("https://a.invalid/");
    site.id = "kadoza".into();
    let now = midnight();
    let day = tokyo_date(now);
    let mut old = Snapshot::build(
        vec![(&site, shows(&site, "見本"))],
        None,
        ManualEvents::default(),
        now,
    );
    assert!(old.reusable_on(&site, day));
    let count = old.events.len();
    old = Snapshot::build(
        vec![(&site, Outcome::Reuse)],
        Some(old),
        ManualEvents::default(),
        now + TimeDelta::hours(1),
    );
    assert_eq!(old.venues[0].status, Status::Fresh);
    assert_eq!(old.venues[0].last_success_at, Some(now));
    assert_eq!(old.events.len(), count);
    old.generated_at = now - TimeDelta::seconds(1);
    assert!(!old.reusable_on(&site, day));
    for (outcome, status) in [
        (Outcome::Failed, Status::Stale),
        (Outcome::Blocked, Status::Blocked),
    ] {
        let old = Snapshot::build(vec![(&site, outcome)], None, ManualEvents::default(), now);
        assert!(old.reusable_on(&site, day));
        let latest =
            Snapshot::build(vec![(&site, Outcome::Reuse)], Some(old), ManualEvents::default(), now);
        assert_eq!(latest.venues[0].status, status);
    }
    let old = Snapshot::build(vec![(&site, Outcome::Disabled)], None, ManualEvents::default(), now);
    assert!(!old.reusable_on(&site, day));
}

#[test]
fn refusal_and_disabled_collection_clear_history_even_after_a_later_failure() {
    let site = venue("https://a.invalid/");
    for (outcome, status) in [
        (Outcome::Blocked, Status::Blocked),
        (Outcome::Disabled, Status::Disabled),
    ] {
        let current = Snapshot::build(
            vec![(&site, outcome)],
            Some(previous(&site)),
            ManualEvents::default(),
            midnight(),
        );
        assert!(current.events.is_empty());
        assert_eq!(current.venues[0].status, status);
        assert!(current.venues[0].previously_succeeded);
        let retry = Snapshot::build(
            vec![(&site, Outcome::Failed)],
            Some(current),
            ManualEvents::default(),
            midnight(),
        );
        assert!(retry.events.is_empty());
        assert_eq!(retry.venues[0].last_success_at, None);
        assert!(retry.venues[0].previously_succeeded);
    }
}

#[test]
fn checks_published_snapshots_without_requiring_todays_catalog_or_any_events() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    let site = venue("https://a.invalid/");
    assert_eq!(Snapshot::check(&path).unwrap_err().kind(), io::ErrorKind::NotFound);
    let check = |value: &Value| {
        fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
        Snapshot::check(&path)
    };
    let valid = serde_json::to_value(previous(&site)).unwrap();
    check(&valid).unwrap();
    let mut empty = valid.clone();
    empty["events"] = json!([]);
    check(&empty).unwrap();
    empty["venues"] = json!([]);
    assert!(check(&empty).is_err());
    for (field, value) in [
        ("/generated_at", json!("invalid")),
        ("/venues", json!([valid["venues"][0], valid["venues"][0]])),
        ("/venues/0/lat", json!(91)),
        ("/venues/0/source_url", json!("https://other.invalid/")),
        ("/venues/0/last_success_at", Value::Null),
        ("/events", Value::Null),
        ("/events/0/venue_id", json!("unknown")),
        ("/events/0/source_url", json!("https://a.invalid/other")),
        ("/events/0/title", json!(" ")),
        ("/events/0/time", json!("24:00")),
    ] {
        let mut bad = valid.clone();
        *bad.pointer_mut(field).unwrap() = value;
        assert!(check(&bad).is_err(), "{field}");
    }
    for status in ["fresh", "stale", "manual", "blocked", "disabled"] {
        let mut value = valid.clone();
        value["venues"][0]["status"] = json!(status);
        value["events"].as_array_mut().unwrap().truncate(1);
        assert_eq!(check(&value).is_ok(), matches!(status, "fresh" | "stale"));
        value["events"][0]["origin"] = json!("manual");
        assert_eq!(check(&value).is_ok(), matches!(status, "fresh" | "stale" | "manual"));
    }
}

#[test]
fn only_cinemas_accept_canonical_posters_and_exports_require_fresh_enrichment() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    let mut value = serde_json::to_value(previous(&venue("https://a.invalid/"))).unwrap();
    let check = |value: &Value| {
        fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
        Snapshot::check(&path)
    };
    let base = "https://image.tmdb.org/t/p/w185/";
    value["events"][0]["poster_url"] = json!(format!("{base}Ab_1-2.jpg"));
    for category in ["yose", "comedy", "theater", "music", "cinema"] {
        value["venues"][0]["category"] = json!(category);
        assert_eq!(check(&value).is_ok(), category == "cinema");
    }
    let snapshot = Snapshot::read(&path).unwrap().unwrap();
    assert!(
        serde_json::to_value(snapshot).unwrap()["events"][0]
            .get("poster_url")
            .is_none()
    );
    for url in [
        "http://image.tmdb.org/t/p/w185/a.jpg",
        "https://image.tmdb.org.example.org/t/p/w185/a.jpg",
        "https://image.tmdb.org/t/p/w342/a.jpg",
        &format!("{base}../a.jpg"),
        &format!("{base}.jpg"),
        &format!("{base}a.jpg?x"),
        &format!("{base}{}.jpg", "a".repeat(129)),
    ] {
        value["events"][0]["poster_url"] = json!(url);
        assert!(check(&value).is_err(), "{url}");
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
    let current = Snapshot::build(
        vec![(&site, Outcome::Failed)],
        old,
        ManualEvents::default(),
        midnight(),
    );
    current.write(&path).unwrap();
    let saved = Snapshot::read(&path).unwrap().unwrap();
    assert_eq!(saved.events.len(), 6);
    assert_eq!(saved.venues[0].status, Status::Stale);
    assert_eq!(saved.events[0].source_url.as_str(), "https://a.invalid/final");
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

    fs::write(&path, b"{").unwrap();
    assert!(Snapshot::read(&path).is_err());
    assert!(Snapshot::check(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{");
    assert!(check_size(MAX_SNAPSHOT, MAX_SNAPSHOT).is_ok());
    File::create(&path)
        .unwrap()
        .set_len(MAX_SNAPSHOT + 1)
        .unwrap();
    assert!(Snapshot::read(&path).is_err());
    assert!(Snapshot::check(&path).is_err());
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
    let snapshot = Snapshot::build(vec![], None, ManualEvents::default(), midnight());
    assert!(snapshot.write(&path).is_err());
    drop(lock);
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn selebro_keeps_only_its_own_event_links_on_reuse_and_failure() {
    let config: crate::config::Config =
        toml::from_str(include_str!("../../../butai.toml")).unwrap();
    let sites: Vec<_> = config.sites.values().filter(|v| selebro(v)).collect();
    assert_eq!(sites.len(), 2);
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    for site in sites {
        assert!(site.allows_fetch());
        assert_eq!(site.category, Category::Music);
        let Outcome::Updated { mut schedule, .. } = shows(site, "演奏会") else {
            unreachable!()
        };
        let link = site.schedule_url.join("winter-2/").unwrap();
        for day in &mut schedule.events_by_date {
            day.events[0].details_url = Some(link.to_string());
        }
        let updated = Outcome::Updated {
            schedule,
            source_url: site.schedule_url.clone(),
        };
        let mut snapshot =
            Snapshot::build(vec![(site, updated)], None, ManualEvents::default(), midnight());
        for outcome in [Outcome::Reuse, Outcome::Failed] {
            assert!(snapshot.reusable_on(site, tokyo_date(midnight())));
            assert!(!snapshot.reusable_on(site, tokyo_date(midnight()).succ_opt().unwrap()));
            snapshot.write(&path).unwrap();
            Snapshot::check(&path).unwrap();
            snapshot = Snapshot::build(
                vec![(site, outcome)],
                Snapshot::read(&path).unwrap(),
                ManualEvents::default(),
                midnight(),
            );
            assert_eq!(snapshot.events.len(), 6);
            for row in &snapshot.events {
                assert_eq!(
                    row.source_url,
                    if row.time.is_none() {
                        link.clone()
                    } else {
                        site.schedule_url.clone()
                    }
                );
            }
        }
        for bad in [
            "../other/",
            "foo/bar/",
            "foo%2fbar/",
            "show/?ticket",
            "https://tickets.invalid/",
            "https://selebro.co.jp/other/schedule/winter/",
        ] {
            snapshot.events[0].source_url = site.schedule_url.join(bad).unwrap();
            snapshot.write(&path).unwrap();
            assert!(Snapshot::check(&path).is_err());
        }
    }
}

#[test]
fn calendars_reuse_only_success_or_refusal_and_limit_detail_links() {
    let config: crate::config::Config =
        toml::from_str(include_str!("../../../butai.toml")).unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().join("stage.json");
    let today = tokyo_date(midnight());
    for (id, detail) in [
        ("minamiza", "/play/schedules/detail/snow/"),
        ("umegei", "/"),
        ("hyogo-pac", "/contents_parts/ConcertDetail.aspx?kid=23&sid=003"),
        ("festival-hall", "/events/123/"),
        ("nara100", "/calendar/s_event3.html"),
        ("zepp-namba", "single/?rid=123"),
        ("zepp-osaka-bayside", "single/?rid=42"),
        ("bigcat", "/2032/1"),
        ("janus", "/schedule/2032-01/"),
        ("takutaku", "?date=2032-01-01"),
        ("kyoto-muse", "?year=2032&month=01"),
        ("chicken-george", "/schedule/2032-01/"),
    ] {
        let site = config.sites.values().find(|v| v.id == id).unwrap();
        let Outcome::Updated { mut schedule, .. } = shows(site, "冬の会") else {
            unreachable!()
        };
        let url = site.schedule_url.join(detail).unwrap();
        for day in &mut schedule.events_by_date {
            day.events[0].details_url = Some(detail.into());
        }
        let updated = Outcome::Updated {
            schedule,
            source_url: site.schedule_url.clone(),
        };
        let mut snapshot =
            Snapshot::build(vec![(site, updated)], None, ManualEvents::default(), midnight());
        for outcome in [Outcome::Reuse, Outcome::Failed, Outcome::Blocked] {
            snapshot.write(&path).unwrap();
            Snapshot::check(&path).unwrap();
            assert_eq!(snapshot.events.len(), 6);
            assert_eq!(
                snapshot.reusable_on(site, today),
                snapshot.venues[0].status == Status::Fresh
            );
            assert!(!snapshot.reusable_on(site, today.succ_opt().unwrap()));
            for event in &snapshot.events {
                assert_eq!(
                    &event.source_url,
                    if event.time.is_none() {
                        &url
                    } else {
                        &site.schedule_url
                    }
                );
            }
            snapshot = Snapshot::build(
                vec![(site, outcome)],
                Some(snapshot),
                ManualEvents::default(),
                midnight(),
            );
        }
        assert!(snapshot.reusable_on(site, today));
        assert!(snapshot.events.is_empty());
        for bad in [
            "/ticket/",
            "/hall/other/schedule/single/?rid=5",
            "single/?rid=3&other=1",
            "/schedule/2032/01/02/1500",
            "/schedule/2032-02/",
            "https://tickets.invalid/",
            "/calendar/s_event4.html",
            "/events/123/?sale",
            "/play/schedules/detail/a%2Fb/",
            "/contents_parts/ConcertDetail.aspx?kid=1&sid=2&extra=3",
        ] {
            assert!(!crate::calendar::source(
                site,
                &site.schedule_url.join(bad).unwrap(),
                today
            ));
        }
    }
}

#[test]
fn seller_facts_survive_dedup_and_stale_recovery_without_replacing_the_venue_source() {
    let site = venue("https://a.invalid/");
    let mut outcome = shows(&site, "見本");
    let Outcome::Updated { schedule, .. } = &mut outcome else {
        unreachable!()
    };
    let events = &mut schedule.events_by_date[1].events;
    events[1]
        .sellers
        .links
        .push("https://pia.jp/show/1".parse().unwrap());
    events[2].sellers.l_codes.push("01234".into());
    let snapshot =
        Snapshot::build(vec![(&site, outcome)], None, ManualEvents::default(), midnight());
    let dir = tempdir().unwrap();
    let path = dir.path().join("schedule.json");
    snapshot.write(&path).unwrap();
    Snapshot::check(&path).unwrap();
    let stale = Snapshot::build(
        vec![(&site, Outcome::Failed)],
        Snapshot::read(&path).unwrap(),
        ManualEvents::default(),
        midnight(),
    );
    let show = stale.events.iter().find(|e| !e.sellers.is_empty()).unwrap();
    assert_eq!(show.source_url.as_str(), "https://a.invalid/final");
    assert_eq!(show.sellers.links[0].as_str(), "https://pia.jp/show/1");
    assert_eq!(show.sellers.l_codes, ["01234"]);
    for invalid in [
        json!({"links":["https://pia.jp.invalid/event"]}),
        json!({"p_codes":["12345"]}),
        json!({"l_codes":["12-34"]}),
    ] {
        let mut data = serde_json::to_value(&stale).unwrap();
        data["events"][0]["sellers"] = invalid;
        fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(Snapshot::check(&path).is_err());
    }
}
