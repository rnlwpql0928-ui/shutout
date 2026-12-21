use std::{fs::File, io::BufReader, path::Path};

use anyhow::{ensure, Context, Result};
use rayon::prelude::*;
use unicode_normalization::UnicodeNormalization;

const TRIALS: [(&str, usize, usize); 6] = [
    ("EXSCEL", 23, 25),
    ("HARMONY", 25, 28),
    ("REWIND", 31, 35),
    ("VERTIS-CV", 48, 55),
    ("CANVAS", 60, 64),
    ("DECLARE", 37, 40),
];

fn normalize(text: &str) -> Vec<char> {
    text.nfkc().filter(|c| !c.is_whitespace()).collect()
}

fn distance(a: &[char], b: &[char]) -> usize {
    let prefix = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[prefix..], &b[prefix..]);
    let suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&a[..a.len() - suffix], &b[..b.len() - suffix]);
    let mut row = (0..=b.len()).collect::<Vec<_>>();
    for (i, a) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, b) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(a != b)).min(1 + above.min(row[j]));
            diagonal = above;
        }
    }
    row[b.len()]
}

fn pages(directory: &Path, file: &str) -> Result<Vec<String>> {
    let path = directory.join(file);
    let reader = BufReader::new(File::open(&path).with_context(|| path.display().to_string())?);
    serde_json::from_reader(reader).with_context(|| path.display().to_string())
}

fn main() -> Result<()> {
    let input = std::env::args()
        .nth(1)
        .context("usage: pdf_compare <directory of text outputs>")?;
    let reference = Path::new("../research/trial/prot");
    let results = TRIALS
        .par_iter()
        .map(|&(trial, start, end)| {
            let a = pages(Path::new(&input), &format!("{trial}.json"))?;
            let b = pages(reference, &format!("{trial}.txt.json"))?;
            ensure!(
                a.len() >= end && b.len() >= end,
                "{trial}: missing rule pages"
            );
            let (mut edits, mut characters, mut minimum) = (0, 0, 1_f64);
            for (a, b) in a[start - 1..end].iter().zip(&b[start - 1..end]) {
                let (a, b) = (normalize(a), normalize(b));
                let length = a.len().max(b.len());
                let distance = distance(&a, &b);
                edits += distance;
                characters += length;
                if length > 0 {
                    minimum = minimum.min(1. - distance as f64 / length as f64);
                }
            }
            ensure!(characters > 0, "{trial}: no text on rule pages");
            Ok((
                trial,
                start,
                end,
                a.len(),
                b.len(),
                1. - edits as f64 / characters as f64,
                minimum,
            ))
        })
        .collect::<Vec<Result<_>>>();
    println!("trial\trule_pages\textracted_pages\treference_pages\tsimilarity\tworst_page");
    let mut failed = Vec::new();
    for result in results {
        match result {
            Ok((trial, start, end, a, b, score, minimum)) => {
                println!(
                    "{trial}\t{start}–{end}\t{a}\t{b}\t{:.2}%\t{:.2}%",
                    score * 100.,
                    minimum * 100.
                );
                if score < 0.98 || minimum < 0.98 {
                    failed.push(trial.into());
                }
            }
            Err(error) => failed.push(error.to_string()),
        }
    }
    ensure!(
        failed.is_empty(),
        "PDF comparison failed: {}",
        failed.join(", ")
    );
    Ok(())
}
