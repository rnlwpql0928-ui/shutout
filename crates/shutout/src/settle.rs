use std::{fs, path::Path};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shutout_engine::{kind_of, Expression, Fact, People};

use crate::reading::{compact, findings, matches, overlap, Reading, Rule};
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
    a_index: Vec<usize>,
    b_index: Vec<usize>,
    a: Vec<Value>,
    b: Vec<Value>,
}

/// The rules of one reader in one question, as a numbered list of pretty JSON.
/// An empty side says so in words, because one reader may have written no rule
/// about these words at all.
fn rules_text(rules: &[&Rule]) -> Result<String> {
    if rules.is_empty() {
        return Ok("This reader wrote no rule that overlaps these words.".to_owned());
    }
    let mut shown = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        shown.push(format!(
            "{}. {}",
            index + 1,
            serde_json::to_string_pretty(&rule_value(rule))?
        ));
    }
    Ok(shown.join("\n\n"))
}

#[derive(Debug, Default)]
pub struct Summary {
    pub agreed: usize,
    pub disputed: usize,
    pub only_a: usize,
    pub only_b: usize,
    pub n: usize,
    pub agreement: Option<f64>,
    pub warnings: Vec<String>,
}

/// The most rules one question may hold. A bigger group is asked about one
/// pair or one rule at a time, as before, with a warning.
const MAX_GROUP: usize = 12;

/// One group of rules that talk about the same words: the indices of reading
/// a's rules and of reading b's rules, either side possibly empty.
struct Group {
    a: Vec<usize>,
    b: Vec<usize>,
}

/// The groups of rules that speak about the same item:
/// 1. Every pair `matches` found is kept together.
/// 2. Every unmatched rule attaches to its single best-overlapping partner on
///    the other side (requiring at least one quote overlap of 12+ bytes on the
///    same or adjacent page), so a secondary medical word never glues an
///    inclusion item to an unrelated exclusion item.
/// 3. Two disputed pairs on the same side whose non-boilerplate quotes overlap
///    by at least 40 bytes cross-wise are merged, catching 2-vs-2 item splits.
fn groups(a: &[Rule], b: &[Rule], pairs: &[(usize, usize, bool, String)]) -> Vec<Group> {
    fn root(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }
    fn unite(parent: &mut [usize], x: usize, y: usize) {
        let (rx, ry) = (root(parent, x), root(parent, y));
        if rx != ry {
            parent[rx] = ry;
        }
    }
    let quotes = |rules: &[Rule]| -> Vec<Vec<(usize, String)>> {
        rules
            .iter()
            .map(|rule| {
                rule.quotes
                    .iter()
                    .map(|quote| (quote.page, compact(&quote.text)))
                    .filter(|(_, text)| !text.is_empty())
                    .collect()
            })
            .collect()
    };
    let pair_overlap = |src: &[(usize, String)], dst: &[(usize, String)]| -> (usize, usize) {
        let mut total = 0usize;
        let mut strongest = 0usize;
        for (page, one) in src {
            let best = dst
                .iter()
                .filter(|(other, _)| page.abs_diff(*other) <= 1)
                .map(|(_, other)| overlap(one, other))
                .max()
                .unwrap_or(0);
            total += best;
            strongest = strongest.max(best);
        }
        (total, strongest)
    };
    let (left, right) = (quotes(a), quotes(b));
    let mut parent = (0..a.len() + b.len()).collect::<Vec<_>>();
    let mut paired_a = vec![false; a.len()];
    let mut paired_b = vec![false; b.len()];
    for &(i, j, _, _) in pairs {
        paired_a[i] = true;
        paired_b[j] = true;
        unite(&mut parent, i, a.len() + j);
    }
    // Unmatched reading-a rules attach to their strongest overlapping b-rule.
    for (i, of_a) in left.iter().enumerate() {
        if paired_a[i] {
            continue;
        }
        let best = right
            .iter()
            .enumerate()
            .filter_map(|(j, of_b)| {
                let (total, strongest) = pair_overlap(of_a, of_b);
                (strongest >= 12).then_some((
                    total,
                    a[i].side == b[j].side,
                    std::cmp::Reverse(j),
                    j,
                ))
            })
            .max()
            .map(|(_, _, _, j)| j);
        if let Some(j) = best {
            unite(&mut parent, i, a.len() + j);
        }
    }
    // Unmatched reading-b rules attach to their strongest overlapping a-rule.
    for (j, of_b) in right.iter().enumerate() {
        if paired_b[j] {
            continue;
        }
        let best = left
            .iter()
            .enumerate()
            .filter_map(|(i, of_a)| {
                let (total, strongest) = pair_overlap(of_b, of_a);
                (strongest >= 12).then_some((
                    total,
                    a[i].side == b[j].side,
                    std::cmp::Reverse(i),
                    i,
                ))
            })
            .max()
            .map(|(_, _, _, i)| i);
        if let Some(i) = best {
            unite(&mut parent, i, a.len() + j);
        }
    }
    // Merge disputed same-side pairs with strong non-boilerplate cross-overlap
    // (catches 2-vs-2 splits where both readers kept two rules of one item).
    fn quote_counts(all: &[Vec<(usize, String)>]) -> std::collections::HashMap<&str, usize> {
        let mut counts = std::collections::HashMap::new();
        for qs in all {
            let mut seen = std::collections::HashSet::new();
            for (_, text) in qs {
                if seen.insert(text.as_str()) {
                    *counts.entry(text.as_str()).or_insert(0) += 1;
                }
            }
        }
        counts
    }
    let counts_a = quote_counts(&left);
    let counts_b = quote_counts(&right);
    let strong_cross = |i: usize, j: usize| -> bool {
        left[i].iter().any(|(page, one)| {
            counts_a.get(one.as_str()).copied().unwrap_or(0) < 3
                && right[j].iter().any(|(other, two)| {
                    counts_b.get(two.as_str()).copied().unwrap_or(0) < 3
                        && page.abs_diff(*other) <= 1
                        && overlap(one, two) >= 40
                })
        })
    };
    for (pos, &(i1, j1, agreed1, _)) in pairs.iter().enumerate() {
        if agreed1 {
            continue;
        }
        for &(i2, j2, agreed2, _) in &pairs[pos + 1..] {
            if agreed2 || a[i1].side != a[i2].side {
                continue;
            }
            if strong_cross(i1, j2) || strong_cross(i2, j1) {
                unite(&mut parent, i1, i2);
            }
        }
    }
    let mut found = Vec::<Group>::new();
    let mut seen = Vec::<usize>::new();
    for node in 0..parent.len() {
        let part = root(&mut parent, node);
        let at = match seen.iter().position(|other| *other == part) {
            Some(at) => at,
            None => {
                seen.push(part);
                found.push(Group {
                    a: Vec::new(),
                    b: Vec::new(),
                });
                found.len() - 1
            }
        };
        match node < a.len() {
            true => found[at].a.push(node),
            false => found[at].b.push(node - a.len()),
        }
    }
    found
}

