mod derive;
mod drugs;
mod xport;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::{ensure, Context, Result};
use serde::{ser::SerializeMap, Serialize, Serializer};
use shutout_engine::Fact;

use crate::write_json;
use drugs::Medicines;
use xport::Table;

const FILES: &[&str] = &[
    "DEMO", "RHQ", "BMX", "BPXO", "BPX", "GHB", "BIOPRO", "ALB_CR", "TRIGLY", "HDL", "TCHOL",
    "CBC", "DIQ", "BPQ", "MCQ", "KIQ_U", "LUX", "HEPBD", "HEPC", "DPQ", "SMQ", "ALQ", "SLQ",
    "RXQ_RX",
];

/// The fact columns of the people file, in the order of `data/facts.json`.
struct Columns(Vec<(String, Vec<Option<f64>>)>);

impl Columns {
    fn new(facts: &[Fact]) -> Self {
        Self(
            facts
                .iter()
                .map(|fact| (fact.name.clone(), Vec::new()))
                .collect(),
        )
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    fn push(&mut self, index: usize, value: Option<f64>) {
        self.0[index].1.push(value);
    }

    fn get(&self, name: &str) -> Option<&[Option<f64>]> {
        self.0
            .iter()
            .find(|(other, _)| other == name)
            .map(|(_, column)| column.as_slice())
    }
}

impl Serialize for Columns {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, column) in &self.0 {
            map.serialize_entry(name, column)?;
        }
        map.end()
    }
}

/// What the survey says about each person that no rule can ask. It is kept
/// apart from the facts, and read only when groups are compared.
#[derive(Default, Serialize)]
struct About {
    /// The survey's own code for race and ethnicity, `RIDRETH3`.
    race: Vec<Option<u32>>,
    /// The sampling design, which says how far a share can be off.
    stratum: Vec<Option<u32>>,
    psu: Vec<Option<u32>>,
}

#[derive(Serialize)]
struct Survey {
    n: usize,
    weight: Vec<u64>,
    drugs: Vec<String>,
    takes: Vec<Option<Vec<u32>>>,
    about: About,
    facts: Columns,
    #[serde(skip)]
    medicines: Vec<Option<BTreeSet<String>>>,
}

impl Survey {
    fn new(facts: &[Fact]) -> Self {
        Self {
            n: 0,
            weight: Vec::new(),
            drugs: Vec::new(),
            takes: Vec::new(),
            about: About::default(),
            facts: Columns::new(facts),
            medicines: Vec::new(),
        }
    }

    /// Turn every person's medicine names into indexes into one sorted list.
    ///
    /// A person who gave no usable answer about medicines keeps no entry, so
    /// the reader sees a missing list and `takes` is unknown for them.
    fn close(&mut self) {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for list in self.medicines.iter().flatten() {
            names.extend(list.iter().map(String::as_str));
        }
        let drugs: Vec<String> = names.into_iter().map(str::to_owned).collect();
        let index = drugs
            .iter()
            .enumerate()
            .map(|(position, name)| (name.as_str(), position as u32))
            .collect::<BTreeMap<_, _>>();
        self.takes = self
            .medicines
            .iter()
            .map(|list| {
                list.as_ref().map(|list| {
                    list.iter()
                        .filter_map(|name| index.get(name.as_str()).copied())
                        .collect()
                })
            })
            .collect();
        self.drugs = drugs;
    }
}

struct Person<'a> {
    tables: &'a BTreeMap<&'static str, Table>,
    rows: BTreeMap<&'static str, usize>,
    medicines: Option<&'a Medicines>,
    age: f64,
    male: Option<bool>,
}

impl Person<'_> {
    fn number(&self, file: &str, variable: &str) -> Option<f64> {
        self.tables
            .get(file)?
            .number(*self.rows.get(file)?, variable)
    }

    fn yes(&self, file: &str, variable: &str) -> Option<bool> {
        match self.number(file, variable)? {
            1. => Some(true),
            2. => Some(false),
            _ => None,
        }
    }

    fn has(&self, file: &str, variable: &str) -> bool {
        self.tables
            .get(file)
            .is_some_and(|table| table.has(variable))
    }
}

fn path_for(cycle: &str, file: &str) -> PathBuf {
    let name = if cycle == "P" {
        format!("P_{file}.xpt")
    } else {
        format!("{file}_{cycle}.xpt")
    };
    Path::new(".cache/nhanes").join(name)
}

pub fn run(cycles: &[String]) -> Result<()> {
    let facts = crate::facts()?;
    let cycles: BTreeSet<&str> = if cycles.is_empty() {
        BTreeSet::from(["P"])
    } else {
        cycles.iter().map(String::as_str).collect()
    };
    let mut survey = Survey::new(&facts);
    for &cycle in &cycles {
        append_cycle(cycle, cycles.len(), &facts, &mut survey)?;
    }
    ensure!(survey.n > 0, "no examined adults with positive MEC weights");
    survey.close();
    write_json(Path::new("data/people.json"), &survey)?;
    let total: u64 = survey.weight.iter().sum();
    println!("fact\tshare_known_weighted\tmean");
    for name in survey.facts.names() {
        let Some(column) = survey.facts.get(name) else {
            continue;
        };
        let (mut known, mut sum) = (0, 0.);
        for (&value, &weight) in column.iter().zip(&survey.weight) {
            if let Some(value) = value {
                known += weight;
                sum += value * weight as f64;
            }
        }
        let mean = if known == 0 {
            "null".into()
        } else {
            format!("{:.3}", sum / known as f64)
        };
        println!("{name}\t{:.2}%\t{mean}", 100. * known as f64 / total as f64);
    }
    eprintln!("{} examined adults; total rounded weight {total}", survey.n);
    Ok(())
}

