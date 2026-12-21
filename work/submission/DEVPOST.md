# ForgeHacks December 2026 — Devpost Submission Packet

- **Project Title**: **Shut Out**
- **Tagline**: Approved for you. Never tested on you.
- **Track**: AI for Social Good
- **Additional Prize Eligibility**: **Vixentio Prize** (Multi-AI Coding & Verification Collaboration)
- **Built Within**: December 21–28, 2026 (ForgeHacks build window; all product code written inside the window)

---

## Inspiration

When the FDA approves a prescription drug, the label often covers tens of millions of Americans. Yet the pivotal Phase 3 clinical trials that proved the drug worked typically exclude huge shares of those exact patients—older adults, people with reduced kidney function, people taking common medications, or people with diabetes alongside heart disease.

Take **Wegovy** for preventing heart attack and stroke: the FDA label covers an estimated **14.6 million** U.S. adults, yet its pivotal cardiovascular trial (**SELECT**) excluded everyone with diabetes—shutting out **at least 54.0%** of the people the label now covers. For **Ohtuvayre** (COPD), both twin pivotal trials (**ENHANCE-1** and **ENHANCE-2**) shut out **at least 40.4%** of label-covered adults. For **Auvelity** (depression), **38.4%** are shut out of *both* pivotal trials. For **Jardiance** in heart failure, **32.0%**.

Most patients and clinicians have no way to check this gap without digging through 100+ page ClinicalTrials.gov protocol PDFs. We built **Shut Out** to make that gap visible, verifiable, and private.

---

## What It Does

**Shut Out** puts the FDA label side by side with the official Phase 3 clinical trial protocols across **21 FDA-approved prescription drug uses** and **44 pivotal clinical trials** (**1,883 rules**), evaluated against **8,965 U.S. adults** from the CDC's **NHANES 2017–March 2020** survey (weighted to **247,835,717 U.S. adults**):

1. **Walk (WebGL2 Editorial Walkthrough)**: Step through a trial's real eligibility doors in dark paper-and-ink 3D as the NHANES crowd thins behind each closing door—separating `who` doors (age, kidneys, other conditions, other drugs) from disease-stage thresholds.
2. **All Doors**: Inspect every inclusion and exclusion rule grouped by topic, with exact verbatim quotes, protocol page numbers, direct ClinicalTrials.gov links, and `both` / `third` / `open` settlement provenance.
3. **Atlas**: Compare all **21 drug uses** side by side with live subgroup splits (**Overall**, **By age**, **By kidney eGFR**, **By conditions**) computed directly in the browser via Rust/WebAssembly.
4. **Reopen a Door**: Drag live numeric threshold sliders (e.g., eGFR, HbA1c, systolic BP) to see instantaneously how many weighted Americans would have been allowed back into a pivotal trial.
5. **Add Yourself (100% Local & Private)**: Enter your own age, lab values, conditions, or medications to walk through any trial privately—all logic runs locally inside Rust/WASM with zero network requests.
6. **Proof**: Inspect our pre-registered validation suite (`eval/PREREG.md`), including cryptographic hashes for our sealed benchmark test, 214-door blind audit, verbatim quote verification, and two-reader consistency metrics.

> **Medical Safety**: Every view clearly notes that being shut out of a clinical trial does not mean a medicine is wrong for you, and reminds users never to stop a prescription without talking to their doctor or pharmacist.

---

## How We Built It

