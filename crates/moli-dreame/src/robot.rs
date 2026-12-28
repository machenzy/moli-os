//! What a Dreame robot says (numbered properties: service, property), and
//! what Moli makes of it. Pure: answers in, points and orders out.
//!
//! The keys are those of the other robots (`moli-tuya`, `moli-valetudo`):
//! the dashboard's robot card reads them whatever the brand.

use std::collections::BTreeMap;

use moli_core::{Access, Device, DeviceId, InstanceId, Kind, PointSpec, Semantic, Unit, Value};
use serde_json::{Value as Json, json};

/// A property: its service (`siid`) and number (`piid`).
pub(crate) type Property = (u16, u16);

const STATE: Property = (2, 1);
const ERROR: Property = (2, 2);
const BATTERY: Property = (3, 1);
const TIME: Property = (4, 2);
const AREA: Property = (4, 3);
const SUCTION: Property = (4, 4);
const TASK: Property = (4, 7);
const MODE: Property = (4, 23);
/// A list of `{k, v}` settings, `CleanGenius` among them (`SmartHost`).
const SETTINGS: Property = (4, 50);

/// Read at every poll.
pub(crate) const LIVE: [Property; 9] = [
    STATE, ERROR, BATTERY, TIME, AREA, SUCTION, TASK, MODE, SETTINGS,
];

/// What wears out: its key, the percentage left.
const WEAR: [(&str, Property); 6] = [
    ("main_brush", (9, 2)),
    ("side_brush", (10, 2)),
    ("filter", (11, 1)),
    ("sensors", (16, 1)),
    ("mop_pad", (18, 1)),
    ("detergent", (20, 1)),
];

/// Read now and then.
pub(crate) fn slow() -> impl Iterator<Item = Property> {
    WEAR.iter().map(|(_, p)| *p)
}

/// Suction levels, by their number.
const SUCTIONS: [&str; 4] = ["quiet", "normal", "strong", "max"];

/// Cleaning modes and their two bits. Robots that lift their mop swap 0 and
/// 2 (Tasshack/dreame-vacuum, `MOP_PAD_LIFTING`).
const MODES: [(&str, i64); 4] = [
    ("vacuum_then_mop", 3),
    ("vacuum", 0),
    ("mop", 1),
    ("vacuum_and_mop", 2),
];

/// Models whose mop does not lift are not told apart yet: only those known
/// to lift it may have their mode read and set.
const LIFTING: [&str; 3] = ["r2469a", "r2469x", "r2449a"];

fn swapped(bits: i64) -> i64 {
    match bits {
        0 => 2,
        2 => 0,
        other => other,
    }
}

/// A robot of the account.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Robot {
    pub id: String,
    pub name: Option<String>,
    pub model: String,
    /// The server it is bound to (`bindDomain`).
    pub broker: String,
}

/// The robot vacuums in the account's device list.
pub(crate) fn robots(data: &Json) -> Vec<Robot> {
    let text = |d: &Json, k: &str| {
        d[k].as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(64).collect::<String>())
    };
    data["page"]["records"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let model = text(d, "model")?;
            let short = model.strip_prefix("dreame.vacuum.")?.to_owned();
            let id = match &d["did"] {
                Json::Number(n) => n.to_string(),
                _ => text(d, "did")?,
            };
            let plain = id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            plain.then(|| Robot {
                id,
                name: text(d, "customName"),
                model: short,
                broker: text(d, "bindDomain").unwrap_or_default(),
            })
        })
        .take(16)
        .collect()
}

/// The parameters of a reading.
pub(crate) fn asked(robot: &str, properties: impl Iterator<Item = Property>) -> Json {
    properties
        .map(|(siid, piid)| json!({"did": robot, "siid": siid, "piid": piid}))
        .collect()
}

/// The values the robot gave; those it does not have are left out.
pub(crate) fn given(result: &Json) -> BTreeMap<Property, Json> {
    result
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["code"].as_i64().unwrap_or(0) == 0 && !p["value"].is_null())
        .filter_map(|p| {
            let part = |k: &str| u16::try_from(p[k].as_u64()?).ok();
            Some(((part("siid")?, part("piid")?), p["value"].clone()))
        })
        .collect()
}

/// What the robot last said.
#[derive(Clone, Debug, Default)]
pub(crate) struct Status {
    values: BTreeMap<Property, Json>,
}

