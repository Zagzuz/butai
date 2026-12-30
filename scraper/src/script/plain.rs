//! Parse the checked response directly. No navigation, JavaScript or linked resources.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use chrono::{Datelike, FixedOffset, NaiveDate, NaiveTime, Utc};
use common::{
    scraper::{Document, EventsByDate, HtmlScraper, ScrapeResult, ScrapedEvent, ScrapedSchedule},
    venue::Venue,
};
use html_scraper::{Element, Html, Selector};
use regex::Regex;
use tonic::async_trait;

use super::{element_text, lines, select_text, selector};
use crate::site::{Demachiza, Hanjotei, Kirakukan};

mod billing;

macro_rules! css {
    ($css:literal) => {{
        static SELECTOR: LazyLock<Selector> = LazyLock::new(|| selector($css));
        &*SELECTOR
    }};
}

type Days = BTreeMap<NaiveDate, Vec<ScrapedEvent>>;
type Times = BTreeSet<NaiveTime>;
type Parser = fn(&Html, NaiveDate, &mut Days) -> Option<()>;

#[async_trait]
impl HtmlScraper for Hanjotei {
    async fn scrape_html(&self, venue: &Venue, document: &Document) -> ScrapeResult {
        parse(hanjotei, &venue.id, document, tokyo_today())
    }
}

#[async_trait]
impl HtmlScraper for Kirakukan {
    async fn scrape_html(&self, venue: &Venue, document: &Document) -> ScrapeResult {
        parse(kirakukan, &venue.id, document, tokyo_today())
    }
}

#[async_trait]
impl HtmlScraper for Demachiza {
    async fn scrape_html(&self, venue: &Venue, document: &Document) -> ScrapeResult {
        parse(demachiza, &venue.id, document, tokyo_today())
    }
}

fn tokyo_today() -> NaiveDate {
    Utc::now()
        .with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap())
        .date_naive()
}

fn parse(parser: Parser, id: &str, document: &Document, today: NaiveDate) -> ScrapeResult {
    let html = Html::parse_document(&document.html);
    let mut days = Days::new();
    if parser(&html, today, &mut days).is_none() {
        return ScrapeResult::Error;
    }
    let events_by_date = days
        .into_iter()
        .map(|(date, mut events)| {
            for event in &mut events {
                event.venue_id = id.to_owned();
                event.source_url = document.url.to_string();
            }
            events.sort_by_key(|e| e.starts_at);
            EventsByDate { date, events }
        })
        .collect();
    ScrapeResult::Ok(ScrapedSchedule { events_by_date })
}

fn event(title: &str) -> Option<ScrapedEvent> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.chars().count() > 256 {
        return None;
    }
    Some(ScrapedEvent {
        venue_id: String::new(),
        source_url: String::new(),
        name: title.clone(),
        title: Some(title),
        performers: vec![],
        program: vec![],
        starts_at: None,
        price: None,
        contact: None,
        details_url: None,
    })
}

fn add(days: &mut Days, date: NaiveDate, event: ScrapedEvent, times: Times) -> Option<()> {
    // Bound expansion of a single billing block on a malformed page.
    if times.len() > 64 {
        return None;
    }
    let events = days.entry(date).or_default();
    if times.is_empty() {
        events.push(event);
    } else {
        events.extend(times.into_iter().map(|time| ScrapedEvent {
            starts_at: Some(time),
            ..event.clone()
        }));
    }
    Some(())
}

fn month_day(text: &str) -> Option<(u32, u32)> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^([0-9]{1,2})\s*[月/]\s*([0-9]{1,2})(?:\s*日)?(?:\s*[（(][^()（）\n]{1,12}[）)])?$",
        )
        .unwrap()
    });
    let text = text.trim();
    let date = text.split(['（', '(']).next()?.trim();
    if date.contains('月') && !date.ends_with('日') {
        return None;
    }
    let parts = DATE.captures(text)?;
    Some((parts[1].parse().ok()?, parts[2].parse().ok()?))
}

// Both rolling calendars omit the year. Allow last month at a boundary and
// the current three-month window. Never roll an invalid date into another year.
fn rolling_date(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let (month, day) = month_day(text)?;
    let delta = i32::try_from(month).ok()? - today.month() as i32;
    let year = today.year()
        + match delta {
            -1..=2 => 0,
            -11 | -10 => 1,
            11 => -1,
            _ => return None,
        };
    NaiveDate::from_ymd_opt(year, month, day)
}