- **Offline AI Protocol Pipeline, Zero Runtime AI**: No LLM runs in the browser. Offline, two independent models (**Gemini 4 Neon** and **DeepSeek V4.1 Flash 1214**) read each official ClinicalTrials.gov protocol PDF independently (with the study drug name redacted as `[NAME]`) and emitted typed expressions in our formal rule language (`SPEC.md`) with exact page-numbered quotes.
- **Rust Three-Valued Kleene Logic Engine (`crates/engine` + `crates/engine-wasm`)**: Built in pure Rust and compiled to WebAssembly (`477 KB` `.wasm`, `157 KB` gzipped). Every rule evaluates to `True`, `False`, or `Unknown` (Kleene logic). Anything not measured in NHANES (`ask(...)`, `judge(...)`, `promise(...)`) stays **fog** (`Unknown`), mathematically guaranteeing that every headline percentage is a **conservative lower bound (floor)** rather than a guess. Includes full RxNorm/NHANES medication matching (`takes("...")`) verified across all 8,965 survey respondents.
- **Differential Testing & Grouped Settlement (`crates/shutout`)**: Our Rust CLI runs both readers on all 8,965 NHANES adults, accepts rules where both readers agree on every person (`1,368` rules), clusters overlapping disputed rules into complete criterion groups (`489` groups), and sends each group with raw protocol text to a third reader (**Kimi K3.1 Pro** / **Gemini 3.8 Flash**). Any rule that still fails quote, number, or grammar checks is automatically locked to `open` fog (`63` rules, `3.3%`).
- **Zero-Framework WebGL2 Editorial Frontend (`web/`)**: Pure TypeScript + Vite + custom WebGL2 ink renderer (`ink.ts`), URL-synced views (`?use=&trial=&view=`), and 128/128 verified parity between the Rust WASM engine and a clean TypeScript fallback.

---

## Challenges We Ran Into

1. **Fragmented Multi-Branch Criteria (SELECT & ENHANCE-1)**: Our first 1:1 settlement design split compound eligibility sentences across separate third-reader prompts—causing a single male contraception fragment in ENHANCE-1 to block 100% of women (72.7% shutout vs 39.9% in its twin trial ENHANCE-2) and splitting SELECT's cardiovascular `OR` criteria into conflicting doors. Rebuilding `settle.rs` around overlap-based group clustering (`groups()` with boilerplate filtering and cross-side isolation) eliminated every fragment door: **ENHANCE-1 and ENHANCE-2 now match to the tenth of a percent (`40.4%` / `53.0%` vs `40.4%` / `53.0%`)**, and SELECT's broken doors vanished (`0` single-sex gate regressions across all 44 trials).
2. **Corrupted PDF Symbol Fonts & Spaced Glyphs**: Several ClinicalTrials.gov PDFs stored `≥` / `≤` as unreadable C1 control bytes (`U+0095`, `U+0094`) or inserted spaces between every letter (SELECT, SURPASS-1/2/5), while ENHANCE-1 was a 9.5 MB scanned image PDF and Tryvio's `Prot_001.pdf` turned out to be a COVID-19 addendum rather than the main `Prot_000.pdf` protocol. We built deterministic C1-aware quote checking, letter-spacing recovery, verified 4-page OCR transcription for ENHANCE-1, and recovered `Prot_000.pdf` for PRECISION to achieve **44 / 44 (100%)** pivotal trial coverage across all **21 / 21** drug uses.
3. **Pre-Registered Scientific Rigor**: We refused to cherry-pick metrics. In `eval/PREREG.md`, we fixed all 4 tests before extracting product rules and froze SHA-256 hashed Rust/WASM predictions before unsealing 12 published NHANES benchmark papers (`eval/sealed/key.json`).

---

## Accomplishments That We're Proud Of

- **21 / 21 FDA Drug Uses · 44 / 44 Pivotal Trials · 1,883 Verified Rules** — zero unread trials, zero runtime AI calls, 100% client-side privacy.
- **Test 1 (Sealed Published NHANES Benchmark)**: **12 / 12 floor held** (max excess **+0.11 percentage points** vs 3.0 pt bar; FIDELIO-DKD `0.43%` vs published `0.41%`, SCORED `1.05%` vs `1.16%`, SURMOUNT-1 `42.7%` vs `38.0%`). Overall median distance **5.31 pts** (beating all-in `98.7` and age-only `98.3`; we transparently report that trivial nobody-in achieves `1.33` on the 10 narrow-disease adult-denominator papers while failing by `38.0 pts` on broad obesity trials where Shut Out is within `4.7–8.3 pts`).
- **Test 2 (Blind Audit of Every Big Door > 1%)**: **213 / 214 (99.5%)** matched blind protocol re-reading on first pass (bar ≥ 95%); the 1 over-strict stage door (`DAPA-HF`) was fixed before release → **214 / 214 (100.0%)**.
- **Test 3 (Verbatim Protocol Quotes)**: **1,820 / 1,820 (100.0%)** active doors verified against source protocol pages; 1 mis-paged third-reader rule was automatically demoted to `open` fog by our Rust checker.
- **Test 4 (Two-Reader Consistency)**: **89.9%** median person-verdict agreement across 44 trials (`74.1%–96.9%`).
- **WASM / TS Exact Parity**: **128 / 128 checks, 0 diffs** between compiled Rust WASM and TypeScript fallback across all 21 uses × 4 splits + 44 trials + personal medicine inputs.

