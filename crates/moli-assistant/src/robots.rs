//! Orders to robot vacuums. « Clean », « vacuum » and « mop » are three
//! requests, and only the mode of the robot tells them apart: it is read from
//! the person's words and set before the start, never left to the model nor to
//! what was asked the time before. And a start comes alone: beside it, the
//! model also wrote « not paused » and « not docking », the last of which
//! stops the robot (1 Jan. 2027).

use std::time::Duration;

use moli_core::{DeviceId, Kind, PointId, Semantic, Value};
use moli_runtime::DeviceView;
use serde_json::{Value as Json, json};

use super::{Assistant, Run, heard, house};

const START: &str = "clean";
const MODE: &str = "clean_mode";
/// The robot took its mode: the time it needs to work by it.
#[cfg(not(test))]
const SETTLES: Duration = Duration::from_secs(2);
#[cfg(test)]
const SETTLES: Duration = Duration::ZERO;

/// The cleaning a person asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cleaning {
    /// « Clean the house »: vacuum, then mop.
    Whole,
    Vacuum,
    Mop,
}

impl Cleaning {
    /// As robots that know several modes name it.
    fn mode(self) -> &'static str {
        match self {
            Self::Whole => "vacuum_then_mop",
            Self::Vacuum => "vacuum",
            Self::Mop => "mop",
        }
    }

    /// From the words said (see `heard::padded`). None: they do not say, or
    /// want both at once, which is the model's to set.
    pub(crate) fn asked(said: &str) -> Option<Self> {
        let says = |key: &str| heard::has(said, key);
        if says("assistant.robot.together") {
            return None;
        }
        match (says("assistant.robot.vacuum"), says("assistant.robot.mop")) {
            (true, true) => Some(Self::Whole),
            (true, false) => Some(Self::Vacuum),
            (false, true) => Some(Self::Mop),
            (false, false) => says("assistant.robot.clean").then_some(Self::Whole),
        }
    }
}

/// Whether this robot can be told to clean that way.
fn knows(view: &DeviceView, cleaning: Cleaning) -> bool {
    view.device.point(MODE).is_some_and(|p| {
        p.access.write
            && matches!(&p.kind, Kind::Enum { values } if values.iter().any(|v| **v == *cleaning.mode()))
    })
}

impl Assistant {
    /// The order to a machine an answer's `set` carries.
    fn machine_order(&self, args: &Json) -> Option<(PointId, DeviceView, bool)> {
        let on = args["value"].as_bool()?;
        let point = house::resolve_point(args["point"].as_str()?, &self.0.hub.snapshot().devices);
        let (device, key) = point.split()?;
        let view = self.0.hub.device(&device)?;
        (view.device.point(key)?.semantic == Semantic::Control).then_some((point, view, on))
    }

    /// The machine an answer's `set` puts to work, or sends somewhere.
    pub(crate) fn machine_sent(&self, args: &Json) -> Option<DeviceId> {
        let (_, view, on) = self.machine_order(args)?;
        on.then(|| view.device.id.clone())
    }

    /// What is done with an order to a robot before it leaves: `Some` is the
    /// answer in its place, nothing being sent.
    pub(crate) async fn robot_order(&self, args: &Json, run: &mut Run) -> Option<Json> {
        let (point, view, on) = self.machine_order(args)?;
        let (device, key) = point.split()?;
        if !on {
            // Already so, beside a real order to the same machine.
            let so = view
                .state
                .get(key)
                .is_some_and(|s| s.value == Value::Bool(false));
            return (so && run.sent.contains(&device)).then(|| {
                tracing::info!(%point, "an order that changes nothing, beside another: left out");
                json!({ "status": "left_out" })
            });
        }
        let cleaning = run.cleaning.filter(|_| key == START)?;
        if knows(&view, cleaning) {
            return self.cleans_as(&device, &view, cleaning, run).await;
        }
        // A robot that only vacuums is not sent to mop when another can.
        if cleaning != Cleaning::Mop {
            return None;
        }
        let snapshot = self.0.hub.snapshot();
        let able: Vec<&DeviceView> = snapshot
            .devices
            .iter()
            .filter(|v| knows(v, cleaning))
            .collect();
        if able.is_empty() {
            return None;
        }
        if able.iter().any(|v| run.sent.contains(&v.device.id)) {
            return Some(json!({ "status": "left_out" }));
        }
        let names: Vec<&str> = able.iter().map(|v| house::name_of(v)).collect();
        Some(json!({
            "status": "not_done",
            "note": moli_i18n::tr!(
                "assistant.robot.does_not_mop",
                device = house::name_of(&view),
                able = names.join(", ")
            ),
            "can_be_set": able
                .iter()
                .flat_map(|v| self.writable_points(&v.device.id))
                .collect::<Vec<_>>(),
        }))
    }

    /// Sets the mode before the start. It did not go through: no start, the
    /// robot would wash what was to be vacuumed.
    async fn cleans_as(
        &self,
        device: &DeviceId,
        view: &DeviceView,
        cleaning: Cleaning,
        run: &mut Run,
    ) -> Option<Json> {
        let mode = Value::from(cleaning.mode());
        if view.state.get(MODE).is_some_and(|s| s.value == mode) {
            return None;
        }
        let order = json!({ "point": format!("{device}/{MODE}"), "value": cleaning.mode() });
        let told = self.set(&order, run).await;
        match told["status"].as_str() {
            Some("done") => {
                tokio::time::sleep(SETTLES).await;
                None
            }
            // Both wait for the same person.
            Some("awaiting_approval") => None,
            _ => Some(told),
        }
    }

    /// The model's own choice of a mode gives way to the person's words.
    pub(crate) fn mode_said(&self, args: &Json, run: &Run) -> Option<Json> {
        let cleaning = run.cleaning?;
        let point = house::resolve_point(args["point"].as_str()?, &self.0.hub.snapshot().devices);
        let (device, key) = point.split()?;
        if key != MODE || !knows(&self.0.hub.device(&device)?, cleaning) {
            return None;
        }
        let mut said = args.clone();
        said["value"] = json!(cleaning.mode());
        Some(said)
    }
}

#[cfg(test)]
#[path = "robots_tests.rs"]
mod tests;
