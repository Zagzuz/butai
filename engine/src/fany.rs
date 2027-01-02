use crate::fetch::{Fetcher, Stop};
use chrono::{Datelike, Months, NaiveDate};
use common::venue::Venue;
use scraper::script::fany::{self, Listing};
use url::Url;

pub const SEARCH: &str = "https://ticket.fany.lol/search/event";
// Public form options. Osaka's permanent theatres dominate the all-comedy
// search, so use the outside-theatres filter plus the hall names separately.
const SEARCHES: &[(u8, &str, u8, &str)] = &[
    (25, "滋賀県", 30, ""),
    (26, "京都府", 30, ""),
    (28, "兵庫県", 30, ""),
    (29, "奈良県", 30, ""),
    (30, "和歌山県", 30, ""),
    (27, "大阪府", 38, ""),
    (27, "大阪府", 30, "なんばグランド花月"),
    (27, "大阪府", 30, "よしもと漫才劇場"),
    (27, "大阪府", 30, "道頓堀シアター"),
];

pub async fn collect(
    fetcher: &Fetcher,
    source: &Venue,
    today: NaiveDate,
) -> Result<Vec<Listing>, Stop> {
    let end = (today.with_day(1).unwrap() + Months::new(2))
        .pred_opt()
        .unwrap();
    let mut rows = Vec::new();
    let mut requests = 0;
    for &(code, pref, genre, keyword) in SEARCHES {
        let mut from = today;
        loop {
            requests += 1;
            if requests > 220 {
                return Err(Stop::Deferred);
            }
            let mut url = Url::parse(SEARCH).unwrap();
            url.query_pairs_mut()
                .append_pair("prefectures", &code.to_string())
                .append_pair("genre", &genre.to_string())
                .append_pair("keywords", keyword)
                .append_pair("from", &from.format("%Y/%m/%d").to_string())
                .append_pair("to", &end.format("%Y/%m/%d").to_string())
                .append_pair("search_type", "form");
            let doc = fetcher.schedule(source, url).await?;
            if fany::refused(&doc.html) {
                return Err(Stop::Forbidden);
            }
            let page = fany::parse(&doc.html, pref, from, end).ok_or(Stop::InvalidBody)?;
            rows.extend(page.listings);
            let Some(next) = page.next else { break };
            from = next;
        }
    }
    tracing::info!(requests, rows = rows.len(), "Read public FANY results");
    Ok(rows)
}
pub fn dedicated(v: &Venue) -> bool {
    v.id.starts_with("fany-")
        && v.schedule_url
            .as_str()
            .starts_with("https://ticket.fany.lol/search/event?")
}

pub fn supported(v: &Venue) -> bool {
    v.allows_fetch()
        && (dedicated(v)
            || crate::yoshimoto::matches(v)
            || matches!(
                v.id.as_str(),
                "nara100" | "hanjotei" | "dorakutei" | "kadoza" | "meta-valley"
            ))
}

pub fn room(name: &str) -> &str {
    match name {
        "COOL JAPAN PARK OSAKA TTホール" => "よしもとお笑い森ノ宮劇場",
        "COOL JAPAN PARK OSAKA SSホール" => "森ノ宮よしもと漫才劇場",
        "YES THEATER（新喜劇セカンドシアター）" => "YES THEATER",
        "なら100年会館 中ホール" => "なら100年会館",
        "ロームシアター京都 サウスホール" => "ロームシアター京都",
        "たつの市総合文化会館赤とんぼ文化ﾎｰﾙ 大ﾎｰﾙ" => {
            "赤とんぼ文化ホール 大ホール"
        }
        "藤井寺市立市民総合会館(ﾊﾟｰﾌﾟﾙﾎｰﾙ) 大ホール" => {
            "藤井寺パープルホール 大ホール"
        }
        "心斎橋ＰＡＲＣＯ ＳＰＡＣＥ１４" => "心斎橋PARCO SPACE14",
        "ｸﾞﾗﾝｷｭｰﾌﾞ大阪(大阪府立国際会議場) ﾒｲﾝﾎｰﾙ" => {
            "グランキューブ大阪 メインホール"
        }
        "鶴見区区民センター 小ホール" => "鶴見区民センター 小ホール",
        _ => name,
    }
}

// Genre 38 includes performances outside permanent theatres across all
// genres. Limit mixed programmes to the comedy series reviewed for each room.
pub fn show(id: &str, title: &str) -> bool {
    let series: &[&str] = match id {
        "fany-ww" => &[
            "よしもとお笑いライブ",
            "キングオブコント",
            "出張スナックガゼル",
        ],
        "fany-lpag" => &["よしもと落語", "きよしのこの夜"],
        "fany-abc" => &["板尾いつぞう"],
        "fany-cube" => &["M-1グランプリ"],
        "fany-sky" => &["100億年LIVE"],
        "fany-muse" => &["ともだち御一行"],
        "fany-gabu" => &["漫烈"],
        "fany-independent" => &["ザ・プラン9"],
        "fany-chuo" => &["MEKKEMON"],
        "fany-namikiri" => &["紅しょうが"],
        "fany-ytv" => &["橋本・トキ・向井"],
        "fany-parco" => &["R-1グランプリ", "小杉ライブ", "あべやまもと"],
        "fany-may" | "fany-lovely" | "fany-purple" => &["よしもとお笑いライブ"],
        "meta-valley" => &["オーディション1stステージ WEST"],
        _ => return !title.contains("ライブビューイング"),
    };
    series.iter().any(|s| title.contains(s))
}
