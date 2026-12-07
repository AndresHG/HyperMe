# Command models with reasoning and Claude, 5 December 2026

Spec 27, stage 3 (the one tool call that fills a command's fields), issue
[#547](https://github.com/AndresHG/hyperme/issues/547). The owner asked for the model chosen on
accuracy first, with up to about a second more allowed, with Claude Haiku 5.5 and price in the
comparison.

**Result.** All eight setups were within two cases of each other: 51 to 54 of 55 right, with no
failures. Three reached 54:
- `gpt-6.1-terra` at effort none, at USD 0.88 per 1,000 commands;
- Claude Haiku 5.5 at effort low, at USD 0.23;
- Claude Sonnet 5.5 with thinking off (`between-tools`), at USD 4.18.

Luna on Chat Completions at effort none, the owner's setting today, reached 52, at USD 0.09.

Luna gained a little from reasoning through the Responses API: 51, 52 and 53 at efforts none,
low and medium. Medium cost more time: three cases over the deadline, against none for Luna on
Chat Completions. Haiku 5.5 at low effort was the most accurate of the cheaper setups. Its
release-to-card time was 1,479 ms at the median (p90 2,502), against 1,290 ms (p90 1,852) for
the owner's current Luna setting. One run of 55 synthetic cases cannot separate a two-case spread, so this is a
direction, not a verdict.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-05, 18:35 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Commit | b1081ae (PR 549, on PRs 541 and 548) |
| Tool | `flowbench --commands` ([README, section 9](../../spikes/flowbench/README.md)) |
| Cases | 55 synthetic texts in [`commands.json`](../../spikes/flowbench/commands.json), 29 English and 26 Spanish; no one's audio or transcripts |
| Runs | 1 |
| Stage 1 | The default config's keyword rows, with a GitHub account connected |
| Stage 2 | Groq `openai/gpt-oss-20b`, effort low, asked once per case; every stage 3 model gets its answer (17 cases) |
| Stage 3 | The app's own requests: Chat Completions (`openai`), the Responses API (`openai-responses`), or Anthropic's Messages API (`anthropic-messages`); one retry of an invalid call |
| Speech | 200 ms added for release to card (one value, as in earlier runs) |
| Price | Stage 3's tokens from each provider's `usage`, over the cases stage 3 answered (51 of 55; stage 2 sent the 4 dictation cases straight to paste), at list prices from the app's catalogue. It is an upper bound: cached input is priced in full. Haiku 5.5's list price is the same as Luna's (USD 0.10 in and 0.50 out per million, prompts up to 100,000 tokens; platform.claude.com/docs/en/about-claude/pricing, checked 2026-12-05). It costs more per command because it sends about twice the input tokens |

## Results

| Stage 3 model | Right of 55 | Wrong tool | Pasted as dictation | Failed | Stage 3 p50 / p90 ms | Release to card p50 / p90 ms | Over 4 s | Tokens in / out | USD per 1,000 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Luna, Chat Completions, none (owner's setting) | 52 | 1 | 2 | 0 | 1034 / 1515 | 1290 / 1852 | 0 | 693 / 38 | 0.089 |
| Luna, Responses, none | 51 | 1 | 3 | 0 | 978 / 1441 | 1200 / 1796 | 0 | 690 / 67 | 0.103 |
| Luna, Responses, low | 52 | 1 | 2 | 0 | 898 / 1958 | 1062 / 2517 | 1 | 690 / 103 | 0.121 |
| Luna, Responses, medium | 53 | 1 | 1 | 0 | 1359 / 2660 | 1559 / 3225 | 3 | 690 / 195 | 0.167 |
| Terra, Chat Completions, none | 54 | 0 | 1 | 0 | 1445 / 1761 | 1665 / 2172 | 0 | 693 / 37 | 0.879 |
| Haiku 5.5, thinking off | 52 | 2 | 1 | 0 | 1097 / 1334 | 1301 / 1808 | 0 | 1580 / 92 | 0.204 |
| Haiku 5.5, effort low | 54 | 0 | 1 | 0 | 1279 / 2042 | 1479 / 2502 | 0 | 1458 / 167 | 0.230 |
| Sonnet 5.5, between-tools | 54 | 0 | 1 | 0 | 2021 / 2421 | 2242 / 2881 | 1 | 1525 / 112 | 4.177 |

Every setup got the day right on all 19 cases that check one. No request failed, and no call
was invalid after its retry. Stage 2 took 355 ms at the median (p90 592). The 429s of the
16:57 run did not come back once stage 2 was asked once per case.

## Misses by case

- **es-chg-1: every setup pasted it as dictation.** It has nothing to do with which model
  runs stage 3. No keyword row matches the Spanish words for "mark as done", so stage 1 hands
  the case to the classifier, and every row ends at dictation. The tasks row's Spanish words have
  "terminé" and "he terminado" but not "marca" or "hecho/hecha". The report names cases by id
  only, so it cannot show whether the classifier or stage 3 chose dictation.
- **en-chg-3: five of eight chose `add_tasks`** instead of `update_task` for a dependency
  ("can't start until …"); the keyword "finished" routes it to the tasks row. Only Terra, Haiku
  at low effort and Sonnet got it right. That points at the stage 3 prompt saying too little
  about dependencies.
- **es-chg-5** (Luna on Chat Completions, and via Responses at none and low), **es-chg-4** (Luna via Responses,
  none) and **es-chg-2** (Haiku thinking off): one-offs inside the two-case spread.

## Caveats

- One run of 55 synthetic cases: a spread of two cases is within the noise. More runs, and the
  owner's own commands, are needed before changing the default.
- Prices are list prices on the cases stage 3 answered, an upper bound.
- Release to card uses one 200 ms speech time, not the owner's trace store.
- The default Commands model is unchanged (Groq `openai/gpt-oss-20b`, low). It was not in this
  run.

## Stage 2 on OpenAI Decisions (6 December 2026)

Stage 2 alone, on 75 cases left to stage 2 over 3 runs: OpenAI Decisions (`gpt-6-luna`) 222 of 225
right at 175 / 306 ms p50 / p90, against Groq `openai/gpt-oss-20b` 200 of 225 at 309 / 427 ms.
Details, the verdict by spec 567 R-30 and the caveats: `2026-12-06-stage2-decisions.md`.
