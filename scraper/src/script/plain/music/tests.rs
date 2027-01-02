use super::*;

const ZEPP: &str = r#"
<a class="sch-content sch-private">closed</a>
<a class="sch-content"><h3 class="sch-content-text__ttl">Private</h3></a>
<a class="sch-content" href="single/?rid=42">
<p class="sch-content-date__year">2032</p><p class="sch-content-date__month">1.8</p>
<h2 class="sch-content-text__performer">甲 / 乙</h2><h3 class="sch-content-text__ttl">初音</h3>
<span class="sch-content-text-date__open">15:00</span>
<span class="sch-content-text-date__start">16:30</span>
<span class="sch-content-text-date__start">19:00</span></a>"#;
const BIGCAT: &str = r#"
<div class="archive_block"><span class="date_txt">1.8</span><div class="info">
<h3 class="ttl">初音</h3><ul class="detail_live">
<li><dl><dt>LIVE INFO</dt><dd><p>出演：<a href="https://else.invalid">甲</a>・乙</p><p>概要</p></dd></dl></li>
<li><dl><dt>OPEN</dt><dd>15:00</dd></dl></li>
<li><dl><dt>START</dt><dd>16:30</dd></dl></li></ul></div></div>"#;
const JANUS: &str = r#"
<article class="c-scheduleList"><div class="c-scheduleList__date--month">01/</div>
<div class="c-scheduleList__date--date">08</div><div class="c-scheduleList__head--title">初音</div>
<div class="c-scheduleList__head--act">甲 / 乙</div><div class="c-scheduleList__body">
<dl><dt>OPEN/START</dt><dd>15:00 / 16:30</dd><dt>TICKET</dt><dd>10:00</dd></dl></div></article>"#;
const TAKU: &str = r#"
<div class="schedule__item"><div class="schedule__item__description">
<p><strong><span>1/8(木</span><span>)初音</span></strong></p><p></p>
<p><a>甲</a> / <a>乙</a></p><p><a>解説</a> 概要</p></div>
<div class="schedule__item__metas">Open 15:00 / Start 16:30 予約 10:00</div></div>"#;
const MUSE: &str = r#"
<div class="schedule" id="schedule_20320108"><dl><dd><h3>初音</h3><h4>甲／乙</h4>
<p>OPEN：15:00 / START：16:30<br>ADV ￥1000</p><p>概要</p></dd></dl></div>"#;
const KOBE: &str = r#"
<div class="schedule-list"><article class="item">
<time datetime="2032/01/08">08</time><h3 class="item-title">
<a href="/schedule/2032/01/08/1630">初音</a></h3><h4 class="item-artist">甲/乙</h4>
<p class="item-meta">OPEN 15:00 / START 16:30 前売 予約 10:00</p></article></div>"#;

fn jan() -> NaiveDate {
    "2032-01-01".parse().unwrap()
}

#[test]
fn every_list_reads_only_public_billing_and_starts_in_its_month() {
    for (id, html, href) in [
        ("zepp-namba", ZEPP, Some("single/?rid=42")),
        ("zepp-osaka-bayside", ZEPP, Some("single/?rid=42")),
        ("bigcat", BIGCAT, None),
        ("janus", JANUS, None),
        ("takutaku", TAKU, None),
        ("kyoto-muse", MUSE, None),
        ("chicken-george", KOBE, Some("/schedule/2032/01/08/1630")),
    ] {
        let days = parse(id, html, jan()).unwrap();
        assert_eq!(days.len(), 1);
        let shows = &days[&jan().with_day(8).unwrap()];
        assert_eq!(shows.len(), if id.starts_with("zepp-") { 2 } else { 1 });
        let show = &shows[0];
        assert_eq!(show.title.as_deref(), Some("初音"));
        assert_eq!(show.performers, ["甲", "乙"]);
        assert_eq!(show.starts_at, clock("16:30"));
        assert_eq!(show.details_url.as_deref(), href);
        if shows.len() == 2 {
            assert_eq!(shows[1].starts_at, clock("19:00"));
        }
        assert!(parse(id, html, jan().with_month(2).unwrap()).is_none());
        for bad in [
            "",
            &html.replace("16:30", "25:00"),
            &html.replace("初音", &"音".repeat(257)),
        ] {
            assert!(parse(id, bad, jan()).is_none(), "{id}");
        }
    }
}

