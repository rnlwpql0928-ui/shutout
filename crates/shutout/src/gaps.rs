//! Who is shut out more: the same count as everywhere else, one group of
//! people next to another, with how far the survey itself could be off.
//!
//! No rule asks for race. A gap comes from rules about blood pressure, blood
//! sugar, blood tests, kidneys or age that stop one group more often.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shutout_engine::{Engine, Kind, Member};

use crate::write_json;

/// Fewer people than this in a group, and no share is given. The engine draws
/// the same line.
const FEWEST: usize = 30;

/// Under 45, 45 to 64, 65 and over: the ages the atlas splits people by.
const AGES: usize = 3;

#[derive(Deserialize)]
struct PeopleFile {
    n: usize,
    about: About,
    facts: BTreeMap<String, Vec<Value>>,
}

impl PeopleFile {
    /// Each person's place in [`AGES`].
    fn ages(&self) -> Result<Vec<usize>> {
        let ages = self.facts.get("age").context("no fact 'age'")?;
        ages.iter()
            .map(
                |age| match age.as_f64().context("a person without an age")? {
                    age if age < 45. => Ok(0),
                    age if age < 65. => Ok(1),
                    _ => Ok(2),
                },
            )
            .collect()
    }
}

#[derive(Deserialize)]
struct About {
    race: Vec<Option<u32>>,
    stratum: Vec<Option<u32>>,
    psu: Vec<Option<u32>>,
}

/// One way to split people. The first group that is compared, against the last.
struct Split {
    key: &'static str,
    names: &'static [&'static str],
    /// The group every other one is held against.
    against: usize,
    /// Each person's group, by their place in the survey.
    of: Vec<Option<usize>>,
}

#[derive(Serialize)]
struct Band {
    band: &'static str,
    n: usize,
    people: f64,
    shut_everywhere_who: Option<f64>,
    shut_everywhere_any: Option<f64>,
    shut_everywhere_strict: Option<f64>,
}

#[derive(Serialize)]
struct Door {
    nct: String,
    rule_id: String,
    share: f64,
    against: f64,
}

#[derive(Serialize)]
struct Gap {
    band: &'static str,
    against: &'static str,
    /// The difference of the two shares, and the range the survey leaves for it.
    by: f64,
    low: f64,
    high: f64,
    /// The whole range is on one side of zero.
    clear: bool,
    /// The one rule about who people are that parts the two groups the most.
    #[serde(skip_serializing_if = "Option::is_none")]
    door: Option<Door>,
}

#[derive(Serialize)]
struct Compared {
    bands: Vec<Band>,
    gaps: Vec<Gap>,
}

#[derive(Serialize)]
struct Tally {
    band: &'static str,
    against: &'static str,
    /// Uses where both groups are big enough for a share.
    of: usize,
    higher: usize,
    clearly_higher: usize,
    clearly_lower: usize,
    /// The same three counts over firm rules only.
    strict_higher: usize,
    strict_clearly_higher: usize,
    strict_clearly_lower: usize,
    /// The same three counts with both groups given the ages of everyone the
    /// label covers, so that a younger or an older group is no reason for a gap.
    same_ages_higher: usize,
    same_ages_clearly_higher: usize,
    same_ages_clearly_lower: usize,
}

#[derive(Serialize)]
struct Report {
    /// Sampling units less strata: what the ranges are worked out with.
    freedom: usize,
    summary: BTreeMap<&'static str, Vec<Tally>>,
    uses: BTreeMap<String, BTreeMap<&'static str, Compared>>,
}

/// The survey's sampling design. People were drawn in clusters, so two people
/// from one place say less than two from different places.
struct Design {
    /// Each person's cluster.
    cluster: Vec<usize>,
    /// The clusters of each stratum.
    strata: Vec<Vec<usize>>,
    clusters: usize,
}