fn hanjotei(html: &Html, _: NaiveDate, days: &mut Days) -> Option<()> {
    let mut years = BTreeMap::new();
    for tab in html.select(css!(".month_data[data-month][data-year]")) {
        let year: i32 = tab.attr("data-year")?.parse().ok()?;
        let month: u32 = tab.attr("data-month")?.parse().ok()?;
        if !(1000..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || years.insert(month, year).is_some_and(|old| old != year)
        {
            return None;
        }
    }
    for list in html.select(css!(".performances_list")) {
        let daytime =
            billing::starts(&select_text(list, css!(".day_price p")).unwrap_or_default())?;
        for row in list.select(css!(".performances_box")) {
            let (month, day) = month_day(&select_text(row, css!(".date .time"))?)?;
            let date = NaiveDate::from_ymd_opt(*years.get(&month)?, month, day)?;
            let mut show = event(&select_text(row, css!(".text_in > h3"))?)?;
            let description = row.select(css!(".post-description")).next()?;
            let times = billing::showtimes(
                &lines(description).join("\n"),
                row.select(css!(".zone.day")).next().map(|_| &daytime),
            )?;
            // Some daytime entries omit the 出演落語家 heading.
            for part in description.select(css!("p")) {
                let heading = part
                    .prev_sibling_element()
                    .filter(|el| el.value().name() == "h3")
                    .and_then(element_text);
                for line in lines(part) {
                    if heading.is_some()
                        || line.contains(['／', '/'])
                        || line.starts_with("出演")
                        || line.starts_with("演目")
                    {
                        billing::line(&mut show, &line, heading.as_deref());
                    }
                }
            }
            add(days, date, show, times)?;
        }
    }
    (!days.is_empty()).then_some(())
}

fn kirakukan(html: &Html, today: NaiveDate, days: &mut Days) -> Option<()> {
    let list = html.select(css!("#monthList")).next()?;
    let noon = billing::starts(
        &select_text(list, css!("div.infobox[data-timezone=noon] .rightContent"))
            .unwrap_or_default(),
    )?;
    let mut no_plan = false;
    for row in list.select(css!("ul > li")) {
        if row.value().classes().any(|c| c == "noPlan")
            && element_text(row)?.contains("現在決まっている予定はありません")
        {
            // The normal schedule includes a hidden placeholder even on busy days.
            no_plan |=
                !row.value().classes().any(|c| c == "is-hide") && row.attr("hidden").is_none();
            continue;
        }
        let date = rolling_date(&select_text(row, css!(".date"))?, today)?;
        let link = row.select(css!(".rightContent a[title]")).next()?;
        let mut show = event(link.attr("title")?.trim_start_matches("【完売御礼】"))?;
        let body = lines(link.select(css!(".flexBet p")).next()?);
        let times = billing::showtimes(
            &body.join("\n"),
            (row.attr("data-timezone") == Some("noon")).then_some(&noon),
        )?;
        for line in body {
            if line.contains("チケット")
                || ["料金", "開演：", "注意事項", "主催", "お問い合わせ"]
                    .iter()
                    .any(|prefix| line.starts_with(prefix))
            {
                break;
            }
            billing::line(&mut show, &line, None);
        }
        add(days, date, show, times)?;
    }
    (no_plan || !days.is_empty()).then_some(())
}

fn demachiza(html: &Html, today: NaiveDate, days: &mut Days) -> Option<()> {
    static SCREENING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([0-9]{1,2})[:：]([0-9]{2})(?:\s*[-–〜～]\s*[0-9]{1,2}[:：][0-9]{2})?$")
            .unwrap()
    });
    let mut closed = false;
    for day in html.select(css!(".schedule-list .schedule-item")) {
        let date = rolling_date(&select_text(day, css!(".schedule-date-title"))?, today)?;
        let mut recognized = false;
        for item in day.select(css!(".schedule-program-item")) {
            let heading = select_text(item, css!(".schedule-program-title"))?;
            if heading == "本日の営業時間" {
                continue;
            }
            if item
                .select(css!(".schedule-program-times"))
                .next()
                .is_none()
                && (heading.contains("お休みをいただきます") || heading == "休館日")
            {
                closed = true;
                recognized = true;
                continue;
            }
            let mut title = heading.as_str();
            for marker in ["予約状況", " ★最終", " *途中休憩"] {
                title = title.split_once(marker).map_or(title, |(name, _)| name);
            }
            let mut film = event(title)?;
            film.program.push(film.name.clone());
            let mut times = Times::new();
            for slot in item.select(css!(".schedule-program-times li")) {
                let text = element_text(slot)?;
                let parts = SCREENING.captures(&text)?;
                times.insert(NaiveTime::from_hms_opt(
                    parts[1].parse().ok()?,
                    parts[2].parse().ok()?,
                    0,
                )?);
            }
            if times.is_empty() {
                return None;
            }
            add(days, date, film, times)?;
            recognized = true;
        }
        if !recognized {
            return None;
        }
    }
    (closed || !days.is_empty()).then_some(())
}

#[cfg(test)]
mod tests;
