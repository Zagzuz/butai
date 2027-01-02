use super::*;

/// Unknown starts use the existing untimed event. An announcement for a
/// month has one explicitly qualified marker, never a month's worth of shows.
pub struct Production {
    show: ScrapedEvent,
    // A timetable may link a particular start, not the entire run.
    offers: BTreeMap<(NaiveDate, NaiveTime), common::sellers::Sellers>,
    days: BTreeMap<NaiveDate, Times>,
    pub timetable: Option<Url>,
    hall: &'static str,
}

impl Production {
    fn parse(
        show: ScrapedEvent,
        text: &str,
        today: NaiveDate,
        hall: &'static str,
    ) -> Option<Vec<Self>> {
        static DATES: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
            r"^(?<y>[0-9]{4})[年/](?<m>[0-9]{1,2})[月/](?:(?<d>[0-9]{1,2})日?)?(?:[（(][^）)]*[）)])?(?:[～〜~-](?:(?<ey>[0-9]{4})[年/])?(?:(?<em>[0-9]{1,2})[月/])?(?:(?<ed>[0-9]{1,2})日?)?)?"
        ).unwrap()
        });
        static OFF: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?:([0-9]{1,2})[月/])?([0-9]{1,2})(?:日|[（(])").unwrap()
        });
        let compact: String = text.split_whitespace().collect();
        let parts = DATES.captures(&compact)?;
        let start = NaiveDate::from_ymd_opt(
            parts["y"].parse().ok()?,
            parts["m"].parse().ok()?,
            parts.name("d").map_or("1", |m| m.as_str()).parse().ok()?,
        )?;
        let m = parts
            .name("em")
            .map_or(Some(start.month()), |m| m.as_str().parse().ok())?;
        let y = parts
            .name("ey")
            .map_or(Some(start.year() + i32::from(m < start.month())), |m| {
                m.as_str().parse().ok()
            })?;
        let d = parts
            .name("ed")
            .map_or(Some(start.day()), |m| m.as_str().parse().ok())?;
        let end = NaiveDate::from_ymd_opt(y, m, d)?;
        if end < start || end - start > chrono::Duration::days(366) {
            return None;
        }
        let rest = &compact[parts.get(0)?.end()..];
        if parts.name("d").is_none() {
            if excluded(rest) {
                return Some(vec![]);
            }
            let mut months = vec![];
            let mut date = start;
            while date <= end {
                let next = date.checked_add_months(Months::new(1))?;
                if next > today {
                    let mut marker =
                        event(&format!("【{}月・日程未定】{}", date.month(), show.name))?;
                    marker.sellers = show.sellers.clone();
                    marker.details_url = show.details_url.clone();
                    months.push(Self {
                        show: marker,
                        offers: BTreeMap::new(),
                        days: BTreeMap::from([(date.max(today), Times::new())]),
                        timetable: None,
                        hall,
                    });
                }
                date = next;
            }
            return Some(months);
        }
        let mut days: BTreeMap<_, _> = start
            .iter_days()
            .take_while(|date| *date <= end)
            .map(|date| (date, Times::new()))
            .collect();
        if start == end {
            if excluded(rest) {
                return Some(vec![]);
            }
            days.insert(start, billing::starts(rest)?);
        } else if ["休演", "貸切", "貸し切り"]
            .iter()
            .any(|s| rest.contains(s))
        {
            let mut closed = OFF.captures_iter(rest).peekable();
            if closed.peek().is_none() {
                return Some(vec![]);
            }
            for part in closed {
                let day: u32 = part[2].parse().ok()?;
                let month = part.get(1).and_then(|m| m.as_str().parse::<u32>().ok());
                days.retain(|date, _| {
                    date.day() != day || month.is_some_and(|m| m != date.month())
                });
            }
        }
        Some(vec![Self {
            show,
            offers: BTreeMap::new(),
            days,
            timetable: None,
            hall,
        }])
    }

    pub fn schedule(self, id: &str) -> Option<ScrapedSchedule> {
        let mut days = Days::new();
        for (date, times) in self.days {
            expand(&mut days, date, self.show.clone(), times)?;
        }
        for (date, events) in &mut days {
            for event in events {
                if let Some(offers) = event
                    .starts_at
                    .and_then(|time| self.offers.get(&(*date, time)))
                {
                    event.sellers.merge(offers);
                }
            }
        }
        Some(finish(days, id, index(id)?))
    }

    /// Each weekly block starts with month labels then day numbers. Padding
    /// columns span the block and a 休演 cell can span multiple time rows.
    pub fn apply(&mut self, doc: &Document) -> Option<()> {
        let html = Html::parse_document(&doc.html);
        let mut columns = vec![];
        let mut occupied = vec![];
        let mut seen = BTreeSet::new();
        for place in html.select(css!("#calender .main-box")) {
            if !select_text(place, css!("h3"))?.contains(self.hall) {
                continue;
            }
            for row in place.select(css!("table tr")) {
                if row.select(css!("th.month")).next().is_some() {
                    continue;
                }
                if row.select(css!("th")).next().is_some() {
                    columns.clear();
                    for header in row.select(css!("th")) {
                        let day = number(&element_text(header)?)?;
                        let date = self
                            .days
                            .keys()
                            .find(|d| d.day() == day && !seen.contains(*d))
                            .copied()?;
                        columns.push(date);
                        seen.insert(date);
                    }
                    occupied = vec![0usize; columns.len()];
                    continue;
                }
                let mut cells = row.select(css!("td:not(.nosche)"));
                for (date, span) in columns.iter().zip(&mut occupied) {
                    if *span > 0 {
                        *span -= 1;
                        continue;
                    }
                    let cell = cells.next()?;
                    *span = cell
                        .attr("rowspan")
                        .unwrap_or("1")
                        .parse::<usize>()
                        .ok()?
                        .checked_sub(1)?;
                    let text = element_text(cell).unwrap_or_default();
                    if !excluded(&text) {
                        let offers = sellers::capture(cell);
                        for time in clocks(&text)? {
                            self.days.get_mut(date)?.insert(time);
                            if !offers.is_empty() {
                                self.offers.entry((*date, time)).or_default().merge(&offers);
                            }
                        }
                    }
                }
                if cells.next().is_some() {
                    return None;
                }
            }
        }
        if !seen.is_empty() {
            self.days
                .retain(|date, times| !seen.contains(date) || !times.is_empty());
        }
        Some(())
    }
}