impl Design {
    fn new(stratum: &[Option<u32>], psu: &[Option<u32>]) -> Result<Self> {
        let mut clusters = BTreeMap::new();
        for (row, pair) in stratum.iter().zip(psu).enumerate() {
            let (Some(stratum), Some(psu)) = pair else {
                anyhow::bail!("person {}: no sampling design", row + 1);
            };
            clusters.entry((*stratum, *psu)).or_insert(0);
        }
        let mut strata = BTreeMap::<u32, Vec<usize>>::new();
        for (index, (&(stratum, _), place)) in clusters.iter_mut().enumerate() {
            *place = index;
            strata.entry(stratum).or_default().push(index);
        }
        ensure!(
            strata.values().all(|members| members.len() > 1),
            "a stratum with one cluster gives no error"
        );
        let cluster = stratum
            .iter()
            .zip(psu)
            .map(|(stratum, psu)| clusters[&(stratum.unwrap_or_default(), psu.unwrap_or_default())])
            .collect();
        Ok(Self {
            cluster,
            clusters: clusters.len(),
            strata: strata.into_values().collect(),
        })
    }

    fn freedom(&self) -> usize {
        self.clusters - self.strata.len()
    }

    /// The standard error of a weighted sum, from how much it moves between the
    /// clusters of one stratum (Taylor linearization, as the CDC advises).
    fn error(&self, parts: impl Iterator<Item = (usize, f64)>) -> f64 {
        let mut sums = vec![0.; self.clusters];
        for (row, part) in parts {
            sums[self.cluster[row]] += part;
        }
        self.strata
            .iter()
            .map(|members| {
                let n = members.len() as f64;
                let mean = members.iter().map(|&c| sums[c]).sum::<f64>() / n;
                let spread = members
                    .iter()
                    .map(|&c| (sums[c] - mean).powi(2))
                    .sum::<f64>();
                n / (n - 1.) * spread
            })
            .sum::<f64>()
            .sqrt()
    }
}

/// How many standard errors hold 95 in 100, for this many degrees of freedom
/// (the first terms of the Cornish-Fisher series; right to 0.001 from ten up).
fn reach(freedom: usize) -> f64 {
    let (z, v) = (1.959_963_985_f64, freedom as f64);
    z + (z.powi(3) + z) / (4. * v)
        + (5. * z.powi(5) + 16. * z.powi(3) + 3. * z) / (96. * v.powi(2))
        + (3. * z.powi(7) + 19. * z.powi(5) + 17. * z.powi(3) - 15. * z) / (384. * v.powi(3))
}

/// Everyone of one group, with their weights added up.
struct Side {
    members: Vec<Member>,
    weight: f64,
}

impl Side {
    fn new(members: &[Member], split: &Split, group: usize) -> Self {
        let members = members.iter().filter(|m| split.of[m.row] == Some(group));
        Self::of(members.copied().collect())
    }

    fn of(members: Vec<Member>) -> Self {
        Self {
            weight: members.iter().map(|m| m.weight).sum(),
            members,
        }
    }

    fn enough(&self) -> bool {
        self.members.len() >= FEWEST && self.weight > 0.
    }

    fn share(&self, met: impl Fn(&Member) -> bool) -> f64 {
        let shut = self.members.iter().filter(|m| met(m));
        // An empty sum is -0.0, which would be written into the file.
        (shut.map(|m| m.weight).sum::<f64>() + 0.) / self.weight
    }

    fn band(&self, name: &'static str) -> Band {
        let share = |met: fn(&Member) -> bool| self.enough().then(|| self.share(met));
        Band {
            band: name,
            n: self.members.len(),
            people: self.weight,
            shut_everywhere_who: share(|m| m.who),
            shut_everywhere_any: share(|m| m.any),
            shut_everywhere_strict: share(|m| m.strict),
        }
    }
}

/// The difference between two groups' shares: how big, how low, how high.
fn difference(
    design: &Design,
    one: &Side,
    other: &Side,
    met: fn(&Member) -> bool,
) -> (f64, f64, f64) {
    let (a, b) = (one.share(met), other.share(met));
    // How far each person pulls their own group's share up or down.
    let pull = |side: &Side, share: f64, sign: f64| {
        let weight = side.weight;
        side.members
            .iter()
            .map(|m| {
                (
                    m.row,
                    sign * m.weight * (f64::from(met(m)) - share) / weight,
                )
            })
            .collect::<Vec<_>>()
    };
    let parts = pull(one, a, 1.).into_iter().chain(pull(other, b, -1.));
    let error = reach(design.freedom()) * design.error(parts);
    (a - b, a - b - error, a - b + error)
}

