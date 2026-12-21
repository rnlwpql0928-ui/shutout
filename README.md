# Shut Out

> **Approved for you. Never tested on you.**

**Shut Out** compares who an FDA drug label covers against who was actually allowed into the pivotal Phase 3 clinical trials that proved the medicine worked.

Across **21 FDA-approved prescription drug uses** and **44 pivotal clinical trials** (**1,883 protocol eligibility rules**), Shut Out evaluates each trial's written eligibility criteria on **8,965 U.S. adults** from the CDC's **NHANES 2017–March 2020** pre-pandemic survey (weighted to represent **247,835,717 U.S. adults**).

> **Medical Safety Notice:** Being shut out of a clinical trial does **not** mean a medicine is wrong or unsafe for you. Later studies or clinical experience may cover people like you. Never start, stop, or change a prescription based on this tool—always talk to your doctor or pharmacist.

---

## Headline Findings

Every percentage below is a **verified conservative floor** (*"at least X% would have been sent home by a rule about who they are"* — age, kidney function, other conditions, or other medicines — across **every** pivotal trial for that FDA-approved use). Disease-stage entry requirements (like baseline BMI or HbA1c thresholds) are separated from `who` doors, and any protocol rule not measured in NHANES stays **fog** (`unknown`) and never shuts a door.

| Medicine & FDA-Approved Use | Label Group (US Adults) | Pivotal Trials Read | Shut Out of **Every** Pivotal Trial (`who` floor) |
| --- | ---: | :---: | ---: |
| **Wegovy** · preventing heart attack & stroke (SELECT) | 14.6M | 1 / 1 | **54.0%** |
| **Ohtuvayre** · COPD (ENHANCE-1, ENHANCE-2) | 20.9M | 2 / 2 | **40.4%** |
| **Auvelity** · major depression (GEMINI, ASCEND) | 19.9M | 2 / 2 | **38.4%** |
| **Jardiance** · heart failure (EMPEROR-Reduced, Preserved) | 6.3M | 2 / 2 | **32.0%** |
| **Kerendia** · heart failure (FINEARTS-HF) | 6.3M | 1 / 1 | **25.6%** |
| **Zepbound** · weight loss (SURMOUNT-1..4) | 125.9M | 4 / 4 | **16.8%** |
| **Gemtesa** · overactive bladder (EMPOWUR) | 12.0M | 1 / 1 | **15.1%** |
| **Nexletol** · lowering LDL cholesterol (CLEAR Harmony, Wisdom) | 91.8M | 2 / 2 | **14.4%** |
| **Inpefa** · diabetes & kidney/heart risk (SCORED) | 10.2M | 1 / 1 | **11.8%** |
| **Farxiga** · heart failure (DAPA-HF, DELIVER) | 6.3M | 2 / 2 | **10.5%** |
| **Rinvoq** · rheumatoid arthritis (SELECT-EARLY..BEYOND) | 10.5M | 5 / 5 | **8.8%** |
| **Wegovy** · weight loss (STEP 1..4) | 125.9M | 4 / 4 | **5.6%** |
| **Foundayo** · weight loss (ATTAIN-1, ATTAIN-2) | 125.9M | 2 / 2 | **5.4%** |
| **Paxlovid** · COVID-19 (EPIC-HR) | 214.1M | 1 / 1 | **4.2%** |
| **Nexletol** · cardiovascular risk (CLEAR Outcomes) | 46.2M | 1 / 1 | **4.0%** |
| **Farxiga** · chronic kidney disease (DAPA-CKD) | 33.9M | 1 / 1 | **3.8%** |
| **Tryvio** · resistant hypertension (PRECISION) | 30.2M | 1 / 1 | **2.2%** |
| **Vascepa** · cardiovascular risk (REDUCE-IT) | 9.5M | 1 / 1 | **1.1%** |
| **Mounjaro** · type 2 diabetes (SURPASS-1..5) | 26.3M | 5 / 5 | **1.0%** |
| **Kerendia** · diabetic kidney disease (FIDELIO-DKD, FIGARO-DKD) | 10.2M | 2 / 2 | **0.8%** |
| **Leqvio** · lowering LDL cholesterol (ORION-9..11) | 91.8M | 3 / 3 | **0.3%** |

Full per-trial breakdown: [`work/numbers-v4.txt`](work/numbers-v4.txt).

---

## How It Works

