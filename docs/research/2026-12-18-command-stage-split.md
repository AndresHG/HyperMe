# How to split command stages 2 and 3, and which model runs commands

**Date:** 18 December 2026. **Issue:** [#1037](https://github.com/AndresHG/hyperme/issues/1037)
(feedback item 48). **Status:** research; the recommendation waits for the owner. Groq gpt-oss-20b is not measured yet.
**Spec it feeds:** [`specs/1037-commands-model/spec.md`](../../specs/1037-commands-model/spec.md).

## The question

A voice command that no keyword row decides goes through two models today. Stage 2, the
classifier, runs on the cleanup model (Groq gpt-oss-20b by default). It names a row. Stage 3, on
the Commands model, fills that row's tool. The owner, on 17 December 2026, asked for commands on
a model of their own, set in an advanced section, with a good default that an algorithm picks.
He asked to measure three ways to split the work:

- **a, joined:** stages 2 and 3 in one call. The Commands model is offered every row's tools
  at once.
- **b, same model:** two calls, both on the Commands model.
- **c, Decisions:** stage 2 on OpenAI's Decisions API, stage 3 on the Commands model.

He doubted c.

## How it was measured

- `flowbench --split` (`spikes/flowbench/src/split.rs`) runs each setup through the app's own
  `Stages` (stage 1 keywords, stage 2, stage 3, the same prompts and tool schemas). It uses the
  bench's command cases: 113 synthetic cases, 74 of which stage 1 leaves to stage 2. They are in
  English and Spanish and cover tasks, the calendar, tickets, mail and dictation that only looks
  like a command. The world is `stage2::owner_world()`: GitHub connected and a Google calendar
  with write access.
- **Joined** is built with no change to `Stages`: one extra keyword row, with no words, offers the
  union of every offered row's tools. A stand-in classifier always names that row, so stage 3 is
  offered every tool at once.
- **Right** is the right tool, plus the right count and day for tasks. A blind Opus 5.5 judge
  (`judge/fields_judge.py`) scores the other fields of every distinct answer with the right
  tool, from 1 to 5, and says whether a person would accept it.
- Run 1 covers all 113 cases. Runs 2 and 3 cover only the 74 stage 2 cases, because stage 1's
  answer does not change. Setups take turns going first. Connections are opened before the run.
  Retryable errors are asked again (5 s, then 15 s) and counted.
- Cost is list price over the tokens the providers reported, for stage 2 and stage 3. Cached
  input is priced in full, so the figure is an upper bound.
- The deadline is spec 27's 4000 ms from key release to the card. "Over deadline" counts
  answers whose stages 2 and 3, plus 200 ms of speech, pass it.
- No test or CI step calls a paid API. Each paid run was approved by the owner, with a USD 5 cap
  (18 December 2026).

## Morning sitting: 18 December 2026, 10:04 CET (commit ab75a41)

MacBook Pro (M1 Pro, 16 GB), Wi-Fi. The Haiku and Luna rows ran as two processes at the same
time. Pace was 1.5 s between cases. Groq was not used (see "Groq gpt-oss-20b: not measured"). There are 74 cases left to stage 2, run three times, so
222 answers per setup.

### Haiku 5.5 (effort low) as the Commands model

| Option | Right (of 222) | Pasted as dictation | Wrong tool | Right fields (count, day) | Stage 2 p50 / p90 | Stages 2+3 p50 / p90 | Over deadline | USD per 1,000 | English | Spanish | Tools offered p50 | Tokens in / out |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| a, joined | **221** | 1 | 0 | 30/30 | none | **1271** / **2034** | **0** | 0.381 | 108/108 | 113/114 | 9 | 2854 / 190 |
| b, same model | 217 | 5 | 0 | 28/28 | 554 / 726 | 1837 / 2876 | 2 | **0.239** | 103/108 | 114/114 | 4 | 1397 / 198 |
| c, Decisions | **222** | 0 | 0 | 30/30 | 237 / 302 | 1480 / 2458 | 1 | 0.242 | 108/108 | 114/114 | 4 | 1428 / 199 |

Run 1 over all 113 cases: a 112, b 111, c 113.

Misses:
- a: es-r-3 once.
- b: en-add-14 twice, en-r-18 three times. Each was a real command pasted as dictation.

### GPT-6 Luna (effort none) as the Commands model

| Option | Right (of 222) | Pasted as dictation | Wrong tool | Right fields (count, day) | Stage 2 p50 / p90 | Stages 2+3 p50 / p90 | Over deadline | USD per 1,000 | English | Spanish | Tools offered p50 | Tokens in / out |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| a, joined | **222** | 0 | 0 | 30/30 | none | 1429 / 3824 | 25 | 0.152 | 108/108 | 114/114 | 9 | 1339 / 35 |
| b, same model | 210 | 12 | 0 | 26/26 | 872 / 1191 | 1957 / 2625 | 11 | **0.089** | 102/108 | 108/114 | 3 | 701 / 37 |
| c, Decisions | 218 | 4 | 0 | 30/30 | 221 / 310 | **1291** / **1861** | **4** | 0.098 | 107/108 | 111/114 | 4 | 803 / 34 |

Run 1 over all 113 cases: a 112, b 107, c 109. The one miss on every Luna setup in run 1 was
en-chg-3, which stage 1 decides, so it does not separate the options.

Misses on the 74 cases:
- a: none.
- b: nine cases. en-add-5 and es-r-16 missed on every run.
- c: four cases. es-r-16 missed twice.

**Luna joined's slow tail.** Its p90 of 3824 ms comes from bursts in time, not from scattered
cases. The slow answers sit in two runs of consecutive cases (index 159 to 191 and 671 to 747),
when the other Luna setups were also slowed. They hit joined more often. One sitting cannot say
whether that is OpenAI's load or joined's longer prompt. The second sitting ran all setups in one process to tell them apart.

## Second sitting: 18 December 2026, 11:41 CET (commit b816a0c, one process)

The six setups ran in one process from a clean commit, taking turns case by case, with a 3.5 s
pace. This answers the morning's confound. Raw report: `spikes/flowbench/target/split-3.md` (not
committed; this table is its copy).

