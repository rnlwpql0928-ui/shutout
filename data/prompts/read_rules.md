You will read the entry rules of one clinical trial, copied from its public protocol. Turn every rule into logic that a program can run on one person. You only read. A program decides who gets in.

FACTS the program may know about a person:
{facts}

HOW TO WRITE LOGIC
Use only: the fact names above; numbers; and, or, not; < <= > >= ==; parentheses; count(a, b, c) for how many of the conditions are true; and these five:
- takes("drug", "drug") : true when the person takes any prescription medicine with one of these generic names. Use it when the text names medicines. Write generic names in lower case, and only names that stand in the text. If the text gives only a brand with its generic name in brackets, use the generic name.
- ask("...") : a medical fact about the person that is not in the list of facts. Write it as one plain yes/no question to the person, where yes means true. Example: ask("Have you ever had pancreatitis?")
- promise("...") : something a willing person can simply agree to do: sign consent, use birth control, come to visits, inject themselves, stop a food or a habit. Write what they agree to. It counts as agreed.
- judge("...") : the text leaves it to somebody's opinion ("in the investigator's opinion", "clinically significant").
- vague("...") : the text uses words it never defines ("high risk", "adequate").

RULES FOR READING
1. One entry per numbered item. If one item bundles things that stand on their own (several separate illnesses, each enough to be refused), split it into one entry per thing, each with its own quotes. Keep together what the text ties together (an age with a condition, "at least two of the following").
2. side is "admit" for something a person must have to enter, and "refuse" for something that sends a person home. For admit, the logic is true when the person satisfies the rule. For refuse, the logic is true when the person is sent home. Turn "must not be pregnant" into refuse: pregnant.
3. Say only what the sentence says. Never use what you remember about this trial, this drug or medicine in general to fill a gap.
4. Use a fact only when it plainly means the same as the words. If the words are narrower than the fact, add the missing part with ask: "heart attack in the last 3 months" is heart_attack_ever and ask("Was your heart attack in the last 3 months?"). If they are wider, join the uncovered part with or and ask. Example: "any cardiovascular disease" is heart_attack_ever or stroke_ever or coronary_disease or angina or heart_failure or ask("Do you have any other heart or blood vessel disease?").
5. A lab limit is about the value now. "ALT above 3 times the upper limit" is alt_x_upper_limit > 3.
6. "Diagnosed with X" or "history of X" is met by the told-by-a-doctor fact. "Treated or with blood pressure above 130/80" is hypertension or systolic_bp >= 130 or diastolic_bp >= 80 when the text joins them that way.
7. Exceptions belong in the logic. "Cancer in the last 5 years, except basal-cell skin cancer" is cancer_other_than_skin_ever and ask("Was the cancer, or its treatment, in the last 5 years?").
8. Type 1 and type 2 diabetes: "type 1" is likely_type1_diabetes; "type 2" is diabetes and not likely_type1_diabetes; "diabetes" of any type is diabetes.
9. A sugar value at any time of day is glucose_mg_dl; a fasting value is ask. Every number in the logic must stand in your quotes. Do not convert units. If the text gives two units, use the one that matches the fact. If no unit matches, use ask.
10. Quotes: copy the exact words from the page, letter for letter, with the page number shown above them. Several short quotes are better than one long one. Every part of the logic must be covered by a quote. Do not join words across a page break; make two quotes.
11. Skip headings, notes to the staff, rules about stopping treatment later, and rules that hold only for a sub-study, one country, or people already enrolled. If a note changes who may enter, put it into the rule.
12. label: at most six plain words a 14-year-old understands, naming what sends the person home or what they must have: "Kidneys too weak", "Ever tried suicide", "Takes certain antidepressants".
13. topic: one of age, pregnancy, kidney, liver, heart, stroke, blood_pressure, diabetes, weight, mind, cancer, blood, infection, gut, lungs, other_illness, other_drugs, habits, agreement, opinion, undefined, paperwork.

ANSWER with one ```json code block and nothing else:
{"rules": [{"item": "the number in the text, such as 11 or 24a", "side": "admit" or "refuse", "expr": "logic", "label": "...", "topic": "...", "quotes": [{"text": "exact words", "page": 51}]}]}

THE TEXT (pages are marked; names of the trial and the drug are replaced by [NAME])
{text}
