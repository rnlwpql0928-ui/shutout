mod derive;
mod drugs;
mod xport;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::{ensure, Context, Result};
use serde::Serialize;
use shutout_engine::Fact;

use crate::write_json;
use drugs::Medicines;
use xport::Table;

const FILES: &[&str] = &[
    "DEMO", "RHQ", "BMX", "BPXO", "BPX", "GHB", "BIOPRO", "ALB_CR", "TRIGLY", "HDL", "TCHOL",
    "CBC", "DIQ", "BPQ", "MCQ", "KIQ_U", "LUX", "HEPBD", "HEPC", "DPQ", "SMQ", "ALQ", "RXQ_RX",
];

#[derive(Serialize)]
struct Survey {
    n: usize,
    weight: Vec<u64>,
    drugs: Vec<String>,
    takes: Vec<Option<Vec<u32>>>,
    facts: BTreeMap<String, Vec<Option<f64>>>,
    #[serde(skip)]
    medicines: Vec<Option<BTreeSet<String>>>,
}

impl Survey {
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
    let mut survey = Survey {
        n: 0,
        weight: Vec::new(),
        drugs: Vec::new(),
        takes: Vec::new(),
        facts: facts
            .iter()
            .map(|fact| (fact.name.clone(), Vec::new()))
            .collect(),
        medicines: Vec::new(),
    };
    for &cycle in &cycles {
        append_cycle(cycle, cycles.len(), &facts, &mut survey)?;
    }
    ensure!(survey.n > 0, "no examined adults with positive MEC weights");
    survey.close();
    write_json(Path::new("data/people.json"), &survey)?;
    let total: u64 = survey.weight.iter().sum();
    println!("fact\tshare_known_weighted\tmean");
    for fact in facts {
        let Some(column) = survey.facts.get(&fact.name) else {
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
        println!(
            "{}\t{:.2}%\t{mean}",
            fact.name,
            100. * known as f64 / total as f64
        );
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
            tables: &tables,
            rows,
            medicines: prescriptions.get(&id),
            age,
            male,
        };
        let derived = derive::facts(&person);
        for fact in facts {
            let value = derived
                .get(fact.name.as_str())
                .with_context(|| format!("survey mapping missing for {}", fact.name))?;
            let column = output
                .facts
                .get_mut(&fact.name)
                .context("survey column is missing")?;
            column.push(value.map(|v| (v * 1_000.).round() / 1_000.));
        }
        output.n += 1;
        output.weight.push(weight.round() as u64);
        output.medicines.push(
            person
                .medicines
                .and_then(Medicines::names)
                .map(|names| names.iter().cloned().collect()),
        );
    }
    Ok(())
}
