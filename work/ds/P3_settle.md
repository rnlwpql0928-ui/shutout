# Task P3: `settle` — turn two readings of a trial into one rule file

You are working in a full copy of a Rust workspace (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish the whole job and prove it with tests.

## Background
Two AI readers turned each trial's entry criteria into rules: `data/readings/<NCT>.gemini-4-neon.json` and `data/readings/<NCT>.deepseek-1214.json` (41 trials each). Each file is `{"nct", "reader", "rules": [...]}`; a rule has `item`, `side`, `expr`, `label`, `topic`, `quotes` (text and page). The `check` command (crates/shutout/src/reading.rs) tests a reading against the protocol text; `compare` pairs rules of two readings by their quotes and gives, per pair, the share of survey people with the same verdict (`same`, `clash`, `one_fog`). Read SPEC.md ("Rules and doors", `settled_by`) and `data/prompts/settle.md` first.

The third opinion comes from a model the lead calls outside this program, so `settle` has two steps and makes no network calls.

## Step 1: `shutout settle prepare <NCT> [--a gemini-4-neon] [--b deepseek-1214]`
- Load both readings, run `check` on each (protocol text from `.cache/protocols/<NCT>.pages.json`, page range and masks from `data/trials.json`, as `check` already does) and `compare` them.
- A pair is **agreed** when both rules passed `check`, have the same `side`, and give every survey person the same verdict (`same` is 1.0 over all people). Keep the rule whose expression has more `ask(...)` detail (more ask atoms; tie: reading a).
- Everything else is **disputed**: pairs that differ, pairs where either side failed `check`, and rules only one reader found (write "the other reader found no such rule" in place of the missing reading).
- For each disputed item write `data/settle/<NCT>/<nn>.prompt.txt` from `data/prompts/settle.md`: `{facts}` as the reading prompt builds it from `data/facts.json` (`- name (unit or yes/no): means`), `{quotes_with_page}` (each quote as `p. N: "text"`), `{reading_a}` and `{reading_b}` as JSON of the two rules without reader names, the two placed in a random order seeded by the NCT and item number. Also write `data/settle/<NCT>/plan.json` listing agreed and disputed items with their source rules.
- Print a short table: agreed / disputed / only-a / only-b, and the share of person-verdicts the two readers agreed on before settling.

## Step 2: `shutout settle apply <NCT>`
- Read `plan.json` and every `data/settle/<NCT>/<nn>.answer.json` that exists. An answer is the model's raw text; take the JSON object in it. It is either a rule in the reading form or `{"open": "why"}`.
- A returned rule must pass `check` against the protocol text; then mark `settled_by: "third"`. A missing answer, unparsable text, a failed check or `{"open"...}` gives `settled_by: "open"`: keep reading a's expression for the record, force the door to fog (store `"open_reason"`).
- Agreed items get `settled_by: "both"`.
- Write `data/rules/<NCT>.json`: rules ordered by page, then by position of the first quote in the text; ids `<NCT>-01`, `-02`, ...; `kind` (`who`/`stage`) set by the existing code, never by a model. Print counts both / third / open.

## Tests
Offline only, with small fixture readings and answers: agreed pair, disputed pair settled by a good answer, an answer that fails check becomes open, `{"open": ...}`, a rule found by one reader, ordering and ids, the seeded order is stable between runs. Keep every existing test passing.

## Commands
Each shell command you run is cut off after 60 seconds. The lead has built this copy in debug mode. Use debug mode and one crate at a time:
```
cargo fmt --all
cargo test -p shutout
cargo test -p shutout-engine
```
Then try it on real data (these files are in the copy): `cargo run -q -p shutout -- settle prepare NCT04184622` and paste its table in your report. The protocol pages for that trial are at `.cache/protocols/NCT04184622.pages.json`.

## Limits
No network calls. No new dependencies unless needed for seeded shuffling (prefer a tiny hash-based order). Do not edit `data/readings/**`, `data/people.json`, `web/**`. `unsafe` is forbidden.

## Report
Write `work/ds/P3_REPORT.md` (English, 200 words or fewer): files changed, test summary lines, the real-data table, anything unfinished. If blocked, write BLOCKED and the exact error.
