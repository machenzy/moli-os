//! The family's calendar, as the conversation may touch it: read the days
//! ahead, propose an event, never write one. A person adds it or refuses it (the card under the
//! answer, the Calendrier and Famille pages). The book lives in the API; it
//! hands Moli this narrow door.

use serde_json::{Value as Json, json};

use super::{Assistant, MAX_CARDS, Message, Run, house};
use crate::directory::Done;

/// An event as the conversation words it; the family's book checks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventDraft {
    pub name: String,
    /// `YYYY-MM-DD`: its day, or its first one.
    pub day: String,
    /// Its last day, included, when it lasts several.
    pub last: Option<String>,
    /// `HH:MM`; none: all day long.
    pub start: Option<String>,
    pub end: Option<String>,
    pub location: Option<String>,
    pub note: Option<String>,
    /// Whom it is for; none: the family.
    pub people: Vec<String>,
}

/// What became of a proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventProposed {
    /// The proposal's id (`famille.json`).
    pub id: String,
    /// The same event was waiting already: nothing was added.
    pub already: bool,
    /// The family's calendar has it: nothing was proposed.
    pub in_calendar: bool,
}

pub trait Calendar: Send + Sync + std::fmt::Debug {
    /// Keeps `event` for a person to decide, on behalf of `by`, or says why not.
    fn propose<'a>(&'a self, event: EventDraft, by: &'a str) -> Done<'a, EventProposed>;
    /// The calendar from `from` (`YYYY-MM-DD`; none: today) for `days` days:
    /// `{today, from, to, events, holidays, school_holidays, proposals}`,
    /// only what a conversation needs (it may go to a model outside).
    fn read<'a>(&'a self, from: Option<&'a str>, days: Option<i64>) -> Done<'a, Json>;
}

/// `calendar`: the days ahead, offered with `propose_event`.
pub(crate) fn read_tool() -> Json {
    json!({
        "type": "function",
        "function": {
            "name": "calendar",
            "description": moli_i18n::tr!("assistant.tools.calendar.description"),
            "parameters": {
                "type": "object",
                "properties": {
                    "from": { "type": "string", "description": moli_i18n::tr!("assistant.tools.calendar.from") },
                    "days": { "type": "integer", "minimum": 1, "maximum": 62, "description": moli_i18n::tr!("assistant.tools.calendar.days") }
                },
                "required": []
            }
        }
    })
}

/// `propose_event`: offered when the house keeps a family calendar.
pub(crate) fn propose_tool() -> Json {
    let text = |key: &str| json!({ "type": "string", "description": moli_i18n::tr(key) });
    json!({
        "type": "function",
        "function": {
            "name": "propose_event",
            "description": moli_i18n::tr!("assistant.tools.propose_event.description"),
            "parameters": {
                "type": "object",
                "properties": {
                    "name": text("assistant.tools.propose_event.name"),
                    "day_said": text("assistant.tools.propose_event.day_said"),
                    "day": text("assistant.tools.propose_event.day"),
                    "last": text("assistant.tools.propose_event.last"),
                    "start": text("assistant.tools.propose_event.start"),
                    "end": text("assistant.tools.propose_event.end"),
                    "location": text("assistant.tools.propose_event.location"),
                    "note": text("assistant.tools.propose_event.note"),
                    "people": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": moli_i18n::tr!("assistant.tools.propose_event.people")
                    }
                },
                "required": ["name", "day_said", "day"]
            }
        }
    })
}