/// One item of the plan before it is numbered: either a pair that agrees by
/// today's test, or a question about a whole group of rules.
enum Item {
    Agreed {
        a: usize,
        b: usize,
        key: Vec<(usize, usize)>,
    },
    Disputed {
        a: Vec<usize>,
        b: Vec<usize>,
        why: String,
        key: Vec<(usize, usize)>,
    },
}

impl Item {
    fn key(&self) -> &[(usize, usize)] {
        match self {
            Item::Agreed { key, .. } | Item::Disputed { key, .. } => key,
        }
    }
}

/// One stated reason for a whole group: the reason of every pair of the group
/// that `matches` found, and how many rules of each reader no pair used.
fn group_why(
    group: &Group,
    links: &[(usize, usize)],
    pairs: &[(usize, usize, bool, String)],
) -> String {
    let mut why = Vec::new();
    for &(i, j) in links {
        if !group.a.contains(&i) || !group.b.contains(&j) {
            continue;
        }
        if let Some((_, _, _, said)) = pairs
            .iter()
            .find(|(left, right, _, _)| *left == i && *right == j)
        {
            if !said.is_empty() && !why.contains(said) {
                why.push(said.clone());
            }
        }
    }
    let unpaired = |count: usize, side: &str| match count {
        0 => None,
        1 => Some(format!(
            "reading {side} only: the other reader found no such rule"
        )),
        many => Some(format!("reading {side} only: {many} rules no pair used")),
    };
    let unpaired_a = group
        .a
        .iter()
        .filter(|i| !links.iter().any(|&(left, _)| left == **i))
        .count();
    let unpaired_b = group
        .b
        .iter()
        .filter(|j| !links.iter().any(|&(_, right)| right == **j))
        .count();
    why.extend(unpaired(unpaired_a, "a"));
    why.extend(unpaired(unpaired_b, "b"));
    if why.is_empty() {
        // Every pair of the group agrees on its own; the group is asked about
        // as one only because the rules of the two readers overlap.
        why.push("the rules of both readers overlap in these words".to_owned());
    }
    why.join("; ")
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
    for warning in &summary.warnings {
        eprintln!("warning: {warning}");
    }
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
    let mut warnings = Vec::<String>::new();

    // One stated reason per pair, and the agreement number over the pairs
    // `matches` found, exactly as before.
    let mut verdicts = 0.;
    let mut same_weight = 0.;
    let mut pairs = Vec::<(usize, usize, bool, String)>::new();
    for &(i, j) in &links {
        let (left, right) = (&a[i], &b[j]);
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
        pairs.push((
            i,
            j,
            agreed,
            if agreed {
                String::new()
            } else {
                why.join("; ")
            },
        ));
    }

    // The rules that talk about the same words are asked about together: one
    // question per group, holding every rule of both readers in it.
    let mut items = Vec::<Item>::new();
    for group in groups(&a, &b, &pairs) {
        let size = group.a.len() + group.b.len();
        let pair = match (group.a.as_slice(), group.b.as_slice()) {
            ([i], [j]) => pairs
                .iter()
                .find(|(left, right, _, _)| left == i && right == j),
            _ => None,
        };
        // A group of one a-rule and one b-rule that `matches` paired and that
        // agrees by today's test stays an agreed item, unchanged.
        if let (Some(&i), Some(&j), Some((_, _, true, _))) =
            (group.a.first(), group.b.first(), pair)
        {
            let key = [position(&pages, &a[i]), position(&pages, &b[j])]
                .into_iter()
                .min()
                .expect("a pair holds two rules");
            items.push(Item::Agreed { a: i, b: j, key });
            continue;
        }
        // A group of more rules than one question can hold falls back to
        // today's questions: one per pair `matches` found, one per rule no pair
        // used. The size is said in a warning that names the trial.
        if size > MAX_GROUP {
            warnings.push(format!(
                "{nct}: a group of {size} rules is too big for one question"
            ));
            for &(i, j) in &links {
                if !group.a.contains(&i) || !group.b.contains(&j) {
                    continue;
                }
                let key = [position(&pages, &a[i]), position(&pages, &b[j])]
                    .into_iter()
                    .min()
                    .expect("a pair holds two rules");
                let (_, _, agreed, why) = pairs
                    .iter()
                    .find(|(left, right, _, _)| *left == i && *right == j)
                    .expect("a linked pair has a reason");
                match agreed {
                    true => items.push(Item::Agreed { a: i, b: j, key }),
                    false => items.push(Item::Disputed {
                        a: vec![i],
                        b: vec![j],
                        why: why.clone(),
                        key,
                    }),
                }
            }
            for &i in &group.a {
                if links
                    .iter()
                    .any(|&(left, right)| left == i && group.b.contains(&right))
                {
                    continue;
                }
                items.push(Item::Disputed {
                    a: vec![i],
                    b: Vec::new(),
                    why: "reading a only: reading b found no such rule".to_owned(),
                    key: position(&pages, &a[i]),
                });
            }
            for &j in &group.b {
                if links
                    .iter()
                    .any(|&(left, right)| right == j && group.a.contains(&left))
                {
                    continue;
                }
                items.push(Item::Disputed {
                    a: Vec::new(),
                    b: vec![j],
                    why: "reading b only: reading a found no such rule".to_owned(),
                    key: position(&pages, &b[j]),
                });
            }
            continue;
        }
        // The first place in the text of any rule of the group orders it.
        let key = group
            .a
            .iter()
            .map(|&i| position(&pages, &a[i]))
            .chain(group.b.iter().map(|&j| position(&pages, &b[j])))
            .min()
            .unwrap_or_default();
        items.push(Item::Disputed {
            why: group_why(&group, &links, &pairs),
            a: group.a,
            b: group.b,
            key,
        });
    }
    items.sort_by(|left, right| left.key().cmp(right.key()));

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
    // An answer never meets a question it was not written for: every answer
    // file already there goes into `old/`, nothing deleted.
    let old = out.join("old");
    let mut moved = Vec::new();
    for entry in fs::read_dir(&out)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        if name.is_some_and(|name| name.ends_with(".answer.json")) {
            moved.push(path);
        }
    }
    if !moved.is_empty() {
        fs::create_dir_all(&old)?;
        for path in moved {
            let name = path.file_name().expect("a file has a name").to_owned();
            fs::rename(&path, old.join(name))?;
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
        warnings,
    };
    for item in items {
        let (left, right, why) = match item {
            Item::Agreed { a: i, b: j, .. } => {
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
            Item::Disputed { a, b, why, .. } => (a, b, why),
        };
        let nn = format!("{:02}", plan.disputed.len() + 1);
        summary.disputed += 1;
        if right.is_empty() {
            summary.only_a += 1;
        }
        if left.is_empty() {
            summary.only_b += 1;
        }
        let a_rules = left.iter().map(|&i| &a[i]).collect::<Vec<_>>();
        let b_rules = right.iter().map(|&j| &b[j]).collect::<Vec<_>>();
        let quotes = a_rules
            .iter()
            .chain(b_rules.iter())
            .copied()
            .collect::<Vec<_>>();
        let (a_text, b_text) = (rules_text(&a_rules)?, rules_text(&b_rules)?);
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
            why,
            a_index: left,
            b_index: right,
            a: a_rules.iter().map(|rule| rule_value(rule)).collect(),
            b: b_rules.iter().map(|rule| rule_value(rule)).collect(),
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
    pub dropped: usize,
    /// Rules put right afterwards by `data/corrections.json`.
    pub corrected: usize,
}

/// The rules of one side of a disputed item, as far as they can be read.
fn rules_of(values: &[Value]) -> Vec<Rule> {
    values
        .iter()
        .filter_map(|value| serde_json::from_value::<Rule>(value.clone()).ok())
        .collect()
}

/// The rules of an answer. `{"rules": [...]}` is the form; `{"rule": {...}}`
/// and a bare rule are the older form and stand for a list of one.
fn answer_rules(value: &Value) -> Option<Vec<Value>> {
    if let Some(list) = value.get("rules") {
        return Some(list.as_array()?.clone());
    }
    match value.get("rule") {
        Some(rule) => Some(vec![rule.clone()]),
        // A bare rule, with no wrapper at all: it holds an `expr` of its own.
        None => value.get("expr").map(|_| vec![value.clone()]),
    }
}

/// The rules of a group a reader left that parse, for the record of an open
/// door: the door is forced to fog, and the record only says what was asked.
fn open_records(rules: &[Rule], facts: &[Fact]) -> Vec<Rule> {
    rules
        .iter()
        .filter(|rule| Expression::parse(&rule.expr, facts).is_ok())
        .cloned()
        .collect()
}

/// A rule that parses and shuts nobody: the last record of an open door.
fn blank_rule() -> Rule {
    Rule {
        id: None,
        item: None,
        side: "refuse".into(),
        expr: "true".into(),
        label: None,
        topic: None,
        quotes: Vec::new(),
    }
}

/// A rule put right after it was settled. The readers' own record in
/// `data/settle` stays as they left it; `from` is the expression that record
/// gives and `to` is the one the words on the page call for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Correction {
    trial: String,
    from: String,
    to: String,
    found_by: String,
    why: String,
}

/// Every correction of one trial in `data/corrections.json`; none when the file
/// does not exist.
fn corrections(root: &Path, nct: &str) -> Result<Vec<Correction>> {
    let path = root.join("data/corrections.json");
    if !path.try_exists()? {
        return Ok(Vec::new());
    }
    let mut all: Vec<Correction> = read_json(&path)?;
    all.retain(|correction| correction.trial == nct);
    Ok(all)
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
    println!("  dropped     {:>4}", counts.dropped);
    println!("  corrected   {:>4}", counts.corrected);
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
    let plan: Plan = match read_json(&plan_path) {
        Ok(plan) => plan,
        Err(_) => bail!(
            "{} is a plan from an older settle: run settle prepare {nct} again",
            plan_path.display()
        ),
    };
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
        let a_rules = rules_of(&item.a);
        let b_rules = rules_of(&item.b);
        let answer = answers
            .iter()
            .find(|(nn, _)| *nn == item.nn)
            .map(|(_, text)| text.clone());
        let mut unsettled: Option<String> = None;
        let mut given: Vec<Value> = Vec::new();
        let mut dropped = false;
        match answer {
            None => unsettled = Some("no answer was written for this item".to_owned()),
            Some(None) => unsettled = Some("the answer file could not be read".to_owned()),
            Some(Some(text)) => match answer_object(&text) {
                None => unsettled = Some("the answer holds no JSON object".to_owned()),
                Some(value) => {
                    if let Some(open) = value.get("open") {
                        unsettled = Some(
                            open.as_str()
                                .unwrap_or("the third reader said this cannot be settled")
                                .to_owned(),
                        );
                    } else {
                        match answer_rules(&value) {
                            None => {
                                unsettled = Some("the answer holds no list of rules".to_owned())
                            }
                            Some(list) if list.is_empty() => dropped = true,
                            Some(list) => given = list,
                        }
                    }
                }
            },
        }
        // A list of no rules: these words make no door, and the number of
        // groups dropped that way is counted.
        if dropped {
            counts.dropped += 1;
            continue;
        }
        // Nothing to settle: every parseable rule of reading a in this group
        // becomes an open door, and reading b's when reading a has none.
        if let Some(reason) = unsettled {
            let records = match open_records(&a_rules, &facts) {
                found if found.is_empty() => open_records(&b_rules, &facts),
                found => found,
            };
            for mut record in match records.is_empty() {
                true => vec![blank_rule()],
                false => records,
            } {
                record.id = None;
                counts.open += 1;
                finals.push(Final {
                    key: position(&pages, &record),
                    rule: record,
                    settled_by: "open",
                    open_reason: Some(reason.clone()),
                });
            }
            continue;
        }
        // Every rule of the answer is checked on its own: one that passes is a
        // door settled by the third reader, one that fails is an open door.
        for value in given {
            let reason;
            let mut record: Option<Rule> = None;
            match serde_json::from_value::<Rule>(value) {
                Err(_) => reason = "the answer's rule is not in reading form".to_owned(),
                Ok(rule) => {
                    let failures = findings(std::slice::from_ref(&rule), &pages, &facts, &people)?
                        .remove(0)
                        .failures;
                    if failures.is_empty() {
                        let mut rule = rule;
                        rule.id = None;
                        counts.third += 1;
                        finals.push(Final {
                            key: position(&pages, &rule),
                            rule,
                            settled_by: "third",
                            open_reason: None,
                        });
                        continue;
                    }
                    reason = format!(
                        "the third reader's rule failed check: {}",
                        why_text(&failures)
                    );
                    // The record of a failing rule is that rule itself when
                    // its expression parses, otherwise a rule of the group.
                    if Expression::parse(&rule.expr, &facts).is_ok() {
                        record = Some(rule);
                    }
                }
            }
            let mut kept = match record {
                Some(rule) => rule,
                None => [a_rules.clone(), b_rules.clone()]
                    .into_iter()
                    .find_map(|rules| open_records(&rules, &facts).into_iter().next())
                    .unwrap_or_else(blank_rule),
            };
            kept.id = None;
            counts.open += 1;
            finals.push(Final {
                key: position(&pages, &kept),
                rule: kept,
                settled_by: "open",
                open_reason: Some(reason),
            });
        }
    }

    finals.sort_by(|left, right| left.key.cmp(&right.key));
    let corrections = corrections(root, nct)?;
    for correction in &corrections {
        // A correction that fits no rule, or that is no expression, is a stale
        // file: it must never pass in silence.
        if !finals
            .iter()
            .any(|final_| final_.rule.expr == correction.from)
        {
            bail!(
                "data/corrections.json: no rule of {nct} reads {}",
                correction.from
            );
        }
        if let Err(error) = Expression::parse(&correction.to, &facts) {
            bail!("data/corrections.json: {}: {error}", correction.to);
        }
    }
    let mut rules = Vec::with_capacity(finals.len());
    for (index, final_) in finals.iter_mut().enumerate() {
        let corrected = corrections
            .iter()
            .find(|correction| correction.from == final_.rule.expr);
        let settled_before = final_.settled_by;
        if let Some(correction) = corrected {
            final_.rule.expr.clone_from(&correction.to);
            final_.settled_by = "page";
            final_.open_reason = None;
            counts.corrected += 1;
        }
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
        if let Some(correction) = corrected {
            record.insert(
                "corrected".into(),
                serde_json::json!({
                    "was": settled_before,
                    "from": correction.from,
                    "found_by": correction.found_by,
                    "why": correction.why,
                }),
            );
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
        workspace(name, &facts_json(), &people_json(40), &[], a, b)
    }

    /// A workspace of the fixture's own facts, people and pages. An empty
    /// `pages` stands for the fixture's two standard pages.
    fn workspace(
        name: &str,
        facts: &str,
        people: &str,
        pages: &[String],
        a: Value,
        b: Value,
    ) -> Fixture {
        let root = crate::fixture_dir("shutout-settle", name);
        write(&root, "data/facts.json", facts);
        write(&root, "data/people.json", people);
        let pages = match pages.is_empty() {
            true => vec![
                format!("{PAGE_1}\nTestdrug is not for everyone.\n"),
                PAGE_2.to_owned(),
            ],
            false => pages.to_vec(),
        };
        write(
            &root,
            "data/trials.json",
            &serde_json::to_string(&json!({
                NCT: { "name": "TEST", "pages": [1, pages.len()], "mask": ["Testdrug"] }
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
        write(
            &root,
            &format!(".cache/protocols/{NCT}.pages.json"),
            &serde_json::to_string(&pages).expect("json"),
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

    /// A correction changes the expression and leaves its own trace; the
    /// readers' record keeps what they said, and the kind follows the new
    /// words. A rule left open by a check that was too narrow is settled so.
    #[test]
    fn a_correction_replaces_the_expression_and_says_why() {
        let asked = r#"ask("Is your BMI at least 30?")"#;
        let fixture = fixture(
            "corrected",
            json!([bmi_rule(asked)]),
            json!([bmi_rule(asked)]),
        );
        prepare(&fixture.root);
        let correction = |from: &str, to: &str| {
            write(
                &fixture.root,
                "data/corrections.json",
                &json!([
                    { "trial": NCT, "from": from, "to": to, "found_by": "scan",
                      "why": "the survey measured it" },
                    { "trial": "NCT99999999", "from": "x", "to": "y", "found_by": "scan",
                      "why": "another trial's correction is not looked at" },
                ])
                .to_string(),
            );
        };
        let plain = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((plain.both, plain.corrected), (1, 0));
        assert_eq!(rules(&fixture.root)[0]["kind"], "who");

        correction(asked, "bmi >= 30");
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.both, counts.corrected), (1, 1));
        let rule = &rules(&fixture.root)[0];
        assert_eq!(rule["expr"], "bmi >= 30");
        assert_eq!(rule["settled_by"], "page");
        assert_eq!(rule["kind"], "stage");
        assert_eq!(rule["corrected"]["was"], "both");
        assert_eq!(rule["corrected"]["from"], asked);
        assert_eq!(rule["corrected"]["why"], "the survey measured it");
        assert_eq!(plan(&fixture.root)["agreed"][0]["rule"]["expr"], asked);

        // A correction that fits nothing, or is no expression, stops the run.
        correction("bmi >= 31", "bmi >= 30");
        assert!(apply_at(&fixture.root, NCT).is_err());
        correction(asked, "bmi >=");
        assert!(apply_at(&fixture.root, NCT).is_err());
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
        // The failing rule's own expression parses, so it is kept for the
        // record and the door is open: nobody is shut by it.
        assert_eq!(rules[0]["expr"], "bmi >= 33");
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
        // One side of the group is empty, and the prompt says so in words.
        assert_eq!(
            written
                .matches("This reader wrote no rule that overlaps these words.")
                .count(),
            1
        );
        assert!(written.contains("Have diabetes of any type"));
        // The rule is numbered as the first of a list on its side.
        assert!(written.contains("1. {"));
        let plan = plan(&fixture.root);
        assert_eq!(plan["disputed"][0]["a_index"], json!([1]));
        assert_eq!(plan["disputed"][0]["b_index"], json!([]));
        assert!(plan["disputed"][0]["a"].is_array());
        assert_eq!(plan["disputed"][0]["a"].as_array().map(Vec::len), Some(1));
        assert_eq!(plan["disputed"][0]["b"].as_array().map(Vec::len), Some(0));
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

    /// The facts of the standard fixture plus the three the ENHANCE-1 item 3
    /// question turns on.
    fn enhance_facts() -> String {
        serde_json::to_string_pretty(&json!({ "facts": [
            { "name": "male", "type": "bool", "role": "body", "means": "sex recorded as male" },
            { "name": "pregnant", "type": "bool", "role": "state", "means": "pregnant now" },
            { "name": "breastfeeding", "type": "bool", "role": "state",
              "means": "breastfeeding now" },
        ]}))
        .expect("json")
    }

    fn enhance_people(n: usize) -> String {
        let column =
            |pick: &dyn Fn(usize) -> bool| -> Vec<bool> { (0..n).map(pick).collect::<Vec<_>>() };
        serde_json::to_string(&json!({
            "n": n,
            "weight": vec![1; n],
            "facts": {
                "male": column(&|row| row % 2 == 0),
                "pregnant": column(&|row| row % 4 == 0),
                "breastfeeding": column(&|row| row % 5 == 0),
            },
            "drugs": [],
            "takes": [],
        }))
        .expect("json")
    }

    const MALE_WORDS: &str =
        "Males are eligible to participate if they agree to use contraception \
                              from Screening and throughout the study.";
    const FEMALE_WORDS: &str = "Females are eligible to participate if they are not pregnant, not \
                                breastfeeding, and at least one of the following conditions apply:";
    const WOCBP_WORDS: &str = "b) A woman of childbearing potential who agrees to follow the \
                               contraceptive guidance from Screening throughout the study.";

    fn enhance_rule(side: &str, expr: &str, quotes: &[&str]) -> Value {
        json!({ "item": "3", "side": side, "expr": expr, "label": "Birth control",
                "topic": "pregnancy",
                "quotes": quotes
                    .iter()
                    .map(|text| json!({ "text": text, "page": 1 }))
                    .collect::<Vec<_>>() })
    }

    #[test]
    fn one_reader_split_an_item_and_the_other_kept_it_together_is_one_question() {
        // ENHANCE-1, item 3: reading a wrote a male rule and a female rule,
        // reading b wrote one rule that says both.
        let combined = r#"(male and promise("use contraception")) or (not male and not pregnant and not breastfeeding)"#;
        let fixture = workspace(
            "enhance-1",
            &enhance_facts(),
            &enhance_people(40),
            &[format!("3. {MALE_WORDS}\n{FEMALE_WORDS}\n{WOCBP_WORDS}")],
            json!([
                enhance_rule(
                    "admit",
                    r#"male and promise("use contraception")"#,
                    &[MALE_WORDS]
                ),
                enhance_rule(
                    "admit",
                    "not male and not pregnant and not breastfeeding",
                    &[FEMALE_WORDS, WOCBP_WORDS],
                ),
            ]),
            json!([enhance_rule(
                "admit",
                combined,
                &[MALE_WORDS, FEMALE_WORDS, WOCBP_WORDS],
            )]),
        );
        let summary = prepare(&fixture.root);
        // One question, holding all three rules; no question about one alone.
        assert_eq!(summary.disputed, 1, "{:?}", summary);
        let plan = plan(&fixture.root);
        assert_eq!(plan["disputed"].as_array().map(Vec::len), Some(1));
        assert_eq!(plan["disputed"][0]["a_index"], json!([0, 1]));
        assert_eq!(plan["disputed"][0]["b_index"], json!([0]));
        assert_eq!(plan["disputed"][0]["a"].as_array().map(Vec::len), Some(2));
        assert_eq!(plan["disputed"][0]["b"].as_array().map(Vec::len), Some(1));
        assert!(!fixture
            .root
            .join(format!("data/settle/{NCT}/02.prompt.txt"))
            .exists());
        let written = prompt(&fixture.root, "01");
        assert!(written.contains("1. {") && written.contains("2. {"));
        assert!(written.contains(MALE_WORDS) && written.contains(WOCBP_WORDS));

        // The third reader answers with the combined rule alone.
        answer(
            &fixture.root,
            "01",
            &json!({ "why": "item 3 is one rule", "rules": [enhance_rule(
                "admit",
                combined,
                &[MALE_WORDS, FEMALE_WORDS, WOCBP_WORDS],
            )] })
            .to_string(),
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open, counts.dropped), (1, 0, 0));
        let rules = rules(&fixture.root);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0]["expr"], combined);
        // No door is left that shuts every woman.
        assert!(
            rules.iter().all(|rule| !rule["expr"]
                .as_str()
                .unwrap_or_default()
                .starts_with("male and")),
            "{rules:?}"
        );
    }

    #[test]
    fn one_reader_split_an_item_into_three_and_the_other_kept_it_together_is_one_question() {
        // SELECT, inclusion item 4: one item with three alternatives, read as
        // one rule by reading a and as three by reading b.
        let first = "a. prior myocardial infarction";
        let second = "b. prior stroke";
        let third = "c. symptomatic peripheral arterial disease of the legs";
        let page = format!("4. Have at least one of the following:\n{first}\n{second}\n{third}");
        let quote = |text: &str| json!({ "text": text, "page": 1 });
        let whole = json!({ "item": "4", "side": "admit",
            "expr": "ask(\"Have you had a heart attack?\") or ask(\"Have you had a stroke?\") or ask(\"Do you have artery disease of the legs?\")",
            "label": "Vascular disease", "topic": "heart",
            "quotes": [quote(first), quote(second), quote(third)] });
        let piece = |expr: &str, text: &str| {
            json!({ "item": "4", "side": "admit", "expr": expr, "label": "Vascular disease",
                    "topic": "heart", "quotes": [quote(text)] })
        };
        let fixture = workspace(
            "select",
            &facts_json(),
            &people_json(40),
            &[page],
            json!([whole]),
            json!([
                piece(r#"ask("Have you had a heart attack?")"#, first),
                piece(r#"ask("Have you had a stroke?")"#, second),
                piece(r#"ask("Do you have artery disease of the legs?")"#, third),
            ]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 1, "{:?}", summary);
        let plan = plan(&fixture.root);
        assert_eq!(plan["disputed"][0]["a_index"], json!([0]));
        assert_eq!(plan["disputed"][0]["b_index"], json!([0, 1, 2]));
        assert_eq!(plan["disputed"][0]["a"].as_array().map(Vec::len), Some(1));
        assert_eq!(plan["disputed"][0]["b"].as_array().map(Vec::len), Some(3));
        assert!(!fixture
            .root
            .join(format!("data/settle/{NCT}/02.prompt.txt"))
            .exists());
    }

    /// An agreeing pair stands apart from the group beside it and is asked
    /// about nowhere.
    #[test]
    fn an_agreeing_pair_beside_another_group_gets_no_prompt() {
        let fixture = fixture(
            "agree-beside",
            json!([bmi_rule("bmi >= 30"), diabetes_rule()]),
            json!([bmi_rule("bmi >= 30"), diabetes_rule()]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!((summary.agreed, summary.disputed), (2, 0), "{:?}", summary);
        assert_eq!(summary.agreement, Some(1.0));
        assert!(!fixture
            .root
            .join(format!("data/settle/{NCT}/01.prompt.txt"))
            .exists());
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.both, counts.third, counts.open), (2, 0, 0));
    }

    #[test]
    fn one_rule_of_an_answer_that_fails_check_leaves_the_other_settled() {
        let fixture = fixture(
            "two-rules-one-fails",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 1, "{:?}", summary);
        // Two rules come back: the first passes check, the second does not,
        // because 33 stands in no quote.
        answer(
            &fixture.root,
            "01",
            &json!({ "why": "two rules", "rules": [
                bmi_rule("bmi >= 30"),
                { "item": "1", "side": "admit", "expr": "bmi >= 33",
                  "label": "BMI high", "topic": "weight",
                  "quotes": [{ "text": BMI_QUOTE, "page": 1 }] },
            ] })
            .to_string(),
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open, counts.dropped), (1, 1, 0));
        let rules = rules(&fixture.root);
        assert_eq!(rules.len(), 2, "{rules:?}");
        let third = rules
            .iter()
            .find(|rule| rule["settled_by"] == "third")
            .expect("third door");
        assert_eq!(third["expr"], "bmi >= 30");
        assert_eq!(third["kind"], "stage");
        // The failing rule keeps its own expression: it parses, so it is the
        // record of the open door, and the door shuts nobody.
        let open = rules
            .iter()
            .find(|rule| rule["settled_by"] == "open")
            .expect("open door");
        assert_eq!(open["expr"], "bmi >= 33");
        let reason = open["open_reason"].as_str().expect("reason");
        assert!(reason.contains("failed check"), "{reason}");
        assert!(reason.contains("33"), "{reason}");
    }

    #[test]
    fn a_failing_rule_of_an_answer_whose_expression_does_not_parse_keeps_a_reading() {
        let fixture = fixture(
            "fails-parse",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        answer(
            &fixture.root,
            "01",
            &json!({ "why": "a rule of no grammar", "rules": [
                { "item": "1", "side": "admit", "expr": "bmi >> 30",
                  "label": "BMI high", "topic": "weight",
                  "quotes": [{ "text": BMI_QUOTE, "page": 1 }] },
            ] })
            .to_string(),
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open), (0, 1));
        // The group's reading a holds a rule that parses, so it is the record.
        assert_eq!(rules(&fixture.root)[0]["expr"], "bmi >= 30");
    }

    #[test]
    fn the_older_single_rule_answer_is_still_read() {
        let fixture = fixture(
            "old-form",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        answer(
            &fixture.root,
            "01",
            &json!({ "why": "the older form", "rule": bmi_rule("bmi >= 30") }).to_string(),
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open, counts.dropped), (1, 0, 0));
        assert_eq!(rules(&fixture.root)[0]["settled_by"], "third");
    }

    #[test]
    fn an_empty_list_of_rules_makes_no_door_and_is_counted_dropped() {
        let fixture = fixture(
            "empty-list",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 1);
        answer(
            &fixture.root,
            "01",
            r#"{"why": "these words make no entry rule", "rules": []}"#,
        );
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open, counts.dropped), (0, 0, 1));
        assert!(rules(&fixture.root).is_empty());
    }

    #[test]
    fn prepare_moves_an_old_answer_out_of_the_way_of_a_new_question() {
        let fixture = fixture(
            "old-answers",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        let stale = r#"{"why": "the old question", "rules": []}"#;
        answer(&fixture.root, "01", stale);
        prepare(&fixture.root);
        let dir = fixture.root.join(format!("data/settle/{NCT}"));
        assert!(!dir.join("01.answer.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.join("old/01.answer.json")).expect("moved answer"),
            stale
        );
        // One of that name already there is replaced, never kept beside it.
        answer(
            &fixture.root,
            "01",
            r#"{"why": "a newer one", "rules": []}"#,
        );
        prepare(&fixture.root);
        assert_eq!(
            std::fs::read_to_string(dir.join("old/01.answer.json")).expect("moved answer"),
            r#"{"why": "a newer one", "rules": []}"#
        );
        assert_eq!(
            std::fs::read_dir(dir.join("old"))
                .expect("old")
                .filter_map(|entry| entry.ok())
                .count(),
            1
        );
        // The old answer is not read, so the new question is open.
        let counts = apply_at(&fixture.root, NCT).expect("apply");
        assert_eq!((counts.third, counts.open, counts.dropped), (0, 1, 0));
    }

    #[test]
    fn a_plan_from_an_older_settle_is_refused_with_a_way_out() {
        let fixture = fixture(
            "old-plan",
            json!([bmi_rule("bmi >= 30")]),
            json!([bmi_rule(UNKNOWN_BMI)]),
        );
        prepare(&fixture.root);
        // The older plan format held one rule per side, not a list.
        write(
            &fixture.root,
            &format!("data/settle/{NCT}/plan.json"),
            &json!({ "nct": NCT, "a": "a", "b": "b", "n": 40, "agreement": 0.5,
                     "agreed": [], "disputed": [{
                         "nn": "01", "why": "x", "a_index": 0, "b_index": 0,
                         "a": bmi_rule("bmi >= 30"), "b": bmi_rule(UNKNOWN_BMI)
                     }] })
            .to_string(),
        );
        let error = apply_at(&fixture.root, NCT).expect_err("an older plan");
        let message = error.to_string();
        assert!(message.contains("older settle"), "{message}");
        assert!(message.contains("settle prepare"), "{message}");
    }

    #[test]
    fn a_group_too_big_for_one_question_falls_back_to_per_pair_questions() {
        let clauses: Vec<String> = (1..=12)
            .map(|i| format!("clause {i:02} with distinct lung condition alpha-{i:02}"))
            .collect();
        let page = format!("1. Excluded for any of: {}.", clauses.join("; "));
        let combined = json!({
            "item": "1", "side": "refuse",
            "expr": "bmi >= 30",
            "label": "Lung conditions", "topic": "lungs",
            "quotes": clauses.iter().map(|text| json!({ "text": text, "page": 1 })).collect::<Vec<_>>()
        });
        // Twelve split rules on reading a, one combined rule on reading b:
        // one group of 13 (> MAX_GROUP = 12), falling back to 1 pair + 11 singles.
        let split: Vec<Value> = clauses
            .iter()
            .map(|text| {
                json!({
                    "item": "1", "side": "refuse",
                    "expr": UNKNOWN_BMI,
                    "label": "One lung condition", "topic": "lungs",
                    "quotes": [{ "text": text, "page": 1 }]
                })
            })
            .collect();
        let fixture = workspace(
            "too-big",
            &facts_json(),
            &people_json(40),
            &[page],
            json!(split),
            json!([combined]),
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 12, "{:?}", summary);
        assert_eq!(summary.warnings.len(), 1, "{:?}", summary.warnings);
        let warning = &summary.warnings[0];
        assert!(warning.contains(NCT), "{warning}");
        assert!(warning.contains("13"), "{warning}");
        let plan = plan(&fixture.root);
        let disputed = plan["disputed"].as_array().expect("disputed");
        assert_eq!(disputed.len(), 12);
        assert!(disputed
            .iter()
            .all(|item| item["a"].as_array().map(Vec::len) == Some(1)));
        assert_eq!(
            disputed
                .iter()
                .filter(|item| item["b"].as_array().map(Vec::len) == Some(0))
                .count(),
            11
        );
    }

    /// Regression for SELECT (NCT03574597): inclusion item 4 ("a. prior
    /// myocardial infarction / b. prior stroke / c. PAD") must stay in its own
    /// 4-rule group and never merge with exclusion item 1 ("myocardial
    /// infarction within the past 60 days").
    #[test]
    fn select_inclusion_item_4_stays_separate_from_exclusion_item_1() {
        let q4a = "a. prior myocardial infarction";
        let q4b = "b. prior stroke (ischemic or hemorrhagic stroke)";
        let q4c = "c. symptomatic peripheral arterial disease of the legs";
        let ex_mi = "myocardial infarction";
        let ex_win = "within the past 60 days prior to the day of screening";
        let ex_str = "stroke";
        let page = format!(
            "Inclusion 4. Have at least one of:\n{q4a}\n{q4b}\n{q4c}\n\
             Exclusion 1. Any of: {ex_mi}, {ex_str} {ex_win}."
        );
        let q = |text: &str| json!({ "text": text, "page": 1 });
        let a = json!([
            { "item": "4", "side": "admit",
              "expr": "ask(\"MI?\") or ask(\"stroke?\") or ask(\"PAD?\")",
              "label": "CV disease", "topic": "heart",
              "quotes": [q(q4a), q(q4b), q(q4c)] },
            { "item": "1", "side": "refuse",
              "expr": "ask(\"MI within 60 days?\")",
              "label": "Recent MI", "topic": "heart",
              "quotes": [q(ex_mi), q(ex_win)] },
            { "item": "1", "side": "refuse",
              "expr": "ask(\"stroke within 60 days?\")",
              "label": "Recent stroke", "topic": "stroke",
              "quotes": [q(ex_str), q(ex_win)] },
        ]);
        let b = json!([
            { "item": "4a", "side": "admit", "expr": "ask(\"MI?\")",
              "label": "Prior MI", "topic": "heart", "quotes": [q(q4a)] },
            { "item": "4b", "side": "admit", "expr": "ask(\"stroke?\")",
              "label": "Prior stroke", "topic": "stroke", "quotes": [q(q4b)] },
            { "item": "4c", "side": "admit", "expr": "ask(\"PAD?\")",
              "label": "PAD", "topic": "heart", "quotes": [q(q4c)] },
            { "item": "1", "side": "refuse",
              "expr": "ask(\"MI within 60 days?\")",
              "label": "Recent MI", "topic": "heart",
              "quotes": [q(ex_mi), q(ex_win)] },
            { "item": "1", "side": "refuse",
              "expr": "ask(\"stroke within 60 days?\")",
              "label": "Recent stroke", "topic": "stroke",
              "quotes": [q(ex_str), q(ex_win)] },
        ]);
        let fixture = workspace(
            "select-separate",
            &facts_json(),
            &people_json(40),
            &[page],
            a,
            b,
        );
        let summary = prepare(&fixture.root);
        assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
        assert_eq!((summary.agreed, summary.disputed), (2, 1), "{:?}", summary);
        let plan = plan(&fixture.root);
        assert_eq!(plan["disputed"][0]["a_index"], json!([0]));
        assert_eq!(plan["disputed"][0]["b_index"], json!([0, 1, 2]));
    }

    /// Regression for REDUCE-IT (NCT01492361): a 2-vs-2 disputed admit split
    /// where both pairs share a long non-boilerplate sentence merges into one
    /// group instead of leaving a sex-gated fragment alone.
    #[test]
    fn two_disputed_admit_pairs_sharing_one_long_sentence_merge_into_one_group() {
        let s1 = "Women of childbearing potential must agree to use two forms of contraception.";
        let s2 =
            "Post-menopausal women or surgically sterile women are eligible without contraception.";
        let page = format!("5. {s1} {s2}");
        let q = |text: &str| json!({ "text": text, "page": 1 });
        let a = json!([
            { "item": "5", "side": "admit", "expr": "male or not pregnant",
              "label": "Not pregnant", "topic": "pregnancy", "quotes": [q(s1), q(s2)] },
            { "item": "6", "side": "admit", "expr": "not male and not pregnant",
              "label": "Female rule", "topic": "pregnancy", "quotes": [q(s2)] },
        ]);
        let b = json!([
            { "item": "5", "side": "admit", "expr": "not pregnant",
              "label": "Not pregnant", "topic": "pregnancy", "quotes": [q(s1)] },
            { "item": "6", "side": "admit", "expr": "male or not breastfeeding",
              "label": "Sex rule", "topic": "pregnancy", "quotes": [q(s1), q(s2)] },
        ]);
        let fixture = workspace(
            "two-vs-two-admit",
            &enhance_facts(),
            &enhance_people(40),
            &[page],
            a,
            b,
        );
        let summary = prepare(&fixture.root);
        assert_eq!(summary.disputed, 1, "{:?}", summary);
        let plan = plan(&fixture.root);
        assert_eq!(plan["disputed"][0]["a_index"], json!([0, 1]));
        assert_eq!(plan["disputed"][0]["b_index"], json!([0, 1]));
    }
}
