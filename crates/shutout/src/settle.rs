use std::{fs, path::Path};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shutout_engine::{kind_of, Expression, Fact, People};

use crate::reading::{compact, findings, matches, Reading, Rule};
use crate::{facts_from, read_json};

const A_DEFAULT: &str = "gemini-4-neon";
const B_DEFAULT: &str = "deepseek-1214";

/// How many `ask(...)` atoms the rule's expression holds; a reader who asks
/// more questions leans on fewer guesses.
fn asks(expr: &str, facts: &[Fact]) -> usize {
    Expression::parse(expr, facts)
        .map(|parsed| parsed.ask_atoms())
        .unwrap_or(0)
}

/// The JSON of one rule as a third reader sees it: no reader, no id.
fn rule_value(rule: &Rule) -> Value {
    let mut rule = rule.clone();
    rule.id = None;
    serde_json::to_value(rule).unwrap_or(Value::Null)
}

fn quote_value(quote: &crate::reading::Quote) -> Value {
    serde_json::json!({ "text": quote.text, "page": quote.page })
}

/// Where a rule stands in the text: the page and the offset of each of its
/// quotes that can be found, in the compacted page text, sorted. The first
/// entry is the place of the rule's first quote; the rest break ties between
/// rules that open with the same words.
fn position(pages: &[String], rule: &Rule) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for quote in &rule.quotes {
        let wanted = compact(&quote.text);
        if wanted.is_empty() {
            continue;
        }
        let page = quote.page.max(1);
        for text_page in [page, page + 1] {
            let Some(text) = pages.get(text_page - 1) else {
                continue;
            };
            let Some(offset) = text.find(&wanted) else {
                continue;
            };
            found.push((text_page, offset));
            break;
        }
    }
    found.sort_unstable();
    match found.is_empty() {
        true => vec![(
            rule.quotes
                .iter()
                .map(|quote| quote.page)
                .min()
                .unwrap_or(usize::MAX),
            usize::MAX,
        )],
        false => found,
    }
}

