use super::*;
use common::venue::{Category, Coverage};

fn date() -> NaiveDate {
    "2032-01-01".parse().unwrap()
}

fn fixture(id: &str, html: &str) -> (Venue, Document) {
    let url: Url = index(id).unwrap().parse().unwrap();
    let venue = Venue {
        id: id.into(),
        name_ja: "劇場".into(),
        name_en: "Theater".into(),
        city: "市".into(),
        address: "町".into(),
        lat: 35.,
        lon: 135.,
        category: Category::Theater,
        coverage: Coverage::Partial,
        fetch_enabled: true,
        schedule_url: url.clone(),
        official_url: url.clone(),
    };
    let doc = Document {
        url,
        html: html.into(),
        user_agent: "butai",
    };
    (venue, doc)
}

const MINAMI: &str = r#"<div class=list_content><div class=info>
<a class=description href="/play/schedules/detail/snow/">雪の舞</a>
<p class=venue>会場 南座</p><span class=time>2032年1月2日（金）～5日（月）【休演日】3日、4日</span>
<div class=ticket_info>発売10:00</div></div>
<div class=info><a class=description>春</a><p class=venue>南座</p><span class=time>2032年2月～3月</span></div>
<div class=info><a class=description>別公演</a><p class=venue>別会場</p></div></div>"#;

#[test]
fn run_omits_breaks_and_month_notices_are_explicit() {
    let (v, mut doc) = fixture("minamiza", MINAMI);
    let days = minamiza(&doc, date()).unwrap().events_by_date;
    assert_eq!(
        days.iter().map(|d| d.date.to_string()).collect::<Vec<_>>(),
        ["2032-01-02", "2032-01-05", "2032-02-01", "2032-03-01"]
    );
    assert!(
        days.iter()
            .all(|d| d.events.len() == 1 && d.events[0].starts_at.is_none())
    );
    let show = &days[0].events[0];
    assert_eq!(show.name, "雪の舞");
    assert!(source(
        &v,
        &show.details_url.as_ref().unwrap().parse().unwrap(),
        date()
    ));
    assert_eq!(days[2].events[0].name, "【2月・日程未定】春");
    for bad in [
        "2032年2月30日",
        "2032年1月5日～4日",
        "2032年1月2日～2035年1月2日",
        "",
    ] {
        doc.html = MINAMI.replace("2032年1月2日（金）～5日（月）【休演日】3日、4日", bad);
        assert!(minamiza(&doc, date()).is_none());
    }
}

const UMEDA: &str = r#"<div class=outline><h4 class=mainhall>2032/1/30(金) ～ 2032/2/1(日)<br>メインホール</h4>
<h5><a href="/schedule/123"><span class=mainTtl>冬</span></a></h5>
<div class=stageInfo>半館貸切抽選 10:00</div></div>
<div class=outline><h4 class=other>2032/1/5</h4><h5>ツアー別会場</h5></div>
<div class=outline><h4 class=dorama>2032/2/1(日)～2032/2/3(火)</h4>
<h5><a href="https://tickets.invalid/schedule/77">雲</a></h5></div>"#;

#[test]
fn timetable_respects_halls_rowspans_private_slots_and_multiple_starts() {
    let (_, mut doc) = fixture("umegei", UMEDA);
    let mut runs = umegei(&doc, date()).unwrap();
    assert_eq!(runs.len(), 2);
    let other = runs.pop().unwrap();
    assert!(other.timetable.is_none());
    assert_eq!(other.schedule("umegei").unwrap().events_by_date.len(), 3);
    let mut run = runs.pop().unwrap();
    assert_eq!(run.timetable.as_ref().unwrap().path(), "/schedule/123/schedule.html");
    doc.html=r#"<div id=calender><div class=main-box><h3>大阪 メインホール</h3>
    <table><tr><th class=month>1月</th><th class=month></th><th class=month>2月</th></tr>
    <tr><td class=nosche rowspan=3></td><th>30<br>(金)</th><th>31</th><th>1</th></tr>
    <tr><td>12:30</td><td rowspan=2>休演</td><td>13:00 貸切</td></tr>
    <tr><td><a href="https://eplus.jp/show">17:00</a></td><td>18:00</td></tr></table></div>
    <div class=main-box><h3>東京</h3><table><tr><th>1</th></tr><tr><td>09:00</td></tr></table></div></div>"#.into();
    run.apply(&doc).unwrap();
    let days = run.schedule("umegei").unwrap().events_by_date;
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].events.len(), 2);
    assert!(days[0].events[0].sellers.is_empty());
    assert_eq!(days[0].events[1].sellers.links[0].as_str(), "https://eplus.jp/show");
    assert!(days[1].events[0].sellers.is_empty());
    assert_eq!(days[1].date.to_string(), "2032-02-01");
    assert_eq!(days[1].events.len(), 1);
    assert_eq!(days[1].events[0].starts_at.unwrap().to_string(), "18:00:00");
}

