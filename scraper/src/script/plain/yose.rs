//! Bounded public calendars. Never follow links in either document.
use html_scraper::ElementRef;

use super::*;
use crate::script::parse_japanese_date;

// Match the venue field, never the title, directions or organizer. 島之内寄席
// is a series at 角座. That hall, 繁昌亭 and 喜楽館 have primary collectors.
pub const ASSOCIATION: [(&str, &str, &str); 7] = [
    ("dorakutei", "動楽亭", "大阪市"),
    ("mondo-yose", "門戸寄席", "西宮市"),
    ("shichifukuza", "七福座", "姫路市"),
    ("yonenaritei", "よねなり亭", "大阪市"),
    ("namikiza", "道頓堀ミュージアム並木座", "大阪市"),
    ("rakugo-museum", "落語みゅーじあむ", "池田市"),
    ("kyozome", "京染会館", "京都市"),
];

fn hall(location: &str) -> Option<&'static str> {
    let (name, address) = location.split_once(['（', '(']).unwrap_or((location, ""));
    let name = name.trim().trim_end_matches("6階").trim();
    ASSOCIATION.iter().find_map(|&(id, label, city)| {
        let address = address.trim_start();
        let address = ["大阪府", "兵庫県", "京都府"]
            .iter()
            .find_map(|prefix| address.strip_prefix(prefix))
            .unwrap_or(address);
        (name == label && (address.starts_with(city) || location == label)).then_some(id)
    })
}

fn fact(text: &str) -> bool {
    static CONTACT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[@＠]|https?://|(?:\p{Nd}[\s()（）ー‐−-]*){7}").unwrap());
    // Season titles may include two consecutive years ("2031-2032").
    static SEASON: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b20[0-9]{2}-20[0-9]{2}\b").unwrap());
    !CONTACT.is_match(&SEASON.replace_all(text, ""))
        && !["問合", "問い合わせ", "予約先", "電話", "メール"]
            .iter()
            .any(|s| text.contains(s))
}

fn show(title: &str) -> Option<ScrapedEvent> {
    fact(title).then(|| event(title)).flatten()
}

fn starts(text: &str) -> Times {
    if ["未定", "調整中", "頃", "ごろ", "または", "又は"]
        .iter()
        .any(|s| text.contains(s))
    {
        return Times::new();
    }
    // Some 角座 cards use a start suffix instead of 開演. Never
    // interpret booking or admission opening times as performance starts.
    static START: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"([0-9０-９]{1,2}[:：][0-9０-９]{2})\s*開始").unwrap());
    billing::starts(&START.replace_all(text, "${1}開演")).unwrap_or_default()
}

pub fn association(
    document: &Document,
    today: NaiveDate,
) -> Option<BTreeMap<&'static str, ScrapedSchedule>> {
    let html = Html::parse_document(&document.html);
    let mut schedules = BTreeMap::<_, Days>::new();
    let mut recognized = false;
    let end = today
        .with_day(1)?
        .checked_add_months(chrono::Months::new(3))?;
    // The all-month tab and month tabs repeat entries. Keep the same
    // date/time/venue/title identity as the snapshot.
    let mut bills = BTreeMap::<_, ScrapedEvent>::new();
    for (index, row) in html
        .select(css!(".rakugo_info_list .tab_body .rakugo_info_box"))
        .enumerate()
    {
        if index >= 1024 {
            return None;
        }
        // The first paragraph is an empty anchor. Read only the three
        // schedule paragraphs, stopping before prices and contact details.
        let mut fields = row
            .select(css!(".post-description p"))
            .filter_map(element_text);
        let (Some(when), Some(place)) = (fields.next(), fields.next()) else {
            continue;
        };
        let date = parse_japanese_date(&when);
        recognized |= date.is_some();
        let Some(id) = hall(place.lines().next()?) else {
            continue;
        };
        let date = date?;
        if date < today || date >= end {
            continue;
        }
        let title = select_text(row, css!(".text_in h3"))?;
        if title.contains("中止") {
            continue;
        }
        let mut show = show(&title)?;
        let times = starts(&when);
        show.sellers = sellers::capture(row);
        let key = (id, date, times, show.name.clone());
        if let Some(first) = bills.get_mut(&key) {
            first.sellers.merge(&show.sellers);
            continue;
        }
        if let Some(cast) = fields.next() {
            for line in cast.lines().filter(|l| fact(l)) {
                // Restrict unlabelled billing to performer names, including
                // quoted 演目. Ignore prose, prices and the intervening break.
                if [
                    "桂",
                    "笑福亭",
                    "月亭",
                    "林家",
                    "露の",
                    "森乃",
                    "旭堂",
                    "豊来家",
                    "京山",
                ]
                .iter()
                .any(|prefix| line.starts_with(prefix))
                {
                    billing::line(&mut show, line, None);
                }
            }
        }
        bills.insert(key, show);
    }
    for ((id, date, times, _), show) in bills {
        expand(schedules.entry(id).or_default(), date, show, times)?;
    }
    recognized.then(|| {
        schedules
            .into_iter()
            .map(|(id, days)| (id, finish(days, id, document.url.as_str())))
            .collect()
    })
}

fn kadoza_cast(show: &mut ScrapedEvent, cast: ElementRef<'_>) {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"^[\p{Han}ぁ-んァ-ヶー々A-Za-z0-9０-９・＆&. ]{1,24}(?:[（(][^()（）]{1,24}[）)])?。?$"
    ).unwrap()
    });
    for line in lines(cast) {
        if !fact(&line)
            || ["発表", "未定", "出演者", "決定", "予定", "による", "ほかの"]
                .iter()
                .any(|s| line.contains(s))
        {
            continue;
        }
        for name in line.split(['、', '/', '／']).map(str::trim) {
            if NAME.is_match(name) && !name.ends_with("の部") && !matches!(name, "他" | "ほか")
            {
                billing::line(show, name.trim_end_matches('。'), Some("出演"));
            }
        }
    }
}

