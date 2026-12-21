mod numbers;

use std::{fs, path::Path};

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use shutout_engine::{Expression, People, Side, Verdict};
use unicode_normalization::UnicodeNormalization;

use crate::{facts, read_json};

#[derive(Deserialize)]
struct Reading {
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    id: Option<String>,
    item: Option<String>,
    #[serde(default)]
    side: String,
    #[serde(default)]
    expr: String,
    #[serde(default)]
    quotes: Vec<Quote>,
}

#[derive(Deserialize)]
struct Quote {
    #[serde(default)]
    text: String,
    #[serde(default)]
    page: usize,
}

impl Rule {
    fn name(&self, index: usize) -> String {
        self.id
            .clone()
            .or_else(|| self.item.clone())
            .unwrap_or_else(|| (index + 1).to_string())
    }

    fn side(&self) -> Result<Side> {
        match self.side.as_str() {
            "admit" => Ok(Side::Admit),
            "refuse" => Ok(Side::Refuse),
            _ => bail!("invalid side '{}'", self.side),
        }
    }
}

#[derive(Serialize)]
struct Finding {
    rule_id: String,
    rule_index: usize,
    failures: Vec<String>,
    warnings: Vec<String>,
}

pub(super) fn compact(text: &str) -> String {
    text.nfkc().filter(|c| !c.is_whitespace()).collect()
}

/// The names a `takes` atom uses that do not stand in the rule's quotes.
///
/// A name must appear in the quoted text, ignoring case and spacing, the same
/// way a number must come from the quotes.
fn unquoted_names(expr: &Expression, quotes: &[String]) -> Vec<String> {
    let quoted = quotes
        .iter()
        .map(|quote| compact(&quote.to_lowercase()))
        .collect::<Vec<_>>();
    expr.taken_names()
        .into_iter()
        .filter(|name| {
            let wanted = compact(name);
            !quoted.iter().any(|text| text.contains(&wanted))
        })
        .map(|name| format!("takes name '{name}' is absent from the quotes"))
        .collect()
}

pub fn check(reading: &Path, text: &Path) -> Result<()> {
    let rules = read_json::<Reading>(reading)?.rules;
    let pages = read_json::<Vec<String>>(text)?
        .iter()
        .map(|page| compact(page))
        .collect::<Vec<_>>();
    let facts = facts()?;
    let people = People::parse(&fs::read_to_string("data/people.json")?, &facts)
        .map_err(anyhow::Error::msg)?;
    let findings = findings(&rules, &pages, &facts, &people)?;
    let failed = findings
        .iter()
        .filter(|rule| !rule.failures.is_empty())
        .count();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({ "failed": failed, "rules": findings }))?
    );
    if failed == 0 {
        Ok(())
    } else {
        bail!("{failed} rules failed")
    }
}

