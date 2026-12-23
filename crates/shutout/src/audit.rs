//! Test 2, open to anyone: which doors are big enough to check by reading, and
//! how far a second reading of each one is from ours.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use shutout_engine::{Engine, Side};

use crate::read_json;

/// A door is big when it alone sends home more than this share of a group.
const BIG: f64 = 0.01;
/// Two readings of a door are the same when they part over no more than this.
const SAME: f64 = 0.005;

#[derive(Deserialize)]
struct Blind {
    rule_id: String,
    side: Side,
    expr: String,
}

#[derive(Serialize)]
struct Row {
    rule_id: String,
    verdict: &'static str,
    /// Percent of the group sent home by our rule only, in the use where the
    /// two readings part the most.
    ours_only: f64,
    blind_only: f64,
    our_expr: String,
    blind_expr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<String>,
}

fn load(root: &Path) -> Result<(Value, Engine)> {
    let path = root.join("web/public/bundle.json");
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let people = fs::read_to_string(root.join("web/public/people.json"))
        .context("reading web/public/people.json")?;
    let engine = Engine::new(&text, &people).map_err(anyhow::Error::msg)?;
    Ok((serde_json::from_str(&text)?, engine))
}

/// Every (use, trial) pair of the bundle, in its order.
fn pairs(bundle: &Value) -> impl Iterator<Item = (&str, &str)> {
    let uses = bundle["uses"].as_array().into_iter().flatten();
    uses.flat_map(|entry| {
        let id = entry["id"].as_str().unwrap_or_default();
        let trials = entry["trials"].as_array().into_iter().flatten();
        trials.filter_map(Value::as_str).map(move |nct| (id, nct))
    })
}

fn percent(share: f64) -> f64 {
    (share * 1e4).round() / 1e2
}

fn big_doors(bundle: &Value, engine: &Engine) -> Result<Vec<Value>> {
    let mut doors = std::collections::BTreeMap::<String, Value>::new();
    for (use_id, nct) in pairs(bundle) {
        let Ok(crowd) = engine.crowd(use_id, nct) else {
            continue; // an unread trial has no doors
        };
        let rules = bundle["trials"][nct]["rules"]
            .as_array()
            .with_context(|| format!("{nct}: no rules in the bundle"))?;
        for (door, rule) in crowd.doors.iter().zip(rules) {
            let Some(share) = door.shut_alone.filter(|share| *share > BIG) else {
                continue;
            };
            let entry = doors.entry(door.rule_id.clone()).or_insert_with(|| {
                json!({"rule_id": door.rule_id, "nct": nct, "kind": rule["kind"], "side": rule["side"],
                       "quotes": rule["quotes"], "largest_share": 0., "uses": []})
            });
            if entry["largest_share"].as_f64() < Some(percent(share)) {
                entry["largest_share"] = json!(percent(share));
            }
            if let Some(uses) = entry["uses"].as_array_mut() {
                uses.push(json!(use_id));
            }
        }
    }
    Ok(doors.into_values().collect())
}

pub fn list(root: &Path) -> Result<()> {
    let (bundle, engine) = load(root)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&big_doors(&bundle, &engine)?)?
    );
    Ok(())
}

fn compare(bundle: &Value, engine: &Engine, blind: Blind) -> Row {
    let nct = &blind
        .rule_id
        .split('-')
        .next()
        .unwrap_or_default()
        .to_owned();
    let ours = bundle["trials"][nct]["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|rule| rule["id"] == blind.rule_id.as_str());
    let mut row = Row {
        verdict: "same",
        ours_only: 0.,
        blind_only: 0.,
        our_expr: ours
            .and_then(|rule| rule["expr"].as_str())
            .unwrap_or_default()
            .into(),
        blind_expr: blind.expr.clone(),
        why: None,
        rule_id: blind.rule_id,
    };
    for (use_id, _) in pairs(bundle).filter(|(_, trial)| trial == nct) {
        match engine.disagreement(use_id, nct, &row.rule_id, blind.side, &blind.expr) {
            Ok((ours, theirs)) => {
                if ours.max(theirs) > row.ours_only.max(row.blind_only) {
                    (row.ours_only, row.blind_only) = (ours, theirs);
                }
            }
            Err(why) => {
                row.verdict = "unreadable";
                row.why = Some(why);
                return row;
            }
        }
    }
    if row.ours_only.max(row.blind_only) > SAME {
        row.verdict = "differ";
    }
    row.ours_only = percent(row.ours_only);
    row.blind_only = percent(row.blind_only);
    row
}

pub fn score(root: &Path, blind: &Path) -> Result<()> {
    let (bundle, engine) = load(root)?;
    let rows = read_json::<Vec<Blind>>(blind)?
        .into_iter()
        .map(|blind| compare(&bundle, &engine, blind))
        .collect::<Vec<_>>();
    let count = |verdict| rows.iter().filter(|row| row.verdict == verdict).count();
    let report = json!({
        "doors": rows.len(), "same": count("same"), "differ": count("differ"),
        "unreadable": count("unreadable"), "rows": rows,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> (Value, Engine) {
        let bundle = json!({
            "facts": [{"name": "age", "type": "number", "role": "body"}],
            "uses": [{"id": "use", "for_expr": "true", "target_facts": [], "trials": ["NCT00000001"]}],
            "trials": {"NCT00000001": {"rules": [
                {"id": "NCT00000001-01", "side": "admit", "kind": "who", "expr": "age >= 40", "settled_by": "both", "quotes": []},
                {"id": "NCT00000001-02", "side": "refuse", "kind": "who", "expr": "age > 200", "settled_by": "both", "quotes": []},
            ]}},
        });
        let people = json!({"n": 40, "weight": vec![1; 40],
            "facts": {"age": (30..70).collect::<Vec<_>>()}});
        let engine = Engine::new(&bundle.to_string(), &people.to_string()).expect("engine");
        (bundle, engine)
    }

    fn blind(side: Side, expr: &str) -> Row {
        let (bundle, engine) = small();
        let rule_id = "NCT00000001-01".into();
        compare(
            &bundle,
            &engine,
            Blind {
                rule_id,
                side,
                expr: expr.into(),
            },
        )
    }

    #[test]
    fn only_doors_that_send_people_home_are_big() {
        let (bundle, engine) = small();
        let doors = big_doors(&bundle, &engine).expect("doors");
        assert_eq!(doors.len(), 1);
        assert_eq!(doors[0]["rule_id"], "NCT00000001-01");
        assert_eq!(doors[0]["largest_share"], 25.);
    }

    #[test]
    fn the_same_rule_said_from_the_other_side_is_the_same() {
        assert_eq!(blind(Side::Refuse, "age < 40").verdict, "same");
        let row = blind(Side::Admit, "age >= 50");
        assert_eq!(
            (row.verdict, row.ours_only, row.blind_only),
            ("differ", 0., 25.)
        );
    }

    #[test]
    fn a_reading_the_language_does_not_know_is_unreadable() {
        let row = blind(Side::Admit, "height >= 40");
        assert_eq!(row.verdict, "unreadable");
        assert!(row.why.is_some());
    }
}
