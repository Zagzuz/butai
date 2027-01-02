//! Both Selebro venues publish the upcoming bill on one static index.
use super::*;

// Slugs can be words, duplicated dates with suffixes, or mistyped dates.
// Match the printed weekday around the Tokyo year boundary instead.
fn date(md: &str, weekday: &str, today: NaiveDate) -> Option<NaiveDate> {
    let (month, day) = md.split_once('.')?;
    let (month, day) = (month.parse().ok()?, day.parse().ok()?);
    (today.year() - 1..=today.year() + 1)
        .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
        .find(|d| d.format("%a").to_string().eq_ignore_ascii_case(weekday))
}

// The optional second headline doubles as a subtitle. Keep tour names
// with the title and never treat a list of stages as a lineup.
fn billing(title: &str, second: Option<String>) -> Option<ScrapedEvent> {
    let mut show = event(title)?;
    let Some(second) = second else {
        return Some(show);
    };
    if second.contains("会場") || second.contains("ステージ") {
        return Some(show);
    }
    let lower = second.to_ascii_lowercase();
    if [
        "tour",
        "ツアー",
        "anniversary",
        "ワンマン",
        "extra",
        "公演",
        "「",
        "周年",
    ]
    .iter()
    .any(|word| lower.contains(word))
    {
        return event(&format!("{title} {second}"));
    }
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\s+w\s*/|[／\n]|\s+/\s+").unwrap());
    let acts = second
        .strip_prefix("w/")
        .or_else(|| second.strip_prefix("w /"))
        .unwrap_or(&second);
    for act in BREAK.split(acts) {
        let act = act.trim().trim_end_matches(" and more...").trim();
        if act.is_empty()
            || act.chars().count() > 128
            || show.performers.len() >= 64
            || act.contains("://")
        {
            return None;
        }
        show.performers.push(act.to_owned());
    }
    Some(show)
}

pub(super) fn schedule(html: &Html, now: NaiveDateTime, days: &mut Days) -> Option<()> {
    static CLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]{1,2}:[0-9]{2}").unwrap());
    let mut found = false;
    for card in html.select(css!("div.scheduleList > .box")) {
        let day = date(
            &select_text(card, css!(".dateCard .date01"))?,
            &select_text(card, css!(".dateCard .date02"))?,
            now.date(),
        )?;
        let mut show = billing(
            &select_text(card, css!(".event_title01"))?,
            select_text(card, css!(".event_title02")),
        )?;
        show.details_url = card
            .select(css!("a[href]"))
            .next()
            .and_then(|a| a.attr("href"))
            .map(str::to_owned);
        let mut times = Times::new();
        for info in card.select(css!(".infoBox .info")) {
            if select_text(info, css!(".ttl")).as_deref() != Some("START") {
                continue;
            }
            for clock in CLOCK.find_iter(&select_text(info, css!(".txt")).unwrap_or_default()) {
                times.insert(NaiveTime::parse_from_str(clock.as_str(), "%H:%M").ok()?);
            }
        }
        add(days, day, show, times, card)?;
        found = true;
    }
    found.then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = include_str!("../../../tests/fixtures/selebro-synthetic.html");

    fn read(html: &str) -> Option<Days> {
        let mut days = Days::new();
        schedule(
            &Html::parse_document(html),
            "2031-12-30T10:00:00".parse().unwrap(),
            &mut days,
        )?;
        Some(days)
    }

    #[test]
    fn reads_only_billing_and_start_fields_across_new_year() {
        let days = read(INDEX).unwrap();
        assert_eq!(days.len(), 2);
        let slots = &days[&"2031-12-31".parse::<NaiveDate>().unwrap()];
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].title.as_deref(), Some("冬の音"));
        assert_eq!(slots[0].performers, ["甲", "乙", "丙", "丁"]);
        assert_eq!(slots[0].details_url.as_deref(), Some("winter/"));
        assert_eq!(slots[0].starts_at.unwrap().to_string(), "14:00:00");
        assert_eq!(slots[1].starts_at.unwrap().to_string(), "19:30:00");
        let next = &days[&"2032-01-01".parse::<NaiveDate>().unwrap()];
        assert_eq!(next.len(), 2);
        assert!(next.iter().all(|s| s.starts_at.is_none()));
        assert_eq!(next[0].title.as_deref(), Some("春の音 New Year Tour"));
        assert!(next[0].performers.is_empty());
        assert_eq!(next[1].performers, ["見本"]);
        assert!(!format!("{days:?}").contains("private"));
    }

    #[test]
    fn malformed_or_missing_cards_do_not_replace_history() {
        for input in [
            "",
            "<div class=scheduleList></div>",
            &INDEX.replace("01.01", "02.30"),
            &INDEX.replace("19:30", "25:00"),
            &INDEX.replace("春の音", ""),
            &INDEX.replace("冬の音", &"音".repeat(257)),
            &INDEX.replace("見本", &"a／".repeat(65)),
        ] {
            assert!(read(input).is_none());
        }
    }
}