/// The same difference with both groups given the ages of everyone the label
/// covers: the gap at each age, weighed by how many of `everyone` are that age.
/// An age that one of the two groups has nobody of is left out for both. None
/// if they share no age.
fn difference_at_same_ages(
    design: &Design,
    everyone: &[Member],
    (one, other): (&Side, &Side),
    ages: &[usize],
    met: fn(&Member) -> bool,
) -> Option<(f64, f64, f64)> {
    // At each age: the weight there, and the share of it that is shut out.
    let at_ages = |members: &[Member]| {
        let mut sums = [(0., 0.); AGES];
        for member in members {
            let sum: &mut (f64, f64) = &mut sums[ages[member.row]];
            sum.0 += member.weight;
            sum.1 += member.weight * f64::from(met(member));
        }
        sums.map(|(weight, shut)| (weight, if weight > 0. { shut / weight } else { 0. }))
    };
    let (whole, a, b) = (
        at_ages(everyone),
        at_ages(&one.members),
        at_ages(&other.members),
    );
    let shared = std::array::from_fn::<_, AGES, _>(|age| a[age].0 > 0. && b[age].0 > 0.);
    let total = (0..AGES)
        .filter(|&age| shared[age])
        .map(|age| whole[age].0)
        .sum::<f64>();
    if total <= 0. {
        return None;
    }
    let gap_at = |age: usize| a[age].1 - b[age].1;
    let gap = (0..AGES)
        .filter(|&age| shared[age])
        .map(|age| whole[age].0 / total * gap_at(age))
        .sum::<f64>();
    // How far each person pulls the share of their own group at their own age.
    let pull = |side: &Side, at: [(f64, f64); AGES], sign: f64| {
        side.members
            .iter()
            .filter(|m| shared[ages[m.row]])
            .map(|m| {
                let age = ages[m.row];
                let (weight, share) = at[age];
                let part = m.weight * (f64::from(met(m)) - share) / weight;
                (m.row, sign * whole[age].0 / total * part)
            })
            .collect::<Vec<_>>()
    };
    // The ages of everyone are counted in the same survey, so they move too.
    let mix = everyone
        .iter()
        .filter(|m| shared[ages[m.row]])
        .map(|m| (m.row, m.weight * (gap_at(ages[m.row]) - gap) / total));
    let parts = pull(one, a, 1.)
        .into_iter()
        .chain(pull(other, b, -1.))
        .chain(mix);
    let error = reach(design.freedom()) * design.error(parts);
    Some((gap, gap - error, gap + error))
}

fn clear(range: (f64, f64, f64)) -> bool {
    range.1 > 0. || range.2 < 0.
}

/// The rules about who people are, in every read trial of a use.
fn who_doors(
    bundle: &Value,
    engine: &Engine,
    use_id: &str,
) -> Result<Vec<(String, String, Vec<bool>)>> {
    let mut doors = Vec::new();
    for nct in engine.read_trials(use_id).map_err(anyhow::Error::msg)? {
        let kinds = engine.kinds(use_id, &nct).map_err(anyhow::Error::msg)?;
        let rules = bundle["trials"][&nct]["rules"]
            .as_array()
            .with_context(|| format!("{nct}: no rules in the bundle"))?;
        for (place, (rule, kind)) in rules.iter().zip(kinds).enumerate() {
            if *kind == Kind::Who {
                let id = rule["id"].as_str().context("a rule without an id")?;
                let shut = engine
                    .turned_away(&nct, place)
                    .map_err(anyhow::Error::msg)?;
                doors.push((nct.clone(), id.to_owned(), shut));
            }
        }
    }
    Ok(doors)
}

