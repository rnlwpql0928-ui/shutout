# Task W2: Generalize Shut Out UI to all drugs/trials + Atlas, Reopen-a-door & Proof views

You are working in a copy of `shutout/web/` (the current folder). You own this copy. Another worker does the same task in a different copy, and the better result is kept, so finish every part cleanly and prove it with `npm run check` and `npm run build`.

## Already done — DO NOT rewrite these
`src/engine.ts`, `src/expression.ts`, and `src/wasm/*` are ALREADY finished and verified against the Rust WASM binary (0 diffs across all 21 uses and 43 read trials). Do NOT probe WASM or rewrite `src/engine.ts` or `src/expression.ts`! Just read their exported types/functions and use them:
- `createEngine(bundleJson, peopleJson)` returns `Promise<{ engine: TrialEngine; backend: 'wasm' | 'ts' }>`
- `readable(trial)` type guard for trials with `status !== 'unread'` and `rules.length > 0`
- Types: `Bundle`, `Use`, `Trial`, `Rule`, `Crowd`, `Everywhere`, `Band`, `Split`, `Personal`, `TrialEngine`, `Backend`, `People`

## Design philosophy (KEEP THIS 100%)
Preserve the existing dark paper-and-ink editorial aesthetic (`#0b121b` ground, `#f6f6f1` ivory ink, `#ff846e` coral accent for "You", Georgia/Times serif headlines, WebGL2 walking ink crowd + paper-wall doors + aerial overview). Do NOT turn this into a generic SaaS dashboard or neon card grid. Every new view (`Atlas`, `Reopen a door`, `Proof`) must feel like chapters of the exact same restrained print-editorial publication.

