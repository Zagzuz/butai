use html_scraper::ElementRef;
use serde::Deserialize;

use super::*;
use crate::site::HanjoteiSlot;

pub(super) fn hanjotei(html: &Html, _: NaiveDateTime, days: &mut Days) -> Option<()> {
    let mut years = BTreeMap::new();
    for tab in html.select(css!(".month_data[data-month][data-year]")) {
        let year: i32 = tab.attr("data-year")?.parse().ok()?;
        let month: u32 = tab.attr("data-month")?.parse().ok()?;
        if !(1000..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || years.insert(month, year).is_some_and(|old| old != year)
        {
            return None;
        }
    }
    for list in html.select(css!(".performances_list")) {
        let daytime =
            billing::starts(&select_text(list, css!(".day_price p")).unwrap_or_default())?;
        for row in list.select(css!(".performances_box")) {
            let (month, day) = month_day(&select_text(row, css!(".date .time"))?)?;
            let date = NaiveDate::from_ymd_opt(*years.get(&month)?, month, day)?;
            let title = select_text(row, css!(".text_in > h3"))?;
            let description = row.select(css!(".post-description")).next()?;
            let default = row.select(css!(".zone.day")).next().map(|_| &daytime);
            let times = billing::showtimes(&lines(description).join("\n"), default)?;
            add(days, date, performance(&title, description)?, times, row)?;
        }
    }
    (!days.is_empty()).then_some(())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Response {
    Rows(Vec<Performance>),
    Message(String),
}

#[derive(Deserialize)]
struct Performance {
    slug: String,
    date: String,
    month: String,
    day: String,
    title: String,
    content: String,
}

impl HanjoteiSlot {
    /// Parse one checked tab response. A single invalid row invalidates the whole tab.
    pub fn parse(self, body: &str, venue: &Venue) -> Option<ScrapedSchedule> {
        Some(finish(self.parse_rows(body)?, &venue.id, venue.schedule_url.as_str()))
    }

    fn parse_rows(self, body: &str) -> Option<Days> {
        let rows = match serde_json::from_str(body).ok()? {
            Response::Message(message) if message == "まだ記事はありません" => {
                return Some(Days::new());
            }
            Response::Rows(rows) if !rows.is_empty() => rows,
            _ => return None,
        };
        let mut days = Days::new();
        for row in rows {
            // The endpoint includes the full date, even across the New Year.
            let date = NaiveDate::parse_from_str(&row.date, "%Y-%m-%d").ok()?;
            if row.slug != self.slug()
                || !(1000..=9999).contains(&date.year())
                || date.to_string() != row.date
                || row.month.parse::<u32>().ok()? != date.month()
                || row.day.parse::<u32>().ok()? != date.day()
            {
                return None;
            }
            let title = element_text(Html::parse_fragment(&row.title).root_element())?;
            let content = Html::parse_fragment(&row.content);
            let description = content.root_element();
            let text = element_text(description)?;
            let times = billing::starts(&text)?;
            if times.is_empty() && !text.contains("開演：未定") {
                return None;
            }
            add(&mut days, date, performance(&title, description)?, times, description)?;
        }
        Some(days)
    }
}

fn performance(title: &str, description: ElementRef<'_>) -> Option<ScrapedEvent> {
    let mut show = event(title)?;
    // Some entries omit the 出演落語家 heading or split the bill over several lines.
    let mut paragraphs = description.select(css!("p")).peekable();
    if paragraphs.peek().is_none() {
        for line in lines(description) {
            billing::line(&mut show, &line, None);
        }
    }
    for part in paragraphs {
        let heading = part
            .prev_sibling_element()
            .filter(|el| matches!(el.value().name(), "h2" | "h3" | "h4"))
            .and_then(element_text);
        for line in lines(part) {
            billing::line(&mut show, &line, heading.as_deref());
        }
    }
    Some(show)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use HanjoteiSlot::*;

    #[test]
    fn tabs_use_full_dates_and_extract_billing_with_or_without_headings() {
        for (slot, slug, content, start, cast, program) in [
            (
                Morning,
                "morning",
                "<h3>出演落語家</h3><p>星野光／桂見本</p><h3>演目</h3><p>星空／朝日</p>
              <h3>詳細</h3><p>開場：午前９時半<br>開演：午前１０時</p>",
                "10:00",
                vec!["星野光", "桂見本"],
                vec!["星空", "朝日"],
            ),
            (
                Night,
                "night",
                "<p><span>月亭見本「夕空」</span><br>桂例子「月」／林家雪</p>
              <p>開演：<strong>午後6時30分</strong>（午後6時開場）</p>",
                "18:30",
                vec!["月亭見本", "桂例子", "林家雪"],
                vec!["夕空", "月"],
            ),
            (
                Itsuya,
                "itsuya",
                "出演：雲一座<br>演目：夜空<br>21:45開演 23:00終演",
                "21:45",
                vec!["雲一座"],
                vec!["夜空"],
            ),
        ] {
            let body = json!([{
                "slug":slug, "date":"2032-02-29", "month":"2", "day":"29",
                "title":" 星 &amp; <b>月</b> ", "content":content, "url":"https://other.invalid/"
            }]);
            let days = slot.parse_rows(&body.to_string()).unwrap();
            assert_eq!(days.len(), 1);
            let shows = &days[&NaiveDate::from_ymd_opt(2032, 2, 29).unwrap()];
            assert_eq!(shows.len(), 1);
            let show = &shows[0];
            assert_eq!(show.title.as_deref(), Some("星 & 月"));
            assert_eq!(show.starts_at.unwrap().format("%H:%M").to_string(), start);
            assert_eq!(show.performers, cast);
            assert_eq!(show.program, program);
            assert_eq!(show.details_url, None);
        }
    }

    #[test]
    fn billing_notes_and_quoted_segments_are_not_performers() {
        let content = Html::parse_fragment(
            "<h3>出演落語家</h3>
            <p>オープニング『春』／星野光「川」他一席／月亭例子「空」ほか二席<br>
            音曲漫才『夏』／桂見本 他／『秋』／他／星野光 ほか</p>
            <h3>演目</h3><p>『冬』</p>
            <h3>詳細</h3><p>前売『特別券』</p>",
        );
        let show = performance("見本", content.root_element()).unwrap();
        assert_eq!(show.performers, ["星野光", "月亭例子", "桂見本"]);
        assert_eq!(show.program, ["春", "川", "空", "夏", "秋", "冬"]);
    }

    #[test]
    fn only_the_confirmed_message_means_no_shows() {
        for slot in HanjoteiSlot::ALL {
            assert!(
                slot.parse_rows(r#""まだ記事はありません""#)
                    .unwrap()
                    .is_empty()
            );
            for invalid in [
                "",
                "[",
                "null",
                "0",
                "{}",
                "[]",
                "[{}]",
                "まだ記事はありません",
                r#""error""#,
            ] {
                assert!(slot.parse_rows(invalid).is_none(), "{invalid}");
            }
        }
    }

    #[test]
    fn one_invalid_row_rejects_the_tab_including_on_truncation() {
        let valid = json!({
            "slug":"night", "date":"2032-01-01", "month":"1", "day":"1",
            "title":"夜席", "content":"<p>開演：午後5時</p>"
        });
        let body = json!([valid]).to_string();
        assert!(Night.parse_rows(&body).is_some());
        for (i, _) in body.char_indices() {
            assert!(Night.parse_rows(&body[..i]).is_none());
        }
        for field in ["slug", "date", "month", "day", "content", "title"] {
            let mut row = valid.clone();
            row.as_object_mut().unwrap().remove(field);
            assert!(Night.parse_rows(&json!([valid, row]).to_string()).is_none());
            row[field] = json!(true);
            assert!(Night.parse_rows(&json!([row]).to_string()).is_none());
        }
        for (field, value) in [
            ("slug", "morning"),
            ("date", "2032-1-1"),
            ("date", "2032-02-30"),
            ("month", "2"),
            ("day", "0"),
            ("day", "2"),
            ("title", " <br> "),
            ("title", &"星".repeat(257)),
            ("content", ""),
            ("content", "<p>error</p>"),
            ("content", "開演：午後13時"),
            ("content", "開演：23:60"),
        ] {
            let mut row = valid.clone();
            row[field] = json!(value);
            assert!(
                Night.parse_rows(&json!([valid, row]).to_string()).is_none(),
                "{field}"
            );
        }
    }
}
