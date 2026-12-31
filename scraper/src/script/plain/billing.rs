//! The yose sites mix performer lists, showtimes and sales copy. Extract only
//! labelled starts, short billing entries and explicitly marked program items.
use std::sync::LazyLock;

use chrono::NaiveTime;
use common::scraper::ScrapedEvent;
use regex::Regex;

use super::Times;

pub(super) fn showtimes(text: &str, default: Option<&Times>) -> Option<Times> {
    let times = starts(text)?;
    // An undecided or unfamiliar event-specific start overrides the shared
    // time too. 開演前の一席 is a pre-show billing label.
    if times.is_empty()
        && let Some(default) = default
        && !text.replace("開演前", "").contains("開演")
    {
        return Some(default.clone());
    }
    Some(times)
}

pub(super) fn starts(text: &str) -> Option<Times> {
    static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(午[前後])?\s*([0-9]+)\s*(?:[:：]([0-9]+)|時(?:\s*([0-9]+)分|(半))?)").unwrap()
    });
    let text: String = text
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            _ => c,
        })
        .collect();
    let mut times = Times::new();
    for line in text.lines() {
        let mut previous = 0;
        let mut clocks = CLOCK.find_iter(line).peekable();
        while let Some(first) = clocks.next() {
            let mut end = first.end();
            // One 開演 label can apply to a list, but never to the end of a range.
            while let Some(next) = clocks
                .next_if(|next| matches!(line[end..next.start()].trim(), "/" | "／" | "、" | "・"))
            {
                end = next.end();
            }
            let before = line[previous..first.start()].trim_end_matches([' ', ':', '：']);
            let after = line[end..].trim_start();
            previous = end;
            let labels = ["開場", "終演", "受付", "発売", "開演"];
            let prefix = labels.into_iter().find(|label| before.ends_with(label));
            let suffix = labels.into_iter().find(|label| after.starts_with(label));
            // A suffix (including 開場) belongs only to the preceding clock.
            if prefix.is_none()
                && let Some(label) = suffix
            {
                previous = line.len() - after.len() + label.len();
            }
            if prefix.or(suffix) != Some("開演")
                || (prefix.is_none() && after.starts_with("開演前"))
            {
                continue;
            }
            for parts in CLOCK.captures_iter(&line[first.start()..end]) {
                times.insert(clock(parts)?);
            }
        }
    }
    Some(times)
}

fn clock(parts: regex::Captures<'_>) -> Option<NaiveTime> {
    let mut hour: u32 = parts[2].parse().ok()?;
    if let Some(period) = parts.get(1) {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if period.as_str() == "午後" { 12 } else { 0 };
    }
    let minute = match (parts.get(3), parts.get(4), parts.get(5)) {
        (Some(m), _, _) if m.as_str().len() == 2 => m.as_str().parse().ok()?,
        (Some(_), _, _) => return None,
        (_, Some(m), _) => m.as_str().parse().ok()?,
        (_, _, Some(_)) => 30,
        _ => 0,
    };
    NaiveTime::from_hms_opt(hour, minute, 0)
}

pub(super) fn line(show: &mut ScrapedEvent, line: &str, heading: Option<&str>) {
    static QUOTED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"「([^「」\n]{1,60})」|『([^『』\n]{1,60})』").unwrap());
    // A count after a quoted title often runs straight into the performer's name
    // once the title has been removed.
    static MORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:他|ほか)(?:\s*[一二三四五六七八九十0-9０-９]+席)?$").unwrap()
    });
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        // Unlabelled entries need a spaced name, a stage-name prefix or a group suffix.
        Regex::new(
            r"(?x)^(?:
            [\p{Han}ぁ-んァ-ヶー・々]{1,8}\x20[\p{Han}ぁ-んァ-ヶー・々]{1,12}
            | (?:桂|笑福亭|月亭|林家|露の|豊来家|京山|松旭斎)[\p{Han}ぁ-んァ-ヶー・々]{1,12}
            | [\p{Han}ぁ-んァ-ヶー・々]{1,16}(?:研究会|楽団|一座)
        )$",
        )
        .unwrap()
    });
    let (label, body) = line
        .split_once(['：', ':'])
        .filter(|(label, _)| matches!(*label, "出演" | "出演者" | "出演落語家" | "演目"))
        .unwrap_or((heading.unwrap_or_default(), line));
    let program = label == "演目";
    let named = matches!(label, "出演" | "出演者" | "出演落語家");
    if !label.is_empty() && !program && !named {
        return;
    }
    let body = body.replace("～仲入～", "／").replace("～仲入り～", "／");
    for part in body.split(['／', '/', '、']) {
        let part = part.trim();
        if part.is_empty()
            || part.starts_with(['※', '★', '～', '【'])
            || part.contains(['。', '！', '@'])
            || part.ends_with('円')
        {
            continue;
        }
        if program {
            let item = part.trim_matches(['「', '」', '『', '』']).trim();
            if !item.is_empty() && part.chars().count() <= 60 {
                show.program.push(item.to_owned());
            }
            continue;
        }
        let name = QUOTED.replace_all(part, "");
        let name = name.split(['（', '(', '※']).next().unwrap().trim();
        if name.contains(['：', ':']) {
            continue;
        }
        let name = name.strip_prefix("開演前の一席 ").unwrap_or(name);
        let name = MORE.replace(name, "");
        let name = name.trim_end();
        let name = match name {
            "オープニング" | "音曲漫才" if QUOTED.is_match(part) => "",
            _ => name,
        };
        let name = name
            .rsplit_once(' ')
            .filter(|(_, tail)| tail.ends_with('席'))
            .map_or(name, |(name, _)| name);
        if !(name.is_empty() || NAME.is_match(name) || named && name.chars().count() <= 24) {
            continue;
        }
        for captures in QUOTED.captures_iter(part) {
            let (_, [item]) = captures.extract();
            if !item.trim().is_empty() {
                show.program.push(item.split_whitespace().collect());
            }
        }
        if !name.is_empty() && !show.performers.iter().any(|s| s == name) {
            show.performers.push(name.to_owned());
        }
    }
}
