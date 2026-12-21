# Tests fixed before results

Written 2026-12-21, before any product reading existed. Changes are added at the end with a time and a reason, never edited in place.

## What the product claims
For a drug and the people its label covers: "at least X in 100 would have been sent home by a rule about who they are". It is a floor. It does not claim a best guess.

## What we already knew
A probe made just before and after the build window opened read 11 diabetes trials. The floor held in all 11, but it was loose (7 to 45 points), and always answering "nobody gets in" came close to passing the old limit. So "the floor held" alone proves little. Those 11 trials are development data from now on.

## Test 1. Sealed published numbers
Someone other than the rule writer collects shares that researchers worked out by hand from NHANES for trials outside the 11. The values stay sealed until our numbers are frozen and hashed. Each paper's own survey years and its own patient group are used.

Pass needs all of
1. Floor: computed "sent home by any door" is never above the published share sent home by more than 3 points.
2. Tight enough: among trials where the survey can see every rule that the paper used, the median distance between our ceiling on eligibility and the published share is 10 points or less.
3. Better than nothing: that median distance is smaller than for each of three simple answers: everybody gets in; nobody gets in; age limits only.
If fewer than five trials qualify for 2 and 3, the test is reported as "too small to judge", not as passed.

## Test 2. Every big door is read by hand
Every door that alone sends home more than 1 in 100 of its group is checked against the source page by a reader who first writes down, without seeing our logic, whom the sentence sends home. At least 95 in 100 must match, and every mismatch is fixed or set to fog before release. Both the first result and the result after fixing are published.

## Test 3. Quotes
100 percent letter for letter, checked by code.

## Test 4. Two readers
Share of rule pairs where both readers give every survey person the same verdict, before the third reading. Reported as consistency. It is not proof of being right: two models can share a mistake.

## First slice before the atlas
Zepbound for weight loss, five main trials, end to end. If the share sent home by every one of the five through a `who` door is below 1 in 100, the site speaks about single trials and not about "every trial".
