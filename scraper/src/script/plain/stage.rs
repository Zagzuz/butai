//! Public stage calendars. Only the engine makes requests.
use super::*;
use chrono::Months;
use html_scraper::ElementRef;
use url::Url;

mod runs;
pub use runs::{Production, minamiza, umegei};

pub fn index(id: &str) -> Option<&'static str> {
    Some(match id {
        "minamiza" => "https://www.shochiku.co.jp/play/theater/minamiza/",
        "umegei" => "https://www.umegei.com/",
        "hyogo-pac" => "https://www1.gcenter-hyogo.jp/contents_parts/ConcertCalendar.aspx",
        "festival-hall" => "https://www.festivalhall.jp/events/list/",
        "nara100" => "https://www.nara100.com/calendar/l_event1.html",
        _ => return None,
    })
}

// Enforce the same narrow provenance on first publication and snapshot reuse.
pub fn source(venue: &Venue, url: &Url, date: NaiveDate) -> bool {
    if index(&venue.id) != Some(venue.schedule_url.as_str())
        || url.origin() != venue.schedule_url.origin()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return false;
    }
    let path = url.path();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if venue.id == "hyogo-pac" {
        return path == "/contents_parts/ConcertDetail.aspx"
            && url
                .query()
                .and_then(|q| q.strip_prefix("kid=")?.split_once("&sid="))
                .is_some_and(|(kid, sid)| digits(kid) && digits(sid))
            || url == &month_url(venue, date);
    }
    if url.query().is_some() {
        return false;
    }
    match venue.id.as_str() {
        "minamiza" => path
            .strip_prefix("/play/schedules/detail/")
            .and_then(|s| s.strip_suffix('/'))
            .is_some_and(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_%".contains(&b))
                    && !s.to_ascii_lowercase().contains("%2f")
            }),
        "festival-hall" => {
            url == &month_url(venue, date)
                || path
                    .strip_prefix("/events/")
                    .and_then(|s| s.strip_suffix('/'))
                    .is_some_and(digits)
        }
        "nara100" => path.strip_prefix("/calendar/").is_some_and(|file| {
            let Some((hall, slot)) = file.split_once("_event") else {
                return false;
            };
            matches!(hall, "l" | "m" | "s") && matches!(slot, "1.html" | "2.html" | "3.html")
        }),
        _ => false,
    }
}

pub fn month_url(venue: &Venue, date: NaiveDate) -> Url {
    let mut url = venue.schedule_url.clone();
    if venue.id == "hyogo-pac" {
        url.set_query(Some(&date.format("md=0&ge=&ho=0&y=%Y&m=%-m&").to_string()));
    } else {
        url.set_path(&date.format("/events/list/%Y/%m/").to_string());
    }
    url
}

fn excluded(text: &str) -> bool {
    let compact: String = text.split_whitespace().collect();
    [
        "休演",
        "中止",
        "貸切",
        "貸し切り",
        "関係者",
        "非公開",
        "一般入場不可",
        "招待者のみ",
        "学校法人",
        "学校公演",
        "学校鑑賞",
        "小学校",
        "中学校",
        "高等学校",
        "高校生限定",
        "社内",
        "社員限定",
        "社員のみ",
        "学校行事",
        "一般非公開",
        "会員限定",
        "卒業式",
        "入学式",
        "説明会",
        "セミナー",
        "勉強会",
        "講習",
        "ピラティス",
        "ストレッチ",
        "講座",
        "会議",
        "研修",
        "講演会",
        "式典",
        "総会",
        "学会",
        "二十歳のつどい",
        "全国大会",
        "(準)",
        "（準）",
        "リハーサル",
        "仕込み",
        "休館",
        "設備点検",
    ]
    .iter()
    .any(|s| compact.contains(s))
}

fn clocks(text: &str) -> Option<Times> {
    billing::starts(&format!("開演 {text}"))
}

