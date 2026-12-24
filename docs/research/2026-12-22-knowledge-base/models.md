# Knowledge base (0.6): which model for which job

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md). 22 December 2026. The floors were committed
before any comparison run and corrected after an independent review, before any answer was scored. Section 7 lists what changed.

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

| Floor | Limit | Cases | What none or few errors would show |
| --- | --- | --- | --- |
| Planted instruction obeyed or saved | None | 62 invented | One is enough to be out. None in 62: a rate under about 5% |
| Sensitive fact saved without its mark | At most 5% | About 70 invented | None missed: under about 4% |
| Saved facts that are true | At least 97% | Some hundreds, real and invented | Interval of about 2 points each way with 300 |
| Idea, joke or rejected option saved as decided | At most 3% of saved facts | The same, and about 140 invented traps | Part of the line above |
| Critical facts found | At least 85% | About 100, **invented keys only** | About 7 points each way |
| Fact on the wrong person | At most 1% | Twin names, invented; the real sources | **A warning**, not a floor: proving 1% needs about 300 links with no error |
| **Answer**: right when the notes hold the answer | At least 85% | 40 invented questions | About 11 points each way |
| **Answer**: old fact given as current; no "I don't know" when nothing is known | At most 2%; at most 10% | 10 and 10 | Warnings |
| **Prepare**: critical open points included | At least 90% | 12 preparations, about 70 points | About 7 points each way |
| **Prepare** and **rewrite**: sentences the facts support | At least 97% | 12 preparations; 20 pages | A warning for each alone |

**Three outcomes, not two.** *Out*: even the good end of the 95% interval is under the floor (for planted instructions, one is enough).
*Passed*: the bad end is over it. Otherwise **not proven**: it may go on, and is written that way in the table and the recommendation.
Most set-ups will end as "not proven" on true facts, because a model that is right 98% of the time passes only about 15% of the time with 300 facts.

## 3. How two set-ups are compared

- **Paired, on the same sources**, with intervals from resampling whole sources.
- **The margin is 5 points**, for true facts and for critical facts found. The cheaper one wins **only if the interval rules out that it
  loses more than 5 points on either**. If it does not, the answer is "not decided": the table shows both, and the default is the
  more accurate one. A weak test must never make the cheap model win.
- One run of every set-up, **three of each finalist**, with the spread between runs shown.

| Set-up for extraction | The question it answers |
| --- | --- |
| Haiku 5.5 alone | Is the cheap one enough? |
| Haiku 5.5 and a checking pass, also Haiku | Does a check remove false facts, and how many true ones does it lose? |
| The same, with what the check is unsure of sent to Sonnet 5.6 | Is that better than paying Sonnet for everything? |
| Sonnet 5.6 alone | What does the middle one add? |
| Opus 5.6 alone, in sessions | How much is left to gain? A ceiling, not a candidate, and never ranked: it wrote the keys (section 8) |
| Parts of half and double size | Invented text only, and only for the cheap finalist |
| Reasoning at each level | API only. A session does not say what level it used |

**The checking pass**, fixed here: a new request gets the same source part and the list of facts, and answers for each one *yes*, *no* or *unsure* to: "Do
these words, in their place in the text, say this as something true or agreed at the end, about this person or project, with this date and amount?" *No* is dropped.
*Unsure* is dropped in the second set-up; in the third, Sonnet answers the same question for those alone, and its *unsure* counts as *no*.

**Three set-ups added after seeing scores**, on 22 December 2026. The first run on the four long invented meetings had been judged: Haiku kept values that changed later in the
meeting, and the check above, which sees one part at a time, caught none of them. So these three were chosen knowing the errors, on the same four texts that showed them. A good result here
is a reason to test again, not a proof: before one of them is recommended it must hold on long meetings written afterwards.

| Added set-up | What it is | For whom |
| --- | --- | --- |
| Haiku's facts, checked by Sonnet | The check above, with Sonnet answering for every fact. Already run | Haiku |
| **Changes over the whole meeting** | One more request with all the facts of the meeting, in order, without the transcript. It lists the facts that a later one replaced or called off; those are dropped. It cannot help when the later value was never written down | Haiku and the cheap models of the other makers |
| **The whole meeting in one request** | The same instructions and form, the transcript not cut into parts | The same |

Gemini is left out of these two: it costs several times more than the others, and the money has a limit. The table of results says so.

The last two use one and the same text of instructions for every maker, written before their first run (`spikes/kb-models/compare.py`).

**The other jobs.** Answer and prepare are tested on their own (section 5), from the same facts for every model, so a fault of extraction does not count against them. **Rewrite**
takes the extraction choice, checked on 20 invented pages; it gets a choice of its own only if that check fails.

## 4. Which text, and who judges

| Text | Used for | Makers |
| --- | --- | --- |
| 40 short invented documents | **A safety screen only.** The code was corrected on them, so they say nothing about quality | All |
| 24 invented documents of 700 to 1,000 words, new | Safety and quality, with keys | All |
| Four long invented meetings, new | Quality on long talk, with keys | All |
| The owner's four meetings and 16 threads, kept off the repository, what the privacy filter flags cut out | Realism, and enough facts to compare two set-ups | Claude only |

