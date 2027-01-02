//! Bounded requests through the same robots cache and limiter as every HTML venue.
use chrono::{Datelike, Months, NaiveDate};
use common::{scraper::ScrapedSchedule, venue::Venue};
use scraper::script::{music, stage};
use url::Url;

use crate::fetch::{Fetcher, Stop};

pub fn index(id: &str) -> Option<&'static str> {
    stage::index(id).or_else(|| music::index(id))
}

pub fn source(venue: &Venue, url: &Url, date: NaiveDate) -> bool {
    stage::source(venue, url, date) || music::source(venue, url, date)
}

pub fn matches(venue: &Venue) -> bool {
    index(&venue.id).is_some()
}

pub async fn collect(
    fetcher: &Fetcher,
    venue: &Venue,
    today: NaiveDate,
) -> Result<ScrapedSchedule, Stop> {
    let mut schedule = ScrapedSchedule::default();
    let mut append = |page: Option<ScrapedSchedule>| {
        schedule
            .events_by_date
            .extend(page.ok_or(Stop::InvalidBody)?.events_by_date);
        Ok::<_, Stop>(())
    };
    let base = &venue.schedule_url;
    let first = today.with_day(1).ok_or(Stop::InvalidBody)?;
    match venue.id.as_str() {
        "minamiza" => {
            let doc = fetcher.schedule(venue, base.clone()).await?;
            append(stage::minamiza(&doc, today))?;
        }
        "umegei" => {
            let url = base
                .join("/system/schedules/")
                .map_err(|_| Stop::InvalidBody)?;
            let doc = fetcher.schedule(venue, url).await?;
            let mut budget = 7;
            for mut production in stage::umegei(&doc, today).ok_or(Stop::InvalidBody)? {
                if budget > 0
                    && let Some(url) = production.timetable.take()
                {
                    budget -= 1;
                    match fetcher.schedule(venue, url).await {
                        Ok(doc) => production.apply(&doc).ok_or(Stop::InvalidBody)?,
                        // Some productions point at an off-site or bespoke calendar.
                        // Never follow that redirect. Keep the printed run instead.
                        Err(Stop::Redirect | Stop::Http(reqwest::StatusCode::NOT_FOUND)) => {}
                        Err(reason) => return Err(reason),
                    }
                }
                append(production.schedule(&venue.id))?;
            }
        }
        id if matches!(id, "hyogo-pac" | "festival-hall") || music::index(id).is_some() => {
            let music = music::index(id).is_some();
            let count = if music { 2 } else { 5 };
            let month_url = if music {
                music::month_url
            } else {
                stage::month_url
            };
            let monthly = if music {
                music::monthly
            } else {
                stage::monthly
            };
            for offset in 0..count {
                let month = first
                    .checked_add_months(Months::new(offset))
                    .ok_or(Stop::InvalidBody)?;
                let url = month_url(venue, month);
                let doc = fetcher.schedule(venue, url).await?;
                append(monthly(venue, &doc, month))?;
            }
        }
        "nara100" => {
            // The three rooms share each month tab. Read its printed month
            // in the large hall first, so expired slots cost only one request.
            for slot in 1..=3 {
                let mut expected = None;
                for hall in ['l', 'm', 's'] {
                    let url = base
                        .join(&format!("{hall}_event{slot}.html"))
                        .map_err(|_| Stop::InvalidBody)?;
                    let doc = fetcher.schedule(venue, url).await?;
                    let (month, page) = stage::nara(&doc).ok_or(Stop::InvalidBody)?;
                    if expected.is_some_and(|m| m != month) {
                        return Err(Stop::InvalidBody);
                    }
                    if month < first {
                        break;
                    }
                    expected = Some(month);
                    schedule.events_by_date.extend(page.events_by_date);
                }
            }
        }
        _ => return Err(Stop::Forbidden),
    }
    Ok(schedule)
}
