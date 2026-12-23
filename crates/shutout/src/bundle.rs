use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use shutout_engine::{Engine, Expression, Fact, Kind};

use crate::{facts_from, read_json, write_json};

/// The reason a listed trial carries when its protocol text could not be read
/// and `data/trials.json` says nothing more.
const UNREAD: &str = "no readable protocol text";

/// The two sides a rule may have, as `SPEC.md` gives them.
const SIDES: [&str; 2] = ["admit", "refuse"];

/// The three ways a rule may be settled, as `SPEC.md` gives them.
const SETTLED_BY: [&str; 4] = ["both", "third", "page", "open"];

#[derive(Deserialize)]
struct Drugs {
    uses: Vec<Value>,
}

fn rows(value: &Value) -> Result<(String, Vec<String>)> {
    let id = value["id"].as_str().context("missing use id")?.to_owned();
    let trials = value["trials"]
        .as_array()
        .with_context(|| format!("{id}: missing trials"))?
        .iter()
        .map(|trial| {
            trial
                .as_str()
                .map(str::to_owned)
                .with_context(|| format!("{id}: expected trial ID"))
        })
        .collect::<Result<_>>()?;
    Ok((id, trials))
}

fn valid_nct(nct: &str) -> bool {
    nct.len() == 11 && nct.starts_with("NCT") && nct.as_bytes()[3..].iter().all(u8::is_ascii_digit)
}

/// What `data/trials.json` says about the trial's own words: the note, if any.
fn note_of(metadata: Option<&Value>) -> Option<String> {
    metadata
        .and_then(|trial| trial.get("note"))
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty())
        .map(str::to_owned)
}

/// One listed trial with settled rules. A trial whose rules cannot be read is
/// not an error: `Err` carries the reason the trial goes into the bundle as
/// `unread`, so one bad trial never stops the whole bundle.
///
/// `targets` are the target facts of the drug use that lists the trial: a name
/// that stands in no fact of `data/facts.json` makes the trial unread here,
/// rather than letting the engine reject the whole bundle later.
fn read_trial(
    rules_dir: &Path,
    nct: &str,
    metadata: Option<&Value>,
    facts: &[Fact],
    targets: &[String],
) -> std::result::Result<Value, String> {
    if !valid_nct(nct) {
        return Err("not a valid trial ID".into());
    }
    // The engine turns down a whole bundle over one target fact name it does
    // not know, so the name is checked here and only the trial is lost.
    if let Some(name) = targets
        .iter()
        .find(|name| !facts.iter().any(|fact| &fact.name == *name))
    {
        return Err(format!("unknown target fact '{name}'"));
    }
    let path = rules_dir.join(format!("{nct}.json"));
    match path.try_exists() {
        Ok(true) => {}
        Ok(false) => {
            // No rules file at all: the protocol text could not be read. A
            // note in `data/trials.json` says it better, when there is one.
            return Err(note_of(metadata).unwrap_or_else(|| UNREAD.into()));
        }
        Err(e) => return Err(format!("settled rules file cannot be checked: {e}")),
    }
    let input: Value = read_json::<Value>(&path)
        .map_err(|e| format!("settled rules file could not be read: {e:#}"))?;
    let mut record = metadata
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    match input {
        Value::Array(rules) => {
            record.insert("rules".into(), Value::Array(rules));
        }
        Value::Object(fields) => record.extend(fields),
        _ => return Err("settled rules file holds no rule list".into()),
    }
    for field in ["name", "title", "source_url"] {
        if !record
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty())
        {
            return Err(format!("no {field} for this trial"));
        }
    }
    if record
        .get("people_in_trial")
        .and_then(Value::as_u64)
        .is_none()
    {
        return Err("no people_in_trial for this trial".into());
    }
    let rules = record
        .get("rules")
        .and_then(Value::as_array)
        .ok_or("settled rules file holds no rule list")?;
    if rules.is_empty() {
        return Err("settled rules file has no rules".into());
    }
    let mut ids = BTreeSet::new();
    for rule in rules {
        let id = rule["id"].as_str().ok_or("a rule has no id")?;
        if !ids.insert(id) {
            return Err(format!("duplicate rule '{id}'"));
        }
        if rule["side"].as_str().is_none() || rule["settled_by"].as_str().is_none() {
            return Err(format!("{id}: no side or settled_by"));
        }
        let side = rule["side"].as_str().unwrap_or_default();
        if !SIDES.contains(&side) {
            return Err(format!("{id}: side '{side}' is not admit or refuse"));
        }
        let settled = rule["settled_by"].as_str().unwrap_or_default();
        if !SETTLED_BY.contains(&settled) {
            return Err(format!(
                "{id}: settled_by '{settled}' is not both, third, page or open"
            ));
        }
        let expr = rule["expr"]
            .as_str()
            .ok_or_else(|| format!("{id}: no expression"))?;
        Expression::parse(expr, facts).map_err(|e| format!("{id}: {e}"))?;
    }
    record
        .entry("source")
        .or_insert_with(|| Value::String("protocol".into()));
    record
        .entry("readers")
        .or_insert_with(|| Value::Array(Vec::new()));
    record.insert("status".into(), Value::String("read".into()));
    Ok(Value::Object(record))
}

/// The bundle record of a listed trial with no doors: no rules, no counts.
fn unread_record(nct: &str, metadata: Option<&Value>, reason: &str) -> Value {
    let mut record = metadata
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    record.insert("rules".into(), Value::Array(Vec::new()));
    record.insert("status".into(), Value::String("unread".into()));
    record.insert("reason".into(), Value::String(reason.into()));
    record
        .entry("name")
        .or_insert_with(|| Value::String(nct.to_owned()));
    record
        .entry("source")
        .or_insert_with(|| Value::String("protocol".into()));
    record
        .entry("readers")
        .or_insert_with(|| Value::Array(Vec::new()));
    Value::Object(record)
}

