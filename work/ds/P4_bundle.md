# Task P4: `bundle` must not stop on unread trials, and must print the numbers

You are working in a full copy of a Rust workspace (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish the whole job and prove it with tests.

## Background
`shutout bundle` (crates/shutout/src/bundle.rs) builds `web/public/bundle.json` from `data/drugs.json` (21 drug uses, each with `trials`), `data/trials.json`, `data/facts.json`, `data/people.json` and the settled rules `data/rules/<NCT>.json` (41 files). Read SPEC.md sections "Rules and doors", "Counting" and "Web bundle" first.

Today it fails: `Error: NCT03574597: cannot load settled rules file`. Eight listed trials have no rules because their protocol text could not be read (their `pages` in data/trials.json is null): NCT03574597, NCT03954834, NCT03987919, NCT04039503, NCT03594110, NCT03541174, NCT03521934, NCT04535986.

## What to build
1. A listed trial with no `data/rules/<NCT>.json` is kept in the bundle with `"status": "unread"` and a reason ("no readable protocol text" unless data/trials.json has a `note`). It has no doors and no counts. A trial with rules gets `"status": "read"`.
2. Per drug use, the "everywhere" shares (SPEC: `shut_everywhere_who`, `shut_everywhere_any`) are computed over the read trials only, and the use records `trials_listed` and `trials_read`. A use with zero read trials has null shares.
3. Rules with `settled_by: "open"` are fog doors (never shut), as SPEC says.
4. Keep the SPEC rule: no share from fewer than 30 unweighted people (null plus the count).
5. After writing the bundle, print a plain table to stdout, one line per drug use: id, people in the label group (unweighted and weighted share of the survey), trials read/listed, shut_who, shut_any, shut_everywhere_who; then one line per read trial under it: name, NCT, doors (who/stage/fog counts), shut_who, shut_any. Shares as percentages with one decimal.
6. Never stop on one bad trial: report it in the table and go on. Stop only when an input file is missing or unparsable as a whole.

## Tests
Offline, with small fixtures: a use with one read and one unread trial, a use with only unread trials, an open rule counted as fog, the under-30 rule, and the table text for a tiny fixture. Keep every existing test passing.

## Commands
Each shell command you run is cut off after 60 seconds. The lead has built this copy in debug mode. Use debug mode and one crate at a time:
```
cargo fmt --all
cargo test -p shutout
cargo test -p shutout-engine
```
Then run it on the real data in this copy: `cargo run -q -p shutout -- bundle` and paste the table in your report.

## Limits
No network calls. No new dependencies. Do not edit `data/**` except the bundle output, and do not edit `web/src/**`. `unsafe` is forbidden.

## Report
Write `work/ds/P4_REPORT.md` (English, 250 words or fewer): files changed, test summary lines, the real-data table, anything unfinished. If blocked, write BLOCKED and the exact error.
