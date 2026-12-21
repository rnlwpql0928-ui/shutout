use regex::Regex;
use unicode_normalization::UnicodeNormalization;

pub(super) struct Lexer {
    tokens: Regex,
}

const UNITS: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: &[&str] = &[
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

impl Lexer {
    pub(super) fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            tokens: Regex::new(
                r"[+−-]?(?:[0-9]{1,3}(?:,[0-9]{3})+|[0-9]+)(?:\.[0-9]+)?(?:[eE][+−-]?[0-9]+)?|[+−-]?\.[0-9]+|\p{L}+",
            )?,
        })
    }

    pub(super) fn values(&self, text: &str) -> Vec<f64> {
        let text = text.nfkc().collect::<String>().to_lowercase();
        let tokens = self.tokens.find_iter(&text).collect::<Vec<_>>();
        let mut values = Vec::new();
        let mut i = 0;
        while let Some(token) = tokens.get(i) {
            let raw = token.as_str();
            let attached = text[..token.start()]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
            let raw = if attached {
                raw.trim_start_matches(['-', '+', '−'])
            } else {
                raw
            };
            if let Ok(value) = raw.replace(',', "").replace('−', "-").parse::<f64>() {
                values.push(value);
                i += 1;
                continue;
            }
            let words = tokens[i..]
                .windows(2)
                .position(|pair| {
                    !text[pair[0].end()..pair[1].start()]
                        .chars()
                        .all(|c| c.is_whitespace() || c == '-')
                })
                .map_or(tokens.len() - i, |j| j + 1);
            let mut words = tokens[i..i + words]
                .iter()
                .map(|word| word.as_str())
                .peekable();
            if let Some((value, used)) = english(&mut words) {
                values.push(value);
                i += used;
            } else {
                i += 1;
            }
        }
        values
    }
}

fn small(word: &str) -> Option<(usize, bool)> {
    if let Some(value) = UNITS.iter().position(|&name| name == word) {
        Some((value, false))
    } else {
        TENS.iter()
            .position(|&name| name == word)
            .map(|index| ((index + 2) * 10, true))
    }
}

fn english<'a>(
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
) -> Option<(f64, usize)> {
    let mut first = words.next()?;
    let mut used = 1;
    let sign = if matches!(first, "negative" | "minus") {
        first = words.next()?;
        used += 1;
        -1.
    } else {
        1.
    };
    let (mut group, mut is_tens) = small(first)?;
    let mut total = 0_f64;
    let mut previous_scale = f64::INFINITY;
    let mut accepts_small = false;
    let mut allows_and = false;
    while let Some(&word) = words.peek() {
        match word {
            "hundred" if group > 0 && group < 10 && !accepts_small => {
                group *= 100;
                accepts_small = true;
                allows_and = true;
            }
            "thousand" | "million" | "billion" if group > 0 => {
                let scale = match word {
                    "thousand" => 1e3,
                    "million" => 1e6,
                    _ => 1e9,
                };
                if scale >= previous_scale {
                    break;
                }
                total += group as f64 * scale;
                previous_scale = scale;
                group = 0;
                accepts_small = true;
                allows_and = true;
            }
            "and" if allows_and => {
                words.next();
                if !words.peek().is_some_and(|next| small(next).is_some()) {
                    break;
                }
                used += 1;
                allows_and = false;
                continue;
            }
            "point" => {
                words.next();
                let mut digits = String::new();
                while let Some(digit) = words
                    .peek()
                    .and_then(|word| UNITS[..10].iter().position(|name| name == word))
                {
                    words.next();
                    digits.push(char::from(b'0' + digit as u8));
                }
                if !digits.is_empty() {
                    let number = format!("{}.{digits}", total + group as f64)
                        .parse::<f64>()
                        .ok()?;
                    return Some((sign * number, used + 1 + digits.len()));
                }
                break;
            }
            _ => {
                let Some((value, tens)) = small(word) else {
                    break;
                };
                if !accepts_small && !(is_tens && (1..=9).contains(&value)) {
                    break;
                }
                group += value;
                is_tens = tens;
                accepts_small = false;
                allows_and = false;
            }
        }
        words.next();
        used += 1;
    }
    Some((sign * (total + group as f64), used))
}

#[cfg(test)]
mod tests {
    use super::Lexer;

    #[test]
    fn reads_digits_words_and_ranges() {
        let lexer = Lexer::new().unwrap();
        assert_eq!(lexer.values("zero point one two"), [0.12]);
        assert_eq!(
            lexer.values(
                "７–１０, twenty-one, one hundred and five, seven point five, 1,000, 2 and 3"
            ),
            [7., 10., 21., 105., 7.5, 1000., 2., 3.]
        );
    }
}