fn splits(people: &PeopleFile) -> Result<Vec<Split>> {
    // Mexican American and other Hispanic are one group here. People of other
    // or several races are in the total only: the survey has too few of them.
    let race = people.about.race.iter().map(|code| match code {
        Some(4) => Some(0),
        Some(1 | 2) => Some(1),
        Some(6) => Some(2),
        Some(3) => Some(3),
        _ => None,
    });
    let male = people.facts.get("male").context("no fact 'male'")?;
    let sex = male.iter().map(|value| match value {
        Value::Bool(male) => Some(usize::from(*male)),
        value => value.as_f64().map(|v| usize::from(v > 0.)),
    });
    let splits = vec![
        Split {
            key: "race",
            names: &["Black", "Hispanic", "Asian", "White"],
            against: 3,
            of: race.collect(),
        },
        Split {
            key: "sex",
            names: &["Women", "Men"],
            against: 1,
            of: sex.collect(),
        },
    ];
    ensure!(
        splits.iter().all(|split| split.of.len() == people.n),
        "people.json: a column of the wrong length"
    );
    Ok(splits)
}

fn compare(
    design: &Design,
    split: &Split,
    members: &[Member],
    ages: &[usize],
    doors: &[(String, String, Vec<bool>)],
    tallies: &mut [Tally],
) -> Compared {
    let sides = (0..split.names.len())
        .map(|group| Side::new(members, split, group))
        .collect::<Vec<_>>();
    let other = &sides[split.against];
    let mut gaps = Vec::new();
    for (group, tally) in (0..split.names.len())
        .filter(|&group| group != split.against)
        .zip(tallies)
    {
        let one = &sides[group];
        if !one.enough() || !other.enough() {
            continue;
        }
        let who = difference(design, one, other, |m| m.who);
        let strict = difference(design, one, other, |m| m.strict);
        let aged = difference_at_same_ages(design, members, (one, other), ages, |m| m.who);
        tally.of += 1;
        tally.higher += usize::from(who.0 > 0.);
        tally.clearly_higher += usize::from(who.1 > 0.);
        tally.clearly_lower += usize::from(who.2 < 0.);
        tally.strict_higher += usize::from(strict.0 > 0.);
        tally.strict_clearly_higher += usize::from(strict.1 > 0.);
        tally.strict_clearly_lower += usize::from(strict.2 < 0.);
        tally.same_ages_higher += usize::from(aged.is_some_and(|gap| gap.0 > 0.));
        tally.same_ages_clearly_higher += usize::from(aged.is_some_and(|gap| gap.1 > 0.));
        tally.same_ages_clearly_lower += usize::from(aged.is_some_and(|gap| gap.2 < 0.));
        let door = doors
            .iter()
            .map(|(nct, rule_id, shut)| Door {
                nct: nct.clone(),
                rule_id: rule_id.clone(),
                share: one.share(|m| shut[m.row]),
                against: other.share(|m| shut[m.row]),
            })
            .map(|door| ((door.share - door.against) * who.0.signum(), door))
            .filter(|(part, _)| *part > 0.)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, door)| door);
        gaps.push(Gap {
            band: split.names[group],
            against: split.names[split.against],
            by: who.0,
            low: who.1,
            high: who.2,
            clear: clear(who),
            door,
        });
    }
    Compared {
        bands: split
            .names
            .iter()
            .zip(&sides)
            .map(|(name, side)| side.band(name))
            .collect(),
        gaps,
    }
}