/// The trial's name for the table: `data/trials.json` gives it, else the NCT.
fn name_of(record: &Value, nct: &str) -> String {
    record
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or(nct)
        .to_owned()
}

/// The rules forced to fog: `settled_by: "open"`.
fn fog_doors(record: &Value) -> usize {
    record["rules"].as_array().map_or(0, |rules| {
        rules
            .iter()
            .filter(|rule| rule["settled_by"] == "open")
            .count()
    })
}

/// One line of the table: a drug use.
struct UseRow {
    id: String,
    /// Unweighted people in the label group.
    people: usize,
    /// The same people, weighted.
    weight: f64,
    /// Every survey person, weighted.
    survey: f64,
    read: usize,
    listed: usize,
    shut_who: Option<f64>,
    shut_any: Option<f64>,
    everywhere_who: Option<f64>,
    everywhere_strict: Option<f64>,
    trials: Vec<TrialRow>,
}

/// One line of the table: a listed trial under its drug use.
enum TrialRow {
    Read {
        name: String,
        nct: String,
        who: usize,
        stage: usize,
        fog: usize,
        shut_who: Option<f64>,
        shut_any: Option<f64>,
    },
    Unread {
        name: String,
        nct: String,
        reason: String,
    },
}

fn pct(share: Option<f64>) -> String {
    share.map_or_else(|| "n/a".to_owned(), |share| format!("{:.1}%", share * 100.))
}

/// A weighted count of people, in whole people, with thousands commas.
fn people(weight: f64) -> String {
    let digits = format!("{:.0}", weight.max(0.));
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `shutout bundle`: write `web/public/bundle.json` and print the table.
pub fn run() -> Result<()> {
    print!("{}", bundle_at(Path::new("."))?);
    Ok(())
}

/// Build the bundle under `root` and give back the table of its numbers. A
/// warning goes to standard error and never stops the run.
pub fn bundle_at(root: &Path) -> Result<String> {
    let (table, warnings) = bundle_with_warnings(root)?;
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }
    Ok(table)
}

/// Build the bundle under `root`: the table of its numbers, and the warnings
/// of the drug uses that `data/drugs.json` got wrong without breaking the run.
pub fn bundle_with_warnings(root: &Path) -> Result<(String, Vec<String>)> {
    let Drugs { mut uses } = read_json::<Drugs>(&root.join("data/drugs.json"))?;
    let facts: Value = read_json::<Value>(&root.join("data/facts.json"))?;
    let fact_list = facts_from(&root.join("data/facts.json"))?;
    // `data/trials.json` names every trial: without it no trial could be
    // named, so a missing file stops the run like any other whole input.
    let metadata_path = root.join("data/trials.json");
    let metadata: BTreeMap<String, Value> = read_json::<BTreeMap<String, Value>>(&metadata_path)
        .with_context(|| format!("{} is a whole input of the bundle", metadata_path.display()))?;
    let mut warnings = Vec::new();
    let mut target_lists = Vec::<Vec<String>>::with_capacity(uses.len());
    for definition in &mut uses {
        let id = definition["id"]
            .as_str()
            .context("missing use id")?
            .to_owned();
        // Every target fact name the use gives, known or not: a name that
        // stands in no fact makes the trials the use lists unread.
        let given = target_facts_of(definition);
        keep_one_of_each_trial(definition, &id, &mut warnings)?;
        // The engine turns down a whole bundle over one target fact name it
        // does not know, and the trials of such a use are unread by now, so the
        // name is left out of the bundle written and the run goes on.
        let known = given
            .iter()
            .filter(|name| fact_list.iter().any(|fact| fact.name == **name))
            .cloned()
            .collect::<Vec<_>>();
        definition["target_facts"] = Value::Array(
            known
                .iter()
                .map(|name| Value::String(name.clone()))
                .collect(),
        );
        target_lists.push(given);
    }
    let rules_dir = root.join("data/rules");
    let spacing = spacing_at(root)?;
    let mut trials = BTreeMap::<String, Value>::new();
    let mut readable = BTreeSet::<String>::new();
    for (definition, targets) in uses.iter().zip(&target_lists) {
        let (_, ncts) = rows(definition)?;
        for nct in ncts {
            if trials.contains_key(&nct) {
                continue;
            }
            let record = match read_trial(&rules_dir, &nct, metadata.get(&nct), &fact_list, targets)
            {
                Ok(mut record) => {
                    readable.insert(nct.clone());
                    if let Some(lines) = spacing.get(&nct) {
                        respace(&nct, &mut record, lines, &mut warnings)?;
                    }
                    record
                }
                Err(reason) => unread_record(&nct, metadata.get(&nct), &reason),
            };
            trials.insert(nct, record);
        }
    }
    let people_path = root.join("data/people.json");
    let people = fs::read_to_string(&people_path)
        .with_context(|| format!("reading {}", people_path.display()))?;
    let made =
        time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339)?;
    let mut bundle =
        json!({ "made": made, "facts": facts["facts"], "uses": uses, "trials": trials });
    let engine =
        Engine::new(&serde_json::to_string(&bundle)?, &people).map_err(anyhow::Error::msg)?;
    let survey = engine.everyone().people;
    let mut classified = BTreeMap::<String, Vec<Kind>>::new();
    let mut table_rows = Vec::new();
    for definition in &mut uses {
        let (id, ncts) = rows(definition)?;
        let mut counts = BTreeMap::new();
        let mut read = 0usize;
        let mut trial_rows = Vec::new();
        for nct in &ncts {
            let record = trials.get(nct).context("trial disappeared from bundle")?;
            let name = name_of(record, nct);
            if !readable.contains(nct) {
                let reason = record["reason"].as_str().unwrap_or(UNREAD).to_owned();
                trial_rows.push(TrialRow::Unread {
                    name,
                    nct: nct.clone(),
                    reason,
                });
                continue;
            }
            read += 1;
            let kinds = engine.kinds(&id, nct).map_err(anyhow::Error::msg)?;
            if let Some(previous) = classified.get(nct) {
                if previous != kinds {
                    bail!("{nct}: uses disagree on rule kinds and the bundle has one shared rule list");
                }
            } else {
                classified.insert(nct.clone(), kinds.to_vec());
            }
            let crowd = engine.crowd(&id, nct).map_err(anyhow::Error::msg)?;
            trial_rows.push(TrialRow::Read {
                name,
                nct: nct.clone(),
                who: kinds.iter().filter(|kind| **kind == Kind::Who).count(),
                stage: kinds.iter().filter(|kind| **kind == Kind::Stage).count(),
                fog: fog_doors(record),
                shut_who: crowd.shut_who,
                shut_any: crowd.shut_any,
            });
            counts.insert(nct.clone(), crowd);
        }
        let everywhere = engine.everywhere(&id, None).map_err(anyhow::Error::msg)?;
        let anywhere = engine.anywhere(&id).map_err(anyhow::Error::msg)?;
        table_rows.push(UseRow {
            id: id.clone(),
            people: anywhere.group.n,
            weight: anywhere.group.people,
            survey,
            read,
            listed: ncts.len(),
            shut_who: anywhere.shut_who,
            shut_any: anywhere.shut_any,
            everywhere_who: everywhere.shut_everywhere_who,
            everywhere_strict: everywhere.shut_everywhere_strict,
            trials: trial_rows,
        });
        definition["counts"] = json!({
            "trials_listed": ncts.len(),
            "trials_read": read,
            "trials": counts,
            "everywhere": everywhere,
        });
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
    fs::create_dir_all(root.join("web/public"))?;
    fs::copy(&people_path, root.join("web/public/people.json"))
        .context("copying survey columns into web/public")?;
    write_json(&root.join("web/public/bundle.json"), &bundle)?;
    Ok((table(&table_rows), warnings))
}

