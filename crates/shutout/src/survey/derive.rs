use std::collections::BTreeMap;

use super::{Medicines, Person};

pub(super) fn boolean(value: Option<bool>) -> Option<f64> {
    value.map(|v| if v { 1. } else { 0. })
}

const DIRECT: &[(&str, &str, &str)] = &[
    ("bmi", "BMX", "BMXBMI"),
    ("weight_kg", "BMX", "BMXWT"),
    ("a1c", "GHB", "LBXGH"),
    ("creatinine", "BIOPRO", "LBXSCR"),
    ("urine_albumin_ratio", "ALB_CR", "URDACT"),
    ("albumin_g_dl", "BIOPRO", "LBXSAL"),
    ("potassium", "BIOPRO", "LBXSKSI"),
    ("calcium_mg_dl", "BIOPRO", "LBXSCA"),
    ("uric_acid", "BIOPRO", "LBXSUA"),
    ("ldl", "TRIGLY", "LBDLDL"),
    ("hdl", "HDL", "LBDHDD"),
    ("total_cholesterol", "TCHOL", "LBXTC"),
    ("hemoglobin", "CBC", "LBXHGB"),
    ("platelets", "CBC", "LBXPLTSI"),
    ("white_cells", "CBC", "LBXWBCSI"),
    ("neutrophils", "CBC", "LBDNENO"),
    ("lymphocytes", "CBC", "LBDLYMNO"),
];

