# Speech and cleanup providers on the owner's clips (theme A, thread 2)

Measured 17 December 2026 on the owner's Mac (MacBookPro18,3, Apple M1 Pro, 16 GB, macOS
26.6.2), home network, with `spikes/flowbench` and `crates/hyperme-quality` at `a0e5a24` plus
this pull request's harness changes. 107 clips, about 22 minutes: p0 50, gt 29 (dictations the
owner corrected in History), gen 20 (#1020), long 8 (generated, 25 to 31 s). Counts and scores
only; no audio or text is in this repository. Method and caveats:
[the research note](../research/2026-12-17-speech-and-cleanup-providers.md).

## Speech, all 107 clips

Streamed at speaking pace (pipeline B), except OpenAI (upload, pipeline A). Time is from key
release to the final text. "List" is the same 38-term word list for every provider.

| Provider, model, word list | Clips | WER | Edits/100 | Names right | Wrong names | "Hyper" kept | Text in the right language | ms p50 / p90 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Speechmatics `melia-1` (today), no list possible | 107 | 10.2% | 7.2 | 61/103 | 1 | 12/15 | 99.1% | 142 / 226 |
| AssemblyAI STT-3.7 realtime, list | 107 | 8.4% | 6.7 | 98/103 | 0 | 13/15 | 100% | 205 / 313 |
| Soniox `stt-rt-v6` strict es+en, list | 107 | 9.0% | 9.0 | 92/103 | 4 | 14/15 | 100% | 270 / 331 |
| Soniox `stt-rt-v6` strict es+en, no list | 107 | 10.2% | 9.2 | 67/103 | 4 | 7/15 | 100% | 278 / 332 |
| Deepgram Nova-3 `multi`, list | 107 | 18.5% | 14.4 | 63/103 | 0 | 9/15 | 100% | 140 / 227 |
| Deepgram Nova-3 `multi`, no list | 107 | 19.1% | 14.8 | 44/103 | 0 | 5/15 | 100% | 135 / 203 |
| Google `gemini-transcribe-live-1`, list | 104 of 107 (3 refused: "high demand") | 8.9% | 6.8 | 89/103 | 2 | 11/15 | 100% | 456 / 609 |
| OpenAI `gpt-transcribe`, upload, list | 107 | 7.0% | 5.4 | 73/103 | 1 | 6/15 | 100% | 644 / 1304 |

The provider's own language label was wrong on 3/107 (Speechmatics), 3/107 (AssemblyAI) and
13/107 (OpenAI: "es" on 13 English clips whose text was English). Gemini does not report one.

### Own voice only (p0 and gt, 79 clips, 52 list names)

| Provider | Clips | WER | Edits/100 | Names right | Wrong names | ms p50 / p90 |
| --- | --- | --- | --- | --- | --- | --- |
| Speechmatics `melia-1` | 79 | 11.3% | 8.0 | 24/52 | 1 | 145 / 230 |
| AssemblyAI, list | 79 | 10.2% | 7.9 | 48/52 | 0 | 206 / 329 |
| Soniox strict, list | 79 | 10.5% | 10.5 | 43/52 | 2 | 270 / 330 |
| Soniox strict, no list | 79 | 11.4% | 10.5 | 28/52 | 3 | 278 / 338 |
| Deepgram, list | 79 | 21.7% | 16.6 | 23/52 | 0 | 139 / 227 |
| Deepgram, no list | 79 | 21.9% | 16.9 | 14/52 | 0 | 130 / 203 |
| Gemini, list | 76 | 10.9% | 8.2 | 43/52 | 1 | 457 / 641 |
| OpenAI upload | 79 | 7.9% | 6.1 | 35/52 | 1 | 666 / 1304 |

### By language, all clips

| Provider | WER es / en | Names right es / en | ms p50 es / en |
| --- | --- | --- | --- |
| Speechmatics `melia-1` | 10.7% / 9.5% | 29/50 / 32/53 | 150 / 139 |
| AssemblyAI, list | 10.0% / 6.5% | 49/50 / 49/53 | 221 / 188 |
| Soniox strict, list | 9.5% / 8.4% | 45/50 / 47/53 | 279 / 266 |
| Soniox strict, no list | 10.4% / 10.0% | 36/50 / 31/53 | 287 / 272 |
| Deepgram, list | 19.0% / 17.8% | 34/50 / 29/53 | 147 / 134 |
| Deepgram, no list | 19.7% / 18.4% | 23/50 / 21/53 | 150 / 120 |
| Gemini, list (49 es) | 9.6% / 8.0% | 45/50 / 44/53 | 473 / 439 |
| OpenAI upload | 8.2% / 5.6% | 38/50 / 35/53 | 650 / 624 |

### By set: WER, names right, wrong names, "Hyper" kept

| Provider | p0 (50) | gt (29) | gen (20, machine voices) | long (8, machine voices) |
| --- | --- | --- | --- | --- |
| Speechmatics `melia-1` | 12.3%, 15/30, 0 | 10.6%, 9/22, 1, Hyper 0/1 | 18.0%, 22/34, 0, Hyper 12/14 | 1.8%, 15/17, 0 |
| AssemblyAI, list | 9.0%, 28/30, 0 | 11.1%, 20/22, 0, Hyper 0/1 | 2.7%, 33/34, 0, Hyper 13/14 | 1.7%, 17/17, 0 |
| Soniox strict, list | 10.8%, 23/30, 1 | 10.2%, 20/22, 1, Hyper 0/1 | 7.1%, 32/34, 2, Hyper 14/14 | 2.2%, 17/17, 0 |
| Soniox strict, no list | 11.7%, 16/30, 1 | 11.1%, 12/22, 2, Hyper 0/1 | 16.4%, 23/34, 1, Hyper 7/14 | 2.4%, 16/17, 0 |
| Deepgram, list | 22.6%, 14/30, 0 | 20.9%, 9/22, 0, Hyper 0/1 | 13.1%, 25/34, 0, Hyper 9/14 | 4.4%, 15/17, 0 |
| Deepgram, no list | 23.1%, 6/30, 0 | 21.0%, 8/22, 0, Hyper 0/1 | 20.8%, 16/34, 0, Hyper 5/14 | 4.6%, 14/17, 0 |
| Gemini, list | 11.8%, 24/30, 1 | 9.9% (26 clips), 19/22, 0, Hyper 0/1 | 4.9%, 29/34, 1, Hyper 11/14 | 1.1%, 17/17, 0 |
| OpenAI upload | 7.2%, 18/30, 1 | 8.5%, 17/22, 0, Hyper 0/1 | 12.0%, 21/34, 0, Hyper 6/14 | 1.1%, 17/17, 0 |

## Cleanup, the same Speechmatics transcripts replayed through the app's engine

Prompt `v5`, level light, the app's 1.5 s deadline, the owner's 38-term dictionary. Time is the cleanup alone,
from its start (the replay reuses the transcripts). Edits are against the owner's gold text, mean /
median. "Long": the pasted text is over 1.5 times the gold's length and 40 characters longer; the
raw transcript itself has 1 such clip (the owner shortened it), so a model's count above 1 is
outputs that ran on (Haiku's, read by hand, answered the dictation). Sentence ends and breaks here
are counts against the gold, not positions (16 paragraph breaks, all in the long set); positions
are in the next table. Every fallback was a missed deadline, not an error.

| Model, run | Scored | Zero-edit | Edits/100 | Long | Sentence ends added | Sentence ends lost | Breaks (count, up to gold) | Breaks over gold | Fallbacks | `total_ms` p50 / p90 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No cleanup (raw transcript) | 107 | 6 | 9.9 / 6.2 | 1 | 27 | 11 | 0/16 | 0 | n/a | n/a |
| GPT-6 Luna, none, run 1 | 107 | 13 | 9.4 / 6.8 | 1 | 21 | 9 | 2/16 | 0 | 24 | 678 / 1504 |
| GPT-6 Luna, run 2 | 107 | 14 | 9.4 / 6.8 | 1 | 25 | 8 | 0/16 | 0 | 23 | 787 / 1503 |
| GPT-6 Luna, run 3 | 107 | 14 | 9.6 / 6.8 | 1 | 24 | 6 | 4/16 | 0 | 14 | 689 / 1501 |
| Haiku 5.5, thinking off, run 1 | 107 | 14 | 15.0 / 6.2 | 3 | 27 | 9 | 4/16 | 2 | 6 | 716 / 1138 |
| Haiku 5.5, run 2 | 107 | 13 | 16.2 / 6.0 | 3 | 28 | 11 | 3/16 | 2 | 3 | 699 / 1147 |
| Haiku 5.5, run 3 | 107 | 13 | 31.4 / 6.9 | 6 | 34 | 10 | 3/16 | 3 | 1 | 720 / 1064 |
| Gemini 3.1 Flash-Lite, minimal, run 1 | 107 | 14 | 10.1 / 7.0 | 0 | 22 | 9 | 11/16 | 9 | 9 | 658 / 1396 |
| Gemini 3.1 Flash-Lite, run 2 | 107 | 14 | 10.5 / 7.3 | 0 | 23 | 9 | 10/16 | 13 | 4 | 580 / 941 |

Groq ran into the account's daily limit of 100 requests per model (below), so its runs cover 71
clips (all 55 English, 16 Spanish; 8 paragraph breaks). The same 71 clips for every model:

| Model (71 clips) | Zero-edit | Edits/100 | Long | Sentence ends added | Sentence ends lost | Breaks (count, up to gold) | Breaks over gold | Fallbacks | `total_ms` p50 / p90 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No cleanup | 4 | 9.9 / 6.8 | 1 | 19 | 2 | 0/8 | 0 | n/a | n/a |
| Groq `gpt-oss-20b`, low (today) | not kept | | | | | | | 0 of 71 | 320 / 550 |
| Groq `gpt-oss-120b`, low | 6 | 10.9 / 6.2 | 1 | 15 | 1 | 2/8 | 1 | 5 | 403 / 1141 |
| Groq `qwen3.8-27b`, none | 9 | 10.2 / 7.1 | 1 | 15 | 3 | 2/8 | 1 | 1 | 267 / 484 |
| GPT-6 Luna, run 1 | 8 | 9.5 / 7.0 | 1 | 14 | 3 | 2/8 | 0 | 13 | 613 / 1503 |
| Haiku 5.5, run 1 | 10 | 15.9 / 6.3 | 3 | 20 | 2 | 2/8 | 2 | 3 | 682 / 983 |
| Gemini 3.1 Flash-Lite, run 1 | 8 | 10.2 / 7.7 | 0 | 13 | 2 | 5/8 | 6 | 6 | 635 / 1367 |

The `gpt-oss-20b` replay was stopped at 75 clips to give the owner's app its quota back; its
pasted texts were not written, so only its time and fallbacks are kept (from its log, 71 clips
answered before the daily limit).

### Where the punctuation lands

`spikes/flowbench/judge/positions.py`: each pasted text aligned with the gold word by word. A
comma in the gold text that became a sentence end, and each gold paragraph break with a break at
the same place ("in place"); pasted breaks where the gold has none are "elsewhere".

| Run | Clips | Gold commas | Comma became full stop | Gold breaks | In place | Elsewhere |
| --- | --- | --- | --- | --- | --- | --- |
| No cleanup | 107 | 214 | 15 | 16 | 0 | 0 |
| GPT-6 Luna, runs 1 / 2 / 3 | 107 | 217 to 219 | 12 / 15 / 14 | 16 | 0 / 0 / 0 | 2 / 0 / 4 |
| Haiku 5.5, runs 1 / 2 / 3 | 107 | 213 to 218 | 14 / 14 / 12 | 16 | 1 / 1 / 1 | 5 / 4 / 5 |
| Gemini 3.1 Flash-Lite, runs 1 / 2 | 107 | 209 to 213 | 12 / 11 | 16 | 8 / 8 | 12 / 15 |
| Long set alone: no cleanup | 8 | 23 | 2 | 16 | 0 | 0 |
| Long set alone: Luna / Haiku / Flash-Lite, run 1 | 8 | 23 | 1 / 1 / 1 | 16 | 0 / 1 / 8 | 2 / 4 / 5 |

The same 71 clips, run 1:

| Model | Gold commas | Comma became full stop | Gold breaks | In place | Elsewhere |
| --- | --- | --- | --- | --- | --- |
| No cleanup | 130 | 9 | 8 | 0 | 0 |
| Groq `gpt-oss-120b` | 133 | 7 | 8 | 1 | 2 |
| Groq `qwen3.8-27b` | 131 | 5 | 8 | 1 | 2 |
| GPT-6 Luna | 134 | 5 | 8 | 0 | 2 |
| Haiku 5.5 | 134 | 6 | 8 | 1 | 3 |
| Gemini 3.1 Flash-Lite | 128 | 7 | 8 | 4 | 7 |

Gold commas differ a little between runs because only gold words aligned with a pasted word count.

## Blind judge (Claude Opus 5.5, effort low), 1 to 5

Run 1 of each model. "app 20b" is what the owner's installed app pasted with `gpt-oss-20b` for
27 of the 29 gt dictations (the app's history has no `gpt-oss-20b` text for the other 2; from his
own live transcripts, not the replayed ones).

| Model | Clips | Faithful | Sentences | Paragraphs | Clean | Overall |
| --- | --- | --- | --- | --- | --- | --- |
| No cleanup | 107 | 3.72 | 3.86 | 4.77 | 3.09 | 2.89 |
| GPT-6 Luna | 107 | 3.82 | 4.33 | 4.78 | 3.67 | 3.48 |
| Haiku 5.5 | 107 | 3.71 | 4.25 | 4.79 | 3.79 | 3.38 |
| Gemini 3.1 Flash-Lite | 107 | 3.75 | 4.21 | 4.79 | 3.96 | 3.49 |
| Groq `gpt-oss-120b` | 71 | 3.77 | 4.24 | 4.86 | 3.86 | 3.42 |
| Groq `qwen3.8-27b` | 71 | 3.76 | 4.44 | 4.85 | 3.93 | 3.52 |
| Luna, Haiku, Flash-Lite on those 71 | 71 | 3.87 / 3.77 / 3.76 | 4.37 / 4.31 / 4.27 | 4.83 | 3.77 / 3.90 / 3.93 | 3.55 / 3.49 / 3.49 |
| app 20b, owner's gt only | 27 | 2.96 | 3.93 | 5.00 | 2.85 | 2.67 |
| No cleanup, owner's gt only | 27 | 3.37 | 3.59 | 5.00 | 2.67 | 2.67 |

Paired differences in "overall" against Luna, with a 95% bootstrap interval: no cleanup
-0.59 [-0.77, -0.42] (107 clips); Haiku -0.09 [-0.26, +0.07]; Flash-Lite +0.01 [-0.14, +0.17];
on 71 clips `gpt-oss-120b` -0.13 [-0.34, +0.07], `qwen3.8-27b` -0.03 [-0.20, +0.13]. Every model
beats no cleanup; none is separable from another.

## Limits met on the owner's accounts

| Provider | Limit | What happened |
| --- | --- | --- |
| Groq (org of the app's key) | 10 requests a minute and 100 a day per model, read from the 429 replies | `gpt-oss-120b` and `qwen3.8-27b` stopped at 71 clips; `gpt-oss-20b` (the app's model) hit its daily limit at clip 72 |
| AssemblyAI | "Too many concurrent sessions" (1008) after about 5 sessions in a row; the harness did not wait for each session to end before the next, so the cause may be the harness or the account tier | the run finished one clip per process, 12 s apart |
| Google Gemini | "You exceeded your current quota" (free tier) | the run finished one clip per process, 20 s apart; 3 clips refused for "high demand" |

## Spent

| Account | Estimate from list prices |
| --- | --- |
| Speech (all providers, including retries) | about USD 0.85 |
| Cleanup (Groq, OpenAI, Anthropic Haiku, Gemini) | about USD 0.15 |
| Total against the USD 5 cap | about USD 1.00 |
| Anthropic credits for the Opus judge (apart from the cap) | USD 0.95 (151,648 in / 16,163 out tokens, plus a two-clip trial) |

Estimates, not read from the providers' bills.