pub fn kadoza(document: &Document, month: NaiveDate) -> Option<ScrapedSchedule> {
    let html = Html::parse_document(&document.html);
    let nav = html.select(css!(".month-nav")).next()?;
    if select_text(nav, css!(".year"))?.parse::<i32>().ok()? != month.year()
        || select_text(nav, css!(".this-month"))?.parse::<u32>().ok()? != month.month()
    {
        return None;
    }
    let list = html.select(css!(".event-list")).next()?;
    let mut days = Days::new();
    for (index, row) in list.select(css!("li")).enumerate() {
        if index >= 256 {
            return None;
        }
        let heading = select_text(row, css!(".event-data"))?;
        let (m, d) = heading.trim().split_once('.')?;
        if m.parse::<u32>().ok()? != month.month() {
            return None;
        }
        let day = d
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()?;
        let date = month.with_day(day)?;
        let title = select_text(row, css!(".event-title"))?;
        if title.contains("中止") {
            continue;
        }
        let mut show = show(&title)?;
        let mut times = Times::new();
        let mut cast = None;
        for label in row.select(css!(".summary-list dt")) {
            let Some(field) = label
                .next_sibling_element()
                .filter(|el| el.value().name() == "dd")
            else {
                continue;
            };
            match element_text(label)?.as_str() {
                "公演時間" => times = starts(&element_text(field).unwrap_or_default()),
                "出演" => cast = Some(field),
                _ => {}
            }
        }
        // A single row can advertise separate casts for multiple performances.
        if let Some(cast) = cast
            && times.len() <= 1
        {
            kadoza_cast(&mut show, cast);
        }
        add(&mut days, date, show, times, row)?;
    }
    Some(finish(days, "kadoza", document.url.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTH: &str = include_str!("../../../tests/fixtures/kadoza-synthetic.html");
    const LIST: &str = include_str!("../../../tests/fixtures/association-synthetic.html");

    fn doc(html: &str) -> Document {
        Document {
            user_agent: "test",
            url: "https://example.invalid/calendar".parse().unwrap(),
            html: html.to_owned(),
        }
    }

    #[test]
    fn calendar_routes_only_known_halls_and_deduplicates_tabs() {
        assert!(fact("例会 2031-2032"));
        assert!(!fact("例会 ０００ー０００ー００００"));
        let today = NaiveDate::from_ymd_opt(2031, 12, 25).unwrap();
        let (first, tail) = LIST.rsplit_once("ご予約").unwrap();
        let repeated = format!(r#"{first}<a href="https://eplus.jp/sample">ご予約</a>{tail}"#);
        let all = association(&doc(&repeated), today).unwrap();
        assert_eq!(all.len(), ASSOCIATION.len());
        for (id, _, _) in ASSOCIATION {
            let days = &all[id].events_by_date;
            assert_eq!(days.len(), 1);
            assert_eq!(days[0].date, today);
            assert_eq!(days[0].events.len(), 1);
            let show = &days[0].events[0];
            assert_eq!(show.venue_id, id);
            assert_eq!(show.sellers.links.len(), usize::from(id == "dorakutei"));
            assert_eq!(show.performers, ["桂 見本", "林家 例子"]);
            assert_eq!(show.program, ["架空"]);
            assert_eq!(
                show.starts_at,
                if id == "mondo-yose" {
                    None
                } else {
                    NaiveTime::from_hms_opt(14, 0, 0)
                }
            );
        }
        assert!(
            association(&doc(LIST), today.succ_opt().unwrap())
                .unwrap()
                .is_empty()
        );
        assert!(
            association(&doc(&LIST.replace("2031年12月25", "2032年3月1")), today)
                .unwrap()
                .is_empty()
        );
        assert!(association(&doc(&LIST.replace("12月25", "12月32")), today).is_none());
        assert!(association(&doc("<div></div>"), today).is_none());
    }

    #[test]
    fn month_requires_matching_navigation_valid_dates_and_explicit_starts() {
        let date = NaiveDate::from_ymd_opt(2031, 12, 1).unwrap();
        let rows = kadoza(&doc(MONTH), date).unwrap().events_by_date;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].events[0].performers, ["見本コンビ", "桂例子"]);
        let times: Vec<_> = rows
            .iter()
            .flat_map(|day| day.events.iter().map(|e| e.starts_at))
            .collect();
        assert_eq!(
            times,
            [
                NaiveTime::from_hms_opt(13, 30, 0),
                NaiveTime::from_hms_opt(11, 0, 0),
                NaiveTime::from_hms_opt(18, 15, 0),
                None
            ]
        );
        for input in [
            MONTH.replace("2031", "2032"),
            MONTH.replace("12.25", "01.25"),
            MONTH.replace("12.26", "12.32"),
            MONTH.replace("空想寄席", "test@example.invalid"),
            MONTH.replace("空想寄席", "000-0000-0000"),
        ] {
            assert!(kadoza(&doc(&input), date).is_none());
        }
        for uncertain in [
            "開場11:30 開演25:00",
            "受付開始11:00",
            "開演14時頃",
            "14時または15時開演",
        ] {
            assert!(starts(uncertain).is_empty());
        }
    }
}
