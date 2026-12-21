# Task W1: Generalize Shut Out web app to all drugs/trials + WASM engine + Atlas, Reopen-a-door & Proof views

You are working in a full copy of `shutout/web/` (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish every part cleanly and prove it with `npm run check` and `npm run build`.

## Design philosophy (KEEP THIS 100%)
Preserve the existing dark paper-and-ink editorial aesthetic (`#0b121b` ground, `#f6f6f1` ivory ink, `#ff846e` coral accent for "You", Georgia/Times serif headlines, WebGL2 walking ink crowd + paper-wall doors + aerial overview). Do NOT turn this into a generic SaaS dashboard or neon card grid. Every new view (`Atlas`, `Reopen a door`, `Proof`) must feel like chapters of the exact same restrained print-editorial publication.

## 1. Real Rust WASM engine + `takes(...)` parity (`src/engine.ts`, `src/expression.ts`)
- `src/wasm/` already contains `shutout_engine_wasm.js`, `shutout_engine_wasm.d.ts`, and `shutout_engine_wasm_bg.wasm`.
- Add `export async function createEngine(bundleJson: string, peopleJson: string): Promise<{ engine: TrialEngine; backend: 'wasm' | 'ts' }>` in `src/engine.ts`:
  - Dynamically initialize WASM via `import init, { Engine as WasmEngine } from './wasm/shutout_engine_wasm.js'` and `import wasmUrl from './wasm/shutout_engine_wasm_bg.wasm?url'` (`await init(wasmUrl)`).
  - Wrap `WasmEngine` to implement `TrialEngine` (parsing JSON string outputs from `group`, `crowd`, `everywhere`, `me`, `limits`, `what_if`).
  - If WASM initialization fails for any reason, log a warning and fall back automatically to the TypeScript `Engine` class.
- Also fix `takes(...)` in `src/expression.ts` and `src/engine.ts` so the TypeScript fallback matches `SPEC.md`:
  - `People` may carry `drugs?: string[]` and `takes?: (number[] | null)[]`.
  - Match each drug name against a person's drugs (split on `"; "` and spaces around salt words: hydrochloride, sodium, potassium, calcium, maleate, besylate, mesylate, succinate, tartrate, fumarate, citrate, acetate, sulfate, phosphate, bromide, chloride, hcl, carbonate). `?` means an unnamed medicine (if no named medicine matches and `?` is present, return `null`/unknown; otherwise `0`).
  - For visitor `me(...)`, check `answers` first, then `facts.medicines` (string array if present), else unknown and include `"Do you take any of these: <names>?"` in `asks`.
- Update `Bundle`, `Use`, `Trial` types in `src/engine.ts` to match real `public/bundle.json`:
  - `Use` has `id`, `brand`, `generic`, `use`, `label_date?`, `for_expr`, `for_quotes`, `target_facts`, `trials`, `left_out?`, `counts?`.
  - `Trial` has `name`, `title?`, `people_in_trial?`, `source?`, `source_url?`, `status?: 'read' | 'unread'`, `reason?`, `rules?: Rule[]`, `readers?: string[]`.
  - Skip `unread` or empty-rules trials safely in `Engine` constructor and `everywhere`.

## 2. Remove all SURMOUNT-1 / Zepbound hardcoding (`src/story.ts`, `src/words.ts`, `src/paper.ts`, `src/film.ts`, `src/visitor.ts`, `src/main.ts`, `index.html`)
- Remove hardcoded `NCT='NCT04184622'`, `USE='zepbound-weight'`, `"Zepbound"`, `"SURMOUNT-1"`, `"Zepbound / Prescribing information"`, and the `-01`/`-06` `lineOf` hacks.
- Support `?use=<use_id>&trial=<nct>&view=<walk|list|atlas|whatif|proof>` URL parameters (defaulting to `zepbound-weight` / `NCT04184622` if omitted or invalid, or the first read trial of that use if `trial` is omitted). Update the URL query with `history.replaceState` when the user switches drug/trial/view (except in `film=1`).
- Make `clock(rules, crowd)` dynamic: base beat `1.25s`, stage rules `1.0s`, top stopping `who` doors (up to 6 doors with highest `n_first > 0`) `4.8s` (and the #1 stopping door `7.2s`), first fog-only `who` door `3.8s`, opening `8s`, above `10s`, ending `13s`.
- Make `filmMarks(timeline, rules, crowd)` dynamic so `opening`, `first_shut` (first door with `n_first > 0`), `fog` (first door with `n_fog === crowd.n`), `biggest` (door with highest `n_first`), `above`, `ending` work on ANY trial. Keep `window.shutoutFilm` (`ready`, `duration`, `marks`, `seek`, `play`) working identically in `?film=1`!
- Fix the `paper.ts` header:
  - Opening page header: `${use.brand}   /   Prescribing information`, folio: `${use.use}`.
  - Door page header: `${rule.side === 'admit' ? 'Entry requirement' : 'Exclusion rule'}${rule.item ? '     ' + rule.item : ''}` (never falsely say `"Exclusion criteria 4b"` for an inclusion item).
  - Door page folio: `${trial.name}      /      ${rule.quotes[0]?.page ?? '—'}`.
  - Safely handle any rule with empty `quotes` (`rule.quotes[0]?.text ?? rule.label`, `rule.quotes[0]?.page ?? 0`).
- Fix `words.ts`, `main.ts`, `visitor.ts` to take the active `use` and `trial` dynamically!
- When the user switches drug/trial: recompute `crowd`, `timeline`, reset `pages` cache, rebuild the WebGL2 ink crowd (`renderer.dispose()` / rebuild `createInk` cleanly so no GPU memory leak), and re-render the active view smoothly!
- In `visitor.ts`, add an optional text input for current prescription medicines (comma-separated generic names, e.g. `metformin, lisinopril`) stored in `facts.medicines` (as string array) while keeping all existing fields working, and re-bind cleanly when the active trial changes without duplicating form event listeners!

## 3. Add the 3 missing views from DESIGN.md (`Atlas`, `Reopen a door`, `Proof`)
Update `#mast` navigation in `index.html` and `src/main.ts`:
- Brand button `#home` (`Shut Out`) + compact `<select id="drug-select">` (all drug uses) + `<select id="trial-select">` (trials of that use, marking unread trials disabled/labeled) so visitors can switch medicines in 1 click from any view.
- View navigation buttons: `Walk`, `All doors`, `Atlas`, `Reopen a door`, `Proof`, plus `#profile` (`Add yourself`). Keep active tab clearly marked (`aria-current="page"`).
- In `?film=1` mode, keep `#mast`, `#transport`, and non-walk views hidden just as before!

### View A: `#atlas` — The Atlas (create `src/atlas.ts`)
- Shows ALL drug uses from `bundle.uses`, sorted by `shut_everywhere_who` descending (unread-only uses at the bottom).
- Summary banner: total drugs/uses, total read pivotal trials, total settled rules, NHANES 2017–March 2020 cohort (`8,965` adults representing `247,835,717` US adults).
- Subgroup split buttons: `Overall`, `By age`, `By kidney (eGFR)`, `By conditions` — clicking calls `engine.everywhere(use.id, split)` live and renders the subgroup breakdown bars/table for each drug use!
- Each drug use row shows: Brand (`generic`), Use, Label group (`weighted people` & `% of US adults`), `At least X% shut out of every pivotal trial` (`shut_everywhere_who`, horizontal bar in muted coral/ivory), and clickable trial chips (`SURMOUNT-1 · 27%`, etc.) that jump straight to `Walk` for that drug + trial, plus a `Reopen a door →` button for that drug!
- Include the safety notice from `SPEC.md`.

### View B: `#whatif` — Reopen a Door (create `src/whatif.ts`)
- Interactive what-if policy/trial-design lab for the active drug use & trial.
- Calls `engine.limits(nct)` to discover every numeric threshold in the trial's rules.
- Groups limits by rule, sorted by baseline `crowd.doors[i].n_shut` descending (putting the doors that actually shut people out at the top!).
- Each adjustable limit shows: Door number, label, rule kind (`who`/`stage`), exact quote + page link, baseline shut count, current threshold (`fact op value unit`), a smooth `<input type="range">` + `<input type="number">` with sensible min/max/step derived from the fact (e.g., `age`: 18–90 step 1; `egfr`: 10–90 step 5; `bmi`: 18–55 step 1; `a1c`: 5–14 step 0.5; `systolic_bp`: 90–220 step 5; `diastolic_bp`: 50–130 step 5; `potassium`: 3.0–6.5 step 0.1; fallback: `[0, max(value*2, 100)]`).
- Moving any slider calls `engine.what_if(use.id, nct, JSON.stringify(changes))` live (<16ms!) and updates:
  - Headline comparison: Baseline `shut_who` % vs Reopened `shut_who` % (`-X.X pts`)
  - **People let back in**: `+N,NNN,NNN Americans` (weighted delta) and `+N survey participants`
  - Changed doors summary + "Reset all thresholds" button.
- Include the safety notice.

### View C: `#proof` — Proof & Method (create `src/proof.ts`)
- Plain-English explanation of the architecture:
  1. Two independent AI readers translate each protocol PDF into typed logic with exact letter-for-letter quotes.
  2. Differential testing runs both readings on all 8,965 NHANES adults; any rule where verdicts differ for even one person goes to a third independent reader, and unsettled rules stay fog (`cannot be told`).
  3. Three-valued Kleene logic run strictly by Rust/WASM code — AI never computes a percentage.
- Fetches `./proof.json` optionally (if present, renders Test 1 sealed published NHANES comparison table, Test 2 blind hand audit accuracy, Test 3 quote match rate, Test 4 median two-reader agreement). If `./proof.json` is absent (404), gracefully renders live statistics computed directly from `bundle.json` (uses, read trials, total rules, `both`/`third`/`open` breakdown, engine backend `Rust WASM` vs `TS`, and `PREREG` test descriptions).
- Clear "What Shut Out cannot know" section and the required safety disclaimer.

## 4. Cleanup & Polish (`src/style.css`, `src/ink.ts`)
- Add clean, responsive dark paper-and-ink styles for `#atlas`, `#whatif`, `#proof`, and the masthead drug/trial pickers, matching existing typography, contrast, focus rings, and narrow-viewport rules.
- Add a `dispose()` method on `createInk`'s return object (deleting GL buffer, texture, program) so switching trials never leaks WebGL resources.

## Verification commands (run before finishing)
Each shell command has a 60s limit. Do NOT run `npm install`. Run:
```
npm run check
npm run build
```
Both MUST exit 0 with zero TypeScript errors and zero Vite build errors.
Also verify with a quick node script (no browser needed) that `Engine` in `src/engine.ts` loads `public/bundle.json` and `public/people.json`, runs `crowd`, `everywhere` (with splits `age`, `kidney`, `conditions`), `limits`, `what_if`, and `me` (with `medicines: ["metformin"]`) cleanly across multiple uses without throwing!

## Limits
- No network calls. Do not install npm packages. Do not edit `node_modules/**` or `public/**`.
- Keep all copy in plain English a 14-year-old can read, and keep the safety notice on results.

## Report
Write `W1_REPORT.md` in the current folder (English, <= 250 words): files changed/added, `npm run check` and `npm run build` results, node engine smoke-test output, anything unfinished.
