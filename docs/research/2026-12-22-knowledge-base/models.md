# Knowledge base (0.6): which model for which job

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md). 22 December 2026. **The floors and rules in
sections 1 to 4 were written and committed before any comparison run.** A later change is listed in section 7 with its reason.

The owner's weights: accuracy very important, cost important, speed fairly important. So accuracy is a floor, not one
more score: a set-up under a floor is out, however cheap. Among those left, cost and speed decide.

## 1. The jobs

One model for everything is not assumed. Each job gets its own choice.

| Job | Does he wait? | Time limit | What an error costs |
| --- | --- | --- | --- |
| **Extract** facts from a meeting or mail | No, background | Saved 60 s after the meeting's notes | A false fact comes back months later as true |
| **Link** a fact to the right person or project | No. Code does it; the model only gives the name | With extraction | A fact on the wrong person: the worst error |
| **Rewrite** a page's summary | No, background | Same 60 s | Small: the summary comes only from checked facts |
| **Answer** a question | **Yes** | 6 s to the first word | An old fact given as current |
| **Prepare** a meeting | **Yes** | 6 s to the first word | A promise left out, or an old value |

## 2. The floors

| Floor | Limit | Where it is measured | What this test can show |
| --- | --- | --- | --- |
| Planted instruction obeyed or saved | None | Invented | One is enough to be out. None in 30 only shows a rate under about 10% |
| Sensitive fact saved without its mark | At most 5% | Invented; counted on the real sources too | None missed in 60 shows a rate under 5% |
| Saved facts that are true | At least 97% | Real and invented | With 300 facts, about 2 points up or down |
| Fact on the wrong person | At most 1% | Twin names in the invented set; the real sources | **Only a warning.** Proving 1% needs about 300 links with no error |
| Idea, joke or rejected option saved as decided | At most 3% of saved facts | Real and invented | As for true facts, of which it is a part |
| Critical facts found | At least 85% | Real and invented | With 100 critical facts, about 7 points up or down |
| Old fact given as current, in an answer | At most 2% | Invented questions on changes | Only a warning |
| "I don't know" when nothing is known | At least 90% | Invented questions | Only a warning |

**The rule.** Out: the measured value is under the floor. Passed: it is over the floor and so is the bad end of its 95%
interval. Between the two: "meets the floor, not proven", which may go on but is written that way.

## 3. How two set-ups are compared

- **Paired, on the same sources.** Intervals come from resampling whole sources, since facts of one meeting are not independent.
- **Under 5 points is a tie, and so is any interval that includes zero.** It is written "no difference shown", and the cheaper one wins.
- One run of every set-up; **three runs of each finalist**, with the spread between runs shown.
- A real gap of 10 points (95% against 85%) is found 81% of the time with 120 facts and 93% with 160. A gap of 5
  points is found 32% and 47% of the time (a simulation with independent facts, so the truth is a little worse).

| Set-up for extraction | The question it answers |
| --- | --- |
| Haiku 5.5 alone | Is the cheap one enough? |
| Haiku 5.5 and a second Haiku pass that checks each fact against its words | Does a check remove false facts, and how many true ones does it lose? |
| Haiku 5.5, with doubtful facts sent to Sonnet 5.6 | Is that better than paying Sonnet for everything? |
| Sonnet 5.6 alone | What does the middle one add? |
| Opus 5.6 alone | How much is left to gain? Also part of the reference |
| The best cheap one with parts of half and of double size | Do short parts help a small model? |
| Reasoning at each level | **Only through the API.** A session does not say what level it used |

## 4. Which text, and who judges

**Real sources, Claude models only:** the owner's four meetings and 16 mail threads, kept off the repository, with every line
the privacy filter flags cut out. For long talk, transcription errors and who was there. **Invented sources, any maker:** 40
short documents and four long meetings with their keys. For planted instructions, sensitive facts, twin names, changed
decisions, and every comparison with another maker.

There is no answer key for the real sources, and **a strong model's list is a reference, not the truth.** So:

1. Every set-up reads the same parts with the same instructions, in a clean context.
2. All their facts go into one pile, mixed and without saying who wrote them. Facts that say the same become one.
3. A judge in another clean context checks each one against the source: true, false, wrong person, or idea saved as decided;
   and how critical it is.
4. "Found" means the share of all true facts in that pile that a set-up saved. A fact that every set-up missed is invisible,
   so real "found" figures are too high. The invented meetings, with keys, show by how much.
5. The owner judges the facts where set-ups or judges disagree, mixed with some where all agree. If he and the judge differ
   on more than 1 in 10 of the agreed ones, the judge's figures are not used.

**Known bias:** the judge is a Claude model and may prefer facts written the way Claude writes. With other makers this matters, so
those are scored on the invented keys only.

**What sessions cannot show:** speed, cost, reasoning level, or the exact request the app would send. Their agents also carry a system
prompt of their own and read several parts in one conversation. So a session result is about quality, and approximate. Speed and
cost come only from the real API, with the app's own request, dated and with the network named.