/// The protocol pages of one trial: the page range and the masked words from
/// `data/trials.json`, masked then compacted. Pages outside the range are
/// emptied, so a quote outside the range fails `check`.
fn protocol(root: &Path, nct: &str, trials: &Value) -> Result<Vec<String>> {
    let path = root.join(format!(".cache/protocols/{nct}.pages.json"));
    let pages: Vec<String> = read_json(&path)?;
    let info = trials.get(nct);
    let masks = info
        .and_then(|trial| trial.get("mask"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let range = info
        .and_then(|trial| trial.get("pages"))
        .and_then(Value::as_array)
        .and_then(|list| {
            let from = list.first()?.as_u64()? as usize;
            let to = list.get(1)?.as_u64()? as usize;
            Some((from, to))
        });
    let masks = masks
        .iter()
        .map(|word| {
            regex::RegexBuilder::new(&regex::escape(word))
                .case_insensitive(true)
                .build()
                .map_err(anyhow::Error::msg)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(pages
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let number = index + 1;
            if range.is_some_and(|(from, to)| number < from || number > to) {
                return String::new();
            }
            let mut text = page.clone();
            for mask in &masks {
                text = mask.replace_all(&text, "[NAME]").into_owned();
            }
            compact(&text)
        })
        .collect())
}

/// `{facts}` as the reading prompt builds it: `- name (unit or yes/no): means`.
fn facts_text(facts_file: &Value) -> Result<String> {
    let list = facts_file["facts"]
        .as_array()
        .context("data/facts.json has no facts")?;
    let mut lines = Vec::new();
    for fact in list {
        let name = fact["name"].as_str().context("a fact has no name")?;
        let means = fact["means"].as_str().unwrap_or("");
        let kind = match fact["type"].as_str() {
            Some("number") => fact["unit"].as_str().unwrap_or("number"),
            _ => "yes/no",
        };
        lines.push(format!("- {name} ({kind}): {means}"));
    }
    Ok(lines.join("\n"))
}

/// `{quotes_with_page}`: each quote as `p. N: "text"`, by page, no repeats.
fn quotes_with_page(rules: &[&Rule]) -> String {
    let mut quotes: Vec<(usize, String)> = Vec::new();
    for rule in rules {
        for quote in &rule.quotes {
            let text = quote.text.trim().to_owned();
            if text.is_empty() || quotes.contains(&(quote.page, text.clone())) {
                continue;
            }
            quotes.push((quote.page, text));
        }
    }
    quotes.sort_by_key(|(page, _)| *page);
    quotes
        .iter()
        .map(|(page, text)| format!("p. {page}: \"{text}\""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// True when reading a's rule goes second, decided by a hash of the NCT and
/// the item number: the same pair always comes out in the same order, in
/// every run and on every machine.
fn seeded_swap(nct: &str, nn: &str) -> bool {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in format!("{nct}-{nn}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    // Stir the low bits, which a plain FNV hash leaves weak.
    hash = (hash ^ (hash >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash = (hash ^ (hash >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    (hash >> 33) & 1 == 1
}

#[derive(Serialize, Deserialize)]
struct Plan {
    nct: String,
    a: String,
    b: String,
    n: usize,
    agreement: Option<f64>,
    agreed: Vec<AgreedItem>,
    disputed: Vec<DisputedItem>,
}

#[derive(Serialize, Deserialize)]
struct AgreedItem {
    source: String,
    a_index: usize,
    b_index: usize,
    rule: Value,
}

#[derive(Serialize, Deserialize)]
struct DisputedItem {
    nn: String,
    why: String,
    a_index: Option<usize>,
    b_index: Option<usize>,
    a: Option<Value>,
    b: Option<Value>,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub agreed: usize,
    pub disputed: usize,
    pub only_a: usize,
    pub only_b: usize,
    pub n: usize,
    pub agreement: Option<f64>,
}

struct Pair {
    a: Option<usize>,
    b: Option<usize>,
    agreed: bool,
    why: String,
    key: Vec<(usize, usize)>,
}

pub fn prepare(nct: &str, a: &str, b: &str) -> Result<()> {
    let summary = prepare_at(Path::new("."), nct, a, b)?;
    println!("{nct}  two readings compared");
    println!("  agreed      {:>4}", summary.agreed);
    println!("  disputed    {:>4}", summary.disputed);
    println!("    only a    {:>4}", summary.only_a);
    println!("    only b    {:>4}", summary.only_b);
    match summary.agreement {
        Some(share) => println!(
            "  agreement   {:>5.1}%  of person-verdicts, {} people",
            share * 100.,
            summary.n
        ),
        None => println!("  agreement     none, {} people (under 30)", summary.n),
    }
    println!("  prompts in data/settle/{nct}/");
    Ok(())
}

/// Step 1: read both readings, check them, pair them, and write the prompt
/// file of every disputed item and `plan.json`.
pub fn prepare_at(root: &Path, nct: &str, a_reader: &str, b_reader: &str) -> Result<Summary> {
    let a_reader = match a_reader.is_empty() {
        true => A_DEFAULT.to_owned(),
        false => a_reader.to_owned(),
    };
    let b_reader = match b_reader.is_empty() {
        true => B_DEFAULT.to_owned(),
        false => b_reader.to_owned(),
    };
    let facts_file: Value = read_json(&root.join("data/facts.json"))?;
    let facts = facts_from(&root.join("data/facts.json"))?;
    let people_source = fs::read_to_string(root.join("data/people.json"))?;
    let people = People::parse(&people_source, &facts).map_err(anyhow::Error::msg)?;
    #[derive(Deserialize)]
    struct Weights {
        weight: Vec<f64>,
    }
    let Weights { weight } = serde_json::from_str(&people_source)?;
    let total: f64 = weight.iter().sum();
    let trials: Value = read_json(&root.join("data/trials.json"))?;
    let pages = protocol(root, nct, &trials)?;
    let read = |reader: &str| -> Result<Vec<Rule>> {
        let path = root.join(format!("data/readings/{nct}.{reader}.json"));
        let reading: Reading = read_json(&path)?;
        Ok(reading.rules)
    };
    let a = read(&a_reader)?;
    let b = read(&b_reader)?;
    let fa = findings(&a, &pages, &facts, &people)?;
    let fb = findings(&b, &pages, &facts, &people)?;
    let links = matches(&a, &b);

    let mut items = Vec::<Pair>::new();
    let mut verdicts = 0.;
    let mut same_weight = 0.;
    for &(i, j) in &links {
        let (left, right) = (&a[i], &b[j]);
        let key = [position(&pages, left), position(&pages, right)]
            .into_iter()
            .min()
            .expect("a pair holds two rules");
        let mut why = Vec::new();
        if !fa[i].failures.is_empty() {
            why.push(format!(
                "reading a failed check: {}",
                why_text(&fa[i].failures)
            ));
        }
        if !fb[j].failures.is_empty() {
            why.push(format!(
                "reading b failed check: {}",
                why_text(&fb[j].failures)
            ));
        }
        if left
            .side()
            .ok()
            .zip(right.side().ok())
            .is_some_and(|(x, y)| x != y)
        {
            why.push("the two sides differ".to_owned());
        }
        let mut agreed = false;
        let drawn = (
            Expression::parse(&left.expr, &facts)
                .ok()
                .zip(left.side().ok()),
            Expression::parse(&right.expr, &facts)
                .ok()
                .zip(right.side().ok()),
        );
        match drawn {
            (Some((a_expr, a_side)), Some((b_expr, b_side))) => {
                let (mut same, mut differ) = (0., 0.);
                for (row, &w) in weight.iter().enumerate() {
                    if a_side.verdict(people.truth(&a_expr, row))
                        == b_side.verdict(people.truth(&b_expr, row))
                    {
                        same += w;
                    } else {
                        differ += w;
                    }
                }
                verdicts += total;
                same_weight += same;
                if differ == 0. {
                    agreed = why.is_empty();
                } else {
                    let share = differ / total.max(f64::MIN_POSITIVE);
                    why.push(format!("the verdicts differ for {share:.3} of people"));
                }
            }
            _ => why.push("an expression does not parse".to_owned()),
        }
        items.push(Pair {
            a: Some(i),
            b: Some(j),
            agreed,
            why: if agreed {
                String::new()
            } else {
                why.join("; ")
            },
            key,
        });
    }
    for (i, rule) in a.iter().enumerate() {
        if links.iter().any(|&(left, _)| left == i) {
            continue;
        }
        items.push(Pair {
            a: Some(i),
            b: None,
            agreed: false,
            why: "reading a only: reading b found no such rule".to_owned(),
            key: position(&pages, rule),
        });
    }
    for (j, rule) in b.iter().enumerate() {
        if links.iter().any(|&(_, right)| right == j) {
            continue;
        }
        items.push(Pair {
            a: None,
            b: Some(j),
            agreed: false,
            why: "reading b only: reading a found no such rule".to_owned(),
            key: position(&pages, rule),
        });
    }
    items.sort_by(|left, right| left.key.cmp(&right.key));

    let template = fs::read_to_string(root.join("data/prompts/settle.md"))
        .context("reading data/prompts/settle.md")?;
    let facts_line = facts_text(&facts_file)?;
    let out = root.join(format!("data/settle/{nct}"));
    fs::create_dir_all(&out)?;
    for entry in fs::read_dir(&out)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".prompt.txt"))
        {
            fs::remove_file(path)?;
        }
    }

    let mut plan = Plan {
        nct: nct.to_owned(),
        a: a_reader,
        b: b_reader,
        n: people.len(),
        agreement: (people.len() >= 30 && verdicts > 0.).then(|| same_weight / verdicts),
        agreed: Vec::new(),
        disputed: Vec::new(),
    };
    let mut summary = Summary {
        agreed: 0,
        disputed: 0,
        only_a: 0,
        only_b: 0,
        n: people.len(),
        agreement: plan.agreement,
    };
    for item in items {
        if item.agreed {
            let (i, j) = (item.a.unwrap_or(0), item.b.unwrap_or(0));
            let (left, right) = (&a[i], &b[j]);
            // More `ask(...)` detail wins; a tie goes to reading a.
            let (source, rule) = match asks(&left.expr, &facts) >= asks(&right.expr, &facts) {
                true => ("a", left),
                false => ("b", right),
            };
            summary.agreed += 1;
            plan.agreed.push(AgreedItem {
                source: source.into(),
                a_index: i,
                b_index: j,
                rule: rule_value(rule),
            });
            continue;
        }
        let nn = format!("{:02}", plan.disputed.len() + 1);
        summary.disputed += 1;
        let (left, right) = (item.a.map(|i| &a[i]), item.b.map(|j| &b[j]));
        match (left, right) {
            (Some(_), None) => summary.only_a += 1,
            (None, Some(_)) => summary.only_b += 1,
            _ => {}
        }
        let quotes = left
            .into_iter()
            .chain(right.iter().copied())
            .collect::<Vec<_>>();
        let missing = "the other reader found no such rule";
        let a_text = match left {
            Some(rule) => serde_json::to_string_pretty(&rule_value(rule))?,
            None => missing.to_owned(),
        };
        let b_text = match right {
            Some(rule) => serde_json::to_string_pretty(&rule_value(rule))?,
            None => missing.to_owned(),
        };
        let (first, second) = match seeded_swap(nct, &nn) {
            true => (b_text, a_text),
            false => (a_text, b_text),
        };
        let mut prompt = template.clone();
        for (slot, text) in [
            ("{facts}", facts_line.clone()),
            ("{quotes_with_page}", quotes_with_page(&quotes)),
            ("{reading_a}", first),
            ("{reading_b}", second),
        ] {
            prompt = prompt.replace(slot, &text);
        }
        fs::write(out.join(format!("{nn}.prompt.txt")), prompt)?;
        plan.disputed.push(DisputedItem {
            nn,
            why: item.why,
            a_index: item.a,
            b_index: item.b,
            a: left.map(rule_value),
            b: right.map(rule_value),
        });
    }
    fs::write(
        out.join("plan.json"),
        format!("{}\n", serde_json::to_string_pretty(&plan)?),
    )?;
    Ok(summary)
}

/// A short list of failures for the record.
fn why_text(failures: &[String]) -> String {
    let shown = failures.iter().take(2).cloned().collect::<Vec<_>>();
    let extra = failures.len().saturating_sub(shown.len());
    match extra {
        0 => shown.join("; "),
        _ => format!("{}; and {extra} more", shown.join("; ")),
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub rules: usize,
    pub both: usize,
    pub third: usize,
    pub open: usize,
}

struct Final {
    rule: Rule,
    settled_by: &'static str,
    open_reason: Option<String>,
    key: Vec<(usize, usize)>,
}

/// The JSON object inside the model's raw text, ignoring anything around it.
/// An empty `{}` is not an answer, so the search goes on past it.
fn answer_object(text: &str) -> Option<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(text.trim()) {
        if value.as_object().is_some_and(|object| !object.is_empty()) {
            return Some(value);
        }
    }
    for (index, ch) in text.char_indices() {
        if ch != '{' {
            continue;
        }
        let mut stream = serde_json::Deserializer::from_str(&text[index..]).into_iter::<Value>();
        if let Some(Ok(value)) = stream.next() {
            if value.as_object().is_some_and(|object| !object.is_empty()) {
                return Some(value);
            }
        }
    }
    None
}

/// The target facts of the drug use that lists this trial.
fn target_facts(root: &Path, nct: &str) -> Result<Vec<String>> {
    let drugs: Value = read_json(&root.join("data/drugs.json"))?;
    for use_ in drugs["uses"].as_array().into_iter().flatten() {
        let listed = use_["trials"]
            .as_array()
            .is_some_and(|trials| trials.iter().any(|trial| trial.as_str() == Some(nct)));
        if listed {
            return Ok(use_["target_facts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect());
        }
    }
    Ok(Vec::new())
}

pub fn apply(nct: &str) -> Result<()> {
    let counts = apply_at(Path::new("."), nct)?;
    println!("{nct}  rules settled");
    println!("  both        {:>4}", counts.both);
    println!("  third       {:>4}", counts.third);
    println!("  open        {:>4}", counts.open);
    println!(
        "  rules       {:>4}  in data/rules/{nct}.json",
        counts.rules
    );
    Ok(())
}

/// Step 2: read `plan.json` and the answers that exist, and write
/// `data/rules/<NCT>.json`.
pub fn apply_at(root: &Path, nct: &str) -> Result<Counts> {
    let dir = root.join(format!("data/settle/{nct}"));
    let plan_path = dir.join("plan.json");
    if !plan_path.try_exists()? {
        bail!(
            "{} is missing: run settle prepare {nct} first",
            plan_path.display()
        );
    }
    let plan: Plan = read_json(&plan_path)?;
    let facts = facts_from(&root.join("data/facts.json"))?;
    let people_source = fs::read_to_string(root.join("data/people.json"))?;
    let people = People::parse(&people_source, &facts).map_err(anyhow::Error::msg)?;
    let trials: Value = read_json(&root.join("data/trials.json"))?;
    let pages = protocol(root, nct, &trials)?;
    let targets = target_facts(root, nct)?;

    // Every answer file that exists, by item number.
    let mut answers = Vec::<(String, Option<String>)>::new();
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some(nn) = name.strip_suffix(".answer.json") {
            // An answer that cannot be read is a missing answer, not an error.
            answers.push((nn.to_owned(), fs::read_to_string(&path).ok()));
        }
    }
    answers.sort();

    let mut finals = Vec::<Final>::new();
    let mut counts = Counts::default();

    let draft = |value: Option<&Value>| -> Option<Rule> {
        let value = value?;
        serde_json::from_value::<Rule>(value.clone()).ok()
    };
    for item in &plan.agreed {
        let Some(rule) = draft(Some(&item.rule)) else {
            bail!("data/settle/{nct}/plan.json: an agreed item holds no readable rule");
        };
        counts.both += 1;
        finals.push(Final {
            key: position(&pages, &rule),
            rule,
            settled_by: "both",
            open_reason: None,
        });
    }
    for item in &plan.disputed {
        let a = draft(item.a.as_ref());
        let b = draft(item.b.as_ref());
        let answer = answers
            .iter()
            .find(|(nn, _)| *nn == item.nn)
            .map(|(_, text)| text.clone());
        let mut rule: Option<Rule> = None;
        let mut reason = String::new();
        match answer {
            None => reason = "no answer was written for this item".to_owned(),
            Some(None) => reason = "the answer file could not be read".to_owned(),
            Some(Some(text)) => match answer_object(&text) {
                None => reason = "the answer holds no JSON object".to_owned(),
                Some(value) => {
                    if let Some(open) = value.get("open") {
                        reason = open
                            .as_str()
                            .unwrap_or("the third reader said this cannot be settled")
                            .to_owned();
                    } else {
                        let given = value.get("rule").cloned().unwrap_or(value);
                        match serde_json::from_value::<Rule>(given) {
                            Err(_) => {
                                reason = "the answer's rule is not in reading form".to_owned()
                            }
                            Ok(given) => {
                                let failures = findings(
                                    std::slice::from_ref(&given),
                                    &pages,
                                    &facts,
                                    &people,
                                )?
                                .remove(0)
                                .failures;
                                match failures.is_empty() {
                                    true => rule = Some(given),
                                    false => {
                                        reason = format!(
                                            "the third reader's rule failed check: {}",
                                            why_text(&failures)
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            },
        }
        if let Some(mut given) = rule {
            given.id = None;
            counts.third += 1;
            finals.push(Final {
                key: position(&pages, &given),
                rule: given,
                settled_by: "third",
                open_reason: None,
            });
            continue;
        }
        // Open: keep reading a's rule for the record, the door is forced to fog.
        let mut record = [a, b]
            .into_iter()
            .flatten()
            .find(|rule| Expression::parse(&rule.expr, &facts).is_ok())
            .unwrap_or_else(|| Rule {
                id: None,
                item: None,
                side: "refuse".into(),
                expr: "true".into(),
                label: None,
                topic: None,
                quotes: Vec::new(),
            });
        record.id = None;
        counts.open += 1;
        finals.push(Final {
            key: position(&pages, &record),
            rule: record,
            settled_by: "open",
            open_reason: Some(reason),
        });
    }

    finals.sort_by(|left, right| left.key.cmp(&right.key));
    let mut rules = Vec::with_capacity(finals.len());
    for (index, final_) in finals.iter().enumerate() {
        let side = final_.rule.side().unwrap_or(shutout_engine::Side::Refuse);
        let expr = Expression::parse(&final_.rule.expr, &facts)
            .unwrap_or_else(|_| Expression::parse("true", &facts).expect("true parses"));
        let kind = kind_of(side, &expr, &facts, &targets);
        let mut record = serde_json::Map::new();
        record.insert("id".into(), format!("{nct}-{:02}", index + 1).into());
        if let Some(item) = final_.rule.item.as_ref().filter(|item| !item.is_empty()) {
            record.insert("item".into(), item.clone().into());
        }
        record.insert("side".into(), final_.rule.side.clone().into());
        record.insert("expr".into(), final_.rule.expr.clone().into());
        record.insert(
            "label".into(),
            final_.rule.label.clone().unwrap_or_default().into(),
        );
        record.insert(
            "topic".into(),
            final_
                .rule
                .topic
                .clone()
                .unwrap_or_else(|| "other_illness".into())
                .into(),
        );
        record.insert(
            "quotes".into(),
            Value::Array(final_.rule.quotes.iter().map(quote_value).collect()),
        );
        record.insert("kind".into(), serde_json::to_value(kind)?);
        record.insert("settled_by".into(), final_.settled_by.into());
        if let Some(reason) = &final_.open_reason {
            record.insert("open_reason".into(), reason.clone().into());
        }
        rules.push(Value::Object(record));
    }
    counts.rules = rules.len();
    let out = root.join(format!("data/rules/{nct}.json"));
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&out, format!("{}\n", serde_json::to_string_pretty(&rules)?))?;
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::{json, Value};

    use super::{answer_object, apply_at, prepare_at, seeded_swap, Summary};

    const NCT: &str = "NCT00000001";
    const BMI_QUOTE: &str = "Have a body mass index (BMI) >= 30 kg/m2";
    const PAGE_1: &str = "5.1 Inclusion Criteria\n1. Have a body mass index (BMI) >= 30 kg/m2\n2. Be 18 years or older";
    const PAGE_2: &str = "5.2 Exclusion Criteria\n1. Have diabetes of any type\n2. Are pregnant";

    /// A small workspace of 40 people, two pages, a prompt and two readings.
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

    fn write(root: &Path, path: &str, text: &str) {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("dir");
        std::fs::write(full, text).expect("write");
    }

    /// Three facts: a number with a unit, a number with a unit, and a yes/no.
    fn facts_json() -> String {
        serde_json::to_string_pretty(&json!({ "facts": [
            { "name": "age", "type": "number", "unit": "years", "role": "body",
              "means": "age in years" },
            { "name": "bmi", "type": "number", "unit": "kg/m2", "role": "body",
              "means": "body mass index, measured" },
            { "name": "diabetes", "type": "bool", "role": "illness",
              "means": "told by a doctor" },
        ]}))
        .expect("json")
    }

    /// Even rows have a BMI of 32, odd rows 24.
    fn people_json(n: usize) -> String {
        let bmi = (0..n)
            .map(|row| json!(if row % 2 == 0 { 32. } else { 24. }))
            .collect::<Vec<_>>();
        let age = (0..n).map(|row| json!(20 + row % 50)).collect::<Vec<_>>();
        let diabetes = (0..n).map(|row| json!(row % 3 == 0)).collect::<Vec<_>>();
        serde_json::to_string(&json!({
            "n": n,
            "weight": vec![1; n],
            "facts": { "age": age, "bmi": bmi, "diabetes": diabetes },
            "drugs": [],
            "takes": [],
        }))
        .expect("json")
    }

    fn reading(rules: Value) -> String {
        serde_json::to_string_pretty(&json!({ "nct": NCT, "reader": "x", "rules": rules }))
            .expect("json")
    }

    fn fixture(name: &str, a: Value, b: Value) -> Fixture {
        let root = crate::fixture_dir("shutout-settle", name);
        write(&root, "data/facts.json", &facts_json());
        write(&root, "data/people.json", &people_json(40));
        write(
            &root,
            "data/trials.json",
            &serde_json::to_string(&json!({
                NCT: { "name": "TEST", "pages": [1, 2], "mask": ["Testdrug"] }
            }))
            .expect("json"),
        );
        write(
            &root,
            "data/drugs.json",
            &serde_json::to_string(&json!({ "uses": [{
                "id": "test-use", "for_expr": "bmi >= 30",
                "target_facts": ["bmi"], "trials": [NCT]
            }]}))
            .expect("json"),
        );
        let page_1 = format!("{PAGE_1}\nTestdrug is not for everyone.\n");
        write(
            &root,
            &format!(".cache/protocols/{NCT}.pages.json"),
            &serde_json::to_string(&json!([page_1, PAGE_2])).expect("json"),
        );
        write(
            &root,
            "data/prompts/settle.md",
            "FACTS:\n{facts}\n\nTHE WORDS\n{quotes_with_page}\n\nREADING 1\n{reading_a}\n\nREADING 2\n{reading_b}\n",
        );
        write(&root, &format!("data/readings/{NCT}.a.json"), &reading(a));
        write(&root, &format!("data/readings/{NCT}.b.json"), &reading(b));
        Fixture { root }
    }

    fn prompt(root: &Path, nn: &str) -> String {
        std::fs::read_to_string(root.join(format!("data/settle/{NCT}/{nn}.prompt.txt")))
            .expect("prompt")
    }

    fn plan(root: &Path) -> Value {
        let text = std::fs::read_to_string(root.join(format!("data/settle/{NCT}/plan.json")))
            .expect("plan");
        serde_json::from_str(&text).expect("plan json")
    }

    fn answer(root: &Path, nn: &str, text: &str) {
        write(root, &format!("data/settle/{NCT}/{nn}.answer.json"), text);
    }

    fn rules(root: &Path) -> Vec<Value> {
        let text = std::fs::read_to_string(root.join(format!("data/rules/{NCT}.json")))
            .expect("rules file");
        serde_json::from_str(&text).expect("rules json")
    }

    /// A rule of the fixture, always against the same page-1 quote.
    fn bmi_rule(expr: &str) -> Value {
        json!({ "item": "1", "side": "admit", "expr": expr, "label": "BMI high enough",
                "topic": "weight", "quotes": [{ "text": BMI_QUOTE, "page": 1 }] })
    }

    /// The words of paragraph 5.2, read as a refusal.
    fn diabetes_rule() -> Value {
        json!({ "item": "2", "side": "refuse", "expr": "diabetes", "label": "Has diabetes",
                "topic": "diabetes",
                "quotes": [{ "text": "Have diabetes of any type", "page": 2 }] })
    }

    /// A rule that is always unknown for every person in the survey.
    const UNKNOWN_BMI: &str = r#"ask("Is your BMI above the limit?")"#;

    fn prepare(root: &Path) -> Summary {
        prepare_at(root, NCT, "a", "b").expect("prepare")
    }

    #[test]
    fn the_prompt_carries_the_facts_the_quotes_and_both_readings() {
        let fixture = fixture(
            "prompt",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        let written = prompt(&fixture.root, "01");
        assert!(written.contains("- bmi (kg/m2): body mass index, measured"));
        assert!(written.contains("- diabetes (yes/no): told by a doctor"));
        assert!(written.contains(&format!("p. 1: \"{BMI_QUOTE}\"")));
        assert!(written.contains("\"bmi >= 30\""));
        assert!(written.contains("Is your BMI above the limit?"));
        // No reader is named anywhere in the prompt.
        assert!(!written.contains("gemini") && !written.contains("deepseek"));
    }

    #[test]
    fn an_agreed_pair_keeps_the_rule_with_more_ask_detail() {
        // Both are unknown for every person, so every verdict is the same fog;
        // b asks two questions and a asks one.
        let fixture = fixture(
            "agreed",
            json!([bmi_rule(UNKNOWN_BMI)]),
            json!([bmi_rule(&format!(
                r#"{UNKNOWN_BMI} and ask("Is it measured?")"#
            ))]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!((summary.agreed, summary.disputed), (1, 0));
        assert_eq!(summary.agreement, Some(1.0));
        let plan = plan(&fixture.root);
        assert_eq!(plan["agreed"][0]["source"], "b");
        assert_eq!(
            plan["agreed"][0]["rule"]["expr"],
            format!(r#"{UNKNOWN_BMI} and ask("Is it measured?")"#)
        );
        assert!(!fixture
            .root
            .join(format!("data/settle/{NCT}/01.prompt.txt"))
            .exists());

        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!(
            (counts.rules, counts.both, counts.third, counts.open),
            (1, 1, 0, 0)
        );
        let rules = rules(&fixture.root);
        assert_eq!(rules[0]["id"], format!("{NCT}-01"));
        assert_eq!(rules[0]["settled_by"], "both");
        assert_eq!(rules[0]["kind"], "who");
        assert!(rules[0].get("open_reason").is_none());
    }

    #[test]
    fn an_agreed_pair_takes_reading_a_when_the_ask_counts_tie() {
        let fixture = fixture(
            "agreed-tie",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule("not (bmi < 30)")]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.agreed, 1);
        let plan = plan(&fixture.root);
        assert_eq!(plan["agreed"][0]["source"], "a");
        assert_eq!(plan["agreed"][0]["rule"]["expr"], "bmi >= 30");
    }

    #[test]
    fn a_disputed_pair_is_settled_by_a_good_answer() {
        let fixture = fixture(
            "disputed",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule("bmi >= 33")]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!((summary.agreed, summary.disputed), (0, 1));
        assert_eq!(summary.agreement, Some(0.5));
        let plan = plan(&fixture.root);
        assert!(plan["disputed"][0]["why"]
            .as_str()
            .expect("why")
            .contains("verdicts differ"));

        answer(
            &fixture.root,
            "01",
            "Here is my answer:\n```json\n{\"why\": \"the words say 30\", \"rule\": {\"item\": \"1\", \"side\": \"admit\", \"expr\": \"bmi >= 30\", \"label\": \"BMI high enough\", \"topic\": \"weight\", \"quotes\": [{\"text\": \"Have a body mass index (BMI) >= 30 kg/m2\", \"page\": 1}]}}\n```\n",
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.both, counts.third, counts.open), (0, 1, 0));
        let rules = rules(&fixture.root);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0]["settled_by"], "third");
        assert_eq!(rules[0]["expr"], "bmi >= 30");
        // `bmi` is a target fact of the drug use, so the door is a stage door.
        assert_eq!(rules[0]["kind"], "stage");
        assert!(rules[0].get("open_reason").is_none());
    }

    #[test]
    fn an_answer_that_fails_check_becomes_open() {
        let fixture = fixture(
            "fails-check",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        // 33 stands in no quote, so the rule fails check.
        answer(
            &fixture.root,
            "01",
            r#"{"why": "x", "rule": {"item": "1", "side": "admit", "expr": "bmi >= 33", "label": "BMI high", "topic": "weight", "quotes": [{"text": "Have a body mass index (BMI) >= 30 kg/m2", "page": 1}]}}"#,
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open), (0, 1));
        let rules = rules(&fixture.root);
        // Reading a's expression is kept for the record and the door is open.
        assert_eq!(rules[0]["expr"], "bmi >= 30");
        assert_eq!(rules[0]["settled_by"], "open");
        let reason = rules[0]["open_reason"].as_str().expect("reason");
        assert!(reason.contains("failed check"), "{reason}");
        assert!(reason.contains("33"), "{reason}");
    }

    #[test]
    fn a_quote_off_its_page_fails_check_and_becomes_open() {
        let fixture = fixture(
            "off-page",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        // The words stand on page 1, and the answer puts them on page 2.
        answer(
            &fixture.root,
            "01",
            &json!({ "rule": { "item": "1", "side": "admit", "expr": "bmi >= 30",
                "label": "BMI high", "topic": "weight",
                "quotes": [{ "text": BMI_QUOTE, "page": 2 }] } })
            .to_string(),
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open), (0, 1));
        assert!(rules(&fixture.root)[0]["open_reason"]
            .as_str()
            .expect("reason")
            .contains("absent on page 2"));
    }

    #[test]
    fn an_open_answer_becomes_open() {
        let fixture = fixture(
            "open",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        answer(
            &fixture.root,
            "01",
            r#"{"open": "these words are not an entry rule"}"#,
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open), (0, 1));
        let rules = rules(&fixture.root);
        assert_eq!(rules[0]["settled_by"], "open");
        assert_eq!(rules[0]["expr"], "bmi >= 30");
        assert_eq!(rules[0]["open_reason"], "these words are not an entry rule");
    }

    #[test]
    fn a_missing_or_unparsable_answer_becomes_open() {
        let fixture = fixture(
            "no-answer",
            json!([bmi_rule("bmi >= 30"), diabetes_rule()]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 2);
        // Item 01 has no answer file at all; item 02 has prose and no JSON.
        answer(&fixture.root, "02", "I could not decide this one.");
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open), (0, 2));
        let rules = rules(&fixture.root);
        assert_eq!(
            rules[0]["open_reason"],
            "no answer was written for this item"
        );
        assert_eq!(rules[1]["open_reason"], "the answer holds no JSON object");
        assert_eq!(rules[1]["expr"], "diabetes");
    }

    #[test]
    fn a_rule_found_by_one_reader_asks_about_the_missing_reading() {
        let fixture = fixture(
            "only-one",
            json!([bmi_rule("bmi >= 30"), diabetes_rule()]),
            json!([bmi_rule("bmi >= 30")]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!((summary.agreed, summary.disputed), (1, 1));
        assert_eq!((summary.only_a, summary.only_b), (1, 0));
        let written = prompt(&fixture.root, "01");
        assert_eq!(
            written
                .matches("the other reader found no such rule")
                .count(),
            1
        );
        assert!(written.contains("Have diabetes of any type"));
        let plan = plan(&fixture.root);
        assert!(plan["disputed"][0]["a"].is_object());
        assert!(plan["disputed"][0]["b"].is_null());
        assert!(plan["disputed"][0]["why"]
            .as_str()
            .expect("why")
            .contains("reading a only"));

        // Without an answer the item is open and reading a's rule is kept.
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.both, counts.third, counts.open), (1, 0, 1));
        let rules = rules(&fixture.root);
        let open_rule = rules
            .iter()
            .find(|rule| rule["settled_by"] == "open")
            .expect("open rule");
        assert_eq!(open_rule["expr"], "diabetes");
        assert_eq!(open_rule["kind"], "who");
        assert_eq!(open_rule["id"], format!("{NCT}-02"));
    }

    #[test]
    fn rules_are_ordered_by_page_then_by_place_in_the_text_and_numbered() {
        let age_rule = json!({ "item": "1b", "side": "admit", "expr": "age >= 18",
            "label": "Old enough", "topic": "age",
            "quotes": [{ "text": "Be 18 years or older", "page": 1 }] });
        let fixture = fixture(
            "order",
            json!([age_rule, bmi_rule("bmi >= 30"), diabetes_rule()]),
            json!([]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(
            (summary.agreed, summary.disputed, summary.only_a),
            (0, 3, 3)
        );
        apply_at(&fixture.root, NCT).expect("apply");
        let rules = rules(&fixture.root);
        assert_eq!(rules.len(), 3);
        // Page 1 first, in the order the words stand there; then page 2.
        assert_eq!(rules[0]["expr"], "bmi >= 30");
        assert_eq!(rules[1]["expr"], "age >= 18");
        assert_eq!(rules[2]["expr"], "diabetes");
        assert_eq!(rules[0]["id"], format!("{NCT}-01"));
        assert_eq!(rules[1]["id"], format!("{NCT}-02"));
        assert_eq!(rules[2]["id"], format!("{NCT}-03"));
        // `kind` comes from the code, never from a model: a target fact or an
        // admit rule demanding an illness is stage; a refusal is who.
        assert_eq!(rules[0]["kind"], "stage");
        assert_eq!(rules[1]["kind"], "who");
        assert_eq!(rules[2]["kind"], "who");
    }

    #[test]
    fn the_seeded_order_of_the_two_readings_is_stable_between_runs() {
        let a = json!([bmi_rule("bmi >= 30")]);
        let b = json!([bmi_rule(UNKNOWN_BMI)]);
        let first = fixture("seeded-1", a.clone(), b.clone());
        let second = fixture("seeded-2", a, b);
        prepare(&first.root);
        let once = prompt(&first.root, "01");
        prepare(&first.root);
        let twice = prompt(&first.root, "01");
        prepare(&second.root);
        let third = prompt(&second.root, "01");
        assert_eq!(once, twice, "the same copy must give the same order");
        assert_eq!(once, third, "another copy must give the same order");
        // Every item number lands the same way every time, and both slots are
        // filled.
        for nn in ["01", "02", "17"] {
            assert_eq!(seeded_swap(NCT, nn), seeded_swap(NCT, nn));
        }
        assert!(once.contains("READING 1") && once.contains("READING 2"));
    }

    /// Two fixtures made at the same time, of one name, stand in two folders:
    /// neither writes into the other's files.
    #[test]
    fn two_fixtures_of_one_name_do_not_collide() {
        let first = fixture(
            "same-name",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        let second = fixture(
            "same-name",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        assert_ne!(first.root, second.root, "two fixtures shared one folder");
        prepare(&first.root);
        prepare(&second.root);
        // A prompt each, in its own folder, and both stand.
        for root in [&first.root, &second.root] {
            assert!(root
                .join(format!("data/settle/{NCT}/01.prompt.txt"))
                .exists());
        }
        // Writing one fixture's plan leaves the other's alone.
        answer(&first.root, "01", r#"{"open": "not settled"}"#);
        apply_at(&first.root, NCT).expect("apply");
        assert!(!second
            .root
            .join(format!("data/settle/{NCT}/01.answer.json"))
            .exists());
        assert!(second
            .root
            .join(format!("data/settle/{NCT}/plan.json"))
            .exists());
        assert_eq!(rules(&first.root)[0]["settled_by"], "open");
    }

    #[test]
    fn an_answer_may_carry_its_rule_bare_or_wrapped() {
        assert_eq!(answer_object("no json here"), None);
        let wrapped =
            answer_object("```json\n{\"why\": \"w\", \"rule\": {\"expr\": \"bmi >= 30\"}}\n```")
                .expect("object");
        assert_eq!(wrapped["rule"]["expr"], "bmi >= 30");
        let bare = answer_object("{\"expr\": \"bmi >= 30\"}").expect("object");
        assert_eq!(bare["expr"], "bmi >= 30");
        let open = answer_object("{} {\"open\": \"not a rule\"}").expect("object");
        assert_eq!(open["open"], "not a rule");
    }
}
