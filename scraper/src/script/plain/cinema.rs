//! Cinema timetables. Only read designated title and screening fields.
use html_scraper::ElementRef;

use super::*;

pub(super) fn film(title: &str) -> Option<ScrapedEvent> {
    let mut film = event(title)?;
    film.program.push(film.name.clone());
    Some(film)
}

fn start(text: &str) -> Option<NaiveTime> {
    static SCREENING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([0-9]{1,2}[:：][0-9]{2})(?:\s*(?:[-–—〜～]\s*[0-9]{1,2}[:：][0-9]{2}|\(-[0-9]{1,2}:[0-9]{2}\)))?$").unwrap()
    });
    let parts = SCREENING.captures(text)?;
    NaiveTime::parse_from_str(&parts[1].replace('：', ":"), "%H:%M").ok()
}

pub(super) fn times(row: ElementRef<'_>, slots: &Selector) -> Option<Times> {
    let times: Times = row
        .select(slots)
        .map(|slot| start(&element_text(slot)?))
        .collect::<Option<_>>()?;
    (!times.is_empty()).then_some(times)
}

pub(super) fn kyoto_cinema(html: &Html, now: NaiveDateTime, days: &mut Days) -> Option<()> {
    // Tabs and panels are parallel lists. Never shift screenings past a blank day.
    let mut panels = html.select(css!(".main-movie-content > .main-movie-content-once"));
    let mut previous: Option<NaiveDate> = None;
    for tab in html.select(css!(".main-movie-tab > li")) {
        let label = element_text(tab)?;
        let date = rolling_date(&label.trim_start_matches("本日/").replace('.', "/"), now.date())?;
        if previous.is_some_and(|prev| prev.succ_opt() != Some(date)) {
            return None;
        }
        previous = Some(date);
        let panel = panels.next()?.select(css!(".main-movie")).next()?;
        let mut rows = panel.select(css!(".main-movie-once")).peekable();
        if rows.peek().is_none() && panel.child_elements().next().is_some() {
            return None;
        }
        for row in rows {
            let title = select_text(row, css!(".main-movie-title"))?;
            let times = times(row, css!(".main-movie-body table td"))?;
            add(days, date, film(&title)?, times, row)?;
        }
    }
    (panels.next().is_none() && !days.is_empty()).then_some(())
}

pub(super) fn uplink_kyoto(html: &Html, _: NaiveDateTime, days: &mut Days) -> Option<()> {
    for day in html.select(css!(".list-calendar-wrap")) {
        let id = day.attr("id")?;
        if id.len() != 8 || !id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let date = NaiveDate::parse_from_str(id, "%Y%m%d").ok()?;
        let mut rows = day.select(css!(".list-calendar > li")).peekable();
        rows.peek()?;
        for row in rows {
            let title = select_text(row, css!(".list-calendar-heading"))?;
            let times = times(row, css!(".list-calendar-date"))?;
            add(days, date, film(&title)?, times, row)?;
        }
    }
    (!days.is_empty()).then_some(())
}

fn term(label: &str) -> Option<std::ops::RangeInclusive<NaiveDate>> {
    let label: String = label.split_whitespace().collect();
    let (from, until) = label
        .split_once('-')
        .map_or((label.as_str(), None), |(a, b)| (a, Some(b)));
    let first = NaiveDate::parse_from_str(from, "%Y.%m.%d").ok()?;
    let last = if let Some(until) = until {
        let (month, day) = until.split_once('.')?;
        let month = month.parse().ok()?;
        let year = first.year() + i32::from(month < first.month());
        NaiveDate::from_ymd_opt(year, month, day.parse().ok()?)?
    } else {
        first
    };
    // Bound expansion even across a New Year change.
    ((0..31).contains(&(last - first).num_days())).then_some(first..=last)
}

pub(super) fn motoei(html: &Html, _: NaiveDateTime, days: &mut Days) -> Option<()> {
    let mut closed = false;
    for heading in html.select(css!("section.today .term")) {
        let range = term(&element_text(heading)?)?;
        let list = heading
            .next_sibling_element()
            .filter(|el| el.value().name() == "ul")?;
        let mut rows = list.child_elements().peekable();
        rows.peek()?;
        for row in rows {
            let clock = select_text(row, css!(".row .today_ymd"))?;
            if matches!(clock.as_str(), "休館" | "休館日") {
                closed = true;
                continue;
            }
            let time = start(&clock)?;
            let mut film = film(&select_text(row, css!(".row .today_ttl"))?)?;
            film.sellers = sellers::capture(row);
            for date in range
                .start()
                .iter_days()
                .take_while(|date| date <= range.end())
            {
                expand(days, date, film.clone(), [time].into())?;
            }
        }
    }
    (closed || !days.is_empty()).then_some(())
}