---

## Multi-AI Collaboration Log (Vixentio Prize)

Shut Out was engineered through an explicit, audited multi-AI workflow where **no single model is trusted unchecked** and every stage is verified by deterministic Rust tests, independent Python oracles, and real Headless Chrome rendering:

| AI Model / Agent | Role in Shut Out | Concrete Verified Outputs |
| --- | --- | --- |
| **Claude Opus 5.5** | Initial architecture, problem preregistration (`eval/PREREG.md`), data contract (`SPEC.md`, `DESIGN.md`), and lead orchestration | Authored `SPEC.md`, `DESIGN.md`, `eval/PREREG.md`; discovered NHANES P-cycle structure and built initial blinded prompt harness |
| **GPT-6.2 Sol** | Core Rust workspace bootstrap (`shutout-engine`, `shutout` CLI, NHANES SAS parser) | Bootstrapped the initial Rust expression evaluator, Kleene three-valued logic, and NHANES survey ingestor |
| **GPT-6.3 Astra** | WebGL2 editorial paper-and-ink 3D scene (`ink.ts`, `paper.ts`, `film.ts`, `tools/shoot.mjs`) | Built the WebGL2 3D paper-wall walkthrough renderer and deterministic Headless Chrome shooting harness |
| **Gemini 4 Neon** | Lead integration & adjudication, Reader #1 across all 47 protocols, ENHANCE-1 scan transcription, and final verification | Produced blinded protocol readings for all 47 trials; transcribed ENHANCE-1 pp. 56–59 (verified line-by-line against scan); root-caused SELECT/ENHANCE-1 grouping bug; executed sealed Test 1 & Test 2 adjudication |
| **DeepSeek V4.1 Flash (1214) Swarms** | Parallel competitive coding (`2×` isolated workspaces per feature), Reader #2 across all 47 protocols, 214-door blind audit, and multi-reviewer red-team code audits | Implemented `takes()` medication matching, 4 new NHANES facts, `settle prepare/apply`, `bundle` table, P6 group clustering, Rust WASM browser bridge, and Atlas/Reopen/Proof UI views—each built by 2 competing workers, benchmarked, and reviewed by 2 independent red-team reviewers |
| **Kimi K3.1 Pro & Gemini 3.8 Flash** | Independent Third-Reader Settlement (tie-breaker on disputed criterion groups) | Settled all 503 disputed rule groups across 47 trials against raw protocol excerpts without sharing training lineage with both primary readers |
| **Gemini Media Models (`gemini-3.8-flash-tts`)** | Demo video narration audio | Generated clean English narration paired with real 1080p Headless Chrome captures of the live Rust/WASM web app |

---

## What We Learned & What's Next

- **Differential testing turns LLMs from oracles into compilers**: Having two distinct model families translate legal/clinical prose into a typed DSL and testing them against 8,965 real survey records immediately surfaced subtle misreadings that single-model prompting hides.
- **Three-valued logic is essential for honest healthcare data**: Distinguishing *"not in the survey"* (`Unknown`) from *"not eligible"* (`False`) kept our floor 12/12 accurate against published epidemiology papers.
- **What's Next**: Expanding beyond 21 blockbuster uses to oncology and pediatric labeling, adding multi-cycle NHANES trend comparisons, and publishing an open community PR workflow so clinicians can submit new FDA drug protocols verified automatically by `shutout check` in CI.
