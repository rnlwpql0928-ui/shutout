mod parse;
mod population;
mod print;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{Fact, FactType, Limit};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Truth {
    False,
    Unknown,
    True,
}

impl Truth {
    pub fn and(self, other: Self) -> Self {
        std::cmp::min(self, other)
    }

    pub fn or(self, other: Self) -> Self {
        std::cmp::max(self, other)
    }

    pub fn from_bool(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }
}

impl std::ops::Not for Truth {
    type Output = Self;

    fn not(self) -> Self {
        match self {
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
            Self::True => Self::False,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gap {
    Ask,
    Promise,
    Judge,
    Vague,
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Op {
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = ">")]
    Gt,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = "==")]
    Eq,
}

impl Op {
    fn reverse(self) -> Self {
        match self {
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
            Self::Eq => Self::Eq,
        }
    }

    fn compare(self, left: Range, right: Range) -> Truth {
        use Truth::{False, True, Unknown};
        match self {
            Self::Lt if left.hi < right.lo => True,
            Self::Lt if left.lo >= right.hi => False,
            Self::Le if left.hi <= right.lo => True,
            Self::Le if left.lo > right.hi => False,
            Self::Gt | Self::Ge => self.reverse().compare(right, left),
            Self::Eq if left.lo == left.hi && right.lo == right.hi => {
                Truth::from_bool(left.lo == right.lo)
            }
            Self::Eq if left.hi < right.lo || right.hi < left.lo => False,
            Self::Eq
                if (left.discrete || right.discrete)
                    && left.lo.max(right.lo).ceil() > left.hi.min(right.hi).floor() =>
            {
                False
            }
            _ => Unknown,
        }
    }
}

#[derive(Clone, Copy)]
struct Range {
    lo: f64,
    hi: f64,
    discrete: bool,
}

impl Range {
    fn point(value: f64) -> Self {
        Self {
            lo: value,
            hi: value,
            discrete: false,
        }
    }
}

#[derive(Clone, Debug)]
enum Node {
    Bool(bool),
    Number(f64, usize),
    Fact(usize, String, FactType),
    Gap(Gap, String),
    Not(Box<Node>),
    And(Vec<Node>),
    Or(Vec<Node>),
    Count(Vec<Node>),
    Chain(Vec<Node>, Vec<Op>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub value: f64,
    pub count_threshold: bool,
}

#[derive(Clone, Debug)]
pub struct Expression {
    root: Node,
}

impl Expression {
    pub fn parse(source: &str, facts: &[Fact]) -> Result<Self, String> {
        let facts = facts
            .iter()
            .enumerate()
            .map(|(index, fact)| (fact.name.as_str(), (index, fact.kind)))
            .collect();
        parse::parse(source, &facts)
    }

    pub fn evaluate(
        &self,
        fact: impl Fn(usize) -> Option<f64>,
        answers: &BTreeMap<String, bool>,
    ) -> Truth {
        self.root.truth(&fact, answers)
    }

    pub(crate) fn crowd(&self, fact: impl Fn(usize) -> Option<f64>) -> Truth {
        self.root.truth(&fact, &())
    }

    pub(crate) fn uses(&self, mut include: impl FnMut(usize, bool) -> bool) -> bool {
        let mut found = false;
        self.root.visit(false, &mut |node, negated| {
            if let Node::Fact(index, _, _) = node {
                found |= include(*index, negated);
            }
        });
        found
    }

    pub(crate) fn questions(&self, answers: &BTreeMap<String, bool>) -> (Vec<String>, Vec<String>) {
        let (mut asks, mut promises) = (Vec::new(), Vec::new());
        self.root.visit(false, &mut |node, _| {
            if let Node::Gap(kind, text) = node {
                let list = match kind {
                    Gap::Ask if !answers.contains_key(text) => &mut asks,
                    Gap::Promise => &mut promises,
                    _ => return,
                };
                if !list.contains(text) {
                    list.push(text.clone());
                }
            }
        });
        (asks, promises)
    }

    pub fn numbers(&self) -> Vec<Number> {
        let mut numbers = BTreeMap::new();
        self.root.visit(false, &mut |node, _| match node {
            Node::Number(value, slot) => {
                numbers.entry(*slot).or_insert(Number {
                    value: *value,
                    count_threshold: false,
                });
            }
            Node::Chain(nodes, operators) => {
                for (pair, op) in nodes.windows(2).zip(operators) {
                    if let [Node::Count(_), Node::Number(value, slot)] = pair {
                        if matches!((op, *value), (Op::Ge, 1.) | (Op::Gt, 0.)) {
                            numbers.insert(
                                *slot,
                                Number {
                                    value: *value,
                                    count_threshold: true,
                                },
                            );
                        }
                    }
                }
            }
            _ => {}
        });
        numbers.into_values().collect()
    }