/// One finding per rule, in order, over already-compacted pages.
fn findings(
    rules: &[Rule],
    pages: &[String],
    facts: &[shutout_engine::Fact],
    people: &People,
) -> Result<Vec<Finding>> {
    let number_lexer = numbers::Lexer::new()?;
    Ok(rules
        .par_iter()
        .enumerate()
        .map(|(index, rule)| {
            let mut findings = Finding {
                rule_id: rule.name(index),
                rule_index: index,
                failures: Vec::new(),
                warnings: Vec::new(),
            };
            if rule.quotes.is_empty() {
                findings.failures.push("no quotes".into());
            }
            for (index, quote) in rule.quotes.iter().enumerate() {
                let wanted = compact(&quote.text);
                let found = quote
                    .page
                    .checked_sub(1)
                    .and_then(|p| pages.get(p))
                    .is_some_and(|page| {
                        !wanted.is_empty()
                            && (page.contains(&wanted)
                                || pages
                                    .get(quote.page)
                                    .is_some_and(|next| next.contains(&wanted)))
                    });
                if !found {
                    findings.failures.push(format!(
                        "quote {} absent on page {} and the next page",
                        index + 1,
                        quote.page
                    ));
                }
            }
            let side = rule
                .side()
                .map_err(|e| findings.failures.push(e.to_string()))
                .ok();
            match Expression::parse(&rule.expr, facts) {
                Err(error) => findings.failures.push(error),
                Ok(expr) => {
                    let numbers = rule
                        .quotes
                        .iter()
                        .flat_map(|quote| number_lexer.values(&quote.text))
                        .collect::<Vec<_>>();
                    for number in expr.numbers() {
                        if !number.count_threshold && !numbers.contains(&number.value) {
                            findings
                                .failures
                                .push(format!("{} is absent from the quotes", number.value));
                        }
                    }
                    let quotes = rule
                        .quotes
                        .iter()
                        .map(|quote| quote.text.clone())
                        .collect::<Vec<_>>();
                    findings.failures.extend(unquoted_names(&expr, &quotes));
                    if let Some(side) = side.filter(|_| !people.is_empty()) {
                        let verdict = side.verdict(people.truth(&expr, 0));
                        if (1..people.len())
                            .all(|row| side.verdict(people.truth(&expr, row)) == verdict)
                        {
                            findings
                                .warnings
                                .push(format!("every survey person has verdict {verdict:?}"));
                        }
                    }
                }
            }
            findings
        })
        .collect::<Vec<_>>())
}

#[derive(Serialize)]
struct Pair {
    a: String,
    b: String,
    a_index: usize,
    b_index: usize,
    n: usize,
    same: Option<f64>,
    clash: Option<f64>,
    one_fog: Option<f64>,
}

pub fn compare(a: &Path, b: &Path) -> Result<()> {
    let a = read_json::<Reading>(a)?.rules;
    let b = read_json::<Reading>(b)?.rules;
    let facts = facts()?;
    let get_exprs = |rules: &[Rule]| -> Result<Vec<_>> {
        rules
            .iter()
            .enumerate()
            .map(|(index, rule)| {
                let expr = Expression::parse(&rule.expr, &facts)
                    .map_err(anyhow::Error::msg)
                    .with_context(|| rule.name(index))?;
                Ok((expr, rule.side()?))
            })
            .collect()
    };
    let ae = get_exprs(&a)?;
    let be = get_exprs(&b)?;
    let source = fs::read_to_string("data/people.json")?;
    let people = People::parse(&source, &facts).map_err(anyhow::Error::msg)?;
    #[derive(Deserialize)]
    struct Weights {
        weight: Vec<f64>,
    }
    let Weights { weight } = serde_json::from_str(&source)?;
    let links = matches(&a, &b);
    let total: f64 = weight.iter().sum();
    let share = |weight: f64| (people.len() >= 30 && total > 0.).then(|| weight / total);
    let pairs = links
        .par_iter()
        .map(|&(i, j)| {
            let (a_expr, a_side) = &ae[i];
            let (b_expr, b_side) = &be[j];
            let (mut same, mut clash, mut one_fog) = (0., 0., 0.);
            for (row, &weight) in weight.iter().enumerate() {
                let a = a_side.verdict(people.truth(a_expr, row));
                let b = b_side.verdict(people.truth(b_expr, row));
                if a == b {
                    same += weight;
                } else if a == Verdict::Fog || b == Verdict::Fog {
                    one_fog += weight;
                } else {
                    clash += weight;
                }
            }
            Pair {
                a: a[i].name(i),
                b: b[j].name(j),
                a_index: i,
                b_index: j,
                n: people.len(),
                same: share(same),
                clash: share(clash),
                one_fog: share(one_fog),
            }
        })
        .collect::<Vec<_>>();
    let unpaired_a = a
        .iter()
        .enumerate()
        .filter(|(i, _)| !links.iter().any(|(j, _)| i == j))
        .map(|(index, rule)| (index, rule.name(index)))
        .collect::<Vec<_>>();
    let unpaired_b = b
        .iter()
        .enumerate()
        .filter(|(i, _)| !links.iter().any(|(_, j)| i == j))
        .map(|(index, rule)| (index, rule.name(index)))
        .collect::<Vec<_>>();
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({ "pairs": pairs, "unpaired_a": unpaired_a, "unpaired_b": unpaired_b })
        )?
    );
    Ok(())
}

