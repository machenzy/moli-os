use moli_core::{Kind, PointId, Semantic, Value};
use serde_json::{Value as Json, json};

use super::Cleaning;
use crate::tests::{Fake, hub_with, point};
use crate::{Assistant, Reply, Turn, heard};

const WASHER: &str = "Robot laveur";
const VACUUM: &str = "Robot du salon";

async fn house() -> (moli_runtime::Hub, impl Fn(&str, &str) -> String) {
    let orders = || {
        ["clean", "pause", "dock"].map(|key| {
            let mut p = point(key, Kind::Binary, true);
            p.semantic = Semantic::Control;
            p
        })
    };
    let idle = || {
        vec![
            ("clean", Value::Bool(false)),
            ("pause", Value::Bool(false)),
            ("dock", Value::Bool(false)),
        ]
    };
    let modes = Kind::Enum {
        values: vec!["vacuum_then_mop".into(), "vacuum".into(), "mop".into()],
    };
    let mut washer = orders().to_vec();
    washer.push(point("clean_mode", modes, true));
    let mut state = idle();
    state.push(("clean_mode", Value::from("vacuum_then_mop")));
    let hub = hub_with(Fake(vec![
        (WASHER, washer, state),
        (VACUUM, orders().to_vec(), idle()),
    ]))
    .await;
    let snapshot = hub.snapshot();
    let at = move |name: &str, key: &str| {
        let v = snapshot
            .devices
            .iter()
            .find(|v| &*v.device.native_name == name)
            .unwrap();
        format!("{}/{key}", v.device.id)
    };
    (hub, at)
}

fn set(orders: &[(String, Json)]) -> String {
    let calls: Vec<Json> = orders
        .iter()
        .enumerate()
        .map(|(i, (point, value))| {
            let args =
                json!({"point": point, "value": value, "say": "C'est parti.", "complete": true});
            json!({"id": format!("c{i}"), "type": "function",
                "function": {"name": "set", "arguments": args.to_string()}})
        })
        .collect();
    json!({"choices":[{"message":{"content":null,"tool_calls":calls}}]}).to_string()
}

async fn turn(hub: &moli_runtime::Hub, said: &str, answers: Vec<String>) -> (Reply, String) {
    let (url, asked) = crate::llm::tests::fake_provider(answers).await;
    let config = serde_json::from_value(json!({ "base_url": url })).unwrap();
    let moli = Assistant::new(hub.clone(), None, None, None, config).unwrap();
    let turn: Turn = serde_json::from_value(
        json!({"spoken": true, "messages": [{"role": "user", "content": said}]}),
    )
    .unwrap();
    let reply = moli.turn(turn).await.unwrap();
    let last = asked.lock().unwrap().last().cloned().unwrap_or_default();
    (reply, last)
}

/// What was ordered: point and value, held or not.
fn given(reply: &Reply) -> Vec<(String, Json)> {
    reply
        .actions
        .iter()
        .map(|a| (a.point.as_str().to_owned(), a.value.clone()))
        .collect()
}

#[test]
fn clean_vacuum_and_mop_are_three_requests() {
    let read = |said: &str| {
        let messages = serde_json::from_value(json!([{"role": "user", "content": said}])).unwrap();
        let messages: Vec<crate::Message> = messages;
        Cleaning::asked(&heard::last_said(&messages))
    };
    for (said, cleaning) in [
        ("Nettoie la maison.", Some(Cleaning::Whole)),
        (
            "Active le robot pour faire le ménage",
            Some(Cleaning::Whole),
        ),
        (
            "Envoie le robot aspirer puis laver la maison",
            Some(Cleaning::Whole),
        ),
        ("Aspire la maison", Some(Cleaning::Vacuum)),
        ("Passe l'aspirateur", Some(Cleaning::Vacuum)),
        (
            "Lance un nettoyage, aspiration seulement",
            Some(Cleaning::Vacuum),
        ),
        ("Lave la maison", Some(Cleaning::Mop)),
        ("Passe la serpillière", Some(Cleaning::Mop)),
        ("Aspire et lave la maison en même temps", None),
        ("Lance le robot", None),
        ("Le lave-linge a fini ?", None),
    ] {
        assert_eq!(read(said), cleaning, "{said}");
    }
}

#[tokio::test]
async fn the_mode_said_is_set_before_the_start() {
    for (said, mode) in [
        ("Aspire la maison", Some("vacuum")),
        ("Lave la maison", Some("mop")),
        // Already the robot's mode.
        ("Nettoie la maison", None),
        ("Lance le robot laveur", None),
    ] {
        let (hub, at) = house().await;
        let start = (at(WASHER, "clean"), json!(true));
        let (reply, _) = turn(
            &hub,
            said,
            vec![set(std::slice::from_ref(&start)), set(&[])],
        )
        .await;
        let mut wanted: Vec<_> = mode
            .map(|m| (at(WASHER, "clean_mode"), json!(m)))
            .into_iter()
            .collect();
        wanted.push(start);
        assert_eq!(given(&reply), wanted, "{said}");
    }
}

#[tokio::test]
async fn the_words_win_over_the_mode_the_model_wrote() {
    let (hub, at) = house().await;
    let wrong = (at(WASHER, "clean_mode"), json!("vacuum_then_mop"));
    let (_, _) = turn(&hub, "Lave la maison", vec![set(&[wrong]), set(&[])]).await;
    let mode = PointId::from(at(WASHER, "clean_mode").as_str());
    assert_eq!(hub.state(&mode).unwrap().value, Value::from("mop"));
}

/// « Aspirer puis laver la maison » came with two more orders, the last of
/// which stops the robot (1 Jan. 2027).
#[tokio::test]
async fn an_order_that_changes_nothing_is_left_out_beside_a_start() {
    let (hub, at) = house().await;
    let start = (at(WASHER, "clean"), json!(true));
    let orders = [
        (at(WASHER, "pause"), json!(false)),
        start.clone(),
        (at(WASHER, "dock"), json!(false)),
    ];
    let (reply, _) = turn(&hub, "Nettoie la maison", vec![set(&orders), set(&[])]).await;
    assert_eq!(given(&reply), [start]);
    // Alone, it is what was asked: the robot may have started a moment ago.
    let stop = (at(WASHER, "clean"), json!(false));
    let (reply, _) = turn(
        &hub,
        "Arrête le robot",
        vec![set(std::slice::from_ref(&stop)), set(&[])],
    )
    .await;
    assert_eq!(given(&reply), [stop]);
}

#[tokio::test]
async fn a_robot_that_only_vacuums_is_not_sent_to_mop() {
    let (hub, at) = house().await;
    let (small, washer) = (
        (at(VACUUM, "clean"), json!(true)),
        (at(WASHER, "clean"), json!(true)),
    );
    let both = [small.clone(), washer.clone()];
    let (reply, _) = turn(&hub, "Lave la maison", vec![set(&both), set(&[])]).await;
    let mop = (at(WASHER, "clean_mode"), json!("mop"));
    assert_eq!(given(&reply), [mop, washer]);
    // Alone: the model is told which one can.
    let answers = vec![set(std::slice::from_ref(&small)), set(&[])];
    let (reply, told) = turn(&hub, "Lave la maison", answers).await;
    assert!(given(&reply).is_empty());
    assert!(told.contains(WASHER), "{told}");
    // Both vacuum.
    let (reply, _) = turn(&hub, "Aspire la maison", vec![set(&both), set(&[])]).await;
    assert!(given(&reply).contains(&small));
}