pub fn minamiza(doc: &Document, today: NaiveDate) -> Option<ScrapedSchedule> {
    let html = Html::parse_document(&doc.html);
    let mut schedule = ScrapedSchedule::default();
    let mut found = false;
    for card in html.select(css!(".list_content .info")) {
        if !select_text(card, css!(".venue"))?.contains("南座") {
            continue;
        }
        found = true;
        let title = select_text(card, css!(".description"))?;
        if excluded(&title) {
            continue;
        }
        let mut show = linked(&title, card, doc)?;
        show.sellers = sellers::capture(card);
        for run in Production::parse(show, &select_text(card, css!(".time"))?, today, "南座")? {
            schedule
                .events_by_date
                .extend(run.schedule("minamiza")?.events_by_date);
        }
    }
    found.then_some(schedule)
}

pub fn umegei(doc: &Document, today: NaiveDate) -> Option<Vec<Production>> {
    let html = Html::parse_document(&doc.html);
    let mut productions = vec![];
    let mut found = false;
    for card in html.select(css!(".outline")) {
        let Some(header) = card.select(css!("h4.mainhall,h4.dorama")).next() else {
            continue;
        };
        let hall = if header.value().classes().any(|c| c == "mainhall") {
            "メインホール"
        } else {
            "ドラマシティ"
        };
        found = true;
        let heading = card.select(css!("h5")).next()?;
        let title = element_text(heading)?;
        if excluded(&title) {
            continue;
        }
        let timetable = heading.select(css!("a[href]")).next().and_then(|a| {
            let url = doc.url.join(a.attr("href")?).ok()?;
            let id = url.path().strip_prefix("/schedule/")?.trim_end_matches('/');
            if url.origin() != doc.url.origin()
                || id.is_empty()
                || !id.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            doc.url.join(&format!("/schedule/{id}/schedule.html")).ok()
        });
        let mut show = event(&title)?;
        show.sellers = sellers::capture(card);
        for mut run in Production::parse(show, &element_text(header)?, today, hall)? {
            if run.days.last_key_value().is_some_and(|(d, _)| *d >= today) {
                if run.days.values().all(Times::is_empty) && !run.show.name.contains("日程未定")
                {
                    run.timetable = timetable.clone();
                }
                productions.push(run);
            }
        }
    }
    found.then_some(productions)
}