fn append_cycle(cycle: &str, divisor: usize, facts: &[Fact], output: &mut Survey) -> Result<()> {
    let mut tables = BTreeMap::new();
    let mut missing = Vec::new();
    for &file in FILES {
        if (cycle == "P" && file == "BPX") || (cycle != "P" && file == "BPXO") {
            continue;
        }
        let path = path_for(cycle, file);
        match fs::metadata(&path) {
            Ok(_) => {
                tables.insert(file, Table::read(&path)?);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && file != "DEMO" => {
                missing.push(file)
            }
            Err(error) => return Err(error).with_context(|| path.display().to_string()),
        }
    }
    if !missing.is_empty() {
        eprintln!(
            "cycle {cycle}: unavailable components: {}",
            missing.join(", ")
        );
    }
    append_tables(cycle, divisor, &tables, facts, output)
}

/// Add every examined adult of one cycle from tables that are already read.
fn append_tables(
    cycle: &str,
    divisor: usize,
    tables: &BTreeMap<&'static str, Table>,
    facts: &[Fact],
    output: &mut Survey,
) -> Result<()> {
    let demo = tables.get("DEMO").context("DEMO file is missing")?;
    let weight_name = if cycle == "P" { "WTMECPRP" } else { "WTMEC2YR" };
    ensure!(
        demo.has(weight_name) && demo.has("RIDAGEYR"),
        "cycle {cycle}: missing age or MEC weight variable"
    );
    let prescriptions = tables
        .get("RXQ_RX")
        .map_or_else(BTreeMap::new, drugs::summarize);
    for (id, row) in demo.people() {
        let Some(age) = demo.number(row, "RIDAGEYR").filter(|age| *age >= 18.) else {
            continue;
        };
        let Some(weight) = demo.number(row, weight_name).filter(|w| *w > 0.) else {
            continue;
        };
        let weight = if cycle == "P" {
            weight
        } else {
            weight / divisor as f64
        };
        let rows = tables
            .iter()
            .filter_map(|(&name, table)| table.person(id).map(|row| (name, row)))
            .collect();
        let male = match demo.number(row, "RIAGENDR") {
            Some(1.) => Some(true),
            Some(2.) => Some(false),
            _ => None,
        };
        let person = Person {
            tables,
            rows,
            medicines: prescriptions.get(&id),
            age,
            male,
        };
        let derived = derive::facts(&person);
        for (index, fact) in facts.iter().enumerate() {
            let value = derived
                .get(fact.name.as_str())
                .with_context(|| format!("survey mapping missing for {}", fact.name))?;
            output
                .facts
                .push(index, value.map(|v| (v * 1_000.).round() / 1_000.));
        }
        output.n += 1;
        output.weight.push(weight.round() as u64);
        let code = |name| demo.number(row, name).map(|value| value as u32);
        output.about.race.push(code("RIDRETH3"));
        output.about.stratum.push(code("SDMVSTRA"));
        output.about.psu.push(code("SDMVPSU"));
        output.medicines.push(
            person
                .medicines
                .and_then(Medicines::names)
                .map(|names| names.iter().cloned().collect()),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::xport::{Column, Table};
    use super::{append_tables, Survey};

    fn facts() -> Vec<shutout_engine::Fact> {
        crate::data_facts()
    }

    /// One DEMO table with the people given, all adults with a weight of 100.
    fn demo(ids: &[f64]) -> Table {
        let age = vec![Some(50.); ids.len()];
        let sex = vec![Some(1.); ids.len()];
        let weight = vec![Some(100.); ids.len()];
        let id = ids.iter().map(|id| Some(*id)).collect::<Vec<_>>();
        Table::fixture(&[
            ("SEQN", Column::Numbers(&id)),
            ("RIDAGEYR", Column::Numbers(&age)),
            ("RIAGENDR", Column::Numbers(&sex)),
            ("WTMECPRP", Column::Numbers(&weight)),
        ])
    }

    fn survey(tables: &BTreeMap<&'static str, Table>, facts: &[shutout_engine::Fact]) -> Survey {
        let mut survey = Survey::new(facts);
        append_tables("P", 1, tables, facts, &mut survey).expect("one cycle");
        survey.close();
        survey
    }

    #[test]
    fn survey_columns_follow_the_facts_file() {
        let facts = facts();
        let columns = super::Columns::new(&facts);
        assert_eq!(
            columns.names().collect::<Vec<_>>(),
            facts.iter().map(|f| f.name.as_str()).collect::<Vec<_>>()
        );
        let mut tables = BTreeMap::new();
        tables.insert("DEMO", demo(&[1.]));
        let written = survey(&tables, &facts);
        let json = serde_json::to_string(&written).expect("people json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("people json");
        let object = value["facts"].as_object().expect("facts object");
        assert_eq!(
            object.keys().map(String::as_str).collect::<Vec<_>>(),
            facts
                .iter()
                .map(|fact| fact.name.as_str())
                .collect::<Vec<_>>()
        );
        assert!(written.facts.get("age").is_some());
        for fact in &facts {
            assert!(
                written.facts.get(&fact.name).is_some(),
                "{} is written",
                fact.name
            );
        }
    }
}
