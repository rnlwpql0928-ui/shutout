# Shut Out: contract between the parts

A drug label says who a drug is for. The trials behind it say who was let in. Shut Out turns every entry rule of those trials into a door, with the trial's own sentence on it, and walks real survey people, and you, through the doors.

Everything below is fixed. If something cannot be built as written, stop and report it; do not change the meaning.

## Layout
```
shutout/
  Cargo.toml            workspace
  crates/engine/        rule language, three-valued logic, counting. No I/O. Builds natively and for wasm32
  crates/engine-wasm/   thin wasm-bindgen wrapper around engine
  crates/shutout/       command line: survey, text, read, check, compare, bundle, score, serve
  data/facts.json       the only list of facts about a person (hand-written)
  data/drugs.json       drug uses, label quotes, trials (hand-written)
  data/rules/<NCT>.json settled rules of one trial
  data/readings/<NCT>.<reader>.json   raw readings, kept as they came
  data/people.json      survey people: the facts a rule can use, and apart from them race and the sampling design; no survey ID
  web/                  the site. Static. Loads web/public/bundle.json and people.json
  eval/                 tests and their fixed rules
  .cache/               downloads. Never committed. Protocol PDFs stay here
```

## Rule language
One expression in text form:
```
expr   := or ;  or := and ("or" and)* ;  and := not ("and" not)* ;  not := "not" not | cmp
cmp    := sum (("<"|"<="|">"|">="|"==") sum)*        chained: 7 <= a1c <= 10
sum    := atom ;  atom := number | true | false | fact | "(" expr ")" | count(expr, ...) | takes("name", ...) | ask("...") | promise("...") | judge("...") | vague("...")
```
Values: yes/no, numbers, unknown. Three-valued (Kleene) logic. `count` gives a range [surely true, possibly true]; a comparison on a range is known only if every value in it agrees.

`takes("metformin", "glipizide")`: true when any of the person's prescription medicines has one of these generic names (lower case). A name matches a medicine when it is one of its parts, split on "; " and on spaces around salt words, so "metformin" matches "glipizide; metformin" and "lithium" never matches inside another word. Unknown when the person gave no usable answer about medicines; otherwise a name nobody in the survey takes is false. People files carry `drugs` (the distinct generic names in the survey, lower case) and, per person, the indexes of the ones taken, or null. `drugs` may hold one extra entry, `?`, which stands for a medicine whose name the survey does not have (the NHANES codes 55555, 77777 and 99999 mean unknown, refused and don't know; they are never listed as names). A person who takes `?` has at least one medicine we cannot name, so `takes` is true when a named medicine matches and unknown otherwise, never false. `?` never matches a name. For a visitor, `takes` reads `answers` first, then `facts.medicines` (a list of names); with neither it is unknown and the open question is "Do you take any of these: ...?". `check` requires every name to stand in the rule's quotes as whole words, ignoring case and runs of spaces (a name of two or more words may also stand with its spaces lost, as PDF text often has it), never inside a longer word. A door that uses `takes` counts its facts as role `drug`.

| Gap | Meaning | In the crowd | For a visitor |
|---|---|---|---|
| ask("Have you ever had pancreatitis?") | a medical fact the survey does not hold. A yes/no question to the person; yes = true | unknown | unknown until answered |
| promise("use birth control during the trial") | something a willing person can agree to | true | true, shown as "you would have to agree to" |
| judge("the investigator thinks you are unsuitable") | one person's opinion | unknown | unknown |
| vague("high cardiovascular risk") | words the document never defines | unknown | unknown |

## Rules and doors
```json
{"id": "NCT04184622-x07", "side": "refuse", "expr": "egfr < 30", "label": "Kidneys too weak",
 "quotes": [{"text": "exact words", "page": 41}], "topic": "kidney", "kind": "who", "settled_by": "both"}
```
- `side`: `admit` (must be true to enter) or `refuse` (true means sent home).
- Door verdict: admit: true=open, false=shut. refuse: true=shut, false=open. Unknown=fog.
- `topic`: age, pregnancy, kidney, liver, heart, stroke, blood_pressure, diabetes, weight, mind, cancer, blood, infection, gut, lungs, other_illness, other_drugs, habits, agreement, opinion, undefined, paperwork.
- `settled_by`: `both` (two readers give every survey person the same verdict), `third` (a third reading decided), `page` (put right against the page after the readings were settled; `data/corrections.json` holds the old and the new expression and the reason, and the rule carries them as `corrected`), `open` (not settled; the door is forced to fog).

