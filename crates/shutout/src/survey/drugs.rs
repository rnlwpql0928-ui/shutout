use std::collections::{BTreeMap, BTreeSet};

use shutout_engine::UNNAMED_MEDICINE as UNNAMED;

use super::xport::Table;

const DIABETES: u8 = 1;
const PRESSURE: u8 = 2;
const INJECTED_DIABETES: u8 = 4;

const CLASSES: &[(&str, u8, &str)] = &[
    ("on_insulin", INJECTED_DIABETES, "INSULIN|INSULIN ASPART|INSULIN ASPART PROTAMINE|INSULIN DEGLUDEC|INSULIN DETEMIR|INSULIN GLARGINE|INSULIN GLULISINE|INSULIN ISOPHANE|INSULIN ISOPHANE (NPH)|INSULIN ISOPHANE, HUMAN|INSULIN LISPRO|INSULIN LISPRO PROTAMINE|INSULIN REGULAR|INSULIN REGULAR, HUMAN|INSULIN HUMAN INHALED"),
    ("on_glp1", INJECTED_DIABETES, "ALBIGLUTIDE|DULAGLUTIDE|EXENATIDE|LIRAGLUTIDE|LIXISENATIDE|SEMAGLUTIDE|TIRZEPATIDE"),
    ("on_dpp4", DIABETES, "ALOGLIPTIN|LINAGLIPTIN|SAXAGLIPTIN|SITAGLIPTIN"),
    ("on_sglt2", DIABETES, "CANAGLIFLOZIN|DAPAGLIFLOZIN|EMPAGLIFLOZIN|ERTUGLIFLOZIN|BEXAGLIFLOZIN|SOTAGLIFLOZIN"),
    ("on_metformin", DIABETES, "METFORMIN"),
    ("on_sulfonylurea", DIABETES, "ACETOHEXAMIDE|CHLORPROPAMIDE|GLIMEPIRIDE|GLIPIZIDE|GLYBURIDE|TOLAZAMIDE|TOLBUTAMIDE"),
    ("on_glitazone", DIABETES, "PIOGLITAZONE|ROSIGLITAZONE|TROGLITAZONE"),
    ("", DIABETES, "ACARBOSE|MIGLITOL"),
    ("", DIABETES, "NATEGLINIDE|REPAGLINIDE"),
    ("", DIABETES, "BROMOCRIPTINE"),
    ("", DIABETES, "COLESEVELAM"),
    ("", INJECTED_DIABETES, "PRAMLINTIDE"),
    ("on_statin", 0, "ATORVASTATIN|FLUVASTATIN|LOVASTATIN|PITAVASTATIN|PRAVASTATIN|ROSUVASTATIN|SIMVASTATIN"),
    ("on_ace_or_arb", PRESSURE, "BENAZEPRIL|CAPTOPRIL|ENALAPRIL|ENALAPRILAT|FOSINOPRIL|LISINOPRIL|MOEXIPRIL|PERINDOPRIL|QUINAPRIL|RAMIPRIL|TRANDOLAPRIL"),
    ("on_ace_or_arb", PRESSURE, "AZILSARTAN|AZILSARTAN MEDOXOMIL|CANDESARTAN|EPROSARTAN|IRBESARTAN|LOSARTAN|OLMESARTAN|OLMESARTAN MEDOXOMIL|TELMISARTAN|VALSARTAN"),
    ("on_diuretic", PRESSURE, "BENDROFLUMETHIAZIDE|CHLOROTHIAZIDE|CHLORTHALIDONE|HYDROCHLOROTHIAZIDE|INDAPAMIDE|METHYCLOTHIAZIDE|METOLAZONE|POLYTHIAZIDE|TRICHLORMETHIAZIDE"),
    ("on_diuretic", PRESSURE, "BUMETANIDE|ETHACRYNIC ACID|FUROSEMIDE|TORSEMIDE"),
    ("on_diuretic", PRESSURE, "AMILORIDE|TRIAMTERENE"),
    ("on_diuretic", 0, "ACETAZOLAMIDE|DICHLORPHENAMIDE|METHAZOLAMIDE|MANNITOL"),
    ("on_mineralocorticoid_blocker", PRESSURE, "EPLERENONE|SPIRONOLACTONE"),
    ("", PRESSURE, "FINERENONE"),
    ("", PRESSURE, "ACEBUTOLOL|ATENOLOL|BETAXOLOL|BISOPROLOL|CARVEDILOL|LABETALOL|METOPROLOL|NADOLOL|NEBIVOLOL|PENBUTOLOL|PINDOLOL|PROPRANOLOL|TIMOLOL"),
    ("", PRESSURE, "AMLODIPINE|CLEVIDIPINE|DILTIAZEM|FELODIPINE|ISRADIPINE|NICARDIPINE|NIFEDIPINE|NIMODIPINE|NISOLDIPINE|VERAPAMIL"),
    ("", PRESSURE, "DOXAZOSIN|PRAZOSIN|TERAZOSIN"),
    ("", PRESSURE, "CLONIDINE|GUANABENZ|GUANFACINE|METHYLDOPA"),
    ("", PRESSURE, "ALISKIREN"),
    ("", PRESSURE, "HYDRALAZINE|MINOXIDIL"),
    ("on_blood_thinner", 0, "APIXABAN|ARGATROBAN|BIVALIRUDIN|DABIGATRAN|DABIGATRAN ETEXILATE|DALTEPARIN|EDOXABAN|ENOXAPARIN|FONDAPARINUX|HEPARIN|RIVAROXABAN|TINZAPARIN|WARFARIN"),
    ("on_steroid_pills", 0, "CORTISONE|DEXAMETHASONE|FLUDROCORTISONE|HYDROCORTISONE|METHYLPREDNISOLONE|PREDNISOLONE|PREDNISONE"),
    ("on_antidepressant", 0, "AMITRIPTYLINE|AMOXAPINE|BUPROPION|CITALOPRAM|CLOMIPRAMINE|DESIPRAMINE|DESVENLAFAXINE|DOXEPIN|DULOXETINE|ESCITALOPRAM|ESKETAMINE|FLUOXETINE|FLUVOXAMINE|IMIPRAMINE|ISOCARBOXAZID|LEVOMILNACIPRAN|MAPROTILINE|MILNACIPRAN|MIRTAZAPINE|NEFAZODONE|NORTRIPTYLINE|PAROXETINE|PHENELZINE|PROTRIPTYLINE|SELEGILINE|SERTRALINE|TRANYLCYPROMINE|TRAZODONE|TRIMIPRAMINE|VENLAFAXINE|VILAZODONE|VORTIOXETINE"),
    ("on_antipsychotic", 0, "ARIPIPRAZOLE|ASENAPINE|BREXPIPRAZOLE|CARIPRAZINE|CHLORPROMAZINE|CLOZAPINE|FLUPHENAZINE|HALOPERIDOL|ILOPERIDONE|LOXAPINE|LUMATEPERONE|LURASIDONE|MOLINDONE|OLANZAPINE|PALIPERIDONE|PERPHENAZINE|PIMAVANSERIN|PIMOZIDE|QUETIAPINE|RISPERIDONE|THIORIDAZINE|THIOTHIXENE|TRIFLUOPERAZINE|ZIPRASIDONE"),
    ("on_opioid", 0, "BUPRENORPHINE|BUTORPHANOL|CODEINE|DIHYDROCODEINE|FENTANYL|HYDROCODONE|HYDROMORPHONE|LEVORPHANOL|MEPERIDINE|METHADONE|MORPHINE|NALBUPHINE|OXYCODONE|OXYMORPHONE|PENTAZOCINE|PROPOXYPHENE|TAPENTADOL|TRAMADOL"),
    ("on_thyroid_hormone", 0, "LEVOTHYROXINE|LIOTHYRONINE|LIOTRIX|THYROID|THYROID DESICCATED"),
    ("on_immune_suppressant", 0, "ABATACEPT|ADALIMUMAB|ANAKINRA|APREMILAST|AZATHIOPRINE|BARICITINIB|BELATACEPT|BELIMUMAB|BRODALUMAB|CANAKINUMAB|CERTOLIZUMAB|CERTOLIZUMAB PEGOL|CYCLOPHOSPHAMIDE|CYCLOSPORINE|ETANERCEPT|EVEROLIMUS|GOLIMUMAB|GUSELKUMAB|INFLIXIMAB|IXEKIZUMAB|LEFLUNOMIDE|MERCAPTOPURINE|METHOTREXATE|MYCOPHENOLATE MOFETIL|MYCOPHENOLIC ACID|NATALIZUMAB|OCRELIZUMAB|RISANKIZUMAB|RITUXIMAB|SARILUMAB|SECUKINUMAB|SIROLIMUS|TACROLIMUS|TILDRAKIZUMAB|TOCILIZUMAB|TOFACITINIB|UPADACITINIB|USTEKINUMAB|VEDOLIZUMAB"),
];

