//! The two 十三 venues publish opening dates separately from ticket sales.
//! Never infer daily screenings from a run or import a neighbouring venue's dates.
use html_scraper::ElementRef;

use super::*;

fn published(row: ElementRef<'_>, now: NaiveDateTime) -> Option<bool> {
    // The site timers control visibility, not showtimes. In particular the
    // event tab keeps months of expired, yearless listings in its HTML.
    for attr in ["data-start-date", "data-end-date"] {
        if let Some(value) = row.attr(attr).filter(|v| !v.is_empty()) {
            let limit = NaiveDateTime::parse_from_str(value, "%Y/%m/%d %H:%M").ok()?;
            if (attr == "data-start-date" && now < limit)
                || (attr == "data-end-date" && now > limit)
            {
                return Some(false);
            }
        }
    }
    Some(true)
}

fn dates(label: &str, today: NaiveDate) -> Option<Vec<NaiveDate>> {
    let opening = label
        .split(['〜', '～'])
        .next()?
        .trim()
        .trim_end_matches("のみ");
    let mut dates = vec![];
    let mut month = None;
    for part in opening.split('・') {
        let (m, day) = if part.contains('/') {
            month_day(part)?
        } else {
            month_day(&format!("{}/{}", month?, part.trim()))?
        };
        // The upcoming lists extend further than the rolling daily calendars.
        let date = calendar_date(m, day, today, 6)?;
        if dates.len() >= 31 || dates.last().is_some_and(|prev| *prev >= date) {
            return None;
        }
        dates.push(date);
        month = Some(m);
    }
    Some(dates)
}

fn announce(
    days: &mut Days,
    now: NaiveDateTime,
    label: &str,
    title: &str,
    event_times: Option<Times>,
    row: ElementRef<'_>,
) -> Option<()> {
    let mut film = cinema::film(title)?;
    film.sellers = sellers::capture(row);
    let label = label.split("＜シアターセブン").next()?;
    let dates = dates(label, now.date())?;
    // Only a film run has an opening. Individual screening days and
    // special events with no confirmed start keep an unknown time.
    film.opening_date_only =
        event_times.is_none() && dates.len() == 1 && label.contains(['〜', '～']);
    let times = event_times.unwrap_or_default();
    for date in dates {
        expand(days, date, film.clone(), times.clone())?;
    }
    Some(())
}

pub(super) fn nanagei(html: &Html, now: NaiveDateTime, days: &mut Days) -> Option<()> {
    // This id is also used for the separate streaming section.
    for section in html.select(css!("#jyoueiyotei")) {
        if select_text(section, css!("h2"))?.trim() != "上映予定" {
            continue;
        }
        for row in section.select(css!(".side-box")) {
            if !published(row, now)? {
                continue;
            }
            let label = select_text(row, css!(".inner_day"))?;
            let title = select_text(row, css!(".inner_day + p:not(.view_timer)"))?;
            announce(days, now, &label, &title, None, row)?;
        }
    }
    (!days.is_empty()).then_some(())
}

pub(super) fn theater_seven(html: &Html, now: NaiveDateTime, days: &mut Days) -> Option<()> {
    let upcoming = html.select(css!(".content_area.nakami")).next()?;
    for row in upcoming.select(css!("ul > li")) {
        if !published(row, now)? {
            continue;
        }
        let label = select_text(row, css!(".itiran_day"))?;
        let title = select_text(row, css!(".itiran_title"))?;
        announce(days, now, &label, &title, None, row)?;
    }
    for row in html.select(css!(".content_area.event a.view_timer")) {
        if row.select(css!(".place-archive")).next().is_some() || !published(row, now)? {
            continue;
        }
        let label = select_text(row, css!(".event_day"))?;
        let title = select_text(row, css!(".event_title"))?;
        let clock = select_text(row, css!(".event_time")).unwrap_or_default();
        announce(days, now, &label, &title, Some(billing::starts(&clock)?), row)?;
    }
    (!days.is_empty()).then_some(())
}