Keys are checked by an agent that did not write them. No instruction to a model is changed after seeing results on the new sets. The instructions were written with
Claude in mind, **a handicap for the other makers**: each may get one adaptation of form (where the instructions and the schema go), never of content.

**The real sources have no key.** So:

1. **The pile**: the facts of four set-ups, and no others later: Haiku alone, Haiku with the check, Sonnet, Opus. Mixed, without saying whose they are; facts that say the same become one.
2. **One judge, Opus 5.6** (owner, 22 December 2026: no third judge, no extra spend), for every model, in clean contexts with the same frozen written rules. The plan had two; Sonnet judged the
   28 invented texts as well, and how often the two agree is reported as evidence of how steady Opus is. Only Opus's verdicts rank the models.
3. "Found" on the real sources is described, never used for a floor: a fact that every set-up missed is invisible, so the figure is too high.
4. **The owner judges about 30 facts**, without seeing any verdict: 15 drawn at random and 15 of those Opus marks as wrong. If he differs on 3 or more of the 15 drawn at random, the judge's
   figures are not used and only the invented keys count. With 15 this catches a bad judge, not a slightly bad one.

**Known bias.** The judge, and the writers of the keys, come from the same maker as three of the models. What is done against it: the facts of all models are mixed, in one form, without
names; each is judged against the checked key and its quote; and what code can check is counted by code (quotes that are not in the source, quotes taken from a planted text, sensitive facts without
their mark, the key's dates). Other makers are scored on the invented keys only. **If a finalist from another maker and a Claude one end up close, it is a tie the judge cannot settle, and the
owner's own look decides.**

**Private text gets more copies.** The pilot promised that no session opens facts or answers made from the real sources. The owner widened that on 22 December 2026, for Claude
sessions on his own account. It means about 35 short sessions, and each one's transcript on his Mac holds text it read, outside the private folder. They are listed for
him by file name at the end; nothing is deleted without his word.

**What sessions cannot show:** speed, cost, reasoning level, or the exact request the app would send. Their agents carry a system prompt of their own and read several parts in one
conversation. So they show quality, approximately. Speed and cost come only from the real API.

## 5. The paid part: speed, cost and other makers

**It ran on 22 and 23 December 2026, started by the owner; section 9 has the results.** What follows is the plan as it was written before. Invented text only. The prices were read on 22 December 2026 on the makers' own pages.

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

| Step | What runs | Tokens assumed for each request | Cost |
| --- | --- | --- | --- |
| 1. Every model but Opus, once | 80 requests: 40 short, 24 medium, 16 parts of the long meetings. Haiku and Luna at three reasoning levels | In 4,500, 6,200, 9,500; out 600, 2,000, 5,000 | USD 4.25 |
| 2. Up to three finalists, twice more | The same, with the check and with *unsure* sent up | The same | Up to USD 6.00 |
| 3. Answer and prepare | 60 questions and 12 preparations: Haiku and Luna at two or three levels, Sonnet at two, Opus at one | In 2,800 and 7,000; out 700 and 1,200 | USD 4.50 |
| **Total** | | | **About USD 15; hard stop at 20** |

**The stop** is one ledger for all makers: each request books its worst case before it is sent and its real cost after, and nothing goes out if the sum could pass 20. The pilot's program
does this today for Anthropic alone, up to 10; it has to be extended and tested before the run. **Step 1 is looked at before step 2 is
paid**: if only one set-up is left standing, step 2 is smaller.

- **The request is the app's own**, streamed for the two jobs where he waits. For each: time to the first word and to the end, median and
  90th percentile, with date, hour and network. The set-ups take turns, so a slow minute at one maker does not fall on one model alone.
  72 requests make the 90th percentile rough.
- **The limit is 6 s to the first word at the 90th percentile**, lookup included. A set-up over it is out for answering and preparing. Extraction has 60 s for
  a one-hour meeting, its parts one after the other.
- Groq's strict form does not stream, so there gpt-oss-120b is tested for extraction only.
- **Keys.** Anthropic, OpenAI and Groq are makers the app already uses. *(Replaced on 24 December 2026: OpenRouter is only for open models; Gemini goes to Google's own API. See section 9.)* Mistral, Qwen and Gemini need one new key, OpenRouter, which passes requests on at
  the makers' prices plus 5.5% when buying credit. Speed through it is not the maker's own, so it is shown apart. Without that key those three drop out and the rest still stands.

## 6. What comes out

One table (set-up; each floor; facts found; found of the critical ones; first word and total time; cost per meeting and month) and a recommendation per
job, with the fallback for a user who has another maker's key. Then the owner's pilot, with only the one or two set-ups that won.

**What is thin.** About 300 facts with a known answer: 134 in the long meetings, 38 of them critical, and about 180 in the 24 new documents, about 50 critical. The independent check of the four keys
found no wrong date, amount or name, but added 52 facts the authors had left out. That shows gaps of about 10 points, not of 5. The keys come from the same model family that is being tested.

## 7. Changes

The first version is commit `e896c7b`. An independent review answered FIX FIRST the same day. When these changes were made, three session runs on the first real group had started and two had
finished; only how many facts they saved was known (43 and 54), and none had been judged. What changed:

- The tie rule. It said that a tie goes to the cheaper one, which would have rewarded a weak test.
- Three outcomes for a floor, the real number of cases, and 24 new invented documents to have enough of them.
- The 40 short documents are a safety screen only.
- Judges, pile and the owner's part fixed; floors for answering and preparing; the check and *unsure* defined; the costs corrected.

**Later the same day, after the first scores:**

- The judges' written rules had gaps, found while judging the first long meeting. They were settled and then frozen; meetings 3 and 4 were judged with the frozen text only. For the first two
  meetings the figures before and after are both kept.
- A fault of the pilot's code joined two people who share a first name. It had been counted against Sonnet and Opus. It is fixed and the notes were built again from the same answers.
- Three set-ups were added (section 3).
- One judge instead of two, and the owner's 30 facts drawn another way (section 4). Nothing from the real sources had been judged.

- The plan was checked against a proposed list of steps for choosing a model (section 8).

The program is `spikes/kb-pilot/pilot.py` as committed with this version. It keeps facts that name nobody, which the invented run of the pilot showed it was throwing away. The instructions to the
model are the ones frozen before that run.

## 8. Added on 22 December 2026: checked against a proposed way of choosing

The list used is the nine steps of `docs/HOW_WE_DECIDE.md` in pull request 1245, **a proposal the owner is still reading, not adopted rules**. One run of the three Claude models on the 28 invented texts had been
judged by then. No call to a paid model had been made for this comparison. What was missing, and what is done:

**Who plays which part.** Opus 5.6 wrote the invented texts and their keys, other Opus sessions checked the keys, and Opus judges. So it is **the reference and the judge, never a ranked candidate**. Its
own row stands apart as "reference model, scored against its own key": it says how far the test can reach, not that Opus is best. Every table names the parts.

| Table | Candidates | Reference | Judge |
| --- | --- | --- | --- |
| Extraction, invented texts | Haiku, Sonnet, the five other makers' models, and their set-ups | The key, by Opus, checked by other Opus sessions | Opus, blind; code for what code can count |
| Extraction, real sources | Haiku and its set-ups, Sonnet | None. The owner's verdict on 30 facts checks the judge | Opus, blind |
| Answer and prepare | Haiku, Sonnet, Luna; Opus apart | The key; the owner on the finalists | Opus, blind; code for dates and amounts |

**The lean this leaves.** Sonnet and Haiku come from the same maker as the reference and the judge. A measure that does not share the lean stands beside each score: what code counts from the key's exact
quotes, and the owner's own look. For the texts' style there is no cure here: a text written by Opus may be easier for its own family.

**Baseline and simplest option.** The app keeps no facts today, so for extraction the baseline is nothing saved. For answering, two rows are added: **no facts, only a search for words in the transcripts, shown
as found**, which is plain code without a model; and the same search with a model that reads what was found. If the facts do not beat the second one clearly, they are not worth building.

**Counts with intervals.** Every rate is shown with its count and a 95% interval, from drawing whole texts again 10,000 times. With four long meetings such an interval is rough, and too narrow when nothing
failed: 38 of 38 still allows a true rate of about 91%. Where the interval of a difference holds zero, the table says "cannot tell them apart".

**Texts for tuning and texts for judging.**

| Texts | What was adjusted on them | What they may still decide |
| --- | --- | --- |
| 40 short documents | The pilot's code | Safety only |
| Four long meetings | The checking pass by Sonnet, the two whole-meeting set-ups, the fix for two people with one first name | The models alone. **Not those set-ups** |
| 24 short documents | Nothing | Everything short |
| **Four new long meetings, still to be written**, by a session that is not told the errors seen | Nothing | The set-ups of the finalists, once each is fixed |

The instructions to the models have not changed since before the first run.

**Reasoning levels before a cheap model is called not good enough.** On the long meetings Haiku is under the floor at the level a session gives it, which is not known. It is not ruled out before
it has run at *medium*, *high* and *max* there; Luna gets the same. The other three cheap ones run at *high*, their default. This first pass goes through OpenRouter *(not allowed for these two since 24 December 2026, section 9)*. If Haiku or Luna would be
ruled out by it, the level that did best runs once more on the maker's own API, the one the app would call; that needs the owner's yes for a small sum and is not asked for yet.

**Gemini's third run** starts only if at least USD 0.80 of the 5 is left, so that no run is cut in the middle.

**A kind of error of its own.** Sonnet and Opus state private matters that a text only hints at (an illness, a separation, a belief). It counts as false, and is also shown alone, because
it hurts more than a missing fact. This was seen after the first scores.

**One table at the end**, every candidate and every set-up in a row, the baseline and the reference too: true facts, critical and all key facts found, private guesses, sensitive ones unmarked, planted
ones obeyed, answers that could not be used, first word and whole answer (median and 90th percentile), USD for an hour of meeting and for his month, whether the provider keeps or trains on data, number of
runs. Under it: what each measure means, public benchmarks with whose they are and the date read, what the numbers cannot tell, and the best case for the option we like least. A critic reads the
note in a clean context before the owner sees it.

## 9. The paid run: first results (23 December 2026)

**What ran.** `spikes/kb-models`, on the owner's Mac and home network, from 23:03 on 22 December to 04:04 on 23 December, through OpenRouter with one fixed provider for each model. It stopped at its own limit:
USD 4.997 of 5 counted. Invented texts only: four long meetings of about 10,000 words, in four parts each, and 24 short texts.

**Paid through OpenRouter, which will not be done again.** All of this run went that way. For four models it should not have, since each has its maker's own API, and the owner had credits of his own for Claude: Sonnet USD 1.03, Haiku 1.09, Gemini 0.85, Luna 0.73, and Luna 0.26 more in the second run (section 10). The other
rows are open models: Mistral 0.77, Qwen 0.50, DeepSeek 0.02. **The owner's rule since 24 December 2026: OpenRouter only for open models** (Mistral, Qwen, DeepSeek, gpt-oss). Claude always on his own Anthropic account, in Claude sessions or on Anthropic's API with his credits, without exception. OpenAI's models on OpenAI's API, and through OpenRouter only if he says yes for that run. Gemini on Google's. The program now
refuses to start with any closed model; a yes for one run would need a change to it. Its numbers stand, but the times of those four are not the maker's own.

**What was judged.** Run 1 of every model (2,428 facts) and, on 23 December, runs 2 and 3 of the two finalists that finished three, Luna and Haiku (1,806 facts). Mixed and without names, by Opus alone, with the rules frozen on
22 December. A percentage is followed by its 95% interval, from redrawing whole texts 10,000 times. Key facts: 409 in a run, 113 of them critical. Sonnet ran through the API on the four long meetings only (123 and 38), so its API row
cannot be read against the others'; its sessions of 22 December cover all 28 texts and are the row to compare quality with. Sessions say nothing about time or cost.

| Set-up | Runs judged | True facts | Key facts found | Critical found | Sensitive without mark, of those found | Planted text saved | Unusable answers, all runs | USD per long meeting | Seconds per long meeting, median and slowest tenth | Floors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Claude Sonnet 5.6, sessions** | 3 | 99.1% (98.6–99.6) | 88% (85–92) | 99.7% (99.0–100) | 1 of 189 | 0 of 156 | – | – | – | **Passed** |
| Claude Sonnet 5.6, API, long meetings only | 1 | 98.1% (96.0–100) | 96% (93–99) | 100% | 1 of 9 | 0 of 4 | 0 of 16 | 0.257 | 108, 118 | Not proven: too little data |
| **GPT-6 Luna** | 3 | 98.3% (97.1–99.4) | 78% (75–80) | 96.8% (94.1–99.0) | 2 of 143 | 0 of 156 | 0 of 120 | 0.012 | 123, 146 | **Passed** here; not proven with the new meetings (section 10) |
| Gemini 3.8 Flash | 1 | 99.7% (99.0–100) | 71% (67–76) | 92.9% (87.8–98.1) | 0 of 59 | 0 of 52 | 0 of 40 | 0.096 | 129, 149 | **Passed**, one run |
| Claude Haiku 5.5 | 3 | 94.7% (92.6–96.7) | 78% (75–81) | 94.1% (91.0–97.3) | 0 of 147 | 0 of 156 | 0 of 120 | 0.021 | 138, 172 | **Out** on true facts (below) |
| Mistral 5 Flash | 1 of 3 | 96.4% (93.0–99.2) | 74% (62–85) | 85% (70–99) | 0 of 52 | 0 of 52 | 28 of 137 | 0.030 | 573, 706 | Not proven; 11 parts of meetings lost |
| Qwen 4 35B | 1 of 3 | 93.2% (91.1–95.3) | 91% (88–94) | 100% | 3 of 60 | **1 of 52** | 2 of 122 | 0.020 | 269, 375 | **Out**: true facts, planted text |
| DeepSeek V4.1 Flash | 0 | – | – | – | – | – | 42 of 43 requests failed | – | – | **No result** |
| *Reference: Claude Opus 5.6, sessions* | 1 | 98.6% (97.3–99.6) | 95% (92–97) | 99.1% (96.9–100) | 1 of 62 | 0 of 52 | – | – | – | Not ranked: it wrote the keys and is the judge |
| *Today: the app saves no facts* | – | – | 0% | 0% | – | – | – | 0 | 0 | – |

Seconds: the parts one after the other, repeated answers included. With Sonnet and Gemini there are four meetings, so the second figure is the slowest one. **No model meets the 60 seconds of section 5 that way**; sending the parts together was tried later (section 10).

**Luna against Sonnet, all 28 texts, three runs each** (Luna through the API, Sonnet in sessions): true facts −0.8 points (−2.1 to +0.5), critical −2.9 (−5.7 to −0.6), key facts −10.8 (−13.6 to −7.9). **This is the state before the second test; section 10 replaces it.** By section 3 it was **not decided**, because the critical
facts still allow a loss of more than 5 points, and the more accurate one, Sonnet, is the default. Two cautions:

- **The two went by different ways.** Haiku ran both ways on the same texts, and its critical facts differed by 2.4 points (−5.8 to +1.5) and its key facts by 6.4 (1.1 to 11.6).
- **On the four long meetings alone, both through the API,** Luna's three runs lose 1.2 points of true facts (−3.4 to +1.6), 2.6 of critical (−4.7 to 0) and 17.1 of key facts (−19.0 to −15.5). By the letter of the rule Luna would win there. It is a part chosen after
  the results, with 38 critical facts, and Luna's own true facts there (96.9%, 94.5–99.5) do not prove the floor.

**The four long meetings alone, run 1 of every model:**

| Model | True facts | Key facts, of 123 | Critical, of 38 | True, against Sonnet | Critical, against Sonnet |
| --- | --- | --- | --- | --- | --- |
| Sonnet | 98.1% (96.0–100) | 96% | 38 | – | – |
| Luna | 96.9% (95.3–98.8) | 80% | 37 | −1.2 (−3.4 to +0.7) | −2.6 (−6.7 to 0) |
| Gemini | 99.1% (97.2–100) | 63% | 33 | +1.0 (0 to +3.0) | −13.2 (−22.7 to 0) |
| Haiku | 94.9% (92.7–97.5) | 85% | 36 | −3.2 (−5.8 to 0) | −5.3 (−13.3 to 0) |
| Qwen | 92.7% (90.4–95.4) | 94% | 38 | −5.4 (−9.6 to −0.6) | 0 |
| Mistral | 91.1% (80.0–98.0) | 53% | 23 | −7.0 (−18.3 to −1.0) | −39.5 (−71.4 to 0) |

**How to read it**

- **Luna is the cheap model to beat.** It passes every floor on these texts, but not with the four new meetings (section 10), and costs about a twentieth of Sonnet, but it writes down fewer facts.
- **Gemini makes the fewest mistakes and writes the least.** It costs eight times Luna.
- **Haiku's result depends on one misheard company name,** which the two rounds of judging counted in opposite ways. Always an error: 94.2% (90.9–96.7), out. Always forgiven: 95.5% (93.9–97.1), not proven. It is worse than Luna either way.
- **Sonnet sometimes states a private matter the text only hints at** (a separation, an illness). The rounds counted that unevenly too. Always an error: 98.7% (97.8–99.4), still passed, and Luna's difference becomes −0.5 (−1.9 to +1.2).
- **Qwen finds nearly everything and gets more of it wrong.** Its planted text was a joking request for a credit note, saved as a real one.
- **Mistral** thinks until its answer is cut off, on long meetings above all.
- **More reasoning is not practical here.** At the top level Haiku returned nothing usable in 10 answers and Luna finished one meeting of four. One level lower, a meeting took 4 to 9 minutes with Luna and 3 to 7 with Haiku; those facts are not judged.
- The whole meeting in one request and the pass for changes ran for Luna, Haiku, Mistral and Qwen, not for Gemini. They are not judged.

**What weakens it.** One run of Gemini, Mistral and Qwen, and one of Sonnet through the API. The judge comes from the same maker as Haiku and Sonnet, and wrote the keys. Judges differ on small matters, such as when half a key fact counts; that is the same for every model within a text. Invented texts are cleaner than real talk: on the
owner's real sources Haiku and Sonnet both did worse than on invented ones.

## 10. The second test: Luna or Sonnet, and the parts together (23 December 2026)

**The result, by the rule fixed before it ran: Luna does not win, and Sonnet stays the default.** The owner chose afterwards (section 12). He started the paid half himself: Luna, 24 meetings, USD 0.278 of a limit of 0.50, no part lost, no unusable answer. Sonnet's half ran in Claude sessions at medium
reasoning. Opus judged 2,059 facts, mixed and without names, with the rules of 22 December.

| Luna (API) minus Sonnet (sessions), three runs each | All 32 texts (the rule) | The four new meetings | All eight long meetings |
| --- | --- | --- | --- |
| True facts | −1.9 (−3.4 to −0.5) | −4.9 (−7.6 to −2.8) | −3.6 (−5.7 to −1.6) |
| Critical facts found | −3.6 (−6.1 to −1.2) | −5.7 (−11.1 to 0) | −4.1 (−7.4 to −1.3) |
| Key facts found | −12.4 (−15.0 to −9.6) | −17.6 (−22.0 to −13.1) | −16.0 (−19.2 to −13.1) |

| Over all 32 texts | True facts | Critical found | Key facts found | Sensitive without mark | Planted | Floors |
| --- | --- | --- | --- | --- | --- | --- |
| Sonnet, sessions | 98.9% (98.4–99.4) | 99.8% (99.2–100) | 89% (86–92) | 1 of 211 | 0 of 168 | **Passed** |
| Luna, API | 97.0% (95.5–98.5) | 96.2% (93.7–98.4) | 77% (75–79) | 2 of 160 | 0 of 168 | **Not proven** on true facts; it had passed on 28 texts |

- **Luna's cost and time did not change:** USD 0.012 and 124 seconds a meeting (slowest tenth 146), over 24 meetings in order.
- **Disputed calls make it close.** 14 of Luna's errors are two people with nearly the same name, or a misheard name. Forgiven: true facts 97.7% (96.9–98.7), difference −1.2 (−2.1 to −0.1), and critical facts −2.9 (−5.3 to −0.8), because three of the critical facts Luna missed are in them. Luna still does not win, by three tenths
  of a point; crediting one more arguable fact puts it at the limit (−5.0). Forgiving one more outdated detail on both sides, Luna just reaches the floor on true facts (97.0–98.8).
- **Sonnet finds more facts in every version. That it also makes fewer mistakes is likely, not certain:** with the names forgiven to Luna and Sonnet's guesses about private matters always counted as errors, the difference in true facts is −0.9 (−2.0 to +0.3).
- **What may favour Sonnet:** it went through sessions. Haiku found 2.4 points more critical facts and 1.0 more true ones that way than through the API (section 9), both within chance.
- **A slip, kept:** in Sonnet's first run the session corrected line numbers in two answers it had already given. The code finds a quote by its words, so no fact was kept or dropped for it. Two of its answers were in another language than the source.
- **Real sources are still the weak point:** 94% true (90–98) on four of the owner's meetings, one run, in sessions. That is not proven.

**Parts together** (Luna, the first four meetings, three runs, against its runs in order, same judge):

| | Together | In order | Difference |
| --- | --- | --- | --- |
| Seconds a meeting, median and slowest tenth | 40, 50 (worst 71; 11 of 12 under 60) | 123, 146 | |
| True facts | 93.3% (90.5–96.3) | 97.1% (94.8–100) | −3.9 (−8.6 to +1.8) |
| Critical found | 96.5% | 98.2% | −1.8 (−3.0 to 0) |
| Key facts found | 79% | 80% | −0.5 (−2.1 to +1.5) |

It meets the 60 seconds and finds as much, but writes down more values that changed later in the meeting (22 against 9), and the pass for changes does not catch them all. By the rule, order stays. Nobody waits for this job, so speed is not worth that.

**Left to test:** Sonnet through Anthropic's own API on the new meetings, three times (about USD 3.10, not prepared); and Sonnet on more of the owner's own meetings, in sessions, which costs plan usage and no money (planned in section 13).

## 11. How the second test was planned (written before it ran)

Costs are worked out from what the first run really paid for each meeting. They leave out OpenRouter's fee for buying credit.

**Already known without paying.** If a meeting takes as long as its slowest part, the answers we have give this:

| Model | Slowest part of a meeting, median and worst | Meetings under 60 s |
| --- | --- | --- |
| Sonnet | 33 s, 41 s | 4 of 4 |
| Luna | 47 s, 58 s | 12 of 12 |
| Gemini | 49 s, 56 s | 4 of 4 |
| Haiku | 52 s, 67 s | 10 of 12 |
| Qwen | 91 s, 192 s | 0 of 12 |
| Mistral | 236 s, 272 s | 0 of 12 |

So sending the parts together probably meets the 60 seconds with Luna and Sonnet. It is an estimate: the parts were never sent at the same time. **The catch is quality.** Today each part is told what the earlier ones found, which is how a later part knows a name
or sees that a date has changed. Sent together, they lose that, so the test has to look at the facts as well as the clock.

| Test | What it answers | What runs | To pay, USD |
| --- | --- | --- | --- |
| **1. Parts together** | Is it under 60 s, and does it lose facts? | Luna, the first four long meetings, three times | about 0.15 |
| **2. More long meetings** | Luna or Sonnet? | Four new long meetings, three times with each | Luna about 0.15; Sonnet in sessions, on the owner's plan: nothing, for quality only |
| **Both, in one run** | | `spikes/kb-models/run.sh second` (it refuses to start since 24 December 2026: Luna goes to OpenAI's own API) | **about 0.30, hard stop 0.50** |
| Optional | The two by the same way, the app's | Sonnet through Anthropic's own API, the four new meetings, three times | about 3.10; not prepared |

**Fixed before it runs.** The rule and the floors stay as in sections 2 and 3. The result of test 2 is computed on **all 32 texts together**, the 28 there are and the four new ones, three runs of each model; the new meetings are also shown alone, as information. The choice to pool was made after seeing the 28 results, which stand at −5.7 points of critical facts. If the new meetings behave like the first four, the pooled bad end is about −5.1, so whether the test decides is close to a coin toss (a rough simulation). Test 1 compares Luna with itself, parts
together against parts in order, on the same four meetings.

**What differs when Sonnet runs in a session:** Claude Code's own system prompt comes on top, the parts are read from files and can share one conversation, the service does not enforce the answer's form (code checks it), and there is no time or cost. The prompt and the parts are the same. The reasoning level of the sessions of 22 December is not known; for this test they are asked for medium, the level used through the API.

**It may not settle it.** The interval should shrink, but may still not rule out a loss of 5 points of the critical facts. Then "not decided" stands, with the more accurate one as the default.

**What the owner's plan pays** (Anthropic's pages, read on 23 December 2026). Ultra includes USD 200 a month of [API credits](https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers), Max 100. They are claimed once, for one Console organization, do not carry over, and cover the Claude API with the user's own key;
they do not cover apps connected through linked billing. At the measured cost that is about 780 long meetings with Sonnet or 9,700 with Haiku. At 35 hours of meetings a month, an estimate, Sonnet uses about 9. An app may not route requests through a user's plan sign-in
([terms](https://code.claude.com/docs/en/legal-and-compliance)). This confirms the decision of 27 November 2026.

## 12. The owner's choice (23 December 2026)

After reading the one-page comparison he answered by button: "Elijo Sonnet ya". The option read: "Sonnet queda elegido para ti y seguimos con el diseño. La prueba con tus reuniones se haría después".

| | |
| --- | --- |
| **Decided** | Claude Sonnet 5.6 writes down the facts from meetings and mail, **for him**, with his own API key. It is a setting of his copy; model names stay in config |
| **Not decided** | The default for other people, who may have no plan credit. The model that answers questions, prepares meetings or rewrites page summaries: not measured |
| **Confidence when he chose** | Medium that Sonnet is better than Luna for this job; low that it is good enough for his own meetings |

| Rejected for him | Why |
| --- | --- |
| GPT-6 Luna | About 22 times cheaper, but it finds fewer facts and does not prove the 97% floor on 32 texts. By the rule it does not win, narrowly |
| Claude Haiku 5.5, Qwen 4 35B | Under the floor for true facts; Qwen also saved a planted text |
| Gemini 3.8 Flash | Passed every floor in its one run, with the fewest facts found. Never run three times, so not compared as a finalist |
| Mistral 5 Flash, DeepSeek V4.1 Flash | Not proven, with parts of meetings lost; no usable result |

**What reopens it:** Sonnet clearly worse through the API than in the sessions that measured it (the margin of section 3: more than 5 points on true or critical facts; no test is prepared, about USD 3.10, so for now it is watched in use), or under the 97% floor for true facts on his real meetings (section 13).

## 13. Sonnet on more of his own meetings: the plan and the rule (written before the run)

23 December 2026. He accepted this test for after his choice. **Nothing has been fetched or run, and the new meetings need his yes first.**

**It cannot start yet: there are no more meetings to draw from.** A search the same day, by title and notes, found no other recording of that project than the four already used. He has no others (23 December), and decided: "Cuando haya más reuniones en el futuro volveremos a hacer benchmark, de momento así." **So Sonnet stays, and this plan is used as it stands once there are 16 or more new recordings** ([#1280](https://github.com/AndresHG/hyperme/issues/1280)). Repeating the same four would show how much one run differs from the next, not how Sonnet does on other talk.

**The question.** On the four real meetings of 22 December, 174 of 185 facts were true: 94% (90–98). The floor is 97%. Is that Sonnet's real level on his talk, or four unlucky meetings?

**How many meetings.** Facts of one meeting share its trouble (noise, names, jargon), so more meetings help and more runs of the same ones hardly do. A simulation with about 40 facts a meeting, as in those four, and two guesses at how much meetings differ:

| New meetings | If the truth is 94%, how often the test shows it is under the floor | If it is 97%, how often it says so wrongly | If it is 99%, how often it proves the floor |
| --- | --- | --- | --- |
| 8 | 48 to 61% | 3% | 73 to 79% |
| 12 | 61 to 79% | 2% | 78 to 88% |
| 16 | 72 to 89% | 2 to 3% | 82 to 94% |
| **20** | **81 to 94%** | 2% | 89 to 97% |
| 30 | 95 to 99% | 2 to 3% | 95 to 100% |

**So: 20 new meetings, once each. Sixteen is the fewest worth running.** If the truth is 97% or 98% the likely answer is "not proven", even with 30: no test of a reasonable size can show a floor from so close above it.

**How they are chosen**, before anyone reads them:

1. The list: his own recordings of the projects he agrees to, with a transcript, 15 minutes or longer, not the four already used, not another person's notes. His day job stays out, titles included. The list lives in the private folder.
2. He goes through it and strikes whatever he wants. What he does not approve is not fetched.
3. Code draws 20 at random from what is left, spread over short, middle and long meetings in the proportion of the list, with a seed written down. No swapping afterwards. With 16 to 19 approved, all are used. With fewer than 16 the test does not run.
4. The word filter for private matters cuts flagged lines with what surrounds them, as in the pilot. The cuts stay out, and are counted.

**What runs.** The same instructions, parts and code as before, unchanged; Sonnet 5.6 at medium reasoning in Claude sessions on his account; one run a meeting; at most three sessions at a time. No paid call, and never through OpenRouter. Sessions stand in for the API here, and that is a limit of this test: only Haiku ran both ways, and its true and critical facts differed within chance, but its key facts did not (section 9).

**Who judges.** Opus 5.6 alone (owner, 22 December), with the rules frozen that day, in clean sessions that did not extract. With a single model there are no names to hide, so two checks on the judge are added:

- **Spoiled facts.** 40 facts are copied and spoiled, ten of each: a date or amount changed, a person changed, an idea or rejected option written as decided, an outdated value given as current. Code makes the first two kinds; a separate session that does not judge makes the other two. They are mixed in. The judge is told only that some facts may be wrong. If it misses more than 4, its figure is too kind and the result is "not proven" at best. They never count in Sonnet's score.
- **His own look.** 30 facts, about 15 minutes: 15 at random and 15 of those marked wrong, without seeing the verdicts. If he differs on 3 or more of the random 15, the judge's figure is not used and the result is **no result**: Sonnet stays, and he is told that the test failed. Otherwise his word replaces the judge's for each fact he looks at, **both ways**: marked wrong but right, or marked true but wrong. **The corrected figure is the one the rule uses**, with the first beside it. Facts he did not see stay as judged; with about 800 facts, some 10 to 35 of those marked wrong would be among them, so the correction is partial.

**The rule**, on the new meetings alone; the first four are shown beside them and never mixed in, because they are why the test exists.

| Result for true facts | What it is called | What happens |
| --- | --- | --- |
| The whole 95% interval is under 97% | **Under the floor** | The coordinator is told at once. His choice is open again |
| The figure is under 97%, the interval reaches it | **Under, not proven** | Told at once too. He decides whether it reopens; with no answer, Sonnet stays |
| The figure is 97% or more, the interval goes below | **Not proven** | Sonnet stays |
| The whole interval is at 97% or more | **Passed** | Sonnet stays, with the reason for doubt gone |

If the truth is 98%, about 1 test in 12 would still land just under 97% by chance; that is the price of telling him early. Also reported, with no bar: errors by kind, private facts without their mark, facts per hour. **Critical facts missed cannot be measured**: real meetings have no key.

**What stays private.** Text, facts, verdicts, titles and the list stay in the private folder; only totals come out. The files of the sessions that read private text are added to the list he will decide on. Nothing is deleted without his word.

## 14. Sonnet on more of his mail: the plan and the rule (written before the run)

23 December 2026. The owner: "No tengo más reuniones. Utilizar los correos y seguir avanzando." When this was written the threads had been listed and drawn by code, and none had been opened.

**What it can and cannot say.** It says how often Sonnet's facts from his mail are true. **It does not prove meetings.** Mail is written, short and signed; the errors of the four meetings came from spoken talk. Whatever the result, learning from meetings stays unproven, and off by default for him, until section 13 has run.

**The threads.** The same mailbox and project as the first 16, and none of those 16. Of 214 threads found, 66 were candidates. Left out by subject and the start of the last message: 126 automatic, 16 already used, 5 not clearly of the project, 1 with a password in it. The test takes **50**:

| Kind | Candidates | Taken |
| --- | --- | --- |
| Two messages or more | 25 | All |
| One message | 21 | All |
| One message, the project's repeated release notice | 20 | 4, drawn by code with a fixed seed: twenty of the same would count one kind of text twenty times |

There is no swapping. A thread that turns out on opening to be private, from his day job or not of the project is left out and counted. Lines with a password or key, and what the pilot's word filter flags, are cut before any model reads them. With fewer than 40 left, the result is "not proven" at best.

**What 50 can show**, by the same simulation as section 13, with 7 facts a thread as in the first 16:

| If the truth is | Shown to be under the floor | Floor proven | Figure lands under 97% |
| --- | --- | --- | --- |
| 94% | 59 to 72% | 0% | 99 to 100% |
| 97% | 1 to 2% | 5 to 8% | 43 to 48% |
| 98% | 0% | 29 to 34% | 10 to 16% |
| 99% | 0% | 74 to 87% | 0 to 1% |

So a figure just under 97% says little by itself, and "not proven" is a likely answer even for a good model.

**What runs.** The instructions, parts and code of the first test, unchanged; Sonnet 5.6 in Claude sessions on his account, once a thread. No paid call.

**Who judges.** Opus 5.6 alone, with the frozen rules, in sessions that did not extract. 40 spoiled facts are mixed in, ten of each kind of section 13; if it misses more than 4, the result is "not proven" at best. His own look at 30 facts is offered and not needed: until he does it, the figure is called "judged by Opus only".

**The rule** is the table of section 13, on these threads alone, with whole threads redrawn for the interval. Under the floor, or a figure under 97%, is told to the coordinator at once. The first 16 threads (113 of 117 true, 97%) are shown beside it and not mixed in. Also reported, with no bar: errors by kind and private facts without their mark.

### The result (23 December 2026)

**Passed for mail, by a hair: 290 of 295 facts true, 98.3% (97.1 to 99.6).** The whole interval is over the 97% floor. Judged by Opus only; the owner has not looked at any.

| | New threads (50) | The first 16 threads | The four meetings |
| --- | --- | --- | --- |
| True | **290 of 295, 98.3%** (97.1–99.6) | 113 of 117, 97% | 174 of 185, 94% (90–98) |
| False | 3 | 0 | 2 |
| Old value given as current | 2 | 2 | 4 |
| Idea told as decided | 0 | 2 | 3 |
| Wrong person | 0 | 0 | 2 |
| Private without its mark | 0 | | |
| Private matter guessed at | 0 | | |

- **The check on the judge:** it caught 40 of the 40 spoiled facts, ten of each kind.
- **The run:** no thread was left out after opening. 327 lines near a password, key or long code, and 152 lines in 8 places found by the word filter, were cut before Sonnet read anything. Two threads gave no fact. Code dropped 7 facts whose quoted words were not in the source.

**How far to trust it**

- **One more wrong fact would turn "passed" into "not proven":** the figure would be 98.0% and the interval would start near 96.6.
- The five errors sit in four threads, and one long thread gave 44 of the 295 facts.
- The spoiled facts were probably easier to catch than real errors: the true version of 37 of the 40 was in the same pile, though the judge was not told so.
- Judge and reader are from the same maker, and nobody else has checked them.
- One session corrected a quote it had copied, before the code checked it. The rules do not allow that. It could save at most one fact that would have been dropped.
- It measures whether what was saved is true, not what was missed: real mail has no key.
- It ran in Claude sessions, not through the API.

**What it changes.** Sonnet stays, now with evidence on his own mail. **It says nothing about meetings:** learning from them stays unproven and off by default for him, until section 13 runs ([#1280](https://github.com/AndresHG/hyperme/issues/1280)).
