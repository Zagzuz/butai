use super::*;
use cinema::{kyoto_cinema, motoei, uplink_kyoto};
use juso::{nanagei, theater_seven};

const HANJOTEI: &str = include_str!("../../../tests/fixtures/hanjotei-synthetic.html");
const KIRAKUKAN: &str = include_str!("../../../tests/fixtures/kirakukan-synthetic.html");
const DEMACHIZA: &str = include_str!("../../../tests/fixtures/demachiza-synthetic.html");
const SOURCE: &str = "https://venue.invalid/final/";

fn run(parser: Parser, html: &str) -> ScrapeResult {
    let document = Document {
        user_agent: "test",
        url: SOURCE.parse().unwrap(),
        html: html.to_owned(),
    };
    parse(
        parser,
        "sample",
        &document,
        NaiveDate::from_ymd_opt(2031, 12, 31)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap(),
    )
}

fn schedule(parser: Parser, html: &str) -> Vec<EventsByDate> {
    let ScrapeResult::Ok(schedule) = run(parser, html) else {
        panic!("expected a valid schedule");
    };
    for event in schedule.events_by_date.iter().flat_map(|day| &day.events) {
        assert_eq!(event.source_url, SOURCE);
        assert_eq!(event.venue_id, "sample");
        assert_eq!(event.title.as_ref(), Some(&event.name));
        assert_eq!(event.details_url, None);
        assert_eq!(event.contact, None);
        assert_eq!(event.price, None);
    }
    schedule.events_by_date
}

fn time(h: u32, m: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(h, m, 0)
}

#[test]
fn hanjotei_uses_tab_years_and_defaults_only_for_daytime() {
    let days = schedule(hanjotei, HANJOTEI);
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].date.to_string(), "2031-12-31");
    let day = &days[0].events[0];
    assert_eq!(day.name, "年末の会");
    assert_eq!(day.starts_at, time(13, 30));
    assert_eq!(day.performers, ["星野光", "月亭架空", "桂朝顔"]);
    assert_eq!(day.program, ["星の旅", "青い空"]);
    assert_eq!(days[1].date.to_string(), "2032-01-01");
    let next = &days[1].events;
    assert_eq!(next.len(), 3);
    assert_eq!(next[0].name, "夜の会");
    assert_eq!(next[0].starts_at, None);
    assert_eq!(next[1].performers, ["桂朝顔", "笑福亭見本"]);
    assert_eq!(next[1].starts_at, time(14, 30));
    assert_eq!(next[2].starts_at, time(17, 0));
    assert_eq!(next[2].name, "年始の会");
    let different_year = HANJOTEI.replace("2032", "2033");
    assert_eq!(schedule(hanjotei, &different_year)[1].date.year(), 2033);
    let undecided = HANJOTEI.replace("★配信あり", "開演：未定");
    assert_eq!(schedule(hanjotei, &undecided)[0].events[0].starts_at, None);
}

#[test]
fn kirakukan_keeps_hidden_shows_and_billing_order_without_ticket_text() {
    let days = schedule(kirakukan, KIRAKUKAN);
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].events.len(), 1);
    let noon = &days[0].events[0];
    assert_eq!(noon.name, "昼席");
    assert_eq!(noon.starts_at, time(14, 0));
    assert_eq!(noon.performers, ["桂 例子", "笑福亭 見本", "林家 雪"]);
    assert_eq!(days[1].date.to_string(), "2032-01-01");
    assert_eq!(days[1].events.len(), 1);
    let late = &days[1].events[0];
    assert_eq!(late.name, "新春の会");
    assert_eq!(late.starts_at, time(18, 45));
    assert_eq!(late.performers, ["桂 例子", "林家 雪", "見本楽団"]);
    assert_eq!(late.program, ["雪の日", "お正月"]);
}

#[test]
fn kirakukan_hidden_placeholder_alone_cannot_confirm_an_empty_schedule() {
    for attributes in [r#"class="noPlan is-hide""#, r#"hidden class="noPlan""#] {
        let html = format!(
            r#"<div id="monthList"><ul><li {attributes}>現在決まっている予定はありません。</li></ul></div>"#
        );
        assert_eq!(run(kirakukan, &html), ScrapeResult::Error);
    }
}

#[test]
fn demachiza_keeps_screening_starts_and_skips_hours_notes_and_closures() {
    let days = schedule(demachiza, DEMACHIZA);
    assert_eq!(days.len(), 2);
    let films = &days[0].events;
    assert_eq!(films.len(), 2);
    assert_eq!(films[0].name, "星と月 【字幕版】");
    assert_eq!(films[0].program, ["星と月 【字幕版】"]);
    assert_eq!(films[0].starts_at, time(9, 30));
    assert_eq!(films[1].starts_at, time(14, 40));
    assert_eq!(days[1].date.to_string(), "2032-01-01");
    assert_eq!(days[1].events.len(), 1);
    assert_eq!(days[1].events[0].name, "朝の映画");
}

