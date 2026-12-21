use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use shutout_engine::{Engine, Kind};

use crate::{read_json, write_json};

#[derive(Deserialize)]
struct Drugs {
    uses: Vec<Value>,
}

fn rows(value: &Value) -> Result<(&str, Vec<&str>)> {
    let id = value["id"].as_str().context("missing use id")?;
    let trials = value["trials"]
        .as_array()
        .with_context(|| format!("{id}: missing trials"))?
        .iter()
        .map(|trial| {
            trial
                .as_str()
                .with_context(|| format!("{id}: expected trial ID"))
        })
        .collect::<Result<_>>()?;
    Ok((id, trials))
}

pub fn run() -> Result<()> {
    let Drugs { mut uses } = read_json(Path::new("data/drugs.json"))?;
    let facts: Value = read_json(Path::new("data/facts.json"))?;
    let metadata_path = Path::new("data/trials.json");
    let metadata: BTreeMap<String, Value> = if metadata_path.try_exists()? {
        read_json(metadata_path)?
    } else {
        BTreeMap::new()
    };
    let mut trials = BTreeMap::<String, Value>::new();
    for definition in &uses {
        for nct in rows(definition)?.1 {
            if trials.contains_key(nct) {
                continue;
            }
            ensure!(
                nct.len() == 11
                    && nct.starts_with("NCT")
                    && nct.as_bytes()[3..].iter().all(u8::is_ascii_digit),
                "invalid trial ID '{nct}'"
            );
            let path = Path::new("data/rules").join(format!("{nct}.json"));
            let rules: Value = read_json(&path)
                .with_context(|| format!("{nct}: cannot load settled rules file"))?;
            let trial = trial_record(nct, metadata.get(nct), rules)?;
            ensure!(
                trial["rules"]
                    .as_array()
                    .is_some_and(|rules| !rules.is_empty()),
                "{nct}: rules file has no rules"
            );
            trials.insert(nct.into(), trial);
        }
    }
    let people_path = Path::new("data/people.json");
    let people = fs::read_to_string(people_path)
        .with_context(|| format!("reading {}", people_path.display()))?;
    let made =
        time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339)?;
    let mut bundle =
        json!({ "made": made, "facts": facts["facts"], "uses": uses, "trials": trials });
    let engine =
        Engine::new(&serde_json::to_string(&bundle)?, &people).map_err(anyhow::Error::msg)?;
    let mut classified = BTreeMap::<String, Vec<Kind>>::new();
    for definition in &mut uses {
        let (id, ncts) = rows(definition)?;
        let mut counts = BTreeMap::new();
        let mut listed = BTreeSet::new();
        for nct in ncts {
            ensure!(listed.insert(nct), "{id}: duplicate trial '{nct}'");
            let kinds = engine.kinds(id, nct).map_err(anyhow::Error::msg)?;
            if let Some(previous) = classified.get(nct) {
                if previous != kinds {
                    bail!("{nct}: uses disagree on rule kinds and the bundle has one shared rule list");
                }
            } else {
                classified.insert(nct.into(), kinds.to_vec());
            }
            counts.insert(nct, engine.crowd(id, nct).map_err(anyhow::Error::msg)?);
        }
        let everywhere = engine.everywhere(id, None).map_err(anyhow::Error::msg)?;
        let counts = json!({ "trials": counts, "everywhere": everywhere });
        definition["counts"] = counts;
    }
    for (nct, kinds) in classified {
        let rules = trials
            .get_mut(&nct)
            .and_then(|trial| trial.get_mut("rules"))
            .and_then(Value::as_array_mut)
            .context("rules disappeared from bundle")?;
        for (rule, kind) in rules.iter_mut().zip(kinds) {
            rule["kind"] = serde_json::to_value(kind)?;
        }
    }
    bundle["uses"] = serde_json::to_value(uses)?;
    bundle["trials"] = serde_json::to_value(trials)?;
    fs::create_dir_all("web/public")?;
    fs::copy(people_path, "web/public/people.json")
        .context("copying survey columns into web/public")?;
    write_json(Path::new("web/public/bundle.json"), &bundle)
}

fn trial_record(nct: &str, metadata: Option<&Value>, input: Value) -> Result<Value> {
    let mut record = metadata
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    match input {
        Value::Array(rules) => {
            record.insert("rules".into(), Value::Array(rules));
        }
        Value::Object(fields) => record.extend(fields),
        _ => bail!("{nct}: expected a rule list or trial object"),
    }
    for field in ["name", "title", "source_url"] {
        ensure!(
            record
                .get(field)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            "{nct}: missing {field}"
        );
    }
    ensure!(
        record
            .get("people_in_trial")
            .and_then(Value::as_u64)
            .is_some(),
        "{nct}: missing people_in_trial"
    );
    record
        .entry("source")
        .or_insert_with(|| Value::String("protocol".into()));
    record
        .entry("readers")
        .or_insert_with(|| Value::Array(Vec::new()));
    Ok(Value::Object(record))
}