#[test]
fn skips_private_and_postponed_bills_and_keeps_unknown_times() {
    assert!(
        parse(
            "zepp-namba",
            r#"<a class="sch-content"><h3 class="sch-content-text__ttl">PRIVATE</h3></a>"#,
            jan()
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        parse("kyoto-muse", &MUSE.replace("初音", "【公演延期】初音"), jan())
            .unwrap()
            .is_empty()
    );
    assert!(
        parse("takutaku", &TAKU.replace("初音", "貸切公演"), jan())
            .unwrap()
            .is_empty()
    );
    let notice = JANUS.replace("甲 / 乙", "詳しくは会場をご覧ください");
    let days = parse("janus", &notice, jan()).unwrap();
    assert!(days.values().next().unwrap()[0].performers.is_empty());
    for (id, html) in [
        ("janus", JANUS),
        ("kyoto-muse", MUSE),
        ("bigcat", BIGCAT),
        ("chicken-george", KOBE),
    ] {
        let days = parse(id, &html.replace("16:30", "未定"), jan()).unwrap();
        assert_eq!(days.values().next().unwrap()[0].starts_at, None);
    }
}

#[test]
fn paired_dates_do_not_cross_multiply_or_overwrite_starts() {
    let pair = TAKU
        .replace(")初音", "),9(金) 初音")
        .replace("Open 15:00", "1/8(木) Open 15:00")
        .replace("予約 10:00", "1/9(金) Open 12:00 / Start 13:00");
    let days = parse("takutaku", &pair, jan()).unwrap();
    let slots = days
        .iter()
        .map(|(d, v)| {
            assert_eq!(v.len(), 1);
            (d.day(), v[0].starts_at)
        })
        .collect::<Vec<_>>();
    assert_eq!(slots, [(8, clock("16:30")), (9, clock("13:00"))]);
    assert!(parse("takutaku", &pair.replace("1/9(金)", ""), jan()).is_none());
    assert!(parse("kyoto-muse", &MUSE.replace("0108", "0132"), jan()).is_none());
}

#[test]
fn seller_links_and_printed_codes_stay_on_their_own_listing() {
    let offers = r#"
        <a href="https://t.pia.jp/pia/event?eventCd=123&amp;rlsCd=1">ぴあ</a>
        <a href="//l-tike.com/play/42">予約</a><a href="https://eplus.jp/show/7">受付</a>
        <a href="https://l-tike.com/play/42">同じ</a>
        <p>【Ｐコード】<b>０１２－３４５</b>Lコード： 01234</p>
        <p>Pコード 654321 Ｌコード ５４３２１</p><script>Pコード:123456</script>
    "#;
    let html = format!(
        "{}{}{}",
        BIGCAT.replace("</ul>", &format!("</ul>{offers}")),
        BIGCAT,
        offers
    );
    let days = parse("bigcat", &html, jan()).unwrap();
    let shows = &days[&jan().with_day(8).unwrap()];
    let sellers = &shows[0].sellers;
    assert!(sellers.valid());
    assert_eq!(
        sellers.links.iter().map(|u| u.as_str()).collect::<Vec<_>>(),
        [
            "https://t.pia.jp/pia/event?eventCd=123&rlsCd=1",
            "https://l-tike.com/play/42",
            "https://eplus.jp/show/7",
        ]
    );
    assert_eq!(sellers.p_codes, ["012345", "654321"]);
    assert_eq!(sellers.l_codes, ["01234", "54321"]);
    assert!(shows[1].sellers.is_empty());
    let html = ZEPP.replace("single/?rid=42", "https://pia.jp/show/42");
    let days = parse("zepp-namba", &html, jan()).unwrap();
    let starts = &days[&jan().with_day(8).unwrap()];
    assert_eq!(starts.len(), 2);
    assert!(
        starts
            .iter()
            .all(|show| show.sellers.links[0].as_str() == "https://pia.jp/show/42")
    );
}