#[derive(Default)]
pub(super) struct Medicines {
    recorded: bool,
    incomplete: bool,
    count: Option<f64>,
    classes: BTreeSet<usize>,
    names: BTreeSet<String>,
}

/// Lower case, one space between words.
fn normalize(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// True for a drug name the person really gave us.
fn usable(drug: &str) -> bool {
    !drug.contains("UNKNOWN")
        && !drug.contains("REFUSED")
        && !drug.contains("DON'T KNOW")
        && !drug.contains("NOT SPECIFIED")
}

/// The NHANES codes RXQ_RX uses in place of a medicine name: 55555 unknown,
/// 77777 refused, 99999 don't know.
///
/// Such a row means "one medicine whose name we do not have", so it becomes
/// the shared entry `?` (`UNNAMED_MEDICINE`) in the people file, never a name.
fn unnamed_code(drug: &str) -> bool {
    matches!(drug.trim(), "55555" | "77777" | "99999")
}

impl Medicines {
    fn complete(&self) -> bool {
        self.recorded && !self.incomplete
    }

    /// The generic names this person takes, or none when the answer about
    /// medicines is unusable.
    pub(super) fn names(&self) -> Option<&BTreeSet<String>> {
        self.complete().then_some(&self.names)
    }

    fn has(&self, name: &str) -> Option<bool> {
        if self.classes.iter().any(|&id| CLASSES[id].0 == name)
            || (name == "on_diuretic" && self.has("on_mineralocorticoid_blocker") == Some(true))
        {
            Some(true)
        } else {
            self.complete().then_some(false)
        }
    }

    fn classes(&self, kind: u8) -> Option<f64> {
        self.complete().then(|| {
            self.classes
                .iter()
                .filter(|&&id| CLASSES[id].1 & kind != 0)
                .count() as f64
        })
    }

    pub(super) fn any_diabetes(&self) -> Option<bool> {
        if self
            .classes
            .iter()
            .any(|&id| CLASSES[id].1 & (DIABETES | INJECTED_DIABETES) != 0)
        {
            Some(true)
        } else {
            self.complete().then_some(false)
        }
    }

    pub(super) fn insulin(&self) -> Option<bool> {
        self.has("on_insulin")
    }

    pub(super) fn facts(&self) -> impl Iterator<Item = (&'static str, Option<f64>)> + '_ {
        CLASSES
            .iter()
            .filter(|(name, _, _)| !name.is_empty() && *name != "on_insulin")
            .map(|&(name, _, _)| (name, super::derive::boolean(self.has(name))))
            .chain([
                ("diabetes_pill_kinds", self.classes(DIABETES)),
                ("blood_pressure_drug_kinds", self.classes(PRESSURE)),
                ("prescription_count", self.count),
            ])
    }
}

pub(super) fn summarize(table: &Table) -> BTreeMap<u32, Medicines> {
    let names = CLASSES
        .iter()
        .enumerate()
        .flat_map(|(id, &(_, _, names))| names.split('|').map(move |name| (name, id)))
        .collect::<BTreeMap<_, _>>();
    let mut people = BTreeMap::<_, Medicines>::new();
    for row in 0..table.rows() {
        let Some(id) = table.number(row, "SEQN").filter(|id| *id > 0.) else {
            continue;
        };
        let person = people.entry(id as u32).or_default();
        match table.number(row, "RXDUSE") {
            Some(2.) => {
                person.recorded = true;
                person.count = Some(0.);
            }
            Some(1.) => {
                person.recorded = true;
                person.count = table
                    .number(row, "RXDCOUNT")
                    .filter(|v| !matches!(*v, 77. | 99. | 777. | 999.))
                    .or(person.count);
                match table.string(row, "RXDDRUG") {
                    Some(drug) if unnamed_code(drug) => {
                        person.names.insert(UNNAMED.to_owned());
                    }
                    Some(drug) if usable(drug) => {
                        person.classes.extend(
                            drug.split(';')
                                .filter_map(|part| names.get(part.trim()))
                                .copied(),
                        );
                        let name = normalize(drug);
                        if !name.is_empty() {
                            person.names.insert(name);
                        }
                    }
                    _ => person.incomplete = true,
                }
            }
            _ => person.incomplete = true,
        }
    }
    people
}

#[cfg(test)]
mod tests {
    use super::{summarize, Medicines};
    use crate::survey::xport::{Column, Table};

    /// One row of the RXQ_RX fixture: person, RXDUSE, RXDCOUNT, RXDDRUG.
    type Row<'a> = (u32, Option<f64>, Option<f64>, Option<&'a str>);

    /// One RXQ_RX table of the given rows, in order.
    fn rxq(rows: &[Row<'_>]) -> Table {
        let id = rows
            .iter()
            .map(|row| Some(f64::from(row.0)))
            .collect::<Vec<_>>();
        let used = rows.iter().map(|row| row.1).collect::<Vec<_>>();
        let count = rows.iter().map(|row| row.2).collect::<Vec<_>>();
        let drug = rows.iter().map(|row| row.3).collect::<Vec<_>>();
        Table::fixture(&[
            ("SEQN", Column::Numbers(&id)),
            ("RXDUSE", Column::Numbers(&used)),
            ("RXDCOUNT", Column::Numbers(&count)),
            ("RXDDRUG", Column::Texts(&drug)),
        ])
    }

    /// The names of every person from 1 to `people`.
    fn names(people: u32, rows: &[Row<'_>]) -> Vec<Option<Vec<String>>> {
        let recorded = summarize(&rxq(rows));
        (1..=people)
            .map(|id| {
                recorded
                    .get(&id)
                    .and_then(Medicines::names)
                    .map(|names| names.iter().cloned().collect::<Vec<_>>())
            })
            .collect()
    }

    #[test]
    fn unknown_codes_are_one_unnamed_medicine() {
        for code in ["55555", "77777", "99999"] {
            let got = names(1, &[(1, Some(1.), Some(1.), Some(code))]);
            assert_eq!(got, [Some(vec!["?".to_owned()])], "{code}");
        }
    }

    #[test]
    fn a_code_is_never_a_medicine_name() {
        let rows = [
            (1, Some(1.), Some(1.), Some("55555")),
            (2, Some(1.), Some(1.), Some("77777")),
            (3, Some(1.), Some(1.), Some("99999")),
        ];
        for list in names(3, &rows).into_iter().flatten() {
            assert!(
                !list
                    .iter()
                    .any(|name| name.chars().all(|c| c.is_ascii_digit())),
                "{list:?}"
            );
            assert_eq!(list, ["?"]);
        }
    }

    #[test]
    fn a_code_plus_a_name_keeps_the_name() {
        let rows = [
            (1, Some(1.), Some(2.), Some("55555")),
            (1, Some(1.), Some(2.), Some("Metformin Hydrochloride")),
            (2, Some(1.), Some(1.), Some("Metformin Hydrochloride")),
        ];
        let got = names(2, &rows);
        assert_eq!(
            got[0],
            Some(vec!["?".to_owned(), "metformin hydrochloride".to_owned()])
        );
        assert_eq!(got[1], Some(vec!["metformin hydrochloride".to_owned()]));
    }

    #[test]
    fn classes_and_count_ignore_the_code() {
        let rows = [
            (1, Some(1.), Some(2.), Some("99999")),
            (1, Some(1.), Some(2.), Some("METFORMIN")),
            (2, Some(1.), Some(1.), Some("METFORMIN")),
        ];
        let people = summarize(&rxq(&rows));
        let person = people.get(&1).expect("person 1");
        assert_eq!(person.names().map(|names| names.len()), Some(2));
        assert_eq!(person.insulin(), Some(false));
        assert_eq!(person.any_diabetes(), Some(true));
        let facts = person.facts().collect::<Vec<_>>();
        assert_eq!(facts.last().map(|(_, v)| *v), Some(Some(2.)));
        assert_eq!(
            facts.iter().filter(|(_, v)| *v == Some(1.)).count(),
            2,
            "{facts:?}"
        );
        assert!(facts
            .iter()
            .any(|(name, v)| *name == "on_metformin" && *v == Some(1.)));
    }
}