/// Quotes that came out of a PDF with no spaces between words, or with a sign
/// stored as a broken code, each with the same text as the page shows it:
/// trial, then stored quote, then readable quote.
type Spacing = BTreeMap<String, BTreeMap<String, String>>;

fn spacing_at(root: &Path) -> Result<Spacing> {
    let path = root.join("data/spacing.json");
    if path.try_exists()? {
        read_json(&path)
    } else {
        Ok(Spacing::new())
    }
}

/// A stored quote with its broken codes read as the signs they stand for, and
/// without white space. These PDFs print "≥" and "≤" from the Symbol font, which comes out
/// as a private code, or in one protocol as a lone "F" before a number.
fn signs(text: &str) -> String {
    let mut words = text.split_whitespace().peekable();
    let mut out = String::new();
    while let Some(word) = words.next() {
        let number_next = words
            .peek()
            .is_some_and(|next| next.starts_with(|c: char| c.is_ascii_digit()));
        out.push_str(if word == "F" && number_next {
            "≥"
        } else {
            word
        });
    }
    out.replace('\u{f0b3}', "≥").replace('\u{f0a3}', "≤")
}

/// Put the readable form of a quote beside the stored one, as `shown`. The two
/// may differ in white space and in broken signs and in nothing else, or the
/// run stops.
fn respace(
    nct: &str,
    record: &mut Value,
    lines: &BTreeMap<String, String>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let letters = |text: &str| text.split_whitespace().collect::<String>();
    let changed = |stored: &str, shown: &str| {
        letters(stored) != letters(shown) && signs(stored) != letters(shown)
    };
    if let Some((stored, shown)) = lines.iter().find(|(stored, shown)| changed(stored, shown)) {
        bail!("{nct}: data/spacing.json changes more than spaces and broken signs in '{stored}': '{shown}'");
    }
    let mut used = BTreeSet::new();
    let rules = record["rules"].as_array_mut().into_iter().flatten();
    for quote in rules.flat_map(|rule| rule["quotes"].as_array_mut().into_iter().flatten()) {
        let Some((stored, shown)) = quote["text"]
            .as_str()
            .and_then(|text| lines.get_key_value(text))
        else {
            continue;
        };
        used.insert(stored);
        quote["shown"] = Value::String(shown.clone());
    }
    for stored in lines.keys().filter(|stored| !used.contains(stored)) {
        warnings.push(format!(
            "{nct}: data/spacing.json has a quote no rule uses: '{stored}'"
        ));
    }
    Ok(())
}

