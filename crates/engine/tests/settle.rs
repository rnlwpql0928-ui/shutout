use shutout_engine::{kind_of, Expression, Fact, FactType, Kind, Side};

fn schema() -> Vec<Fact> {
    vec![
        Fact {
            name: "age".into(),
            kind: FactType::Number,
            role: "body".into(),
        },
        Fact {
            name: "bmi".into(),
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

fn parsed(source: &str, facts: &[Fact]) -> Expression {
    Expression::parse(source, facts).expect("expression")
}

#[test]
fn ask_atoms_are_counted_one_for_one() {
    let facts = schema();
    for (source, count) in [
        ("age >= 18", 0),
        (r#"ask("a")"#, 1),
        (r#"ask("a") or ask("b")"#, 2),
        (r#"ask("a") or ask("b") or ask("c")"#, 3),
        (r#"ask("a") and not ask("b")"#, 2),
        (r#"judge("x") and promise("y") and vague("z")"#, 0),
        (r#"age >= 18 and (ask("a") or judge("x"))"#, 1),
    ] {
        assert_eq!(parsed(source, &facts).ask_atoms(), count, "{source}");
    }
}

#[test]
fn a_door_kind_follows_the_target_facts_and_the_side() {
    let facts = schema();
    let kind = |side: Side, source: &str, targets: &[&str]| {
        let targets = targets
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        kind_of(side, &parsed(source, &facts), &facts, &targets)
    };
    // A target fact of the drug use makes a stage door, whichever side.
    assert_eq!(kind(Side::Refuse, "bmi < 27", &["bmi"]), Kind::Stage);
    assert_eq!(kind(Side::Admit, "bmi >= 30", &["bmi"]), Kind::Stage);
    assert_eq!(kind(Side::Refuse, "bmi < 27", &[]), Kind::Who);
    // An admit rule that demands an illness or a drug is a stage door; under
    // `not` it is a who door, and a refusal is always who.
    assert_eq!(kind(Side::Admit, "diabetes", &[]), Kind::Stage);
    assert_eq!(kind(Side::Admit, r#"takes("metformin")"#, &[]), Kind::Stage);
    assert_eq!(kind(Side::Admit, "not diabetes", &[]), Kind::Who);
    assert_eq!(kind(Side::Refuse, "diabetes", &[]), Kind::Who);
    assert_eq!(
        kind(Side::Refuse, r#"not takes("metformin")"#, &[]),
        Kind::Who
    );
}
