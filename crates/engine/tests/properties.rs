use std::collections::BTreeMap;
use std::time::Instant;

use proptest::prelude::*;
use serde_json::json;
use shutout_engine::{Change, Engine, Expression, Fact, FactType, Kind, Truth, Verdict};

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

fn rules() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "true",
        "false",
        "age < 18",
        "18 <= age <= 80",
        "diabetes",
        r#"ask("one")"#,
        r#"ask("two")"#,
        r#"promise("yes")"#,
        r#"judge("maybe")"#,
    ])
    .prop_map(str::to_owned)
    .prop_recursive(4, 32, 3, |inner| {
        prop_oneof![
            inner.clone().prop_map(|a| format!("not ({a})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a}) and ({b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a}) or ({b})")),
            (inner.clone(), inner).prop_map(|(a, b)| format!("count({a}, {b}) >= 1")),
        ]
    })
}

fn as_truth(value: Option<bool>) -> Truth {
    value.map_or(Truth::Unknown, Truth::from_bool)
}

proptest! {
    #[test]
    fn kleene_laws(a in proptest::option::of(any::<bool>()), b in proptest::option::of(any::<bool>())) {
        let (a, b) = (as_truth(a), as_truth(b));
        prop_assert_eq!(!(a.and(b)), (!a).or(!b));
        prop_assert_eq!(!(a.or(b)), (!a).and(!b));
        prop_assert_eq!(!(!a), a);
    }

    #[test]
    fn printing_and_answering(
        source in rules(),
        age in proptest::option::of(0u8..=100),
        diabetes in proptest::option::of(any::<bool>()),
    ) {
        let facts = schema();
        let expr = Expression::parse(&source, &facts).unwrap();
        let round = Expression::parse(&expr.to_string(), &facts).unwrap();
        prop_assert_eq!(expr.to_string(), round.to_string());
        let person = |i| match i { 0 => age.map(f64::from), 1 => diabetes.map(|b| f64::from(u8::from(b))), _ => None };
        let empty = BTreeMap::new();
        let before = expr.evaluate(person, &empty);
        prop_assert_eq!(before, round.evaluate(person, &empty));
        let fixture = fixture(&[age], &[source]);
        let door = &fixture.crowd("use", "trial").unwrap().doors[0];
        let one = expr.evaluate(|i| if i == 0 { age.map(f64::from) } else { Some(1.) }, &empty);
        prop_assert_eq!(door.n_shut, usize::from(one == Truth::False));
        prop_assert_eq!(door.n_fog, usize::from(one == Truth::Unknown));
        for name in ["one", "two"] {
            for answer in [false, true] {
                let answers = BTreeMap::from([(name.to_owned(), answer)]);
                let after = expr.evaluate(person, &answers);
                prop_assert_eq!(after, round.evaluate(person, &answers));
                if before != Truth::Unknown {
                    prop_assert_eq!(before, after);
                }
            }
        }
    }

    #[test]
    fn arbitrary_input_has_no_panics(input in any::<String>()) {
        if let Err(error) = Expression::parse(&input, &schema()) {
            prop_assert!(error.starts_with("column "));
        }
    }

    #[test]
    fn count_comparison_matches_completions(
        states in prop::collection::vec(proptest::option::of(any::<bool>()), 1..8),
        right in -2i16..20,
        operator in 0usize..5,
        reverse in any::<bool>(),
    ) {
        let right = f64::from(right) / 2.;
        let names = ["<", "<=", ">", ">=", "=="];
        let args = states.iter().enumerate().map(|(i, b)| {
            b.map_or_else(|| format!(r#"ask("{i}")"#), |v| v.to_string())
        }).collect::<Vec<_>>().join(", ");
        let count = format!("count({args})");
        let source = if reverse { format!("{right} {} {count}", names[operator]) }
            else { format!("{count} {} {right}", names[operator]) };
        let expr = Expression::parse(&source, &[]).unwrap();
        let baseline = expr.evaluate(|_| None, &BTreeMap::new());
        let mut seen = [false; 2];
        for mask in 0..(1usize << states.len()) {
            let n = states.iter().enumerate().filter(|(i, state)| state.unwrap_or(mask & (1 << i) != 0)).count() as f64;
            let (a,b) = if reverse { (right,n) } else { (n,right) };
            let result = match operator { 0 => a < b, 1 => a <= b, 2 => a > b, 3 => a >= b, _ => a == b };
            seen[usize::from(result)] = true;
        }
        prop_assert_eq!(baseline, if seen[0] && seen[1] { Truth::Unknown } else { Truth::from_bool(seen[1]) });
    }

    #[test]
    fn counts_have_monotone_floors_and_identity(
        ages in prop::collection::vec(proptest::option::of(18u8..=99), 0..55),
        threshold in 18u8..=99,
    ) {
        let engine = fixture(&ages, &["diabetes".into(), format!("age < {threshold}")]);
        let crowd = engine.crowd("use", "trial").unwrap();
        prop_assert_eq!(crowd.group.n, ages.len());
        prop_assert_eq!(crowd.shut_who.is_some(), ages.len() >= 30);
        prop_assert!(crowd.shut_who <= crowd.shut_any);
        prop_assert_eq!(crowd, engine.what_if("use", "trial", &[]).unwrap());
    }
}

fn fixture(ages: &[Option<u8>], expressions: &[String]) -> Engine {
    let rules = expressions
        .iter()
        .enumerate()
        .map(|(i, expr)| {
            let side = if i % 3 == 0 { "admit" } else { "refuse" };
            json!({"id": i.to_string(), "side": side, "expr": expr, "settled_by": "both"})
        })
        .collect::<Vec<_>>();
    let bundle = json!({
        "facts": [
            {"name":"age","type":"number","role":"body"},
            {"name":"diabetes","type":"bool","role":"illness"}
        ],
        "uses": [{"id":"use","for_expr":"true","target_facts":["diabetes"],"trials":["trial"]}],
        "trials": {"trial":{"rules":rules}}
    });
    let people = json!({"n": ages.len(), "weight": vec![1; ages.len()], "facts": {
        "age": ages, "diabetes": (0..ages.len()).map(|i| i % 2 == 0).collect::<Vec<_>>()
    }});
    Engine::new(&bundle.to_string(), &people.to_string()).unwrap()
}

#[test]
fn parser_depth_types_and_chains() {
    let facts = schema();
    for bad in [
        "age",
        "age and true",
        "not age",
        "age < diabetes",
        "diabetes >= 0",
        "count(age) == 1",
        "count() == 0",
        "ask(\"\\x\")",
        "age < 1e999",
    ] {
        assert!(
            Expression::parse(bad, &facts)
                .unwrap_err()
                .starts_with("column "),
            "{bad}"
        );
    }
    let nested = |n| format!("{}true{}", "(".repeat(n), ")".repeat(n));
    assert!(Expression::parse(&nested(64), &facts).is_ok());
    assert!(Expression::parse(&nested(65), &facts).is_err());
    let chain = Expression::parse("18 <= age < 80", &facts).unwrap();
    for (age, truth) in [(17., Truth::False), (18., Truth::True), (80., Truth::False)] {
        assert_eq!(chain.evaluate(|_| Some(age), &BTreeMap::new()), truth);
    }
    let equality = Expression::parse("diabetes == true", &facts).unwrap();
    assert_eq!(
        equality.evaluate(|_| Some(1.), &BTreeMap::new()),
        Truth::True
    );
}

#[test]
fn doors_limits_and_everywhere() {
    let ages = vec![Some(40); 30];
    let engine = fixture(
        &ages,
        &[
            "diabetes".into(),
            "age < 50".into(),
            r#"ask("Known?") and promise("Yes")"#.into(),
        ],
    );
    assert_eq!(
        engine.kinds("use", "trial").unwrap(),
        [Kind::Stage, Kind::Who, Kind::Who]
    );
    let crowd = engine.crowd("use", "trial").unwrap();
    assert_eq!(crowd.shut_who, Some(1.));
    assert_eq!(crowd.shut_any, Some(1.));
    assert_eq!(crowd.doors[0].n_first, 15);
    assert_eq!(crowd.doors[1].n_first, 15);
    assert_eq!(crowd.doors[2].n_fog, 30);
    let limit = &engine.limits("trial").unwrap()[0];
    let changed = engine
        .what_if(
            "use",
            "trial",
            &[Change::Limit {
                rule_id: limit.rule_id.clone(),
                slot: limit.slot,
                value: 30.,
            }],
        )
        .unwrap();
    assert_eq!(changed.shut_who, Some(0.));
    assert_eq!(changed.shut_any, Some(0.5));
    let me = engine
        .me("trial", &BTreeMap::new(), &BTreeMap::new())
        .unwrap();
    assert_eq!(me[2].verdict, Verdict::Fog);
    assert_eq!(me[2].asks, ["Known?"]);
    assert_eq!(me[2].promises, ["Yes"]);
    let split = engine.everywhere("use", Some("age")).unwrap();
    assert_eq!(split.shut_everywhere_who, crowd.shut_who);
    assert_eq!(split.bands[0].counts.group.n, 30);
    assert_eq!(split.bands[1].counts.shut_everywhere_any, None);
}

#[test]
fn crowd_timing_9000_people_40_doors() {
    let ages = (0..9000)
        .map(|i| (i % 13 != 0).then_some((i % 75 + 18) as u8))
        .collect::<Vec<_>>();
    let expressions = (0..40)
        .map(|i| match i % 5 {
            0 => format!("age >= {}", 35 + i),
            1 => format!("18 <= age <= {}", 55 + i),
            2 => r#"diabetes and ask("Do you take a study drug?")"#.into(),
            3 => "age < 60 or diabetes".into(),
            _ => "count(diabetes, age < 40, not diabetes) >= 2".into(),
        })
        .collect::<Vec<_>>();
    let engine = fixture(&ages, &expressions);
    let mut times = Vec::new();
    for _ in 0..31 {
        let start = Instant::now();
        let counts = engine.crowd("use", "trial").unwrap();
        times.push(start.elapsed());
        assert_eq!(counts.group.n, 9_000);
        assert_eq!(counts.doors.len(), 40);
    }
    times.sort_unstable();
    println!(
        "crowd 9,000 people / 40 rules, median of 31: {:.3} ms",
        times[15].as_secs_f64() * 1_000.
    );
}