/// The event of a call. Models fill what they do not know with an empty
/// text: that is nothing said.
fn draft(args: &Json) -> EventDraft {
    let text = |key: &str| {
        args[key]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    let day = text("day").unwrap_or_default();
    EventDraft {
        name: text("name").unwrap_or_default(),
        // « From the 23rd to the 23rd » is one day, which may have hours.
        last: text("last").filter(|last| *last != day),
        day,
        start: text("start"),
        end: text("end"),
        location: text("location"),
        note: text("note"),
        people: args["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// The words of a conversation, one space around each.
pub(crate) fn heard(messages: &[Message]) -> String {
    let said: Vec<String> = messages.iter().flat_map(|m| words(&m.content)).collect();
    format!(" {} ", said.join(" "))
}

fn words(text: &str) -> Vec<String> {
    house::norm(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether the words the model gives for the day come from the conversation:
/// a small model asked for « le dentiste » alone picks a day by itself. One
/// word that counts is enough (« le jeudi 24 » for « jeudi »): a number, or
/// one longer than « the ».
fn day_was_said(day_said: &str, heard: &str) -> bool {
    words(day_said)
        .iter()
        .filter(|w| w.chars().count() > 3 || w.starts_with(|c: char| c.is_ascii_digit()))
        .any(|w| heard.contains(&format!(" {w} ")))
}

impl Assistant {
    pub(crate) fn calendar(&self) -> Option<std::sync::Arc<dyn Calendar>> {
        self.0
            .calendar
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// What the model is told of the calendar, when there is one.
    pub(crate) fn calendar_line(&self) -> String {
        if self.calendar().is_some() {
            moli_i18n::tr!("assistant.prompt.calendar")
        } else {
            String::new()
        }
    }

    /// `calendar`: what the days asked for hold, each with its weekday (a
    /// model works one out wrong now and then).
    pub(crate) async fn read_calendar(&self, args: &Json, run: &mut Run) -> Json {
        let Some(calendar) = self.calendar() else {
            return json!({ "error": "no family calendar in this house" });
        };
        let from = args["from"].as_str().map(str::trim);
        let from = from.filter(|f| !f.is_empty());
        let mut seen = match calendar.read(from, args["days"].as_i64()).await {
            Ok(seen) => seen,
            Err(why) => return json!({ "error": why }),
        };
        run.read_calendar = true;
        for (list, key) in [
            ("events", "start"),
            ("proposals", "start"),
            ("holidays", "day"),
        ] {
            let lines = seen.get_mut(list).and_then(Json::as_array_mut);
            for line in lines.into_iter().flatten() {
                let day = line[key]
                    .as_str()
                    .and_then(|t| t.get(..10))
                    .and_then(|d| d.parse::<jiff::civil::Date>().ok())
                    .and_then(|d| d.to_zoned(self.0.tz.clone()).ok());
                if let Some(day) = day {
                    line["on"] = json!(super::day_of(&day));
                }
            }
        }
        // Whoever sends an invitation chooses its name.
        seen["note"] = json!(moli_i18n::tr!("assistant.tools.calendar.data"));
        seen
    }

    /// `propose_event`: kept for a person, and shown with its two buttons.
    pub(crate) async fn propose_event(&self, args: &Json, run: &mut Run) -> Json {
        let Some(calendar) = self.calendar() else {
            return json!({ "error": "no family calendar in this house" });
        };
        if !day_was_said(args["day_said"].as_str().unwrap_or_default(), &run.heard) {
            let why = moli_i18n::tr!("assistant.tools.propose_event.no_day");
            return json!({ "status": "refused", "reason": why });
        }
        let event = draft(args);
        // Read back with its weekday: a wrong « jeudi » shows before it is said.
        let when = event
            .day
            .parse::<jiff::civil::Date>()
            .ok()
            .and_then(|d| d.to_zoned(self.0.tz.clone()).ok())
            .map(|d| super::day_of(&d));
        match calendar.propose(event, &moli_i18n::assistant()).await {
            Ok(kept) => {
                let card = json!({ "kind": "event", "id": kept.id });
                // The buttons come first: a full screen gives up its last card.
                if !run.cards.contains(&card) {
                    run.cards.insert(0, card);
                    run.cards.truncate(MAX_CARDS);
                }
                if kept.in_calendar {
                    return json!({
                        "status": "already_in_calendar",
                        "in_calendar": true,
                        "day": when,
                        "note": moli_i18n::tr!("assistant.tools.propose_event.known"),
                    });
                }
                json!({
                    "status": "proposed",
                    "in_calendar": false,
                    "already_proposed": kept.already,
                    "day": when,
                    "note": moli_i18n::tr!("assistant.tools.propose_event.waiting"),
                })
            }
            Err(why) => json!({ "status": "refused", "reason": why }),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::llm::tests::fake_provider;
    use crate::{ACTS, Config, LEAVES, Turn, tools_for};

    /// A calendar that keeps what it is asked (`full`: refuses everything).
    #[derive(Debug, Default)]
    pub(crate) struct FakeCalendar {
        pub(crate) kept: Mutex<Vec<(EventDraft, String)>>,
        pub(crate) full: bool,
        /// Has every event already.
        pub(crate) known: bool,
        pub(crate) read: Mutex<Vec<(Option<String>, Option<i64>)>>,
    }

    impl Calendar for FakeCalendar {
        fn propose<'a>(&'a self, event: EventDraft, by: &'a str) -> Done<'a, EventProposed> {
            Box::pin(async move {
                if self.full {
                    return Err("too many".to_owned());
                }
                self.kept.lock().unwrap().push((event, by.to_owned()));
                Ok(EventProposed {
                    id: "e1".into(),
                    already: false,
                    in_calendar: self.known,
                })
            })
        }

        fn read<'a>(&'a self, from: Option<&'a str>, days: Option<i64>) -> Done<'a, Json> {
            Box::pin(async move {
                self.read
                    .lock()
                    .unwrap()
                    .push((from.map(str::to_owned), days));
                Ok(
                    json!({ "events": [{ "name": "Judo", "start": "2099-12-24T10:00" }],
                    "proposals": [], "holidays": [{ "name": "Noël", "day": "2099-12-25" }] }),
                )
            })
        }
    }

    pub(crate) fn calls(name: &str, args: &Json) -> String {
        json!({ "choices": [{ "message": { "role": "assistant", "content": null, "tool_calls": [
            { "id": "c1", "type": "function",
              "function": { "name": name, "arguments": args.to_string() } }] } }] })
        .to_string()
    }

    pub(crate) fn says(text: &str) -> String {
        json!({ "choices": [{ "message": { "role": "assistant", "content": text } }] }).to_string()
    }

    /// Moli with `calendar`, whose model gives `answers`; what it was sent.
    pub(crate) async fn moli_with(
        calendar: Option<Arc<FakeCalendar>>,
        answers: Vec<String>,
    ) -> (Assistant, Arc<Mutex<Vec<String>>>) {
        let (url, asked) = fake_provider(answers).await;
        let config: Config = serde_json::from_value(json!({ "base_url": url })).unwrap();
        let hub = moli_runtime::Hub::new(moli_runtime::HubOptions::default()).unwrap();
        let moli = Assistant::new(hub, None, None, None, config).unwrap();
        if let Some(calendar) = calendar {
            moli.set_calendar(calendar);
        }
        (moli, asked)
    }

    pub(crate) fn asks(question: &str, spoken: bool) -> Turn {
        serde_json::from_value(json!({
            "spoken": spoken,
            "messages": [{ "role": "user", "content": question }],
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn an_event_is_proposed_with_its_card_and_goes_back_to_the_model() {
        for spoken in [false, true] {
            let calendar = Arc::new(FakeCalendar::default());
            let args = json!({ "name": " Dentiste ", "day_said": "le 24", "day": "2099-12-24", "last": "2099-12-24",
                "start": "10:00", "end": "", "location": "", "people": ["Alex", ""] });
            let (moli, asked) = moli_with(
                Some(calendar.clone()),
                vec![calls("propose_event", &args), says("C'est proposé.")],
            )
            .await;
            let reply = moli
                .turn(asks("Propose le dentiste le 24 à 10 h", spoken))
                .await
                .unwrap();
            assert_eq!(reply.reply, "C'est proposé.");
            assert_eq!(reply.cards, [json!({ "kind": "event", "id": "e1" })]);
            let kept = calendar.kept.lock().unwrap().clone();
            let expected = EventDraft {
                name: "Dentiste".into(),
                day: "2099-12-24".into(),
                start: Some("10:00".into()),
                people: vec!["Alex".into()],
                ..EventDraft::default()
            };
            assert_eq!(kept, [(expected, moli_i18n::assistant())]);
            let asked = asked.lock().unwrap().clone();
            assert!(asked[0].contains(r#""name":"propose_event""#));
            assert!(asked[1].contains("jeudi 24 décembre 2099"), "{}", asked[1]);
            assert!(asked[1].contains("in_calendar"));
        }
    }

    #[tokio::test]
    async fn a_refused_event_shows_no_card_and_says_why_to_the_model() {
        let calendar = Arc::new(FakeCalendar {
            full: true,
            ..FakeCalendar::default()
        });
        let (moli, asked) = moli_with(
            Some(calendar),
            vec![
                calls(
                    "propose_event",
                    &json!({ "name": "x", "day_said": "le 24", "day": "2099-12-24" }),
                ),
                says("Trop de propositions attendent."),
            ],
        )
        .await;
        let reply = moli.turn(asks("Propose x le 24", false)).await.unwrap();
        assert!(reply.cards.is_empty(), "{:?}", reply.cards);
        assert!(asked.lock().unwrap()[1].contains("too many"));
    }

    /// In the calendar already: the card says so, and the model does not
    /// speak of a proposal.
    #[tokio::test]
    async fn an_event_the_calendar_has_is_said_to_be_there() {
        let calendar = Arc::new(FakeCalendar {
            known: true,
            ..FakeCalendar::default()
        });
        let event = json!({ "name": "x", "day_said": "le 24", "day": "2099-12-24" });
        let (moli, asked) = moli_with(
            Some(calendar),
            vec![calls("propose_event", &event), says("Il y est déjà.")],
        )
        .await;
        let reply = moli.turn(asks("Propose x le 24", false)).await.unwrap();
        assert_eq!(reply.cards, [json!({ "kind": "event", "id": "e1" })]);
        let asked = asked.lock().unwrap();
        assert!(asked[1].contains("already_in_calendar"));
        assert!(!asked[1].contains("already_proposed"));
    }

    /// « Propose le dentiste »: the day the model picks by itself is refused,
    /// nothing is kept, and the model is told to ask.
    #[tokio::test]
    async fn a_day_nobody_said_is_never_proposed() {
        let calendar = Arc::new(FakeCalendar::default());
        let event = json!({ "name": "Dentiste", "day_said": "aujourd'hui", "day": "2099-12-24" });
        let (moli, asked) = moli_with(
            Some(calendar.clone()),
            vec![calls("propose_event", &event), says("Quel jour ?")],
        )
        .await;
        let reply = moli.turn(asks("Propose le dentiste", false)).await.unwrap();
        assert!(reply.cards.is_empty(), "{:?}", reply.cards);
        assert!(calendar.kept.lock().unwrap().is_empty());
        assert!(asked.lock().unwrap()[1].contains("Demande le jour"));

        let heard = |text: &str| heard(&asks(text, false).messages);
        for (day_said, text, said) in [
            ("jeudi 24 décembre", "ajoute dentiste Jeudi 10h", true),
            ("du 3 au 7 mars", "nos vacances du 3 au 7 mars", true),
            ("le 1er février", "le 1er fevrier, la crêperie", true),
            ("aujourd'hui", "on fête ça aujourd’hui", true),
            ("the next day", "propose the dentist", false),
            ("le 2", "le dentiste à 12 h", false),
            ("", "demain", false),
        ] {
            assert_eq!(day_was_said(day_said, &heard(text)), said, "{day_said}");
        }
    }

    /// No calendar: neither the tool nor a word of it. After the outside
    /// agent's words: no proposal either.
    #[tokio::test]
    async fn it_is_offered_only_with_a_calendar_and_never_after_an_agents_words() {
        let (moli, asked) = moli_with(None, vec![says("Bonjour.")]).await;
        moli.turn(asks("Bonjour", false)).await.unwrap();
        assert!(!asked.lock().unwrap()[0].contains("propose_event"));
        let mut run = Run::default();
        assert!(moli.propose_event(&json!({}), &mut run).await["error"].is_string());
        assert!(ACTS.contains(&"propose_event"));
    }

    /// The days are read, each with its weekday; from then on nothing is
    /// sent out of the house in this turn, whatever an event's name asks.
    #[tokio::test]
    async fn the_calendar_is_read_and_nothing_leaves_the_house_after() {
        let calendar = Arc::new(FakeCalendar::default());
        let (moli, asked) = moli_with(
            Some(calendar.clone()),
            vec![
                calls("calendar", &json!({ "from": "2099-12-24", "days": 2 })),
                calls("web_search", &json!({ "query": "Judo" })),
                says("Judo jeudi à 10 h."),
            ],
        )
        .await;
        let reply = moli
            .turn(asks("Qu'est-ce qu'on a le 24 ?", false))
            .await
            .unwrap();
        assert_eq!(reply.reply, "Judo jeudi à 10 h.");
        assert_eq!(
            *calendar.read.lock().unwrap(),
            [(Some("2099-12-24".to_owned()), Some(2))]
        );
        let asked = asked.lock().unwrap().clone();
        assert!(asked[0].contains(r#""name":"calendar""#));
        assert!(asked[1].contains("jeudi 24 décembre 2099"), "{}", asked[1]);
        assert!(asked[1].contains("vendredi 25 décembre 2099"));
        assert!(asked[2].contains("web_search is not offered"));
        assert!(LEAVES.iter().all(|tool| ACTS.contains(tool)));
        // Taken out of the offer, the house's own tools left in.
        let offered = json!([{ "function": { "name": "delegate" } },
            { "function": { "name": "set" } }]);
        let run = Run {
            read_calendar: true,
            ..Run::default()
        };
        assert_eq!(
            tools_for(&offered, &run),
            json!([{ "function": { "name": "set" } }])
        );
    }

    /// Moli, its calendar and its automations; the builder's draft is `nodes`
    /// (a trigger alone does nothing).
    async fn drafted(
        calendar: Option<Arc<FakeCalendar>>,
        nodes: Json,
        then: Vec<String>,
    ) -> (crate::Reply, usize, Vec<String>) {
        let edges = match nodes.as_array().map(Vec::len) {
            Some(2) => json!([{ "from": "t1", "port": "out", "to": "a1" }]),
            _ => json!([]),
        };
        let graph = json!({ "name": "Rendez-vous docteur", "mode": "single", "note": null,
            "nodes": nodes, "edges": edges });
        let mut answers = vec![
            calls(
                "automation",
                &json!({ "request": "Rendez-vous docteur mercredi à 10 h" }),
            ),
            says(&graph.to_string()),
        ];
        answers.extend(then);
        let (moli, asked) = moli_with(calendar, answers).await;
        let hub = moli_runtime::Hub::new(moli_runtime::HubOptions::default()).unwrap();
        let (autos, _engine) = moli_automation::Automations::start(
            &hub,
            moli_automation::Config::default(),
            None,
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
        moli.set_automations(autos.clone());
        // The dashboard sends the words of the conversation, not its tools.
        let turn = serde_json::from_value(json!({ "messages": [
            { "role": "user", "content": "Ajoute l'évènement Docteur pour demain à 10H" },
            { "role": "assistant", "content": "Quel est le nom complet ?" },
            { "role": "user", "content": "Rendez-vous docteur" },
        ] }))
        .unwrap();
        let reply = moli.turn(turn).await.unwrap();
        let asked = asked.lock().unwrap().clone();
        (reply, autos.list().len(), asked)
    }

    /// An appointment taken for an automation: the draft would do nothing,
    /// so none is kept, and the model is sent to the calendar.
    #[tokio::test]
    async fn an_automation_that_does_nothing_is_not_kept_and_leads_to_the_calendar() {
        let alone = json!([{ "id": "t1", "type": "at_time", "at": "10:00", "days": [3] }]);
        let calendar = Arc::new(FakeCalendar::default());
        let event = json!({ "name": "Docteur", "day_said": "demain", "day": "2099-12-23", "start": "10:00" });
        let (reply, kept, asked) = drafted(
            Some(calendar.clone()),
            alone.clone(),
            vec![calls("propose_event", &event), says("C'est proposé.")],
        )
        .await;
        assert_eq!(kept, 0);
        assert_eq!(reply.cards, [json!({ "kind": "event", "id": "e1" })]);
        assert_eq!(calendar.kept.lock().unwrap()[0].0.name, "Docteur");
        assert!(asked[2].contains("appelle `propose_event` maintenant"));

        // Without a calendar, nothing is kept either and no tool is named.
        let (reply, kept, asked) = drafted(None, alone, vec![says("Je ne peux pas.")]).await;
        assert_eq!(kept, 0);
        assert!(reply.cards.is_empty(), "{:?}", reply.cards);
        assert!(asked[2].contains("cette automatisation ne ferait rien"));
        assert!(!asked[2].contains("propose_event"));

        // One that says something is kept as before.
        let notify = json!([{ "id": "t1", "type": "at_time", "at": "10:00" },
            { "id": "a1", "type": "notify", "message": "Docteur", "channels": ["maison"] }]);
        let (reply, kept, _) = drafted(None, notify, vec![says("Brouillon prêt.")]).await;
        assert_eq!(kept, 1);
        assert_eq!(reply.cards.len(), 1);
    }
}
