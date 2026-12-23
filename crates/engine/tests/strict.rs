//! The strict floor, and doors taken off their hinges.

use serde_json::{json, Value};
use shutout_engine::{Change, Engine};

/// Forty people aged 30 to 69, all with the same readings except their age.
fn engine(rules: Value) -> Engine {
    let bundle = json!({
        "facts": [
            {"name": "age", "type": "number", "role": "body"},
            {"name": "systolic_bp", "type": "number", "role": "lab"},
            {"name": "on_statin", "type": "bool", "role": "drug"},
            {"name": "diabetes", "type": "bool", "role": "illness"},
        ],
        "uses": [{"id": "use", "for_expr": "true", "target_facts": [], "trials": ["trial"]}],
        "trials": {"trial": {"rules": rules}},
    });
    let people = json!({
        "n": 40,
        "weight": vec![1; 40],
        "facts": {
            "age": (30..70).collect::<Vec<_>>(),
            "systolic_bp": vec![150; 40],
            "on_statin": vec![true; 40],
            "diabetes": (0..40).map(|i| i < 20).collect::<Vec<_>>(),
        },
    });
    Engine::new(&bundle.to_string(), &people.to_string()).expect("engine")
}

fn refuse(id: &str, expr: &str) -> Value {
    json!({"id": id, "side": "refuse", "expr": expr, "settled_by": "both"})
}

fn floors(expr: &str) -> (Option<f64>, Option<f64>) {
    let counts = engine(json!([refuse("r", expr)]))
        .everywhere("use", None)
        .expect("counts");
    (counts.shut_everywhere_who, counts.shut_everywhere_strict)
}

#[test]
fn the_strict_floor_keeps_age_and_diagnoses() {
    assert_eq!(floors("age < 40"), (Some(0.25), Some(0.25)));
    assert_eq!(floors("diabetes"), (Some(0.5), Some(0.5)));
}

#[test]
fn the_strict_floor_drops_medicines_and_one_day_of_blood_pressure() {
    assert_eq!(floors("on_statin"), (Some(1.), Some(0.)));
    assert_eq!(floors("systolic_bp > 140"), (Some(1.), Some(0.)));
}

#[test]
fn one_mention_drops_the_whole_rule() {
    assert_eq!(floors("diabetes or on_statin"), (Some(1.), Some(0.)));
}

#[test]
fn an_opened_door_lets_its_people_through_and_no_one_elses() {
    let engine = engine(json!([
        refuse("old", "age >= 60"),
        refuse("sugar", "diabetes")
    ]));
    let shut = |changes: &[Change]| {
        engine
            .what_if("use", "trial", changes)
            .expect("counts")
            .shut_who
    };
    let open = |id: &str, off| Change::Door {
        rule_id: id.into(),
        off,
    };
    assert_eq!(shut(&[]), Some(0.75));
    assert_eq!(shut(&[open("sugar", true)]), Some(0.25));
    assert_eq!(shut(&[open("sugar", false)]), Some(0.75));
    assert_eq!(shut(&[open("sugar", true), open("old", true)]), Some(0.));
    assert!(engine
        .what_if("use", "trial", &[open("nobody", true)])
        .is_err());
}

#[test]
fn both_kinds_of_change_are_read_from_the_page() {
    let changes: Vec<Change> = serde_json::from_value(json!([
        {"rule_id": "a", "slot": 0, "value": 30},
        {"rule_id": "b", "off": true},
    ]))
    .expect("changes");
    assert!(matches!(changes[0], Change::Limit { slot: 0, .. }));
    assert!(matches!(changes[1], Change::Door { off: true, .. }));
    assert!(serde_json::from_value::<Change>(json!({"rule_id": "a", "slot": 0})).is_err());
}
