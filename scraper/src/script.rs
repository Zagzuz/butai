use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use chromiumoxide::cdp::browser_protocol::network::{
    EmulateNetworkConditionsByRuleParams, NetworkConditions,
};
use chrono::{NaiveDate, NaiveTime};
use common::scraper::{
    Document, EventsByDate, HtmlScraper, ScrapeResult, ScrapedEvent, ScrapedSchedule,
};
use common::venue::Venue;
use html_scraper::{ElementRef, Html, Node, Selector};
use regex::Regex;
use tonic::async_trait;
use tracing::error;
use url::Url;

use crate::site::OrixTheater;

mod plain;
mod sellers;
pub use plain::{fany, music, stage, yose};

static EVENT: LazyLock<Selector> = LazyLock::new(|| selector(".event-content"));
static ARTIST_PC: LazyLock<Selector> = LazyLock::new(|| selector(".artist.pc"));
static ARTIST: LazyLock<Selector> = LazyLock::new(|| selector(".artist"));
static TOUR: LazyLock<Selector> = LazyLock::new(|| selector(".tour"));
static ROW: LazyLock<Selector> = LazyLock::new(|| selector("tr"));
static HEADER: LazyLock<Selector> = LazyLock::new(|| selector("th"));
static CELL: LazyLock<Selector> = LazyLock::new(|| selector("td"));
static LINK: LazyLock<Selector> = LazyLock::new(|| selector("a[href]"));

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid schedule selector")
}

#[async_trait]
impl HtmlScraper for OrixTheater {
    async fn scrape_html(&self, venue: &Venue, document: &Document) -> ScrapeResult {
        let Ok(page) = self.browser.new_page("about:blank").await else {
            error!("Failed to open OrixTheater page");
            return ScrapeResult::Error;
        };
        let source = async {
            page.set_user_agent(document.user_agent).await?;
            page.execute(EmulateNetworkConditionsByRuleParams::new(
                true,
                vec![NetworkConditions::new("", 0., -1., -1.)],
            ))
            .await?;
            page.set_content(&document.html).await?.content().await
        }
        .await;
        if page.close().await.is_err() {
            error!("Failed to close OrixTheater page");
        }
        match source {
            Ok(source) => parse_orix_schedule(&source, &document.url, &venue.id),
            Err(_) => {
                error!("Failed to render OrixTheater schedule");
                ScrapeResult::Error
            }
        }
    }
}

fn parse_orix_schedule(source: &str, url: &Url, venue_id: &str) -> ScrapeResult {
    let document = Html::parse_document(source);
    let mut grouped = BTreeMap::<NaiveDate, Vec<ScrapedEvent>>::new();

    for event in document.select(&EVENT) {
        let Some((parsed, dates)) = parse_orix_event(event, url, venue_id) else {
            continue;
        };
        for (date, times) in dates {
            let events = grouped.entry(date).or_default();
            if times.is_empty() {
                events.push(parsed.clone());
            } else {
                events.extend(times.into_iter().map(|time| ScrapedEvent {
                    starts_at: Some(time),
                    ..parsed.clone()
                }));
            }
        }
    }

    if grouped.is_empty() {
        error!(%url, "No dated OrixTheater events found");
        return ScrapeResult::Error;
    }

    ScrapeResult::Ok(ScrapedSchedule {
        events_by_date: grouped
            .into_iter()
            .map(|(date, events)| EventsByDate { date, events })
            .collect(),
    })
}

type Performances = BTreeMap<NaiveDate, BTreeSet<NaiveTime>>;

