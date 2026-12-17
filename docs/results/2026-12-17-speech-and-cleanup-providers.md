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

### WER by set

| Provider | p0 (50) | gt (29) | gen (20) | long (8) |
| --- | --- | --- | --- | --- |
| Speechmatics `melia-1` | 12.3% | 10.6% | 18.0% | 1.8% |
| AssemblyAI, list | 9.0% | 11.1% | 2.7% | 1.7% |
| Soniox strict, list | 10.8% | 10.2% | 7.1% | 2.2% |
| Soniox strict, no list | 11.7% | 11.1% | 16.4% | 2.4% |
| Deepgram, list | 22.6% | 20.9% | 13.1% | 4.4% |
| Deepgram, no list | 23.1% | 21.0% | 20.8% | 4.6% |
| Gemini, list | 11.8% | 9.9% (26) | 4.9% | 1.1% |
| OpenAI upload | 7.2% | 8.5% | 12.0% | 1.1% |

## Cleanup, the same Speechmatics transcripts replayed through the app's engine

Prompt `v5`, level light, the app's 1.5 s deadline, the owner's 38-term dictionary. Edits are
against the owner's gold text, mean / median. "Ran on": the pasted text is over 1.5 times the
gold's length and 40 characters longer (the model answered the dictation instead of cleaning it).
Full stops and breaks are counted against the gold (16 paragraph breaks, all in the long set).

| Model, run | Scored | Zero-edit | Edits/100 | Ran on | Full stops added | Full stops lost | Breaks kept | Breaks added | Fallbacks | `total_ms` p50 / p90 |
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

| Model (71 clips) | Zero-edit | Edits/100 | Ran on | Full stops added | Full stops lost | Breaks kept | Breaks added | Fallbacks | `total_ms` p50 / p90 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No cleanup | 4 | 9.9 / 6.8 | 1 | 19 | 2 | 0/8 | 0 | n/a | n/a |
| Groq `gpt-oss-20b`, low (today) | not kept | | | | | | | 0 of 71 | 320 / 550 |
| Groq `gpt-oss-120b`, low | 6 | 10.9 / 6.2 | 1 | 15 | 1 | 2/8 | 1 | 5 | 403 / 1141 |
| Groq `qwen3.8-27b`, none | 9 | 10.2 / 7.1 | 1 | 15 | 3 | 2/8 | 1 | 1 | 267 / 484 |
| GPT-6 Luna | 8 | 9.5 / 7.0 | 1 | 14 | 3 | 2/8 | 0 | see above | see above |
| Haiku 5.5 | 10 | 15.9 / 6.3 | 3 | 20 | 2 | 2/8 | 2 | see above | see above |
| Gemini 3.1 Flash-Lite | 8 | 10.2 / 7.7 | 0 | 13 | 2 | 5/8 | 6 | see above | see above |

The `gpt-oss-20b` replay was stopped at 75 clips to give the owner's app its quota back; its
pasted texts were not written, so only its time and fallbacks are kept (from its log, 71 clips
answered before the daily limit).

## Blind judge (Claude Opus 5.5, effort low), 1 to 5

Run 1 of each model. "app 20b" is what the owner's installed app pasted with `gpt-oss-20b` for
the 27 gt dictations (from his own live transcripts, not the replayed ones).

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
| AssemblyAI | "Too many concurrent sessions" (1008) after about 5 sessions in a row, though each ended cleanly | the run finished one clip per process, 12 s apart |
| Google Gemini | "You exceeded your current quota" (free tier) | the run finished one clip per process, 20 s apart; 3 clips refused for "high demand" |

## Spent

| Account | Estimate from list prices |
| --- | --- |
| Speech (all providers, including retries) | about USD 0.85 |
| Cleanup (Groq, OpenAI, Anthropic Haiku, Gemini) | about USD 0.15 |
| Total against the USD 5 cap | about USD 1.00 |
| Anthropic credits for the Opus judge (apart from the cap) | USD 0.95 (151,648 in / 16,163 out tokens, plus a two-clip trial) |

Estimates, not read from the providers' bills.
