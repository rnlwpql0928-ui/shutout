use std::collections::BTreeMap;

use serde_json::json;
use shutout_engine::{
    medicine_matches, Engine, Expression, Fact, FactType, Kind, People, Truth, Verdict,
};

fn schema() -> Vec<Fact> {
    vec![
        Fact {
            name: "age".into(),
            kind: FactType::Number,
            role: "body".into(),
        },
        Fact {
            name: "diabetes".into(),
            kind: FactType::Bool,
            role: "illness".into(),
        },
    ]
}

#[test]
fn parser_round_trip() {
    let facts = schema();
    for source in [
        r#"takes("metformin")"#,
        r#"takes("insulin glargine", "insulin lispro")"#,
        r#"not takes("warfarin") and age >= 18"#,
        r#"takes("metoprolol succinate") or diabetes"#,
    ] {
        let expr = Expression::parse(source, &facts).unwrap();
        let printed = expr.to_string();
        let round = Expression::parse(&printed, &facts).unwrap();
        assert_eq!(printed, round.to_string());
    }
    let exact =
        Expression::parse(r#"takes("insulin glargine", "insulin lispro")"#, &facts).unwrap();
    assert_eq!(
        exact.to_string(),
        r#"takes("insulin glargine", "insulin lispro")"#
    );
    let sentence = Expression::parse(r#"not takes("warfarin") and age >= 18"#, &facts).unwrap();
    assert_eq!(
        sentence.to_string(),
        r#"not takes("warfarin") and age >= 18"#
    );
    let lower = Expression::parse(r#"takes("METFORMIN", "Insulin Glargine")"#, &facts).unwrap();
    assert_eq!(
        lower.to_string(),
        r#"takes("metformin", "insulin glargine")"#
    );
    assert_eq!(lower.taken_names(), ["metformin", "insulin glargine"]);
    for bad in [r#"takes()"#, r#"takes("")"#, r#"takes(metformin)"#] {
        assert!(
            Expression::parse(bad, &facts)
                .unwrap_err()
                .starts_with("column "),
            "{bad}"
        );
    }
}

#[test]
fn matching_table() {
    let cases = [
        ("metformin", "glipizide; metformin", true),
        ("glipizide", "glipizide; metformin", true),
        ("lithium", "lithium carbonate", true),
        ("lithium carbonate", "lithium carbonate", true),
        ("metoprolol", "metoprolol succinate", true),
        ("metformin", "metformin hydrochloride", true),
        ("warfarin", "warfarin sodium", true),
        ("insulin glargine", "insulin glargine", true),
        ("insulin lispro", "insulin glargine", false),
        ("insulin", "insulin glargine", false),
        ("pril", "lisinopril", false),
        ("tidine", "famotidine", false),
        ("Metformin", "GLIPIZIDE; METFORMIN", true),
        ("", "metformin", false),
    ];
    for (name, medicine, expected) in cases {
        assert_eq!(
            medicine_matches(name, medicine),
            expected,
            "{name} against {medicine}"
        );
    }
    assert!(!medicine_matches("tirzepatide", "semaglutide"));
}

fn people() -> String {
    json!({
        "n": 5,
        "weight": [1, 1, 1, 1, 1],
        "drugs": [
            "glipizide; metformin",
            "lithium carbonate",
            "metoprolol succinate",
            "warfarin sodium"
        ],
        "takes": [[0], null, [0, 2], [1], [3]],
        "facts": {"age": [30, 40, 50, 60, 70], "diabetes": [true, false, true, false, false]}
    })
    .to_string()
}

fn bundle(expressions: &[&str]) -> String {
    let rules = expressions
        .iter()
        .enumerate()
        .map(|(i, expr)| {
            json!({"id": i.to_string(), "side": "admit", "expr": expr, "settled_by": "both"})
        })
        .collect::<Vec<_>>();
    json!({
        "facts": [
            {"name":"age","type":"number","role":"body"},
            {"name":"diabetes","type":"bool","role":"illness"}
        ],
        "uses": [{"id":"use","for_expr":"true","target_facts":[],"trials":["trial"]}],
        "trials": {"trial":{"rules":rules}}
    })
    .to_string()
}

fn truths(list: &[&str], rule: usize) -> Vec<Truth> {
    let facts = schema();
    let people = People::parse(&people(), &facts).unwrap();
    let expr = Expression::parse(list[rule], &facts).unwrap();
    (0..people.len())
        .map(|row| people.truth(&expr, row))
        .collect()
}

#[test]
fn crowd_takes_with_a_null_medicine_list() {
    let list = [
        r#"takes("metformin")"#,
        r#"takes("lithium", "warfarin")"#,
        r#"takes("tirzepatide")"#,
    ];
    // metformin: people 0 and 2; person 1 gave no usable answer.
    assert_eq!(
        truths(&list, 0),
        [
            Truth::True,
            Truth::Unknown,
            Truth::True,
            Truth::False,
            Truth::False
        ]
    );
    // lithium or warfarin: people 3 and 4.
    assert_eq!(
        truths(&list, 1),
        [
            Truth::False,
            Truth::Unknown,
            Truth::False,
            Truth::True,
            Truth::True
        ]
    );
    // a name nobody takes is false for everyone with a known list.
    assert_eq!(
        truths(&list, 2),
        [
            Truth::False,
            Truth::Unknown,
            Truth::False,
            Truth::False,
            Truth::False
        ]
    );
    let engine = Engine::new(&bundle(&list), &people()).unwrap();
    let counts = engine.crowd("use", "trial").unwrap();
    // admit doors: shut where false, fog where unknown, open where true.
    assert_eq!(counts.doors[0].n_shut, 2);
    assert_eq!(counts.doors[0].n_fog, 1);
    assert_eq!(counts.doors[2].n_shut, 4);
    assert_eq!(counts.doors[2].n_fog, 1);
}

#[test]
fn visitor_answers_medicines_and_the_open_question() {
    let list = [r#"takes("metformin", "insulin glargine")"#];
    let engine = Engine::new(&bundle(&list), &people()).unwrap();
    let question = "Do you take any of these: metformin, insulin glargine?";
    // Nothing told: unknown, and the open question is the medicine question.
    let none = engine
        .me("trial", &BTreeMap::new(), &BTreeMap::new())
        .unwrap();
    assert_eq!(none[0].verdict, Verdict::Fog);
    assert_eq!(none[0].asks, [question]);
    // Answered: the answer wins over any medicine list.
    let answered = engine
        .me(
            "trial",
            &BTreeMap::new(),
            &BTreeMap::from([(question.to_owned(), true)]),
        )
        .unwrap();
    assert_eq!(answered[0].verdict, Verdict::Open);
    assert!(answered[0].asks.is_empty());
    let refused = engine
        .me(
            "trial",
            &BTreeMap::new(),
            &BTreeMap::from([(question.to_owned(), false)]),
        )
        .unwrap();
    assert_eq!(refused[0].verdict, Verdict::Shut);
    // From facts.medicines, matched with the same rule.
    let listed = engine
        .me(
            "trial",
            &BTreeMap::from([(
                "medicines".to_owned(),
                json!(["insulin glargine", "Atorvastatin"]),
            )]),
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(listed[0].verdict, Verdict::Open);
    assert!(listed[0].asks.is_empty());
    let other = engine
        .me(
            "trial",
            &BTreeMap::from([("medicines".to_owned(), json!(["lisinopril"]))]),
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(other[0].verdict, Verdict::Shut);
    assert!(other[0].asks.is_empty());
}

#[test]
fn takes_atom_is_a_drug_fact_for_the_door_kind() {
    let list = [
        r#"takes("metformin")"#,
        r#"not takes("metformin")"#,
        r#"age >= 18"#,
    ];
    let rules = list
        .iter()
        .enumerate()
        .map(|(i, expr)| {
            let side = if i == 2 { "refuse" } else { "admit" };
            json!({"id": i.to_string(), "side": side, "expr": expr, "settled_by": "both"})
        })
        .collect::<Vec<_>>();
    let bundle = json!({
        "facts": [
            {"name":"age","type":"number","role":"body"},
            {"name":"diabetes","type":"bool","role":"illness"}
        ],
        "uses": [{"id":"use","for_expr":"true","target_facts":[],"trials":["trial"]}],
        "trials": {"trial":{"rules":rules}}
    })
    .to_string();
    let engine = Engine::new(&bundle, &people()).unwrap();
    // An admit rule that demands a drug is a stage door; under `not` it is who.
    assert_eq!(
        engine.kinds("use", "trial").unwrap(),
        [Kind::Stage, Kind::Who, Kind::Who]
    );
}

fn unnamed_people() -> String {
    // Person 0 takes one unnamed medicine (a survey code), person 1 an unnamed
    // medicine plus metformin, person 2 only metformin, person 3 nothing.
    json!({
        "n": 4,
        "weight": [1, 1, 1, 1],
        "drugs": ["?", "metformin"],
        "takes": [[0], [0, 1], [1], []],
        "facts": {"age": [30, 40, 50, 60], "diabetes": [true, false, true, false]}
    })
    .to_string()
}

#[test]
fn an_unnamed_medicine_makes_an_unmatched_takes_unknown() {
    let facts = schema();
    let source = unnamed_people();
    let people = People::parse(&source, &facts).unwrap();
    let taken = |expr: &str| -> Vec<Truth> {
        let expr = Expression::parse(expr, &facts).unwrap();
        (0..people.len())
            .map(|row| people.truth(&expr, row))
            .collect()
    };
    // Only a code: nothing named matches, so unknown rather than false.
    assert_eq!(
        taken(r#"takes("metformin")"#),
        [Truth::Unknown, Truth::True, Truth::True, Truth::False]
    );
    // A code plus a non-matching name: still unknown.
    assert_eq!(
        taken(r#"takes("warfarin")"#),
        [Truth::Unknown, Truth::Unknown, Truth::False, Truth::False]
    );
    // No code at all: plain false.
    assert_eq!(
        taken(r#"not takes("warfarin")"#),
        [Truth::Unknown, Truth::Unknown, Truth::True, Truth::True]
    );
    // The database name for an unnamed medicine never matches a real drug.
    assert!(!medicine_matches("?", "metformin"));
    assert!(!medicine_matches("metformin", "?"));
    // A door whose question is metformin stays open for the person who takes
    // it, and foggy for the person who takes only an unnamed medicine.
    let list = [r#"takes("metformin")"#];
    let engine = Engine::new(&bundle(&list), &source).unwrap();
    let counts = engine.crowd("use", "trial").unwrap();
    // Two open, one fog (only an unnamed medicine), one shut.
    assert_eq!(counts.doors[0].n_fog, 1);
    assert_eq!(counts.doors[0].n_shut, 1);
    assert_eq!(counts.doors[0].n_first, 1);
}