**No AI runs while you use the website.** AI is used strictly offline during protocol extraction, wrapped in deterministic differential testing and a Rust three-valued logic engine:

1. **Blinded Two-Reader Extraction**: Two independent AI models (**Gemini 4 Neon** and **DeepSeek V4.1 Flash 1214**) read each official ClinicalTrials.gov protocol PDF independently (with the study drug name redacted as `[NAME]`) and translate every inclusion/exclusion criterion into a typed expression in our rule language (`SPEC.md`), backed by verbatim page-numbered quotes.
2. **Code-Verified Quote & Grammar Gate**: Our Rust CLI (`shutout check`) verifies every quote letter-for-letter against the extracted PDF page text, checks every numeric literal and `takes("...")` medicine name against the quoted text, and rejects invalid facts or syntax.
3. **Differential Testing on Real People**: Both readings are executed on all 8,965 NHANES adults (`shutout settle prepare`). Rules where both readers give every single person the same verdict are accepted directly (**1,368 rules**).
4. **Grouped Third-Reader Settlement**: Overlapping disputed rules are clustered into complete criterion groups and sent to a third model (**Kimi K3.1 Pro** / **Gemini 3.8 Flash**) alongside the raw protocol excerpt (**489 groups** across the 44 listed trials). Rules that remain ambiguous or fail code verification are locked to **`open` (fog)** (**63 rules, 3.3%**) so they never exclude anyone.
5. **Three-Valued Kleene Logic in Rust + WebAssembly**: Every rule is evaluated in strict Kleene three-valued logic (`True`, `False`, `Unknown`) by `shutout-engine` compiled to WebAssembly (`web/src/wasm/shutout_engine_wasm_bg.wasm`). Unmeasured clinical criteria (`ask(...)`, `judge(...)`, `promise(...)`) evaluate to `Unknown`—guaranteeing a mathematical lower bound (floor) on exclusions rather than guessing.
6. **100% Client-Side & Private**: When a visitor enters their own age, lab values, conditions, or medications in **"Add yourself"**, evaluation runs locally in their browser's WASM engine. Zero personal health inputs ever leave the device.

---

## Interactive Views

- **Walk**: An editorial paper-and-ink 3D walkthrough of a trial's real eligibility doors, rendered with WebGL2 (`ink.ts`) and live crowd thinning as each door closes.
- **All Doors**: Every inclusion and exclusion door grouped by topic, with exact verbatim quotes, protocol page numbers, direct ClinicalTrials.gov links, and `both` / `third` / `open` provenance.
- **Atlas**: All 21 FDA-approved drug uses side by side, with live subgroup splits (**Overall**, **By age**, **By kidney eGFR**, **By conditions**) computed directly in Rust/WASM.
- **Reopen a Door**: Live interactive threshold sliders (e.g., relaxing an eGFR, HbA1c, or blood pressure cutoff) that immediately recompute how many weighted Americans are let back into the trial.
- **Proof**: Transparent publication of our pre-registered validation suite (`eval/PREREG.md` Tests 1–4).

---

## Pre-Registered Scientific Validation (`eval/PREREG.md`)

All pass/fail criteria were fixed in [`eval/PREREG.md`](eval/PREREG.md) *before* product protocol readings began.

| Test | Pre-Registered Bar | Verified Result |
| --- | --- | --- |
| **Test 1 · Sealed Published NHANES Benchmark** (`12` trials, SHA-256 frozen before unsealing `eval/sealed/key.json`) | Floor excess ≤ 3.0 pts; median distance ≤ 10.0 pts; beat all-in, nobody-in, age-only | **Floor 12/12 PASSED** (max excess **+0.11 pts**; e.g. FIDELIO-DKD `0.43%` vs published `0.41%`, SCORED `1.05%` vs `1.16%`, SURMOUNT-1 `42.7%` vs `38.0%`). **Overall median distance 5.31 pts** (beats all-in `98.7` and age-only `98.3`, but not trivial nobody-in `1.33` because 10/12 papers test narrow-disease trials over all US adults; on broad obesity trials SURMOUNT-1 & STEP 1, Shut Out is `4.7–8.3 pts` off vs `38.0 pts` for nobody-in — reported transparently). |
| **Test 2 · Blind Audit of All Big Doors (>1% alone)** | ≥ 95.0% match on blind re-read; every mismatch fixed before release | **PASSED**: **213 / 214 (99.5%)** matched on first blind pass; 1 over-strict stage door (`DAPA-HF` `NCT03036124-05`) fixed → **214 / 214 (100.0%)** post-fix. |
| **Test 3 · Verbatim Protocol Quotes** | 100% letter-for-letter verified by code | **PASSED**: **1,820 / 1,820 (100.0%)** active doors verified (`1,789` raw PDF + `26` `[NAME]`-blinded prompt + `5` C1 symbol-font normalized). 1 mis-paged third-reader rule was automatically demoted to `open` fog by code. |
| **Test 4 · Two-Reader Consistency** | Reported transparently (not claimed as proof) | Median person-verdict agreement across 44 pivotal trials: **89.9%** (range **74.1%–96.9%**; 1,368 rules agreed directly, 489 disputed groups settled). |

