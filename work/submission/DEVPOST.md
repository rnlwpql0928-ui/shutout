# Devpost submission: Shut Out

Paste each part into the field with the same name. Things only the entrant can fill in are marked **[you]**.

- **Project name:** Shut Out
- **Elevator pitch (200 characters at most):** A drug label says who a medicine is for. Its trial had its own list of who could join. Walk people from the US health survey up to the trial's doors, and see who is sent home.
- **Track:** AI for Social Good. Also entered for the Vixentio prize (several coding AIs working together).
- **Links:** live site https://rnlwpql0928-ui.github.io/shutout/, repository https://github.com/rnlwpql0928-ui/shutout, video **[you]**
- **Built with:** rust, webassembly, typescript, webgl2, vite, nhanes, clinicaltrials.gov, gemini, deepseek, claude, kimi, gpt-oss, glm

---

## Inspiration

A label can say "for adults with heart disease and overweight". The trial behind it may have refused everybody with diabetes. Both documents are public. One is a leaflet and the other is a PDF of a hundred pages, so almost nobody puts them side by side.

We wanted to do that for ordinary people, with a number at the end. It is for someone who has been offered a medicine and wants to know what to ask about it. It is also for the people who write a trial's rules, who can see how many patients each rule sends home.

## What it does

Shut Out covers 21 uses of approved drugs and the 44 main trials behind them. Every rule about who may join is a door. We walk 8,965 adults from the US government's health survey (NHANES) up to those doors and count who is sent home. Every number is a floor: if the survey cannot check a rule, that rule shuts nobody out.

- **Wegovy, for preventing heart attack and stroke:** 14.6 million American adults fit the label. At least 54 in 100 of them, about 7.9 million people, could not have joined its trial, SELECT.
- **Auvelity, for depression:** at least 50 in 100 were shut out of both of its trials.
- **Ohtuvayre, for COPD:** at least 40 in 100 were shut out of both of its trials.

**The rules do not fall on everyone alike.** In 17 of the 21 uses, Black adults were shut out more often than white adults. In 11 of them the gap is bigger than the survey's own error, and nowhere is it that clear the other way. For Nexletol, to prevent a heart attack, it is at least 14 in 100 Black adults and 2.3 in 100 white adults. No rule asks about race. The rules ask about blood pressure, blood sugar, blood tests, kidneys and age. It holds when both groups are given the same ages.

You can walk a trial door by door, each rule in the trial's own words. You can put in your own age and conditions and find the first door that shuts you out; nothing you type leaves the page. And you can reopen doors: open SELECT's four diabetes doors, and 6.7 million Americans walk back in.

Then you take one page with you. **Ask** turns your answers into a printed sheet for your doctor or pharmacist: which trials would not have let you in, the sentence that did it and the page it is on, and the questions to ask. "Which studies tested Wegovy on people who have diabetes?" is a better question than "is it safe?". For Wegovy and diabetes, the page even names the study to ask about: Ozempic is the same medicine at a lower dose, and SUSTAIN 6 tested it on 3,297 people with type 2 diabetes and heart disease.

It never says a drug is wrong for you. It says what question to ask your doctor: was this tested on people like me?

## How we built it

**AI reads, code decides.** Two models from different makers, Gemini 4 Neon and DeepSeek V4.1 Flash, read each protocol with the drug's name hidden, and neither sees the other's answers. They turn every rule into a small formula and copy the sentence it came from. Code checks that the sentence is on that page and that every number in the formula is in the sentence.

**Then we test the two readings on people.** We run both on all 8,965 adults. If every person gets the same answer from both, the rule is kept. That settled 1,356 of the 1,883 rules. Where they differ, a third model sees both readings and the page; it settled 429. For 66 rules we went back to the page: Claude Opus 5.6 read it again, and each of those rules carries its reason. The last 32 stay open and shut nobody out.

**The engine is Rust.** It has three answers: yes, no and unknown. "The survey never asked" is not "no", and that one idea is why the numbers are floors. The same engine runs in the browser as WebAssembly, so "add yourself" and "reopen a door" are computed on your device. No AI runs on the site.

**The site is TypeScript and WebGL2,** with no framework. One picture runs through all of it: a crowd, and a wall with a door, printed with the trial's own words.

