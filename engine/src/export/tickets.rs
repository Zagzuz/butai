//! Reconcile the shared FANY search after every hall has chosen fresh or retained rows.
use super::*;
use crate::{fany, fetch::Fetcher};
use scraper::script::fany::{Listing, detail, priority};

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Ticket {
    label: String,
    url: Url,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum State {
    Fresh,
    Stale,
    Blocked,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Run {
    state: State,
    last_success_at: Option<DateTime<Utc>>,
}

pub(crate) struct Batch {
    run: Option<Run>,
    rows: Vec<Event>,
}

pub(super) fn valid_listing(state: &VenueState, event: &Event, run: Option<&Run>) -> bool {
    fany::supported(&state.venue)
        && matches!(state.status, Status::Fresh | Status::Stale)
        && state.last_success_at.is_some()
        && event.time.is_some()
        && run.is_some_and(|r| r.state != State::Blocked && r.last_success_at.is_some())
        && detail(&event.source_url)
        && !event.opening_date_only
        && event.program.is_empty()
}

pub(super) fn valid_ticket(state: &VenueState, event: &Event, run: Option<&Run>) -> bool {
    event.ticket.as_ref().is_none_or(|ticket| {
        fany::supported(&state.venue)
            && event.time.is_some()
            && detail(&ticket.url)
            && (event.origin != Origin::Fany || ticket.url == event.source_url)
            && priority(&ticket.label).is_some()
            && run.is_some_and(|r| r.state == State::Fresh && r.last_success_at.is_some())
    })
}

pub(crate) async fn collect<'a>(
    fetcher: &Fetcher,
    venues: impl Iterator<Item = &'a Venue>,
    previous: Option<&Snapshot>,
    today: NaiveDate,
) -> Batch {
    let venues: Vec<_> = venues.filter(|v| fany::supported(v)).collect();
    let Some(source) = venues.iter().find(|v| fany::dedicated(v)) else {
        return Batch {
            run: None,
            rows: vec![],
        };
    };
    if let Some(old) = previous
        && tokyo_date(old.generated_at) == today
        && let Some(run) = old.fany
        && run.state != State::Stale
    {
        return Batch::recover(old, run);
    }
    match fany::collect(fetcher, source, today).await {
        Ok(rows) => Batch::fresh(rows, &venues, Utc::now()),
        Err(reason) => {
            tracing::warn!(?reason, "FANY public search unavailable");
            let blocked = reason.is_refusal()
                || previous
                    .and_then(|p| p.fany)
                    .is_some_and(|r| r.state == State::Blocked);
            if !blocked
                && let Some(old) = previous
                && let Some(mut run) = old.fany
            {
                run.state = State::Stale;
                return Batch::recover(old, run);
            }
            Batch {
                run: Some(Run {
                    state: if blocked {
                        State::Blocked
                    } else {
                        State::Stale
                    },
                    last_success_at: previous.and_then(|p| p.fany?.last_success_at),
                }),
                rows: vec![],
            }
        }
    }
}

impl Batch {
    fn fresh(listings: Vec<Listing>, venues: &[&Venue], now: DateTime<Utc>) -> Self {
        let rooms: HashMap<_, _> = venues
            .iter()
            .map(|v| (v.name_ja.as_str(), v.id.as_str()))
            .collect();
        let rows = listings
            .into_iter()
            .filter_map(|item| {
                let id = *rooms.get(fany::room(&item.venue))?;
                if !fany::show(id, &item.title) {
                    return None;
                }
                Some(Event {
                    origin: Origin::Fany,
                    sellers: Default::default(),
                    venue_id: id.into(),
                    date: item.date,
                    time: Some(item.time),
                    title: item.title,
                    performers: item.performers,
                    program: vec![],
                    poster_url: None,
                    opening_date_only: false,
                    ticket: item.status.map(|label| Ticket {
                        label,
                        url: item.url.clone(),
                    }),
                    source_url: item.url,
                })
            })
            .collect();
        Self {
            run: Some(Run {
                state: State::Fresh,
                last_success_at: Some(now),
            }),
            rows,
        }
    }

    fn recover(old: &Snapshot, run: Run) -> Self {
        // Never advertise yesterday's sale state. On same-day reuse, matched
        // tickets may annotate a refreshed hall but must not recreate a deleted show.
        let rows = old
            .events
            .iter()
            .filter(|e| {
                run.state != State::Blocked
                    && (e.origin == Origin::Fany
                        || (run.state == State::Fresh && e.ticket.is_some()))
            })
            .map(|e| {
                let mut row = e.clone();
                if run.state != State::Fresh {
                    row.ticket = None;
                }
                row
            })
            .collect();
        Self {
            run: Some(run),
            rows,
        }
    }

    pub(crate) fn apply(mut self, snapshot: &mut Snapshot) {
        for e in &mut snapshot.events {
            e.ticket = None;
        }
        snapshot.fany = self.run;
        let Some(run) = self.run else { return };
        let today = tokyo_date(snapshot.generated_at);
        let mut rooms = HashMap::new();
        for state in &mut snapshot.venues {
            if !fany::supported(&state.venue) {
                continue;
            }
            if fany::dedicated(&state.venue) {
                // A successful search with no listings for a room is not a stop.
                state.previously_succeeded =
                    run.state == State::Blocked && run.last_success_at.is_some();
                state.status = if run.state == State::Blocked {
                    Status::Blocked
                } else {
                    Status::Disabled
                };
            } else if !matches!(state.status, Status::Fresh | Status::Stale)
                || state.last_success_at.is_none()
            {
                continue;
            }
            rooms.insert(state.venue.id.clone(), state);
        }
        // All five theatres are single rooms. Names vary (本公演 １回目 vs
        // 年末年始特別興行), but an advertised start identifies the performance.
        let mut slots = HashMap::<_, Vec<usize>>::new();
        for (i, e) in snapshot.events.iter().enumerate() {
            if rooms.contains_key(&e.venue_id) {
                slots
                    .entry((e.venue_id.clone(), e.date, e.time.clone()))
                    .or_default()
                    .push(i);
            }
        }
        self.rows.sort_by_key(|e| {
            e.ticket
                .as_ref()
                .and_then(|t| priority(&t.label))
                .unwrap_or(usize::MAX)
        });
        for row in self.rows {
            let Some(state) = rooms.get_mut(&row.venue_id) else {
                continue;
            };
            if row.date < today || run.state == State::Blocked {
                continue;
            }
            let slot = slots
                .entry((row.venue_id.clone(), row.date, row.time.clone()))
                .or_default();
            if !slot.is_empty() {
                let target = if slot.len() == 1 && crate::yoshimoto::matches(&state.venue) {
                    slot.first()
                } else {
                    slot.iter()
                        .find(|&&i| snapshot.events[i].title == row.title)
                };
                if let Some(&i) = target
                    && snapshot.events[i].ticket.is_none()
                {
                    snapshot.events[i].ticket = row.ticket;
                }
                continue;
            }
            if row.origin != Origin::Fany || !detail(&row.source_url) {
                continue;
            }
            if fany::dedicated(&state.venue) {
                state.status = if run.state == State::Fresh {
                    Status::Fresh
                } else {
                    Status::Stale
                };
                state.last_success_at = run.last_success_at;
            }
            slot.push(snapshot.events.len());
            snapshot.events.push(row);
        }
        snapshot.events.sort_by(|a, b| a.key().cmp(&b.key()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::scraper::{EventsByDate, ScrapedEvent, ScrapedSchedule};

    #[tokio::test]
    async fn one_ticket_per_slot_and_independent_recovery() {
        let config: crate::config::Config =
            toml::from_str(include_str!("../../../butai.toml")).unwrap();
        let find = |id: &str| config.sites.values().find(|v| v.id == id).unwrap();
        let hall = find("ngk");
        let extra = find("fany-rohm");
        let now: DateTime<Utc> = "2032-01-01T15:00:00Z".parse().unwrap();
        let date = tokyo_date(now);
        let item = |room: &str| Listing {
            venue: room.into(),
            title: "公演 １回目".into(),
            date,
            time: "13:00".into(),
            url: "https://ticket.fany.lol/reception/1/2".parse().unwrap(),
            status: Some("先着発売中".into()),
            performers: vec![],
        };
        let make = || {
            let event = ScrapedEvent {
                venue_id: hall.id.clone(),
                name: "元の公演".into(),
                title: None,
                source_url: hall.schedule_url.to_string(),
                starts_at: date.and_hms_opt(13, 0, 0).map(|d| d.time()),
                opening_date_only: false,
                performers: vec!["甲".into()],
                program: vec![],
                contact: None,
                price: None,
                sellers: Default::default(),
                details_url: None,
            };
            let schedule = ScrapedSchedule {
                events_by_date: vec![EventsByDate {
                    date,
                    events: vec![event],
                }],
            };
            Snapshot::build(
                vec![
                    (
                        hall,
                        Outcome::Updated {
                            schedule,
                            source_url: hall.schedule_url.clone(),
                        },
                    ),
                    (extra, Outcome::Disabled),
                ],
                None,
                ManualEvents::default(),
                now,
            )
        };
        let mut snapshot = make();
        let new = item("ロームシアター京都 サウスホール");
        let rows = vec![item(&hall.name_ja), new.clone(), new, item("未確認")];
        Batch::fresh(rows, &[hall, extra], now).apply(&mut snapshot);
        assert_eq!(snapshot.events.len(), 2);
        let original = snapshot
            .events
            .iter()
            .find(|e| e.venue_id == hall.id)
            .unwrap();
        assert_eq!(original.title, "元の公演");
        assert_eq!(original.performers, ["甲"]);
        assert_eq!(original.source_url, hall.schedule_url);
        assert!(snapshot.events.iter().all(|e| e.ticket.is_some()));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.json");
        snapshot.write(&path).unwrap();
        Snapshot::check(&path).unwrap();
        let mut repeat = make();
        collect(
            &Fetcher::new(std::iter::empty()).unwrap(),
            [hall, extra].into_iter(),
            Some(&snapshot),
            date,
        )
        .await
        .apply(&mut repeat);
        assert_eq!(repeat.events.len(), 2);
        assert!(repeat.events.iter().all(|e| e.ticket.is_some()));
        for state in [State::Stale, State::Blocked] {
            let mut next = make();
            Batch::recover(
                &snapshot,
                Run {
                    state,
                    last_success_at: Some(now),
                },
            )
            .apply(&mut next);
            assert!(next.events.iter().all(|e| e.ticket.is_none()));
            assert_eq!(next.events.len(), if state == State::Blocked { 1 } else { 2 });
            assert_eq!(next.venues[0].status, Status::Fresh);
            assert_eq!(next.venues[1].previously_succeeded, state == State::Blocked);
            assert_eq!(
                next.venues[1].status,
                if state == State::Blocked {
                    Status::Blocked
                } else {
                    Status::Stale
                }
            );
        }
        let mut refused = make();
        Batch::recover(
            &snapshot,
            Run {
                state: State::Blocked,
                last_success_at: None,
            },
        )
        .apply(&mut refused);
        assert!(!refused.venues[1].previously_succeeded);
        assert_eq!(refused.venues[1].status, Status::Blocked);
        assert_eq!(refused.events.len(), 1);
        assert!(refused.events[0].ticket.is_none());
        snapshot.events[0].ticket.as_mut().unwrap().url =
            "https://ticket.fany.lol/login".parse().unwrap();
        snapshot.write(&path).unwrap();
        assert!(Snapshot::check(&path).is_err());
    }
}
