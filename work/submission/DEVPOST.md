# Devpost submission: Shut Out

Paste each part into the field with the same name. Things only the entrant can fill in are marked **[you]**.

- **Project name:** Shut Out
- **Elevator pitch (200 characters at most):** A drug label says who a medicine is for. Its trial had another list. Walk real people from the US health survey up to the trial's doors, and see who is sent home.
- **Track:** AI for Social Good. Also entered for the Vixentio prize (several coding AIs working together).
- **Links:** repository **[you]**, live site **[you]**, video **[you]**
- **Built with:** rust, webassembly, typescript, webgl2, vite, nhanes, clinicaltrials.gov, gemini, deepseek, claude, kimi, gpt-oss, glm

---

## Inspiration

A label can say "for adults with heart disease and overweight". The trial behind it may have refused everybody with diabetes. Both papers are public. One is a leaflet and the other is a PDF of a hundred pages, so almost nobody holds them next to each other.

We wanted to hold them next to each other, for ordinary people, with a number at the end.

## What it does

Shut Out covers 21 uses of approved drugs and the 44 main trials behind them. Every rule about who may join is a door. We walk 8,965 real adults from the US government's health survey (NHANES) up to the doors and count who is sent home.

- **Wegovy, for preventing heart attack and stroke:** 14.6 million American adults fit the label. At least 54 in 100 could not have joined its trial, SELECT.
- **Auvelity, for depression:** at least 50 in 100 were shut out of both of its trials.
- **Ohtuvayre, for COPD:** at least 40 in 100, again in both trials.

You can walk a trial door by door, in its own words. You can put in your own age and conditions and find the first door that shuts on you; nothing you type leaves the page. And you can reopen a door: open SELECT's four diabetes doors, and 6.7 million Americans walk back in.

Then you take one page with you. **Ask** turns your answers into a printed sheet for your doctor or pharmacist: which trials would not have let you in, the sentence that did it with its page number, and the questions to ask. "Which studies tested Wegovy on people who have diabetes?" is a better question than "is it safe?".

Every number is a floor. If the survey cannot check a rule, that rule shuts nobody out.

It never says a drug is wrong for you. It says what question to ask your doctor: was this tested on people like me?

## How we built it

**AI reads, code decides.** Two models from different makers, Gemini 4 Neon and DeepSeek V4.1 Flash, read each protocol apart, with the drug's name hidden. They turn every rule into a small formula and copy the sentence it came from. Code checks that the sentence is really on that page and that every number in the formula is in the sentence.

**Then we test the two readings on people.** We run both on all 8,965 adults. If every single person gets the same answer twice, the rule is kept. That kept 1,356 of the 1,883 rules. Where they differ about anybody, a third model sees both readings and the page. What it cannot settle stays open and shuts nobody out.

**The engine is Rust.** It has three answers: yes, no and unknown. "The survey never asked" is not "no", and that one idea is what makes the numbers floors. The same engine runs in the browser as WebAssembly, so the sliders and "add yourself" are computed on your device. No AI runs on the site.

**The site is TypeScript and WebGL2,** with no framework. One picture carries it: a crowd, and a wall printed with the trial's own words.

## Challenges we ran into

**Being wrong in a way nobody would notice.** We wrote down four tests before any reading behind these numbers was made. Two did not pass, and they are the first thing on our Proof page.

- In the first, we compared our locked answers with twelve counts published by other researchers. We were never more than 0.1 points too high, and half were within 5.3 points. But the bar also said we must beat three simple answers, and on papers that count among all US adults, "nobody could join" is closer.
- In the second, two more AI models read every big door again without seeing our logic. On the first 211 doors they matched us on 83 and 77 in 100. The bar was 95.

The second failure was the most useful thing that happened to us. Going through the differences, we found that some rules still asked a person for a blood count that the survey had measured. We searched all 1,883 rules for that mistake and compared trials that share a sentence. 66 rules now carry a correction, with the reason next to it on the site. For 38 of them the formula itself changed.

One was a single word. A cholesterol trial shuts people out for blood pressure over 160 **and** 100. One reader wrote "and", the other wrote "or", and the third model sided with "or". We opened the page. It says "and". Run on all 8,965 adults in the survey, that one word is the difference between 96 people shut out and 538.

**PDFs.** Some protocols store "≥" as a broken code. Some put a space between every letter, so the words had to be put back together. One was a scan of paper.

## Accomplishments that we're proud of

- All 44 main trials read, 1,883 rules, and every quote of a settled rule is on the page it names.
- The front numbers come out the same from two programs written apart, in Rust and in Python, for all 21 uses.
- A visitor can check us. Every rule links to its page in the official protocol.
- We show the tests we failed.

## What we learned

Two models that agree are not proof. They can share a mistake. What helped was making each reading do something that can fail: run on a person, match a page, face a reader who has not seen it.

And the honest number is often the more interesting one. "At least 54 in 100" with the reasons next to it says more than a guess with two decimals.

## What's next

- Labels and trials outside heart, weight and diabetes. Cancer is the obvious gap.
- A person with medical training reading the big doors by hand. We do not have that yet.

---

## Vixentio prize: how the AIs worked together

No model was trusted alone. Each step was built by one and tried by another.

| Step | Built by | Tried by |
| --- | --- | --- |
| Tests and rule language | Claude Opus 5.5 | Written down before any reading behind these numbers was made |
| Rust engine | GPT-6.2 Sol, then DeepSeek V4.1 Flash | Unit tests, a second program in Python, Claude |
| Reading 47 protocols | Gemini 4 Neon and DeepSeek V4.1 Flash, apart | Code: quote on the page, numbers in the quote, 8,965 people |
| Settling 489 groups of disputed rules | Kimi K3.1 Pro and Gemini 3.8 Flash | Code, then the blind readers |
| Features | DeepSeek V4.1 Flash, two workers on the same task in separate folders | The better one was kept, then reviewed by two more |
| Blind reading of every big door | gpt-oss-120b and GLM 5.3 Flash | Claude Opus 5.6 opened the page for every difference |
| 3D wall | GPT-6.3 Astra | Pictures from a real browser |
| First full site and first results | Gemini 4 Neon | Claude Opus 5.6. It found that two tests reported as passed had not passed. |
| Corrections and the site as it is now | Claude Opus 5.6 | 104 Rust tests, the second program, a code review by Gemini 4 Neon (8 faults, all fixed) and a fact check of every number by DeepSeek V4.1 Flash |

The line we are proudest of is the last but one. One model finished the work and wrote "passed". Another went back to the bar set on the first day, counted again, and wrote "not passed".