fn matches(a: &[Rule], b: &[Rule]) -> Vec<(usize, usize)> {
    fn quotes(rules: &[Rule]) -> Vec<Vec<(usize, String)>> {
        rules
            .iter()
            .map(|rule| {
                rule.quotes
                    .iter()
                    .map(|quote| (quote.page, compact(&quote.text)))
                    .filter(|(_, quote)| !quote.is_empty())
                    .collect()
            })
            .collect()
    }
    let a = quotes(a);
    let b = quotes(b);
    let mut candidates = Vec::new();
    for (i, left) in a.iter().enumerate() {
        for (j, right) in b.iter().enumerate() {
            let score: usize = left
                .iter()
                .map(|(page, a)| {
                    right
                        .iter()
                        .filter(|(other, _)| page.abs_diff(*other) <= 1)
                        .map(|(_, b)| overlap(a, b))
                        .max()
                        .unwrap_or(0)
                })
                .sum();
            if score > 0 {
                candidates.push((std::cmp::Reverse(score), i, j));
            }
        }
    }
    candidates.sort_unstable();
    let mut used_a = vec![false; a.len()];
    let mut used_b = vec![false; b.len()];
    let mut result = Vec::new();
    for (_, i, j) in candidates {
        if !used_a[i] && !used_b[j] {
            used_a[i] = true;
            used_b[j] = true;
            result.push((i, j));
        }
    }
    result.sort_unstable();
    result
}

fn overlap(a: &str, b: &str) -> usize {
    if a.contains(b) {
        return b.len();
    }
    if b.contains(a) {
        return a.len();
    }
    fn suffix_prefix(left: &str, right: &str) -> usize {
        left.char_indices()
            .map(|(i, _)| &left[i..])
            .take_while(|s| s.len() >= 12)
            .find(|s| right.starts_with(s))
            .map_or(0, str::len)
    }
    suffix_prefix(a, b).max(suffix_prefix(b, a))
}

#[cfg(test)]
mod tests {
    use super::{compact, findings, Quote, Rule};
    use shutout_engine::{Fact, FactType, People};

    fn facts() -> Vec<Fact> {
        vec![Fact {
            name: "age".into(),
            kind: FactType::Number,
            role: "body".into(),
        }]
    }

    fn people() -> People {
        let json = r#"{"n":1,"weight":[1],"facts":{"age":[40]}}"#;
        People::parse(json, &facts()).unwrap()
    }

    fn rule(expr: &str, quote: &str) -> Rule {
        Rule {
            id: Some("r".into()),
            item: None,
            side: "refuse".into(),
            expr: expr.into(),
            quotes: vec![Quote {
                text: quote.into(),
                page: 1,
            }],
        }
    }

    #[test]
    fn takes_names_must_stand_in_the_quotes() {
        let pages = vec![compact(
            "Do not use in people who take metformin or insulin glargine.",
        )];
        let good = [rule(
            r#"takes("Metformin", "insulin glargine")"#,
            "people who take metformin or insulin glargine",
        )];
        let passed = findings(&good, &pages, &facts(), &people()).unwrap();
        assert!(passed[0].failures.is_empty(), "{:?}", passed[0].failures);
        let bad = [rule(
            r#"takes("metformin", "warfarin")"#,
            "people who take metformin or insulin glargine",
        )];
        let failed = findings(&bad, &pages, &facts(), &people()).unwrap();
        assert_eq!(
            failed[0].failures,
            ["takes name 'warfarin' is absent from the quotes"]
        );
    }
}