impl Status {
    pub fn update(&mut self, values: BTreeMap<Property, Json>) {
        self.values.extend(values);
    }

    fn number(&self, property: Property) -> Option<i64> {
        self.values.get(&property)?.as_i64()
    }

    /// The numbers behind the words, for the log.
    pub fn raw(&self) -> [Option<i64>; 4] {
        [STATE, TASK, MODE, ERROR].map(|p| self.number(p))
    }

    /// A cleaning is under way, paused or not. Between two rooms the robot
    /// may wash its mop or charge: the task, not the state, says it goes on.
    pub fn in_session(&self) -> bool {
        match self.number(STATE) {
            Some(1 | 3 | 7 | 12 | 15 | 25 | 27 | 37 | 38 | 97 | 101..=104) => true,
            Some(4 | 6 | 9 | 10 | 16..=22 | 24 | 28 | 30..=34 | 105 | 106 | 116 | 117) => {
                matches!(self.number(TASK), Some(1..=4 | 6..=9 | 11..=16))
            }
            _ => false,
        }
    }

    fn paused(&self) -> bool {
        matches!(self.number(STATE), Some(3 | 4 | 21 | 102 | 106)) && self.in_session()
    }

    /// Moli's word for the robot's state.
    fn state(&self) -> Option<&'static str> {
        Some(match self.number(STATE)? {
            1 | 7 | 12 | 15 | 25 | 27 | 37 | 38 | 97 | 101 | 103 | 104 | 107 => "cleaning",
            4 if self.fault() => "error",
            3 | 4 | 21 | 36 | 95 | 99 | 102 | 106 | 108 => "paused",
            5 | 10 | 16 | 17 | 18 | 28 | 31 | 121 => "returning",
            6 | 24 | 118 => "charging",
            8 => "drying_mop",
            9 | 20 | 30 | 105 | 116 | 117 => "washing_mop",
            13 => "docked",
            22 | 34 | 35 => "emptying",
            23 => "manual_control",
            2 | 19 | 29 | 32 | 33 => "idle",
            11 | 26 | 96 | 98 | 120 | 122 => "moving",
            14 => "updating",
            _ => "unknown",
        })
    }

    /// 68 asks to take the wet mop off after a cleaning; a robot whose
    /// station dries it says so every time.
    fn error(&self) -> i64 {
        self.number(ERROR).filter(|e| *e != 68).unwrap_or(0)
    }

    fn fault(&self) -> bool {
        self.error() > 0
    }

    /// Whether `CleanGenius` picks the mode by itself.
    pub fn automatic(&self) -> bool {
        let settings = match self.values.get(&SETTINGS) {
            Some(Json::String(text)) => serde_json::from_str(text).unwrap_or(Json::Null),
            Some(other) => other.clone(),
            None => return false,
        };
        settings
            .as_array()
            .into_iter()
            .flatten()
            .any(|s| s["k"] == "SmartHost" && s["v"].as_i64().is_some_and(|v| v > 0))
    }

    /// The points' values; `None` when the robot has not said.
    pub fn points(&self, model: &str) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        if let Some(state) = self.state() {
            let session = self.in_session();
            out.push(("state", Value::from(state)));
            out.push(("clean", Value::Bool(session)));
            out.push(("pause", Value::Bool(self.paused())));
            out.push(("dock", Value::Bool(state == "returning")));
            out.push(("empty_bin", Value::Bool(state == "emptying")));
        }
        if self.number(ERROR).is_some() {
            out.push(("fault", Value::Bool(self.fault())));
            out.push(("detail", Value::from(problem(self.error()).as_str())));
        }
        if let Some(level) = self.number(BATTERY).filter(|l| (0..=100).contains(l)) {
            out.push(("battery", Value::Int(level)));
        }
        if let Some(minutes) = self.number(TIME).filter(|m| (0..=100_000).contains(m)) {
            out.push(("clean_time", Value::Int(minutes * 60)));
        }
        if let Some(area) = self.number(AREA).filter(|a| (0..=100_000).contains(a)) {
            out.push(("clean_area", Value::Int(area)));
        }
        if let Some(level) = self.number(SUCTION) {
            let word = usize::try_from(level).ok().and_then(|l| SUCTIONS.get(l));
            out.push(("fan_speed", word.map_or(Value::Null, |w| Value::from(*w))));
        }
        if lifts(model)
            && let Some(raw) = self.number(MODE)
        {
            let bits = swapped(raw & 3);
            let word = MODES.iter().find(|(_, b)| *b == bits).map(|(w, _)| *w);
            // CleanGenius decides alone: none of the modes is the current one.
            let word = word.filter(|_| !self.automatic());
            out.push(("clean_mode", word.map_or(Value::Null, Value::from)));
        }
        for (key, property) in WEAR {
            if let Some(left) = self.number(property).filter(|l| (0..=100).contains(l)) {
                out.push((key, Value::Int(left)));
            }
        }
        out
    }
}