### Two kinds of door, set by code, never by a model
- `stage`: the rule is about how far along the illness itself is. True when the expression uses any fact in the drug use's `target_facts` list, or when it is an `admit` rule that demands an illness, a lab problem or a drug (it uses a fact whose `role` in facts.json is `illness` or `drug` outside a `not`).
- `who`: everything else: age, sex, pregnancy, kidneys, liver, other illnesses, other drugs, habits.
The headline counts only `who` doors. `stage` doors are shown, in a quieter way, and counted apart.

## Counting
Every survey person has a weight. For one trial and one group of people:
- `shut_who`: weighted share with at least one `who` door shut. `shut_any`: with any door shut. Both are floors ("at least").
- per door: share shut alone and share shut in walking order, plus unweighted counts.
- For a drug use: `shut_everywhere_who`: share for whom every listed trial has at least one `who` door shut. `shut_everywhere_any` likewise.
- Print no share based on fewer than 30 unweighted people; return null and the count.
- Group = the drug use's `for_expr` (label logic in the same language, unknown counts as not in the group).

## data/drugs.json
```json
{"uses": [{"id": "zepbound-weight", "brand": "Zepbound", "generic": "tirzepatide", "use": "weight loss", "label_set_id": "...", "label_date": "20261209",
  "for_expr": "age >= 18 and (bmi >= 30 or (bmi >= 27 and (hypertension or high_cholesterol or diabetes)))",
  "for_quotes": ["exact label words"], "target_facts": ["bmi"], "trials": ["NCT04184622", "..."],
  "left_out": [{"nct": "NCT...", "why": "children only"}]}]}
```

## Web bundle (web/public/bundle.json)
```json
{"made": "ISO time", "facts": [...facts.json...], "uses": [...drugs.json uses plus "counts"...],
 "trials": {"NCT04184622": {"name": "SURMOUNT-1", "title": "...", "people_in_trial": 2539, "source": "protocol", "source_url": "https://...", "rules": [...], "readers": ["gemini-4-neon", "deepseek-1214"]}}}
```
`gaps.json` holds the comparison of groups (`shutout gaps`): for each use, the share of each group shut out of every main trial, the gap with its 95% range, and the rule that parts the two groups the most. It is read only when a visitor asks for it.

`people.json` also carries `about`: race and ethnicity (`RIDRETH3`), stratum and sampling unit. No rule can name them. It is column-wise to stay small: `{"n": 8965, "weight": [...], "facts": {"age": [...], "bmi": [...], "pregnant": [0,1,null,...]}}`. Weights are whole people. Numbers carry at most 3 significant decimals.

## Engine in the page (wasm-bindgen, JSON in and out)
- `new Engine(bundle_json, people_json)`
- `group(use_id) -> {n, people}`; `crowd(use_id, nct) -> {n, people, shut_who, shut_any, doors: [{rule_id, shut_alone, shut_in_order, fog_alone, n_shut}], first_shut: [door index or -1 per group member], members: [person index]}`
- `everywhere(use_id, split) -> {...}` where split is null or one of "age", "kidney", "conditions" and gives the same share per band
- `me(nct, facts_json, answers_json) -> [{rule_id, verdict: "open"|"shut"|"fog", asks: ["question still open"], promises: [...]}]`
- `limits(nct) -> [{rule_id, slot, fact, op, value}]` every number compared with a fact; `what_if(use_id, nct, changes_json) -> same shape as crowd`, changes = [{rule_id, slot, value}]
All calls on 9,000 people and 40 rules finish in under 16 ms in a normal laptop browser.

## Words for people
Plain English a 14-year-old can read. Never say a drug is unsafe for the visitor. Every result says: being shut out of a trial does not mean the drug is wrong for you; later studies may cover people like you; do not stop a medicine; ask your doctor or pharmacist.
What a visitor types never leaves the browser.