#[test]
fn empty_requires_positive_evidence_and_broken_rows_fail_the_page() {
    let no_plan = r#"<div id="monthList"><ul>
        <li class="noPlan">現在決まっている予定はありません。</li></ul></div>"#;
    assert!(schedule(kirakukan, no_plan).is_empty());
    assert_eq!(
        run(
            kirakukan,
            &no_plan.replace("現在決まっている予定はありません", "error")
        ),
        ScrapeResult::Error
    );
    assert!(
        schedule(
            demachiza,
            r#"<div class="schedule-list"><article class="schedule-item">
        <span class="schedule-date-title">1/2</span><div class="schedule-program-item">
        <h4 class="schedule-program-title">休館日</h4></div></article></div>"#
        )
        .is_empty()
    );
    for (parser, fixture, bad, replacement) in [
        (hanjotei as Parser, HANJOTEI, "data-year=\"2032\"", ""),
        (hanjotei, HANJOTEI, "12</i>月<i>31", "2</i>月<i>30"),
        (hanjotei, HANJOTEI, "年末の会", ""),
        (kirakukan, KIRAKUKAN, "18 時45分", "24時"),
        (kirakukan, KIRAKUKAN, "1月1日", "1月32日"),
        (kirakukan, KIRAKUKAN, "title=\"昼席\"", ""),
        (demachiza, DEMACHIZA, "10:00", "10:60"),
        (demachiza, DEMACHIZA, "朝の映画", ""),
        (demachiza, DEMACHIZA, "schedule-program-times", "changed"),
    ] {
        assert_eq!(run(parser, "<h1>error</h1>"), ScrapeResult::Error);
        assert_eq!(
            run(parser, &fixture.replace(bad, replacement)),
            ScrapeResult::Error,
            "{bad}"
        );
    }
}

#[test]
fn yearless_dates_cover_all_month_boundaries_and_reject_invalid_dates() {
    for month in 1..=12 {
        let today = NaiveDate::from_ymd_opt(2031, month, 1).unwrap();
        for offset in 0..=6 {
            let date = today
                .checked_add_months(chrono::Months::new(offset))
                .unwrap();
            assert_eq!(calendar_date(date.month(), 1, today, 6), Some(date));
            let short = (offset <= 2).then_some(date);
            assert_eq!(rolling_date(&format!("{}/1", date.month()), today), short);
        }
    }
    let jan = NaiveDate::from_ymd_opt(2032, 1, 1).unwrap();
    assert_eq!(rolling_date("1/5(月)", jan), jan.with_day(5));
    assert_eq!(rolling_date("12月31日", jan), jan.pred_opt());
    assert_eq!(rolling_date("2/29", jan), NaiveDate::from_ymd_opt(2032, 2, 29));
    for invalid in [
        "1/0",
        "2/30",
        "4/1",
        "13/1",
        "1/",
        "1/1–1/2",
        "1月1",
        "1/1(木",
    ] {
        assert_eq!(rolling_date(invalid, jan), None);
    }
}

#[test]
fn bounds_expansion_per_billing_block() {
    let mut slots = String::new();
    for i in 0..64 {
        slots.push_str(&format!("<li>{}:{:02}</li>", i / 60, i % 60));
    }
    let html = DEMACHIZA.replace("<li>10:00 - 11:45</li>", &slots);
    assert_eq!(schedule(demachiza, &html)[1].events.len(), 64);
    let overflow = html.replace(&slots, &format!("{slots}<li>1:04</li>"));
    assert_eq!(run(demachiza, &overflow), ScrapeResult::Error);
}

#[test]
fn yose_starts_require_labels_and_ignore_doors_sales_and_end_times() {
    for text in [
        "開場12:30 開演13:30 終演15:00",
        "12:30開場 13:30開演 15:00終演",
        "開演：午後１時半（午後１時開場）",
        "発売 10:00\n開演：13 時30分（開場13時）",
    ] {
        assert_eq!(
            billing::starts(text).unwrap(),
            [time(13, 30).unwrap()].into(),
            "{text}"
        );
    }
    for text in [
        "開演：10:00／14:00",
        "10時・14時開演",
        "10時開演 14時開演 14時開演",
    ] {
        assert_eq!(
            billing::starts(text).unwrap(),
            [time(10, 0).unwrap(), time(14, 0).unwrap()].into()
        );
    }
    assert!(
        billing::starts("開演前の一席 18:00開場")
            .unwrap()
            .is_empty()
    );
    for text in ["24:00開演", "開演：午後13時", "開演：9:5", "開演：18時60分"] {
        assert!(billing::starts(text).is_none());
    }
}

