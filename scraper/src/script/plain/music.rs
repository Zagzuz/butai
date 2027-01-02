//! Static monthly live-house schedules. Never follow links in event cards.
use super::*;
use html_scraper::ElementRef;
use url::Url;

pub fn index(id: &str) -> Option<&'static str> {
    Some(match id {
        "zepp-namba" => "https://www.zepp.co.jp/hall/namba/schedule/",
        "zepp-osaka-bayside" => "https://www.zepp.co.jp/hall/osakabayside/schedule/",
        "bigcat" => "https://bigcat-live.com/schedule",
        "janus" => "https://janusosaka.com/schedule/",
        "takutaku" => "https://takutaku.jp/schedule/",
        "kyoto-muse" => "http://www.muse-live.com/kyoto/liveschedule.html",
        "chicken-george" => "https://www.chicken-george.co.jp/schedule/",
        _ => return None,
    })
}

pub fn month_url(venue: &Venue, date: NaiveDate) -> Url {
    let mut url = venue.schedule_url.clone();
    match venue.id.as_str() {
        "zepp-namba" | "zepp-osaka-bayside" => {
            url.set_query(Some(&date.format("_y=%Y&_m=%-m").to_string()))
        }
        "bigcat" => url.set_path(&date.format("/%Y/%-m").to_string()),
        "janus" | "chicken-george" => url.set_path(&date.format("/schedule/%Y-%m/").to_string()),
        "takutaku" => url.set_query(Some(&date.format("date=%Y-%m-01").to_string())),
        "kyoto-muse" => url.set_query(Some(&date.format("year=%Y&month=%m").to_string())),
        _ => {}
    }
    url
}

pub fn source(venue: &Venue, url: &Url, date: NaiveDate) -> bool {
    let Some(base) = index(&venue.id) else {
        return false;
    };
    if base != venue.schedule_url.as_str() {
        return false;
    }
    if url == &month_url(venue, date) {
        return true;
    }
    let Some(path) = url.as_str().strip_prefix(base) else {
        return false;
    };
    match venue.id.as_str() {
        "zepp-namba" | "zepp-osaka-bayside" => path
            .strip_prefix("single/?rid=")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
        "chicken-george" => path
            .strip_prefix(&date.format("%Y/%m/%d/").to_string())
            .is_some_and(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())),
        _ => false,
    }
}

fn date(month: NaiveDate, m: &str, d: &str) -> Option<NaiveDate> {
    (m.parse::<u32>().ok()? == month.month()).then_some(())?;
    month.with_day(d.parse().ok()?)
}

fn clock(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()
}

// Only clocks immediately attached to START. Ticket deadlines in the
// same paragraph and an OPEN without a START are not performances.
fn starts(text: &str) -> Option<Times> {
    static START: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:\bstart\b|開演)\s*[:：]?\s*([0-9]{1,2}:[0-9]{2})").unwrap()
    });
    START.captures_iter(text).map(|c| clock(&c[1])).collect()
}

fn billing(title: Option<String>, acts: Option<String>) -> Option<ScrapedEvent> {
    let mut show = event(title.as_ref().or(acts.as_ref())?)?;
    if let Some(acts) = acts {
        for act in acts.split(['/', '／', '\n']).map(str::trim) {
            let act = act.strip_prefix("出演：").unwrap_or(act).trim();
            let act = act.trim_start_matches(['・', '…', '.', ' ']);
            if act.is_empty()
                || act.to_ascii_lowercase().starts_with("and more")
                || act.contains("://")
                || act.contains("ご覧ください")
                || act.contains("詳しくは")
                || act.contains("チケット")
                || act.contains(['¥', '￥'])
                || act.starts_with('■')
                || matches!(act, "出演者" | "出演" | "【O.A.】" | "【Support Member】")
                || act.starts_with(['※', '＜', '¥', '￥'])
            {
                continue;
            }
            if show.performers.len() >= 64 || act.chars().count() > 128 {
                return None;
            }
            show.performers.push(act.to_owned());
        }
    }
    Some(show)
}

