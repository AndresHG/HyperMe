# Commands and cleanup on OpenRouter: eight cheap models against Haiku and Groq

**Date:** 19 December 2026. **Issue:** [#1074](https://github.com/AndresHG/hyperme/issues/1074).
**Status:** research, numbers only, nothing changed in the app. Follows
[`2026-12-18-command-stage-split.md`](2026-12-18-command-stage-split.md) (#1037), whose bench,
cases, judge and Haiku baseline this study reuses.

## The question

The owner decided on 18 December 2026 that commands run as one joined call on Haiku 5.5 (#1037).
#1074 asks two things:

1. **Commands.** Do cheaper or faster models, open ones and other labs', reached through
   OpenRouter, do the joined call as well as Haiku?
2. **Cleanup.** If budget is left, how do the same models clean the 42 real dictations of the A2
   benchmark (#1078), against today's Groq gpt-oss-20b and Qwen 3.8 27b? How do they compare on
   the 800 ms target?

## How it was measured

- **Models and hosts.**
  - Eight models: gpt-oss-20b, gpt-oss-120b, Gemma 4 26b A4B, Qwen4 35b A3B, GLM 5.3 Flash,
    DeepSeek v4.1 Flash, Mistral 5 Flash and Gemini 3.5 Flash-Lite. Haiku 5.5 runs both through
    OpenRouter and directly.
  - Haiku was also paid through OpenRouter here; since 24 December 2026 this isn't done any more (`CLAUDE.md`, "Working rules").
  - Each was chosen from OpenRouter's own model list on 18 December 2026: cheap, fast, able to
    call tools with `tool_choice: required`, and able to handle Spanish and English.
  - Names, prices and hosts were read from `openrouter.ai/api/v1/models/<id>/endpoints` on
    18 December 2026 and are recorded in `spikes/flowbench/prices.json`.
- **One host per model.**
  - The app's OpenAI-compatible client cannot send OpenRouter's routing fields. A loopback relay
    in the bench (`spikes/flowbench/src/orproxy.rs`) adds
    `provider: {order: [host], allow_fallbacks: false, data_collection: "deny"}` to each request.
  - The relay logs the host that served the call, the charged cost (`usage.cost`), the token
    counts and its own round trip to OpenRouter. It refuses a model it has no route for, and
    stops at a spending cap.
  - GLM runs on Fireworks because Z.AI's own host does not take `tool_choice: required`.
- **Reasoning.** Each model ran at its lowest working effort: none, off, minimal or low.
  Mistral, GLM and Gemini reject "none" because their reasoning is mandatory.
- **Commands (part 1).**
  - `flowbench --split joined:…` ran the app's own stages with the thread line, as #1037 decided.
  - The general set is 480 synthetic cases (`commands.json`, `routing.json`, `wide.json`). Stage 1
    decides 39 of them, leaving 441 for the model.
  - The mail-thread set is 60 cases (`thread.json`), run with `--in-mail --joined-context`.
  - Each set ran three times, the setups taking turns, with a 1 s pace. Connections were opened
    before the run.
  - "Right" is the bench's own check: the right tool, and for tasks the right count and day.
    A blind Opus 5.5 judge scores the other fields (next sections).
  - **The general set ran under the app's night rule.** Its clock was Saturday 19 December,
    00:54, before the 04:00 day start. The prompt therefore said "today" is 18 December and
    "tomorrow" is 19 December (spec 92, Day start), and the bench scored days that way.
    - The mail-thread set ran at 04:49, in the daytime rule. #1071's baseline ran at 10:04.
    - The night rule is real app behaviour, but rare, and models handle it unevenly: 11 wrong days
      for Mistral against 76 for Gemini Flash-Lite. A second table therefore gives "Right, day not
      counted".
- **Cleanup (part 2).**
  - `hyperme-quality run` replayed A2's 42 real dictations through the app's own cleanup path. The
    dictionary is A2's, and each config copies A2's Groq config with only the provider, model and
    effort changed.
  - It made two passes: one with the app's 1.5 s deadline, and one with a 10 s deadline for the
    models that missed 1.5 s.
  - A blind Opus 5.5 judge (`judge/cleanup_judge.py`, 6 per prompt, anchored on today's 20b) scored
    all 11 runs in one pass, A2's three Groq runs included.
  - Totals add A2's speech times per clip (Speechmatics, AssemblyAI) with `judge/times.py`.
- **Where the dictations stayed.** The dictations are the owner's own text. They went only to
  his own OpenRouter key, with data collection denied. Only numbers are in this repository.
- **Tests.** No test or CI step calls a paid API: the relay's tests use a local test server.
- **Machine.** MacBook Pro M1 Pro, 16 GB, macOS 26.6.2, home Wi-Fi in Madrid.
  - Part 1 ran 00:57 to 05:14 CET and part 2 05:16 to 05:38 CET, on 19 December 2026.
  - Another thread's build loaded the Mac (load average about 120) from 01:30 to 02:04. The calls
    in that window match the quiet ones to within 60 ms at p50 for every setup (table at the end),
    so none was run again.

## Part 1: commands

### The 441 cases left to the model, three runs (1,323 answers per setup)

| Setup (host) | Right | Right route | Wrong tool | Invalid | Failed | p50 / p90 ms | Over 4 s | USD per 1,000 (list) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Haiku 5.5 direct, low (baseline) | 1,229 (92.9 %) | 1,255 | 53 | 2 | 0 | 1,231 / 2,100 | 9 | 0.399 |
| Mistral 5 Flash, low (Mistral) | 1,250 (94.5 %) | 1,261 | 53 | 3 | 0 | 1,285 / 3,160 | 101 | 0.267 |
| GLM 5.3 Flash, low (Fireworks) | 1,159 (87.6 %) | 1,209 | 82 | 4 | 0 | 847 / 1,271 | 2 | 0.327 |
| Haiku 5.5 via OpenRouter, low (Anthropic) | 1,159 (87.6 %) | 1,184 | 95 | 24 | 0 | 816 / 1,197 | 0 | 0.355 |
| DeepSeek v4.1 Flash, none (DeepInfra) | 1,131 (85.5 %) | 1,157 | 141 | 16 | 0 | 692 / 1,000 | 1 | 0.340 |
| Qwen4 35b A3B, none (Alibaba) | 1,060 (80.1 %) | 1,120 | 202 | 0 | 0 | 1,116 / 1,636 | 3 | 0.148 |
| Gemma 4 26b, off (DeepInfra) | 1,035 (78.2 %) | 1,099 | 67 | 134 | 0 | 768 / 2,131 | 21 | 0.140 |
| Gemini 3.5 Flash-Lite, minimal (Google AI Studio) | 959 (72.5 %) | 1,035 | 144 | 144 | 0 | 511 / 1,052 | 0 | 0.748 |
| gpt-oss-120b, low (Cerebras) | 920 (69.5 %) | 942 | 159 | 60 | 0 | 392 / 766 | 0 | 0.550 |
| gpt-oss-20b, low (Groq) | 812 (61.4 %) | 828 | 198 | 0 | 201 | 281 / 477 | 0 | 0.331 |

- **Columns.**
  - Times are stages 2 and 3 together, timed by the bench (nearest-rank p50 and p90).
  - "Over 4 s" counts answers past spec 27's 4,000 ms deadline, with 200 ms of speech added.
  - "Pasted as dictation" (a command the app would show as "didn't understand") is in the bench
    reports. It is under 30 for every setup except gpt-oss-20b (96), gpt-oss-120b (162) and
    Gemma (23).
- **Baseline.** Haiku direct reads 92.9 % here, against 93.8 % in #1071 on the same cases. With
  the day not counted it reads 94.9 %. The night rule (below) likely explains most of the gap.

### The same answers with the day not counted (the night rule)

A "wrong day" answer had the right tool and count but a day off by the night rule. The paired test
is run 1 (480 cases) against Haiku direct, with wrong days counted as right on both sides.

| Setup | Right | Wrong day | Right, day not counted | Run 1, day not counted: only setup / only Haiku, p |
| --- | --- | --- | --- | --- |
| Mistral 5 Flash | 1,250 (94.5 %) | 11 | 1,261 (95.3 %) | 14 / 8, 0.29 |
| Haiku direct | 1,229 (92.9 %) | 26 | 1,255 (94.9 %) | baseline |
| GLM 5.3 Flash | 1,159 (87.6 %) | 50 | 1,209 (91.4 %) | 11 / 27, 0.014 |
| Haiku via OpenRouter | 1,159 (87.6 %) | 25 | 1,184 (89.5 %) | 6 / 33, 1e-5 |
| DeepSeek v4.1 Flash | 1,131 (85.5 %) | 26 | 1,157 (87.5 %) | 8 / 40, 3e-6 |
| Qwen4 35b | 1,060 (80.1 %) | 60 | 1,120 (84.7 %) | 8 / 58, 2e-10 |
| Gemma 4 26b | 1,035 (78.2 %) | 64 | 1,099 (83.1 %) | 9 / 80, 2e-15 |
| Gemini 3.5 Flash-Lite | 959 (72.5 %) | 76 | 1,035 (78.2 %) | 8 / 90, 1e-18 |
| gpt-oss-120b | 920 (69.5 %) | 20 | 940 (71.1 %) | 10 / 119, 8e-25 |
| gpt-oss-20b | 812 (61.4 %) | 13 | 825 (62.4 %) | 7 / 159, 1e-38 |

Without the day, the order stays the same, but two gaps change:
- Mistral is a tie with Haiku direct instead of slightly ahead.
- GLM's gap to Haiku narrows from 5.3 to 3.5 points.
- **Failed for gpt-oss-20b.** Groq's server checks the model's tool arguments, and it returned
  HTTP 400 on 201 answers (`tool call validation failed`). These count as failed, because the
  app would get the same error. Other hosts let a bad call through, and the bench marks it
  "invalid".
- **Haiku via OpenRouter ran without reasoning.** OpenRouter reported 0 reasoning tokens on every
  call, so `reasoning_effort: low` did not turn on Haiku's thinking there. Direct Haiku at low
  thinks: 208 output tokens per command, against 81. The OpenRouter row is therefore Haiku without
  thinking, not a measure of what OpenRouter itself adds.

### By language and run

| Setup | Right in English (of 660) | Right in Spanish (of 663) | Run 1 / 2 / 3 | Tokens in / out per command |
| --- | --- | --- | --- | --- |
| Haiku direct | 629 | 600 | 410 / 407 / 412 | 2,949 / 208 |
| Mistral 5 Flash | 629 | 621 | 422 / 411 / 417 | 2,020 / 181 |
| GLM 5.3 Flash | 582 | 577 | 385 / 384 / 390 | 2,022 / 46 |
| Haiku via OpenRouter | 597 | 562 | 387 / 390 / 382 | 3,137 / 81 |
| DeepSeek v4.1 Flash | 566 | 565 | 379 / 373 / 379 | 2,215 / 72 |
| Qwen4 35b | 528 | 532 | 350 / 363 / 347 | 2,146 / 53 |
| Gemma 4 26b | 541 | 494 | 340 / 348 / 347 | 1,786 / 43 |
| Gemini 3.5 Flash-Lite | 474 | 485 | 319 / 318 / 322 | 2,047 / 53 |
| gpt-oss-120b | 470 | 450 | 311 / 299 / 310 | 1,279 / 136 |
| gpt-oss-20b | 430 | 382 | 272 / 265 / 275 | 1,489 / 77 |

### Paired against direct Haiku (exact McNemar)

These are the cases one setup got right and the other did not. Run 1 alone covers 480 cases; all
runs pool 1,362 case-runs. Pooled runs repeat the same cases, so their p values are too small, and
run 1 is the one to read.

| Setup | Run 1: only setup right / only Haiku right | Run 1 p | All runs: only setup / only Haiku | All runs p |
| --- | --- | --- | --- | --- |
| Mistral 5 Flash | 21 / 8 | 0.024 | 54 / 32 | 0.023 |
| Haiku via OpenRouter | 10 / 33 | 0.0006 | 21 / 91 | 1e-11 |
| GLM 5.3 Flash | 13 / 40 | 0.0003 | 36 / 108 | 2e-9 |
| DeepSeek v4.1 Flash | 12 / 48 | 3e-6 | 37 / 140 | 3e-15 |
| Qwen4 35b | 10 / 72 | 1e-12 | 31 / 202 | 6e-32 |
| Gemma 4 26b | 9 / 90 | 6e-18 | 36 / 241 | 2e-38 |
| Gemini 3.5 Flash-Lite | 9 / 106 | 4e-22 | 27 / 303 | 3e-60 |
| gpt-oss-120b | 16 / 120 | 7e-21 | 37 / 351 | 3e-65 |
| gpt-oss-20b | 11 / 158 | 2e-34 | 37 / 463 | 9e-95 |

### The mail-thread set (60 cases, three runs, 180 answers per setup)

| Setup | Right | Wrong tool | Invalid | Failed | p50 / p90 ms | Over 4 s | USD per 1,000 | vs Haiku: only setup / only Haiku, p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Haiku direct | 179 | 1 | 0 | 0 | 1,059 / 1,779 | 1 | 0.378 | baseline |
| Mistral 5 Flash | 174 | 5 | 1 | 0 | 905 / 2,763 | 7 | 0.261 | 1 / 6, 0.12 |
| Gemma 4 26b | 172 | 0 | 3 | 0 | 515 / 899 | 0 | 0.120 | 1 / 8, 0.04 |
| Haiku via OpenRouter | 167 | 3 | 2 | 0 | 586 / 911 | 0 | 0.337 | 0 / 12, 0.0005 |
| GLM 5.3 Flash | 162 | 17 | 0 | 0 | 777 / 1,128 | 0 | 0.320 | 1 / 18, 8e-5 |
| Qwen4 35b | 156 | 24 | 0 | 0 | 879 / 1,433 | 0 | 0.140 | 1 / 24, 2e-6 |
| DeepSeek v4.1 Flash | 156 | 23 | 1 | 0 | 601 / 857 | 0 | 0.325 | 1 / 24, 2e-6 |
| gpt-oss-120b | 152 | 13 | 0 | 0 | 371 / 519 | 0 | 0.471 | 1 / 28, 1e-7 |
| gpt-oss-20b | 128 | 22 | 0 | 22 | 221 / 439 | 0 | 0.319 | 1 / 52, 1e-14 |
| Gemini 3.5 Flash-Lite | 127 | 39 | 14 | 0 | 463 / 592 | 0 | 0.659 | 0 / 52, 4e-16 |

### Through OpenRouter: host latency and charged cost

The relay's own round trip covers the relay, OpenRouter and the host, with no client time. The
charged cost is the sum of `usage.cost` on the general set.

| Model | Host | Calls (general) | Not 200 | Host round trip p50 / p90 ms | Charged USD, general | Charged USD, thread |
| --- | --- | --- | --- | --- | --- | --- |
| gpt-oss-20b | Groq | 1,362 | 210 | 270 / 465 | 0.242 | 0.033 |
| gpt-oss-120b | Cerebras (fp16) | 1,517 | 0 | 388 / 513 | 0.744 | 0.085 |
| Gemini 3.5 Flash-Lite | Google AI Studio | 1,538 | 0 | 509 / 622 | 1.006 | 0.119 |
| DeepSeek v4.1 Flash | DeepInfra (fp8) | 1,406 | 0 | 690 / 954 | 0.073 | 0.008 |
| Gemma 4 26b | DeepInfra (fp8) | 1,533 | 0 | 808 / 1,469 | 0.188 | 0.022 |
| Haiku 5.5 | Anthropic | 1,396 | 0 | 819 / 1,169 | 0.477 | 0.061 |
| GLM 5.3 Flash | Fireworks | 1,369 | 0 | 846 / 1,262 | 0.065 | 0.008 |
| Qwen4 35b | Alibaba | 1,366 | 0 | 1,111 / 1,610 | 0.042 | 0.004 |
| Mistral 5 Flash | Mistral | 1,378 | 0 | 1,275 / 3,068 | 0.191 | 0.025 |

- **Call counts.** They differ because the app's stage 3 asks the model a second time when its
  call fails the tool's schema ("refused twice" in the bench's misses). The bench's "Retries"
  column, 0 for every setup, counts only network retries.
- **Overhead.** The bench's p50 is within about 40 ms of the host round trip for every model, so
  the time is the host's: the relay and the client add little. OpenRouter's own share cannot be
  told apart from the host's, because no host was timed directly.
- **Cost.** Charged per 1,000 answers (general set), against list price:
  - about the same: Gemini 0.76 (list 0.75), gpt-oss-120b 0.56 (0.55), Haiku 0.36 (0.36),
    Gemma 0.14 (0.14);
  - far lower: Mistral 0.14 (0.27), DeepSeek 0.06 (0.34), GLM 0.05 (0.33), Qwen4 0.03 (0.15);
  - gpt-oss-20b 0.18 (0.33): its 210 refused calls were not charged.
  Prompt caching on the host explains the far lower costs. DeepSeek's first call was charged
  exactly at list price, and the repeats with the same prompt prefix at about a fifth of it
  (median 0.16 of list). The app's fixed prompt prefix would be charged the same way. The tables
  keep list price, an upper bound.

### The judge's scores of the fields (run 1, 480 cases)

- **What the judge scores.** Opus 5.5 (effort low) scored, blind, every distinct answer of run 1
  that had the right tool: titles in the speaker's own words and language, nothing invented or
  dropped, times and names as said. "Accepted" means a person would take the card as it is.
  "Accepted of 480" counts the commands the user would accept end to end: right tool and
  accepted fields.
- **Which setups.** To stay under the USD 5 of Ultra credits, only the six setups with 80 % or
  more right on the bench's checks were judged (coordinator, 19 December 2026).
  - The owner then allowed up to USD 6 of Ultra in all. Gemma and Gemini Flash-Lite were judged
    in a second pass, which cost USD 2.19, more than the estimate: with two setups per case, each
    prompt's fixed part is shared by fewer answers. That passed the USD 6, so gpt-oss-120b and
    gpt-oss-20b were not judged. Their bench scores (61 to 70 % right) already put them lowest.
  - Their rows can be added by judging their calls alone with the same command (`--calls` on
    their lines of `split-3.jsonl`). Judging them alone keeps the six rows below as they are, but
    the rows marked "second pass" come from a separate pass, so compare them as such.

| Setup | Judged (right route) | Fields, mean of 1 to 5 | Accepted / judged | Accepted of 480 | Accepted, English / Spanish (of 241 / 239) | vs Haiku: only setup / only Haiku accepted, p |
| --- | --- | --- | --- | --- | --- | --- |
| Haiku direct | 458 | 4.65 | 417 / 458 | 417 (86.9 %) | 217 / 200 | baseline |
| Mistral 5 Flash | 464 | 4.51 | 406 / 464 | 406 (84.6 %) | 205 / 201 | 25 / 36, 0.2 |
| Haiku via OpenRouter | 431 | 4.52 | 376 / 431 | 376 (78.3 %) | 191 / 185 | 13 / 54, 5e-7 |
| GLM 5.3 Flash | 442 | 4.33 | 363 / 442 | 363 (75.6 %) | 188 / 175 | 26 / 80, 1e-7 |
| DeepSeek v4.1 Flash | 426 | 4.39 | 352 / 426 | 352 (73.3 %) | 177 / 175 | 18 / 83, 4e-11 |
| Qwen4 35b | 408 | 4.22 | 317 / 408 | 317 (66.0 %) | 160 / 157 | 32 / 132, 1e-15 |
| Gemma 4 26b (second pass) | 387 | 4.45 | 326 / 387 | 326 (67.9 %) | 164 / 162 | 23 / 114, 1e-15 |
| Gemini 3.5 Flash-Lite (second pass) | 376 | 4.54 | 325 / 376 | 325 (67.7 %) | 160 / 165 | 25 / 117, 2e-15 |
| gpt-oss-120b | not judged | | | | | |
| gpt-oss-20b | not judged | | | | | |

### Second judge: GPT-6.2 Sol on a sample

- **Sample.** Sol judged a seeded sample of 150 cases of the same six setups, half in each
  language. That is 832 calls also judged by Opus.
- **Agreement on accept.** The two judges agree for 81.5 % of calls (Cohen's kappa 0.44,
  moderate). The mean gap on the field score is 0.55.
- **Severity.** Sol is stricter: its means are 4.00 to 4.25, against Opus's 4.23 to 4.68 on the
  same calls.
- **Ranking.** The rankings agree in part (Spearman's rho 0.71 over six setups).
  - Both put Haiku direct first and Mistral and Haiku via OpenRouter next.
  - Sol puts DeepSeek last; Opus puts Qwen last.
- **Mistral against Haiku, all 480 cases, Sol.** Because the Mistral tie rested on Opus alone,
  Sol also judged every case of those two setups. It accepts 356 for Mistral and 366 for Haiku
  direct (fields 4.22 against 4.31): 30 only Mistral, 40 only Haiku, p = 0.28. Both judges call
  it a tie.
- **Own-family bias.** Opus scores the two Haiku rows highest, but Sol, from another family,
  does too: 4.25 and 4.18 against its average of 4.15. No own-family bias shows beyond the
  noise.

## Part 2: cleanup on the 42 real dictations

Rows for A2's table, with Speechmatics as the speech provider (148 / 223 ms p50 / p90 on these
clips). The judge's scale is 1 to 5, and its intervals are 95 % against today's 20b on the same
42 dictations.

| Model (host) | Judge | vs 20b today | Cleanup p50 / p90, 1.5 s deadline | Missed 1.5 s | Cleanup p50 / p90, 10 s deadline | Total p50 / p90 | Over 800 ms | USD per 1,000 (charged) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| gpt-oss-20b today (Groq direct, A2) | 2.62 | baseline | 316 / 604 | 0 | – | 481 / 770 | 4 | – |
| gpt-oss-120b (Groq direct, A2) | 3.07 | +0.2 to +0.7 | 623 / 982 | 0 | – | 749 / 1,145 | 17 | – |
| Qwen 3.8 27b, preview (Groq direct, A2) | 3.10 | +0.2 to +0.7 | 344 / 675 | 0 | – | 480 / 860 | 6 | – |
| gpt-oss-20b today, re-timed 19 Dec (Groq direct) | not judged | – | 253 / 436 | 0 | – | 414 / 656 | 2 | – |
| Qwen 3.8 27b, re-timed 19 Dec (Groq direct) | not judged | – | 331 / 726 | 0 | – | 513 / 902 | 7 | – |
| gpt-oss-20b (Groq via OpenRouter) | 2.50 | -0.3 to +0.0, tie | 359 / 589 | 0 | – | 543 / 778 | 3 | 0.131 |
| gpt-oss-120b (Cerebras) | 3.10 | +0.3 to +0.7 | 384 / 547 | 0 | – | 533 / 719 | 2 | 0.325 |
| Gemini 3.5 Flash-Lite (Google AI Studio) | 2.86 | +0.0 to +0.5 | 529 / 750 | 0 | – | 711 / 981 | 9 | 0.366 |
| DeepSeek v4.1 Flash (DeepInfra) | 3.17 | +0.3 to +0.8 | 752 / 1,322 | 3 | 751 / 1,179 | 952 / 1,449 | 27 | 0.062 |
| GLM 5.3 Flash (Fireworks) | 3.21 | +0.3 to +0.9 | 1,087 / 1,501 | 6 | 1,117 / 1,949 | 1,219 / 1,665 | 41 | 0.046 |
| Gemma 4 26b (DeepInfra) | 3.12 | +0.3 to +0.7 | 1,220 / 1,503 | 16 | 1,481 / 2,992 | 1,411 / 1,687 | 41 | 0.056 |
| Qwen4 35b (Alibaba) | 2.95 | +0.1 to +0.6 | 1,190 / 1,503 | 17 | 1,222 / 2,102 | 1,382 / 1,686 | 42 | 0.038 |
| Mistral 5 Flash (Mistral) | 2.98 | +0.1 to +0.6 | 1,502 / 1,503 | 41 | 3,920 / 10,002 | 1,647 / 1,722 | 42 | 0.193 |

With AssemblyAI (208 / 329 ms), the totals are:

| Model | p50 / p90 | Over 800 ms |
| --- | --- | --- |
| 20b today (Groq direct) | 537 / 842 | 7 |
| 120b (Groq direct) | 835 / 1,259 | 22 |
| Qwen 3.8 27b (Groq direct) | 558 / 939 | 10 |
| 20b today, re-timed 19 Dec (Groq direct) | 508 / 737 | 3 |
| Qwen 3.8 27b, re-timed 19 Dec (Groq direct) | 562 / 1,021 | 8 |
| gpt-oss-20b (Groq via OpenRouter) | 613 / 825 | 7 |
| gpt-oss-120b (Cerebras) | 611 / 809 | 5 |
| Gemini 3.5 Flash-Lite | 764 / 1,058 | 17 |
| DeepSeek v4.1 Flash | 1,017 / 1,599 | 31 |
| GLM 5.3 Flash | 1,339 / 1,775 | 42 |
| Gemma 4 26b | 1,446 / 1,779 | 41 |
| Qwen4 35b | 1,475 / 1,779 | 42 |
| Mistral 5 Flash | 1,707 / 1,829 | 42 |

- **Two timing runs.**
  - The totals and the 1.5 s columns come from the run with the app's deadline. A missed deadline
    counts at its 1.5 s, the raw transcript being pasted.
  - For the five models that missed, the judge scored the output of the 10 s run, so at the app's
    deadline the user would see worse text than their score says.
  - That 10 s output still holds raw transcripts where a model missed even 10 s: 10 for Mistral,
    4 for Gemma. Over only the dictations each model cleaned, Mistral scores 3.19 (32 dictations)
    and Gemma 3.21 (38), against 2.66 for today's 20b on the same dictations.
- **USD per 1,000 (charged)** is the mean charged cost of the calls the relay logged, over both
  runs:
  - Mistral 34, 20b 40, Gemini 41, Gemma 63, Qwen4 67, GLM 77 and DeepSeek 80 calls;
  - 42 for gpt-oss-120b.
  Until this PR, the relay lost the log line of a streamed call when the app hung up at its
  deadline. Those calls were likely still billed, so a slow model's figure leans toward its
  shorter dictations. The relay now keeps reading and logs such calls, marked `client_closed`.
- **Failures in the 10 s run.**
  - Gemma: 3 refusals by DeepInfra for its upstream rate limit (HTTP 429), and 1 stream that
    stalled.
  - Mistral: 10 of 42 timed out at 10 s.
- **A2's Groq rows in this pass.** The judge scored A2's three Groq runs again in this pass:
  2.62, 3.07 and 3.10, against 2.52, 2.98 and 3.07 in A2's own pass. The order is the same, but
  compare within this table.
- **Groq re-timing (the two "re-timed 19 Dec" rows).** Today's 20b and Qwen 3.8 ran again on
  Groq direct, one after the other in one sitting on 19 December, 21:52 to 22:02 CET. This was
  the free quota's window before its daily reset, and 56 requests per model were left after it.
  The run used A2's configs and 7 s pacing on the same 42 saved transcripts, with
  hyperme-quality from this branch. There were no fallbacks and no failures.
  - 20b: cleanup 253 / 436 ms, total 414 / 656 with Speechmatics, 2 of 42 over 800 ms.
  - Qwen: cleanup 331 / 726 ms, total 513 / 902, 7 of 42 over 800 ms.
  - In A2's earlier sittings, which were separate, the two were level at p50 (316 and 344 ms).
    Side by side, Qwen is about 80 ms slower at p50 and about 290 ms slower at p90.
  - The re-time is timing only, with no judge run, so Ultra was not used. The judge scores stay
    the ones above.
  - This sitting is still not the OpenRouter sitting (05:16 to 05:38). It is in the evening, not
    at dawn, so it does not measure OpenRouter's overhead either.

## Reading

What the numbers say, for the owner to weigh. No default changes here.

**Commands.**

- **Mistral 5 Flash is the only model that matches Haiku direct on the commands.**
  - On the bench's own check it is slightly ahead: 94.5 % against 92.9 %, run 1 p = 0.02. That
    lead comes from the night rule: with the day not counted it is a tie, 95.3 % against 94.9 %
    (p = 0.29).
  - On end-to-end accepted commands it is a tie: 84.6 % against 86.9 %, p = 0.2 (Opus), and
    74.2 % against 76.3 %, p = 0.28 (Sol, all 480 cases).
  - It costs about two thirds as much at list price.
  - Its tail is slow: p90 3.2 s, and 101 of 1,323 answers past the 4 s deadline (Haiku: 9). In
    the mail thread it gets 174 right against Haiku's 179, with 7 past the deadline.
- **Every other model is below Haiku direct** on the bench's check, with the day counted or not.
  - All are at p < 0.001 except GLM, whose p is 0.014 with the day not counted.
  - The fields judge has every one of these but gpt-oss-120b and 20b. All are below Haiku there
    too, at p < 0.001.
  - GLM 5.3 Flash and DeepSeek v4.1 Flash come closest: 73 to 76 % accepted against 87 %, at
    p50 0.7 to 0.85 s.
  - The open gpt-oss models are the fastest (p50 0.28 to 0.39 s) and the least right: 61 % and
    70 %. On Groq, 20b also loses 15 % of answers to Groq's own argument check.
- **Haiku through OpenRouter is not the same as Haiku direct.** Its reasoning did not switch on,
  so it ran faster (0.8 s p50) and was less right (78 % accepted). A run that sends OpenRouter's
  own `reasoning` field would show what OpenRouter alone costs in time.

**Cleanup.**

- **gpt-oss-120b on Cerebras through OpenRouter is better than today's 20b and fast.**
  - It scores 3.10 against 2.62, +0.3 to +0.7.
  - Its total with Speechmatics is 533 / 719 ms p50 / p90, with 2 of 42 dictations over 800 ms
    (20b today: 4).
  - It costs about 2.5 times 20b's charged cost: USD 0.33 against 0.13 per 1,000 dictations.
  - Its score ties A2's Groq 120b and Qwen 3.8 rows (3.07 and 3.10).
  - Its times come from another sitting than Groq's rows, so they compare only roughly:
    - Groq's 120b (623 / 982) and Qwen (344 / 675) were timed in A2's daytime sittings on 17
      and 18 December.
    - These rows were timed at 05:16 to 05:38 on 19 December.
    - The evening re-time of 20b and Qwen on Groq direct (19 December, one sitting) gave 20b
      253 / 436 and Qwen 331 / 726.
    - Groq's own timings spread by about 60 ms at p50 between sittings, so a gap of that size
      between hosts is not a finding.
- **GLM, DeepSeek and Gemma score highest (3.12 to 3.21) but are too slow for 800 ms.** Their
  totals are 0.95 to 1.4 s at p50, and at the app's 1.5 s deadline they fall back to the raw
  transcript on 3 to 16 of 42 dictations.
- **Gemini 3.5 Flash-Lite sits between.** It scores 2.86 (+0.0 to +0.5), with a total of
  711 / 981 ms and 9 of 42 over 800 ms.
- **Mistral 5 Flash cannot be a cleanup model at these settings.** It does not answer in time:
  41 of 42 missed 1.5 s.
- **The OpenRouter 20b matches Groq direct's 20b on score** (a tie). Its times, about 40 ms
  slower at p50, come from another sitting and hour, so they are not a measure of OpenRouter's
  overhead.

## Caveats

- **The commands cases are synthetic**, written for the bench, never anyone's words. The three
  runs repeat the same cases, so they are not independent samples.
- **The cleanup set is small:** 42 dictations, 33 Spanish and 9 English, all from one speaker.
- **Connections were warm.** The app warms its hosts at key-down. A cold first call is slower.
- **Time of day.** Everything ran between 00:57 and 05:38 CET, a quiet time for most hosts.
  Absolute latency in the working day may be higher, Mistral's tail most of all. Comparisons
  within this study share the hour; comparisons with A2's Groq rows do not.
- **The night rule.** The general set's "today" and "tomorrow" followed the app's night rule
  (method, above). "Right, day not counted" shows how much that moves each setup.
- **One host per model**, pinned. Another host of the same model may be faster or slower, and
  OpenRouter's default routing would pick among them.
- **Haiku via OpenRouter ran without thinking** (above). It is not a measure of what OpenRouter
  adds to Haiku.
- **The judges are models.** Opus 5.5 scored blind. On the fields it has a second judge from
  another family on a sample (below). The cleanup judge is Opus alone, as in A2.
- **Load on the Mac.** Another thread loaded the Mac from 01:30 to 02:04. Calls in that window
  match the quiet ones (table below).
- **"Over 4 s" and "over 800 ms" are estimates.** Commands add 200 ms of speech. Cleanup adds
  A2's speech times, which were measured in another run.
- **"Listed" status.** All eight models are listed on OpenRouter without a preview tag. Each
  lab's own release status was not checked.

### Load check: calls during the load and after it

The table compares stages 2+3 on the general set: the 211 answers during 01:30 to 02:04 (load
about 120) against the 933 answers after 02:09 (load about 5).

| Setup | During the load: p50 / p90 ms | After: p50 / p90 ms |
| --- | --- | --- |
| gpt-oss-20b | 279 / 497 | 274 / 468 |
| gpt-oss-120b | 383 / 649 | 389 / 683 |
| Gemma 4 26b | 776 / 1,233 | 726 / 2,122 |
| Qwen4 35b | 1,067 / 1,603 | 1,116 / 1,629 |
| GLM 5.3 Flash | 817 / 1,169 | 832 / 1,248 |
| DeepSeek v4.1 Flash | 696 / 1,008 | 682 / 991 |
| Mistral 5 Flash | 1,291 / 2,816 | 1,277 / 3,266 |
| Gemini 3.5 Flash-Lite | 506 / 657 | 509 / 1,046 |
| Haiku via OpenRouter | 795 / 1,155 | 818 / 1,227 |
| Haiku direct | 1,183 / 1,845 | 1,214 / 2,133 |

## Spend

The owner's cap for paid calls in this study is USD 10, with a stop at 8 (18 December 2026). The
The owner allowed up to USD 6 of Ultra credits for the judges (19 December 2026). The second
fields pass took the total past it, to USD 6.49, and judging stopped there.

**Lesson: the overspend.** The second pass was estimated at about USD 0.8 and cost USD 2.19.
- The estimate scaled the six-setup pass by the number of answers.
- The judge's prompt carries a fixed part for each case (the rules, the case, the expected
  fields) whatever the number of setups. Six setups shared it; two setups paid almost the same
  fixed part for a third of the answers.
- Before a judge pass, estimate from a `--limit 20` run of that same set of setups, not from
  another pass. Run passes in pieces small enough that the last piece cannot cross the limit.

| Item | Paid by | USD |
| --- | --- | --- |
| Smoke tests, a stalled first run (the Mac slept), part 1, part 2 | OpenRouter key (read from OpenRouter's key endpoint) | 3.65 |
| Haiku direct, part 1 (list price, an upper bound) | Anthropic key | about 0.65 |
| Sol second judge: 150-case sample (0.27), and all 480 cases for Mistral and Haiku (0.60) | OpenAI key | 0.87 |
| **Total on API keys** (cap USD 10) | | **about 5.2** |
| Fields judge: 20-case cost check and the 6 setups (Opus 5.5) | Ultra credits | 0.17 + 3.13 |
| Cleanup judge, 11 runs (Opus 5.5) | Ultra credits | 1.00 |
| Fields judge, second pass: Gemma and Gemini Flash-Lite (Opus 5.5) | Ultra credits | 2.19 |
| **Total on Ultra credits** (owner's limit USD 6) | | **6.49** |

- The stalled first run cost about USD 0.17 on OpenRouter, and none of its answers are used. It
  stopped when the Mac went to sleep on battery; the rerun kept the Mac awake.
- No Groq quota was used. The OpenRouter gpt-oss-20b row runs on Groq's paid host through
  OpenRouter, not on the owner's free Groq key.
