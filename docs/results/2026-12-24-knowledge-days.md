# How the day of a fact is read

24 December 2026. Code: `1f356b2` and the wording after it, for #1344. Invented passages only, Claude Sonnet in sessions, no paid run. Numbers for time and cost: none, sessions do not give them.

**What was asked.** When somebody says a day, which way saves it without ever saving a wrong one, and loses the fewest?

**How.** 599 invented passages in English and Spanish: 449 with one clear day, 150 traps (a day that is not the fact's, or that people read in two ways). The right days were written first; a second reader that did not see them labelled the passages too, and the differences were settled before any score. One run for each wording.

**The rule, written first.** A way that saves a wrong day in silence is out, unless its design is mended. Then the one that loses the fewest clear days.

| Way | Wrong days saved | Clear days lost, of 449 |
| --- | --- | --- |
| Today's wording, today's rules | 2 | 197 (44%) |
| The whole phrase, today's rules | 2 | 144 (32%) |
| The whole phrase, today's rules without the words around it | 2 | 113 (25%) |
| **The whole phrase, one simple check** | **0** | **1 (0.2%)** |

The simple check: the phrase was said; no weekday, month, number or year in it is another day's; "next Friday" gives no day.

- **Without the check** the model's own days were right for all 449 clear ones. It was wrong on 8 traps, all of the kind "next Friday".
- **Without a calendar.** The first runs could use one, and a single call in the app cannot. 200 of the same passages again, with only the weekdays of the week before and the two after: 0 wrong, 0 of 140 lost.
- The code itself, run on the answers of both runs, gives the same numbers.

**Fresh passages.** Two more sets, written after the check was fixed and answered without a calendar, scored by the code itself.

| Set | Clear days wrong | Clear days lost | Traps that got a day |
| --- | --- | --- | --- |
| 1: 160 passages, 60 of them traps | 0 | 3 of 93 (2 before) | 9 of 60 (10 before) |
| 2: 120 passages, 60 of them traps, after one more sentence in the wording | 0 | 2 of 52 (1 before) | 2 of 60 |

"Before" is the code until the evening of the 24th. A verifier then found that "el lunes, perdón, el martes" kept whichever of the two days the model gave. Now every
weekday and number said must be that day's. The answers are the same ones, so these sets are no longer unseen for this rule. The price is "Monday the 13th, and the Friday after", and a time that touches the month ("15 January 10:30").


- Months and years said alone came out right in both (7 and 8 cases).
- Set 1 broke the rule: "before Monday" became Monday, a weekend its Saturday, a range its first day. So the wording now says "one sure day only: leave it out for a range, a weekend, a time before or after a day, or a maybe". Set 2 is the test of that sentence.
- **Set 2 does not pass the rule to the letter either.** The two left are "dentro de quince días" (14 or 15 days) and "at midnight on Saturday" (which end of the day). They are rare, the words said stay beside the day where he reads them, and he can change it. So they go to an issue, not to another round.

**What this does not show**

- The simple check was written after seeing the first answers, so the last row of the first table is not a proof; the fresh sets are, and they are small: 0 wrong of 145 clear days still allows about 2 in 100.
- Invented passages are cleaner than what a recogniser writes down.
- The app has to give the model that small table of days. It does not yet.
