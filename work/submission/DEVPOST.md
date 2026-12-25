# Devpost submission: Shut Out

Submitted on December 24, 2026: https://devpost.com/software/shut-out. Each part below is the field with the same name.

- **Project name:** Shut Out
- **Elevator pitch (200 characters at most):** Drug trials often turn away people the label later says the drug is for. Shut Out checks US health survey records against the rules of 44 trials and shows who couldn't have joined, and why.
- **Track:** AI for Social Good. Also entered for the Vixentio prize (several coding AIs working together).
- **Links:** live site https://rnlwpql0928-ui.github.io/shutout/, repository https://github.com/rnlwpql0928-ui/shutout, video https://youtu.be/Vzoo_76OK40
- **Built with:** rust, webassembly, typescript, webgl2, vite, nhanes, clinicaltrials.gov, gemini, deepseek, claude, kimi, gpt-oss, glm

- **How are you using AI in your project?**

  Gemini 4 Neon and DeepSeek V4.1 Flash each read all 44 trial protocols (PDFs) with the drug's name hidden, without seeing each other's answers. For every entry rule they write a small formula and copy the sentence it came from, and a program checks that the sentence is on that page.

  We run both versions on 8,965 survey records. If nobody gets a different answer we keep the rule, which covered 1,356 of the 1,883 rules. For most of the others a third model (Kimi K3.1 Pro or Gemini 3.8 Flash) looks at both versions and the page.

  To test the result, GLM 5.3 Flash and gpt-oss-120b read the rules that matter most again without seeing our version. They matched us 83 and 77 times in 100. We had set the bar at 95, so we report that test as not passed. Claude Opus 5.6 then opened the page wherever they differed and wrote the corrections, each with its reason.

  The counting is done by a Rust engine with no AI in it. It also runs in the visitor's browser as WebAssembly, so what you type stays on your device.
- **Did you build on an existing project?** No, we started from scratch for ForgeHacks. We downloaded the first public papers and survey files about ten minutes before building opened, and a first try at reading 11 diabetes trials began just before it too. Nothing from that try is used here. The readings, the engine, the site and the film were all made after that, and the repository starts on December 21, 2026 (Korean time).

---

## Inspiration

If a drug's label says it is for adults with heart disease and overweight, you'd assume it was tested on adults with heart disease and overweight. Often it was only tested on some of them. The main trial behind Wegovy's heart label, for example, turned away people with a history of diabetes. You can look this up, because the label and the trial protocol are both public, but the protocol is a PDF of a hundred pages and hardly anyone reads the two together.

We wanted to know how many people that leaves out. The site is for someone who has been offered a medicine and wants to know what to ask about it. It could also help the people who write trial rules see how many patients each rule costs them.

## What it does

Shut Out covers 21 uses of approved drugs and the 44 main trials behind them. We took 8,965 adults from the US government's health survey (NHANES), checked each of them against the entry rules of those trials, and counted who would have been turned away. On the site the rules are doors in a wall. You watch a crowd walk up to them, and the people who are turned away go red. When the survey can't answer a rule we let the person through, so the true share may be higher than the one we show.

A few of the results:

- 14.6 million American adults fit the label of Wegovy for preventing heart attack and stroke. At least 54 in 100 of them, about 7.9 million people, couldn't have joined SELECT, its main trial.
- For Auvelity, a depression drug, at least 50 in 100 were shut out of both of its trials.
- For Ohtuvayre, a COPD drug, it was at least 40 in 100, again from both trials.

Black adults were shut out more often than white adults in 17 of the 21 uses. In 11 of those the gap is larger than the survey's margin of error, and there is no use where it is that clear in the other direction. For Nexletol, when it's used to prevent a heart attack, we count at least 14 in 100 Black adults and 2.3 in 100 white adults. None of the rules ask about race. The gap comes from rules such as those on blood pressure, blood sugar, blood tests, kidneys and age, and it's still there when we compare people of the same ages.

You can go through a trial one rule at a time and read each one in the trial's own words. If you enter your age and conditions, it stops you at the first rule that would have kept you out. What you type stays in your browser. You can also take rules away: without SELECT's four diabetes rules, 6.7 million Americans are let back in.

The part we'd most like people to use is "For your doctor". It turns your answers into one printed page for your doctor or pharmacist, with the trials that wouldn't have taken you, the sentence that ruled you out and the page it's on, and some questions to bring up. If you have diabetes and are looking at Wegovy, it points you to SUSTAIN 6, which tested the same medicine at a lower dose (sold as Ozempic) on 3,297 people with type 2 diabetes and heart disease.

Being left out of a trial doesn't mean a drug is wrong for you, and the site says so.

## How we built it

Every protocol was read twice, once by Gemini 4 Neon and once by DeepSeek V4.1 Flash. We hid the drug's name and never showed either model the other's work. For each rule, the model wrote a small formula and copied the sentence it was based on. A program then checked that the sentence is on that page, and that every number in the formula is in the sentence.

