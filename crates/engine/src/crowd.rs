use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::{DrugUse, Rule};
use crate::{Change, Engine, Expression, Kind, Side, Verdict};

#[derive(Debug, PartialEq, Serialize)]
pub struct Group {
    pub n: usize,
    pub people: f64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Counts {
    #[serde(flatten)]
    pub group: Group,
    pub shut_who: Option<f64>,
    pub shut_any: Option<f64>,
    pub doors: Vec<DoorCount>,
    pub first_shut: Vec<i32>,
    pub members: Vec<usize>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct DoorCount {
    pub rule_id: String,
    pub shut_alone: Option<f64>,
    pub shut_in_order: Option<f64>,
    pub fog_alone: Option<f64>,
    pub n_shut: usize,
    pub n_first: usize,
    pub n_fog: usize,
}

#[derive(Serialize)]
pub struct Everywhere {
    #[serde(flatten)]
    pub group: Group,
    pub shut_everywhere_who: Option<f64>,
    pub shut_everywhere_any: Option<f64>,
    /// `shut_everywhere_who` again, counting firm rules only.
    pub shut_everywhere_strict: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<Band>,
}

/// One member of a label group: their place in the survey, the Americans they
/// stand for, and whether they were shut out of every read trial, by the three
/// counts of [`Everywhere`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub row: usize,
    pub weight: f64,
    pub who: bool,
    pub any: bool,
    pub strict: bool,
}

#[derive(Serialize)]
pub struct Band {
    pub band: &'static str,
    #[serde(flatten)]
    pub counts: Everywhere,
}

/// The floors for one drug use over any one of its read trials: the share of
/// the label group with at least one `who` door shut in some read trial, and
/// with any door shut in some read trial.
#[derive(Debug, PartialEq, Serialize)]
pub struct Anywhere {
    #[serde(flatten)]
    pub group: Group,
    pub shut_who: Option<f64>,
    pub shut_any: Option<f64>,
}

#[derive(Default)]
struct Tally {
    weight: f64,
    n: usize,
}

impl Tally {
    fn add(&mut self, weight: f64) {
        self.weight += weight;
        self.n += 1;
    }

    fn group(&self) -> Group {
        Group {
            n: self.n,
            people: self.weight,
        }
    }

    fn share(&self, weight: f64) -> Option<f64> {
        (self.n >= 30 && self.weight > 0.).then(|| weight / self.weight)
    }
}

#[derive(Default)]
struct DoorTally {
    shut: Tally,
    first: Tally,
    fog: Tally,
}

#[derive(Default)]
struct EverywhereTally {
    total: Tally,
    who: f64,
    any: f64,
    strict: f64,
}

/// Whether one person met a shut door of each sort.
#[derive(Clone, Copy)]
struct Met {
    who: bool,
    any: bool,
    strict: bool,
}

impl EverywhereTally {
    fn add(&mut self, weight: f64, met: Met) {
        self.total.add(weight);
        for (sum, met) in [
            (&mut self.who, met.who),
            (&mut self.any, met.any),
            (&mut self.strict, met.strict),
        ] {
            if met {
                *sum += weight;
            }
        }
    }

    fn finish(&self, counted: bool, bands: Vec<Band>) -> Everywhere {
        let share = |weight| {
            if counted {
                self.total.share(weight)
            } else {
                None
            }
        };
        Everywhere {
            group: self.total.group(),
            shut_everywhere_who: share(self.who),
            shut_everywhere_any: share(self.any),
            shut_everywhere_strict: share(self.strict),
            bands,
        }
    }
}

/// Which sorts of shut door one person met in every one of these trials.
fn met_everywhere(trials: &[(&[Rule], &Vec<Kind>)], row: usize) -> Met {
    let counted = !trials.is_empty();
    let mut everywhere = Met {
        who: counted,
        any: counted,
        strict: counted,
    };
    for (rules, kinds) in trials {
        let mut here = Met {
            who: false,
            any: false,
            strict: false,
        };
        for (rule, kind) in rules.iter().zip(*kinds) {
            if rule.verdicts[row] == Verdict::Shut {
                let who = *kind == Kind::Who;
                here.any = true;
                here.who |= who;
                here.strict |= who && rule.firm;
                if here.strict {
                    break;
                }
            }
        }
        everywhere.who &= here.who;
        everywhere.any &= here.any;
        everywhere.strict &= here.strict;
        if !everywhere.any {
            break;
        }
    }
    everywhere
}

enum Split {
    Age(Option<usize>),
    Kidney(Option<usize>),
    Conditions([Option<usize>; 3]),
}

impl Split {
    fn names(&self) -> &[&'static str] {
        match self {
            Self::Age(_) => &["Under 45", "45–64", "65 and over", "Unknown"],
            Self::Kidney(_) => &["eGFR under 30", "eGFR 30–59", "eGFR 60 and over", "Unknown"],
            Self::Conditions(_) => &["None", "One", "Two or more", "Unknown"],
        }
    }

