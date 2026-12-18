# How to split command stages 2 and 3, and which model runs commands

**Date:** 18 December 2026. **Issue:** [#1037](https://github.com/AndresHG/hyperme/issues/1037)
(feedback item 48). **Status:** decided by the owner on 18 December 2026: one joined call on Haiku,
with the thread line (last section). The wider model study is #1074. Groq gpt-oss-20b is not
measured yet.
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
  classifier on the same model (b) is the worst: it misses real commands (with Haiku 4 pasted as
  dictation and 1 refused; with Luna 9 pasted and 1 refused). Decisions (c) matches joined with Haiku and misses 5 with Luna.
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

What the Automatic rule (spec R-12) would have picked from the second sitting's numbers. This is
superseded by the bigger set and the owner's decision: Haiku only, for now (last section):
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

## Later: the wider model study (#1074; proposal, nothing run)

The owner wants this study later (18 December 2026): first a bigger case set and a re-run with
Haiku and Luna (the next section). The plan below stays as it was written; its costs were
worked out on 113 cases and grow with the bigger set.

At this point the owner had not decided Q-1 (he did later; see the last section). He asked for
a wider study first:
1. joined against separate, which the tables above answer for Haiku and Luna (part 1);
2. which models do best at deciding and at filling the fields under each approach, beyond Haiku
   and Luna: market options, OpenRouter, and cheap, fast open models (Qwen, Llama, Mistral and
   Gemma class), with their real speed and price;
3. whether Opus 5.5 should make the ground truth, given a possible bias toward Haiku.

This section is the plan. No paid call has been made for it.

### Candidates

Prices are USD per million tokens, input / output. They come from OpenRouter's public model list
and per-model endpoint list (`openrouter.ai/api/v1/models` and `.../endpoints`), read on
18 December 2026 with no key. "Cheapest host" is the lowest-priced host that takes tools. Per
1,000 commands is an estimate at 3,000 input and 400 output tokens per command. That is above
what Haiku joined used (0.38 USD per 1,000 at 0.10 / 0.50).

| Model | Open weights | Hosts with tools (examples) | Cheapest host, in / out | Est. USD per 1,000 |
| --- | --- | --- | --- | --- |
| Claude Haiku 5.5 (measured) | no | Anthropic, Bedrock, Vertex | 0.10 / 0.50 | 0.38 measured |
| GPT-6 Luna (measured) | no | OpenAI, Azure | 0.10 / 0.50 | 0.15 measured |
| GPT-6 Luna Pro | no | OpenAI | 0.10 / 0.50 | 0.50 |
| gpt-oss-20b | yes | Groq (0.17 / 0.36), DeepInfra, CoreWeave | 0.024 / 0.112 | 0.14 (0.65 on Groq) |
| gpt-oss-120b | yes | Cerebras (0.35 / 0.75), Groq (0.33 / 0.71), DeepInfra | 0.03 / 0.15 | 0.41 (1.35 on Cerebras) |
| Mistral 5 Nano | not stated | Mistral | 0.042 / 0.12 | 0.17 |
| Mistral 5 Flash | not stated | Mistral | 0.084 / 0.24 | 0.35 |
| Gemma 4 26B A4B | yes | DeepInfra, Chutes, Bedrock, Google | 0.033 / 0.121 | 0.15 |
| Gemma 4 31B | yes | CoreWeave, DeepInfra, Bedrock | 0.10 / 0.34 | 0.44 |
| Qwen4 35B-A3B | yes | Alibaba, DeepInfra, many | 0.06 / 0.36 | 0.32 |
| Qwen3.7 Flash | no (API) | Alibaba | 0.03 / 0.13 | 0.14 |
| GLM-5.3 Flash | yes | Fireworks, Together, Z.AI, many | 0.037 / 0.125 | 0.20 |
| DeepSeek V4.1 Flash (1214) | yes | Fireworks, Together, DeepSeek, many | 0.034 / 0.50 | 0.30 |
| Meta Muse Glimmer 30B | yes (Apache 2.0) | via OpenRouter | 0.13 / 0.90 | 0.75 |
| Llama 4 Scout | yes | DeepInfra only | 0.08 / 0.24 | 0.42 |
| MiniMax M3.1 Flash | yes | Together, Fireworks, MiniMax | 0.09 / 0.45 | 0.69 |
| Gemini 3.5 Flash-Lite | no | Google | 0.15 / 1.25 | 1.90 |
| Claude Sonnet 5.5 (stronger extractor) | no | Anthropic | 2.00 / 10.00 | 10.0 |

Notes on the list:
- **Llama.** Meta has released no Llama after Llama 4 (April 2025). Its newer open model is
  Muse Glimmer, a 30B model under Apache 2.0 (Phoronix, "Meta Publishes Muse Glimmer As 30B Open
  Agentic Model"). Scout stays as the Llama-class reference; only one host serves it.
- **Speed.** No public figure answers our question: a short tool call at low effort, 9 tools,
  about 3,000 tokens. Artificial Analysis's leaderboard (read 18 December 2026, no date on the
  page) measures time to first answer token on long prompts at each model's own effort. It gives
  Haiku 5.5 at medium effort 9.9 s, where we measured 1.25 s at the median. Its low-effort and
  non-reasoning rows are the closest: gpt-oss-20b low 1.4 s, Llama 4 Scout 1.2 s and Gemini 3.5
  Flash-Lite 4.9 s. Its rows at maximum effort (Mistral 5 Flash 31 s, Qwen4 35B-A3B 47 s,
  GLM-5.3 Flash 92 s) say nothing about low effort. **Expected speed is a host class, not a
  number:** Groq and Cerebras hosts are the fast class, a provider's own API is the middle class,
  and shared GPU hosts are the slow and variable class. The bench measures each one, and the
  speed figures in the plan come only from it.
- **Effort.** Every reasoning model runs at its lowest level that still calls tools (none,
  minimal or low), as Haiku (low) and Luna (none) did. One level per model, written in the table.
- **Hosts.** On OpenRouter each open model is pinned to one named host
  (`provider.order` with no fallbacks), so a run does not mix hosts. Each model runs on one cheap
  host. gpt-oss runs on the fast hosts too.

### The matrix

- **Part 1 (done).** Haiku and Luna, a, b and c. The tables above.
- **Part 2, screen.** Every candidate in the table except Sonnet, as **a (joined)** and **b
  (separate, same model)**, run 1 only: 113 cases, about 2 × 15 setups. It passes when it has
  at least 70 of the 74 stage 2 cases right, and p90 plus the speech allowance under 4000 ms.
- **Part 2, full.** The passing models, at most 6, in a and b with three runs, in one process,
  setups taking turns. The same tables as the second sitting.
- **Part 3, a small model decides and a stronger one fills** (option b with two models). The
  deciders are the two fastest passing models from the screen. The fillers are Sonnet 5.5 and
  Luna Pro. That makes 4 setups, three runs each. It answers whether a cheap, fast decision plus
  a strong filler beats one joined call on fields, at what cost and time.
- **gpt-oss-20b**, today's default, is in the screen through OpenRouter on its Groq host: the
  same model and hardware as the app, with no use of the owner's Groq quota. This is paid Groq
  hosting through OpenRouter, about USD 0.45 for a and b, so the owner decides it (decision 3
  below). Until then the free-quota evening sample goes on.

### The ground truth

The tool and day checks are rules in code, with no model involved, so they have no bias. Only
the field scores need a judge.
- **Opus 5.5 as the main judge, on Ultra credits.** It scores blind, as now: no model name, and
  answers shuffled.
- **A second judge from another family:** OpenAI's GPT-6.2 Sol (2 / 10), on a stratified sample
  of 300 judged calls. The sample has the same number from Anthropic, OpenAI and open models,
  and both languages.
- **Report:**
  - agreement on "a person would accept it" (percentage and Cohen's kappa);
  - the mean gap on the 1 to 5 score;
  - each judge's own-family gap. For example, if Opus scores Haiku higher than Sol does by more
    than it scores the other families higher, that is visible bias.
- **The ranking holds** if Opus and Sol put the models in the same order (Spearman's rho on the
  per-setup mean). If they disagree, the note says so, and the decision rests on the rule-based
  "right" count and on the fields both judges accept.

### Cost

| Item | Paid by | Est. USD |
| --- | --- | --- |
| Screen, about 30 setups, run 1 | OpenRouter, OpenAI | 2 |
| Full, up to 12 setups, three runs | OpenRouter, Anthropic, OpenAI | 3 |
| Part 3, 4 setups (Sonnet fills in 2 of them) | Anthropic, OpenAI, OpenRouter | 5 |
| Second judge, 300 calls (GPT-6.2 Sol) | OpenAI | 2 |
| Main judge, about 3,000 calls (Opus 5.5) | Ultra credits | 3 |
| **On API keys** | | **about 12; proposed cap 15** |

- **An OpenRouter key is needed** for the open models and Mistral. Mistral, Cerebras and Gemini
  could each be reached with their own key, but that is three keys for one study. The owner
  creates the OpenRouter account and key himself and adds credit (about USD 10 covers its part).
  The bench reads the key from the keychain, the same way as the others. OpenRouter charges a fee
  when credit is bought (not verified here: see its pricing page).
- **HyperMe's catalogue already lists OpenRouter** (`default-providers.toml`,
  `[providers.openrouter]`, for cleanup and tasks). If an OpenRouter-only model wins, it still
  needs scores and a check of its tool calls before Automatic can pick it. For each winner the note
  also names a direct host where one exists (Mistral, Groq, Cerebras).

### For the owner to decide

1. Run this plan, with a USD 15 cap on API keys and about USD 3 of Ultra credits for the judge.
2. Create an OpenRouter key and add about USD 10 of credit.
3. Measure gpt-oss-20b on its Groq host through OpenRouter (paid, about USD 0.45), or keep only
   the free-quota sample.

## The bigger case set (18 December 2026, afternoon)

The owner judged 74 stage 2 cases too few to compare well. He asked for more realistic cases in
both languages, a ground truth labelled by Opus, and a cross-check by a GPT judge.

### How many cases

- **The basis is a simulation of a paired test (McNemar)** on two setups scored on the same
  cases, with half of the better setup's misses shared.
  - With 450 cases that reach stage 2, there is about a 90 % chance of showing a 3-point gap
    (99 % against 96 %), and about a 65 % chance for a 2-point gap.
  - A 2-point gap with 80 % confidence needs about 600.
  - The three runs repeat the same words, so they do not count as new cases.
- **Per command**, 20 to 50 cases show only large gaps, of about 10 points. Per-command figures
  are signals, not proof.

### What was added

- **`wide.json`**: 367 cases that reach stage 2 (checked by `flowbench --check-cases` and a
  test).
- **`thread.json`**: 60 cases said in a mail thread in Chat, where `draft_reply` is offered too
  (`--in-mail`).
- **How they were written**: invented content only, from a brief (generic names, companies and
  projects, work and personal life), by five writers working in parallel, each checking its own
  file against stage 1.

With `commands.json` and `routing.json`, these are the cases that reach stage 2:

| Expected tool | English | Spanish |
| --- | --- | --- |
| add_tasks | 53 | 54 |
| finish_task (done or dropped) | 25 | 26 |
| update_task (move, rename, due, waits for) | 16 | 18 |
| create_event | 21 | 21 |
| create_ticket | 22 | 21 |
| summarize_mail | 12 | 12 |
| answer or today | 23 | 23 |
| just_dictation (looks like a command) | 48 | 46 |
| **Total: 441** | **220** | **221** |

| Mail thread, expected tool | English | Spanish |
| --- | --- | --- |
| draft_reply | 15 | 15 |
| add_tasks, create_event, create_ticket | 7 | 7 |
| just_dictation | 8 | 8 |

### Labels: Opus 5.5, and GPT-6.2 Sol on a sample

- **Opus labels every case.** Opus 5.5 (effort low, Ultra credits) labelled every case blind to
  the written label: which tools a careful person would accept, most fitting first, and whether
  the case is ambiguous (`judge/label_cases.py`).
- **A fault in the writers' brief.** The brief had said that dropping a task is `update_task`.
  In the app it is `finish_task` (`how: dropped`). Eight new cases were relabelled, and the task
  cases were labelled again with the app's own tool descriptions. After that, Opus's first
  choice is within the written label on 96 of 97 task cases and on all 60 thread cases.
- **Dictation cases removed.** Thirteen dictation cases were removed, because Opus put a command
  first or marked the case ambiguous, and a person could read the words either way. Example:
  "Hyper, the export to CSV loses the last row", which could mean "log it".
- **One label widened.** One task case accepts an event too.
- **Agreement with GPT-6.2 Sol** (effort low, OpenAI key), on a seeded sample of 150 (75 per
  language), 149 of which are still in the set:
  - Sol's first choice is the same as Opus's on 144 of 149;
  - each one's first choice is in the other's list on 148 of 149;
  - Sol's first choice is within the written label on 145 of 149, against 149 of 149 for Opus.
    Opus's figure is partly circular: its labels were used to clean the set;
  - Sol leans toward a command on dictation that mentions a problem or a meeting.
- **The code-checked parts stay code-checked:** the tool, the task count and the day.
- **Labelling cost:** USD 2.02 of Ultra credits (Opus) and USD 0.13 on the OpenAI key (Sol).

### Results on the bigger set (18 December 2026, 13:57 to 20:05)

**How it was run.**
- `flowbench --split`, three runs, with Haiku 5.5 (effort low) and GPT-6 Luna (effort none), each joined (a) and separate on the same model (b).
- The 441 cases that reach stage 2 were run outside a mail thread (1,323 asks per setup). The 60 thread cases were run with `--in-mail` (180 asks per setup).
- Machine: MacBookPro18,3 on Wi-Fi.
- Runs and their full tables, in the bench's `target/`:
  - `split-4.md`: outside a thread, 13:57 to 19:27, commit b3fea92;
  - `split-5.md`: in a thread, 19:27 to 19:44, commit b3fea92;
  - `split-6.md`: in a thread with the thread line, 20:02.
- About `split-6.md`: it was built from commit 3799f8d with the `--joined-context` change not
  yet committed. That change was committed unchanged as 82461df.
- The thread line did reach the call: the joined Haiku input rose from 2,951 to 3,041 tokens per
  command.

**Outside a mail thread** (441 cases × 3 runs):

| Setup | Right / 1,323 | Share | Stages 2+3 p50 / p90 (ms) | Over the 4 s deadline | USD per 1,000 |
| --- | --- | --- | --- | --- | --- |
| Haiku a, joined | 1,241 | 93.8 % | 1,270 / 2,028 | 3 | 0.380 |
| Haiku b, separate | 1,238 | 93.6 % | 1,866 / 2,661 | 19 | 0.235 |
| Luna a, joined | 1,226 | 92.7 % | 1,212 / 1,641 | 5 | 0.151 |
| Luna b, separate | 1,205 | 91.1 % | 2,042 / 3,732 | 124 | 0.088 |

The paired test (McNemar, exact) compares asks that only one setup got right:

| Model | Right only joined | Right only separate | p over asks | p over cases (2 of 3 runs) |
| --- | --- | --- | --- | --- |
| Haiku | 38 | 35 | 0.82 | 0.82 |
| Luna | 54 | 33 | 0.03 | 0.08 |

- Haiku: joined and separate are equal on the tool.
- Luna: joined is ahead by about 1.6 points. That is significant over asks and borderline over cases.
- Both models: joined is about 0.6 to 0.8 s faster at p50. With Luna separate, 124 of 1,323 asks (9 %) miss the deadline.

Right tool by expected tool (over the three runs):

| Expected | Haiku a | Haiku b | Luna a | Luna b |
| --- | --- | --- | --- | --- |
| add_tasks | 286/321 | 282/321 | 301/321 | 291/321 |
| finish_task | 152/153 | 153/153 | 148/153 | 150/153 |
| update_task | 92/102 | 86/102 | 102/102 | 92/102 |
| create_event | 126/126 | 126/126 | 125/126 | 126/126 |
| create_ticket | 129/129 | 129/129 | 129/129 | 128/129 |
| summarize_mail | 72/72 | 72/72 | 72/72 | 72/72 |
| answer or today | 138/138 | 135/138 | 129/138 | 127/138 |
| just_dictation | 246/282 | 255/282 | 220/282 | 219/282 |

- Dictation that looks like a command is a weak spot for every setup (78 % to 90 %). For Haiku
  separate, update_task is lower still (86 of 102, 84 %).
- Luna reads more dictation as a command than Haiku does, whether joined or separate.

**Fields** (Opus 5.5 judge, run 1, on the 359 cases that every setup routed right):

| Setup | Mean field score (1 to 5) | Accepted |
| --- | --- | --- |
| Haiku a | 4.74 | 339 |
| Haiku b | 4.72 | 337 |
| Luna a | 4.71 | 336 |
| Luna b | 4.69 | 334 |

The four are tied. The fields do not decide between joined and separate.

**Inside a mail thread** (60 cases × 3 runs, `--in-mail`):

- **"Joined + thread line"** is run with `--joined-context`. It gives the joined call the
  draft_reply row's own words, as a separate stage 2 sees them: "This chat is about one email
  thread. draft_reply: write a reply draft to the email this chat is about, or rework the last
  draft."
- **When it ran.** The four other rows ran from 19:27 to 19:44 (`split-5.md`). The thread-line
  rows ran at 20:02 (`split-6.md`), after the first result had shown the gap.

| Setup | Right / 180 | Reply drafts / 90 | Tasks / 18 | Events / 12 | Tickets / 12 | Dictation / 48 | p50 / p90 (ms) | Over deadline | USD per 1,000 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Haiku a, joined | 153 | 63 | 18 | 12 | 12 | 48 | 1,299 / 2,096 | 0 | 0.385 |
| Haiku a, joined + thread line | 178 | 90 | 18 | 10 | 12 | 48 | 1,066 / 1,951 | 3 | 0.383 |
| Haiku b, separate | 177 | 87 | 18 | 12 | 12 | 48 | 626 / 2,319 | 0 | 0.090 |
| Luna a, joined | 146 | 59 | 18 | 12 | 9 | 48 | 1,127 / 1,690 | 0 | 0.146 |
| Luna a, joined + thread line | 160 | 85 | 18 | 12 | 9 | 36 | 877 / 1,204 | 0 | 0.149 |
| Luna b, separate | 157 | 72 | 18 | 12 | 7 | 48 | 944 / 2,175 | 1 | 0.039 |

- **Joined without the line loses reply drafts.** With Haiku, it misses 27 of 90 reply asks:
  23 pasted as dictation and 4 made into tasks. An example of the asks it misses is "say thanks and that I'll review it tomorrow". A joined call does not
  know that a bare "say thanks" is meant for the email.
- **With the line, the loss is gone.**
  - Haiku joined is right on 178 of 180, against 177 separate, with every reply draft right.
  - The two event misses are a field the tool does not have (`notes`), refused twice: a stage 3
    fault, not routing.
  - Luna joined is right on 160, against 157 separate. But it now reads 12 of 48 dictations as a
    reply draft, a new error in place of the old one.
- **Separate is faster and cheaper in a thread.** A separate draft_reply needs no stage 3 call,
  so its p50 and its cost are lower there. Most of the app's commands are said outside a thread,
  where joined is faster.
- **The thread field scores are not comparable.** A separate draft_reply skips stage 3, so only
  joined calls were judged.

### Second judge: GPT-6.2 Sol on a sample

- **Agreement.** Sol judged run 1 of a seeded sample of 150 cases: 542 calls that Opus also judged. The two agree on accept or not for 93 % of calls (Cohen's kappa 0.53, moderate). The mean gap on the 1-to-5 field score is 0.21.
- **Ranking.** The two judges rank the four setups alike only in part (Spearman's rho 0.60 over four setups, so a weak signal).
- **Own-family bias.** None shows. Opus scores Anthropic-made fields 0.03 higher than OpenAI-made ones, and Sol scores them 0.03 lower; both are within the noise. On its sample, Sol too puts every setup within 0.2 points of the others.

### Cost of the bigger set

- **Keys (cap USD 5): about USD 1.6 for this round.**
  - bench: USD 1.25 (Anthropic and OpenAI);
  - Sol labels: USD 0.13;
  - Sol judge: USD 0.23;
  - thread line run: USD 0.10.
  - With the earlier sittings, about USD 2.35 of the 5 is spent.
- **Ultra credits: USD 4.72 for this round.**
  - Opus labels: USD 2.02;
  - Opus judge: USD 2.70.

### What it means for Q-1

- **Outside a thread, joined is at least as good, and faster.** It is as accurate as separate with Haiku and a little more accurate with Luna. It is faster with both, and far less often late.
- **Inside a mail thread, joined needs the thread line.** With it, Haiku joined is as good as
  separate (178 against 177 of 180). Luna joined is a little ahead overall, but it reads a
  quarter of the thread's dictation as a reply draft. So the joined call carries the
  draft_reply row's words in a mail thread (spec 1037, R-1b).
- **Dictation that looks like a command is a weak spot of every setup.** This is the same for joined and separate. A model change, not the split, would have to fix it (the later study, #1074).

## The owner's decision (18 December 2026)

Q-1 was answered: "un paso haiku de momento, pero valoremos luego con openrouter".

- **The split:** one joined call (option a) on Claude Haiku 5.5, effort low.
- **In a mail thread:** the call carries the thread line (spec 1037, R-1b).
- **Luna:** GPT-6 Luna gets no catalogue score for now, so it keeps today's split.
- **Later:** other models and hosts, OpenRouter among them, are compared in #1074.
