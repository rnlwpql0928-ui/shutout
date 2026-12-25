# Shut Out

**Approved for you. Tested without you.**

A drug label says who a medicine is for. The trial behind it had its own rules about who could join, and many of the people on the label would have been turned away.

**[Open the site.](https://rnlwpql0928-ui.github.io/shutout/)** No account, nothing to install. There is also a [three-minute film](https://youtu.be/Vzoo_76OK40).

Shut Out compares the two for 21 uses of approved drugs. It takes the records of 8,965 adults from the US government's health survey, checks each of them against every entry rule of the trials, and counts who would have been turned away.

![The first screen. "At least 54 in 100 people on the Wegovy label couldn't have joined SELECT." A crowd stands in front of a wall printed with the label's words, parted so that 54 in 100 of them are red](docs/home.jpg)

About 14.6 million American adults fit the label of Wegovy for preventing heart attack and stroke. **At least 54 in 100 of them, about 7.9 million people, couldn't have joined SELECT, the trial behind it.** If you take away its four diabetes rules, the share falls to 8 in 100 and 6.7 million people are let back in.

People with diabetes have been studied on this medicine, just not in that trial. Ozempic is the same medicine at a lower dose, and SUSTAIN 6 tested it on 3,297 people with type 2 diabetes and heart disease. The page that the site prints for your doctor tells you to ask about that study.

In 17 of the 21 uses, Black adults were shut out more often than white adults. In 11 of them the gap is bigger than the survey's margin of error, and there is no use where it is that clear in the other direction. None of the rules ask about race. [More on this below.](#who-is-shut-out-more)

> Being shut out of a trial does not mean the drug is wrong for you, and later studies may cover people like you. Please don't stop a medicine because of this site. Ask your doctor or pharmacist.

## What you can do with it

| | |
| --- | --- |
| **Walk** | Go through one trial rule by rule. Each door is a rule in the trial's own words, and the people it turns away go red and stay behind. |
| **Rules** | Read all the rules of a trial on one page, under a chart of the ones that turned the most people away. Each has its page number and a link to the official protocol. |
| **Read this rule** | See what each AI wrote for a rule, whether they disagreed, what a third model said about it, and what we corrected. |
| **All drugs** | See all 21 uses on one page, split by age, sex, race and ethnicity, kidney function or number of conditions. |
| **What if** | Take a rule away or move its limit, and see how many Americans get back in. |
| **Would I get in?** | Answer a few questions and find the first rule that would have stopped you. Nothing you type leaves the page. |
| **For your doctor** | Get one page to take to your doctor or pharmacist. It lists the trials that would not have let you in, the sentence that ruled you out with its page number, and some questions to ask. You can print it or copy it as a message. |
| **Our checks** | See how we tested the AI readings, and which tests we failed. |

![The What if page with SELECT's four diabetes rules taken away. The share turned away drops from 54% to 8.0%, and 6.7 million Americans are let back in](docs/reopen.jpg)

## The numbers

"At least 40%" means the survey could show that 40% would have been turned away from **every** main trial of that use because of who they are, for example their age, body size, kidneys, another illness or another medicine. We count rules about the stage of the illness itself separately. If the survey can't check a rule, that rule shuts nobody out in our count, which is why every number here is a minimum.

The last column leaves out every rule about medicines, one day's blood pressure and our stand-in for type 1 diabetes, because those are the ones we are least sure of. If you want the most cautious number, use that one.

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

We cut these shares and never round them up. The numbers for each trial are in [`eval/numbers.txt`](eval/numbers.txt), where they are rounded.

## Who is shut out more

None of these trials has a rule about race. They have rules about blood pressure, blood sugar, blood tests, kidneys and age, and those stop some groups more often than others. The table shows the 11 uses where the gap between Black and white adults is bigger than the survey's margin of error.

![All drugs, by race and ethnicity: in 17 of 21 uses, Black adults were shut out more often than white adults](docs/gaps.jpg)

| Drug and use | Black adults shut out | White adults shut out | The rule with the widest gap |
| --- | ---: | ---: | --- |
| **Kerendia**, heart failure | 42% | 20% | Hemoglobin too low (9.5% and 1.5%) |
| **Ohtuvayre**, COPD | 50% | 35% | Age 40 to 80 years (21% and 12%) |
| **Rinvoq**, rheumatoid arthritis | 26% | 13% | Abnormal screening laboratory values (19% and 6.2%) |
| **Kerendia**, kidney disease with type 2 diabetes | 16% | 3.8% | Blood pressure too high (15% and 2.9%) |
| **Nexletol**, preventing heart attack when statins are not possible | 14% | 2.3% | HbA1c of 10% or higher (4.8% and 0.2%) |
| **Gemtesa**, overactive bladder | 23% | 12% | Blood pressure or pulse too high (10% and 2.8%) |
| **Nexletol**, high LDL cholesterol | 16% | 8.0% | HbA1c 10% or higher (4.2% and 1.0%) |
| **Zepbound**, weight loss | 21% | 16% | Uncontrolled high blood pressure (9.6% and 2.9%) |
| **Leqvio**, high LDL cholesterol | 4.0% | 0.5% | Severe uncontrolled high blood pressure (2.9% and 0.5%) |
| **Paxlovid**, COVID-19 in people at high risk | 7.1% | 4.0% | Dialysis or weak kidneys (3.8% and 1.7%) |
| **Foundayo**, weight loss | 7.0% | 4.2% | Pregnant, breastfeeding, or planning to (2.6% and 0.8%) |

We tried this in other ways to see if it holds. When both groups are given the same ages, Black adults are still shut out more often in 17 of 21 uses, clearly in 11. When we leave out every rule about medicines, one day's blood pressure and our stand-in for type 1 diabetes, it is 18 of 21, clearly in 10. Women were shut out more often than men in 13 of 21 uses, clearly in 4. Every group and every range is in [`eval/gaps.txt`](eval/gaps.txt), and on the site under All drugs, "By race and ethnicity" and "By sex".

"Clearly" means that the whole 95% range of the gap is on one side of zero. The range comes from the survey's own sampling design, the way the CDC advises. We made this count after the others, so it is not one of the four tests below. With 21 comparisons, you'd expect about one to look clear by chance. Some uses also share the same people or the same trials, so they aren't 21 independent results. And the count can't tell us what causes the gap.

## What we checked, and what failed

The protocols were read by AI, which makes mistakes, so we wrote down four tests before we made any of the readings behind these numbers ([`eval/PREREG.md`](eval/PREREG.md); it also names an early probe on 11 diabetes trials, which is not used here). **Two of them did not pass.**

| Test | The bar we set | Result |
| --- | --- | --- |
| **1. Twelve counts published by other researchers.** Our answers were locked and hashed before we opened them. | Never more than 3 points too high. Half within 10 points. Closer to the papers than three simple answers. | **Not passed.** At most 0.11 points too high, half the counts within 5.3 points. But "nobody could join" comes closer, at 1.3 points, because the papers count people among all US adults, and in 10 of the 12 the share is under 5 in 100. We also left our own plan twice: every count was compared with the 2017 to March 2020 survey instead of its own years, and all 12 were used. |
| **2. The rules that matter most, read again** by two AI models that had not seen our version. These are the rules that shut out more than 1 in 100 people by themselves. | 95 in 100 match. | **Not passed.** On the first 211 of them, 83 and 77 in 100 matched our reading, and 91 matched at least one of the two. We opened the page for every difference, fixed five of our readings and kept the other 84, because the page backs them. Claude Opus 5.6 did that second look and knew our answers, so it doesn't count towards the bar. There were then 244 such rules, and the same three shares were 81, 72 and 89. |
| **3. Every quote is on its page.** | All, letter for letter. (On 21 December, before the last settling, we let a broken sign pass if every letter and digit is the same.) | **Passed.** 3,003 quotes: 2,968 letter for letter, 27 the same except for the hidden drug name, 8 where the PDF stores a sign such as "≥" as a broken code. |
| **4. Did the first two readers agree?** | No bar. Agreeing proves little, so this is only reported. | 89.9 in 100 in the median trial, counting one answer for each person and each rule. Our plan said to count whole rules instead. That way 1,368 rules came out the same for everybody (we corrected 12 of them later), and 489 groups of rules went to a third model. |

Failing test 2 led us to a mistake of our own. Some rules still asked a person for a blood count that the survey had measured. We searched every rule for that mistake and compared trials that use the same sentence. 66 rules now carry a correction. For 38 the formula changed. Two of the 38 are the same blood pressure rule in two sister trials, CLEAR Harmony and CLEAR Wisdom: a third model had turned an "and" into an "or", and the page says "and". Counted over all 8,965 adults in the survey, 96 people are shut out with "and", and 538 with "or". The other 28 had been left open though the formula was right: for 15 a check of ours was too narrow, for 12 the third model gave no usable answer, and for one it had been shown only the end of the sentence. Twelve of the 38 were rules both readers had agreed on, so two AIs can make the same mistake. The reasons are in [`data/corrections.json`](data/corrections.json) (64 entries, because two pairs of rules share one), and the site shows them next to each rule.

![The page What we checked, and what failed](docs/proof.jpg)

## From a PDF to a count

1. Gemini 4 Neon and DeepSeek V4.1 Flash each read the whole protocol. The drug's name is hidden, and neither model sees the other's answers. They turn every entry rule into a small formula and copy the sentence it came from.
2. A program checks that the quote is on the page it names, and that every number in the formula is in the quote.
3. We run both readings on all 8,965 adults in the survey. If every person gets the same answer from both, we keep the rule. That settled 1,356 of the 1,883 rules.
4. Where they differ, a third model gets both readings and the page. That settled 429 more. For 66 rules Claude Opus 5.6 went back to the page and read it again, and each of those has its reason written next to it. The last 32 are still open, and an open rule shuts nobody out.
   ![A rule opened on the site. Gemini 4 Neon wrote "or", DeepSeek V4.1 Flash wrote "and", with the third model's reason and our correction](docs/readings.jpg)

5. A Rust engine then answers yes, no or unknown for each person and each rule and does the counting. The same engine runs in your browser as WebAssembly. No AI runs on the page.

A rule looks like this. `ask` marks what the survey does not know.

```text
refuse   on_any_diabetes_drug or ask("Have you been treated with any glucose-lowering agent within the past 90 days?")
quote    "Treatment with glucose-lowering agent(s) within 90 days before screening"   SELECT protocol, page 26
```

## What it can't tell you

- Whether a medicine is right for you.
- What a trial site would really have decided. We compare written rules with survey answers.
- Anything a survey of one day can't see. A trial often measures twice, and may let you stop a medicine first and come back.
- Who exactly the label covers. For some uses the survey only comes close. It knows who was told they have rheumatoid arthritis, for example, but not who has already tried another drug without success. Under All drugs we say whom we counted for each use, and which trials we left out.

## Run it

The site is static, made of a page, a program and five data files. It has no server and makes no AI calls.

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
cargo run --release -p shutout -- gaps                 # who is shut out more: prints eval/gaps.txt, writes web/public/gaps.json
cargo run --release -p shutout -- score eval/key.json
cargo run --release -p shutout -- audit score eval/audit/blind-glm-5.3-flash.json
python tools/second_count.py wegovy-heart NCT03574597   # the same count by a second program that shares no code
python tools/second_gaps.py                             # checks every group and every gap against that second program
node tools/readings.mjs                                 # gathers what each AI wrote for each rule, writes web/public/readings.json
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
crates/engine        the rule language, and the engine that answers yes, no or unknown
crates/engine-wasm   the same engine for the browser
crates/shutout       the command line: survey, check, settle, bundle, gaps, score, audit
data/rules           the settled rules, one file for each trial we read
data/readings        what each model wrote, untouched (gpt-oss-120b's were not used for the rules)
data/settle          how each disagreement was settled
data/corrections.json  what we put right later, and why
eval                 the tests, the locked answers, both blind readings
web                  the site: TypeScript, WebGL2, no framework
SPEC.md              the rule language and the data files
```

## Which AI did what

One student ran this with several models. What one model made was checked by a program or by another model before we used it.

| Who | Did what |
| --- | --- |
| Claude Opus 5.5 and 5.6 | Plan, tests, rule language, final checks, corrections, this design |
| GPT-6.2 Sol | First version of the Rust engine and command line |
| GPT-6.3 Astra | The 3D paper wall |
| Gemini 4 Neon | First reader of every protocol, the first full version of the site, and the last four code reviews |
| DeepSeek V4.1 Flash | Second reader, most of the feature code, early code reviews, a fact check of this page |
| Kimi K3.1 Pro and Gemini 3.8 Flash | Third reader where the first two disagreed |
| gpt-oss-120b and GLM 5.3 Flash | Blind readers in test 2 |

## Sources

- Survey: [NHANES 2017 to March 2020](https://wwwn.cdc.gov/nchs/nhanes/), US Centers for Disease Control and Prevention. 8,965 examined adults, weighted to 247.8 million. The survey is older than the labels, so the counts describe the people of those years.
- Trial protocols: [ClinicalTrials.gov](https://clinicaltrials.gov/). Each rule links to its page.
- Labels: FDA prescribing information on [DailyMed](https://dailymed.nlm.nih.gov/dailymed/).
- Published counts for test 1: listed with links in `eval/key.json`.

Code: MIT. Made by Ahn Seok Hwan for ForgeHacks, December 2026.
