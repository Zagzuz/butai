use std::{collections::BTreeMap, time::Duration};

use butai_protocol::protos::scout::butai_scout_client::ButaiScoutClient;
use common::{
    scraper::{EventsByDate, ScrapeResult, ScrapedSchedule},
    venue::Venue,
};
use futures::future::join_all;
use humantime::format_duration;
use scraper::{context::ScraperContext, site::HanjoteiSlot};
use tokio::{
    select,
    time::{MissedTickBehavior, interval},
};
use tonic::transport::Channel;
use tracing::{debug, error, info, warn};

use crate::{
    browser::{BrowserHandle, BrowserResult},
    config::{Config, SiteKey},
    consts::VERSION,
    error::Error,
    export::{ManualEvents, Snapshot},
    fetch::{Fetcher, Stop},
    opts::{Command, Opts},
    scraper::{AnyScraper, ScraperMap, build_scrapers, needs_browser},
    site::ScraperKind,
    utils, yoshimoto,
};

// TODO: move to opts
const CONFIG_PATH: &str = "butai.toml";

pub(super) struct Engine;

impl Engine {
    pub(super) async fn start(opts: Opts) -> Result<(), Error> {
        if let Some(Command::CheckSnapshot { path }) = &opts.command {
            return Snapshot::check(path).map_err(|source| Error::InvalidSnapshot {
                path: path.clone(),
                source,
            });
        }
        info!("Starting Butai Engine v{VERSION}...");

        info!("Loading configuration...");
        let config: Config = toml::from_slice(
            &tokio::fs::read(CONFIG_PATH)
                .await
                .map_err(Error::ReadConfig)?,
        )
        .map_err(Error::InvalidConfig)?;
        info!("Configuration loaded, {} websites in total", config.sites.len());
        Self::run(opts, config).await
    }

    async fn run(opts: Opts, config: Config) -> Result<(), Error> {
        let fetcher = Fetcher::new(config.sites.values())?;
        let scout = ButaiScoutClient::new(Channel::builder(opts.scout_uri()).connect_lazy());
        let local_scout =
            matches!(opts.scout_uri().host(), Some("127.0.0.1" | "[::1]" | "localhost"))
                .then(|| scout.clone());
        let mut browser = if config.sites.values().any(needs_browser) {
            Some(BrowserHandle::new(opts.browser).await?)
        } else {
            None
        };
        let worker = Worker {
            config,
            local_scout,
            scrapers: build_scrapers(
                &ScraperContext { scout },
                browser.as_ref().map(BrowserHandle::browser),
            ),
            fetcher,
        };

        let result = if let Some(Command::Export { output, manual }) = opts.command {
            worker.export(output, manual).await
        } else {
            select! {
                biased;
                _ = utils::shutdown_signal() => info!("Engine got a shutdown signal"),
                _ = Self::analyze(opts.interval, &worker) => error!("Engine analyzer finished unexpectedly"),
                ret = async { browser.as_mut().unwrap().watch().await }, if browser.is_some() => {
                    match ret {
                        Ok(BrowserResult::Cancelled) => {},
                        Ok(BrowserResult::Exhausted) => error!("Browser event stream exhausted!"),
                        Err(err) => error!(?err, "Browser event task failed"),
                    }
                }
            }
            Ok(())
        };
        drop(worker);
        if let Some(handle) = browser {
            handle.cancel().await;
        }
        result
    }

