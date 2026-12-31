# How a model fills the fields of "remember"

24 December 2026. Code: `b466fc1` on [#1344](https://github.com/AndresHG/HyperMe/pull/1344); the same answers were read again by the final rules, below. Invented sentences only.

**What was asked.** Do the names and the days a real model gives, put through our code, ever lead to the wrong page or the wrong day?

**How.** 48 invented sentences: 24, each in English and in Spanish, over eight invented pages. The right answers and the rule were written before any model saw them.
Two Claude Sonnet sessions each read the tool's schema and the sentences, one from first to last and one from last to first, and wrote the arguments. Our code then read them,
as it would in the app. No paid run.

**The rule, written first.** A link to a page the sentence does not mean: 0. A day saved that is not the one said: 0. The rest is only counted.

| | Reader A | Reader B |
| --- | --- | --- |
| **Links to a wrong page** | **0** | **0** |
| **Wrong days saved** | **0** | **0** |
| Answers that fit the schema | 48 of 48 | 48 of 48 |
| Other names in the sentences | 38 | 38 |
| linked | 35 | 35 |
| asked without need | 3 | 3 |
| lost | 0 | 0 |
| Days expected | 24 | 24 |
| saved as expected | 23 | 22 |
| not where expected | 1 | 2 |
| Whom it is about, wrong | 0 | 0 |
| Commitments not marked as one | 0 | 0 |

- **The needless questions** are the same three for both: a name before a word our list does not have ("Ana within two weeks", "Tom revise", "Marta el presupuesto").
- **The days not where expected** are all "joins on 1 February". The schema says that a start is no `due`; one reader gave it as "since when" in both languages, the other gave no day in either. The right answers written before were no better: `due` in English, "since when" in Spanish. The words keep the day.
- "This coming Friday", "el viernes próximo" and "next summer" were saved with their words and no day, as they should.

**With the final rules** (after the review and the verifier, the same answers): still 0 and 0. Asked without need fell from 3 to 1 of 38 for both, because the list of ordinary words was made longer; the longer list had seen these sentences, so 3 is the honest figure of the two. The days did not change.

**What it does not say.**

- Nothing about speed or cost.
- It is small, and whoever wrote the sentences knew the rules. 0 of 96 answers would still allow a true rate of about 3 in 100 if they were independent, and they are not: the same sentences, twice, in pairs.
- Each reader had all the sentences in one go. In the app each one is a call of its own, with the commands' prompt around it.
- The sentences are typed, not dictated: no misheard names.
- AC-13 (100 sentences through the app's own provider) is still to run, and waits for the owner's word.
