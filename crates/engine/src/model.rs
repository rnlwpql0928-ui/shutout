use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::language::{Patient, Prescriptions, Survey, Used, Visitor};
use crate::{Expression, Truth};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FactType {
    Bool,
    Number,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Fact {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: FactType,
    pub role: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Admit,
    Refuse,
}

impl Side {
    pub fn verdict(self, truth: Truth) -> Verdict {
        match (self, truth) {
            (_, Truth::Unknown) => Verdict::Fog,
            (Self::Admit, Truth::True) | (Self::Refuse, Truth::False) => Verdict::Open,
            _ => Verdict::Shut,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Open,
    Shut,
    Fog,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Who,
    Stage,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Settlement {
    Both,
    Third,
    /// Put right against the page after the readings were settled; the record
    /// of what it was before travels with the rule as `corrected`.
    Page,
    Open,
}

/// The kind of one door, set by code, never by a model: `stage` when the
/// expression uses a target fact of the drug use, or when an `admit` rule
/// demands an illness, a lab problem or a drug.
pub fn kind_of(side: Side, expr: &Expression, facts: &[Fact], target_facts: &[String]) -> Kind {
    let targets = target_facts
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let stage = expr.uses(|used, under_not| match used {
        Used::Fact(index) => {
            let fact = &facts[index];
            targets.contains(fact.name.as_str())
                || (matches!(side, Side::Admit)
                    && !under_not
                    && matches!(fact.role.as_str(), "illness" | "drug"))
        }
        // A `takes` atom is a fact about a drug.
        Used::Takes => matches!(side, Side::Admit) && !under_not,
    });
    if stage {
        Kind::Stage
    } else {
        Kind::Who
    }
}

/// A rule is firm when it leans on nothing that could change by the next visit
/// or that the survey only stands in for: no medicine, no blood pressure of a
/// single day, no guess at the type of diabetes. One such mention anywhere
/// leaves the whole rule out of the strict floor.
fn is_firm(expr: &Expression, facts: &[Fact]) -> bool {
    !expr.uses(|used, _| match used {
        Used::Fact(index) => {
            let name = facts[index].name.as_str();
            name.starts_with("on_")
                || name.ends_with("_kinds")
                || matches!(
                    name,
                    "systolic_bp" | "diastolic_bp" | "likely_type1_diabetes"
                )
        }
        Used::Takes => true,
    })
}

#[derive(Deserialize)]
struct RuleInput {
    id: String,
    side: Side,
    expr: String,
    settled_by: Settlement,
}

#[derive(Deserialize)]
struct UseInput {
    id: String,
    for_expr: String,
    target_facts: Vec<String>,
    trials: Vec<String>,
}

#[derive(Deserialize)]
struct TrialInput {
    rules: Vec<RuleInput>,
    /// `"unread"` marks a listed trial whose protocol text could not be read.
    /// Such a trial has no doors, so it takes no part in `everywhere`.
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
struct BundleInput {
    facts: Vec<Fact>,
    uses: Vec<UseInput>,
    trials: BTreeMap<String, TrialInput>,
}

#[derive(Deserialize)]
struct PeopleInput {
    n: usize,
    weight: Vec<f64>,
    facts: BTreeMap<String, Vec<Value>>,
    #[serde(default)]
    drugs: Vec<String>,
    #[serde(default)]
    takes: Vec<Option<Vec<u32>>>,
}

pub struct People {
    pub(crate) columns: Vec<Vec<f64>>,
    pub(crate) weight: Vec<f64>,
    pub(crate) prescriptions: Prescriptions,
}

impl People {
    pub fn parse(json: &str, facts: &[Fact]) -> Result<Self, String> {
        let mut input: PeopleInput =
            serde_json::from_str(json).map_err(|e| format!("people: {e}"))?;
        if input.weight.len() != input.n
            || input
                .weight
                .iter()
                .any(|w| !w.is_finite() || *w < 0. || w.fract() != 0.)
            || !input.weight.iter().sum::<f64>().is_finite()
        {
            return Err("people: expected one nonnegative whole weight per person".into());
        }
        if !input.takes.is_empty() && input.takes.len() != input.n {
            return Err("people: wrong length for takes".into());
        }
        let mut seen = BTreeSet::new();
        if input.drugs.iter().any(|drug| !seen.insert(drug)) {
            return Err("people: duplicate drug name".into());
        }
        if let Some(bad) = input
            .takes
            .iter()
            .flatten()
            .flatten()
            .find(|&&index| index as usize >= input.drugs.len())
        {
            return Err(format!("people: drug index {bad} is out of range"));
        }
        let prescriptions = Prescriptions::new(&input.drugs, input.takes);
        let mut columns = Vec::with_capacity(facts.len());
        for fact in facts {
            let column = if let Some(column) = input.facts.remove(&fact.name) {
                if column.len() != input.n {
                    return Err(format!("people: wrong length for {}", fact.name));
                }
                column
                    .into_iter()
                    .enumerate()
                    .map(|(row, v)| {
                        value(&v, fact.kind)
                            .map(|v| v.unwrap_or(f64::NAN))
                            .map_err(|e| format!("people: {} row {}: {e}", fact.name, row + 1))
                    })
                    .collect::<Result<_, _>>()?
            } else {
                vec![f64::NAN; input.n]
            };
            columns.push(column);
        }
        Ok(Self {
            columns,
            weight: input.weight,
            prescriptions,
        })
    }

    pub fn len(&self) -> usize {
        self.weight.len()
    }

    pub fn is_empty(&self) -> bool {
        self.weight.is_empty()
    }

    pub fn get(&self, fact: usize, row: usize) -> Option<f64> {
        self.columns
            .get(fact)?
            .get(row)
            .copied()
            .filter(|v| !v.is_nan())
    }

    pub fn truth(&self, expr: &Expression, row: usize) -> Truth {
        let patient = Patient {
            prescriptions: &self.prescriptions,
            row,
        };
        expr.truth(|fact| self.get(fact, row), &patient)
    }

    pub(crate) fn survey(&self) -> Survey<'_> {
        Survey {
            columns: &self.columns,
            prescriptions: &self.prescriptions,
            n: self.len(),
        }
    }
}

/// The medicine names a visitor typed in `facts.medicines`.
fn medicines(facts: &BTreeMap<String, Value>) -> Result<Option<Vec<String>>, String> {
    let Some(value) = facts.get("medicines").filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    value
        .as_array()
        .map(|list| {
            list.iter()
                .map(|name| {
                    name.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "medicines: expected a list of names".to_owned())
                })
                .collect()
        })
        .unwrap_or_else(|| Err("medicines: expected a list of names".to_owned()))
        .map(Some)
}

fn value(value: &Value, kind: FactType) -> Result<Option<f64>, &'static str> {
    if value.is_null() {
        return Ok(None);
    }
    match kind {
        FactType::Bool => value
            .as_bool()
            .map(|v| if v { 1. } else { 0. })
            .or_else(|| value.as_f64().filter(|v| *v == 0. || *v == 1.))
            .map(Some)
            .ok_or("expected yes/no"),
        FactType::Number => value
            .as_f64()
            .filter(|v| v.is_finite())
            .map(Some)
            .ok_or("expected a finite number"),
    }
}

pub(crate) struct Rule {
    pub(crate) id: String,
    pub(crate) side: Side,
    pub(crate) expr: Expression,
    pub(crate) unsettled: bool,
    /// Whether the rule still counts in the strict floor.
    pub(crate) firm: bool,
    pub(crate) verdicts: Vec<Verdict>,
}

impl Rule {
    pub(crate) fn verdict(&self, truth: Truth) -> Verdict {
        if self.unsettled {
            Verdict::Fog
        } else {
            self.side.verdict(truth)
        }
    }

    pub(crate) fn evaluate_crowd(&self, people: &People, expr: &Expression) -> Vec<Verdict> {
        if self.unsettled {
            vec![Verdict::Fog; people.len()]
        } else {
            expr.population(&people.survey())
                .into_iter()
                .map(|truth| self.side.verdict(truth))
                .collect()
        }
    }
}

pub(crate) struct DrugUse {
    pub(crate) members: Vec<usize>,
    /// The listed trials that have settled rules, with their door kinds.
    pub(crate) trials: BTreeMap<String, Vec<Kind>>,
    /// The listed trials with no rules: no doors, no counts. They are left out
    /// of `everywhere`.
    pub(crate) unread: BTreeSet<String>,
    /// Every listed trial id, in the order the drug use gives them.
    pub(crate) listed: Vec<String>,
}

pub struct Engine {
    pub(crate) facts: Vec<Fact>,
    pub(crate) people: People,
    pub(crate) uses: BTreeMap<String, DrugUse>,
    pub(crate) trials: BTreeMap<String, Vec<Rule>>,
}

#[derive(Serialize)]
pub struct MeDoor {
    pub rule_id: String,
    pub verdict: Verdict,
    pub asks: Vec<String>,
    pub promises: Vec<String>,
}

#[derive(Serialize)]
pub struct Limit {
    pub rule_id: String,
    pub slot: usize,
    pub fact: String,
    pub op: String,
    pub value: f64,
}

impl Limit {
    pub(crate) fn new(rule_id: &str, slot: usize, fact: &str, op: String, value: f64) -> Self {
        Self {
            rule_id: rule_id.into(),
            slot,
            fact: fact.into(),
            op,
            value,
        }
    }
}

/// One thing a visitor changed about a trial's rules.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Change {
    /// A number in the rule was moved.
    Limit {
        rule_id: String,
        slot: usize,
        value: f64,
    },
    /// The whole rule was dropped (`off` is true) or kept.
    Door { rule_id: String, off: bool },
}

impl Engine {
    pub fn new(bundle_json: &str, people_json: &str) -> Result<Self, String> {
        let input: BundleInput =
            serde_json::from_str(bundle_json).map_err(|e| format!("bundle: {e}"))?;
        let facts = input.facts;
        let mut names = BTreeSet::new();
        if facts.iter().any(|fact| !names.insert(&fact.name)) {
            return Err("bundle: duplicate fact name".into());
        }
        let people = People::parse(people_json, &facts)?;
        let mut trials = BTreeMap::new();
        let mut unread_trials = BTreeSet::new();
        for (nct, trial) in input.trials {
            // A trial that was not read has no doors at all: it is not a trial
            // of the engine, and asking for it is an error, like an unknown one.
            if trial.status.as_deref() == Some("unread") || trial.rules.is_empty() {
                unread_trials.insert(nct);
                continue;
            }
            let mut ids = BTreeSet::new();
            let mut rules = Vec::new();
            for input in trial.rules {
                if !ids.insert(input.id.clone()) {
                    return Err(format!("{nct}: duplicate rule '{}'", input.id));
                }
                let expr = Expression::parse(&input.expr, &facts)
                    .map_err(|e| format!("{}: {e}", input.id))?;
                let mut rule = Rule {
                    id: input.id,
                    side: input.side,
                    firm: is_firm(&expr, &facts),
                    expr,
                    unsettled: matches!(input.settled_by, Settlement::Open),
                    verdicts: Vec::new(),
                };
                rule.verdicts = rule.evaluate_crowd(&people, &rule.expr);
                rules.push(rule);
            }
            trials.insert(nct, rules);
        }
        let mut uses = BTreeMap::new();
        for input in input.uses {
            let expr = Expression::parse(&input.for_expr, &facts)
                .map_err(|e| format!("{}: {e}", input.id))?;
            let members = (0..people.len())
                .filter(|&row| people.truth(&expr, row) == Truth::True)
                .collect();
            let targets = input.target_facts.clone();
            if let Some(target) = targets.iter().find(|name| !names.contains(*name)) {
                return Err(format!("{}: unknown target fact '{target}'", input.id));
            }
            let mut kinds = BTreeMap::new();
            let mut unread = BTreeSet::new();
            let mut listed = Vec::new();
            for nct in input.trials {
                listed.push(nct.clone());
                if unread_trials.contains(&nct) {
                    unread.insert(nct.clone());
                    continue;
                }
                let rules = trials
                    .get(&nct)
                    .ok_or_else(|| format!("{}: missing trial '{nct}'", input.id))?;
                let classified = rules
                    .iter()
                    .map(|rule| kind_of(rule.side, &rule.expr, &facts, &targets))
                    .collect();
                if kinds.insert(nct.clone(), classified).is_some() {
                    return Err(format!("{}: duplicate trial '{nct}'", input.id));
                }
            }
            if uses
                .insert(
                    input.id.clone(),
                    DrugUse {
                        members,
                        trials: kinds,
                        unread,
                        listed,
                    },
                )
                .is_some()
            {
                return Err(format!("duplicate use '{}'", input.id));
            }
        }
        Ok(Self {
            facts,
            people,
            uses,
            trials,
        })
    }

    pub fn me(
        &self,
        nct: &str,
        facts: &BTreeMap<String, Value>,
        answers: &BTreeMap<String, bool>,
    ) -> Result<Vec<MeDoor>, String> {
        let rules = self.trial(nct)?;
        let medicines = medicines(facts)?;
        let values = self
            .facts
            .iter()
            .map(|fact| {
                facts
                    .get(&fact.name)
                    .map_or(Ok(None), |v| value(v, fact.kind))
                    .map_err(|e| format!("{}: {e}", fact.name))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for name in facts.keys() {
            if name != "medicines" && !self.facts.iter().any(|fact| &fact.name == name) {
                return Err(format!("unknown fact '{name}'"));
            }
        }
        let visitor = Visitor {
            answers,
            medicines: medicines.as_deref(),
        };
        Ok(rules
            .iter()
            .map(|rule| {
                let (asks, promises) = rule.expr.questions(&visitor);
                let truth = rule
                    .expr
                    .truth(|index| values.get(index).copied().flatten(), &visitor);
                MeDoor {
                    rule_id: rule.id.clone(),
                    verdict: rule.verdict(truth),
                    asks,
                    promises,
                }
            })
            .collect())
    }

    pub fn limits(&self, nct: &str) -> Result<Vec<Limit>, String> {
        Ok(self
            .trial(nct)?
            .iter()
            .flat_map(|rule| rule.expr.limits(&rule.id))
            .collect())
    }

    pub fn kinds(&self, use_id: &str, nct: &str) -> Result<&[Kind], String> {
        let use_ = self.drug_use(use_id)?;
        if use_.unread.contains(nct) {
            return Err(format!("trial '{nct}' was not read: it has no doors"));
        }
        use_.trials
            .get(nct)
            .map(Vec::as_slice)
            .ok_or_else(|| format!("trial '{nct}' is not listed for use '{use_id}'"))
    }

    pub(crate) fn drug_use(&self, id: &str) -> Result<&DrugUse, String> {
        self.uses
            .get(id)
            .ok_or_else(|| format!("unknown use '{id}'"))
    }

    pub(crate) fn trial(&self, id: &str) -> Result<&[Rule], String> {
        self.trials
            .get(id)
            .map(Vec::as_slice)
            .ok_or_else(|| format!("unknown trial '{id}'"))
    }
}