#[test]
fn hyogo_accepts_public_rentals_and_reads_only_the_start() {
    let (v, mut doc) = fixture(
        "hyogo-pac",
        r#"<h2 class=under>2032年1月 ｜ 月間スケジュール</h2>
    <div class=schedule><p class=date>2032年01月03日（土･祝）</p>
    <ul class=ico_cat><li>貸館</li></ul><h3 class=meinTtl><a href="./ConcertDetail.aspx?kid=23&amp;sid=003">新春<br>落語</a></h3>
    <div class=free_area>private</div><div class=ticket><p class=txt>発売 10:00 別の部 11:00開演<br>・開　演　14:00（開　場 13:30）</p></div></div>
    <div class=schedule><p class=date>1月4日（日）</p><h3 class=meinTtl>音楽会</h3>
    <div class=ticket><p class=txt>関係者のみ</p></div></div>"#,
    );
    let days = monthly(&v, &doc, date()).unwrap().events_by_date;
    assert_eq!(days.len(), 1);
    let show = &days[0].events[0];
    assert_eq!(show.name, "新春 落語");
    assert_eq!(show.starts_at.unwrap().to_string(), "14:00:00");
    assert!(source(
        &v,
        &show.details_url.as_ref().unwrap().parse().unwrap(),
        date()
    ));
    doc.html = doc.html.replace("2032年01", "2031年01");
    assert!(monthly(&v, &doc, date()).is_none());
}

#[test]
fn festival_uses_event_link_not_ticket_or_sale_time() {
    let (v, mut doc) = fixture(
        "festival-hall",
        r#"<h2 class=year-month>2032年 1 月</h2>
    <div class=performance-info><p class=_date>2 <span>（金）</span></p><div class=_detail>
    <a href="/ticket/">券</a><h2 class=_title><a href="/events/123/">初春の会</a></h2>
    <table class=tbl-perform-info><tr><th>開演</th><td>12:00／16:00</td></tr>
    <tr><th>発売</th><td>10:00</td></tr></table></div></div>
    <div class=performance-info><p class=_date>3</p><p class=_txt-only>貸切</p></div>"#,
    );
    let days = monthly(&v, &doc, date()).unwrap().events_by_date;
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].events.len(), 2);
    assert_eq!(
        days[0].events[0].details_url.as_deref(),
        Some("https://www.festivalhall.jp/events/123/")
    );
    doc.html = doc.html.replace("16:00", "25:00");
    assert!(monthly(&v, &doc, date()).is_none());
}

#[test]
fn nara_uses_selected_month_excludes_rehearsals_and_stops_before_contacts() {
    let (_, doc) = fixture(
        "nara100",
        r#"<div id=main_bar><div class=box1><a>2031.12</a></div>
    <div class=box2><a>2032.2</a></div><table class=table_01>
    <tr><td>1</td><td>木</td><td>休館日</td></tr>
    <tr><td rowspan=2>3</td><td rowspan=2>土</td><td>準備</td></tr><td>星の劇<br><img src="images/time.gif">10:30/14:00<br><img src="images/tel.gif">private 17:00</td></tr>
    <tr><td>4</td><td>日</td><td>貸切<br><img src="images/time.gif">12:00</td></tr>
    <tr><td>5</td><td>月</td><td>音楽会<br><img src="images/time.gif">13:00<br>市立小学校</td></tr>
    <tr><td>6</td><td>火</td><td>舞台(準)</td></tr><tr><td>31</td><td>火</td><td></td></tr></table></div>"#,
    );
    let days = nara(&doc).unwrap().1.events_by_date;
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].date.to_string(), "2032-02-03");
    assert_eq!(days[0].events.len(), 2);
    assert_eq!(days[0].events[0].name, "星の劇");
    assert!(!format!("{days:?}").contains("private"));
}