    fn band(&self, value: impl Fn(usize) -> Option<f64>) -> usize {
        match self {
            Self::Age(age) => thresholds(age.and_then(value), 45., 65.),
            Self::Kidney(egfr) => thresholds(egfr.and_then(value), 30., 60.),
            Self::Conditions(facts) => {
                let mut yes = 0;
                let mut unknown = false;
                for fact in facts {
                    match fact.and_then(&value) {
                        Some(v) if v > 0. => yes += 1,
                        None => unknown = true,
                        _ => {}
                    }
                }
                if yes >= 2 {
                    2
                } else if unknown {
                    3
                } else {
                    yes
                }
            }
        }
    }
}

fn thresholds(value: Option<f64>, low: f64, high: f64) -> usize {
    match value {
        Some(v) if v < low => 0,
        Some(v) if v < high => 1,
        Some(_) => 2,
        None => 3,
    }
}

impl Engine {
    pub fn group(&self, use_id: &str) -> Result<Group, String> {
        let group = self.drug_use(use_id)?;
        Ok(self.total(group).group())
    }

    /// The whole survey: how many people, and how many weighted people.
    pub fn everyone(&self) -> Group {
        Group {
            n: self.people.len(),
            people: self.people.weight.iter().sum(),
        }
    }

    /// The floors over any one of the use's read trials. Unread trials have no
    /// doors, so they take no part.
    pub fn anywhere(&self, use_id: &str) -> Result<Anywhere, String> {
        let group = self.drug_use(use_id)?;
        let trials = group
            .trials
            .iter()
            .map(|(nct, kinds)| self.trial(nct).map(|rules| (rules, kinds)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut total = Tally::default();
        let mut who = 0.;
        let mut any = 0.;
        for &row in &group.members {
            let weight = self.people.weight[row];
            total.add(weight);
            let mut shut_who = false;
            let mut shut_any = false;
            for (rules, kinds) in &trials {
                for (rule, kind) in rules.iter().zip(*kinds) {
                    if rule.verdicts[row] == Verdict::Shut {
                        shut_any = true;
                        shut_who |= *kind == Kind::Who;
                    }
                }
            }
            if shut_who {
                who += weight;
            }
            if shut_any {
                any += weight;
            }
        }
        let counted = !trials.is_empty();
        Ok(Anywhere {
            group: total.group(),
            shut_who: if counted { total.share(who) } else { None },
            shut_any: if counted { total.share(any) } else { None },
        })
    }

    /// The ids of the use's listed trials that were read, in listed order.
    pub fn read_trials(&self, use_id: &str) -> Result<Vec<String>, String> {
        let group = self.drug_use(use_id)?;
        Ok(group
            .listed
            .iter()
            .filter(|nct| group.trials.contains_key(*nct))
            .cloned()
            .collect())
    }

    /// The ids of the use's listed trials that were not read, in listed order.
    pub fn unread_trials(&self, use_id: &str) -> Result<Vec<String>, String> {
        let group = self.drug_use(use_id)?;
        Ok(group
            .listed
            .iter()
            .filter(|nct| group.unread.contains(*nct))
            .cloned()
            .collect())
    }

    pub fn crowd(&self, use_id: &str, nct: &str) -> Result<Counts, String> {
        Ok(self.count(
            self.drug_use(use_id)?,
            self.trial(nct)?,
            self.kinds(use_id, nct)?,
            &BTreeMap::new(),
        ))
    }

    pub fn what_if(&self, use_id: &str, nct: &str, changes: &[Change]) -> Result<Counts, String> {
        if changes.is_empty() {
            return self.crowd(use_id, nct);
        }
        let rules = self.trial(nct)?;
        let mut expressions = BTreeMap::new();
        let mut opened = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for change in changes {
            let (Change::Limit { rule_id, .. } | Change::Door { rule_id, .. }) = change;
            let (index, rule) = rules
                .iter()
                .enumerate()
                .find(|(_, rule)| rule.id == *rule_id)
                .ok_or_else(|| format!("unknown rule '{rule_id}'"))?;
            match change {
                Change::Door { off, .. } => {
                    if *off {
                        opened.insert(index);
                    }
                }
                Change::Limit { slot, value, .. } => {
                    if !value.is_finite()
                        || !seen.insert((rule_id, slot))
                        || !rule
                            .expr
                            .limits(&rule.id)
                            .iter()
                            .any(|limit| limit.slot == *slot)
                    {
                        return Err(format!("{rule_id}: invalid or duplicate limit slot {slot}"));
                    }
                    expressions
                        .entry(index)
                        .or_insert_with(|| rule.expr.clone())
                        .replace(*slot, *value);
                }
            }
        }
        // A door taken off its hinges is open to everyone, whatever its limits say.
        let verdicts = expressions
            .into_iter()
            .filter(|(index, _)| !opened.contains(index))
            .map(|(index, expr)| (index, rules[index].evaluate_crowd(&self.people, &expr)))
            .chain(
                opened
                    .iter()
                    .map(|&index| (index, vec![Verdict::Open; self.people.len()])),
            )
            .collect();
        Ok(self.count(
            self.drug_use(use_id)?,
            rules,
            self.kinds(use_id, nct)?,
            &verdicts,
        ))
    }

    /// How far another reading of one rule stands from ours: the shares of the
    /// label group sent home by our rule only, and by the other reading only.
    pub fn disagreement(
        &self,
        use_id: &str,
        nct: &str,
        rule_id: &str,
        side: Side,
        expr: &str,
    ) -> Result<(f64, f64), String> {
        let group = self.drug_use(use_id)?;
        let ours = self
            .trial(nct)?
            .iter()
            .find(|rule| rule.id == rule_id)
            .ok_or_else(|| format!("unknown rule '{rule_id}'"))?;
        let expr = Expression::parse(expr, &self.facts)?;
        let theirs = expr.population(&self.people.survey());
        let (mut only_ours, mut only_theirs) = (0., 0.);
        for &row in &group.members {
            let weight = self.people.weight[row];
            match (
                ours.verdicts[row] == Verdict::Shut,
                side.verdict(theirs[row]) == Verdict::Shut,
            ) {
                (true, false) => only_ours += weight,
                (false, true) => only_theirs += weight,
                _ => {}
            }
        }
        let total = self.total(group).weight;
        Ok((only_ours / total, only_theirs / total))
    }

    pub fn everywhere(&self, use_id: &str, split: Option<&str>) -> Result<Everywhere, String> {
        let group = self.drug_use(use_id)?;
        let position = |name| self.facts.iter().position(|fact| fact.name == name);
        let split = match split {
            None => None,
            Some("age") => Some(Split::Age(position("age"))),
            Some("kidney") => Some(Split::Kidney(position("egfr"))),
            Some("conditions") => Some(Split::Conditions(
                ["diabetes", "hypertension", "high_cholesterol"].map(position),
            )),
            Some(other) => return Err(format!("unknown split '{other}'")),
        };
        let trials = group
            .trials
            .iter()
            .map(|(nct, kinds)| self.trial(nct).map(|rules| (rules, kinds)))
            .collect::<Result<Vec<_>, _>>()?;
        // Shares over the trials that were read. A use with no read trial has
        // no shares at all.
        let counted = !trials.is_empty();
        let mut total = EverywhereTally::default();
        let mut by_band: [EverywhereTally; 4] = Default::default();
        for &row in &group.members {
            let everywhere = met_everywhere(&trials, row);
            let weight = self.people.weight[row];
            total.add(weight, everywhere);
            if let Some(split) = &split {
                by_band[split.band(|fact| self.people.get(fact, row))].add(weight, everywhere);
            }
        }
        let bands = split.map_or_else(Vec::new, |split| {
            split
                .names()
                .iter()
                .zip(&by_band)
                .map(|(name, band)| Band {
                    band: name,
                    counts: band.finish(counted, Vec::new()),
                })
                .collect()
        });
        Ok(total.finish(counted, bands))
    }

    /// Every member of the label group, with whether they met a shut door in
    /// each read trial of the use.
    pub fn members(&self, use_id: &str) -> Result<Vec<Member>, String> {
        let group = self.drug_use(use_id)?;
        let trials = group
            .trials
            .iter()
            .map(|(nct, kinds)| self.trial(nct).map(|rules| (rules, kinds)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(group
            .members
            .iter()
            .map(|&row| {
                let met = met_everywhere(&trials, row);
                Member {
                    row,
                    weight: self.people.weight[row],
                    who: met.who,
                    any: met.any,
                    strict: met.strict,
                }
            })
            .collect())
    }

    /// Whether one rule turns each person of the survey away, by its place in
    /// the trial.
    pub fn turned_away(&self, nct: &str, place: usize) -> Result<Vec<bool>, String> {
        let rules = self.trial(nct)?;
        let rule = rules
            .get(place)
            .ok_or_else(|| format!("{nct}: no rule at place {place}"))?;
        Ok(rule.verdicts.iter().map(|v| *v == Verdict::Shut).collect())
    }

    fn total(&self, group: &DrugUse) -> Tally {
        Tally {
            n: group.members.len(),
            weight: group
                .members
                .iter()
                .map(|&row| self.people.weight[row])
                .sum(),
        }
    }

    fn count(
        &self,
        group: &DrugUse,
        rules: &[Rule],
        kinds: &[Kind],
        changed: &BTreeMap<usize, Vec<Verdict>>,
    ) -> Counts {
        let mut tallies = std::iter::repeat_with(DoorTally::default)
            .take(rules.len())
            .collect::<Vec<_>>();
        let mut first_shut = vec![-1; group.members.len()];
        let mut shut_who = vec![false; group.members.len()];
        for (index, ((rule, kind), tally)) in rules.iter().zip(kinds).zip(&mut tallies).enumerate()
        {
            let verdicts = changed.get(&index).unwrap_or(&rule.verdicts);
            let is_who = *kind == Kind::Who;
            for ((&row, first), who) in group.members.iter().zip(&mut first_shut).zip(&mut shut_who)
            {
                match verdicts[row] {
                    Verdict::Shut => {
                        let weight = self.people.weight[row];
                        tally.shut.add(weight);
                        *who |= is_who;
                        if *first < 0 {
                            tally.first.add(weight);
                            *first = index as i32;
                        }
                    }
                    Verdict::Fog => tally.fog.add(self.people.weight[row]),
                    Verdict::Open => {}
                }
            }
        }
        let total = self.total(group);
        let who = group
            .members
            .iter()
            .zip(shut_who)
            .filter(|(_, who)| *who)
            .map(|(&row, _)| self.people.weight[row])
            .sum();
        let any = tallies.iter().map(|t| t.first.weight).sum();
        Counts {
            group: total.group(),
            shut_who: total.share(who),
            shut_any: total.share(any),
            doors: rules
                .iter()
                .zip(tallies)
                .map(|(rule, tally)| DoorCount {
                    rule_id: rule.id.clone(),
                    shut_alone: total.share(tally.shut.weight),
                    shut_in_order: total.share(tally.first.weight),
                    fog_alone: total.share(tally.fog.weight),
                    n_shut: tally.shut.n,
                    n_first: tally.first.n,
                    n_fog: tally.fog.n,
                })
                .collect(),
            first_shut,
            members: group.members.clone(),
        }
    }
}
