# Task P6: settle disputed rules as groups, not one rule at a time

You are working in a full copy of a Rust workspace (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish every part and prove it with tests.

## Why
`settle prepare` pairs the rules of two readings one to one (`matches` in `crates/shutout/src/reading.rs`). When the two readers split one numbered item differently, the leftover pieces are asked about one at a time, and the third reader never sees the rest of the item. Two real failures in this copy's data show it:

1. ENHANCE-1, `data/settle/NCT04535986/`. Item 3 says: males are eligible if they agree to contraception; females are eligible if not pregnant, not breastfeeding, and not of childbearing potential or using contraception. One reader wrote a male-only admit rule and a female-only admit rule; the other wrote one combined rule. The female piece was paired with the combined rule (question 02, answered correctly with the combined rule). The male piece was asked alone (question 01, prompt says "the other reader found no such rule", which is false) and was kept as its own admit rule `male and promise(...)`. That one door sends home every woman.
2. SELECT, `data/settle/NCT03574597/`. Inclusion item 4 is "prior heart attack, or prior stroke, or symptomatic artery disease of the legs". One reader wrote one rule with all three; the other wrote three rules. Question 01 paired the full rule with the leg-artery piece; the prompt's last line ("give the right rule for READING 1's words") led the third reader to keep only the leg piece. Questions 02 and 03 asked the heart-attack piece and the stroke piece alone: the first became an admit rule (`heart_attack_ever` required), the second was flipped into a refuse rule (`stroke_ever` sends home).

Read those `plan.json`, `NN.prompt.txt` and `NN.answer.json` files before you start.

## What to build

### 1. Groups in `prepare_at` (`crates/shutout/src/settle.rs`)
- Keep `matches(a, b)` and the agreement number exactly as they are. The `agreement` printed for a trial must not change.
- Build groups: the nodes are every rule of reading a and every rule of reading b; an edge joins a[i] and b[j] when some quote of one and some quote of the other overlap by at least 12 bytes under the same rule `matches` uses (compact text, pages at most 1 apart, `overlap`). Groups are the connected components. A rule with no edge is a group of one.
- A group of exactly one a-rule and one b-rule that form a pair in `matches` and agree by today's test stays an agreed item, unchanged.
- Every other group becomes one disputed item with one prompt. It holds all of its a-rules and all of its b-rules.
- Cap: a group with more than 10 rules is too big for one question. For such a group fall back to today's questions (one per `matches` pair, one per unmatched rule) and print one warning line naming the trial and the group size.
- Order: disputed items are numbered by the smallest `position` of their rules, as today.

### 2. Plan format
`DisputedItem` holds lists: `a_index: Vec<usize>`, `b_index: Vec<usize>`, `a: Vec<Value>`, `b: Vec<Value>`. If `apply` meets a `plan.json` it cannot read, it stops with a message saying the plan is from an older settle and to run `settle prepare` again.

### 3. Old answers never meet new questions
Before writing new prompts, `prepare` moves every `NN.answer.json` in `data/settle/<NCT>/` into `data/settle/<NCT>/old/` (create it; a file of the same name there is replaced). Nothing is deleted.

### 4. The prompt (`data/prompts/settle.md`)
Rewrite the template:
- `{reading_a}` and `{reading_b}` become numbered lists of that reader's rules in the group (pretty JSON as today). An empty side reads: "This reader wrote no rule that overlaps these words." The seeded swap of which reader comes first stays.
- Add to "Check in this order": "6. One numbered item whose parts are alternatives (or, either, at least one of, a/b/c) is one rule with `or` inside it. Never make one alternative its own admit rule, and never turn an alternative of an admit item into a refuse rule."
- Remove the sentence "If the two readers read different rules that are both in the words, ... give the right rule for READING 1's words."
- The answer asks for the complete list of rules these words make: `{"why": "one short sentence", "rules": [ {rule}, ... ]}`. An empty list means the words make no entry rule. `{"open": "why"}` stays.
Keep the rest of the template (facts, the logic list, the check list, the words with pages).

### 5. `apply_at`
- Read `rules` (a list). Also accept the old form `{"rule": {...}}` as a list of one.
- Each answer rule is checked with `findings` as today. A passing rule becomes a door settled by `third`. A failing rule becomes an `open` door (fog) whose record is that rule if its expression parses, otherwise a parseable rule from the group's readings, with the failure as the reason.
- An empty list: no door from that group. Count it in a new `Counts.dropped`, print it in the `settle apply` summary.
- An open, missing or unreadable answer: every parseable rule of the group's reading a becomes an open door (fog); if reading a has none in the group, use reading b's.
- Numbering, sorting, `kind`, and the rules file format stay as they are.

### 6. Tests (in `settle.rs`)
Update the existing tests this change breaks without losing what each one checks. Add:
- ENHANCE-1 shape: reading a has a male-only admit rule quoting sentence M and a female-only admit rule quoting sentences F1 and F2; reading b has one combined admit rule quoting M, F1 and F2. `prepare` makes exactly one disputed item holding all three rules, and no item about one rule alone. `apply` with the answer `{"rules": [combined]}` writes one admit rule for these words and no rule whose expression is a `male and ...` conjunction.
- SELECT shape: reading a has one rule quoting q1, q2, q3; reading b has three rules quoting q1, q2, q3 each. One disputed item with four rules.
- An agreeing pair with nothing else overlapping stays agreed and gets no prompt.
- An answer with two rules where one fails check gives one `third` door and one `open` door.
- The old `{"rule": ...}` answer form is accepted.
- `{"rules": []}` gives no door and counts one dropped.
- `prepare` moves an existing answer file into `old/`.
- A group of 11 or more rules falls back to per-pair questions.

### 7. Unreadable symbols in the source text (`crates/shutout/src/reading.rs`, quote check in `findings`)
Some PDFs put a symbol-font sign into the text as a C1 control character. In ENHANCE-2 (`.cache/protocols/NCT04542057.pages.json`, page 53) the sign "≥" is stored as U+0095 and "≤" as U+0094: `smoking \u009510 pack years`. No reader can copy that letter for letter: one wrote `•10`, another dropped it, and both quotes failed the check, so the rule became fog. Change the check:
- First try the exact check as today.
- Only if it fails: strip every character U+0080..=U+009F from the page text, and strip every character of the set `• ≥ ≤ · ◦ ▪ ‣ ⁃` from both the page text and the quote, then check again (same page or next page, compact text as today).
- A quote found only by this second try passes, and adds a warning "quote N matched after removing unreadable symbols" to `warnings` (not `failures`).
- Tests: the ENHANCE-2 line above matches a quote with `•10`, with `≥10`, and with the sign left out; a quote whose letters or digits differ still fails; a page without C1 characters behaves exactly as before.

### 8. Real data, no model calls
In this copy run:
```
cargo run -q -p shutout -- settle prepare NCT04535986
cargo run -q -p shutout -- settle prepare NCT03574597
```
For each, record the number of disputed items before (from `git show HEAD:data/settle/<NCT>/plan.json`) and after, the agreement line (it must match the old `plan.json` `agreement`), and the group that holds ENHANCE-1's item 3 and SELECT's item 4 (which rules, from which reader). Do not call any model and do not write answer files.

## Commands
Each shell command you run is cut off after 60 seconds. The lead has built this copy in debug mode. Use debug mode and one crate at a time:
```
cargo fmt --all
cargo test -p shutout
cargo clippy -p shutout -- -D warnings
cargo test -p shutout-engine
```

## Limits
No network calls. No new dependencies. Rust only; `unsafe` is forbidden. Do not edit `data/**` except `data/prompts/settle.md` and what the two commands above write under `data/settle/`. Do not edit `web/**`, `eval/**`, or `crates/engine/**`.

## Report
Write `work/ds/P6_REPORT.md` (English, 250 words or fewer): files changed, the test summary lines, clippy result, the real-data numbers from part 8, anything unfinished.
