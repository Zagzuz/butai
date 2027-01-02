//! The public schedule is checked once. Only Chromium may issue page-initiated
//! requests, under a per-request lease from the same fetcher as every venue.
use std::{collections::BTreeMap, time::Duration};

use butai_protocol::protos::scout::{
    RenderCommand, RenderedSchedule, ScrapeRequest, Site, butai_scout_client::ButaiScoutClient,
    render_command::Kind as Command, render_update::Kind as Update,
};
use chrono::{NaiveDate, NaiveTime};
use common::{
    scraper::{EventsByDate, ScrapedEvent, ScrapedSchedule},
    venue::Venue,
};
use futures::channel::mpsc;
use tokio::time::timeout;
use tonic::transport::Channel;
use tracing::{info, warn};
use url::Url;

use crate::{
    engine::Outcome,
    fetch::{Fetcher, Stop},
};

const HALLS: &[(&str, &str)] = &[
    ("dotonbori", "dotonbori.yoshimoto.co.jp"),
    ("ngk", "ngk.yoshimoto.co.jp"),
    ("manzai-gekijyo", "manzaigekijyo.yoshimoto.co.jp"),
    ("morinomiya-manzai", "morinomiya-manzaigekijyo.yoshimoto.co.jp"),
    ("morinomiya-owarai", "owaraigekijyo.yoshimoto.co.jp"),
];
pub const FEED_HOST: &str = "feed-api.yoshimoto.co.jp";
// One stylesheet, six scripts, one preflight and GET. Month switching stays in the DOM.
const MAX_RESOURCES: usize = 9;

pub fn matches(venue: &Venue) -> bool {
    HALLS.iter().any(|&(id, host)| {
        venue.id == id
            && venue.schedule_url.as_str() == format!("https://{host}/schedule/")
            && venue.official_url.origin() == venue.schedule_url.origin()
    })
}

pub fn resource_origin(venue: &Venue, url: &Url) -> bool {
    url.origin() == venue.schedule_url.origin()
        || (url.scheme() == "https" && url.port().is_none() && url.host_str() == Some(FEED_HOST))
}

pub async fn collect(
    venue: &Venue,
    fetcher: &Fetcher,
    scout: &ButaiScoutClient<Channel>,
) -> Outcome {
    match timeout(Duration::from_secs(240), render(venue, fetcher, scout.clone()))
        .await
        .unwrap_or(Err(Stop::Deferred))
    {
        Ok(updated) => updated,
        Err(reason) => {
            warn!(venue = %venue.id, ?reason, "Scout schedule unavailable");
            if reason.is_refusal() {
                Outcome::Blocked
            } else {
                Outcome::Failed
            }
        }
    }
}

async fn render(
    venue: &Venue,
    fetcher: &Fetcher,
    mut scout: ButaiScoutClient<Channel>,
) -> Result<Outcome, Stop> {
    let document = fetcher.schedule(venue, venue.schedule_url.clone()).await?;
    let (mut commands, stream) = mpsc::channel(1);
    let mut send = |kind| {
        commands
            .try_send(RenderCommand { kind: Some(kind) })
            .map_err(|_| Stop::Transport)
    };
    send(Command::Document(ScrapeRequest {
        site: Site::Yoshimoto as i32,
        url: document.url.to_string(),
        html: document.html,
        user_agent: document.user_agent.into(),
    }))?;
    let mut updates = scout
        .render(stream)
        .await
        .map_err(|_| Stop::Transport)?
        .into_inner();
    let mut count = 0;
    loop {
        match updates
            .message()
            .await
            .map_err(|_| Stop::Transport)?
            .and_then(|m| m.kind)
        {
            Some(Update::ResourceUrl(raw)) if count < MAX_RESOURCES && raw.len() <= 4096 => {
                let url = Url::parse(&raw).map_err(|_| Stop::Forbidden)?;
                let _permit = fetcher.browser_permit(venue, &url).await.inspect_err(|reason| {
                    warn!(venue = %venue.id, dependency = url.host_str() == Some(FEED_HOST), ?reason, "Browser resource refused");
                })?;
                count += 1;
                send(Command::Permit(()))?;
                let response = timeout(Duration::from_secs(45), updates.message())
                    .await
                    .map_err(|_| Stop::Transport)?
                    .map_err(|_| Stop::Transport)?;
                let Some(Update::Status(status)) = response.and_then(|m| m.kind) else {
                    return Err(Stop::Transport);
                };
                tracing::debug!(host = url.host_str(), status, "Chromium response");
                match status {
                    200..=299 => (),
                    300..=399 | 401 | 403 | 429 | 451 => return Err(Stop::Forbidden),
                    _ => return Err(Stop::Transport),
                }
            }
            Some(Update::Schedule(rows)) => {
                let schedule = facts(rows, venue, &document.url).ok_or(Stop::InvalidBody)?;
                info!(venue = %venue.id, resources = count, "Read rendered schedule");
                return Ok(Outcome::Updated {
                    schedule,
                    source_url: document.url,
                });
            }
            Some(Update::Blocked(_)) => return Err(Stop::Forbidden),
            _ => return Err(Stop::InvalidBody),
        }
    }
}

