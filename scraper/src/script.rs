use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use chrono::{Datelike, FixedOffset, NaiveDate, Utc};
use common::scraper::{EventsByDate, HtmlScraper, ScrapeResult, ScrapedEvent, ScrapedSchedule};
use html_scraper::{ElementRef, Html, Node, Selector};
use reqwest::Url;
use tonic::async_trait;
use tracing::{debug, error};

use crate::site::{Hanjotei, OrixTheater};

static EVENT: LazyLock<Selector> = LazyLock::new(|| selector(".event-content"));
static ARTIST_PC: LazyLock<Selector> = LazyLock::new(|| selector(".artist.pc"));
static ARTIST: LazyLock<Selector> = LazyLock::new(|| selector(".artist"));
static TOUR: LazyLock<Selector> = LazyLock::new(|| selector(".tour"));
static ROW: LazyLock<Selector> = LazyLock::new(|| selector("tr"));
static HEADER: LazyLock<Selector> = LazyLock::new(|| selector("th"));
static CELL: LazyLock<Selector> = LazyLock::new(|| selector("td"));
static LINK: LazyLock<Selector> = LazyLock::new(|| selector("a[href]"));

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid Orix selector")
}

#[async_trait]
impl HtmlScraper for OrixTheater {
    async fn scrape_html(&self) -> ScrapeResult {
        let jst = FixedOffset::east_opt(9 * 3600).unwrap();
        let now = Utc::now().with_timezone(&jst);
        let mut url = Url::parse("https://www.orixtheater.jp/event/").unwrap();
        url.query_pairs_mut()
            .append_pair("yearId", &now.year().to_string())
            .append_pair("monthId", &now.month().to_string());
        debug!(%url, "Scraping OrixTheater");
        let page = match self.browser.new_page(url.as_str()).await {
            Ok(page) => page,
            Err(err) => {
                error!(%err, "Failed to open OrixTheater page");
                return ScrapeResult::Error;
            }
        };

        let source = async { page.wait_for_navigation().await?.content().await }.await;
        if let Err(err) = page.close().await {
            error!(%err, "Failed to close OrixTheater page");
        }
        match source {
            Ok(source) => parse_orix_schedule(&source, &url),
            Err(err) => {
                error!(%err, "Failed to load OrixTheater schedule");
                ScrapeResult::Error
            }
        }
    }
}

impl HtmlScraper for Hanjotei {}

fn parse_orix_schedule(source: &str, url: &Url) -> ScrapeResult {
    let document = Html::parse_document(source);
    let mut grouped = BTreeMap::<NaiveDate, Vec<ScrapedEvent>>::new();

    for event in document.select(&EVENT) {
        let Some((parsed, dates)) = parse_orix_event(event, url) else {
            continue;
        };
        for date in dates {
            grouped.entry(date).or_default().push(parsed.clone());
        }
    }

    if grouped.is_empty() {
        error!(%url, "No dated OrixTheater events found");
        return ScrapeResult::Error;
    }

    ScrapeResult::Ok(ScrapedSchedule {
        events_by_date: grouped
            .into_iter()
            .map(|(date, events)| EventsByDate {
                date: date.to_string(),
                events,
            })
            .collect(),
    })
}

fn parse_orix_event(
    event: ElementRef<'_>,
    url: &Url,
) -> Option<(ScrapedEvent, BTreeSet<NaiveDate>)> {
    // Keep all performance lines but index the event only once per day.
    let mut dates = BTreeSet::new();
    let mut parsed = ScrapedEvent {
        source_url: url.to_string(),
        name: select_text(event, &ARTIST_PC).or_else(|| select_text(event, &ARTIST))?,
        title: select_text(event, &TOUR),
        starts_at: Vec::new(),
        price: None,
        contact: None,
        details_url: None,
    };

    for row in event.select(&ROW) {
        let (Some(label), Some(cell)) = (select_text(row, &HEADER), row.select(&CELL).next())
        else {
            continue;
        };
        match label.as_str() {
            "公演日時" => {
                for line in lines(cell) {
                    if let Some(date) = parse_japanese_date(&line) {
                        dates.insert(date);
                        parsed.starts_at.push(line);
                    }
                }
            }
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
            Node::Text(value) => text.push_str(&value.replace(['\r', '\n'], " ")),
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
        let ScrapeResult::Ok(schedule) = parse_orix_schedule(source, &Url::parse(SOURCE).unwrap())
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
        assert_eq!(first.date, "2032-02-07");
        assert_eq!(first.events.len(), 1);
        let event = &first.events[0];
        assert_eq!(event.name, "見本 一座");
        assert_eq!(event.title.as_deref(), Some("星の演芸会"));
        assert_eq!(event.starts_at, ["2032年2月7日(土) 13:00開演 / 17:00開演"]);
        assert_eq!(event.price.as_deref(), Some("一般 ¥1,200\n学生 ¥600"));
        assert_eq!(event.contact.as_deref(), Some("見本事務局"));
        assert_eq!(event.source_url, SOURCE);
        assert_eq!(event.details_url.as_deref(), Some("https://example.org/shows/7"));
    }

    #[test]
    fn groups_multi_day_event_under_each_performance_date() {
        let schedule = schedule(FIXTURE);
        for (group, date) in schedule.events_by_date[1..]
            .iter()
            .zip(["2032-02-28", "2032-02-29"])
        {
            assert_eq!(group.date, date);
            assert_eq!(group.events.len(), 1);
            assert_eq!(group.events[0].name, "架空楽団");
            assert_eq!(
                group.events[0].starts_at,
                ["2032年2月28日(土) 19:00開演", "2032年2月29日(日) 14:00開演"]
            );
            assert_eq!(group.events[0].price, None);
        }
    }

    #[test]
    fn keeps_distinct_events_but_groups_repeated_dates_once() {
        let html = r#"<div class="event-content"><p class="artist">A</p><table>
            <tr><th>公演日時</th><td>2032年2月7日
                11:00<br>2032年2月30日 16:00</td></tr>
            <tr><th>公演日時</th><td>2032年2月7日 13:00</td></tr>
            <tr><th>公演詳細</th><td><a href="javascript:void(0)"></a><a href="show"></a></td></tr>
            </table></div>"#;
        let schedule = schedule(&format!("{html}{FIXTURE}"));
        let events = &schedule.events_by_date[0].events;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].name, "A");
        assert_eq!(events[0].starts_at, ["2032年2月7日 11:00", "2032年2月7日 13:00"]);
        assert_eq!(
            events[0].details_url.as_deref(),
            Some("https://example.org/calendar/show")
        );
        assert_eq!(events[1].name, "見本 一座");
    }

    #[test]
    fn rejects_missing_or_invalid_schedules() {
        let url = Url::parse(SOURCE).unwrap();
        for html in [
            "",
            "<h1>Error</h1>",
            "<div class='event-content'><p class='artist'>A</p><table><tr><th>公演日時</th><td>2031年2月29日",
        ] {
            assert_eq!(parse_orix_schedule(html, &url), ScrapeResult::Error);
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
