# Task P2: derive four new survey facts

You are working in a full copy of a Rust workspace (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish the whole job and prove it with tests.

## Goal
`data/facts.json` now lists 91 facts. `survey` writes only 87 of them. Add the other four to the people file that `survey` writes, with the meaning given in each fact's `means` and `from` fields:

| fact | type | source |
|---|---|---|
| `glucose_mg_dl` | number, mg/dL | `P_BIOPRO.xpt` column `LBXSGL` |
| `alkaline_phosphatase_x_upper_limit` | number | `P_BIOPRO.xpt` column `LBXSAPSI` divided by 120 |
| `sodium_mmol_l` | number, mmol/L | `P_BIOPRO.xpt` column `LBXSNASI` |
| `breathing_stops_in_sleep_3_nights` | yes/no | `P_SLQ.xpt` column `SLQ040`: 2 and 3 true, 0 and 1 false, anything else (7, 9, missing) unknown |

## Second part: unknown medicine codes
`survey` now writes `drugs` (names) and per-person `takes` (indexes). The NHANES codes `55555` (unknown), `77777` (refused) and `99999` (don't know) currently land in `drugs` as if they were names (158 people have one, 110 have only codes). Fix it so they mean "one medicine whose name is unknown":
- Do not list the three codes as names. Represent "has at least one unnamed medicine" per person in a way the engine can read (for example one shared entry `?` in `drugs`, documented in SPEC.md under `takes`).
- `takes(...)` for such a person: true if any named medicine matches; otherwise unknown (not false).
- The `on_*` facts and `prescription_count` stay exactly as they are today.
- Tests: a person with only a code, a code plus a matching name (true), a code plus a non-matching name (unknown), and no code (false).

## Third part: quote check on whole words
In `crates/shutout/src/reading.rs`, the check that every `takes` name stands in the quotes uses substring matching after removing all spaces, so `takes("carbon")` passes on the quote "calcium carbonate". Make it require the name as whole words (letters not continuing on either side) after lower-casing and collapsing runs of spaces; keep a space-free fallback only when the name has no space-free match problem, i.e. accept `insulinglargine` in the quote for the name `insulin glargine` (PDF text can lose spaces) but never a match inside a longer word. Tests: carbon/carbonate fails, metformin in "metformin 500 mg" passes, "insulin glargine" against "insulinglargine" passes.

## Read first
- `crates/shutout/src/survey.rs` (file list near line 20, the `P_{file}.xpt` loader), `survey/derive.rs` (how each fact is computed, for example `alt_x_upper_limit`), `survey/xport.rs`.
- `data/facts.json` entries for the four facts.
- `work/sol-core/REPORT.md`: the expected size and weight totals of the current people file.

## Rules
- Missing or out-of-range source values give null (unknown), never 0.
- Add `SLQ` to the file list if it is not there. Older cycles (J, I, H, G, F) may lack a column: give null, do not fail.
- The order of facts in the people file must follow `data/facts.json`.
- Do not change how any of the existing 87 facts are computed.

## Tests you must add
- A unit test per fact on hand-made rows: a normal value, a missing value, and for SLQ040 every code 0, 1, 2, 3, 7, 9.
- A test that the list of facts the survey writes equals the names in `data/facts.json`, in order.
- Keep every existing test passing.

## Commands
Each shell command you run is cut off after 60 seconds. The lead has already built this copy in debug mode. Use debug mode and one crate at a time:
```
cargo fmt --all
cargo test -p shutout
cargo test -p shutout-engine
```
If a command is cut off, run it again. Do not run `survey` on the real NHANES files (they are not in this copy); the lead does that.

## Limits
No network calls. No new dependencies. Do not edit `data/people.json`, `data/readings/**`, `data/rules/**`, `web/**`. `unsafe` is forbidden.

## Report
Write `work/ds/P2_REPORT.md` (English, 200 words or fewer): files changed, test summary lines, anything unfinished. If blocked, write BLOCKED and the exact error.