To compare the two readings we ran both on all 8,965 adults. If nobody got a different answer we kept the rule, which took care of 1,356 of the 1,883. Where the answers differed, a third model looked at both readings and the page, and that settled another 429. For 66 rules Claude Opus 5.6 went back to the page itself and wrote down its reason. We never settled the last 32, so they don't shut anyone out.

The counting is done by an engine written in Rust, which can answer yes, no or unknown. We needed the third answer because the survey never asked about some things, and that isn't the same as a person saying no. The same engine is compiled to WebAssembly, so when you enter your answers or take a rule away, the numbers are worked out on your own device. No AI runs on the site. The front end is TypeScript and WebGL2 without a framework.

We used the survey data in the film as well. Each of the 609 figures has the sex, height and build of one survey record, and the 1,883 small doors near the end are our 1,883 rules, coloured by how each one was settled.

## Challenges we ran into

An AI can misread a protocol and still sound sure of itself. So before we made any of the readings behind these numbers, we wrote down four tests and what would count as passing. We failed two of them, and those two are at the top of the page called "Our checks".

- We compared our locked answers with twelve counts published by other researchers. We were never more than 0.11 points too high, and for half of them we were within 5.3 points. But we had also said we'd come closer than three simple guesses, and we didn't. The papers count people among all US adults, where very few qualify, so "nobody could join" is a better guess than ours.
- We had two more AI models read the rules that matter most, the ones that shut out more than 1 in 100 people by themselves, without seeing our version. On the first 211 they matched us 83 and 77 times in 100. We had set the bar at 95.

The second failure turned out to be useful. While going through the differences we noticed that some of our rules asked people for a blood count the survey had already measured. We searched all 1,883 rules for the same mistake and compared trials that share a sentence. 66 rules now have a correction, with the reason next to it on the site, and in 38 of them the formula changed.

One of those corrections came down to a single word. Two sister trials shut people out if their blood pressure was over 160 and 100, meaning both numbers. One model read it as "and", the other as "or", and the third model went with "or". The page says "and". Counted over all 8,965 adults, that changes the number of people shut out from 538 to 96.

The PDFs gave us trouble too. Some store "≥" as a broken code, some have no spaces between the words, and one was a scan of printed pages.

## Accomplishments that we're proud of

- We got through all 44 main trials, and every quote behind a settled rule is on the page we say it's on.
- A second program, written separately in Python, gets the same front numbers as the Rust engine for all 21 uses, and the same shares and gaps by race and by sex.
- You can check our work. Each rule links to its page in the official protocol and shows what each AI wrote for it, including where they disagreed and what we corrected.
- The tests we failed are on the site, and they come first.

## What we learned

Two models agreeing doesn't prove much. Of the 38 formulas we had to change, 12 were ones both readers had agreed on. The same thing happened with our code. The Rust and Python programs gave the same answer when we compared groups at the same ages, and both had worked out the survey's error the same wrong way. A third model, which we had only asked to look for faults, caught it. The counts for Black and white adults didn't change, but we wouldn't have known that otherwise.

It helped more to run a reading on survey records, compare it with the page, and have it read again by a model that hadn't seen the first answer.

## What's next

Cancer drugs are the obvious gap, since most of what we cover is heart disease, weight and diabetes. We'd also like someone with medical training to read those rules by hand. Nobody has done that yet.

## For the Vixentio prize: how the AIs worked together

Each step was done by one model and then checked by something else, usually a different model.

- Claude Opus 5.5 wrote the four tests and the rule language, before the readings behind these numbers were made.
- GPT-6.2 Sol wrote the first Rust engine and DeepSeek V4.1 Flash carried on from there. Unit tests, a second program in Python and Claude checked it.
- Gemini 4 Neon and DeepSeek V4.1 Flash read every protocol without seeing each other's answers. A program checked their quotes and numbers and ran both readings on 8,965 people.
- Kimi K3.1 Pro and Gemini 3.8 Flash were given 489 groups of disputed rules and settled most of them. Those went through the same program, and then to the blind readers.
- gpt-oss-120b and GLM 5.3 Flash were the blind readers for the rules that matter most. Claude Opus 5.6 opened the page wherever they differed from us.
- For features, two DeepSeek V4.1 Flash workers did the same task in separate folders. We kept the better version and had two more review it.
- GPT-6.3 Astra built the 3D wall, and we checked it with pictures from a browser.
- Gemini 4 Neon built the first full site and wrote up the first results, with test 2 marked as passed and test 1 as partly passed. Claude Opus 5.6 counted again against the bar we had set on the first day and found that neither had passed.
- Claude Opus 5.6 made the comparison by race and by sex. A second program agreed with it, and then Gemini 4 Neon found a mistake that both programs shared.
- Claude Opus 5.6 also made the corrections and the site as it is now. That work went through 114 Rust tests, the second program and four code reviews by Gemini 4 Neon, and we fixed every fault we could reproduce. DeepSeek V4.1 Flash checked the numbers in our text.

If we had to pick one moment from the week, it would be those two tests turning into "not passed" because a second model did the count again.
