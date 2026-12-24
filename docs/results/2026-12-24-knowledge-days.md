# How the day of a fact is read

24 December 2026. Code: `1f356b2` for #1344. Invented passages only, Claude Sonnet in sessions, no paid run. Numbers for time and cost: none, sessions do not give them.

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

**What this does not show**

- The simple check was written after seeing these answers, so the last row is not a proof. Fresh passages are the proof.
- Invented passages are cleaner than what a recogniser writes down.
- The app has to give the model that small table of days. It does not yet.
