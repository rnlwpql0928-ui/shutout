use super::{parse, Expression, FactType, Gap, Node, Op, Prescriptions, Range, Truth};

/// One whole survey: the fact columns and the medicines people take.
pub(crate) struct Survey<'a> {
    pub(crate) columns: &'a [Vec<f64>],
    pub(crate) prescriptions: &'a Prescriptions,
    pub(crate) n: usize,
}

impl Expression {
    pub(crate) fn population(&self, crowd: &Survey<'_>) -> Vec<Truth> {
        self.root.population(crowd)
    }
}

enum Numbers<'a> {
    Column(&'a [f64]),
    Constant(f64),
    Counts(Vec<Range>),
}

impl Numbers<'_> {
    fn at(&self, row: usize) -> Option<Range> {
        match self {
            Self::Column(column) => {
                let value = column[row];
                (!value.is_nan()).then_some(Range::point(value))
            }
            Self::Constant(value) => Some(Range::point(*value)),
            Self::Counts(counts) => Some(counts[row]),
        }
    }
}

impl Node {
    fn population(&self, crowd: &Survey<'_>) -> Vec<Truth> {
        let columns = crowd.columns;
        let n = crowd.n;
        match self {
            Self::Bool(value) => vec![Truth::from_bool(*value); n],
            Self::Fact(index, _, _) => columns[*index]
                .iter()
                .map(|&value| {
                    if value.is_nan() {
                        Truth::Unknown
                    } else {
                        Truth::from_bool(value != 0.)
                    }
                })
                .collect(),
            Self::Gap(Gap::Promise, _) => vec![Truth::True; n],
            Self::Drugs(names) => (0..n)
                .map(|row| crowd.prescriptions.truth(row, names))
                .collect(),
            Self::Not(node) => {
                let mut values = node.population(crowd);
                for value in &mut values {
                    *value = !*value;
                }
                values
            }
            Self::And(nodes) => logical(nodes, crowd, Truth::True, Truth::and),
            Self::Or(nodes) => logical(nodes, crowd, Truth::False, Truth::or),
            Self::Chain(nodes, ops) => compare(nodes, ops, crowd),
            _ => vec![Truth::Unknown; n],
        }
    }

    fn numbers<'a>(&self, crowd: &'a Survey<'_>) -> Numbers<'a> {
        match self {
            Self::Number(value, _) => Numbers::Constant(*value),
            Self::Fact(index, _, _) => Numbers::Column(&crowd.columns[*index]),
            Self::Count(nodes) => {
                let mut counts = vec![
                    Range {
                        lo: 0.,
                        hi: 0.,
                        discrete: true
                    };
                    crowd.n
                ];
                for node in nodes {
                    for (count, value) in counts.iter_mut().zip(node.population(crowd)) {
                        count.lo += f64::from(u8::from(value == Truth::True));
                        count.hi += f64::from(u8::from(value != Truth::False));
                    }
                }
                Numbers::Counts(counts)
            }
            _ => Numbers::Constant(f64::NAN),
        }
    }
}

fn logical(
    nodes: &[Node],
    crowd: &Survey<'_>,
    identity: Truth,
    combine: fn(Truth, Truth) -> Truth,
) -> Vec<Truth> {
    let Some((first, rest)) = nodes.split_first() else {
        return vec![identity; crowd.n];
    };
    let mut result = first.population(crowd);
    for node in rest {
        for (left, right) in result.iter_mut().zip(node.population(crowd)) {
            *left = combine(*left, right);
        }
    }
    result
}

fn compare(nodes: &[Node], ops: &[Op], crowd: &Survey<'_>) -> Vec<Truth> {
    let mut output = vec![Truth::True; crowd.n];
    let Some((first, rest)) = nodes.split_first() else {
        return output;
    };
    if parse::kind(first) == FactType::Bool {
        let mut left = first.population(crowd);
        for node in rest {
            let right = node.population(crowd);
            for ((result, &a), &b) in output.iter_mut().zip(&left).zip(&right) {
                let truth = if a == Truth::Unknown || b == Truth::Unknown {
                    Truth::Unknown
                } else {
                    Truth::from_bool(a == b)
                };
                *result = result.and(truth);
            }
            left = right;
        }
    } else {
        let mut left = first.numbers(crowd);
        for (op, node) in ops.iter().zip(rest) {
            let right = node.numbers(crowd);
            match (&left, &right) {
                (Numbers::Column(column), Numbers::Constant(value)) => {
                    compare_column(&mut output, column, *op, *value)
                }
                (Numbers::Constant(value), Numbers::Column(column)) => {
                    compare_column(&mut output, column, op.reverse(), *value)
                }
                _ => {
                    for (row, result) in output.iter_mut().enumerate() {
                        let truth = match (left.at(row), right.at(row)) {
                            (Some(a), Some(b)) => op.compare(a, b),
                            _ => Truth::Unknown,
                        };
                        *result = result.and(truth);
                    }
                }
            }
            left = right;
        }
    }
    output
}

fn compare_column(output: &mut [Truth], column: &[f64], op: Op, value: f64) {
    let value = Range::point(value);
    for (result, &left) in output.iter_mut().zip(column) {
        let truth = if left.is_nan() {
            Truth::Unknown
        } else {
            op.compare(Range::point(left), value)
        };
        *result = result.and(truth);
    }
}