**The film uses the same data.** Each of its 609 figures has the sex, height and build of one survey record, and the 1,883 small doors near the end are the 1,883 rules, lit by how each was settled.

## Challenges we ran into

**Being wrong in a way nobody would notice.** We wrote down four tests before we made any of the readings behind these numbers. Two did not pass, and they are the first thing on our Proof page.

- In the first, we compared our locked answers with twelve counts published by other researchers. We were never more than 0.11 points too high, and half the papers were within 5.3 points. But the bar also said we must come closer than three simple answers, and on papers that count people among all US adults, "nobody could join" comes closer.
- In the second, two more AI models read every big door again without seeing our logic. (A big door is a rule that shuts out more than 1 in 100 people by itself.) On the first 211 they matched us on 83 and 77 in 100. The bar was 95.

The second failure was the most useful thing that happened to us. Going through the differences, we found that some rules still asked a person for a blood count that the survey had measured. We searched all 1,883 rules for that mistake and compared trials that share a sentence. 66 rules now carry a correction, and the site shows the reason next to each. For 38 of them the formula changed.

The smallest one was a single word, in two sister trials. They shut people out for blood pressure over 160 **and** 100: both numbers. One reader wrote "and", the other wrote "or", and the third model sided with "or". We opened the page. It says "and". Counted over all 8,965 adults in the survey, that one word is the difference between 96 people shut out and 538.

**PDFs.** Some protocols store "≥" as a broken code. Some have no spaces between words, so the sentences had to be put back together. One was a scan of printed pages.

## Accomplishments that we're proud of

- All 44 main trials read, 1,883 rules, and every quote of a settled rule is on the page it names.
- The front numbers come out the same from two programs written separately, in Rust and in Python, for all 21 uses. So do all the shares and gaps by race and by sex.
- A visitor can check us. Every rule links to its page in the official protocol, and opens to show what each AI wrote for it, side by side. If they split, the third model's reason is there too. If we corrected it, so is ours.
- We show the tests we failed.

## What we learned

Two models that agree are not proof. They can share a mistake: 12 of the 38 formulas we had to change were ones both readers had agreed on. The same happened with code. Two programs gave the same answer when we compared groups at the same ages, and both had the same mistake in how they worked out the survey's error. A third model, asked only to look for faults, found it. The counts for Black and white adults did not change, but we would not have known.

What helped was making each reading do something that can fail: run on a person, match a page, face a reader who has not seen it.

And the honest number is often the more interesting one. "At least 54 in 100" with the reasons next to it says more than a guess with two decimals.

## What's next

- Labels and trials outside heart, weight and diabetes. Cancer is the obvious gap.
- A person with medical training reading the big doors by hand. We do not have that yet.

---

## Vixentio prize: how the AIs worked together

No model was trusted alone. Each step was built by one and tried by another.

| Step | Built by | Tried by |
| --- | --- | --- |
| Tests and rule language | Claude Opus 5.5 | Written down before the readings behind these numbers were made |
| Rust engine | GPT-6.2 Sol, then DeepSeek V4.1 Flash | Unit tests, a second program in Python, Claude |
| Reading every protocol | Gemini 4 Neon and DeepSeek V4.1 Flash, neither seeing the other | Code: quote on the page, numbers in the quote, 8,965 people |
| Settling 489 groups of disputed rules | Kimi K3.1 Pro and Gemini 3.8 Flash | Code, then the blind readers |
| Features | DeepSeek V4.1 Flash, two workers on the same task in separate folders | The better one was kept, then reviewed by two more |
| Blind reading of every big door | gpt-oss-120b and GLM 5.3 Flash | Claude Opus 5.6 opened the page for every difference |
| 3D wall | GPT-6.3 Astra | Pictures from a real browser |
| First full site and first results | Gemini 4 Neon | Claude Opus 5.6. It found that two tests reported as passed had not passed. |
| Who is shut out more, by race and by sex | Claude Opus 5.6 | A second program, then Gemini 4 Neon, which found a mistake both programs shared |
| Corrections and the site as it is now | Claude Opus 5.6 | 114 Rust tests, the second program, three code reviews by Gemini 4 Neon (every fault we could reproduce is fixed) and a fact check of every number by DeepSeek V4.1 Flash |

The line we are proudest of is "First full site and first results". One model finished the work and wrote "passed". Another went back to the bar set on the first day, counted again, and wrote "not passed".