fn parse_orix_event(
    event: ElementRef<'_>,
    url: &Url,
    venue_id: &str,
) -> Option<(ScrapedEvent, Performances)> {
    let mut dates = Performances::new();
    let name = select_text(event, &ARTIST_PC).or_else(|| select_text(event, &ARTIST))?;
    let mut parsed = ScrapedEvent {
        source_url: url.to_string(),
        venue_id: venue_id.to_owned(),
        performers: name.lines().map(String::from).collect(),
        program: Vec::new(),
        name,
        title: select_text(event, &TOUR),
        starts_at: None,
        opening_date_only: false,
        price: None,
        contact: None,
        sellers: sellers::capture(event),
        details_url: None,
    };

    for row in event.select(&ROW) {
        let (Some(label), Some(cell)) = (select_text(row, &HEADER), row.select(&CELL).next())
        else {
            continue;
        };
        match label.as_str() {
            "公演日時" => {
                let mut current = None;
                for line in lines(cell) {
                    if line.contains('年') {
                        current = parse_japanese_date(&line);
                    }
                    if let Some(date) = current {
                        dates.entry(date).or_default().extend(start_times(&line));
                    }
                }
            }
            "演目" => parsed.program.extend(lines(cell)),
            "出演" => parsed.performers = lines(cell),
            "料金" => parsed.price = element_text(cell),
            "お問合わせ" => parsed.contact = element_text(cell),
            "公演詳細" => {
                parsed.details_url = cell
                    .select(&LINK)
                    .filter_map(|link| link.attr("href").map(str::trim))
                    .filter(|href| !href.is_empty() && !href.starts_with('#'))
                    .filter_map(|href| url.join(href).ok())
                    .find(|link| matches!(link.scheme(), "https" | "http"))
                    .map(String::from);
            }
            _ => {}
        }
    }
    Some((parsed, dates))
}

fn start_times(line: &str) -> impl Iterator<Item = NaiveTime> + '_ {
    static CLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+[:：][0-9]+").unwrap());
    let mut previous_end = 0;
    CLOCK.find_iter(line).filter_map(move |clock| {
        let before = line[previous_end..clock.start()].trim_end_matches([' ', ':', '：']);
        let after = line[clock.end()..].trim_start();
        // Accept bare times and both 開演13:00 and 13:00開演.
        let labels = ["開場", "終演", "受付", "開演"];
        let prefix = labels.iter().find(|label| before.ends_with(**label));
        let suffix = labels.iter().find(|label| after.starts_with(**label));
        // A suffix belongs to this clock, never the following one.
        previous_end = if prefix.is_none()
            && let Some(label) = suffix
        {
            line.len() - after.len() + label.len()
        } else {
            clock.end()
        };
        if !matches!(prefix.or(suffix), None | Some(&"開演")) {
            return None;
        }
        let (hour, minute) = clock.as_str().split_once([':', '：'])?;
        if hour.len() > 2 || minute.len() != 2 {
            return None;
        }
        NaiveTime::from_hms_opt(hour.parse().ok()?, minute.parse().ok()?, 0)
    })
}

fn parse_japanese_date(line: &str) -> Option<NaiveDate> {
    let (year, rest) = line.split_once('年')?;
    let (month, rest) = rest.split_once('月')?;
    let (day, _) = rest.split_once('日')?;
    let year = year.trim();
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) || year == "0000" {
        return None;
    }
    NaiveDate::from_ymd_opt(
        year.parse().ok()?,
        month.trim().parse().ok()?,
        day.trim().parse().ok()?,
    )
}

fn select_text(parent: ElementRef<'_>, selector: &Selector) -> Option<String> {
    parent.select(selector).find_map(element_text)
}

fn element_text(element: ElementRef<'_>) -> Option<String> {
    let text = lines(element).join("\n");
    (!text.is_empty()).then_some(text)
}

