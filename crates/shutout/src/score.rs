//! Test 1, open to anyone: the frozen predictions against the published shares,
//! judged by the three conditions written down in `eval/PREREG.md`.

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::read_json;

#[derive(Deserialize)]
struct Frozen {
    trial: String,
    nct: String,
    paper: String,
    group_people: f64,
    shut_any_pct: f64,
    elig_ceiling_pct: f64,
    age_only_elig_pct: f64,
}

#[derive(Deserialize)]
struct Published {
    /// Some records are about programmes with no single trial number.
    nct: Option<String>,
    paper: String,
    share_eligible_percent: Option<f64>,
    eligible_people_millions: Option<f64>,
}

#[derive(Serialize)]
struct Row {
    trial: String,
    paper: String,
    published: f64,
    ours: f64,
    /// How far our floor stands above the published share sent home. Below
    /// zero, the floor holds with room to spare.
    excess: f64,
    distance: f64,
    #[serde(skip)]
    age_only: f64,
}

fn round(value: f64) -> f64 {
    (value * 100.).round() / 100.
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[half - 1] + values[half]) / 2.
    } else {
        values[half]
    }
}

fn rows(frozen: Vec<Frozen>, key: &[Published]) -> Result<Vec<Row>> {
    frozen
        .into_iter()
        .map(|ours| {
            let record = key
                .iter()
                .find(|k| k.nct.as_deref() == Some(ours.nct.as_str()) && k.paper == ours.paper)
                .with_context(|| format!("{}: '{}' is not in the key", ours.trial, ours.paper))?;
            // Half of the papers count people and give no share.
            let published = match (
                record.share_eligible_percent,
                record.eligible_people_millions,
            ) {
                (Some(share), _) => share,
                (None, Some(millions)) => 1e8 * millions / ours.group_people,
                (None, None) => bail!("{}: the key gives no number", ours.trial),
            };
            Ok(Row {
                excess: round(ours.shut_any_pct - (100. - published)),
                distance: round((ours.elig_ceiling_pct - published).abs()),
                age_only: (ours.age_only_elig_pct - published).abs(),
                published: round(published),
                ours: ours.elig_ceiling_pct,
                trial: ours.trial,
                paper: ours.paper,
            })
        })
        .collect()
}

fn judge(rows: &[Row]) -> serde_json::Value {
    let of = |value: fn(&Row) -> f64| median(rows.iter().map(value).collect());
    let worst = rows.iter().map(|row| row.excess).fold(f64::MIN, f64::max);
    let distance = of(|row| row.distance);
    let (all, nobody, age) = (
        of(|r| 100. - r.published),
        of(|r| r.published),
        of(|r| r.age_only),
    );
    let conditions = [
        worst <= 3.,
        distance <= 10.,
        [all, nobody, age].iter().all(|simple| distance < *simple),
    ];
    json!({
        "conditions": [
            {"text": "floor never more than 3 points too high", "got": worst, "held": conditions[0]},
            {"text": "median distance 10 points or less", "got": round(distance), "held": conditions[1]},
            {"text": "closer than all three simple answers", "held": conditions[2], "got":
                {"everybody gets in": round(all), "nobody gets in": round(nobody), "age limits only": round(age)}},
        ],
        "passed": conditions.iter().all(|held| *held),
        "rows": rows,
    })
}

pub fn run(root: &Path, key: &Path) -> Result<()> {
    let frozen = read_json(&root.join("eval/frozen_predictions.json"))?;
    let rows = rows(frozen, &read_json::<Vec<Published>>(key)?)?;
    if rows.is_empty() {
        bail!("no frozen prediction to score");
    }
    println!("{}", serde_json::to_string_pretty(&judge(&rows))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frozen(ceiling: f64) -> Frozen {
        Frozen {
            trial: "T".into(),
            nct: "NCT00000001".into(),
            paper: "P".into(),
            group_people: 2e8,
            shut_any_pct: 100. - ceiling,
            elig_ceiling_pct: ceiling,
            age_only_elig_pct: 90.,
        }
    }

    fn published(share: Option<f64>, millions: Option<f64>) -> Published {
        Published {
            nct: Some("NCT00000001".into()),
            paper: "P".into(),
            share_eligible_percent: share,
            eligible_people_millions: millions,
        }
    }

    #[test]
    fn a_count_of_people_becomes_a_share_of_the_group() {
        let rows = rows(vec![frozen(12.)], &[published(None, Some(20.))]).expect("rows");
        assert_eq!((rows[0].published, rows[0].distance), (10., 2.));
        assert_eq!(rows[0].excess, -2.);
    }

    #[test]
    fn one_failed_condition_fails_the_test() {
        // Close to the paper, but "nobody gets in" is closer still.
        let rows = rows(vec![frozen(6.)], &[published(Some(1.), None)]).expect("rows");
        let report = judge(&rows);
        assert_eq!(report["conditions"][0]["held"], true);
        assert_eq!(report["conditions"][1]["held"], true);
        assert_eq!(report["conditions"][2]["held"], false);
        assert_eq!(report["passed"], false);
    }

    #[test]
    fn a_prediction_without_its_paper_stops_the_run() {
        assert!(rows(vec![frozen(6.)], &[]).is_err());
    }
}