fn lifts(model: &str) -> bool {
    LIFTING.contains(&model)
}

/// Dreame's error codes in words; the number for those Moli does not know.
/// Meanings from Tasshack/dreame-vacuum and ioBroker.dreame (MIT).
fn problem(code: i64) -> String {
    let word = match code {
        i64::MIN..=0 => return String::new(),
        1 | 6 => "souleve",
        2 => "vide",
        3 | 5 | 49 => "pare_chocs",
        4 | 7 | 24..=27 | 38..=40 | 48 | 56 | 58 => "capteurs",
        8 => "bac_absent",
        9 => "reservoir_absent",
        10 | 107 | 116 => "eau_propre",
        11 | 101 | 104 => "bac_plein",
        12 => "brosse",
        13 => "brosse_laterale",
        14 | 30 => "ventilateur",
        15 | 16 | 31 | 32 => "roue",
        17 | 18 | 47 | 54 | 55 | 57 | 61..=67 | 78 | 80 | 81 | 90..=99 | 200 => "bloque",
        19 | 1000 => "base_introuvable",
        20 | 22 | 29 | 75 => "batterie",
        21 | 28 => "charge",
        51 => "filtre",
        59 => "zone_interdite",
        69..=72 | 74 | 111 | 112 | 120 => "serpillieres",
        76 | 105 | 106 | 108..=110 | 118 => "eau_sale",
        102 | 103 => "bac_ouvert",
        114 | 119 | 124 => "plateau",
        117 => "station",
        121 => "sac_plein",
        _ => return moli_i18n::tr!("pilotes.dreame.erreur.autre", code = code),
    };
    moli_i18n::tr(&format!("pilotes.dreame.erreur.{word}"))
}

fn point(key: &str, label: &str, kind: Kind, semantic: Semantic, write: bool) -> PointSpec {
    PointSpec {
        key: key.into(),
        label: moli_i18n::tr(&format!("pilotes.dreame.{label}")).into(),
        kind,
        access: Access { read: true, write },
        unit: None,
        semantic,
    }
}

fn words<'a>(words: impl Iterator<Item = &'a str>) -> Kind {
    Kind::Enum {
        values: words.map(Into::into).collect(),
    }
}

/// A robot as Moli shows it. What it does not have (a detergent tank…) is
/// left out: `known` is what it answered.
pub(crate) fn device(instance: &InstanceId, robot: &Robot, known: &Status) -> Device {
    let number = |max: Option<f64>| Kind::Numeric {
        min: Some(0.0),
        max,
        step: None,
    };
    let unit = |mut p: PointSpec, unit: Unit| {
        p.unit = Some(unit);
        p
    };
    let order = |key, label| point(key, label, Kind::Binary, Semantic::Control, true);
    let mut points = vec![
        order("clean", "nettoyage"),
        order("pause", "pause"),
        order("dock", "retour"),
        order("empty_bin", "vider"),
        point("locate", "localiser", Kind::Binary, Semantic::Other, true),
        point("state", "etat", Kind::Text, Semantic::Other, false),
        unit(
            point(
                "battery",
                "batterie",
                number(Some(100.0)),
                Semantic::Battery,
                false,
            ),
            Unit::Percent,
        ),
        point(
            "fan_speed",
            "aspiration",
            words(SUCTIONS.into_iter()),
            Semantic::Config,
            true,
        ),
    ];
    if lifts(&robot.model) {
        points.push(point(
            "clean_mode",
            "mode",
            words(MODES.iter().map(|(w, _)| *w)),
            Semantic::Config,
            true,
        ));
    }
    points.push(unit(
        point("clean_time", "duree", number(None), Semantic::Other, false),
        Unit::Second,
    ));
    points.push(unit(
        point(
            "clean_area",
            "surface",
            number(None),
            Semantic::Other,
            false,
        ),
        Unit::Other("m²".into()),
    ));
    points.push(point(
        "fault",
        "probleme",
        Kind::Binary,
        Semantic::Alert,
        false,
    ));
    points.push(point(
        "detail",
        "detail",
        Kind::Text,
        Semantic::Other,
        false,
    ));
    for (key, property) in WEAR {
        if known.number(property).is_some() {
            points.push(unit(
                point(key, key, number(Some(100.0)), Semantic::Other, false),
                Unit::Percent,
            ));
        }
    }
    Device {
        id: DeviceId::new(instance, &robot.id),
        instance: instance.clone(),
        native_name: robot.name.as_deref().unwrap_or("Dreame").into(),
        manufacturer: Some("Dreame".into()),
        model: Some(robot.model.as_str().into()),
        description: None,
        native_room: None,
        members: Vec::new(),
        points,
    }
}

