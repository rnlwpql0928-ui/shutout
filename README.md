# Shut Out

**Approved for you. Tested without you.**

A drug label says who a medicine is for. The trial behind it had its own list of who could join. The two lists are not the same, and nobody shows you the difference.

Shut Out puts them side by side for 21 uses of approved drugs. It takes real people from the US government's health survey, walks them up to every rule of the trial, and counts who is sent home.

![A crowd in front of a wall printed with the label's words, with a door in it](docs/home.jpg)

Take Wegovy for preventing heart attack and stroke. About 14.6 million American adults fit that label. **At least 54 in 100 of them could not have joined SELECT, the trial behind it.** Open its four diabetes doors and that falls to 8 in 100: 6.7 million people walk back in.

> Being shut out of a trial does not mean the drug is wrong for you. Later studies may cover people like you. Do not stop a medicine. Ask your doctor or pharmacist.

## What you can do with it

| | |
| --- | --- |
| **Walk** | Go through a trial door by door. Each door is one rule, in the trial's own words. The crowd behind you thins as doors shut. |
| **All doors** | Read every rule as a sheet, with the page it came from and a link to the official protocol. |
| **Atlas** | See all 21 uses on one page, split by age, kidney function or number of conditions. |
| **Reopen a door** | Move a limit or open a door, and watch how many Americans come back in. |
| **Add yourself** | Answer a few questions and find the first door that shuts on you. Nothing you type leaves the page. |
| **Ask** | Take one page to your doctor or pharmacist: which trials would not have let you in, the sentence and page that did it, and what to ask. Print it, or copy it as a message. |
| **Proof** | See how we tried to catch our own mistakes, and which tests we failed. |

![Six hundred figures and a wall. Most of the crowd that was shut out now stands on the open side](docs/reopen.jpg)

## The numbers

Every number is a floor. "At least 40%" means the survey could show that 40% would have been turned away from **every** main trial of that use, by a rule about who they are: age, body size, kidneys, another illness, another medicine. Rules about the stage of the illness itself are counted apart. A rule the survey cannot check never shuts anyone out.

The last column leaves out every rule about medicines, one day's blood pressure and our stand-in for type 1 diabetes. It is the number to use if you want to be hard on us.

| Drug and use | People in the survey | American adults they stand for | Main trials | Shut out of all of them | The strict count |
| --- | ---: | ---: | ---: | ---: | ---: |
| **Wegovy**, preventing heart attack and stroke | 609 | 14.6 million | 1 | **at least 54%** | 52% |
| **Auvelity**, major depression | 767 | 19.9 million | 2 | **at least 50%** | 35% |
| **Ohtuvayre**, COPD | 784 | 20.9 million | 2 | **at least 40%** | 40% |
| **Jardiance**, heart failure | 324 | 6.3 million | 2 | **at least 31%** | 14% |
| **Kerendia**, heart failure | 324 | 6.3 million | 1 | **at least 25%** | 14% |
| **Zepbound**, weight loss | 4,635 | 126 million | 4 | **at least 16%** | 4.4% |
| **Gemtesa**, overactive bladder | 578 | 12.0 million | 1 | **at least 15%** | 10% |
| **Rinvoq**, rheumatoid arthritis | 537 | 10.5 million | 5 | **at least 15%** | 9.4% |
| **Farxiga**, heart failure | 324 | 6.3 million | 2 | **at least 13%** | 3.5% |
| **Inpefa**, type 2 diabetes with kidney disease | 549 | 10.2 million | 1 | **at least 11%** | 3.1% |
| **Wegovy**, weight loss | 4,635 | 126 million | 4 | **at least 10%** | 4.2% |
| **Nexletol**, high LDL cholesterol | 3,451 | 91.8 million | 2 | **at least 10%** | 8.8% |
| **Kerendia**, kidney disease with type 2 diabetes | 549 | 10.2 million | 2 | **at least 5.8%** | 0.1% |
| **Foundayo**, weight loss | 4,635 | 126 million | 2 | **at least 5.3%** | 5.3% |
| **Nexletol**, preventing heart attack when statins are not possible | 1,564 | 46.2 million | 1 | **at least 4.6%** | 4.0% |
| **Paxlovid**, COVID-19 in people at high risk | 7,885 | 214 million | 1 | **at least 4.1%** | 4.1% |
| **Farxiga**, chronic kidney disease | 1,623 | 33.9 million | 1 | **at least 3.7%** | 1.8% |
| **Mounjaro**, type 2 diabetes | 1,271 | 26.3 million | 5 | **at least 3.4%** | 1.0% |
| **Tryvio**, high blood pressure that other drugs do not control | 1,402 | 30.2 million | 1 | **at least 2.6%** | 1.5% |
| **Vascepa**, preventing heart attack with high triglycerides | 351 | 9.5 million | 1 | **at least 1.1%** | 0.6% |
| **Leqvio**, high LDL cholesterol | 3,451 | 91.8 million | 3 | **at least 1.0%** | 0.2% |

Trial by trial: [`eval/numbers.txt`](eval/numbers.txt).

## What we checked, and what failed

AI read the protocols, so we wrote down four tests before any reading behind these numbers was made ([`eval/PREREG.md`](eval/PREREG.md); it also names an early probe on 11 diabetes trials, which counts for nothing here). **Two of them did not pass.**

| Test | The bar we set | Result |
| --- | --- | --- |
| **1. Twelve counts published by other researchers.** Our answers were locked and hashed before we opened them. | Never more than 3 points too high. Half within 10 points. Closer than three simple answers. | **Not passed.** At most 0.11 too high, half within 5.3. But "nobody could join" is closer, at 1.3, because the papers count among all US adults and 10 of the 12 shares are under 5 in 100. We also broke our own plan twice: every paper was compared with the 2017 to March 2020 survey, not its own years, and all 12 papers were used. |
| **2. Every big door read again** by two AI models that had not seen our logic. | 95 in 100 match. | **Not passed.** On the first 211 big doors, 83 and 77 in 100 matched, and 91 matched at least one of the two. We opened the page for every difference and fixed five of our readings. On all 244 big doors after the fixes: 81, 72 and 89. |
| **3. Every quote is on its page.** | All, letter for letter. (On 21 December, before the last settling, we let a broken sign pass if every letter and digit is the same.) | **Passed.** 3,003 quotes: 2,968 letter for letter, 27 the same but for the hidden drug name, 8 where the PDF stores a sign such as "≥" as a broken code. |
| **4. Did the first two readers agree?** | No bar. Agreeing proves little, so this is only reported. | 89.9 in 100 in the middle trial. |

Test 2 paid for itself. It showed that some rules still asked a person for a blood count the survey had measured. We searched every rule for that mistake and compared trials that use the same sentence. 66 rules now carry a correction. For 38 the formula changed. In two of them, about blood pressure, a third model had turned an "and" into an "or"; the page says "and". Over the 8,965 adults in the survey, that one word is the difference between 96 people shut out and 538. The other 28 had been left open though the formula was right: for 15 a check of ours was too narrow, for 12 the third reader gave no usable answer, and for one it was shown only the end of the sentence. Each one gives its reason in [`data/corrections.json`](data/corrections.json), and the site shows it next to the rule.

![The page What we checked, and what failed](docs/proof.jpg)

## How a sentence becomes a door

1. **Two models read each protocol apart.** Gemini 4 Neon and DeepSeek V4.1 Flash, with the drug's name hidden. Each turns every entry rule into a small formula and copies the sentence it came from.
2. **Code checks the copying.** The quote must be on the page it names. Every number in the formula must be in the quote.
3. **Both readings meet real people.** We run both on all 8,965 adults in the survey. If every person gets the same answer twice, the rule is kept.
4. **A third model settles the rest,** seeing both readings and the page. What it cannot settle stays open, and an open rule shuts nobody out.
5. **Code does the counting.** A Rust engine answers yes, no or unknown for each person at each door. The same engine runs in your browser as WebAssembly. No AI runs on the page.

A rule looks like this. `ask` marks what the survey does not know.

```text
refuse   on_any_diabetes_drug or ask("Have you been treated with any glucose-lowering agent within the past 90 days?")
quote    "Treatment with glucose-lowering agent(s) within 90 days before screening"   SELECT protocol, page 26
```

## What it cannot tell you

- Whether a medicine is right for you.
- What a trial site would really have decided. We compare written rules with survey answers.
- Anything a survey of one day cannot see. A trial often measures twice, and may let you stop a medicine first and come back.
- Who exactly the label covers. For some uses the survey is only near: it knows who was told they have rheumatoid arthritis, not for whom another drug failed. The atlas says whom we counted for each use, and which trials we left out.

## Run it

The site is static. All it needs is in `web/public`.

```bash
cd web
npm install
npm run dev        # http://localhost:5199
npm run build      # type check, then web/dist
```

Count everything again from the settled rules, and run the tests:

```bash
cargo test --workspace
cargo run --release -p shutout -- bundle               # prints the table kept in eval/numbers.txt, writes web/public/bundle.json
cargo run --release -p shutout -- score eval/key.json
cargo run --release -p shutout -- audit score eval/audit/blind-glm-5.3-flash.json
python tools/second_count.py wegovy-heart NCT03574597   # the same count by a second program that shares no code
```

Build the browser engine:

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown -p shutout-engine-wasm
wasm-bindgen --target web --out-dir web/src/wasm target/wasm32-unknown-unknown/release/shutout_engine_wasm.wasm
```

Reading the protocols again needs the PDFs (`data/trials.json` has the address of each) and the survey files from the CDC. They are not in this repository.

## Where things are

```text
crates/engine        the rule language and the three-valued engine
crates/engine-wasm   the same engine for the browser
crates/shutout       the command line: survey, check, settle, bundle, score, audit
data/rules           the settled rules, one file for each trial we read
data/readings        what each model wrote, untouched
data/settle          how each disagreement was settled
data/corrections.json  what we put right later, and why
eval                 the tests, the locked answers, both blind readings
web                  the site: TypeScript, WebGL2, no framework
SPEC.md              the rule language and the data files
```

## Made by many AIs, checked by each other

One student ran this with a team of models. None of them was trusted alone.

| Who | Did what |
| --- | --- |
| Claude Opus 5.5 and 5.6 | Plan, tests, rule language, final checks, corrections, this design |
| GPT-6.2 Sol | First version of the Rust engine and command line |
| GPT-6.3 Astra | The 3D paper wall |
| Gemini 4 Neon | First reader of every protocol, and the first full version of the site |
| DeepSeek V4.1 Flash | Second reader, most of the feature code, code reviews |
| Kimi K3.1 Pro and Gemini 3.8 Flash | Third reader where the first two disagreed |
| gpt-oss-120b and GLM 5.3 Flash | Blind readers in test 2 |

## Sources

- Survey: [NHANES 2017 to March 2020](https://wwwn.cdc.gov/nchs/nhanes/), US Centers for Disease Control and Prevention. 8,965 examined adults, weighted to 247.8 million. The survey is older than the labels, so the counts describe the people of those years.
- Trial protocols: [ClinicalTrials.gov](https://clinicaltrials.gov/). Each rule links to its page.
- Labels: FDA prescribing information on [DailyMed](https://dailymed.nlm.nih.gov/dailymed/).
- Published counts for test 1: listed with links in `eval/key.json`.

Code: MIT. Made for ForgeHacks, December 2026.