fn build(bundle: &Value, engine: &Engine, people: &PeopleFile) -> Result<Report> {
    let design = Design::new(&people.about.stratum, &people.about.psu)?;
    let (splits, ages) = (splits(people)?, people.ages()?);
    let mut summary = splits
        .iter()
        .map(|split| {
            let tallies = split
                .names
                .iter()
                .enumerate()
                .filter(|(group, _)| *group != split.against)
                .map(|(_, band)| Tally {
                    band,
                    against: split.names[split.against],
                    of: 0,
                    higher: 0,
                    clearly_higher: 0,
                    clearly_lower: 0,
                    strict_higher: 0,
                    strict_clearly_higher: 0,
                    strict_clearly_lower: 0,
                    same_ages_higher: 0,
                    same_ages_clearly_higher: 0,
                    same_ages_clearly_lower: 0,
                })
                .collect::<Vec<_>>();
            (split.key, tallies)
        })
        .collect::<BTreeMap<_, _>>();
    let mut uses = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for entry in bundle["uses"].as_array().context("a bundle without uses")? {
        let id = entry["id"].as_str().context("a use without an id")?;
        ensure!(seen.insert(id), "use '{id}' is listed twice");
        // With no trial read there is nothing anybody was shut out of.
        if engine
            .read_trials(id)
            .map_err(anyhow::Error::msg)?
            .is_empty()
        {
            continue;
        }
        let members = engine.members(id).map_err(anyhow::Error::msg)?;
        let doors = who_doors(bundle, engine, id)?;
        let mut compared = BTreeMap::new();
        for split in &splits {
            let tallies = summary
                .get_mut(split.key)
                .context("a split without a tally")?;
            compared.insert(
                split.key,
                compare(&design, split, &members, &ages, &doors, tallies),
            );
        }
        uses.insert(id.to_owned(), compared);
    }
    Ok(Report {
        freedom: design.freedom(),
        summary,
        uses,
    })
}

/// The report as text: each split, the widest gap first.
fn table(report: &Report) -> String {
    let percent = |share: Option<f64>| share.map_or("few".into(), |s| format!("{:.1}", 100. * s));
    let mut text = format!(
        "Shut out of every main trial by a rule about who they are, in 100.\n\
         The range is the survey's own error on the gap (95 in 100, {} degrees of freedom).\n",
        report.freedom
    );
    for (key, tallies) in &report.summary {
        for tally in tallies {
            text += &format!(
                "\n{key}: {} higher than {} in {} of {} uses, beyond the survey's error in {}; lower beyond it in {}\n",
                tally.band, tally.against, tally.higher, tally.of, tally.clearly_higher, tally.clearly_lower
            );
            text += &format!(
                "  firm rules only: higher in {}, beyond the error in {}, lower beyond it in {}\n",
                tally.strict_higher, tally.strict_clearly_higher, tally.strict_clearly_lower
            );
            text += &format!(
                "  both groups given the same ages: higher in {}, beyond the error in {}, lower beyond it in {}\n",
                tally.same_ages_higher, tally.same_ages_clearly_higher, tally.same_ages_clearly_lower
            );
            let mut lines = report
                .uses
                .iter()
                .filter_map(|(id, splits)| {
                    let compared = splits.get(key)?;
                    let gap = compared.gaps.iter().find(|gap| gap.band == tally.band)?;
                    let band = |name| compared.bands.iter().find(|band| band.band == name);
                    let (one, other) = (band(gap.band)?, band(gap.against)?);
                    let line = format!(
                        "  {id:<26}{:>6} {:>6}  n {}/{}  gap {:.1} to {:.1}{}{}\n",
                        percent(one.shut_everywhere_who),
                        percent(other.shut_everywhere_who),
                        one.n,
                        other.n,
                        100. * gap.low,
                        100. * gap.high,
                        if gap.clear { " *" } else { "" },
                        gap.door.as_ref().map_or(String::new(), |door| format!(
                            "  {} {:.1} {:.1}",
                            door.rule_id,
                            100. * door.share,
                            100. * door.against
                        )),
                    );
                    Some((gap.by, line))
                })
                .collect::<Vec<_>>();
            lines.sort_by(|a, b| b.0.total_cmp(&a.0));
            text.extend(lines.into_iter().map(|(_, line)| line));
        }
    }
    text
}

