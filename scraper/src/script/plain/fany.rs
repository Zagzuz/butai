//! Public search form results only. Never follow the load-more script or sales links.
use super::*;
use html_scraper::ElementRef;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Listing {
    pub date: NaiveDate,
    pub time: String,
    pub venue: String,
    pub title: String,
    pub performers: Vec<String>,
    pub url: Url,
    pub status: Option<String>,
}

pub struct Page {
    pub listings: Vec<Listing>,
    pub next: Option<NaiveDate>,
}

pub fn detail(url: &Url) -> bool {
    url.as_str()
        .strip_prefix("https://ticket.fany.lol/reception/")
        .and_then(|path| path.split_once('/'))
        .is_some_and(|(a, b)| {
            [a, b]
                .iter()
                .all(|s| (1..=12).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()))
        })
}

pub fn priority(label: &str) -> Option<usize> {
    [
        "先着発売中",
        "抽選受付中",
        "先着発売前",
        "抽選受付前",
        "先着発売終了",
        "抽選受付終了",
    ]
    .iter()
    .position(|&s| s == label)
}

fn tickets(row: ElementRef<'_>) -> Option<(Url, Option<String>)> {
    row.select(css!(".fany_g-ticketInfo"))
        .filter_map(|sale| {
            let url = Url::parse(sale.select(css!("a[href]")).next()?.attr("href")?).ok()?;
            if !detail(&url) {
                return None;
            }
            let label = select_text(sale, css!("ul li")).filter(|s| priority(s).is_some());
            Some((url, label))
        })
        .min_by_key(|(_, label)| label.as_deref().and_then(priority).unwrap_or(usize::MAX))
}

// The 出演 field can contain notices as well. Accept compact name lists only.
fn cast(row: ElementRef<'_>) -> Vec<String> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^[\p{Han}\p{Katakana}\p{Hiragana}ー々A-Za-zＡ-Ｚａ-ｚ0-9０-９・＆&！! 　.-]{1,28}$",
        )
        .unwrap()
    });
    row.select(css!("dl"))
        .filter(|dl| select_text(*dl, css!("dt")).as_deref() == Some("出演"))
        .flat_map(|dl| dl.select(css!("dd p.preview_block")))
        .flat_map(lines)
        .filter(|line| {
            !line.contains(['※', '。', '：', ':', '【', '】']) && line.contains(['、', '／'])
        })
        .flat_map(|line| {
            let names = line
                .rsplit(']')
                .next()
                .unwrap_or_default()
                .split(['、', '／'])
                .map(str::trim)
                .filter(|n| NAME.is_match(n) && !n.contains("ほか") && !n.contains("予定"))
                .map(String::from)
                .collect::<Vec<_>>();
            names.into_iter()
        })
        .take(128)
        .collect()
}

pub fn refused(html: &str) -> bool {
    static REFUSAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r#"(?i)<meta\b[^>]*(?:robots|butai)\b[^>]*(?:noindex|none|nosnippet)|<meta\b[^>]*(?:noindex|none|nosnippet)[^>]*(?:robots|butai)\b|<input\b[^>]*type\s*=\s*['"]?password|<(?:title|h1)\b[^>]*>[^<]*(?:access denied|captcha|アクセス制限)"#
    ).unwrap()
    });
    REFUSAL.is_match(html)
}

