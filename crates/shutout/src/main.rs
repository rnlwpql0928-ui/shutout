mod bundle;
mod pdf;
mod reading;
mod survey;

use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use shutout_engine::Fact;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Survey {
        #[arg(long, num_args = 1.., value_parser = ["P", "J", "I", "H", "G", "F"])]
        cycle: Vec<String>,
    },
    Text {
        pdf: PathBuf,
        out: PathBuf,
    },
    Check {
        reading: PathBuf,
        #[arg(long)]
        text: PathBuf,
    },
    Compare {
        a: PathBuf,
        b: PathBuf,
    },
    Bundle,
    Score,
    Read,
    Serve,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Survey { cycle } => survey::run(&cycle),
        Command::Text { pdf, out } => pdf::run(&pdf, &out),
        Command::Check { reading, text } => reading::check(&reading, &text),
        Command::Compare { a, b } => reading::compare(&a, &b),
        Command::Bundle => bundle::run(),
        Command::Score => bail!("score is not built yet"),
        Command::Read => bail!("read is not built yet"),
        Command::Serve => bail!("serve is not built yet"),
    }
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    serde_json::from_reader(BufReader::new(file))
        .with_context(|| format!("reading {}", path.display()))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer(&mut writer, value)
        .with_context(|| format!("writing {}", path.display()))?;
    writer
        .flush()
        .with_context(|| format!("flushing {}", path.display()))
}

#[derive(Deserialize)]
struct FactsFile {
    facts: Vec<Fact>,
}

fn facts_from(path: &Path) -> Result<Vec<Fact>> {
    Ok(read_json::<FactsFile>(path)?.facts)
}

fn facts() -> Result<Vec<Fact>> {
    facts_from(Path::new("data/facts.json"))
}

/// The facts of `data/facts.json`, found from the crate directory so that
/// tests do not depend on the working directory.
#[cfg(test)]
fn data_facts() -> Vec<Fact> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/facts.json");
    facts_from(&path).expect("data/facts.json")
}
