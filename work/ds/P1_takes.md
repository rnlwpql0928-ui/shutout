# Task P1: add `takes("name", ...)` to the Shut Out rule engine

You are working in a full copy of a Rust workspace (the current folder). You own this copy; edit any file in it. Another worker does the same task in a different copy, and the better result is kept, so finish the whole job and prove it with tests.

## Read first
- `SPEC.md`, section "Rule language": the paragraph that starts with `takes(` is the contract. Follow it exactly.
- `crates/engine/src/language.rs`, `language/parse.rs`, `language/population.rs`, `language/print.rs`, `model.rs`, `crowd.rs`: the rule language, its parser, evaluation over the survey crowd and for one visitor (`me`).
- `crates/shutout/src/survey.rs`, `survey/drugs.rs`, `survey/derive.rs`: how `data/people.json` is built from NHANES. `drugs.rs` already reads the prescription file (RXQ_RX) to make the `on_*` facts.
- `crates/shutout/src/reading.rs`: `check` (quotes must match the source text).
- `data/facts.json`: 91 facts, each with a `role` (`body`, `state`, `illness`, `drug`, `habit`).

## What to build
1. Parser and printer: `takes("a", "b", ...)` is an atom with one or more string names. Lower-case the names. Printing gives back the same text form.
2. People file: `survey` writes a top-level `drugs` array (distinct generic names in the survey, lower case, sorted) and, per person, a list of indexes into it, or null when the person gave no usable answer about medicines. Use the field name `takes` for the per-person column unless the existing column layout already has a clear place for it; keep the file loadable by the existing reader and by `engine-wasm`.
3. Matching: split each medicine on "; " and on spaces around salt words (hydrochloride, sodium, potassium, calcium, maleate, besylate, mesylate, succinate, tartrate, fumarate, citrate, acetate, sulfate, phosphate, bromide, chloride, hcl). A name matches when it equals one part (or the base name of a part with its salt removed). Add "carbonate" to the salt words. "metformin" matches "glipizide; metformin"; "lithium" matches "lithium carbonate" (salt removed); "metoprolol" matches "metoprolol succinate". A name never matches inside another word: "pril" matches nothing, "insulin" does not match "insulin glargine" unless written in full.
4. Crowd evaluation: true if any of the person's medicines matches any name, false if none does, unknown if the person's list is null. A name nobody takes is false for everyone with a known list.
5. Visitor (`me`): read `answers` first (the open question below is the key), then `facts.medicines` (a list of names, matched with the same rule). With neither, the value is unknown and the open question is exactly `Do you take any of these: a, b?` with the names in the order written.
6. `check`: every name inside `takes(...)` must appear in the rule's quote text, ignoring case. Otherwise `check` reports it like any other unquoted value.
7. Door kind: for the `stage`/`who` decision in SPEC "Two kinds of door", a `takes` atom counts as a fact with role `drug`.

## Tests you must add
- Parser round trip for `takes("metformin")`, `takes("insulin glargine", "insulin lispro")`, and `not takes("warfarin") and age >= 18`.
- Matching table: at least 10 pairs including the examples above, a salt case, and a no-substring case.
- Crowd: a fixture people file with 5 people (one with null medicines) and exact true/false/unknown results.
- Visitor: answered, from `facts.medicines`, and unknown with the exact question text.
- `check`: one passing and one failing rule.
- Keep every existing test passing.

## Commands (run them; paste the summary lines in your report)
Each shell command you run is cut off after 60 seconds. The lead has already built this copy in debug mode, so these finish in time. Use debug mode (no `--release`) and test one crate at a time:
```
cargo fmt --all
cargo test -p shutout-engine
cargo test -p shutout
cargo check -p shutout-engine-wasm
```
If a command is cut off, run it again: the build continues where it stopped. The lead runs clippy, release tests and the wasm build afterwards. Do not run `survey` on the real NHANES files (they are not in this copy); use fixtures.

## If you find earlier work here
An earlier attempt at this task ran out of time in this copy. Files such as `crates/engine/src/language/drugs.rs` or `takes.rs` and edits in `language.rs` or `model.rs` may already exist. Read them, keep what is right, fix what is wrong, and finish.

## Limits
- No network calls from code. No new dependencies unless a test cannot be written without one; say why if you add one.
- Do not edit `data/people.json`, `data/readings/**`, `data/rules/**`, `web/**`.
- `unsafe` is forbidden by the workspace lints.

## Report
Write `work/ds/P1_REPORT.md` (English, 200 words or fewer): files changed, the test summary lines, the clippy result, the wasm build result, and anything you could not finish. If a command fails and you cannot fix it, write BLOCKED and the exact error.