pub fn parse(html: &str, prefecture: &str, from: NaiveDate, to: NaiveDate) -> Option<Page> {
    let doc = Html::parse_document(html);
    let total = select_text(doc.root_element(), css!(".fany_g-resultCnt"))?
        .strip_suffix('件')?
        .replace(',', "")
        .parse::<usize>()
        .ok()?;
    let results = doc.select(css!("#fany-search-result")).next()?;
    let mut listings = Vec::new();
    let mut dates = Vec::new();
    for header in results.select(css!(".fany_performanceListBox__header")) {
        let raw = select_text(header, css!(".fany_performanceListBox__headerPerformanceDate"))?;
        let date = NaiveDate::parse_from_str(raw.get(..10)?, "%Y/%m/%d").ok()?;
        if date > to || dates.last().is_some_and(|last| date < *last) {
            return None;
        }
        dates.push(date);
        if date < from || raw.contains('～') {
            continue;
        }
        let Some(clock) =
            select_text(header, css!(".fany_performanceListBox__headerOpenStartTime"))
        else {
            continue;
        };
        let Some((_, start)) = clock.split_once("開演") else {
            continue;
        };
        let time = NaiveTime::parse_from_str(start.trim(), "%H:%M")
            .ok()?
            .format("%H:%M")
            .to_string();
        let venue = select_text(header, css!(".fany_performanceListBox__headerVenue"))?;
        let venue = venue
            .strip_suffix(&format!("（{prefecture}）"))?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let title = select_text(header, css!(".fany_performanceListBox__headerTitle"))?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if venue.is_empty()
            || venue.chars().count() > 100
            || title.is_empty()
            || title.chars().count() > 256
        {
            return None;
        }
        let row = ElementRef::wrap(header.parent()?)?;
        let Some((url, status)) = tickets(row) else {
            continue;
        };
        listings.push(Listing {
            date,
            time,
            venue,
            title,
            performers: cast(row),
            url,
            status,
        });
    }
    if dates.len() != total.min(10) {
        return None;
    }
    // Repeat the boundary day: ten results may cut through a day's programme.
    let next = if total > dates.len() {
        let last = (*dates.last()?).max(from);
        if last == from {
            last.succ_opt()
        } else {
            Some(last)
        }
    } else {
        None
    };
    Some(Page {
        listings,
        next: next.filter(|d| *d <= to),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROW: &str = r#"<div><h4 class="fany_performanceListBox__header">
    <span class="fany_performanceListBox__headerPerformanceDate">2032/01/03<span>(土)</span></span>
    <span class="fany_performanceListBox__headerOpenStartTime">開場 10:15 開演 11:00</span>
    <div class="fany_performanceListBox__headerVenue">見本座（大阪府）</div>
    <div class="fany_performanceListBox__headerTitle">新春　寄席</div></h4>
    <dl><dt>出演</dt><dd><p class="preview_block">甲／乙、丙<br>※変更あり</p></dd></dl>
    <dl><dt>説明</dt><dd><p class="preview_block">除外、除外</p></dd></dl>
    <div class="fany_g-ticketInfo"><ul><li>抽選受付終了</li></ul>
    <a href="https://ticket.fany.lol/reception/1/20">先行</a></div>
    <div class="fany_g-ticketInfo"><ul><li>先着発売中</li></ul>
    <a href="https://ticket.fany.lol/reception/2/20">一般</a></div></div>"#;

    fn page(n: usize, rows: &str) -> Option<Page> {
        parse(
            &format!(
                r#"<span class="fany_g-resultCnt">{n}件</span>
        <div id="fany-search-result">{rows}</div>"#
            ),
            "大阪府",
            "2032-01-02".parse().unwrap(),
            "2032-01-31".parse().unwrap(),
        )
    }

    #[test]
    fn only_public_performance_facts_and_explicit_labels() {
        let p = page(1, ROW).unwrap();
        let item = &p.listings[0];
        assert_eq!(
            (&*item.time, &*item.title, &*item.venue),
            ("11:00", "新春 寄席", "見本座")
        );
        assert_eq!(item.performers, ["甲", "乙", "丙"]);
        assert_eq!(item.status.as_deref(), Some("先着発売中"));
        assert_eq!(item.url.path(), "/reception/2/20");
        let absent = ROW
            .replace("抽選受付終了", "")
            .replace("先着発売中", "確認");
        assert!(page(1, &absent).unwrap().listings[0].status.is_none());
        for (a, b) in [
            ("開演", "終演"),
            ("reception", "login"),
            ("ticket.fany.lol", "ticket.fany.lol.example"),
            ("/20", "/20?token=1"),
            ("(土)", "(土)～"),
        ] {
            assert!(page(1, &ROW.replace(a, b)).unwrap().listings.is_empty());
        }
        assert!(page(1, &ROW.replace("大阪府", "東京都")).is_none());
        assert!(page(1, &ROW.replace("11:00", "25:00")).is_none());
    }

    #[test]
    fn count_and_date_boundaries() {
        assert!(refused("<meta name=robots content=noindex>"));
        assert!(refused("<input type=password>"));
        assert!(!refused(ROW));
        assert!(page(0, "").unwrap().listings.is_empty());
        assert!(page(2, ROW).is_none());
        assert!(page(10, &ROW.repeat(10)).unwrap().next.is_none());
        assert_eq!(page(11, &ROW.repeat(10)).unwrap().next.unwrap().day(), 3);
        let same_day = ROW.replace("01/03", "01/02");
        assert_eq!(page(15, &same_day.repeat(10)).unwrap().next.unwrap().day(), 3);
        assert!(page(2, &format!("{ROW}{same_day}")).is_none());
        assert!(page(1, &ROW.replace("01/03", "02/01")).is_none());
    }
}
