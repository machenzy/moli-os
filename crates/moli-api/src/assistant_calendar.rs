//! The family's calendar as the assistant may touch it
//! (`moli_assistant::Calendar`): read the days ahead, and propose an event under
//! the rules of the agents' `propose_calendar_event`. A person decides, on the
//! same routes.

use std::sync::Arc;

use moli_assistant::{Calendar, DirectoryDone, EventDraft, EventProposed};
use moli_core::Origin;
use moli_runtime::Hub;
use serde_json::{Value, json};

use crate::family::{Event, Family, Proposed, announce};

/// The days read when none are asked for: the week ahead.
const DAYS: i64 = 7;
/// The most events one question brings to the model.
const MAX_EVENTS: usize = 60;

#[derive(Debug)]
pub(crate) struct FamilyCalendar {
    pub hub: Hub,
    pub family: Arc<Family>,
    pub calendars: Vec<(moli_core::InstanceId, Arc<moli_calendar::Calendar>)>,
}

/// `line` with only `keys`, those it has.
fn only(line: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .filter(|key| !line[**key].is_null())
        .map(|key| ((*key).to_owned(), line[*key].clone()))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// What the conversation gets of the agents' answer: the model may be outside
/// the house, so neither the notes, nor the ids, nor who proposed what and why.
fn for_the_model(seen: &Value) -> Value {
    let lines = |list: &Value| list.as_array().cloned().unwrap_or_default();
    let events = lines(&seen["events"]);
    let kept: Vec<Value> = events
        .iter()
        .take(MAX_EVENTS)
        .map(|e| {
            only(
                e,
                &[
                    "name", "start", "end", "all_day", "calendar", "people", "location",
                ],
            )
        })
        .collect();
    let proposals: Vec<Value> = lines(&seen["proposals"])
        .iter()
        .map(|p| {
            let e = &p["event"];
            let mut line = only(e, &["name", "last", "end"]);
            line["start"] = match e["start"].as_str() {
                Some(hour) => json!(format!("{}T{hour}", e["day"].as_str().unwrap_or_default())),
                None => e["day"].clone(),
            };
            line
        })
        .collect();
    let mut out = only(
        seen,
        &["today", "from", "to", "holidays", "school_holidays"],
    );
    out["more"] = json!(seen["more"] == true || events.len() > MAX_EVENTS);
    out["events"] = json!(kept);
    out["proposals"] = json!(proposals);
    out
}

impl Calendar for FamilyCalendar {
    fn propose<'a>(&'a self, event: EventDraft, by: &'a str) -> DirectoryDone<'a, EventProposed> {
        Box::pin(async move {
            let event = Event {
                id: String::new(),
                name: event.name,
                day: event.day,
                last: event.last,
                start: event.start,
                end: event.end,
                location: event.location,
                note: event.note,
                people: event.people,
                quiet: false,
            };
            match self.family.propose(event, by.to_owned(), None).await? {
                Proposed::Kept(event) => {
                    announce(&self.hub, Origin::Assistant, by, &event);
                    Ok(EventProposed {
                        id: event.id,
                        already: false,
                        in_calendar: false,
                    })
                }
                // Waiting already: the house was told once.
                Proposed::Waiting(id) => Ok(EventProposed {
                    id,
                    already: true,
                    in_calendar: false,
                }),
                Proposed::InCalendar(id) => Ok(EventProposed {
                    id,
                    already: false,
                    in_calendar: true,
                }),
            }
        })
    }

    fn read<'a>(&'a self, from: Option<&'a str>, days: Option<i64>) -> DirectoryDone<'a, Value> {
        Box::pin(async move {
            crate::calendar_tools::listing(
                &self.calendars,
                &self.family,
                from,
                days.or(Some(DAYS)),
                false,
            )
            .await
            .map(|seen| for_the_model(&seen))
        })
    }
}