const NANAGEI: &str = include_str!("../../../tests/fixtures/nanagei-synthetic.html");
const SEVEN: &str = include_str!("../../../tests/fixtures/theater-seven-synthetic.html");
const KYOTO: &str = include_str!("../../../tests/fixtures/kyoto-cinema-synthetic.html");
const UPLINK: &str = include_str!("../../../tests/fixtures/uplink-kyoto-synthetic.html");
const MOTOEI: &str = include_str!("../../../tests/fixtures/motoei-synthetic.html");

#[test]
fn cinema_facts_match_their_own_dates_and_slots_only() {
    type Fact = (&'static str, &'static str, Option<NaiveTime>);
    let cases: &[(Parser, &str, &[Fact])] = &[
        (
            nanagei,
            NANAGEI,
            &[
                ("2032-01-02", "青の窓", None),
                ("2032-01-03", "小さな庭", None),
                ("2032-01-04", "小さな庭", None),
            ],
        ),
        (
            theater_seven,
            SEVEN,
            &[
                ("2032-01-09", "光の会", time(11, 30)),
                ("2032-01-15", "山の会", None),
                ("2032-03-04", "白い鳥 字幕版", None),
            ],
        ),
        (
            kyoto_cinema,
            KYOTO,
            &[
                ("2032-01-01", "山と川", time(9, 5)),
                ("2032-01-01", "山と川", time(16, 0)),
                ("2032-01-02", "冬", time(12, 0)),
            ],
        ),
        (
            uplink_kyoto,
            UPLINK,
            &[
                ("2032-01-05", "新しい朝", time(9, 20)),
                ("2032-01-05", "夏空", time(11, 10)),
                ("2032-01-05", "新しい朝", time(17, 30)),
            ],
        ),
        (
            motoei,
            MOTOEI,
            &[
                ("2031-12-31", "森の音", time(12, 15)),
                ("2032-01-01", "森の音", time(12, 15)),
                ("2032-01-02", "森の音", time(12, 15)),
            ],
        ),
    ];
    for &(parser, fixture, expected) in cases {
        let days = schedule(parser, fixture);
        let mut facts = expected.iter();
        for day in days {
            for show in day.events {
                let &(date, title, start) = facts.next().expect("unexpected screening");
                assert_eq!(day.date.to_string(), date);
                assert_eq!(show.name, title);
                assert_eq!(show.program, [title]);
                assert_eq!(show.starts_at, start);
                assert_eq!(show.opening_date_only, matches!(title, "青の窓" | "白い鳥 字幕版"));
                assert!(show.performers.is_empty());
            }
        }
        assert_eq!(facts.len(), 0);
        assert_eq!(run(parser, "<h1>error</h1>"), ScrapeResult::Error);
    }
}

#[test]
fn closed_requires_a_dated_closure_and_blank_panels_are_inconclusive() {
    assert!(schedule(motoei, &MOTOEI.replace("12:15", "休館日")).is_empty());
    let empty = r#"<ul class="main-movie-tab"><li>12.31</li></ul>
        <ul class="main-movie-content"><li class="main-movie-content-once">
        <div class="main-movie"></div></li></ul>"#;
    assert_eq!(run(kyoto_cinema, empty), ScrapeResult::Error);
    let empty =
        r#"<div class="list-calendar-wrap" id="20320106"><ul class="list-calendar"></ul></div>"#;
    assert_eq!(run(uplink_kyoto, &format!("{UPLINK}{empty}")), ScrapeResult::Error);
}

#[test]
fn bad_cinema_rows_fail_even_beside_valid_rows() {
    for (parser, fixture, from, to) in [
        (nanagei as Parser, NANAGEI, "小さな庭", ""),
        (nanagei, NANAGEI, "1/3(土)・4(日)", "1/3(土)・32(日)"),
        (nanagei, NANAGEI, "1/2(金)", "7/1"),
        (theater_seven, SEVEN, "11:30開演", "25:00開演"),
        (theater_seven, SEVEN, "2031/1/9", "broken"),
        (theater_seven, SEVEN, "itiran_title", "changed"),
        (kyoto_cinema, KYOTO, "<li>1.1 (木)</li>", ""),
        (kyoto_cinema, KYOTO, "1.2 (金)", "1.4 (日)"),
        (kyoto_cinema, KYOTO, "12:00", "24:00"),
        (kyoto_cinema, KYOTO, "<td>12:00</td>", ""),
        (uplink_kyoto, UPLINK, "20320105", "20320230"),
        (uplink_kyoto, UPLINK, "11:10", "11:60"),
        (uplink_kyoto, UPLINK, "夏空", ""),
        (motoei, MOTOEI, "12.31-1.2", "12.31-1.31"),
        (motoei, MOTOEI, "12.31-1.2", "12.31-12.30"),
        (motoei, MOTOEI, "12:15", "9:3"),
        (motoei, MOTOEI, "休館", ""),
    ] {
        assert_eq!(run(parser, &fixture.replace(from, to)), ScrapeResult::Error, "{from}");
    }
    assert_eq!(schedule(motoei, &MOTOEI.replace("12.31-1.2", "12.31-1.30")).len(), 31);
}
