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

## 5. The paid part: speed, cost and other makers

**Nothing here has run. It waits for the owner's yes.** Invented text only. The prices were read on 22 December 2026 on the makers' own pages.

| Model | USD per million tokens, in / out | An hour of meeting | 35 hours, a month | Reasoning can be off | Why it is in |
| --- | --- | --- | --- | --- | --- |
| Claude Haiku 5.5 | 0.10 / 0.50 | 0.014 | 0.48 | Yes | The owner's credits; already in the app |
| GPT-6 Luna | 0.10 / 0.50 | 0.014 | 0.48 | Yes | Already in the app, the owner's choice for commands |
| Mistral 5 Nano (preview) | 0.105 / 0.30 | 0.010 | 0.35 | Not confirmed | Cheapest with a strict form for the answer |
| Qwen 3.8 Flash | 0.15 / 0.47 | 0.015 | 0.53 | Yes | A different family |
| gpt-oss-120b on Groq | 0.33 / 0.71 | 0.027 | 0.94 | No, low at least | Publishes about 500 tokens a second; Groq is in the app |
| Gemini 3.5 Flash-Lite | 0.30 / 2.50 | 0.061 | 2.15 | Not fully | In the app |
| Claude Sonnet 5.6 | 2 / 10 | 0.28 | 9.66 | No | The middle option |
| Claude Opus 5.6 | 4 / 20 | 0.55 | 19.32 | No | The ceiling |

The hour and the month are **estimates**: four parts an hour, 9,500 tokens in and 5,000 out each, reasoning included. How much each model
really writes is one of the things to measure. Left out: DeepSeek (its policy covers training on personal data, and no strict form), Grok and Terra (ten times dearer or
more), older or ending models.

| Step | What runs | Cost |
| --- | --- | --- |
| 1. Every model once | The 40 short documents and four long meetings (54 requests). Haiku and Luna at three reasoning levels | USD 2.70 |
| 2. Up to three finalists, twice more | The same, plus the set-ups with a check and with doubtful facts sent up | Up to USD 4.50 |
| 3. Answer and prepare | 60 questions and 30 meeting preparations: Haiku and Luna at two or three levels, Sonnet at two, Opus at one | USD 6.60 |
| **Total** | **About 14; hard stop at 20** | |

- **The request is the app's own**, streamed for the two jobs where he waits. For each: time to the first word and to the end, median and
  90th percentile, with date, hour and network. The set-ups take turns, so a slow minute at one maker does not fall on one model alone.
  90 requests make the 90th percentile rough.
- **The limit is 6 s to the first word at the 90th percentile**, lookup included. A set-up over it is out for answering and preparing.
- **Keys.** Anthropic, OpenAI and Groq are makers the app already uses. Mistral, Qwen and Gemini need one new key, OpenRouter, which passes requests on at
  the makers' prices plus 5.5% when buying credit. Speed through it is not the maker's own, so it is shown apart. Without that key those three drop out and the rest still stands.

## 6. What comes out

One table (set-up; each floor; facts found; found of the critical ones; first word and total time; cost per meeting and month) and a recommendation per
job, with the fallback for a user who has another maker's key. Then the owner's pilot, with only the one or two set-ups that won.

**What is thin.** The four long meetings have about 19 facts each, so with the short documents there are about 100 with a known answer.
That shows gaps of about 10 points most of the time, and not smaller ones. The real sources add more facts, but with a judge
instead of a key. The keys were written by the same model family that is being tested.

## 7. Changes after the first commit

None to the floors or the rules. Sections 5 to 7 were added after the first real group had started and before any result was seen.
