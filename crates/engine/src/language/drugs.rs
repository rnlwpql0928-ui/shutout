use std::collections::BTreeMap;

use super::Answers;
use crate::Truth;

/// Salt words that may trail a generic name in a prescription list.
const SALTS: &[&str] = &[
    "hydrochloride",
    "sodium",
    "potassium",
    "calcium",
    "maleate",
    "besylate",
    "mesylate",
    "succinate",
    "tartrate",
    "fumarate",
    "citrate",
    "acetate",
    "sulfate",
    "phosphate",
    "bromide",
    "chloride",
    "hcl",
    "carbonate",
];

/// Lower case, one space between words.
pub fn normalize(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The strings one medicine answers to.
///
/// A medicine is split on ';' and, inside each part, on spaces around salt
/// words. The whole part and every run of words between salt words are both
/// kept, so "metformin" matches "glipizide; metformin", "lithium" matches
/// "lithium carbonate" and "metoprolol" matches "metoprolol succinate".
/// Parts are never words inside a part, so "pril" matches nothing.
pub(crate) fn parts(medicine: &str) -> Vec<String> {
    let mut parts = Vec::new();
    for part in medicine.split(';') {
        let words: Vec<&str> = part.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        parts.push(words.join(" ").to_lowercase());
        let mut run: Vec<&str> = Vec::new();
        for word in words {
            if SALTS.contains(&word.to_lowercase().as_str()) {
                if !run.is_empty() {
                    parts.push(run.join(" ").to_lowercase());
                    run.clear();
                }
            } else {
                run.push(word);
            }
        }
        if !run.is_empty() {
            parts.push(run.join(" ").to_lowercase());
        }
    }
    parts.sort();
    parts.dedup();
    parts
}

/// True when a generic name matches one medicine, both in any case.
pub fn medicine_matches(name: &str, medicine: &str) -> bool {
    let name = normalize(name);
    !name.is_empty() && parts(medicine).contains(&name)
}

/// True when a name matches one of a plain list of medicine names.
pub(crate) fn any_matches(names: &[String], medicines: &[String]) -> bool {
    names.iter().any(|name| {
        medicines
            .iter()
            .any(|medicine| medicine_matches(name, medicine))
    })
}

/// The question a visitor is asked when medicine use is unknown.
pub(crate) fn question(names: &[String]) -> String {
    format!("Do you take any of these: {}?", names.join(", "))
}

/// The survey's medicines: a list of distinct names and, per person, the
/// indexes of the ones taken, or no entry at all when the answer is unusable.
#[derive(Default)]
pub(crate) struct Prescriptions {
    by_name: BTreeMap<String, Vec<u32>>,
    taken: Vec<Option<Vec<u32>>>,
}

impl Prescriptions {
    pub(crate) fn new(drugs: &[String], taken: Vec<Option<Vec<u32>>>) -> Self {
        let mut by_name = BTreeMap::new();
        for (position, drug) in drugs.iter().enumerate() {
            for part in parts(drug) {
                let entry: &mut Vec<u32> = by_name.entry(part).or_default();
                let position = position as u32;
                if entry.last() != Some(&position) {
                    entry.push(position);
                }
            }
        }
        for entry in by_name.values_mut() {
            entry.sort_unstable();
            entry.dedup();
        }
        Self { by_name, taken }
    }

    /// True when the person takes a matching medicine, false when none of the
    /// names match, unknown when the person gave no usable answer.
    pub(crate) fn truth(&self, row: usize, names: &[String]) -> Truth {
        let Some(list) = self.taken.get(row).and_then(Option::as_ref) else {
            return Truth::Unknown;
        };
        Truth::from_bool(names.iter().any(|name| {
            let name = normalize(name);
            self.by_name
                .get(&name)
                .is_some_and(|found| found.iter().any(|id| list.contains(id)))
        }))
    }
}

/// One survey person, as a `takes` atom sees them.
pub(crate) struct Patient<'a> {
    pub(crate) prescriptions: &'a Prescriptions,
    pub(crate) row: usize,
}

impl Answers for Patient<'_> {
    fn answer(&self, _: &str) -> Truth {
        Truth::Unknown
    }

    fn takes(&self, names: &[String]) -> Truth {
        self.prescriptions.truth(self.row, names)
    }
}

/// One visitor: the answers they typed and the medicines they listed.
pub(crate) struct Visitor<'a> {
    pub(crate) answers: &'a BTreeMap<String, bool>,
    pub(crate) medicines: Option<&'a [String]>,
}

impl Answers for Visitor<'_> {
    fn answer(&self, question: &str) -> Truth {
        self.answers
            .get(question)
            .copied()
            .map_or(Truth::Unknown, Truth::from_bool)
    }

    fn takes(&self, names: &[String]) -> Truth {
        if let Some(&answer) = self.answers.get(&question(names)) {
            return Truth::from_bool(answer);
        }
        self.medicines.map_or(Truth::Unknown, |list| {
            Truth::from_bool(any_matches(names, list))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{medicine_matches, parts};

    #[test]
    fn salts_and_combinations() {
        assert_eq!(
            parts("Glipizide; Metformin Hydrochloride"),
            ["glipizide", "metformin", "metformin hydrochloride"]
        );
        assert_eq!(
            parts("LITHIUM  CARBONATE"),
            ["lithium", "lithium carbonate"]
        );
        assert!(parts("  ").is_empty());
    }

    #[test]
    fn matching_table() {
        let cases = [
            ("metformin", "glipizide; metformin", true),
            ("glipizide", "glipizide; metformin", true),
            ("metformin", "metformin hcl", true),
            ("metformin hcl", "metformin hcl", true),
            ("lithium", "lithium carbonate", true),
            ("lithium carbonate", "lithium carbonate", true),
            ("metoprolol", "metoprolol succinate", true),
            ("metoprolol succinate", "metoprolol succinate", true),
            ("Metoprolol", "METOPROLOL TARTRATE", true),
            ("insulin glargine", "insulin glargine", true),
            ("insulin lispro", "insulin glargine", false),
            ("insulin", "insulin glargine", false),
            ("pril", "lisinopril", false),
            ("lisinopril", "lisinopril", true),
            ("warfarine", "warfarin sodium", false),
            ("warfarin", "warfarin sodium", true),
            ("semaglutide", "glipizide; metformin", false),
            ("", "metformin", false),
        ];
        for (name, medicine, expected) in cases {
            assert_eq!(
                medicine_matches(name, medicine),
                expected,
                "{name} against {medicine}"
            );
        }
    }
}