## 1. Remove all SURMOUNT-1 / Zepbound hardcoding (`src/story.ts`, `src/words.ts`, `src/paper.ts`, `src/film.ts`, `src/visitor.ts`, `src/ink.ts`, `src/main.ts`, `index.html`)
- Remove hardcoded `NCT='NCT04184622'`, `USE='zepbound-weight'`, `"Zepbound"`, `"SURMOUNT-1"`, `"Zepbound / Prescribing information"`, and the `-01`/`-06` `lineOf` hacks.
- Support `?use=<use_id>&trial=<nct>&view=<walk|list|atlas|whatif|proof>` URL parameters (defaulting to `zepbound-weight` / `NCT04184622` if omitted or invalid, or the first `readable()` trial of that use if `trial` is omitted/unread). Update URL query with `history.replaceState` when switching drug/trial/view (except in `film=1`).
- Make `clock(rules, crowd)` dynamic: opening `8s`, base beat `1.25s`, stage rules `1.0s`, up to 6 `who` doors with highest `n_first > 0` get `4.8s` (the #1 stopping door gets `7.2s`), first fog-only `who` door gets `3.8s`, above `10s`, ending `13s`.
- Make `filmMarks(timeline, rules, crowd)` dynamic: `opening` (step 0), `first_shut` (first door with `n_first > 0`, fallback 1), `fog` (first door with `n_fog === crowd.n`, fallback 1), `biggest` (door with max `n_first`, fallback 1), `above` (`last - 1`), `ending` (`last`). Keep `window.shutoutFilm` (`ready`, `duration`, `marks`, `seek`, `play`) working identically in `?film=1`!
- Fix `paper.ts`:
  - `page(use, trial, rules, label, index, light, measure)`:
    - Opening page header: `${use.brand}   /   Prescribing information`, folio: `${use.use}`.
    - Door page header: `${rule.side === 'admit' ? 'Entry requirement' : 'Exclusion rule'}${rule.item ? '     ' + rule.item : ''}` (never falsely say `"Exclusion criteria 4b"` on an inclusion item).
    - Door page folio: `${trial.name}      /      ${rule.quotes[0]?.page ?? '—'}`.
  - Safely guard empty `rule.quotes` (`rule.quotes[0]?.text ?? rule.label`, `rule.quotes[0]?.page ?? 0`) in `lineOf`, `page`, `aerial`, and `words.ts`.
  - Safely handle `stations(crowd)` when `occupied.length === 0` (no door stopped anyone — distribute stations evenly `i / Math.max(1, doors.length)` without dividing by 0!).
- Fix `words.ts`: pass active `use` and `trial` (no hardcoded `"Zepbound"` / `"SURMOUNT-1"` / `"weight loss"`).
- Add `dispose()` to `createInk` in `src/ink.ts` (delete GL buffer, texture, program) so switching trials cleanly frees GPU resources and rebuilds the crowd.
- Update `visitor.ts`:
  - Accept dynamic trial switching (`setTrial(nct, trial, crowd)`) without duplicating form event listeners!
  - Add an optional comma-separated text input for prescription medicines (`medicines`, e.g. `metformin, lisinopril`) passed as `facts.medicines` (string array, or omitted if blank) into `engine.me(...)` so `takes(...)` doors evaluate for the visitor!

## 2. Add the 3 views from DESIGN.md + drug/trial pickers (`index.html`, `src/atlas.ts`, `src/whatif.ts`, `src/proof.ts`, `src/main.ts`, `src/style.css`)
Update `#mast` in `index.html`:
- Brand button `#home` (`Shut Out`) + compact `<select id="drug-select" aria-label="Choose medicine and use">` + `<select id="trial-select" aria-label="Choose trial">`.
- View buttons in `<nav>`: `Walk` (`data-view="walk"`), `All doors` (`data-view="list"`), `Atlas` (`data-view="atlas"`), `Reopen a door` (`data-view="whatif"`), `Proof` (`data-view="proof"`), plus `#profile` (`Add yourself`). Mark the active view button with `aria-current="page"`.
- In `?film=1` mode, keep `#mast`, `#transport`, and non-walk views hidden just as before!
- In `main.ts`, boot using `await createEngine(raw, rows)` (so Rust WASM runs in the browser!).

### View A: `src/atlas.ts` (`#atlas`)
- Ranks ALL drug uses in `bundle.uses` by `shut_everywhere_who` descending (unread-only uses last).
- Header summary: count of drug uses, count of read pivotal trials, total settled rules, NHANES 2017–March 2020 cohort (`8,965` adults representing `247,835,717` US adults).
- Interactive subgroup split selector: `Overall` (`null`), `By age` (`age`), `By kidney (eGFR)` (`kidney`), `By conditions` (`conditions`). Calls `engine.everywhere(use.id, split)` live and renders the subgroup breakdown bars/rows under each drug use!
- Each drug use shows: Brand & generic, Use, Label group (weighted Americans & % of US adults), `At least X% shut out of every pivotal trial` (`shut_everywhere_who`, clean editorial horizontal bar), clickable trial chips (`SURMOUNT-1 · 27%`) that jump straight to `Walk` for that drug + trial, and a `Reopen a door →` button for that drug!
- Include the safety notice (`safety` from `story.ts`).

### View B: `src/whatif.ts` (`#whatif`)
- Interactive what-if threshold lab for the active drug use & trial.
- Calls `engine.limits(nct)` and groups limits by rule, sorted by baseline `crowd.doors[i].n_shut` descending (doors that actually shut people out at the top!).
- Each limit row shows: Door number, label, kind (`Who you are` / `Stage of illness`), quote + protocol page link, baseline shut count, and a synced `<input type="range">` + `<input type="number">` with clean min/max/step per fact (`age`: 18–90 step 1, `egfr`: 10–90 step 5, `bmi`: 18–55 step 1, `a1c`: 5–14 step 0.5, `systolic_bp`: 90–220 step 5, `diastolic_bp`: 50–130 step 5, `potassium`: 3.0–6.5 step 0.1, `ldl`: 40–220 step 5, `triglycerides`: 50–600 step 10, `hemoglobin`: 7–18 step 0.5, `platelets`: 50–400 step 10, `depression_score`: 0–27 step 1, fallback `[0, Math.max(value*2, 100)]`).
- Moving any slider calls `engine.what_if(use.id, nct, JSON.stringify(changes))` live and updates:
  - Baseline vs. Reopened `shut_who` % and `shut_any` % (with delta in percentage points)
  - **People let back in**: `+N,NNN,NNN Americans` (weighted delta) and `+N survey participants`
  - Per-door impact diff list + "Reset all thresholds" button.
- Include the safety notice.

### View C: `src/proof.ts` (`#proof`)
- Plain-English explanation of the method (two independent AI readers → differential testing on 8,965 NHANES adults → third reader settles disagreements → unsettled rules stay fog → code-only three-valued Kleene logic in Rust/WASM).
- Attempts `fetch('./proof.json')`: if present and valid JSON, renders its `test1` (sealed published NHANES table), `test2` (blind hand audit), `test3` (quote check), `test4` (two-reader agreement) sections; if absent (404), gracefully shows live summary numbers computed from `bundle` (uses, read trials, total rules, `both`/`third`/`open` counts, active engine backend `Rust WebAssembly` or `TypeScript fallback`).
- Includes "What Shut Out cannot know" and the safety notice.

### Styling (`src/style.css`)
- Restrained, high-contrast dark paper-and-ink styles matching `#reading` for `#atlas`, `#whatif`, `#proof`, and `#mast` pickers/nav. Responsive down to `390px` mobile width.

## Verification commands (MUST RUN BEFORE FINISHING)
```
npm run check
npm run build
```
Both MUST exit 0 with zero TypeScript errors and zero Vite build errors. Verify no hardcoded `"SURMOUNT-1"` or `"Zepbound"` remains in `src/*.ts` (except optional fallback default use/trial id constants).

## Limits
- No network calls. Do not install npm packages. Do not edit `node_modules/**`, `public/**`, `src/engine.ts`, `src/expression.ts`, or `src/wasm/**`.
- Keep all copy in plain English a 14-year-old can read.

## Report
Write `W2_REPORT.md` in the current folder (English, <= 250 words): files changed/added, `npm run check` and `npm run build` output, anything unfinished.