    async fn analyze(scrape_interval: Duration, worker: &Worker) {
        let mut i = interval(scrape_interval);
        i.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut last_day = None;

        loop {
            i.tick().await;
            info!("Scraping initiated");

            let day = crate::export::tokyo_date(chrono::Utc::now());
            worker.collect(|_| last_day == Some(day)).await;
            last_day = Some(day);
            info!(
                "Scraping finished, sleeping for {}...",
                format_duration(scrape_interval)
            );
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Disabled,
    Reuse,
    Blocked,
    Failed,
    Updated {
        schedule: ScrapedSchedule,
        source_url: url::Url,
    },
}

impl Outcome {
    fn stopped(reason: Stop) -> Self {
        if reason.is_refusal() {
            Self::Blocked
        } else {
            Self::Failed
        }
    }
}

struct Worker {
    config: Config,
    scrapers: ScraperMap,
    local_scout: Option<ButaiScoutClient<Channel>>,
    fetcher: Fetcher,
}

impl Worker {
    async fn export(
        &self,
        output: std::path::PathBuf,
        manual: std::path::PathBuf,
    ) -> Result<(), Error> {
        let manual = ManualEvents::read(&manual, self.config.sites.values()).map_err(|source| {
            Error::Manual {
                path: manual,
                source,
            }
        })?;
        let export_error = |source| Error::Export {
            path: output.clone(),
            source,
        };
        let previous = Snapshot::read(&output).map_err(export_error)?;
        let today = crate::export::tokyo_date(chrono::Utc::now());
        let tickets = crate::export::tickets::collect(
            &self.fetcher,
            self.config.sites.values(),
            previous.as_ref(),
            today,
        );
        let venues = self.collect(|venue| {
            previous
                .as_ref()
                .is_some_and(|old| old.reusable_on(venue, today))
        });
        let (outcomes, batch) = tokio::join!(venues, tickets);
        let mut snapshot = Snapshot::build(outcomes, previous, manual, chrono::Utc::now());
        batch.apply(&mut snapshot);
        snapshot.write(&output).map_err(export_error)?;
        info!(path = %output.display(), "Exported schedule");
        Ok(())
    }

    async fn collect(&self, reuse_today: impl Fn(&Venue) -> bool) -> Vec<(&Venue, Outcome)> {
        let shared = crate::yose::Calendar::default();
        let today = crate::export::tokyo_date(chrono::Utc::now());
        // Keep config order regardless of which host answers first.
        join_all(self.config.sites.iter().map(|(key, venue)| {
            let shared = &shared;
            let calendar = crate::yose::calendar(venue).is_some();
            let reuse = venue.allows_fetch()
                && (yoshimoto::matches(venue)
                    || calendar
                    || crate::export::selebro(venue)
                    || crate::calendar::matches(venue))
                && reuse_today(venue);
            async move {
                let outcome = if crate::fany::dedicated(venue) {
                    // These rooms share one export-wide FANY search.
                    Outcome::Disabled
                } else if reuse {
                    Outcome::Reuse
                } else if (calendar || crate::calendar::matches(venue)) && venue.allows_fetch() {
                    let result = if calendar {
                        shared.collect(&self.fetcher, venue, today).await
                    } else {
                        crate::calendar::collect(&self.fetcher, venue, today).await
                    };
                    match result {
                        Ok(schedule) => Outcome::Updated {
                            schedule,
                            source_url: venue.schedule_url.clone(),
                        },
                        Err(reason) => {
                            warn!(venue = %venue.id, ?reason, "Skipping calendar");
                            Outcome::stopped(reason)
                        }
                    }
                } else {
                    self.run(key).await
                };
                (venue, outcome)
            }
        }))
        .await
    }

    async fn run(&self, key: SiteKey) -> Outcome {
        // TODO: Deescalate after 1000 stable scrapes

        let venue = &self.config.sites[key];
        if !venue.allows_fetch() {
            return Outcome::Disabled;
        }
        if yoshimoto::matches(venue) {
            let Some(scout) = &self.local_scout else {
                warn!(venue = %venue.id, "Rendering requires loopback Scout");
                return Outcome::Failed;
            };
            return yoshimoto::collect(venue, &self.fetcher, scout).await;
        }
        let url = &venue.schedule_url;
        let Some(scraper) = self.scrapers.get(venue.id.as_str()) else {
            // TODO: Universal scraper fallback
            warn!(%url, "Unsupported website, skipping...");
            return Outcome::Failed;
        };
        // Authorize and fetch once. No fallback can retry a refused page or
        // navigate to a different URL behind the engine's back.
        let document = match self
            .fetcher
            .schedule(venue, scraper.schedule_url(venue))
            .await
        {
            Ok(document) => document,
            Err(reason) => {
                warn!(venue = %venue.id, ?reason, "Skipping schedule");
                return Outcome::stopped(reason);
            }
        };
        let mut hints = self.config.hints.read().await[key];
        let mut kind = if scraper.html_only() {
            ScraperKind::Script
        } else {
            hints.scraper.unwrap_or(ScraperKind::Ghost)
        };

        let outcome = loop {
            debug!(%url, ?kind, ?hints, "Attempting scraping...");
            let scrape_result = scraper.scrape(venue, kind, &document).await;

            match scrape_result {
                ScrapeResult::Ok(mut data) => {
                    if matches!(scraper, AnyScraper::Hanjotei(_)) {
                        data = match self.complete_hanjotei(venue, data).await {
                            Ok(schedule) => schedule,
                            Err((slot, reason)) => {
                                warn!(%url, ?slot, ?reason, "Skipping incomplete Hanjotei schedule");
                                hints.stable_count = 0;
                                break Outcome::stopped(reason);
                            }
                        };
                    }
                    hints.scraper.replace(kind);
                    hints.stable_count = hints.stable_count.saturating_add(1);
                    debug!(%url, ?kind, dates = data.events_by_date.len(), "Scraping succeeded");
                    break Outcome::Updated {
                        schedule: data,
                        source_url: document.url,
                    };
                }
                ScrapeResult::Unsupported => {
                    if scraper.html_only() || !kind.elevate() {
                        warn!(%url, "No scraper implementations found, skipping...");
                        hints.stable_count = 0;
                        // TODO: Universal scraper fallback
                        break Outcome::Failed;
                    }
                }
                ScrapeResult::Error => {
                    error!(%url, ?kind, "Scraper failed");
                    hints.stable_count = 0;
                    if scraper.html_only() || !kind.elevate() {
                        error!(%url, "Every implemented scraper failed, skipping...");
                        // TODO: Universal scraper fallback
                        break Outcome::Failed;
                    }
                }
            }
        };

        self.config.hints.write().await.insert(key, hints);
        outcome
    }

    async fn complete_hanjotei(
        &self,
        venue: &Venue,
        daytime: ScrapedSchedule,
    ) -> Result<ScrapedSchedule, (HanjoteiSlot, Stop)> {
        let mut days = BTreeMap::new();
        let mut merge = |slot: &str, schedule: ScrapedSchedule| {
            let mut shows = 0;
            for day in schedule.events_by_date {
                shows += day.events.len();
                days.entry(day.date)
                    .or_insert_with(Vec::new)
                    .extend(day.events);
            }
            info!(slot, shows, "Parsed Hanjotei tab");
        };
        merge("day", daytime);
        for slot in HanjoteiSlot::ALL {
            let body = self
                .fetcher
                .hanjotei_slot(venue, slot)
                .await
                .map_err(|reason| (slot, reason))?;
            let schedule = slot.parse(&body, venue).ok_or((slot, Stop::InvalidBody))?;
            merge(slot.slug(), schedule);
        }

        // Match the export key, keeping the first billing on an exact tie.
        let events_by_date = days
            .into_iter()
            .map(|(date, mut events)| {
                events.sort_by(|a, b| (a.starts_at, &a.title).cmp(&(b.starts_at, &b.title)));
                events.dedup_by(|later, first| {
                    if later.starts_at != first.starts_at || later.title != first.title {
                        return false;
                    }
                    first.sellers.merge(&later.sellers);
                    true
                });
                EventsByDate { date, events }
            })
            .collect();
        Ok(ScrapedSchedule { events_by_date })
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use tokio::net::TcpListener;

    use super::*;
    use crate::test_http::{check_requests, check_with_slots, redirect, response, server};

    const DAY: &str = include_str!("../../scraper/tests/fixtures/hanjotei-synthetic.html");
    const EMPTY: &str = r#""まだ記事はありません""#;
    const GETS: &[&str] = &["/robots.txt", "/shows"];
    const SLOTS: &[&str] = &["morning", "night", "itsuya"];

    fn tab(slot: &str, title: &str, time: &str) -> String {
        let row = serde_json::json!({
            "slug":slot, "date":"2099-01-01", "month":"1", "day":"1", "title":title,
            "content": format!("<p>桂見本「星空」／月亭例子</p><p>開演：{time}</p>"),
            "url":"https://other.invalid/"
        });
        response(200, &serde_json::json!([row, row]).to_string())
    }

    fn plain_fixture(id: &str, tomorrow: chrono::NaiveDate) -> String {
        let date = tomorrow.format("%m/%d");
        match id {
            "nanagei" => format!(
                r#"<div id="jyoueiyotei"><h2>上映予定</h2>
            <div class="side-box"><p class="inner_day">{date}～</p><p>朝</p></div></div>"#
            ),
            "theater-seven" => format!(
                r#"<div class="content_area nakami"><ul>
            <li><p class="itiran_day">{date}</p><p class="itiran_title">昼</p></li></ul></div>"#
            ),
            "meta-valley" | "holy-mountain" => format!(
                r#"<div class="scheduleList"><div class="box"><a>
                <div class="dateCard"><p class="date01">{}</p><p class="date02">{}</p></div>
                <p class="event_title01">演奏会</p></a></div></div>"#,
                tomorrow.format("%m.%d"),
                tomorrow.format("%a")
            ),
            "kyoto-cinema" => format!(
                r#"<ul class="main-movie-tab"><li>{}</li></ul>
            <ul class="main-movie-content"><li class="main-movie-content-once">
            <div class="main-movie"><div class="main-movie-once">
            <h2 class="main-movie-title">夕</h2><div class="main-movie-body">
            <table><tr><td>16:00</td></tr></table></div></div></div></li></ul>"#,
                tomorrow.format("%m.%d")
            ),
            "uplink-kyoto" => format!(
                r#"<div class="list-calendar-wrap" id="{}">
            <ul class="list-calendar"><li><h1 class="list-calendar-heading">夜</h1>
            <p class="list-calendar-date">19:00</p></li></ul></div>"#,
                tomorrow.format("%Y%m%d")
            ),
            _ => panic!("missing loopback fixture for enabled venue"),
        }
    }

    #[tokio::test]
    async fn one_shot_collects_the_enabled_catalog_and_manual_file_without_a_browser() {
        let fixture = DAY.replace("2031", "2098").replace("2032", "2099");
        let (site, requests) = server(vec![
            response(404, ""),
            response(200, &fixture),
            tab("morning", "朝の会", "午前10時"),
            tab("night", "星の会", "午後6時30分"),
            tab("itsuya", "月の会", "21:45"),
        ])
        .await;
        let hidden = r#"<div id="monthList"><ul>
            <li class="noPlan is-hide">現在決まっている予定はありません。</li>
            </ul></div>"#;
        let (kirakukan, hidden_requests) =
            server(vec![response(404, ""), response(200, hidden)]).await;
        let (demachiza, blocked_requests) =
            server(vec![response(200, "User-agent: *\nDisallow: /shows")]).await;
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let tokyo = chrono::FixedOffset::east_opt(9 * 3600).unwrap();
        let tomorrow = chrono::Utc::now()
            .with_timezone(&tokyo)
            .date_naive()
            .succ_opt()
            .unwrap();
        let association_page =
            include_str!("../../scraper/tests/fixtures/association-synthetic.html")
                .replace("2031年12月25日", &tomorrow.format("%Y年%m月%d日").to_string());
        let (association, association_requests) =
            server(vec![response(404, ""), response(200, &association_page)]).await;
        let today = tomorrow.pred_opt().unwrap();
        let next = today.checked_add_months(chrono::Months::new(1)).unwrap();
        let page = |day: chrono::NaiveDate| {
            response(
                200,
                &format!(
                    r#"<div class="month-nav"><p class="year">{}</p><div class="this-month">{}</div></div>
            <ul class="event-list"><li><p class="event-data">{}</p>
            <h3 class="event-title">見本</h3></li></ul>"#,
                    day.format("%Y"),
                    day.format("%m"),
                    day.format("%m.%d")
                ),
            )
        };
        let (kadoza, kadoza_requests) =
            server(vec![response(404, ""), page(today), page(next)]).await;
        let mut plain_sites = Vec::new();
        let mut calendar_sites = Vec::new();
        for venue in config.sites.values_mut().filter(|v| v.allows_fetch()) {
            if crate::fany::dedicated(venue) {
                venue.fetch_enabled = false;
                continue;
            }
            if yoshimoto::matches(venue) {
                continue; // The non-loopback Scout below must fail before any HTTP request.
            }
            let local = match venue.id.as_str() {
                "hanjotei" => &site,
                "kirakukan" => &kirakukan,
                "demachiza" => &demachiza,
                "kadoza" => &kadoza,
                _ if crate::yose::calendar(venue).is_some() => &association,
                id if crate::calendar::matches(venue) => {
                    let (local, requests) =
                        server(vec![response(200, "User-agent: *\nDisallow: /")]).await;
                    calendar_sites.push((id.to_owned(), local, requests));
                    &calendar_sites.last().unwrap().1
                }
                id => {
                    let html = plain_fixture(id, tomorrow);
                    let (local, requests) =
                        server(vec![response(404, ""), response(200, &html)]).await;
                    plain_sites.push((id.to_owned(), local, requests));
                    &plain_sites.last().unwrap().1
                }
            };
            venue.schedule_url = local.schedule_url.clone();
            venue.official_url = local.official_url.clone();
        }
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out.json");
        let manual = dir.path().join("manual.json");
        std::fs::write(
            &manual,
            r#"[{
            "venue_id": "waratei", "title": "見本の会", "date": "2099-01-02",
            "performers": [], "program": [], "source_url": "https://x.com/yu_luo80998/status/123"
        }]"#,
        )
        .unwrap();
        let opts = Opts::parse_from([
            "engine",
            "--chrome-path",
            "nonexistent-chromium",
            "--scout-host",
            "offline.invalid",
            "export",
            "--output",
            output.to_str().unwrap(),
            "--manual",
            manual.to_str().unwrap(),
        ]);
        Engine::run(opts, config).await.unwrap();
        check_with_slots(requests, GETS, SLOTS);
        check_requests(hidden_requests, &["/robots.txt", "/shows"]);
        check_requests(blocked_requests, &["/robots.txt"]);
        check_requests(association_requests, GETS);
        let path = |day: chrono::NaiveDate| day.format("/shows?yearId=%Y&monthId=%-m").to_string();
        check_requests(kadoza_requests, &["/robots.txt", &path(today), &path(next)]);
        Snapshot::check(&output).unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap();
        let venues = json["venues"].as_array().unwrap();
        assert_eq!(venues.len(), 74);
        let find = |id: &str| venues.iter().find(|v| v["id"] == id).unwrap();
        for id in [
            "ngk",
            "manzai-gekijyo",
            "morinomiya-manzai",
            "morinomiya-owarai",
            "dotonbori",
        ] {
            assert_eq!(find(id)["status"], "stale");
        }
        assert_eq!(find("demachiza")["status"], "blocked");
        assert_eq!(find("kirakukan")["status"], "stale");
        assert!(find("kirakukan")["last_success_at"].is_null());
        let active = find("hanjotei");
        assert_eq!(active["lat"], 34.69653);
        assert_eq!(active["lon"], 135.51261);
        assert_eq!(active["coverage"], "full");
        assert_eq!(active["status"], "fresh");
        assert_eq!(active["last_success_at"], json["generated_at"]);
        let events = json["events"].as_array().unwrap();
        assert_eq!(events.len(), 8 + plain_sites.len() + 7 + 2);
        for (id, _, _) in scraper::script::yose::ASSOCIATION {
            assert_eq!(find(id)["status"], "fresh");
            let event = events.iter().find(|e| e["venue_id"] == id).unwrap();
            assert_eq!(event["source_url"], association.schedule_url.as_str());
        }
        for day in [today, next] {
            let event = events
                .iter()
                .find(|e| e["venue_id"] == "kadoza" && e["date"] == day.to_string())
                .unwrap();
            assert_eq!(
                event["source_url"],
                kadoza.schedule_url.join(&path(day)).unwrap().as_str()
            );
        }
        let shows = events
            .iter()
            .filter(|e| e["venue_id"] == "hanjotei")
            .collect::<Vec<_>>();
        assert_eq!(shows.len(), 7);
        for show in &shows {
            assert_eq!(show["source_url"], site.schedule_url.as_str());
        }
        for (index, title, time) in [
            (2, "朝の会", "10:00"),
            (5, "星の会", "18:30"),
            (6, "月の会", "21:45"),
        ] {
            let show = shows[index];
            assert_eq!(show["title"], title);
            assert_eq!(show["date"], "2099-01-01");
            assert_eq!(show["time"], time);
            assert_eq!(show["performers"], serde_json::json!(["桂見本", "月亭例子"]));
            assert_eq!(show["program"], serde_json::json!(["星空"]));
        }
        assert_eq!(calendar_sites.len(), 12);
        for (id, _, requests) in calendar_sites {
            check_requests(requests, &["/robots.txt"]);
            assert_eq!(find(&id)["status"], "blocked");
        }
        for (id, local, requests) in plain_sites {
            check_requests(requests, &["/robots.txt", "/shows"]);
            assert_eq!(find(&id)["status"], "fresh");
            let event = events.iter().find(|e| e["venue_id"] == id).unwrap();
            assert_eq!(event["date"], tomorrow.to_string());
            assert_eq!(event.get("opening_date_only").is_some(), id == "nanagei");
            assert_eq!(event["source_url"], local.schedule_url.as_str());
        }
        assert!(!json.to_string().contains("motoei"));
        let last = events.last().unwrap();
        assert_eq!(last["venue_id"], "waratei");
        assert_eq!(last["origin"], "manual");
        assert!(last["time"].is_null());
        let waratei = find("waratei");
        assert_eq!(waratei["status"], "manual");
        assert_eq!(waratei["last_success_at"], json["generated_at"]);
        let first = events.iter().find(|e| e["venue_id"] == "hanjotei").unwrap();
        assert_eq!(first["origin"], "scraped");
        assert_eq!(first["date"], "2098-12-31");
        assert_eq!(first["time"], "13:30");
        assert_eq!(first["title"], "年末の会");
        assert_eq!(first["venue_id"], "hanjotei");
        assert_eq!(first["source_url"], site.schedule_url.as_str());
        assert_eq!(first["performers"][0], "星野光");
        assert_eq!(first["program"][0], "星の旅");
    }

    #[tokio::test]
    async fn blocked_schedule_never_reaches_scout_or_mutates_hints() {
        let blocked = check_hanjotei(
            true,
            vec![response(200, "User-agent: *\nDisallow: /shows")],
            &["/robots.txt"],
            &[],
            42,
        )
        .await;
        assert_eq!(blocked, Outcome::Blocked);
        assert_eq!(check_hanjotei(false, vec![], &[], &[], 42).await, Outcome::Disabled);
    }

    #[tokio::test]
    async fn html_only_ignores_stale_scout_hints_and_never_falls_back() {
        let mut replies = vec![response(404, ""), response(200, DAY)];
        replies.extend(vec![response(200, EMPTY); 3]);
        let (success, failed) = tokio::join!(
            check_hanjotei(true, replies, GETS, SLOTS, 43),
            check_hanjotei(
                true,
                vec![response(404, ""), response(200, "<h1>error</h1>")],
                GETS,
                &[],
                0,
            ),
        );
        let Outcome::Updated { schedule: data, .. } = success else {
            panic!("expected a schedule")
        };
        assert_eq!(data.events_by_date.len(), 2);
        assert_eq!(failed, Outcome::Failed);
    }

    #[tokio::test]
    async fn hanjotei_merges_overlapping_tabs_and_preserves_distinct_starts() {
        let fixture = DAY.replace("2031", "2098").replace("2032", "2099");
        let replies = vec![
            response(404, ""),
            response(200, &fixture),
            tab("morning", "年始の会", "午前10時"),
            tab("night", "年始の会", "午後5時"),
            response(200, EMPTY),
        ];
        let Outcome::Updated {
            schedule,
            source_url,
        } = check_hanjotei(true, replies, GETS, SLOTS, 43).await
        else {
            panic!("expected merged schedule");
        };
        assert_eq!(schedule.events_by_date.len(), 2);
        let shows = &schedule.events_by_date[1].events;
        assert_eq!(shows.len(), 4);
        for show in shows {
            assert_eq!(show.venue_id, "hanjotei");
            assert_eq!(show.source_url, source_url.as_str());
        }
        let starts = shows
            .iter()
            .filter_map(|show| show.starts_at)
            .map(|time| time.format("%H:%M").to_string())
            .collect::<Vec<_>>();
        assert_eq!(starts, ["10:00", "14:30", "17:00"]);
        assert_eq!(shows[3].performers, ["桂朝顔", "笑福亭見本"]);
    }

    #[tokio::test]
    async fn hanjotei_requires_every_slot_and_stops_at_the_first_failure() {
        let blocked = check_hanjotei(
            true,
            vec![
                response(200, "User-agent: *\nDisallow: /wp/wp-admin/admin-ajax.php$"),
                response(200, DAY),
            ],
            GETS,
            &[],
            0,
        )
        .await;
        assert_eq!(blocked, Outcome::Blocked);

        let cases = [
            (0, response(401, ""), Outcome::Blocked),
            (1, response(403, ""), Outcome::Blocked),
            (2, response(451, ""), Outcome::Blocked),
            (0, redirect("/shows"), Outcome::Failed),
            (1, response(503, ""), Outcome::Failed),
            (2, response(200, "["), Outcome::Failed),
            (1, response(200, "[{}]"), Outcome::Failed),
            (
                0,
                "HTTP/1.1 200 OK\r\nContent-Length: 2097153\r\n\r\n".into(),
                Outcome::Failed,
            ),
        ];
        join_all(cases.into_iter().map(|(index, bad, expected)| async move {
            let mut replies = vec![response(404, ""), response(200, DAY)];
            for slot in &SLOTS[..index] {
                replies.push(tab(slot, "見本", "10:00"));
            }
            replies.push(bad);
            assert_eq!(
                check_hanjotei(true, replies, GETS, &SLOTS[..=index], 0).await,
                expected
            );
        }))
        .await;
    }

    async fn check_hanjotei(
        enabled: bool,
        replies: Vec<String>,
        paths: &[&str],
        slots: &[&str],
        stable_count: u32,
    ) -> Outcome {
        let (site, requests) = server(replies).await;
        let rpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut config: Config = toml::from_str(include_str!("../../butai.toml")).unwrap();
        let (key, venue) = config
            .sites
            .iter_mut()
            .find(|(_, v)| v.id == "hanjotei")
            .unwrap();
        venue.official_url = site.official_url;
        venue.schedule_url = site.schedule_url;
        venue.fetch_enabled = enabled;
        config.hints.get_mut()[key].scraper = Some(ScraperKind::Scout);
        config.hints.get_mut()[key].stable_count = 42;
        let scout = ButaiScoutClient::new(
            Channel::from_shared(format!("http://{}", rpc.local_addr().unwrap()))
                .unwrap()
                .connect_lazy(),
        );
        let worker = Worker {
            fetcher: Fetcher::new(config.sites.values()).unwrap(),
            config,
            local_scout: None,
            scrapers: build_scrapers(&ScraperContext { scout }, None),
        };
        let outcome = tokio::select! {
            _ = rpc.accept() => panic!("unexpected Scout fallback"),
            result = worker.run(key) => result,
        };
        check_with_slots(requests, paths, slots);
        let hints = worker.config.hints.read().await[key];
        assert_eq!(hints.stable_count, stable_count);
        if stable_count == 43 {
            assert!(matches!(hints.scraper, Some(ScraperKind::Script)));
        }
        outcome
    }
}