fn number(text: &str) -> Option<u32> {
    text.trim()
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn month(text: &str) -> Option<NaiveDate> {
    let (y, m) = text.split_once(['年', '.'])?;
    NaiveDate::from_ymd_opt(y.trim().parse().ok()?, number(m)?, 1)
}

fn linked(title: &str, node: ElementRef<'_>, doc: &Document) -> Option<ScrapedEvent> {
    let mut show = event(title)?;
    show.details_url = Some(
        node.select(css!("a[href]"))
            .next()
            .and_then(|a| doc.url.join(a.attr("href")?).ok())
            .filter(|u| u.origin() == doc.url.origin())
            .unwrap_or_else(|| doc.url.clone())
            .into(),
    );
    Some(show)
}

pub fn monthly(venue: &Venue, doc: &Document, expected: NaiveDate) -> Option<ScrapedSchedule> {
    let html = Html::parse_document(&doc.html);
    let mut days = Days::new();
    let hyogo = venue.id == "hyogo-pac";
    let (heading, items) = if hyogo {
        (css!("h2.under"), css!("div.schedule"))
    } else {
        (css!("h2.year-month"), css!(".performance-info"))
    };
    let printed = month(&element_text(html.select(heading).next()?)?)?;
    if printed != expected {
        return None;
    }
    let mut seen = false;
    for card in html.select(items) {
        seen = true;
        if hyogo {
            let label = select_text(card, css!(".date"))?;
            let day = if let Some((year, rest)) = label.split_once('年') {
                if year.parse::<i32>().ok()? != printed.year() {
                    return None;
                }
                rest
            } else {
                &label
            };
            let (m, d) = month_day(day)?;
            if m != printed.month() {
                return None;
            }
            let date = printed.with_day(d)?;
            let heading = card.select(css!(".meinTtl")).next()?;
            let title = element_text(heading)?;
            let ticket = select_text(card, css!(".ticket .txt")).unwrap_or_default();
            if excluded(&title) || excluded(&ticket) {
                continue;
            }
            let compact: String = ticket.split_whitespace().collect();
            // Notices can mention other shows or pre-show activities first.
            let starts = compact
                .split_once("・開演")
                .or_else(|| compact.split_once("開演"))
                .map_or("", |(_, s)| {
                    s.split(['（', '(', '・', '開']).next().unwrap_or_default()
                });
            add(&mut days, date, linked(&title, heading, doc)?, clocks(starts)?, card)?;
        } else {
            let date = printed.with_day(number(&select_text(card, css!("._date"))?)?)?;
            if card.select(css!("._txt-only")).next().is_some() {
                continue;
            }
            let mut details = card.select(css!("._detail")).peekable();
            details.peek()?;
            for detail in details {
                let heading = detail.select(css!("._title")).next()?;
                let title = element_text(heading)?;
                if excluded(&title)
                    || excluded(&select_text(detail, css!(".tbl-perform-info")).unwrap_or_default())
                {
                    continue;
                }
                let mut times = Times::new();
                for row in detail.select(css!("tr")) {
                    if select_text(row, css!("th")).as_deref() == Some("開演") {
                        times.extend(clocks(&select_text(row, css!("td")).unwrap_or_default())?);
                    }
                }
                add(&mut days, date, linked(&title, heading, doc)?, times, detail)?;
            }
        }
    }
    (seen
        || html
            .root_element()
            .text()
            .any(|s| s.contains("公演はありません")))
    .then(|| finish(days, &venue.id, doc.url.as_str()))
}

// File numbers are rotating slots, not month offsets. Check the selected tab
// on each hall independently, including around New Year.
pub fn nara(doc: &Document) -> Option<(NaiveDate, ScrapedSchedule)> {
    let html = Html::parse_document(&doc.html);
    let printed = html
        .select(css!("#main_bar .box2 a"))
        .find_map(|a| month(&element_text(a)?))?;
    let mut days = Days::new();
    let mut seen = false;
    let mut continuation = None;
    for row in html.select(css!("table.table_01 tr")) {
        let mut cells = row.select(css!("td"));
        let Some(day) = cells.next() else { continue };
        // The small hall sometimes omits the opening tr on continuation
        // rows. HTML5 reparents the lone cell under a new implicit row.
        let (day, cell) = if let Some((day_number, remaining)) = continuation.take() {
            if remaining > 1 {
                continuation = Some((day_number, remaining - 1));
            }
            (day_number, day)
        } else {
            let day_number = number(&element_text(day)?)?;
            let span = day.attr("rowspan").unwrap_or("1").parse::<u32>().ok()?;
            if span > 1 {
                continuation = Some((day_number, span - 1));
            }
            (day_number, cells.nth(1)?)
        };
        seen = true;
        if cell.select(css!("img[src$='time.gif']")).next().is_none() {
            continue;
        }
        // Short months still have empty, visually hidden rows through day 31.
        let date = printed.with_day(day)?;
        let mut title = String::new();
        let mut times = String::new();
        let mut in_time = false;
        for node in cell.descendants() {
            if let Some(el) = ElementRef::wrap(node) {
                if el.value().name() == "img" {
                    if in_time {
                        break;
                    }
                    in_time = el.attr("src")?.ends_with("time.gif");
                }
                if el.value().name() == "br" {
                    if in_time {
                        break;
                    }
                    title.push(' ');
                }
            } else if let Some(text) = node.value().as_text() {
                if in_time {
                    times.push_str(text);
                } else {
                    title.push_str(text);
                }
            }
        }
        if excluded(&element_text(cell)?)
            || title.contains("映画上映会")
            || title.contains("こころの劇場")
            || title.contains("ヨガ")
        {
            continue;
        }
        let mut show = event(&title)?;
        show.details_url = Some(doc.url.to_string());
        add(&mut days, date, show, clocks(&times)?, cell)?;
    }
    seen.then(|| (printed, finish(days, "nara100", doc.url.as_str())))
}

#[cfg(test)]
mod tests;