/// The target fact names a drug use gives, as they stand, known or not.
fn target_facts_of(definition: &Value) -> Vec<String> {
    definition["target_facts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// A trial listed twice by one drug use is a slip in `data/drugs.json`: one
/// copy is kept, the slip is put in a warning, and the run goes on.
fn keep_one_of_each_trial(
    definition: &mut Value,
    id: &str,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let ncts = definition["trials"]
        .as_array()
        .with_context(|| format!("{id}: missing trials"))?;
    let mut kept = Vec::with_capacity(ncts.len());
    let mut seen = BTreeSet::new();
    for nct in ncts {
        let nct = nct
            .as_str()
            .with_context(|| format!("{id}: expected trial ID"))?;
        if seen.insert(nct.to_owned()) {
            kept.push(Value::String(nct.to_owned()));
        } else {
            warnings.push(format!("{id}: lists trial '{nct}' twice: kept one"));
        }
    }
    definition["trials"] = Value::Array(kept);
    Ok(())
}

/// The table of the numbers, plain text: one line per drug use, then one line
/// per listed trial under it. Shares are percentages with one decimal. The
/// first column is text and stays left-aligned; every number lines up on the
/// right.
fn table(rows: &[UseRow]) -> String {
    const HEAD: [&str; 9] = [
        "use",
        "people",
        "weighted people",
        "of survey",
        "read/listed",
        "shut_who",
        "shut_any",
        "shut_everywhere_who",
        "strict",
    ];
    /// True where the column holds a number: people, weighted people, shares,
    /// read/listed. Only the use id is text.
    const RIGHT: [bool; 9] = [false, true, true, true, true, true, true, true, true];
    let cells = rows
        .iter()
        .map(|row| {
            [
                row.id.clone(),
                row.people.to_string(),
                people(row.weight),
                // No share from fewer than 30 unweighted people, this one too.
                pct((row.people >= 30 && row.survey > 0.).then(|| row.weight / row.survey)),
                format!("{}/{}", row.read, row.listed),
                pct(row.shut_who),
                pct(row.shut_any),
                pct(row.everywhere_who),
                pct(row.everywhere_strict),
            ]
        })
        .collect::<Vec<_>>();
    let widths = (0..HEAD.len())
        .map(|column| {
            cells
                .iter()
                .map(|cell| cell[column].chars().count())
                .chain([HEAD[column].chars().count()])
                .max()
                .unwrap_or(0)
        })
        .collect::<Vec<_>>();
    let print = |out: &mut String, values: &[String], right: &[bool]| {
        let line = values
            .iter()
            .enumerate()
            .map(|(column, value)| match right[column] {
                true => format!("{value:>width$}", width = widths[column]),
                false => format!("{value:<width$}", width = widths[column]),
            })
            .collect::<Vec<_>>()
            .join("  ");
        out.push_str(line.trim_end());
        out.push('\n');
    };
    let left = [false; HEAD.len()];
    let mut out = String::new();
    // The headings are text: they stay left-aligned, as they were.
    print(&mut out, &HEAD.map(str::to_owned), &left);
    for (row, cell) in rows.iter().zip(&cells) {
        print(&mut out, cell, &RIGHT);
        for trial in &row.trials {
            match trial {
                TrialRow::Read {
                    name,
                    nct,
                    who,
                    stage,
                    fog,
                    shut_who,
                    shut_any,
                } => out.push_str(&format!(
                    "  {name}  {nct}  doors {who} who / {stage} stage / {fog} fog  shut_who {}  shut_any {}\n",
                    pct(*shut_who),
                    pct(*shut_any),
                )),
                TrialRow::Unread { name, nct, reason } => {
                    out.push_str(&format!("  {name}  {nct}  unread: {reason}\n"))
                }
            }
        }
    }
    out.push_str(
        "\npeople: unweighted people in the label group. of survey: the label group's weighted share of the whole survey.\n",
    );
    out.push_str(
        "shut_who, shut_any: at least one read trial of the drug use has such a door shut for the person.\n",
    );
    out.push_str(
        "shut_everywhere_who: every read trial of the drug use has a who door shut for the person. Unread trials have no doors and no counts.\n",
    );
    out.push_str(
        "strict: the same, leaving out every rule that mentions a medicine, a blood pressure or type 1 diabetes.\n",
    );
    out.push_str(
        "fog: doors with settled_by open, forced to fog and never shut. n/a: no share from fewer than 30 unweighted people.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::{json, Value};

    use super::{bundle_at, bundle_with_warnings, pct, people, respace, BTreeMap};

    /// A small workspace: 40 survey people, one drug use, whatever trials the
    /// test names. There is no protocol text and no reading: the rules files
    /// are written by hand, or left out to make a trial unread.
    struct Fixture {
        root: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            // A folder of this fixture alone is removed when the test passed
            // and kept when it failed, so the failure can be looked at.
            crate::remove_fixture(&self.root);
        }
    }

    fn write(root: &Path, path: &str, value: &Value) {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("dir");
        std::fs::write(
            full,
            format!("{}\n", serde_json::to_string_pretty(value).unwrap()),
        )
        .expect("write");
    }

    const NCT_READ: &str = "NCT00000001";
    const NCT_UNREAD: &str = "NCT00000002";

    /// Every survey person is 30 to 69, so `age < 40` shuts exactly 10 of 40.
    fn fixture(name: &str, uses: Value, trials: &[(&str, Option<Value>)]) -> Fixture {
        let root = crate::fixture_dir("shutout-bundle", name);
        write(
            &root,
            "data/facts.json",
            &json!({"facts": [
                {"name": "age", "type": "number", "role": "body"},
                {"name": "bmi", "type": "number", "role": "body"},
            ]}),
        );
        let n = 40;
        let ages: Vec<u64> = (0..n).map(|i| 30 + i).collect();
        std::fs::create_dir_all(root.join("data")).expect("dir");
        std::fs::write(
            root.join("data/people.json"),
            json!({
                "n": n,
                "weight": vec![1; n as usize],
                "facts": {"age": ages, "bmi": vec![32; n as usize]},
            })
            .to_string(),
        )
        .expect("people");
        write(&root, "data/drugs.json", &json!({"uses": uses}));
        let mut metadata = serde_json::Map::new();
        for (index, (nct, rules)) in trials.iter().enumerate() {
            metadata.insert(
                (*nct).into(),
                json!({
                    "name": format!("TEST-{}", index + 1),
                    "title": format!("A trial called {nct}"),
                    "people_in_trial": 100 + index,
                    "pages": if rules.is_some() { json!([1, 2]) } else { Value::Null },
                    "source_url": format!("https://example.test/{nct}.pdf"),
                }),
            );
            if let Some(rules) = rules {
                write(&root, &format!("data/rules/{nct}.json"), rules);
            }
        }
        write(&root, "data/trials.json", &Value::Object(metadata));
        Fixture { root }
    }

    #[test]
    fn a_readable_quote_stands_beside_the_stored_one() {
        let mut record = json!({"rules": [{"quotes": [{"text": "Ageat least18", "page": 1}]}]});
        let lines = BTreeMap::from([
            ("Ageat least18".to_owned(), "Age at least 18".to_owned()),
            ("Notused".to_owned(), "Not used".to_owned()),
        ]);
        let mut warnings = Vec::new();
        respace(NCT_READ, &mut record, &lines, &mut warnings).expect("spaces only");
        let quote = &record["rules"][0]["quotes"][0];
        assert_eq!(quote["text"], "Ageat least18");
        assert_eq!(quote["shown"], "Age at least 18");
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_readable_quote_may_not_change_a_letter() {
        let mut record = json!({"rules": []});
        let lines = BTreeMap::from([("Age18".to_owned(), "Age 19".to_owned())]);
        let error = respace(NCT_READ, &mut record, &lines, &mut Vec::new()).expect_err("changed");
        assert!(error.to_string().contains(NCT_READ));
    }

    #[test]
    fn a_broken_sign_may_be_shown_as_the_sign_it_stands_for() {
        let mut record = json!({"rules": []});
        for (stored, shown) in [
            ("BMI F 27 kg/m2", "BMI ≥ 27 kg/m2"),
            ("SBP \u{f0b3}170 mmHg", "SBP ≥170 mmHg"),
            ("use [\u{f0a3}14 days]", "use [≤14 days]"),
            ("AppendixF 2", "Appendix F 2"),
        ] {
            let lines = BTreeMap::from([(stored.to_owned(), shown.to_owned())]);
            respace(NCT_READ, &mut record, &lines, &mut Vec::new()).expect(stored);
        }
        for (stored, shown) in [
            ("BMI F 27 kg/m2", "BMI ≤ 27 kg/m2"),
            ("BMI 27 kg/m2", "BMI ≥ 27 kg/m2"),
            ("vitamin F deficiency", "vitamin ≥ deficiency"),
            ("BMI ≥ 27 kg/m2", "BMI F 27 kg/m2"),
            ("SBP ≥170 mmHg", "SBP \u{f0b3}170 mmHg"),
        ] {
            let lines = BTreeMap::from([(stored.to_owned(), shown.to_owned())]);
            respace(NCT_READ, &mut record, &lines, &mut Vec::new()).expect_err(stored);
        }
    }

    /// One door that shuts the ten people under 40.
    fn shut_ten() -> Value {
        json!([{"id": "NCT00000001-01", "side": "refuse", "expr": "age < 40",
                "label": "Too young", "topic": "age", "quotes": [],
                "settled_by": "both"}])
    }

    fn use_of(id: &str, trials: &[&str]) -> Value {
        json!([{"id": id, "for_expr": "true", "target_facts": [], "trials": trials,
                "for_quotes": []}])
    }

    fn bundle(root: &Path) -> Value {
        let text = std::fs::read_to_string(root.join("web/public/bundle.json")).expect("bundle");
        serde_json::from_str(&text).expect("bundle json")
    }

    #[test]
    fn a_use_with_one_read_and_one_unread_trial_keeps_both_and_counts_the_read_one() {
        let fixture = fixture(
            "one-and-one",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(shut_ten())), (NCT_UNREAD, None)],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        let counts = &bundle["uses"][0]["counts"];
        assert_eq!(counts["trials_listed"], 2);
        assert_eq!(counts["trials_read"], 1);
        // The unread trial is in the bundle with a reason, and has no doors and
        // no counts of its own.
        let unread = &bundle["trials"][NCT_UNREAD];
        assert_eq!(unread["status"], "unread");
        assert_eq!(unread["reason"], "no readable protocol text");
        assert_eq!(unread["rules"].as_array().unwrap().len(), 0);
        assert!(counts["trials"].get(NCT_UNREAD).is_none());
        let read = &bundle["trials"][NCT_READ];
        assert_eq!(read["status"], "read");
        assert_eq!(read["rules"][0]["kind"], "who");
        // Shares are over the read trial only, out of the whole label group.
        let everywhere = &counts["everywhere"];
        assert_eq!(everywhere["n"], 40);
        assert_eq!(everywhere["shut_everywhere_who"], 0.25);
        assert_eq!(everywhere["shut_everywhere_any"], 0.25);
        let crowd = &counts["trials"][NCT_READ];
        assert_eq!(crowd["n"], 40);
        assert_eq!(crowd["shut_who"], 0.25);
        assert_eq!(crowd["doors"][0]["n_shut"], 10);
        // The table speaks for both trials: one with its doors, one as unread.
        assert!(table.contains("test-use"));
        assert!(table.contains(&format!(
            "TEST-1  {NCT_READ}  doors 1 who / 0 stage / 0 fog"
        )));
        assert!(table.contains(&format!(
            "TEST-2  {NCT_UNREAD}  unread: no readable protocol text"
        )));
        assert!(table.contains("1/2"));
        assert!(table.contains("25.0%"));
    }

    #[test]
    fn a_use_with_only_unread_trials_has_no_shares_but_its_people() {
        let fixture = fixture(
            "only-unread",
            use_of("test-use", &[NCT_UNREAD]),
            &[(NCT_UNREAD, None)],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        let counts = &bundle["uses"][0]["counts"];
        assert_eq!(counts["trials_listed"], 1);
        assert_eq!(counts["trials_read"], 0);
        let everywhere = &counts["everywhere"];
        assert_eq!(everywhere["n"], 40);
        assert_eq!(everywhere["people"], 40.);
        assert!(everywhere["shut_everywhere_who"].is_null());
        assert!(everywhere["shut_everywhere_any"].is_null());
        assert_eq!(counts["trials"].as_object().unwrap().len(), 0);
        // The table line has n/a for all four shares, and 0/1 for the trials.
        let line = table
            .lines()
            .find(|line| line.starts_with("test-use"))
            .expect("use line");
        let cells = line.split_whitespace().collect::<Vec<_>>();
        assert_eq!(cells.len(), 9, "{line}");
        assert_eq!(cells[0], "test-use", "{line}");
        assert_eq!(cells[4], "0/1", "{line}");
        assert_eq!(&cells[5..], ["n/a"; 4], "{line}");
        assert!(table.contains(&format!(
            "TEST-1  {NCT_UNREAD}  unread: no readable protocol text"
        )));
    }

    #[test]
    fn a_note_in_trials_json_is_the_reason_instead() {
        let fixture = fixture(
            "note",
            use_of("test-use", &[NCT_UNREAD]),
            &[(NCT_UNREAD, None)],
        );
        let path = fixture.root.join("data/trials.json");
        let text = std::fs::read_to_string(&path).expect("trials");
        let mut metadata: Value = serde_json::from_str(&text).expect("trials json");
        metadata[NCT_UNREAD]["note"] = json!("the protocol PDF is scanned images only");
        std::fs::write(&path, metadata.to_string()).expect("write");
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(
            bundle["trials"][NCT_UNREAD]["reason"],
            "the protocol PDF is scanned images only"
        );
        // The note is kept in the bundle record too.
        assert_eq!(
            bundle["trials"][NCT_UNREAD]["note"],
            "the protocol PDF is scanned images only"
        );
        assert!(table.contains("unread: the protocol PDF is scanned images only"));
    }

    #[test]
    fn one_bad_trial_file_does_not_stop_the_bundle() {
        // The first trial's rules file holds nonsense; the second is fine. The
        // bad one is reported in the table and the bundle is still written.
        let good = json!([{"id": "NCT00000002-01", "side": "refuse", "expr": "age < 40",
                           "label": "Too young", "topic": "age", "quotes": [],
                           "settled_by": "both"}]);
        let fixture = fixture(
            "bad-file",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(shut_ten())), (NCT_UNREAD, Some(good))],
        );
        std::fs::write(
            fixture.root.join(format!("data/rules/{NCT_READ}.json")),
            "{ not json",
        )
        .expect("write");
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(bundle["trials"][NCT_READ]["status"], "unread");
        assert!(bundle["trials"][NCT_READ]["reason"]
            .as_str()
            .unwrap()
            .starts_with("settled rules file could not be read"));
        assert_eq!(bundle["trials"][NCT_UNREAD]["status"], "read");
        assert_eq!(bundle["uses"][0]["counts"]["trials_read"], 1);
        assert!(table.contains(&format!("{NCT_READ}  unread: settled rules file")));
        assert!(table.contains(&format!("{NCT_UNREAD}  doors 1 who")));
    }

    #[test]
    fn a_missing_input_file_stops_the_bundle() {
        let fixture = fixture(
            "missing",
            use_of("test-use", &[NCT_UNREAD]),
            &[(NCT_UNREAD, None)],
        );
        std::fs::remove_file(fixture.root.join("data/facts.json")).expect("remove");
        let error = bundle_at(&fixture.root).expect_err("must stop").to_string();
        assert!(error.contains("data/facts.json"), "{error}");
    }

    #[test]
    fn an_open_rule_is_a_fog_door_in_the_bundle_and_the_table() {
        let open = json!([
            {"id": "NCT00000001-01", "side": "refuse", "expr": "true",
             "label": "Unsettled", "topic": "other_illness", "quotes": [],
             "settled_by": "open", "open_reason": "readers disagreed"},
            {"id": "NCT00000001-02", "side": "refuse", "expr": "age < 40",
             "label": "Too young", "topic": "age", "quotes": [],
             "settled_by": "both"}
        ]);
        let fixture = fixture(
            "open-rule",
            use_of("test-use", &[NCT_READ]),
            &[(NCT_READ, Some(open))],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        let crowd = &bundle["uses"][0]["counts"]["trials"][NCT_READ];
        // The open door is fog for everybody, and never shuts anybody.
        assert_eq!(crowd["doors"][0]["n_shut"], 0);
        assert_eq!(crowd["doors"][0]["n_fog"], 40);
        assert_eq!(crowd["doors"][0]["fog_alone"], 1.);
        assert_eq!(crowd["doors"][1]["n_shut"], 10);
        // Only the age door shuts people: 10 of 40.
        assert_eq!(crowd["shut_who"], 0.25);
        assert_eq!(crowd["shut_any"], 0.25);
        assert!(table.contains("doors 2 who / 0 stage / 1 fog"));
        assert!(table.contains("shut_who 25.0%  shut_any 25.0%"));
    }

    #[test]
    fn the_under_30_rule_gives_the_count_and_no_share() {
        // A use whose label group holds only 20 of the 40 survey people.
        let fixture = fixture(
            "under-30",
            json!([{"id": "test-use", "for_expr": "age < 50", "target_facts": [],
                    "trials": [NCT_READ], "for_quotes": []}]),
            &[(NCT_READ, Some(shut_ten()))],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        let counts = &bundle["uses"][0]["counts"];
        assert_eq!(counts["trials"][NCT_READ]["n"], 20);
        assert!(counts["trials"][NCT_READ]["shut_who"].is_null());
        assert!(counts["trials"][NCT_READ]["shut_any"].is_null());
        assert!(counts["everywhere"]["shut_everywhere_who"].is_null());
        // The unweighted counts are still printed.
        assert_eq!(counts["trials"][NCT_READ]["doors"][0]["n_shut"], 10);
        let line = table
            .lines()
            .find(|line| line.starts_with("test-use"))
            .unwrap();
        // No share at all for 20 people: not the trial's, not the use's, and
        // not the label group's share of the survey.
        let cells = line.split_whitespace().collect::<Vec<_>>();
        assert_eq!(cells.len(), 9, "{line}");
        assert_eq!(&cells[1..2], ["20"], "{line}");
        assert_eq!(
            &cells[3..],
            ["n/a", "1/1", "n/a", "n/a", "n/a", "n/a"],
            "{line}"
        );
        assert!(table.contains("shut_who n/a  shut_any n/a"));
    }

    #[test]
    fn a_rules_file_with_no_rules_is_unread_and_says_why() {
        let fixture = fixture(
            "empty-rules",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(shut_ten())), (NCT_UNREAD, Some(json!([])))],
        );
        bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(bundle["trials"][NCT_READ]["status"], "read");
        assert_eq!(bundle["trials"][NCT_UNREAD]["status"], "unread");
        assert_eq!(
            bundle["trials"][NCT_UNREAD]["reason"],
            "settled rules file has no rules"
        );
    }

    /// The whole table, letter for letter, on a fixture of 40 people, one use,
    /// one read trial and one unread trial.
    #[test]
    fn the_whole_table_text_for_a_tiny_fixture() {
        let fixture = fixture(
            "tiny-table",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(shut_ten())), (NCT_UNREAD, None)],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        assert_eq!(
            table,
            concat!(
                "use       people  weighted people  of survey  read/listed  shut_who  shut_any  shut_everywhere_who  strict
",
                // The use id stays on the left; every number is on the right.
                "test-use      40               40     100.0%          1/2     25.0%     25.0%                25.0%   25.0%
",
                "  TEST-1  NCT00000001  doors 1 who / 0 stage / 0 fog  shut_who 25.0%  shut_any 25.0%
",
                "  TEST-2  NCT00000002  unread: no readable protocol text
",
                "
",
                "people: unweighted people in the label group. of survey: the label group's weighted share of the whole survey.
",
                "shut_who, shut_any: at least one read trial of the drug use has such a door shut for the person.
",
                "shut_everywhere_who: every read trial of the drug use has a who door shut for the person. Unread trials have no doors and no counts.
",
                "strict: the same, leaving out every rule that mentions a medicine, a blood pressure or type 1 diabetes.
",
                "fog: doors with settled_by open, forced to fog and never shut. n/a: no share from fewer than 30 unweighted people.
",
            )
        );
    }

    /// Every number ends where its column ends: the people, weighted people,
    /// share and read/listed columns line up on the right, and the use id stays
    /// on the left. The headings are the widest cells of this fixture, so each
    /// heading ends where its column ends.
    #[test]
    fn the_numbers_of_the_table_line_up_on_the_right() {
        let fixture = fixture(
            "align",
            json!([
                {"id": "a", "for_expr": "true", "target_facts": [], "trials": [NCT_READ],
                 "for_quotes": []},
                {"id": "a-much-longer-use-id", "for_expr": "age < 45", "target_facts": [],
                 "trials": [NCT_READ], "for_quotes": []},
            ]),
            &[(NCT_READ, Some(shut_ten()))],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        /// Where each word of a line starts and ends, in characters.
        fn words(line: &str) -> Vec<(usize, usize)> {
            let mut found = Vec::new();
            let mut start: Option<usize> = None;
            for (index, ch) in line.chars().enumerate() {
                match (ch.is_whitespace(), start) {
                    (true, Some(from)) => {
                        found.push((from, index));
                        start = None;
                    }
                    (false, None) => start = Some(index),
                    _ => {}
                }
            }
            if let Some(from) = start {
                found.push((from, line.chars().count()));
            }
            found
        }
        let mut lines = table.lines();
        let head = words(lines.next().expect("head"));
        // "weighted people" and "of survey" are two words each, so the end of
        // the last word of each heading is the end of its column.
        let head_ends = [0, 1, 3, 5, 6, 7, 8, 9, 10].map(|word| head[word].1);
        let rows = lines
            .filter(|line| !line.starts_with(' ') && !line.starts_with("shut_"))
            .take(2)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 2, "{table}");
        for row in &rows {
            let words = words(row);
            assert_eq!(words.len(), 9, "{row}");
            // The use id is the only text column, and it starts on the left.
            assert_eq!(words[0].0, 0, "{row}");
            for column in 1..9 {
                assert_eq!(
                    words[column].1, head_ends[column],
                    "column {column} of '{row}' does not end with its heading"
                );
            }
        }
        // The longer id fills its column, the shorter one holds it open on the
        // left, and the numbers still end in the same places.
        assert!(rows[1].starts_with("a-much-longer-use-id  "), "{table}");
        assert!(rows[0].starts_with("a  "), "{table}");
        assert!(rows[0].ends_with("25.0%"), "{table}");
        // A share under 30 people prints n/a and still lines up on the right.
        assert!(rows[1].ends_with("n/a"), "{table}");
    }

    /// A trial whose rules file names a side other than admit or refuse is
    /// unread, with the reason, and the run goes on.
    #[test]
    fn a_rule_with_another_side_makes_its_trial_unread() {
        let bad = json!([{"id": "NCT00000001-01", "side": "maybe", "expr": "age < 40",
                          "label": "Who knows", "topic": "age", "quotes": [],
                          "settled_by": "both"}]);
        let fixture = fixture(
            "bad-side",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(bad)), (NCT_UNREAD, Some(shut_ten()))],
        );
        bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(bundle["trials"][NCT_READ]["status"], "unread");
        assert_eq!(
            bundle["trials"][NCT_READ]["reason"],
            "NCT00000001-01: side 'maybe' is not admit or refuse"
        );
        assert_eq!(bundle["trials"][NCT_UNREAD]["status"], "read");
        assert_eq!(bundle["uses"][0]["counts"]["trials_read"], 1);
    }

    /// A trial whose rules file names another way of being settled is unread.
    #[test]
    fn a_rule_with_another_settled_by_makes_its_trial_unread() {
        let bad = json!([{"id": "NCT00000001-01", "side": "refuse", "expr": "age < 40",
                          "label": "Too young", "topic": "age", "quotes": [],
                          "settled_by": "guess"}]);
        let fixture = fixture(
            "bad-settled-by",
            use_of("test-use", &[NCT_READ, NCT_UNREAD]),
            &[(NCT_READ, Some(bad)), (NCT_UNREAD, Some(shut_ten()))],
        );
        bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(bundle["trials"][NCT_READ]["status"], "unread");
        assert_eq!(
            bundle["trials"][NCT_READ]["reason"],
            "NCT00000001-01: settled_by 'guess' is not both, third, page or open"
        );
        assert_eq!(bundle["trials"][NCT_UNREAD]["status"], "read");
    }

    /// A target fact name that stands in no fact makes the trial unread with
    /// the reason; the bundle is still written and the other uses go on.
    #[test]
    fn an_unknown_target_fact_makes_its_trial_unread() {
        let fixture = fixture(
            "bad-target",
            json!([{"id": "test-use", "for_expr": "true", "target_facts": ["cholesterol"],
                    "trials": [NCT_READ, NCT_UNREAD], "for_quotes": []}]),
            &[(NCT_READ, Some(shut_ten())), (NCT_UNREAD, None)],
        );
        let table = bundle_at(&fixture.root).expect("bundle");
        let bundle = bundle(&fixture.root);
        assert_eq!(bundle["trials"][NCT_READ]["status"], "unread");
        assert_eq!(
            bundle["trials"][NCT_READ]["reason"],
            "unknown target fact 'cholesterol'"
        );
        assert_eq!(bundle["uses"][0]["counts"]["trials_read"], 0);
        assert!(table.contains("unread: unknown target fact 'cholesterol'"));
        // The name the engine does not know is left out of the bundle written,
        // so the bundle can still be loaded by the engine.
        assert_eq!(bundle["uses"][0]["target_facts"], json!([]));
    }

    /// A missing `data/trials.json` is a whole input: the run stops and says
    /// which file it wanted.
    #[test]
    fn a_missing_trials_file_stops_the_bundle() {
        let fixture = fixture(
            "no-trials",
            use_of("test-use", &[NCT_UNREAD]),
            &[(NCT_UNREAD, None)],
        );
        std::fs::remove_file(fixture.root.join("data/trials.json")).expect("remove");
        let error = bundle_at(&fixture.root).expect_err("must stop").to_string();
        assert!(error.contains("trials.json"), "{error}");
    }

    /// A use that lists one trial twice loses the second copy with a warning,
    /// and the trial is counted once.
    #[test]
    fn a_trial_listed_twice_warns_and_is_counted_once() {
        let fixture = fixture(
            "duplicate",
            use_of("test-use", &[NCT_READ, NCT_READ]),
            &[(NCT_READ, Some(shut_ten()))],
        );
        let (table, warnings) = bundle_with_warnings(&fixture.root).expect("bundle");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("test-use"), "{warnings:?}");
        assert!(warnings[0].contains(NCT_READ), "{warnings:?}");
        assert!(warnings[0].contains("twice"), "{warnings:?}");
        let bundle = bundle(&fixture.root);
        let counts = &bundle["uses"][0]["counts"];
        assert_eq!(counts["trials_listed"], 1);
        assert_eq!(counts["trials_read"], 1);
        assert_eq!(bundle["uses"][0]["trials"].as_array().unwrap().len(), 1);
        // The one surviving trial is in the table once, and it is read.
        assert_eq!(table.matches(NCT_READ).count(), 1, "{table}");
        assert!(table.contains("1/1"), "{table}");
    }

    /// Two fixtures of the same name made at the same time stand in two
    /// folders: each keeps its own files and neither is lost.
    #[test]
    fn two_fixtures_of_one_name_do_not_collide() {
        let first = fixture(
            "same-name",
            use_of("first-use", &[NCT_READ]),
            &[(NCT_READ, Some(shut_ten()))],
        );
        let second = fixture(
            "same-name",
            use_of("second-use", &[NCT_READ]),
            &[(NCT_READ, Some(shut_ten()))],
        );
        assert_ne!(first.root, second.root, "two fixtures shared one folder");
        assert!(first.root.join("data/drugs.json").exists());
        assert!(second.root.join("data/drugs.json").exists());
        // Each folder holds only its own use, so neither wrote over the other.
        let first_text = std::fs::read_to_string(first.root.join("data/drugs.json")).unwrap();
        let second_text = std::fs::read_to_string(second.root.join("data/drugs.json")).unwrap();
        assert!(first_text.contains("first-use") && !first_text.contains("second-use"));
        assert!(second_text.contains("second-use") && !second_text.contains("first-use"));
        bundle_at(&first.root).expect("bundled at once");
        bundle_at(&second.root).expect("bundled at once");
        assert_eq!(bundle(&first.root)["uses"][0]["id"], "first-use");
        assert_eq!(bundle(&second.root)["uses"][0]["id"], "second-use");
    }

    #[test]
    fn weighted_people_print_with_thousands_commas() {
        assert_eq!(people(0.), "0");
        assert_eq!(people(999.), "999");
        assert_eq!(people(1000.), "1,000");
        assert_eq!(people(1234567.), "1,234,567");
    }

    #[test]
    fn shares_print_as_percentages_with_one_decimal() {
        assert_eq!(pct(Some(0.)), "0.0%");
        assert_eq!(pct(Some(0.25)), "25.0%");
        assert_eq!(pct(Some(0.12345)), "12.3%");
        assert_eq!(pct(Some(1.)), "100.0%");
        assert_eq!(pct(None), "n/a");
    }
}
