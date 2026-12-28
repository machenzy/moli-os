use super::*;

fn fixture(text: &str) -> Json {
    serde_json::from_str::<Json>(text).unwrap()["data"].take()
}

fn listed() -> Robot {
    let data = fixture(include_str!(
        "../../../integrations/dreame/fixtures/device-list.json"
    ));
    let robots = robots(&data);
    assert_eq!(robots.len(), 1, "a floor washer is not a robot");
    robots[0].clone()
}

fn drying() -> Status {
    let data = fixture(include_str!(
        "../../../integrations/dreame/fixtures/drying.json"
    ));
    let mut status = Status::default();
    status.update(given(&data["result"]));
    status
}

fn with(mut status: Status, values: &[(Property, i64)]) -> Status {
    status.update(values.iter().map(|(p, v)| (*p, json!(v))).collect());
    status
}

fn value(status: &Status, key: &str) -> Option<Value> {
    status
        .points("r2469a")
        .into_iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

fn text(word: &str) -> Value {
    Value::from(word)
}

#[test]
fn the_robot_of_the_account_is_found() {
    let robot = listed();
    assert_eq!(robot.id, "-100000001");
    assert_eq!(robot.model, "r2469a");
    assert_eq!(robot.name.as_deref(), Some("Robot"));
}

#[test]
fn a_robot_drying_its_mop_is_well_and_not_cleaning() {
    let s = drying();
    for (key, expected) in [
        ("state", text("drying_mop")),
        ("clean", Value::Bool(false)),
        ("fault", Value::Bool(false)),
        ("detail", text("")),
        ("battery", Value::Int(100)),
        ("clean_time", Value::Int(74 * 60)),
        ("clean_area", Value::Int(52)),
        ("fan_speed", text("strong")),
        ("clean_mode", text("vacuum_then_mop")),
    ] {
        assert_eq!(value(&s, key), Some(expected), "{key}");
    }
    // Not answered: no value, and no point.
    assert_eq!(value(&s, "detergent"), None);
    let device = device(&InstanceId::from("dreame"), &listed(), &s);
    assert!(!device.points.iter().any(|p| &*p.key == "detergent"));
}

#[test]
fn a_cleaning_goes_on_while_the_mop_is_washed() {
    let washing = |task| with(drying(), &[(STATE, 9), (TASK, task)]);
    assert!(washing(1).in_session());
    assert!(!washing(0).in_session(), "the last wash, once done");
    let paused = with(drying(), &[(STATE, 3), (TASK, 6)]);
    assert_eq!(value(&paused, "pause"), Some(Value::Bool(true)));
    assert_eq!(value(&paused, "clean"), Some(Value::Bool(true)));
    let back = with(drying(), &[(STATE, 5), (TASK, 0)]);
    assert_eq!(value(&back, "dock"), Some(Value::Bool(true)));
    assert_eq!(value(&back, "clean"), Some(Value::Bool(false)));
}

#[test]
fn problems_are_told_and_unknown_codes_keep_their_number() {
    let s = with(drying(), &[(ERROR, 107)]);
    assert_eq!(value(&s, "fault"), Some(Value::Bool(true)));
    for code in [1, 11, 80, 105, 107, 117, 121] {
        assert!(!problem(code).contains("pilotes."), "{code}");
    }
    assert!(problem(777).contains("777"));
}

#[test]
fn modes_keep_the_other_settings_and_swap_as_the_robot_does() {
    let robot = listed();
    let sent = |status: &Status, mode: &str| {
        orders(&robot, status, "clean_mode", &text(mode))
            .unwrap()
            .iter()
            .map(|o| o.params[0]["value"].clone())
            .collect::<Vec<_>>()
    };
    let s = drying();
    for (mode, raw) in [
        ("vacuum_then_mop", 5123),
        ("vacuum", 5122),
        ("mop", 5121),
        ("vacuum_and_mop", 5120),
    ] {
        assert_eq!(sent(&s, mode), [json!(raw)], "{mode}");
        let s = with(s.clone(), &[(MODE, raw)]);
        assert_eq!(value(&s, "clean_mode"), Some(text(mode)));
    }
    // CleanGenius chooses alone: turned off before a mode is set.
    let mut genius = s.clone();
    genius.update([(SETTINGS, json!(r#"[{"k":"SmartHost","v":1}]"#))].into());
    assert_eq!(value(&genius, "clean_mode"), Some(Value::Null));
    assert_eq!(
        sent(&genius, "mop"),
        [json!(r#"{"k":"SmartHost","v":0}"#), json!(5121)]
    );
    // Never written blind, nor to a model whose numbers are not known.
    assert_eq!(
        orders(&robot, &Status::default(), "clean_mode", &text("mop")),
        Err(Refusal::NotRead)
    );
    let other = Robot {
        model: "p2009".into(),
        ..robot
    };
    assert_eq!(
        orders(&other, &s, "clean_mode", &text("mop")),
        Err(Refusal::Unknown)
    );
}

#[test]
fn orders_are_the_robots_actions() {
    let robot = listed();
    let s = drying();
    let on = Value::Bool(true);
    let off = Value::Bool(false);
    for (key, value, siid, aiid) in [
        ("clean", &on, 2, 1),
        ("clean", &off, 4, 2),
        ("pause", &on, 2, 2),
        ("pause", &off, 2, 1),
        ("dock", &on, 3, 1),
        ("locate", &on, 7, 1),
        ("empty_bin", &on, 15, 1),
    ] {
        let sent = orders(&robot, &s, key, value).unwrap();
        assert_eq!(sent, [action(&robot.id, siid, aiid)], "{key} {value:?}");
    }
    let cleaning = with(s.clone(), &[(STATE, 12), (TASK, 1)]);
    assert_eq!(
        orders(&robot, &cleaning, "empty_bin", &on),
        Err(Refusal::Busy)
    );
    assert_eq!(orders(&robot, &s, "empty_bin", &off), Err(Refusal::Unknown));
    let suction = orders(&robot, &s, "fan_speed", &text("max")).unwrap();
    assert_eq!(suction, [write(&robot.id, SUCTION, &json!(3))]);
}

#[test]
fn an_order_the_robot_refuses_is_not_a_success() {
    assert_eq!(taken(&json!({"code": 0, "out": []})), Ok(()));
    assert_eq!(taken(&json!([{"code": 0}, {"code": -4005}])), Err(-4005));
    assert_eq!(taken(&json!({"code": -9999})), Err(-9999));
}
