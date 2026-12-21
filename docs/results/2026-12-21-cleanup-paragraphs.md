# Cleanup paragraphs, 21 December 2026 (issue 1179)

Numbers only. Machine: MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2, Wi-Fi.

## Set and measure

- 90 long dictations (400+ characters; 37 Spanish, 53 English) from the owner's history, with the
  speech transcripts replayed through the app's engine (`hyperme-quality run --reuse-raw`).
- Reference: the same 90 laid out in paragraphs by Opus 5.5, approved by the owner on 21 December
  2026. They keep the raw words, so only layout is scored: `hyperme-quality layout`.
- Break F1: a break of the output is right when a reference break is within one sentence of it.
  Break ratio: breaks found / breaks in the reference (153 in all). Comma, full stop, question mark
  and capital F1 count only the words both texts share.
- Dev split: every third sample by name (30), used to tune; held-out: the other 60.

## Before and after, same model outputs

The change is a step after the model (`AppStyle::finish`), so "after" is the same outputs run
through this build's step (`layout --finish Claude`). Only whitespace changes, so punctuation is
identical by construction.

| Cleanup | Set | Break F1 (pooled) | Break ratio | Comma F1 | Stop F1 | Question F1 | Capital F1 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Groq gpt-oss-20b (default), before | all 90 | 0.04 | 0.06 | 0.81 | 0.93 | 0.83 | 0.95 |
| Groq gpt-oss-20b (default), after | all 90 | 0.71 | 0.82 | 0.81 | 0.93 | 0.83 | 0.95 |
| Groq gpt-oss-20b (default), before | held-out 60 | 0.04 | 0.08 | 0.83 | 0.93 | 0.83 | 0.95 |
| Groq gpt-oss-20b (default), after | held-out 60 | 0.72 | 0.85 | 0.83 | 0.93 | 0.83 | 0.95 |
| Anthropic Haiku 5.5, before | all 90 | 0.04 | 0.03 | 0.79 | 0.89 | 0.86 | 0.92 |
| Anthropic Haiku 5.5, after | all 90 | 0.68 | 0.75 | 0.79 | 0.89 | 0.86 | 0.92 |
| Speech transcript, no cleanup | all 90 | 0.00 | 0.00 | 0.80 | 0.92 | 0.82 | 0.95 |

By language, Groq after, all 90: English break F1 0.75 (ratio 0.80), Spanish 0.66 (0.84).

A fresh Haiku run with the new build gave break F1 0.65 and punctuation within 0.01 of its first
run (the model's own run-to-run spread).

## Prompt only (not shipped)

A stronger paragraph rule in the prompt (`v6`: where to break, paragraphs of 30 to 80 words) on
the 30 dev samples, deadline lifted to 10 s:

| Cleanup | Prompt | Break F1 | Break ratio |
| --- | --- | --- | --- |
| Groq gpt-oss-20b | v5 (today) | 0.04 | 0.02 |
| Groq gpt-oss-20b | v6 | 0.00 | 0.02 |
| Haiku 5.5 | v5 (today) | 0.21 | 0.29 |
| Haiku 5.5 | v6 | 0.29 | 0.47 |

The default model ignores the rule, so the prompt stays `v5`.

## Latency and cost per dictation

| Cleanup | Cleanup p50 / p90 ms (replay, 90) | Deadline fallbacks (1500 ms) | Key release to text p50 / p90 ms | Cost per dictation (estimate) |
| --- | --- | --- | --- | --- |
| Groq gpt-oss-20b | 417 / 665 | 0 of 90 | 656 / 974 (142 real dictations of 65+ words, timing log) | about $0.00012 |
| Haiku 5.5 | 1312 / 1503 | 29 of 90 | about 1480 / 1790 (replay plus speech's 167 / 286) | about $0.00015 |

- The paragraph step adds no call and no cost; it is string work on one text.
- Key release to text for the default stays under the 800 ms budget at the median; its p90 for
  long dictations was already over it before this change.
- Cost: about 500 input and 200 to 280 output tokens per long dictation, at the catalogue prices
  ($0.075 / $0.30 and $0.10 / $0.50 per million).

## Spend of this work

Haiku: about 270 calls, about $0.04. Groq: free tier; its daily quota ran out at the last run, so
that run's numbers are not used (the table above scores the earlier run's outputs).