    pub(crate) fn limits(&self, rule: &str) -> Vec<Limit> {
        let mut limits = Vec::new();
        self.root.visit(false, &mut |node, _| {
            if let Node::Chain(nodes, ops) = node {
                for (pair, op) in nodes.windows(2).zip(ops) {
                    let (name, value, slot, op) = match pair {
                        [Node::Fact(_, name, _), Node::Number(value, slot)] => {
                            (name, value, slot, *op)
                        }
                        [Node::Number(value, slot), Node::Fact(_, name, _)] => {
                            (name, value, slot, op.reverse())
                        }
                        _ => continue,
                    };
                    limits.push(Limit::new(rule, *slot, name, op.to_string(), *value));
                }
            }
        });
        limits.sort_by_key(|limit| limit.slot);
        limits
    }

    pub(crate) fn replace(&mut self, slot: usize, value: f64) {
        self.root.replace(slot, value);
    }
}

trait Answers {
    fn answer(&self, question: &str) -> Truth;
}

impl Answers for () {
    fn answer(&self, _: &str) -> Truth {
        Truth::Unknown
    }
}

impl Answers for BTreeMap<String, bool> {
    fn answer(&self, question: &str) -> Truth {
        self.get(question)
            .copied()
            .map_or(Truth::Unknown, Truth::from_bool)
    }
}

impl Node {
    fn visit(&self, under_not: bool, visit: &mut impl FnMut(&Node, bool)) {
        visit(self, under_not);
        match self {
            Self::Not(node) => node.visit(true, visit),
            Self::And(nodes) | Self::Or(nodes) | Self::Count(nodes) | Self::Chain(nodes, _) => {
                for node in nodes {
                    node.visit(under_not, visit);
                }
            }
            _ => {}
        }
    }

    fn replace(&mut self, slot: usize, value: f64) {
        match self {
            Self::Number(old, target) if *target == slot => *old = value,
            Self::Not(node) => node.replace(slot, value),
            Self::And(nodes) | Self::Or(nodes) | Self::Count(nodes) | Self::Chain(nodes, _) => {
                for node in nodes {
                    node.replace(slot, value);
                }
            }
            _ => {}
        }
    }

    fn truth(&self, fact: &impl Fn(usize) -> Option<f64>, answers: &impl Answers) -> Truth {
        use Truth::{False, True, Unknown};
        match self {
            Self::Bool(value) => Truth::from_bool(*value),
            Self::Fact(index, _, _) => fact(*index).map_or(Unknown, |v| Truth::from_bool(v != 0.)),
            Self::Gap(Gap::Promise, _) => True,
            Self::Gap(Gap::Ask, question) => answers.answer(question),
            Self::Not(node) => !node.truth(fact, answers),
            Self::And(nodes) => {
                let mut result = True;
                for node in nodes {
                    result = result.and(node.truth(fact, answers));
                    if result == False {
                        break;
                    }
                }
                result
            }
            Self::Or(nodes) => {
                let mut result = False;
                for node in nodes {
                    result = result.or(node.truth(fact, answers));
                    if result == True {
                        break;
                    }
                }
                result
            }
            Self::Chain(nodes, ops) => {
                let mut result = True;
                let boolean = nodes
                    .first()
                    .is_some_and(|node| parse::kind(node) == FactType::Bool);
                let mut values = nodes.iter().map(|node| {
                    if boolean {
                        match node.truth(fact, answers) {
                            True => Some(Range::point(1.)),
                            False => Some(Range::point(0.)),
                            Unknown => None,
                        }
                    } else {
                        node.range(fact, answers)
                    }
                });
                let Some(mut left) = values.next() else {
                    return result;
                };
                for (op, right) in ops.iter().zip(values) {
                    result = result.and(match (left, right) {
                        (Some(a), Some(b)) => op.compare(a, b),
                        _ => Unknown,
                    });
                    if result == False {
                        break;
                    }
                    left = right;
                }
                result
            }
            _ => Unknown,
        }
    }

    fn range(&self, fact: &impl Fn(usize) -> Option<f64>, answers: &impl Answers) -> Option<Range> {
        match self {
            Self::Number(value, _) => Some(Range::point(*value)),
            Self::Fact(index, _, _) => fact(*index).map(Range::point),
            Self::Count(nodes) => {
                let (mut lo, mut hi) = (0., 0.);
                for node in nodes {
                    match node.truth(fact, answers) {
                        Truth::True => {
                            lo += 1.;
                            hi += 1.;
                        }
                        Truth::Unknown => hi += 1.,
                        Truth::False => {}
                    }
                }
                Some(Range {
                    lo,
                    hi,
                    discrete: true,
                })
            }
            _ => None,
        }
    }
}