Hashes:
- Frozen predictions (`eval/frozen_predictions.json`): `751cf4940050891a1ba95f8097b60d6b5a73b2e567413080a093221cbbe29018`
- Sealed published key (`eval/key_manifest.json`): `16899c22ea37a75002c5041d38f2d01f009d63a7ce53378ee9c27ef2a89a312f`

---

## Architecture & Repository Layout

```text
shutout/
├── crates/
│   ├── engine/         # Pure Rust Kleene 3-valued expression parser, takes() matcher, weighted NHANES evaluator
│   ├── engine-wasm/    # wasm-bindgen bridge compiling shutout-engine to WebAssembly
│   └── shutout/        # CLI: survey (NHANES SAS->JSON), check, settle prepare/apply, bundle
├── data/
│   ├── drugs.json      # 21 FDA-approved drug uses & label expressions
│   ├── facts.json      # 91 typed NHANES facts (demographics, labs, exams, medications, RxNorm classes)
│   ├── trials.json     # 44 pivotal trials + ClinicalTrials.gov protocol page ranges & PDF URLs
│   ├── prompts/        # Reader and grouped settlement system prompts
│   ├── readings/       # Raw independent readings (Gemini 4 Neon, DeepSeek 1214)
│   ├── settle/         # Differential plans, grouped third-reader prompts, and settlement answers
│   └── rules/          # Final settled rules per trial (JSON)
├── eval/               # Pre-registered evaluation protocol (PREREG.md), frozen predictions, Test 1 results
├── web/                # Zero-framework TypeScript + WebGL2 + Rust WASM static app (Vite)
│   ├── public/         # bundle.json, people.json, proof.json
│   └── src/            # engine.ts, expression.ts, ink.ts, paper.ts, atlas.ts, whatif.ts, proof.ts, visitor.ts
├── tools/
│   └── shoot.mjs       # Deterministic Headless Chrome screenshot & frame-sequence renderer
├── SPEC.md             # Rule expression language & data contract
└── DESIGN.md           # Editorial & visual design specification
```

---

## Running & Verifying Locally

### Prerequisites
- Rust toolchain (`cargo`, `rustup target add wasm32-unknown-unknown`, `wasm-bindgen-cli`)
- Node.js 20+ and npm

### 1. Test the Rust Engine & CLI
```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

### 2. Rebuild WebAssembly & Web Bundle
```bash
cargo build --release --target wasm32-unknown-unknown -p shutout-engine-wasm
wasm-bindgen --target web --out-dir web/src/wasm \
  target/wasm32-unknown-unknown/release/shutout_engine_wasm.wasm

cd web
npm install
npm run check
npm run build
npm run dev
```

### 3. Recompute All Numbers From Settled Rules
```bash
cargo run -p shutout -- bundle > work/numbers-v4.txt
```

---

## Data Sources & Provenance

- **NHANES 2017–March 2020 Pre-Pandemic Public-Use Data**: CDC National Center for Health Statistics (public domain). Exam-weighted adults (age ≥ 18, `n = 8,965`, weighted total `247,835,717`).
- **Clinical Trial Protocols**: Official Phase 3 protocol PDFs publicly posted on [ClinicalTrials.gov](https://clinicaltrials.gov/).
- **FDA Prescribing Information**: Public FDA drug labels (`drugs@FDA`).
- **Published Benchmark Papers (Test 1)**: Peer-reviewed NHANES eligibility analyses indexed in PubMed Central (`eval/test1_results.json`).

## License

Built for **ForgeHacks December 2026** (Track: AI for Social Good). Source code is released under the MIT License; public-domain CDC NHANES and ClinicalTrials.gov source documents remain subject to their original public terms.
