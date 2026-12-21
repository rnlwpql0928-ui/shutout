mod numbers;

use std::{fs, path::Path};

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use shutout_engine::{Expression, People, Side, Verdict};
use unicode_normalization::UnicodeNormalization;

use crate::{facts, read_json};

#[derive(Deserialize)]
pub(crate) struct Reading {
    pub(crate) rules: Vec<Rule>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Rule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) item: Option<String>,
    #[serde(default)]
    pub(crate) side: String,
    #[serde(default)]
    pub(crate) expr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) topic: Option<String>,
    #[serde(default)]
    pub(crate) quotes: Vec<Quote>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Quote {
    #[serde(default)]
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) page: usize,
}

impl Rule {
    pub(crate) fn name(&self, index: usize) -> String {
        self.id
            .clone()
            .or_else(|| self.item.clone())
            .unwrap_or_else(|| (index + 1).to_string())
    }

    pub(crate) fn side(&self) -> Result<Side> {
        match self.side.as_str() {
            "admit" => Ok(Side::Admit),
            "refuse" => Ok(Side::Refuse),
            _ => bail!("invalid side '{}'", self.side),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Finding {
    pub(crate) rule_id: String,
    pub(crate) rule_index: usize,
    pub(crate) failures: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

pub(super) fn compact(text: &str) -> String {
    text.nfkc().filter(|c| !c.is_whitespace()).collect()
}

/// Lower case with NFKC and runs of spaces collapsed to one space.
fn spaced(text: &str) -> String {
    let text = text.nfkc().collect::<String>().to_lowercase();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when no letter continues a match that runs from `start` to `end`.
fn whole(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    !before.is_some_and(char::is_alphabetic) && !after.is_some_and(char::is_alphabetic)
}

/// True when `wanted` stands in `text` as whole words, never inside a longer
/// word: "carbon" stands in "calcium carbonate" and not in it as "carbonate".
fn stands_in(text: &str, wanted: &str) -> bool {
    if wanted.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(offset) = text[from..].find(wanted) {
        let start = from + offset;
        let end = start + wanted.len();
        if whole(text, start, end) {
            return true;
        }
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// True when one of the quotes names this medicine.
///
/// The name must stand as whole words after lower-casing and collapsing runs
/// of spaces. A name of more than one word also passes when the quote lost the
/// spaces inside it ("insulinglargine" for "insulin glargine"), because PDF
/// text loses spaces; it still never matches inside a longer word.
fn quoted_name(name: &str, quotes: &[String]) -> bool {
    let name = spaced(name);
    if name.is_empty() {
        return false;
    }
    let joined = match name.contains(' ') {
        true => compact(&name),
        false => String::new(),
    };
    quotes.iter().any(|quote| {
        let quote = spaced(quote);
        stands_in(&quote, &name) || (!joined.is_empty() && stands_in(&quote, &joined))
    })
}

/// The names a `takes` atom uses that do not stand in the rule's quotes.
///
/// A name must appear in the quoted text, ignoring case and spacing, the same
/// way a number must come from the quotes.
fn unquoted_names(expr: &Expression, quotes: &[String]) -> Vec<String> {
    expr.taken_names()
        .into_iter()
        .filter(|name| !quoted_name(name, quotes))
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

/// The C1 control characters a PDF puts in the text where a symbol-font sign
/// belongs: U+0095 stands for "≥" and U+0094 for "≤".
fn control(character: char) -> bool {
    matches!(character, '\u{80}'..='\u{9f}')
}

/// The signs a reader may type where the PDF holds an unreadable symbol.
const SIGNS: &[char] = &['•', '≥', '≤', '·', '◦', '▪', '‣', '⁃'];

/// Placeholder used when normalizing unreadable PDF symbol-font bytes so a
/// comparison sign in the quote ("≥90%") can only match an unreadable symbol
/// at the exact same position on the page, never "<90%" or "90%".
const UNREADABLE_SLOT: char = '\u{FFFD}';

/// One page with every unreadable C1 symbol-font byte replaced by a placeholder.
fn mask_unreadable(page: &str) -> String {
    page.chars()
        .map(|character| {
            if control(character) || SIGNS.contains(&character) {
                UNREADABLE_SLOT
            } else {
                character
            }
        })
        .collect()
}

/// A quote with every sign a reader may have typed where the PDF held a C1
/// control character replaced by the same placeholder.
fn mask_signs(quote: &str) -> String {
    quote
        .chars()
        .map(|sign| {
            if SIGNS.contains(&sign) {
                UNREADABLE_SLOT
            } else {
                sign
            }
        })
        .collect()
}

/// One page with every unreadable C1 symbol-font byte removed (for readers who
/// copy around an invisible C1 byte without substituting a sign).
fn drop_control(page: &str) -> String {
    page.chars()
        .filter(|character| !control(*character))
        .collect()
}

/// True when the target page or the page after it actually holds a C1 control
/// character (so a symbol-font substitution is plausible).
fn has_control_on(pages: &[String], page: usize) -> bool {
    page.checked_sub(1)
        .and_then(|index| pages.get(index))
        .is_some_and(|text| {
            text.chars().any(control)
                || pages
                    .get(page)
                    .is_some_and(|next| next.chars().any(control))
        })
}

/// True when the compacted quote stands on that page or the page after it.
fn stands_on(pages: &[String], page: usize, wanted: &str) -> bool {
    if wanted.is_empty() {
        return false;
    }
    page.checked_sub(1)
        .and_then(|index| pages.get(index))
        .is_some_and(|text| {
            text.contains(wanted) || pages.get(page).is_some_and(|next| next.contains(wanted))
        })
}

/// One finding per rule, in order, over already-compacted pages.
pub(crate) fn findings(
    rules: &[Rule],
    pages: &[String],
    facts: &[shutout_engine::Fact],
    people: &People,
) -> Result<Vec<Finding>> {
    let number_lexer = numbers::Lexer::new()?;
    // The second try needs normalized copies of pages only when some quote
    // misses the exact check.
    let need_fallback = rules
        .iter()
        .flat_map(|rule| rule.quotes.iter())
        .any(|quote| !stands_on(pages, quote.page, &compact(&quote.text)));
    let masked: Option<Vec<String>> =
        need_fallback.then(|| pages.iter().map(|page| mask_unreadable(page)).collect());
    let stripped: Option<Vec<String>> =
        need_fallback.then(|| pages.iter().map(|page| drop_control(page)).collect());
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
                if stands_on(pages, quote.page, &wanted) {
                    continue;
                }
                // A symbol font may store "≥" as a C1 control character, which
                // no reader can copy letter for letter: only when the source
                // page actually holds a C1 control byte, allow either a 1:1
                // sign↔C1 match or copying around the invisible C1 byte.
                if has_control_on(pages, quote.page)
                    && (masked
                        .as_ref()
                        .is_some_and(|p| stands_on(p, quote.page, &mask_signs(&wanted)))
                        || stripped
                            .as_ref()
                            .is_some_and(|p| stands_on(p, quote.page, &wanted)))
                {
                    findings.warnings.push(format!(
                        "quote {} matched after removing unreadable symbols",
                        index + 1
                    ));
                    continue;
                }
                findings.failures.push(format!(
                    "quote {} absent on page {} and the next page",
                    index + 1,
                    quote.page
                ));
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

/// Pairs a rule of `a` with a rule of `b` when their quotes cover the same
/// words on the same page, best coverage first, each rule used at most once.
pub(crate) fn matches(a: &[Rule], b: &[Rule]) -> Vec<(usize, usize)> {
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

/// The number of bytes two compacted quotes share when one holds the other or
/// when the end of one is the start of the other.
pub(crate) fn overlap(a: &str, b: &str) -> usize {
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
            label: None,
            topic: None,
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

    #[test]
    fn a_name_never_matches_inside_a_longer_word() {
        let pages = vec![compact("Do not give to people taking calcium carbonate.")];
        let bad = [rule(
            r#"takes("carbon")"#,
            "people taking calcium carbonate",
        )];
        let failed = findings(&bad, &pages, &facts(), &people()).unwrap();
        assert_eq!(
            failed[0].failures,
            ["takes name 'carbon' is absent from the quotes"]
        );
        let also_bad = [rule(
            r#"takes("calcium carbon")"#,
            "people taking calcium carbonate",
        )];
        let failed = findings(&also_bad, &pages, &facts(), &people()).unwrap();
        assert_eq!(
            failed[0].failures,
            ["takes name 'calcium carbon' is absent from the quotes"]
        );
        let good = [rule(
            r#"takes("calcium carbonate")"#,
            "people taking calcium carbonate",
        )];
        let passed = findings(&good, &pages, &facts(), &people()).unwrap();
        assert!(passed[0].failures.is_empty(), "{:?}", passed[0].failures);
    }

    #[test]
    fn a_name_with_a_dose_after_it_stands_as_a_whole_word() {
        let pages = vec![compact("Take metformin 500 mg twice daily.")];
        let good = [rule(
            r#"takes("metformin")"#,
            "Take metformin 500 mg twice daily",
        )];
        let passed = findings(&good, &pages, &facts(), &people()).unwrap();
        assert!(passed[0].failures.is_empty(), "{:?}", passed[0].failures);
    }

    #[test]
    fn a_name_runs_together_when_the_pdf_lost_the_spaces() {
        let pages = vec![compact("Insulinglargine is given once daily.")];
        let good = [rule(
            r#"takes("insulin glargine")"#,
            "Insulinglargine is given once daily",
        )];
        let passed = findings(&good, &pages, &facts(), &people()).unwrap();
        assert!(passed[0].failures.is_empty(), "{:?}", passed[0].failures);
        let bad = [rule(
            r#"takes("insulin glargine")"#,
            "Insulinglarginex is given once daily",
        )];
        let pages = vec![compact("Insulinglarginex is given once daily.")];
        let failed = findings(&bad, &pages, &facts(), &people()).unwrap();
        assert_eq!(
            failed[0].failures,
            ["takes name 'insulin glargine' is absent from the quotes"]
        );
    }

    /// ENHANCE-2, page 53: the sign "≥" is stored as the C1 character U+0095.
    fn enhance_2() -> Vec<String> {
        vec![compact(
            "4. Smoking History: with a history of cigarette\nsmoking \u{95}10 pack years at Screening",
        )]
    }

    /// True when a finding carries the warning of the second try.
    fn symbol_warning(finding: &super::Finding) -> bool {
        finding
            .warnings
            .iter()
            .any(|warning| warning.contains("matched after removing unreadable symbols"))
    }

    #[test]
    fn a_quote_with_a_typed_sign_passes_on_the_second_try_with_a_warning() {
        for quote in [
            "smoking \u{2022}10 pack years at Screening",
            "smoking ≥10 pack years at Screening",
            "smoking 10 pack years at Screening",
        ] {
            let rules = [rule(
                r#"ask("Have you smoked at least 10 pack years?")"#,
                quote,
            )];
            let found = findings(&rules, &enhance_2(), &facts(), &people()).unwrap();
            assert!(
                found[0].failures.is_empty(),
                "{quote}: {:?}",
                found[0].failures
            );
            assert!(
                found[0]
                    .warnings
                    .iter()
                    .any(|warning| warning == "quote 1 matched after removing unreadable symbols"),
                "{quote}: {:?}",
                found[0].warnings
            );
            assert!(symbol_warning(&found[0]), "{quote}");
        }
    }

    #[test]
    fn a_quote_whose_letters_or_digits_differ_still_fails() {
        for quote in [
            "smoking \u{2022}20 pack years at Screening",
            "smoking \u{2022}10 pack year at Screening",
        ] {
            let rules = [rule(
                r#"ask("Have you smoked at least 10 pack years?")"#,
                quote,
            )];
            let found = findings(&rules, &enhance_2(), &facts(), &people()).unwrap();
            assert_eq!(
                found[0].failures,
                ["quote 1 absent on page 1 and the next page"],
                "{quote}"
            );
            assert!(!symbol_warning(&found[0]), "{quote}");
        }
    }

    #[test]
    fn a_page_without_c1_characters_behaves_as_before() {
        let pages = vec![compact("Have a body mass index (BMI) >= 30 kg/m2")];
        let good = [rule(
            r#"ask("Is your BMI 30 or higher?")"#,
            "Have a body mass index (BMI) >= 30 kg/m2",
        )];
        let found = findings(&good, &pages, &facts(), &people()).unwrap();
        assert!(found[0].failures.is_empty(), "{:?}", found[0].failures);
        assert!(!symbol_warning(&found[0]), "{:?}", found[0].warnings);
        // The second try never hides a quote whose letters differ.
        let bad = [rule(
            r#"ask("Is your BMI 30 or higher?")"#,
            "Have a body mass index (BMI) > 30 kg/m2",
        )];
        let found = findings(&bad, &pages, &facts(), &people()).unwrap();
        assert_eq!(
            found[0].failures,
            ["quote 1 absent on page 1 and the next page"]
        );
        assert!(!symbol_warning(&found[0]), "{:?}", found[0].warnings);
    }

    #[test]
    fn a_quote_with_flipped_sign_never_passes_without_c1_control() {
        for page_text in ["eGFR < 90 mL/min", "eGFR 90 mL/min"] {
            let pages = vec![compact(page_text)];
            let bad = [rule(r#"ask("Is eGFR at least 90?")"#, "eGFR ≥ 90 mL/min")];
            let found = findings(&bad, &pages, &facts(), &people()).unwrap();
            assert_eq!(
                found[0].failures,
                ["quote 1 absent on page 1 and the next page"],
                "page_text={page_text}"
            );
            assert!(!symbol_warning(&found[0]), "page_text={page_text}");
        }
    }
}
