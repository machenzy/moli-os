//! The family's calendar as the assistant may touch it
//! (`moli_assistant::Calendar`): propose an event, under the rules of the
//! agents' `propose_calendar_event`. A person decides, on the same routes.

use std::sync::Arc;

use moli_assistant::{Calendar, DirectoryDone, EventDraft, EventProposed};
use moli_core::Origin;
use moli_runtime::Hub;

use crate::family::{Event, Family, Proposed, announce};

#[derive(Debug)]
pub(crate) struct FamilyCalendar {
    pub hub: Hub,
    pub family: Arc<Family>,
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
}
