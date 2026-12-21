use super::{Expression, Gap, Node, Op};
use std::fmt::{self, Display, Formatter, Write};

impl Display for Expression {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.root.print(f, 0)
    }
}

impl Display for Op {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Eq => "==",
        })
    }
}

impl Node {
    fn print(&self, f: &mut Formatter<'_>, parent: u8) -> fmt::Result {
        let level = match self {
            Self::Or(_) => 1,
            Self::And(_) => 2,
            Self::Not(_) => 3,
            Self::Chain(..) => 4,
            _ => 5,
        };
        let wrap = level < parent;
        if wrap {
            f.write_char('(')?;
        }
        match self {
            Self::Bool(value) => write!(f, "{value}")?,
            Self::Number(value, _) => write!(f, "{value}")?,
            Self::Fact(_, name, _) => f.write_str(name)?,
            Self::Gap(gap, description) => {
                let name = match gap {
                    Gap::Ask => "ask",
                    Gap::Promise => "promise",
                    Gap::Judge => "judge",
                    Gap::Vague => "vague",
                };
                let description = serde_json::to_string(description).map_err(|_| fmt::Error)?;
                write!(f, "{name}({description})")?;
            }
            Self::Drugs(names) => {
                f.write_str("takes(")?;
                for (index, name) in names.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    let name = serde_json::to_string(name).map_err(|_| fmt::Error)?;
                    f.write_str(&name)?;
                }
                f.write_char(')')?;
            }
            Self::Not(node) => {
                f.write_str("not ")?;
                node.print(f, level)?;
            }
            Self::And(nodes) | Self::Or(nodes) | Self::Count(nodes) => {
                let (separator, precedence) = match self {
                    Self::And(_) => (" and ", level + 1),
                    Self::Or(_) => (" or ", level + 1),
                    _ => (", ", 0),
                };
                if matches!(self, Self::Count(_)) {
                    f.write_str("count(")?;
                }
                for (index, node) in nodes.iter().enumerate() {
                    if index > 0 {
                        f.write_str(separator)?;
                    }
                    node.print(f, precedence)?;
                }
                if matches!(self, Self::Count(_)) {
                    f.write_char(')')?;
                }
            }
            Self::Chain(nodes, ops) => {
                if let Some((first, rest)) = nodes.split_first() {
                    first.print(f, level + 1)?;
                    for (op, node) in ops.iter().zip(rest) {
                        write!(f, " {op} ")?;
                        node.print(f, level + 1)?;
                    }
                }
            }
        }
        if wrap {
            f.write_char(')')?;
        }
        Ok(())
    }
}