fn facts(rows: RenderedSchedule, venue: &Venue, url: &Url) -> Option<ScrapedSchedule> {
    if rows.shows.len() > 512 || rows.shows.is_empty() != rows.confirmed_empty {
        return None;
    }
    let mut days = BTreeMap::<_, Vec<_>>::new();
    for row in rows.shows {
        let date = NaiveDate::parse_from_str(&row.date, "%Y-%m-%d").ok()?;
        let time = if row.time.is_empty() {
            None
        } else {
            Some(NaiveTime::parse_from_str(&row.time, "%H:%M").ok()?)
        };
        if row.performers.len() > 128
            || row
                .performers
                .iter()
                .any(|p| p.trim().is_empty() || p.chars().count() > 256 || p.contains(['\n', '\r']))
        {
            return None;
        }
        let title = row.title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() || title.chars().count() > 256 {
            return None;
        }
        days.entry(date).or_default().push(ScrapedEvent {
            venue_id: venue.id.clone(),
            name: title,
            title: None,
            source_url: url.to_string(),
            starts_at: time,
            opening_date_only: false,
            performers: row.performers,
            program: vec![],
            price: None,
            contact: None,
            sellers: Default::default(),
            details_url: None,
        });
    }
    Some(ScrapedSchedule {
        events_by_date: days
            .into_iter()
            .map(|(date, events)| EventsByDate { date, events })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_http::venue;
    use butai_protocol::protos::scout::Performance;

    #[test]
    fn only_bounded_valid_facts_from_the_checked_source() {
        let site = venue("https://example.invalid/schedule/");
        let show = Performance {
            date: "2032-02-29".into(),
            time: "13:30".into(),
            title: "  見本   の会 ".into(),
            performers: vec!["見本".into()],
        };
        let parse = |shows| {
            facts(
                RenderedSchedule {
                    shows,
                    confirmed_empty: false,
                },
                &site,
                &site.schedule_url,
            )
        };
        let schedule = parse(vec![show.clone()]).unwrap();
        let event = &schedule.events_by_date[0].events[0];
        assert_eq!(event.name, "見本 の会");
        assert_eq!(event.venue_id, site.id);
        assert_eq!(event.source_url, site.schedule_url.as_str());
        assert_eq!(event.starts_at, NaiveTime::from_hms_opt(13, 30, 0));
        assert_eq!(event.performers, ["見本"]);
        let untimed = parse(vec![Performance {
            time: String::new(),
            ..show.clone()
        }])
        .unwrap();
        assert_eq!(untimed.events_by_date[0].events[0].starts_at, None);
        assert!(parse(vec![]).is_none());
        assert!(
            facts(
                RenderedSchedule {
                    shows: vec![],
                    confirmed_empty: true
                },
                &site,
                &site.schedule_url
            )
            .unwrap()
            .events_by_date
            .is_empty()
        );
        assert!(parse(vec![show.clone(); 512]).is_some());
        assert!(parse(vec![show.clone(); 513]).is_none());
        for bad in [
            Performance {
                performers: vec!["見本".into(); 129],
                ..show.clone()
            },
            Performance {
                performers: vec!["あ".repeat(257)],
                ..show.clone()
            },
            Performance {
                performers: vec![" ".into()],
                ..show.clone()
            },
            Performance {
                date: "2031-02-29".into(),
                ..show.clone()
            },
            Performance {
                time: "25:00".into(),
                ..show.clone()
            },
            Performance {
                title: " ".into(),
                ..show.clone()
            },
            Performance {
                title: "あ".repeat(257),
                ..show.clone()
            },
        ] {
            assert!(parse(vec![show.clone(), bad]).is_none());
        }
    }
}