fn zepp(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    let title = select_text(card, css!(".sch-content-text__ttl"));
    // Zepp separates groups in long lineups with hair spaces.
    let acts = card
        .select(css!(".sch-content-text__performer"))
        .next()
        .and_then(|e| {
            let raw = e.text().collect::<String>();
            if raw.contains('\u{200a}') {
                Some(raw.replace('\u{200a}', "/"))
            } else {
                element_text(e)
            }
        });
    if card.value().classes().any(|s| s == "sch-private")
        || [title.as_deref(), acts.as_deref()]
            .into_iter()
            .flatten()
            .any(|s| s.trim().eq_ignore_ascii_case("private"))
    {
        return Some(());
    }
    let year = select_text(card, css!(".sch-content-date__year"))?;
    if year.parse::<i32>().ok()? != month.year() {
        return None;
    }
    let md = select_text(card, css!(".sch-content-date__month"))?;
    let (m, d) = md.split_once('.')?;
    let mut show = billing(title, acts)?;
    show.details_url = card.attr("href").map(str::to_owned);
    let mut times = Times::new();
    for time in card
        .select(css!(".sch-content-text-date__start"))
        .filter_map(element_text)
    {
        if time.contains(':') {
            times.insert(clock(&time)?);
        }
    }
    add(days, date(month, m, d)?, show, times, card)
}

fn bigcat(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    let md = select_text(card, css!(".date_txt"))?;
    let (m, d) = md.split_once('.')?;
    let title = select_text(card, css!(".info .ttl"))?;
    // LIVE INFO mixes the bill and sales instructions. Only read the
    // first billing paragraph. Artist names can themselves be links.
    let acts = select_text(card, css!(".artist")).or_else(|| {
        let p = card
            .select(css!(".detail_live li:first-child dd p"))
            .next()?;
        let bill = element_text(p)?;
        if bill.starts_with("＜会場")
            || bill.contains("チケット")
            || bill.contains(['¥', '￥', '。'])
            || bill.contains("注意事項")
            || bill.contains("こちら")
        {
            return None;
        }
        let bill = bill.trim_start_matches('■');
        Some(if let Some(list) = bill.strip_prefix("出演") {
            list.trim_start_matches(['：', ':', '\n', ' '])
                .replace('・', "/")
        } else {
            bill.to_owned()
        })
    });
    let show = billing(Some(title), acts)?;
    let mut times = Times::new();
    for field in card.select(css!(".detail_live dl")) {
        if select_text(field, css!("dt")).as_deref() == Some("START")
            && let Some(time) = select_text(field, css!("dd"))
            && time.contains(':')
        {
            times.insert(clock(&time)?);
        }
    }
    add(days, date(month, m, d)?, show, times, card)
}

fn janus(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    let m = select_text(card, css!(".c-scheduleList__date--month"))?;
    let d = select_text(card, css!(".c-scheduleList__date--date"))?;
    let show = billing(
        Some(select_text(card, css!(".c-scheduleList__head--title"))?),
        select_text(card, css!(".c-scheduleList__head--act")),
    )?;
    let mut times = Times::new();
    for label in card.select(css!(".c-scheduleList__body dt")) {
        if element_text(label).as_deref() == Some("OPEN/START") {
            let value = label.next_sibling_element()?;
            if value.value().name() != "dd" {
                return None;
            }
            for line in lines(value) {
                if let Some((_, start)) = line.split_once('/')
                    && start.contains(':')
                {
                    times.insert(clock(start)?);
                }
            }
        }
    }
    add(days, date(month, m.trim_end_matches('/'), &d)?, show, times, card)
}

fn muse(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    let day =
        NaiveDate::parse_from_str(card.attr("id")?.strip_prefix("schedule_")?, "%Y%m%d").ok()?;
    if day.with_day(1)? != month {
        return None;
    }
    let title = select_text(card, css!("dd h3"))?;
    if title.starts_with("【公演延期】") || title.starts_with("【公演中止】") {
        return Some(());
    }
    let show = billing(Some(title), select_text(card, css!("dd h4")))?;
    let meta = select_text(card, css!("dd p")).unwrap_or_default();
    add(days, day, show, starts(&meta)?, card)
}

fn chicken(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    let day =
        NaiveDate::parse_from_str(card.select(css!("time")).next()?.attr("datetime")?, "%Y/%m/%d")
            .ok()?;
    if day.with_day(1)? != month {
        return None;
    }
    let mut show = billing(
        Some(select_text(card, css!(".item-title"))?),
        select_text(card, css!(".item-artist")),
    )?;
    show.details_url = card
        .select(css!(".item-title a"))
        .next()
        .and_then(|a| a.attr("href"))
        .map(str::to_owned);
    let meta = select_text(card, css!(".item-meta")).unwrap_or_default();
    add(days, day, show, starts(&meta)?, card)
}

