# Task P5: small hardening fixes found in review

You are working in a full copy of a Rust workspace (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish every part and prove it with tests.

## 1. Test fixtures must not share folders
`crates/shutout/src/settle.rs` test `fixture(name, ...)` uses `std::env::temp_dir().join(format!("shutout-settle-{name}"))`. Two copies of this repository tested at the same time write into the same folders and fail. Give every fixture its own folder (for example include the process id and a counter, or a fresh unique subfolder), and remove it at the end of the test when it passed. Check the other test modules (`bundle.rs` tests, engine tests) for the same pattern and fix them too.

## 2. `bundle` must check a rules file before calling it read
In `crates/shutout/src/bundle.rs`, `read_trial` accepts a rules file whose rules have a `side` other than `admit`/`refuse`, a `settled_by` other than `both`/`third`/`open`, or a `target_facts` name not in `data/facts.json`. The engine then rejects the whole bundle later and nothing is written. Validate these in `read_trial`; a trial that fails becomes `"status": "unread"` with the reason, and the run goes on.
- A missing `data/trials.json` must stop the run with a clear error (it is a whole input), not silently turn every trial unread.
- A drug use that lists the same trial twice: keep one, print a warning, go on.

## 3. Numbers in the printed table line up on the right
In the stdout table of `bundle`, numeric columns (people, weighted people, shares, read/listed) are right-aligned; text columns stay left-aligned. Update the table test.

## Tests
One test per fix: two fixtures created at once do not collide; bad side / settled_by / target fact each make a trial unread with a reason; a missing trials.json stops; a duplicate trial warns and is counted once; table alignment. Keep every existing test passing.

## Commands
Each shell command you run is cut off after 60 seconds. The lead has built this copy in debug mode. Use debug mode and one crate at a time:
```
cargo fmt --all
cargo test -p shutout
cargo test -p shutout-engine
```
Then run `cargo run -q -p shutout -- bundle` on the real data in this copy; the numbers must not change from `work/numbers-v2.txt` (only the alignment).

## Limits
No network calls. No new dependencies. Do not edit `data/**` except the bundle output, and do not edit `web/src/**`. `unsafe` is forbidden.

## Report
Write `work/ds/P5_REPORT.md` (English, 200 words or fewer): files changed, test summary lines, whether the real numbers match numbers-v2, anything unfinished.