fn lines(element: ElementRef<'_>) -> Vec<String> {
    let mut text = String::new();
    for node in element.descendants() {
        match node.value() {
            Node::Text(value) => {
                if !node
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|parent| matches!(parent.value().name(), "script" | "style"))
                {
                    text.push_str(&value.replace(['\r', '\n'], " "));
                }
            }
            Node::Element(tag) if matches!(tag.name(), "br" | "p" | "div") => text.push('\n'),
            _ => {}
        }
    }
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/orix-synthetic.html");
    const SOURCE: &str = "https://example.org/calendar/";

    fn schedule(source: &str) -> ScrapedSchedule {
        let ScrapeResult::Ok(schedule) =
            parse_orix_schedule(source, &Url::parse(SOURCE).unwrap(), "orix-theater")
        else {
            panic!("expected a schedule");
        };
        schedule
    }

    #[test]
    fn parses_orix_fixture_events_grouped_by_date() {
        let schedule = schedule(FIXTURE);
        assert_eq!(schedule.events_by_date.len(), 3);
        let first = &schedule.events_by_date[0];
        assert_eq!(first.date.to_string(), "2032-02-07");
        assert_eq!(first.events.len(), 2);
        let event = &first.events[0];
        assert_eq!(event.name, "見本 一座");
        assert_eq!(event.title.as_deref(), Some("星の演芸会"));
        assert_eq!(event.venue_id, "orix-theater");
        assert_eq!(event.performers, ["見本 一座"]);
        assert!(event.program.is_empty());
        assert_eq!(event.starts_at, NaiveTime::from_hms_opt(13, 0, 0));
        assert_eq!(first.events[1].starts_at, NaiveTime::from_hms_opt(17, 0, 0));
        assert_eq!(event.price.as_deref(), Some("一般 ¥1,200\n学生 ¥600"));
        assert_eq!(event.contact.as_deref(), Some("見本事務局"));
        assert_eq!(event.source_url, SOURCE);
        assert_eq!(event.details_url.as_deref(), Some("https://example.org/shows/7"));
    }

    #[test]
    fn groups_multi_day_event_under_each_performance_date() {
        let schedule = schedule(FIXTURE);
        for (group, (date, hour)) in schedule.events_by_date[1..]
            .iter()
            .zip([("2032-02-28", 19), ("2032-02-29", 14)])
        {
            assert_eq!(group.date.to_string(), date);
            assert_eq!(group.events.len(), 1);
            assert_eq!(group.events[0].name, "架空楽団");
            assert_eq!(group.events[0].starts_at, NaiveTime::from_hms_opt(hour, 0, 0));
            assert_eq!(group.events[0].price, None);
        }
    }

    #[test]
    fn keeps_distinct_events_and_times_on_the_same_date() {
        let html = r#"<div class="event-content"><p class="artist">A</p><table>
            <tr><th>公演日時</th><td>2032年2月7日
                11:00<br>2032年2月30日 16:00</td></tr>
            <tr><th>公演日時</th><td>2032年2月7日 13:00</td></tr>
            <tr><th>公演詳細</th><td><a href="javascript:void(0)"></a><a href="show"></a></td></tr>
            </table></div>"#;
        let schedule = schedule(&format!("{html}{FIXTURE}"));
        let events = &schedule.events_by_date[0].events;
        assert_eq!(events.len(), 4);
        assert_eq!(events[0].name, "A");
        assert_eq!(events[0].starts_at, NaiveTime::from_hms_opt(11, 0, 0));
        assert_eq!(events[1].starts_at, NaiveTime::from_hms_opt(13, 0, 0));
        assert_eq!(
            events[0].details_url.as_deref(),
            Some("https://example.org/calendar/show")
        );
        assert_eq!(events[2].name, "見本 一座");
    }

    #[test]
    fn only_extracts_start_times() {
        for line in [
            "12:00開場 13:00開演 15:00終演",
            "開場12:00 開演13:00 終演15:00",
            "13:00 24:00 13:60",
        ] {
            assert_eq!(
                start_times(line).collect::<Vec<_>>(),
                [NaiveTime::from_hms_opt(13, 0, 0).unwrap()]
            );
        }
    }

    #[test]
    fn keeps_unknown_times_and_distinguishes_doors_from_showtimes() {
        let data = schedule(
            r#"<div class="event-content"><p class="artist">一座</p><table>
            <tr><th>出演</th><td>甲<br>乙</td></tr>
            <tr><th>演目</th><td>あ<br>い</td></tr>
            <tr><th>公演日時</th><td>2032年1月1日 開場 12:00 開演 13:30<br>13：30開演
            <br>2032年1月2日 10:00開場<br>99:99<br>2032年1月3日</td></tr>
            </table></div>"#,
        );
        let groups = data.events_by_date;
        assert_eq!(groups.len(), 3);
        assert!(groups.iter().all(|g| g.events.len() == 1));
        let first = &groups[0].events[0];
        assert_eq!(first.performers, ["甲", "乙"]);
        assert_eq!(first.program, ["あ", "い"]);
        assert_eq!(first.starts_at, NaiveTime::from_hms_opt(13, 30, 0));
        assert_eq!(groups[1].events[0].starts_at, None);
        assert_eq!(groups[2].events[0].starts_at, None);
    }

    #[test]
    fn rejects_missing_or_invalid_schedules() {
        let url = Url::parse(SOURCE).unwrap();
        for html in [
            "",
            "<h1>Error</h1>",
            "<div class='event-content'><p class='artist'>A</p><table><tr><th>公演日時</th><td>2031年2月29日",
        ] {
            assert_eq!(parse_orix_schedule(html, &url, "orix-theater"), ScrapeResult::Error);
        }
        for date in [
            "0000年1月1日",
            "2032年0月1日",
            "2032年13月1日",
            "2032年4月31日",
            "2032年2月",
            "2032年2月2",
        ] {
            assert_eq!(parse_japanese_date(date), None);
        }
    }
}
