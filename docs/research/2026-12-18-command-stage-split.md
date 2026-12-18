# How to split command stages 2 and 3, and which model runs commands

**Date:** 18 December 2026. **Issue:** [#1037](https://github.com/AndresHG/hyperme/issues/1037)
(feedback item 48). **Status:** research; the recommendation waits for the owner.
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
time. Pace was 1.5 s between cases. Groq was not used: the A2 thread was using it, and the owner
asked for the baseline in the evening. There are 74 cases left to stage 2, run three times, so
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
whether that is OpenAI's load or joined's longer prompt. So the evening run interleaves all
setups in one process.

## Evening sitting: 18 December 2026 (baseline included)

*To be filled from `flowbench --split` at 19:30 CET: the same 74 x 3 cases, all eight setups
in one process, taking turns case by case, with a 3.5 s pace. That is today's split (Groq
gpt-oss-20b classifier) with Haiku and with Luna, then a, b and c for each.*

## The judge's scores of the fields

*To be filled from `judge/fields_judge.py` on the evening run's run 1.*

## Reading

*To be completed with the evening numbers. The morning already shows:*

- **b is the worst on both counts.** It is the least accurate with both models. Its two calls make
  it the slowest at the median. A small model routes worse when it does only routing. The joined
  call routes better on the same model, because it sees the tools' own descriptions and
  arguments.
- **a and c are close on accuracy.** With Haiku, a is 221 and c is 222. With Luna, a is 222 and
  c is 218.
- **On speed:** a is faster at the median with Haiku. c is faster with Luna, whose joined tail
  is in question.
- **c needs a second provider:** an OpenAI key for every user, and the words sent to OpenAI as
  well as to the Commands model.
- **a needs no second provider.** It sends the words to one provider only. It costs about 1.6
  times as much as b or c per command, which is still under USD 0.40 per 1,000 commands.

## Caveats

- The cases are synthetic and few: 74 stage 2 cases. One miss is 0.45 points of 222.
- Connections were warm. A cold first call is slower on every option.
- In the morning, two processes shared one network.
- Groq gpt-oss-20b as the Commands model in joined mode is **not measured**. That batch was not
  approved. It is the default Commands model for a new user with only a Groq key.
- Cost is an upper bound. Anthropic and OpenAI cache the repeated system prompt and tools, which
  helps the joined call most.

## Spend

| Item | USD |
| --- | --- |
| Morning, Haiku setups (Anthropic + OpenAI Decisions) | about 0.22 |
| Morning, Luna setups (OpenAI) | about 0.10 |
| Judge trial, 3 cases (Opus 5.5) | 0.01 |
| Evening run | *to fill* |
| Judge, run 1 | *to fill* |
