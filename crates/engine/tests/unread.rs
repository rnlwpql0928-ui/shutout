use serde_json::{json, Value};
use shutout_engine::{Engine, Kind, Verdict};

fn facts() -> Value {
    json!([
        {"name": "age", "type": "number", "role": "body"},
        {"name": "diabetes", "type": "bool", "role": "illness"}
    ])
}

fn people(ages: &[u8]) -> String {
    json!({
        "n": ages.len(),
        "weight": vec![1; ages.len()],
        "facts": {"age": ages, "diabetes": vec![false; ages.len()]}
    })
    .to_string()
}

fn engine(trials: Value, uses: Value, ages: &[u8]) -> Engine {
    let bundle = json!({"facts": facts(), "uses": uses, "trials": trials});
    Engine::new(&bundle.to_string(), &people(ages)).unwrap()
}

fn rule(id: &str, side: &str, expr: &str, settled_by: &str) -> Value {
    json!({"id": id, "side": side, "expr": expr, "settled_by": settled_by})
}

fn read_trial() -> Value {
    json!({"rules": [rule("read-01", "refuse", "age < 40", "both")]})
}

fn unread_trial() -> Value {
    json!({"status": "unread", "reason": "no readable protocol text", "rules": []})
}

#[test]
fn an_unread_trial_is_listed_but_has_no_doors_and_is_left_out_of_everywhere() {
    let ages: Vec<u8> = (0..40).map(|i| 30 + i).collect();
    let engine = engine(
        json!({"readone": read_trial(), "unreadone": unread_trial()}),
        json!([{"id": "use", "for_expr": "true", "target_facts": [],
                "trials": ["readone", "unreadone"]}]),
        &ages,
    );
    // The unread trial is listed, but it is not a trial of the engine: it has
    // no doors and no counts, and asking for them is an error, not a stop.
    assert!(engine.crowd("use", "unreadone").is_err());
    assert!(engine.kinds("use", "unreadone").is_err());
    assert_eq!(engine.read_trials("use").unwrap(), ["readone"]);
    assert_eq!(engine.unread_trials("use").unwrap(), ["unreadone"]);
    assert_eq!(
        engine.kinds("use", "readone").unwrap(),
        [Kind::Who],
        "the read trial still has its doors"
    );
    // Reads a group of 40 people aged 30 to 69: `age < 40` shuts 10 of them.
    let crowd = engine.crowd("use", "readone").unwrap();
    assert_eq!(crowd.group.n, 40);
    assert_eq!(crowd.doors[0].n_shut, 10);
    // The everywhere shares are over the read trials only, so they are the
    // read trial's own shares, and the group is still the whole label group.
    let everywhere = engine.everywhere("use", None).unwrap();
    assert_eq!(everywhere.group.n, 40);
    assert_eq!(everywhere.shut_everywhere_who, crowd.shut_who);
    assert_eq!(everywhere.shut_everywhere_any, crowd.shut_any);
    assert_eq!(everywhere.shut_everywhere_who, Some(0.25));
    let anywhere = engine.anywhere("use").unwrap();
    assert_eq!(anywhere.shut_who, Some(0.25));
    assert_eq!(anywhere.shut_any, Some(0.25));
}

#[test]
fn a_use_with_no_read_trial_has_null_shares_and_keeps_its_count() {
    let ages: Vec<u8> = (0..40).map(|i| 30 + i).collect();
    let engine = engine(
        json!({"unreadone": unread_trial()}),
        json!([{"id": "use", "for_expr": "true", "target_facts": [],
                "trials": ["unreadone"]}]),
        &ages,
    );
    assert_eq!(engine.read_trials("use").unwrap().len(), 0);
    assert_eq!(engine.unread_trials("use").unwrap(), ["unreadone"]);
    let everywhere = engine.everywhere("use", None).unwrap();
    assert_eq!(everywhere.group.n, 40, "the people in the label group stay");
    assert_eq!(everywhere.shut_everywhere_who, None);
    assert_eq!(everywhere.shut_everywhere_any, None);
    let anywhere = engine.anywhere("use").unwrap();
    assert_eq!(anywhere.shut_who, None);
    assert_eq!(anywhere.shut_any, None);
    // A split gives the same null share in every band.
    let split = engine.everywhere("use", Some("age")).unwrap();
    assert!(split.bands.iter().all(|band| {
        band.counts.shut_everywhere_who.is_none() && band.counts.shut_everywhere_any.is_none()
    }));
}

#[test]
fn a_rule_settled_open_is_a_fog_door_and_never_shuts() {
    let ages: Vec<u8> = (0..40).map(|i| 30 + i).collect();
    // `true` on a refuse side would shut every person if the rule were settled.
    let engine = engine(
        json!({"trial": {"rules": [rule("t-01", "refuse", "true", "open")]}}),
        json!([{"id": "use", "for_expr": "true", "target_facts": [],
                "trials": ["trial"]}]),
        &ages,
    );
    let crowd = engine.crowd("use", "trial").unwrap();
    assert_eq!(crowd.doors[0].n_shut, 0);
    assert_eq!(crowd.doors[0].n_fog, 40);
    assert_eq!(crowd.doors[0].fog_alone, Some(1.));
    assert_eq!(crowd.shut_who, Some(0.));
    assert_eq!(crowd.shut_any, Some(0.));
    let everywhere = engine.everywhere("use", None).unwrap();
    assert_eq!(everywhere.shut_everywhere_who, Some(0.));
    assert_eq!(everywhere.shut_everywhere_any, Some(0.));
    // For one visitor too: an open rule is fog, whatever the facts say.
    let mut given = std::collections::BTreeMap::new();
    given.insert("age".to_owned(), json!(50));
    let me = engine
        .me("trial", &given, &std::collections::BTreeMap::new())
        .unwrap();
    assert_eq!(me[0].verdict, Verdict::Fog);
}

#[test]
fn no_share_from_fewer_than_30_unweighted_people() {
    let one_door = |n: usize, ages: &[u8]| {
        engine(
            json!({"trial": {"rules": [rule("t-01", "refuse", "true", "both")]}}),
            json!([{"id": "use", "for_expr": "true", "target_facts": [],
                    "trials": ["trial"]}]),
            &ages[..n],
        )
    };
    let ages: Vec<u8> = (0..40).map(|i| 30 + i).collect();
    // 29 people, every one of them shut: the counts are printed, the share is not.
    let few = one_door(29, &ages);
    let crowd = few.crowd("use", "trial").unwrap();
    assert_eq!(crowd.group.n, 29);
    assert_eq!(crowd.doors[0].n_shut, 29);
    assert_eq!(crowd.shut_who, None);
    assert_eq!(crowd.shut_any, None);
    assert_eq!(crowd.doors[0].shut_alone, None);
    assert_eq!(
        few.everywhere("use", None).unwrap().shut_everywhere_who,
        None
    );
    assert_eq!(few.anywhere("use").unwrap().shut_who, None);
    // One more person and the same shares are printed.
    let enough = one_door(30, &ages);
    let crowd = enough.crowd("use", "trial").unwrap();
    assert_eq!(crowd.shut_who, Some(1.));
    assert_eq!(crowd.shut_any, Some(1.));
    assert_eq!(
        enough.everywhere("use", None).unwrap().shut_everywhere_who,
        Some(1.)
    );
}