pub fn run(root: &Path) -> Result<()> {
    let read = |name: &str| {
        let path = root.join(name);
        fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
    };
    let (bundle, people) = (read("web/public/bundle.json")?, read("data/people.json")?);
    let engine = Engine::new(&bundle, &people).map_err(anyhow::Error::msg)?;
    let people = serde_json::from_str::<PeopleFile>(&people).context("data/people.json")?;
    let report = build(&serde_json::from_str(&bundle)?, &engine, &people)?;
    write_json(&root.join("web/public/gaps.json"), &report)?;
    print!("{}", table(&report));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{clear, difference, difference_at_same_ages, reach, Design, Member, Side, Split};

    fn design(pairs: &[(u32, u32)]) -> Design {
        let stratum = pairs.iter().map(|p| Some(p.0)).collect::<Vec<_>>();
        let psu = pairs.iter().map(|p| Some(p.1)).collect::<Vec<_>>();
        Design::new(&stratum, &psu).expect("a design")
    }

    fn member(row: usize, weight: f64, who: bool) -> Member {
        Member {
            row,
            weight,
            who,
            any: who,
            strict: false,
        }
    }

    fn split(of: Vec<Option<usize>>) -> Split {
        Split {
            key: "test",
            names: &["One", "Other"],
            against: 1,
            of,
        }
    }

    #[test]
    fn reach_is_the_t_table() {
        for (freedom, table) in [(10, 2.228), (25, 2.060), (30, 2.042), (120, 1.980)] {
            assert!((reach(freedom) - table).abs() < 0.001, "{freedom}");
        }
    }

    #[test]
    fn the_error_is_the_one_worked_out_by_hand() {
        // Two strata of two clusters. Sums: 3 and 1, then 0 and 4.
        let design = design(&[(1, 1), (1, 1), (1, 2), (2, 1), (2, 2)]);
        assert_eq!(design.freedom(), 2);
        let parts = [(0, 1.), (1, 2.), (2, 1.), (4, 4.)];
        // 2/1 * (1 + 1) + 2/1 * (4 + 4) = 20
        assert!((design.error(parts.into_iter()) - 20_f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn one_cluster_in_a_stratum_is_refused() {
        assert!(Design::new(&[Some(1), Some(1)], &[Some(1), Some(1)]).is_err());
        assert!(Design::new(&[Some(1), None], &[Some(1), Some(2)]).is_err());
    }

    #[test]
    fn a_gap_turns_round_with_its_groups_and_holds_its_middle() {
        let pairs = (0..80)
            .map(|i| (i % 5, (i / 5) % 2))
            .collect::<Vec<(u32, u32)>>();
        let design = design(&pairs);
        let split = split((0..80).map(|i| Some(usize::from(i % 3 == 0))).collect());
        let members = (0..80)
            .map(|i| member(i, 1. + (i % 7) as f64, i % 4 == 0))
            .collect::<Vec<_>>();
        let (one, other) = (
            Side::new(&members, &split, 0),
            Side::new(&members, &split, 1),
        );
        let there = difference(&design, &one, &other, |m| m.who);
        let back = difference(&design, &other, &one, |m| m.who);
        assert!((there.0 + back.0).abs() < 1e-12 && (there.1 + back.2).abs() < 1e-12);
        assert!(there.1 < there.0 && there.0 < there.2);
        assert!((there.0 - (one.share(|m| m.who) - other.share(|m| m.who))).abs() < 1e-12);
    }

    #[test]
    fn everybody_alike_leaves_no_gap() {
        let pairs = (0..80)
            .map(|i| (i % 2, i / 40))
            .collect::<Vec<(u32, u32)>>();
        let design = design(&pairs);
        let split = split((0..80).map(|i| Some(i % 2)).collect());
        let members = (0..80).map(|i| member(i, 2., true)).collect::<Vec<_>>();
        let range = difference(
            &design,
            &Side::new(&members, &split, 0),
            &Side::new(&members, &split, 1),
            |m| m.who,
        );
        assert_eq!(range, (0., 0., 0.));
        assert!(!clear(range));
    }

    #[test]
    fn a_gap_that_is_only_age_goes_away_at_the_same_ages() {
        // The old are shut out and the young are not. One group is mostly old.
        let old = |i: usize| i < 80 || (120..140).contains(&i);
        let members = (0..200).map(|i| member(i, 1., old(i))).collect::<Vec<_>>();
        let ages = (0..200)
            .map(|i| if old(i) { 2 } else { 0 })
            .collect::<Vec<_>>();
        let split = split((0..200).map(|i| Some(i / 100)).collect());
        let (one, other) = (
            Side::new(&members, &split, 0),
            Side::new(&members, &split, 1),
        );
        assert!((one.share(|m| m.who) - other.share(|m| m.who) - 0.6).abs() < 1e-12);
        // Every cluster has its own mix of ages, which must not count as error.
        let design = design(
            &(0..200)
                .map(|i| (i / 10 % 2, i / 20 % 2))
                .collect::<Vec<_>>(),
        );
        let same = difference_at_same_ages(&design, &members, (&one, &other), &ages, |m| m.who)
            .expect("they share ages");
        assert!(same.0.abs() < 1e-12 && same.1.abs() < 1e-12 && same.2.abs() < 1e-12);
    }

    #[test]
    fn an_age_only_one_group_has_is_left_out_for_both() {
        // The other group also has young people. At the age both have, 3 in 4
        // of one group and 1 in 4 of the other are shut out.
        let who = |i: usize| match i {
            0..40 => i % 4 != 0,
            40..80 => i % 4 == 0,
            _ => i < 100,
        };
        let members = (0..120).map(|i| member(i, 1., who(i))).collect::<Vec<_>>();
        let ages = (0..120)
            .map(|i| if i < 80 { 2 } else { 0 })
            .collect::<Vec<_>>();
        let split = split((0..120).map(|i| Some(usize::from(i >= 40))).collect());
        let (one, other) = (
            Side::new(&members, &split, 0),
            Side::new(&members, &split, 1),
        );
        let design = design(&(0..120).map(|i| (i % 2, i / 2 % 2)).collect::<Vec<_>>());
        let gap = difference_at_same_ages(&design, &members, (&one, &other), &ages, |m| m.who)
            .expect("they share an age");
        // The same as if the young had never been asked.
        let old = Side::of(members[40..80].to_vec());
        let plain = difference(&design, &one, &old, |m| m.who);
        assert!((gap.0 - 0.5).abs() < 1e-12 && plain.1 < plain.0);
        for (at_ages, alone) in [(gap.0, plain.0), (gap.1, plain.1), (gap.2, plain.2)] {
            assert!((at_ages - alone).abs() < 1e-12, "{gap:?} {plain:?}");
        }
        let young = Side::of(members[80..].to_vec());
        assert!(
            difference_at_same_ages(&design, &members, (&one, &young), &ages, |m| m.who).is_none()
        );
    }

    #[test]
    fn at_one_age_the_two_ways_to_compare_are_the_same() {
        let pairs = (0..90)
            .map(|i| (i % 3, (i / 3) % 2))
            .collect::<Vec<(u32, u32)>>();
        let design = design(&pairs);
        let split = split((0..90).map(|i| Some(usize::from(i % 7 < 3))).collect());
        let members = (0..90)
            .map(|i| member(i, 1. + (i % 5) as f64, i % 4 == 0))
            .collect::<Vec<_>>();
        let (one, other) = (
            Side::new(&members, &split, 0),
            Side::new(&members, &split, 1),
        );
        let plain = difference(&design, &one, &other, |m| m.who);
        let same = difference_at_same_ages(&design, &members, (&one, &other), &[1; 90], |m| m.who)
            .expect("they share an age");
        assert!((plain.0 - same.0).abs() < 1e-12 && (plain.1 - same.1).abs() < 1e-12);
    }

    #[test]
    fn a_small_group_gets_no_share() {
        let split = split((0..40).map(|i| Some(usize::from(i >= 29))).collect());
        let members = (0..40)
            .map(|i| member(i, 1., i % 2 == 0))
            .collect::<Vec<_>>();
        let side = Side::new(&members, &split, 0);
        assert_eq!(side.members.len(), 29);
        assert!(side.band("One").shut_everywhere_who.is_none());
    }
}