### The 74 cases left to stage 2, three runs (222 answers per setup)

| Commands model | Option | Right | Pasted as dictation | Wrong tool | Invalid | Right fields (count, day) | Stage 2 p50 / p90 | Stages 2+3 p50 / p90 | Over deadline | USD per 1,000 | English | Spanish | Runs 1 / 2 / 3 | Tools offered p50 | Tokens in / out |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Haiku 5.5 low | **a, joined** | **222** | 0 | 0 | 0 | 30/30 | none | **1247** / **2019** | **0** | 0.382 | 108/108 | 114/114 | 74 / 74 / 74 | 9 | 2854 / 192 |
| Haiku 5.5 low | b, same model | 217 | 4 | 0 | 1 | 28/28 | 469 / 682 | 1697 / 2627 | 2 | **0.240** | 103/108 | 114/114 | 72 / 73 / 72 | 4 | 1397 / 199 |
| Haiku 5.5 low | c, Decisions | **222** | 0 | 0 | 0 | 30/30 | 237 / 393 | 1450 / 2618 | **0** | 0.241 | 108/108 | 114/114 | 74 / 74 / 74 | 4 | 1423 / 196 |
| Luna none | **a, joined** | **222** | 0 | 0 | 0 | 30/30 | none | **1173** / 2099 | **2** | 0.151 | 108/108 | 114/114 | 74 / 74 / 74 | 9 | 1333 / 35 |
| Luna none | b, same model | 212 | 9 | 0 | 1 | 24/24 | 860 / 1180 | 2009 / 2489 | 6 | **0.089** | 101/108 | 111/114 | 73 / 69 / 70 | 3 | 706 / 37 |
| Luna none | c, Decisions | 217 | 5 | 0 | 0 | 30/30 | 237 / 393 | 1299 / **1841** | 5 | 0.097 | 107/108 | 110/114 | 73 / 72 / 72 | 4 | 803 / 33 |

### All 113 cases, run 1 (stage 1 decides 39 of them)

| Commands model | Option | Right | Pasted as dictation | Wrong tool | Stages 2+3 p50 / p90 | Over deadline | USD per 1,000 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Haiku 5.5 low | a, joined | 112 | 0 | 1 | 1215 / 1839 | 0 | 0.325 |
| Haiku 5.5 low | b, same model | 111 | 2 | 0 | 1530 / 2424 | 0 | 0.229 |
| Haiku 5.5 low | c, Decisions | 113 | 0 | 0 | 1333 / 2453 | 0 | 0.234 |
| Luna none | a, joined | 111 | 1 | 1 | 1217 / 2135 | 2 | 0.128 |
| Luna none | b, same model | 110 | 2 | 1 | 1797 / 2435 | 5 | 0.088 |
| Luna none | c, Decisions | 110 | 2 | 1 | 1308 / 2127 | 5 | 0.092 |

en-chg-3 and es-chg-5 are decided by stage 1, so the same miss shows on several options. They
are the keyword table's misses, not the split's.

### Misses on the 74 stage 2 cases

| Commands model | Option | Misses (runs) |
| --- | --- | --- |
| Haiku | a | none |
| Haiku | b | en-add-14 (1, 3) pasted; en-r-18 (1, 3) pasted, (2) refused twice as unreadable |
| Haiku | c | none |
| Luna | a | none |
| Luna | b | en-add-5 (1, 2, 3), en-add-14 (2, 3), en-r-12 (2), es-r-14 (2), es-r-24 (2), es-r-16 (3) pasted; en-add-4 (3) refused twice, a date that did not parse |
| Luna | c | es-r-16 (1, 3), en-r-12 (2), es-r-14 (2, 3) pasted |

**Luna's tail.** Run alone, joined has a p90 of 2099 ms and 2 of 222 answers over the deadline,
against 3824 ms and 25 in the morning. So the morning tail came from the two processes sharing
OpenAI and the network, not from the joined prompt.