/// One thing to send to the robot: a method and its parameters.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Order {
    pub method: &'static str,
    pub params: Json,
}

fn action(robot: &str, siid: u16, aiid: u16) -> Order {
    Order {
        method: "action",
        params: json!({"did": robot, "siid": siid, "aiid": aiid, "in": []}),
    }
}

fn write(robot: &str, (siid, piid): Property, value: &Json) -> Order {
    Order {
        method: "set_properties",
        params: json!([{"did": robot, "siid": siid, "piid": piid, "value": value}]),
    }
}

/// Why an order is not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unknown,
    /// The bin is emptied at the station, not in the middle of a cleaning.
    Busy,
    /// The robot has not told its settings yet: writing would lose them.
    NotRead,
}

/// What to send for a point set to `value`, in order.
pub(crate) fn orders(
    robot: &Robot,
    status: &Status,
    key: &str,
    value: &Value,
) -> Result<Vec<Order>, Refusal> {
    let id = robot.id.as_str();
    let start = || vec![action(id, 2, 1)];
    let stop = || vec![action(id, 4, 2)];
    Ok(match (key, value) {
        // START also resumes a paused cleaning.
        ("clean", Value::Bool(true)) | ("pause", Value::Bool(false)) => start(),
        ("clean" | "dock", Value::Bool(false)) => stop(),
        ("pause", Value::Bool(true)) => vec![action(id, 2, 2)],
        ("dock", Value::Bool(true)) => vec![action(id, 3, 1)],
        ("locate", Value::Bool(true)) => vec![action(id, 7, 1)],
        ("empty_bin", Value::Bool(true)) if status.in_session() => return Err(Refusal::Busy),
        ("empty_bin", Value::Bool(true)) => vec![action(id, 15, 1)],
        ("fan_speed", Value::Text(word)) => {
            let level = SUCTIONS
                .iter()
                .position(|s| **s == **word)
                .ok_or(Refusal::Unknown)?;
            vec![write(id, SUCTION, &json!(level))]
        }
        ("clean_mode", Value::Text(word)) if lifts(&robot.model) => {
            let (_, bits) = MODES
                .iter()
                .find(|(w, _)| **w == **word)
                .ok_or(Refusal::Unknown)?;
            // The other bits are the station's settings: kept as read.
            let raw = status.number(MODE).ok_or(Refusal::NotRead)?;
            let mut out = Vec::new();
            if status.automatic() {
                out.push(write(
                    id,
                    SETTINGS,
                    &json!(json!({"k": "SmartHost", "v": 0}).to_string()),
                ));
            }
            out.push(write(id, MODE, &json!((raw & !3) | swapped(*bits))));
            out
        }
        _ => return Err(Refusal::Unknown),
    })
}

/// Whether the robot took an order: `{code: 0}`, or a list of them.
pub(crate) fn taken(result: &Json) -> Result<(), i64> {
    let code = |r: &Json| r["code"].as_i64().unwrap_or(0);
    let refused = match result {
        Json::Array(list) => list.iter().map(code).find(|c| *c != 0),
        one => Some(code(one)).filter(|c| *c != 0),
    };
    refused.map_or(Ok(()), Err)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