// The first paragraph is a dated heading. Subsequent paragraphs can
// include prose, videos and ticket offers, so use only linked act names
// from the bill and consecutive bullet rows.
fn takutaku(card: ElementRef, month: NaiveDate, days: &mut Days) -> Option<()> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^(\d{1,2})/(\d{1,2})\s*[(（][月火水木金土日祝休 ]+[)）]",
            r"(?:\s*[,、]\s*(\d{1,2})\s*[(（][月火水木金土日祝休 ]+[)）])?\s*(.*)$"
        ))
        .unwrap()
    });
    let mut paragraphs = card
        .select(css!(".schedule__item__description > p"))
        .filter(|p| element_text(*p).is_some());
    let heading = element_text(paragraphs.next()?)?;
    let parts = HEADING.captures(&heading)?;
    let day = date(month, &parts[1], &parts[2])?;
    let bill = paragraphs.next();
    let label = bill.and_then(element_text).unwrap_or_default();
    if parts[4].starts_with("貸切") || label.starts_with("貸切") {
        return Some(());
    }
    let mut acts = Vec::new();
    let first_act = bill.and_then(|p| select_text(p, css!("a")));
    if first_act.is_some_and(|name| label.starts_with(&name))
        || label.starts_with(['⚫', '●'])
        || label.starts_with("出演")
        || label.starts_with("Host")
        || parts.get(3).is_some()
    {
        for row in bill.into_iter().chain(paragraphs.take_while(|p| {
            element_text(*p).is_some_and(|s| s.starts_with(['⚫', '●']) || s.starts_with("ゲスト"))
        })) {
            acts.extend(row.select(css!("a")).filter_map(element_text));
        }
    }
    let title = if parts[4].is_empty() {
        if label.contains('。') || label.is_empty() {
            return None;
        }
        if label.starts_with(['⚫', '●']) {
            acts.join(" / ")
        } else {
            let name = label.split('【').next()?.trim();
            if acts.is_empty() {
                acts.push(name.to_owned());
            }
            name.to_owned()
        }
    } else {
        parts[4].to_owned()
    };
    let show = billing(Some(title), Some(acts.join("\n")))?;
    let meta = select_text(card, css!(".schedule__item__metas")).unwrap_or_default();
    if let Some(second) = parts.get(3) {
        let other = date(month, &parts[1], second.as_str())?;
        if other <= day {
            return None;
        }
        // Two-day entries repeat the dates beside the individual starts.
        let (_, first) = meta.split_once(&day.format("%-m/%-d(").to_string())?;
        let (a, b) = first.split_once(&other.format("%-m/%-d(").to_string())?;
        add(days, day, show.clone(), starts(a)?, card)?;
        add(days, other, show, starts(b)?, card)
    } else {
        add(days, day, show, starts(&meta)?, card)
    }
}

type CardParser = fn(ElementRef, NaiveDate, &mut Days) -> Option<()>;

fn parse(id: &str, html: &str, month: NaiveDate) -> Option<Days> {
    let (selector, parse_card): (&Selector, CardParser) = match id {
        "zepp-namba" | "zepp-osaka-bayside" => (css!(".sch-content"), zepp),
        "bigcat" => (css!(".archive_block"), bigcat),
        "janus" => (css!("article.c-scheduleList"), janus),
        "takutaku" => (css!(".schedule__item"), takutaku),
        "kyoto-muse" => (css!("div.schedule"), muse),
        "chicken-george" => (css!(".schedule-list article.item"), chicken),
        _ => return None,
    };
    let html = Html::parse_document(html);
    let mut days = Days::new();
    let mut found = false;
    for card in html.select(selector) {
        parse_card(card, month, &mut days)?;
        found = true;
    }
    found.then_some(days)
}

pub fn monthly(venue: &Venue, doc: &Document, month: NaiveDate) -> Option<ScrapedSchedule> {
    if doc.url != month_url(venue, month) {
        return None;
    }
    let mut days = parse(&venue.id, &doc.html, month)?;
    for (day, shows) in &mut days {
        for show in shows {
            let detail = show
                .details_url
                .as_deref()
                .and_then(|href| doc.url.join(href).ok())
                .filter(|url| source(venue, url, *day));
            show.details_url = Some(detail.as_ref().unwrap_or(&doc.url).to_string());
        }
    }
    Some(finish(days, &venue.id, doc.url.as_str()))
}

#[cfg(test)]
mod tests;
