use super::{Expression, FactType, Gap, Node, Op};
use std::collections::BTreeMap;

const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Word(&'a str),
    Number(&'a str),
    Quoted(&'a str),
    Punctuation(char),
    Operator(&'a str),
    End,
    Invalid,
}

struct Parser<'a, 'b> {
    source: &'a str,
    facts: &'b BTreeMap<&'b str, (usize, FactType)>,
    token: Token<'a>,
    start: usize,
    end: usize,
    numbers: usize,
}

pub(super) fn parse(
    source: &str,
    facts: &BTreeMap<&str, (usize, FactType)>,
) -> Result<Expression, String> {
    let mut parser = Parser {
        source,
        facts,
        token: Token::End,
        start: 0,
        end: 0,
        numbers: 0,
    };
    parser.advance();
    let root = parser.expression(0)?;
    if parser.token != Token::End {
        return Err(parser.error("unexpected token"));
    }
    require(&parser, &root, FactType::Bool, 0)?;
    Ok(Expression { root })
}

impl Parser<'_, '_> {
    fn error(&self, message: &str) -> String {
        self.error_at(self.start, message)
    }

    fn error_at(&self, start: usize, message: &str) -> String {
        format!(
            "column {}: {message}",
            self.source[..start].chars().count() + 1
        )
    }

    fn advance(&mut self) {
        let remaining = &self.source[self.end..];
        let input = remaining.trim_start();
        self.start = self.source.len() - input.len();
        let (token, size) = lex(input);
        self.end = self.start + size;
        self.token = token;
    }

    fn take(&mut self, token: Token<'_>) -> bool {
        if self.token == token {
            self.advance();
            true
        } else {
            false
        }
    }

    fn punctuation(&mut self, ch: char) -> Result<(), String> {
        if self.take(Token::Punctuation(ch)) {
            Ok(())
        } else {
            Err(self.error(&format!("expected '{ch}'")))
        }
    }

    fn expression(&mut self, depth: usize) -> Result<Node, String> {
        self.logical(depth, false)
    }

    fn logical(&mut self, depth: usize, and: bool) -> Result<Node, String> {
        let operand = |p: &mut Self| {
            if and {
                p.negate(depth)
            } else {
                p.logical(depth, true)
            }
        };
        let start = self.start;
        let first = operand(self)?;
        let operator = Token::Word(if and { "and" } else { "or" });
        if self.token != operator {
            return Ok(first);
        }
        require(self, &first, FactType::Bool, start)?;
        let mut nodes = vec![first];
        while self.take(operator) {
            let start = self.start;
            let next = operand(self)?;
            require(self, &next, FactType::Bool, start)?;
            nodes.push(next);
        }
        Ok(if and {
            Node::And(nodes)
        } else {
            Node::Or(nodes)
        })
    }

    fn negate(&mut self, depth: usize) -> Result<Node, String> {
        self.depth(depth)?;
        if self.take(Token::Word("not")) {
            let start = self.start;
            let node = self.negate(depth + 1)?;
            require(self, &node, FactType::Bool, start)?;
            return Ok(Node::Not(Box::new(node)));
        }
        self.compare(depth)
    }

    fn compare(&mut self, depth: usize) -> Result<Node, String> {
        let mut left_start = self.start;
        let first = self.atom(depth)?;
        if !matches!(self.token, Token::Operator(_)) {
            return Ok(first);
        }
        let mut left = kind(&first);
        let mut nodes = vec![first];
        let mut ops = Vec::new();
        while let Token::Operator(operator) = self.token {
            let op = match operator {
                "<" => Op::Lt,
                "<=" => Op::Le,
                ">" => Op::Gt,
                ">=" => Op::Ge,
                "==" => Op::Eq,
                _ => return Err(self.error("expected a comparison operator")),
            };
            if !matches!(op, Op::Eq) && left != FactType::Number {
                return Err(self.error_at(left_start, "ordered comparison needs a number"));
            }
            self.advance();
            let right_start = self.start;
            let right = self.atom(depth)?;
            require(self, &right, left, right_start)?;
            left = kind(&right);
            left_start = right_start;
            ops.push(op);
            nodes.push(right);
        }
        Ok(Node::Chain(nodes, ops))
    }

    fn atom(&mut self, depth: usize) -> Result<Node, String> {
        let token = self.token;
        let start = self.start;
        self.advance();
        match token {
            Token::Number(raw) => {
                let value = raw
                    .parse::<f64>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| self.error_at(start, "invalid finite number"))?;
                let slot = self.numbers;
                self.numbers += 1;
                Ok(Node::Number(value, slot))
            }
            Token::Word("true") => Ok(Node::Bool(true)),
            Token::Word("false") => Ok(Node::Bool(false)),
            Token::Punctuation('(') => {
                let node = self.expression(depth + 1)?;
                self.punctuation(')')?;
                Ok(node)
            }
            Token::Word("count") => {
                self.punctuation('(')?;
                let mut nodes = Vec::new();
                loop {
                    let start = self.start;
                    let node = self.expression(depth + 1)?;
                    require(self, &node, FactType::Bool, start)?;
                    nodes.push(node);
                    if !self.take(Token::Punctuation(',')) {
                        break;
                    }
                }
                self.punctuation(')')?;
                Ok(Node::Count(nodes))
            }
            Token::Word(word @ ("ask" | "promise" | "judge" | "vague")) => {
                self.punctuation('(')?;
                let Token::Quoted(raw) = self.token else {
                    return Err(self.error("expected a quoted string"));
                };
                let text =
                    serde_json::from_str(raw).map_err(|_| self.error("invalid quoted string"))?;
                self.advance();
                self.punctuation(')')?;
                let gap = match word {
                    "ask" => Gap::Ask,
                    "promise" => Gap::Promise,
                    "judge" => Gap::Judge,
                    _ => Gap::Vague,
                };
                Ok(Node::Gap(gap, text))
            }
            Token::Word("takes") => {
                self.punctuation('(')?;
                let mut names = Vec::new();
                loop {
                    let Token::Quoted(raw) = self.token else {
                        return Err(self.error("expected a quoted string"));
                    };
                    let name: String = serde_json::from_str(raw)
                        .map_err(|_| self.error("invalid quoted string"))?;
                    let name = super::drugs::normalize(&name);
                    if name.is_empty() {
                        return Err(self.error("expected a medicine name"));
                    }
                    if !names.contains(&name) {
                        names.push(name);
                    }
                    self.advance();
                    if !self.take(Token::Punctuation(',')) {
                        break;
                    }
                }
                self.punctuation(')')?;
                Ok(Node::Drugs(names))
            }
            Token::Word(word) => {
                let &(index, kind) = self
                    .facts
                    .get(word)
                    .ok_or_else(|| self.error_at(start, &format!("unknown fact '{word}'")))?;
                Ok(Node::Fact(index, word.into(), kind))
            }
            _ => Err(self.error_at(start, "expected an expression")),
        }
    }

    fn depth(&self, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            Err(self.error("nesting exceeds 64"))
        } else {
            Ok(())
        }
    }
}

pub(super) fn kind(node: &Node) -> FactType {
    match node {
        Node::Fact(_, _, kind) => *kind,
        Node::Number(..) | Node::Count(_) => FactType::Number,
        _ => FactType::Bool,
    }
}

fn require(
    parser: &Parser<'_, '_>,
    node: &Node,
    expected: FactType,
    start: usize,
) -> Result<(), String> {
    if kind(node) == expected {
        Ok(())
    } else {
        let message = match expected {
            FactType::Bool => "expected yes/no, found a number",
            FactType::Number => "expected a number, found yes/no",
        };
        Err(parser.error_at(start, message))
    }
}

fn lex(input: &str) -> (Token<'_>, usize) {
    let bytes = input.as_bytes();
    let Some(&first) = bytes.first() else {
        return (Token::End, 0);
    };
    match first {
        b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
            let end = bytes
                .iter()
                .take_while(|&&byte| byte.is_ascii_alphanumeric() || byte == b'_')
                .count();
            (Token::Word(&input[..end]), end)
        }
        b'0'..=b'9' | b'-' | b'+' | b'.' => {
            let mut end = 1;
            while let Some(&b) = bytes.get(end) {
                if !(b.is_ascii_digit()
                    || matches!(b, b'.' | b'e' | b'E')
                    || (matches!(b, b'+' | b'-') && matches!(bytes[end - 1], b'e' | b'E')))
                {
                    break;
                }
                end += 1;
            }
            (Token::Number(&input[..end]), end)
        }
        b'(' | b')' | b',' => (Token::Punctuation(char::from(first)), 1),
        b'<' | b'>' | b'=' => {
            let size = if bytes.get(1) == Some(&b'=') { 2 } else { 1 };
            (Token::Operator(&input[..size]), size)
        }
        b'"' => {
            let mut escaped = false;
            for (index, &b) in bytes.iter().enumerate().skip(1) {
                if b == b'"' && !escaped {
                    return (Token::Quoted(&input[..=index]), index + 1);
                }
                escaped = b == b'\\' && !escaped;
            }
            (Token::Invalid, input.len())
        }
        _ => (
            Token::Invalid,
            input.chars().next().map_or(0, char::len_utf8),
        ),
    }
}