pub(super) fn facts(p: &Person<'_>) -> BTreeMap<&'static str, Option<f64>> {
    let num = |file, var| p.number(file, var);
    let yes = |file, var| p.yes(file, var);
    let under_20 = |var| {
        if p.age < 20. {
            Some(false)
        } else {
            yes("MCQ", var)
        }
    };
    let since = |diagnosed, file, var| {
        (diagnosed == Some(true))
            .then(|| years_since(p.age, num(file, var)))
            .flatten()
    };
    let diabetes = match num("DIQ", "DIQ010") {
        Some(1.) => Some(true),
        Some(2. | 3.) => Some(false),
        _ => None,
    };
    let insulin = yes("DIQ", "DIQ050");
    let diabetes_pills = yes("DIQ", "DIQ070");
    let attack = under_20("MCQ160E");
    let stroke = under_20("MCQ160F");
    let cancer = under_20("MCQ220");
    let smoker = yes("SMQ", "SMQ020");
    let liver = yes("MCQ", "MCQ160L");

    let measured = DIRECT
        .iter()
        .map(|&(fact, file, var)| (fact, num(file, var)));
    let blood_pressure = [
        (
            "systolic_bp",
            mean(p, "BPXO", &["BPXOSY1", "BPXOSY2", "BPXOSY3"])
                .or_else(|| mean(p, "BPX", &["BPXSY1", "BPXSY2", "BPXSY3", "BPXSY4"])),
        ),
        (
            "diastolic_bp",
            mean(p, "BPXO", &["BPXODI1", "BPXODI2", "BPXODI3"])
                .or_else(|| mean(p, "BPX", &["BPXDI1", "BPXDI2", "BPXDI3", "BPXDI4"])),
        ),
        (
            "resting_pulse",
            mean(p, "BPXO", &["BPXOPLS1", "BPXOPLS2", "BPXOPLS3"]).or_else(|| num("BPX", "BPXPLS")),
        ),
    ];
    let calculated = [
        ("age", Some(p.age)),
        ("egfr", egfr(num("BIOPRO", "LBXSCR"), p.age, p.male)),
        (
            "alt_x_upper_limit",
            num("BIOPRO", "LBXSATSI").map(|v| v / 40.),
        ),
        (
            "ast_x_upper_limit",
            num("BIOPRO", "LBXSASSI").map(|v| v / 40.),
        ),
        (
            "bilirubin_x_upper_limit",
            num("BIOPRO", "LBXSTB").map(|v| v / 1.2),
        ),
        (
            "glucose_mg_dl",
            num("BIOPRO", "LBXSGL").filter(|v| *v > 0. && *v <= 1000.),
        ),
        (
            "alkaline_phosphatase_x_upper_limit",
            num("BIOPRO", "LBXSAPSI")
                .filter(|v| *v > 0. && *v <= 2000.)
                .map(|v| v / 120.),
        ),
        (
            "sodium_mmol_l",
            num("BIOPRO", "LBXSNASI").filter(|v| *v > 0. && *v <= 200.),
        ),
        (
            "triglycerides",
            num("TRIGLY", "LBXTR").or_else(|| num("BIOPRO", "LBXSTR")),
        ),
        (
            "years_since_diabetes_found",
            since(diabetes, "DIQ", "DID040"),
        ),
        ("years_since_heart_attack", since(attack, "MCQ", "MCD180E")),
        ("years_since_stroke", since(stroke, "MCQ", "MCD180F")),
        (
            "night_urination_times",
            num("KIQ_U", "KIQ480").filter(|v| (0. ..=5.).contains(v)),
        ),
        ("liver_stiffness_kpa", scan(p, "LUXSMED")),
        ("liver_fat_db_m", scan(p, "LUXCAPM")),
        ("depression_score", depression(p)),
        ("drinks_per_week", drinks(p)),
    ];
    let flags = [
        ("male", p.male),
        ("pregnant", pregnancy(p)),
        ("breastfeeding", breastfeeding(p)),
        ("past_menopause", menopause(p)),
        ("diabetes", diabetes),
        (
            "likely_type1_diabetes",
            gate(
                diabetes,
                and(
                    diagnosis_age(p.age, num("DIQ", "DID040")).map(|v| v < 30.),
                    insulin,
                ),
            ),
        ),
        ("diabetic_eye_disease", gate(diabetes, yes("DIQ", "DIQ080"))),
        ("hypertension", yes("BPQ", "BPQ020")),
        ("high_cholesterol", yes("BPQ", "BPQ080")),
        ("heart_attack_ever", attack),
        ("stroke_ever", stroke),
        ("coronary_disease", under_20("MCQ160C")),
        ("angina", under_20("MCQ160D")),
        ("heart_failure", under_20("MCQ160B")),
        (
            "dialysis",
            if yes("KIQ_U", "KIQ022") == Some(false) {
                Some(false)
            } else {
                yes("KIQ_U", "KIQ025")
            },
        ),
        ("kidney_stones_ever", yes("KIQ_U", "KIQ026")),
        (
            "urge_leaks_weekly",
            gate(
                yes("KIQ_U", "KIQ044"),
                num("KIQ_U", "KIQ450")
                    .filter(|v| (1. ..=4.).contains(v))
                    .map(|v| v >= 3.),
            ),
        ),
        (
            "liver_disease_now",
            if p.has("MCQ", "MCQ170L") {
                gate(liver, yes("MCQ", "MCQ170L"))
            } else {
                yes("MCQ", "MCQ500")
            },
        ),
        ("cirrhosis", cirrhosis(p, liver)),
        ("hepatitis_b_now", yes("HEPBD", "LBDHBG")),
        ("hepatitis_c_now", hepatitis_c(p)),
        ("gallstones_ever", yes("MCQ", "MCQ550")),
        (
            "thyroid_problem_now",
            gate(yes("MCQ", "MCQ160M"), yes("MCQ", "MCQ170M")),
        ),
        ("copd", under_20("MCQ160P")),
        (
            "asthma_now",
            gate(yes("MCQ", "MCQ010"), yes("MCQ", "MCQ035")),
        ),
        (
            "rheumatoid_arthritis",
            gate(
                yes("MCQ", "MCQ160A"),
                num("MCQ", "MCQ195")
                    .filter(|v| (1. ..=4.).contains(v))
                    .map(|v| v == 2.),
            ),
        ),
        ("cancer_ever", cancer),
        ("breathing_stops_in_sleep_3_nights", apnea(p)),
        ("cancer_other_than_skin_ever", cancer_other(p, cancer)),
        (
            "thoughts_of_death_2_weeks",
            num("DPQ", "DPQ090")
                .filter(|v| (0. ..=3.).contains(v))
                .map(|v| v > 0.),
        ),
        (
            "smoker_now",
            gate(
                smoker,
                num("SMQ", "SMQ040")
                    .filter(|v| (1. ..=3.).contains(v))
                    .map(|v| v < 3.),
            ),
        ),
        ("smoked_ever", smoker),
        (
            "on_insulin",
            sources(insulin, p.medicines.and_then(Medicines::insulin)),
        ),
        (
            "on_any_diabetes_drug",
            sources(
                reported_diabetes_drugs(insulin, diabetes_pills),
                p.medicines.and_then(Medicines::any_diabetes),
            ),
        ),
    ];
    let unknown_medicines = Medicines::default();
    measured
        .chain(blood_pressure)
        .chain(calculated)
        .chain(flags.into_iter().map(|(name, v)| (name, boolean(v))))
        .chain(p.medicines.unwrap_or(&unknown_medicines).facts())
        .collect()
}

fn mean(p: &Person<'_>, file: &str, fields: &[&str]) -> Option<f64> {
    let (sum, n) = fields
        .iter()
        .filter_map(|var| p.number(file, var))
        .fold((0., 0), |(sum, n), v| (sum + v, n + 1));
    (n > 0).then(|| sum / f64::from(n))
}

fn gate(cause: Option<bool>, followup: Option<bool>) -> Option<bool> {
    match cause {
        Some(false) => Some(false),
        Some(true) => followup,
        None => None,
    }
}

fn and(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    match (left, right) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn sources(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    if left == Some(true) || right == Some(true) {
        Some(true)
    } else {
        left.or(right)
    }
}

fn reported_diabetes_drugs(insulin: Option<bool>, pills: Option<bool>) -> Option<bool> {
    match (insulin, pills) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

fn diagnosis_age(age: f64, diagnosis: Option<f64>) -> Option<f64> {
    diagnosis.filter(|v| (0. ..=age).contains(v) && !matches!(*v, 666. | 777. | 999.))
}

fn years_since(age: f64, diagnosis: Option<f64>) -> Option<f64> {
    diagnosis_age(age, diagnosis).map(|v| age - v)
}

fn egfr(creatinine: Option<f64>, age: f64, male: Option<bool>) -> Option<f64> {
    let (k, alpha, multiplier) = if male? {
        (0.9, -0.302, 1.)
    } else {
        (0.7, -0.241, 1.012)
    };
    let ratio = creatinine.filter(|v| *v > 0.)? / k;
    Some(
        142. * ratio.min(1.).powf(alpha)
            * ratio.max(1.).powf(-1.2)
            * 0.9938f64.powf(age)
            * multiplier,
    )
}

fn pregnancy(p: &Person<'_>) -> Option<bool> {
    if p.male == Some(true) || !(20. ..=44.).contains(&p.age) {
        Some(false)
    } else {
        p.yes("DEMO", "RIDEXPRG")
    }
}

fn breastfeeding(p: &Person<'_>) -> Option<bool> {
    if p.male == Some(true) || p.age > 55. {
        return Some(false);
    }
    p.yes("RHQ", "RHQ200").or_else(|| {
        let no_birth = p.number("RHQ", "RHD167") == Some(0.);
        let old_birth = p
            .number("RHQ", "RHD190")
            .is_some_and(|v| (0. ..=p.age - 3.).contains(&v));
        let skipped = p.number("RHQ", "RHQ200").is_none()
            && p.has("RHQ", "RHQ200")
            && (no_birth || old_birth || p.yes("RHQ", "RHQ131") == Some(false));
        skipped.then_some(false)
    })
}

fn menopause(p: &Person<'_>) -> Option<bool> {
    let periods = p.yes("RHQ", "RHQ031");
    let reason = p.number("RHQ", "RHD043");
    let surgery = [p.yes("RHQ", "RHD280"), p.yes("RHQ", "RHQ305")];
    if p.male == Some(true) {
        return Some(false);
    }
    if matches!(reason, Some(3. | 7.))
        || surgery.contains(&Some(true))
        || (p.age >= 60. && periods == Some(false))
    {
        return Some(true);
    }
    if periods == Some(true)
        || (reason.is_some_and(|v| (1. ..=8.).contains(&v)) && surgery.contains(&Some(false)))
    {
        return Some(false);
    }
    None
}

/// Snorting, gasping or stopping breathing in sleep on 3 or more nights a week.
///
/// SLQ040: 2 and 3 are true, 0 and 1 are false, anything else (7 refused,
/// 9 don't know, missing) is unknown. Older cycles without the column are
/// unknown too.
fn apnea(p: &Person<'_>) -> Option<bool> {
    match p.number("SLQ", "SLQ040")? {
        0. | 1. => Some(false),
        2. | 3. => Some(true),
        _ => None,
    }
}

fn scan(p: &Person<'_>, name: &str) -> Option<f64> {
    if p.number("LUX", "LUAXSTAT") == Some(1.) {
        p.number("LUX", name)
    } else {
        None
    }
}

fn cirrhosis(p: &Person<'_>, liver: Option<bool>) -> Option<bool> {
    let new_condition = p.yes("MCQ", "MCQ500");
    match p.number("MCQ", "MCQ510C") {
        Some(3. | 1.) => Some(true),
        Some(2.) => Some(false),
        Some(_) => None,
        None if liver == Some(false) && new_condition != Some(true) => Some(false),
        None if !p.has("MCQ", "MCQ160L") && new_condition == Some(false) => Some(false),
        None if p.has("MCQ", "MCQ510C")
            && ["MCQ510A", "MCQ510B", "MCQ510D", "MCQ510E", "MCQ510F"]
                .iter()
                .enumerate()
                .any(|(index, name)| {
                    p.number("MCQ", name) == Some([1., 2., 4., 5., 6.][index])
                }) =>
        {
            Some(false)
        }
        None => None,
    }
}

fn hepatitis_c(p: &Person<'_>) -> Option<bool> {
    match p.number("HEPC", "LBXHCR") {
        Some(1.) => Some(true),
        Some(2.) => Some(false),
        _ if p.number("HEPC", "LBDHCI") == Some(3.)
            || p.number("HEPC", "LBXHCA") == Some(2.)
            || p.number("HEPC", "LBXHCV") == Some(2.) =>
        {
            Some(false)
        }
        _ => None,
    }
}

fn cancer_other(p: &Person<'_>, cancer: Option<bool>) -> Option<bool> {
    if cancer != Some(true) {
        return cancer;
    }
    let mut skin = false;
    let mut unknown = false;
    for field in ["MCQ230A", "MCQ230B", "MCQ230C"] {
        match p.number("MCQ", field) {
            Some(32. | 33.) => skin = true,
            Some(v) if (10. ..=39.).contains(&v) => return Some(true),
            Some(_) => unknown = true,
            None => {}
        }
    }
    (skin && !unknown).then_some(false)
}

fn depression(p: &Person<'_>) -> Option<f64> {
    [
        "DPQ010", "DPQ020", "DPQ030", "DPQ040", "DPQ050", "DPQ060", "DPQ070", "DPQ080", "DPQ090",
    ]
    .iter()
    .map(|field| p.number("DPQ", field).filter(|v| (0. ..=3.).contains(v)))
    .sum()
}

fn drinks(p: &Person<'_>) -> Option<f64> {
    let days = if p.has("ALQ", "ALQ121") {
        if p.yes("ALQ", "ALQ111") == Some(false) {
            return Some(0.);
        }
        let category = p.number("ALQ", "ALQ121")?;
        let days = [
            0.,
            7.,
            6.,
            3.5,
            2.,
            1.,
            2.5 * 12. / 52.,
            12. / 52.,
            9. / 52.,
            4.5 / 52.,
            1.5 / 52.,
        ];
        *days.get(category as usize)?
    } else {
        let days = p
            .number("ALQ", "ALQ120Q")
            .filter(|v| (0. ..=365.).contains(v))?;
        if days == 0. {
            return Some(0.);
        }
        match p.number("ALQ", "ALQ120U")? {
            1. => days,
            2. => days * 12. / 52.,
            3. => days / 52.,
            _ => return None,
        }
    };
    if days == 0. {
        return Some(0.);
    }
    p.number("ALQ", "ALQ130")
        .filter(|v| (1. ..=776.).contains(v))
        .map(|v| v * days)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{facts, Person};
    use crate::survey::xport::{Column, Table};

    /// One person made of the given tables, with row 0 of each.
    fn person<'a>(tables: &'a BTreeMap<&'static str, Table>) -> Person<'a> {
        let rows = tables
            .iter()
            .filter_map(|(&name, table)| table.person(1).map(|row| (name, row)))
            .collect();
        Person {
            tables,
            rows,
            medicines: None,
            age: 50.,
            male: Some(true),
        }
    }

    fn value(tables: &BTreeMap<&'static str, Table>, name: &str) -> Option<f64> {
        facts(&person(tables)).get(name).copied().flatten()
    }

    fn biopro(column: &str, values: &[Option<f64>]) -> BTreeMap<&'static str, Table> {
        let id = (1..=values.len())
            .map(|id| Some(id as f64))
            .collect::<Vec<_>>();
        let mut tables = BTreeMap::new();
        tables.insert(
            "BIOPRO",
            Table::fixture(&[
                ("SEQN", Column::Numbers(&id)),
                (column, Column::Numbers(values)),
            ]),
        );
        tables
    }

    #[test]
    fn glucose_is_the_biopro_value() {
        let tables = biopro("LBXSGL", &[Some(97.5)]);
        assert_eq!(value(&tables, "glucose_mg_dl"), Some(97.5));
    }

    #[test]
    fn glucose_missing_is_null() {
        let tables = biopro("LBXSGL", &[None]);
        assert_eq!(value(&tables, "glucose_mg_dl"), None);
        let empty = BTreeMap::new();
        assert_eq!(value(&empty, "glucose_mg_dl"), None);
    }

    #[test]
    fn alkaline_phosphatase_is_divided_by_120() {
        let tables = biopro("LBXSAPSI", &[Some(96.)]);
        assert_eq!(
            value(&tables, "alkaline_phosphatase_x_upper_limit"),
            Some(0.8)
        );
        let high = biopro("LBXSAPSI", &[Some(600.)]);
        assert_eq!(value(&high, "alkaline_phosphatase_x_upper_limit"), Some(5.));
    }

    #[test]
    fn alkaline_phosphatase_missing_is_null() {
        let tables = biopro("LBXSAPSI", &[None]);
        assert_eq!(value(&tables, "alkaline_phosphatase_x_upper_limit"), None);
    }

    #[test]
    fn sodium_is_the_biopro_value() {
        let tables = biopro("LBXSNASI", &[Some(140.)]);
        assert_eq!(value(&tables, "sodium_mmol_l"), Some(140.));
    }

    #[test]
    fn sodium_missing_is_null() {
        let tables = biopro("LBXSNASI", &[None]);
        assert_eq!(value(&tables, "sodium_mmol_l"), None);
    }

    fn slq(codes: &[Option<f64>]) -> BTreeMap<&'static str, Table> {
        let id = (1..=codes.len())
            .map(|id| Some(id as f64))
            .collect::<Vec<_>>();
        let mut tables = BTreeMap::new();
        tables.insert(
            "SLQ",
            Table::fixture(&[
                ("SEQN", Column::Numbers(&id)),
                ("SLQ040", Column::Numbers(codes)),
            ]),
        );
        tables
    }

    #[test]
    fn breathing_stops_codes() {
        let cases = [
            (Some(0.), Some(0.)),
            (Some(1.), Some(0.)),
            (Some(2.), Some(1.)),
            (Some(3.), Some(1.)),
            (Some(7.), None),
            (Some(9.), None),
            (None, None),
        ];
        for (code, expected) in cases {
            let tables = slq(&[code]);
            assert_eq!(
                value(&tables, "breathing_stops_in_sleep_3_nights"),
                expected,
                "SLQ040 {code:?}"
            );
        }
    }

    #[test]
    fn breathing_stops_without_the_column_is_null() {
        let empty = BTreeMap::new();
        assert_eq!(value(&empty, "breathing_stops_in_sleep_3_nights"), None);
        let id = vec![Some(1.)];
        let mut tables = BTreeMap::new();
        tables.insert("SLQ", Table::fixture(&[("SEQN", Column::Numbers(&id))]));
        assert_eq!(value(&tables, "breathing_stops_in_sleep_3_nights"), None);
    }

    #[test]
    fn every_fact_has_a_value_for_a_bare_person() {
        let empty = BTreeMap::new();
        let derived = facts(&person(&empty));
        for fact in crate::data_facts() {
            assert!(
                derived.contains_key(fact.name.as_str()),
                "missing mapping for {}",
                fact.name
            );
        }
    }
}