## The judge's scores of the fields

Opus 5.5 (effort low), blind and shuffled, scored every distinct answer with the right tool in
run 1 of the second sitting. It scored the fields from 1 to 5 and said whether a person would
accept the card as it stands. In b and c, 11 dictation cases end at the classifier with no call
to score, so the fair set is the **96 cases scored for all six setups**.

| Commands model | Option | Fields, mean of 1 to 5 | Accepted as is | Scored 3 or lower |
| --- | --- | --- | --- | --- |
| Haiku 5.5 low | a, joined | 4.62 | 87/96 | 9 |
| Haiku 5.5 low | b, same model | 4.61 | 85/96 | 11 |
| Haiku 5.5 low | c, Decisions | 4.56 | 85/96 | 11 |
| Luna none | **a, joined** | **4.77** | **92/96** | **4** |
| Luna none | b, same model | 4.64 | 88/96 | 9 |
| Luna none | c, Decisions | 4.54 | 84/96 | 12 |

Over every scored answer per setup, the order is the same: joined Luna 4.79 (107/111), joined
Haiku 4.66 (102/112), Luna b 4.64, Haiku b 4.63, Haiku c 4.55, Luna c 4.56. Per-case scores:
`spikes/flowbench/target/judge-split-3.md` (ids and scores only).

## Groq gpt-oss-20b: not measured

Today's default is Groq gpt-oss-20b for both the classifier and stage 3. It is **not measured**
in this note, in either split.
- The app's Groq key is on the free plan: 100 requests a day and 8,000 tokens a minute for 20b.
  At 11:20, 55 were left. The baseline alone needs 222 requests. That quota also serves the
  owner's own cleanup.
- The owner chose no paid Groq for now (18 December 2026).
- A small sample of 20b in a and b runs only on quota that the overnight refill restores: from
  21:45, at most 40 requests, always leaving 10. It repeats on later evenings. Its numbers will be
  added here when the sample means something.
- Until then, the spec keeps today's split for any model with no command scores (R-1a). That
  includes the default Groq-only setup.

## Reading

- **Accuracy.** The joined call was right on all 444 answers, for both models. The separate
  classifier on the same model (b) is the worst: it pastes real commands as dictation (5 with
  Haiku, 10 with Luna). Decisions (c) matches joined with Haiku and misses 5 with Luna.
- **Fields.** The judge rates joined's fields at least as well as b and c on both models. With
  Luna they are clearly better: 92 of 96 accepted against 88 and 84. One call that sees every
  tool's arguments both routes and fills.
- **Speed.** Joined is the fastest at the median with both models: 1247 and 1173 ms against c's
  1450 and 1299 and b's 1697 and 2009. At p90 it is within 0.3 s of the best. It was never more
  than 2 of 222 over the deadline.
- **Cost.** Joined costs most: 0.38 USD per 1,000 commands with Haiku (c 0.24) and 0.15 with
  Luna (c 0.10). That is 1.6 times c, and under half a US cent per 10 commands. Cached prompts
  (not counted here) narrow it.
- **Providers.** c needs an OpenAI key from every user and sends the words to two providers.
  Joined sends them to one.

**Recommendation: option a, the joined call**, for every Commands model with measured scores.
It is the most accurate, has the best fields and the fastest median, and uses one provider. It
costs about 1.6 times as much, in fractions of a cent.

What the Automatic rule (spec R-12) would pick from these numbers:
- With an Anthropic key and an OpenAI key, Haiku and Luna tie on right answers (222 each), so
  the cheaper one wins: **Luna, joined**.
- With only an Anthropic key: **Haiku, joined**.
- With only a Groq key (the default): **today's split**, until 20b is measured.

## Caveats

- The cases are synthetic and few: 74 stage 2 cases, run three times. One miss is 0.45 points of
  222. The three runs are not independent samples of new words.
- Connections were warm. A cold first call is slower on every option, so the spec warms the
  Commands host at key-down.
- The world is the owner's: GitHub and a Google calendar, with 9 tools offered to joined at p50.
  More connectors make a longer tool list, which is not measured.
- In the morning, two processes shared one network. The second sitting ran alone.
- The joined call was built with a stand-in classifier in the bench, not the code the spec
  builds. Spec AC-14 re-measures on the real path before release.
- Cost is an upper bound, with cached input priced in full.
- The judge is one model, Opus 5.5, scoring blind. It was not checked against a person here.

## Spend

| Item | Paid by | USD |
| --- | --- | --- |
| Morning, Haiku setups (Anthropic and OpenAI Decisions) | API keys | about 0.22 |
| Morning, Luna setups (OpenAI) | API keys | about 0.10 |
| Second sitting, six setups | API keys | about 0.31 |
| Groq quota checks (one request each) | free Groq quota | 0 |
| Judge trial, 3 cases (Opus 5.5) | Ultra credits | 0.01 |
| Judge, second sitting run 1 (Opus 5.5) | Ultra credits | 0.61 |
| **Total on API keys** (cap USD 5) | | **about 0.63** |
