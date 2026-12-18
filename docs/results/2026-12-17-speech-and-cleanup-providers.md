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

## Round 2, 17 December 2026 (the full comparison)

Machine: the owner's Mac, home connection, evening of 17 December 2026. Sets: p0 (50, his voice reading),
gt (29, his corrected History dictations), es30 (30 Spanish machine voices, new), gen (20), long (8). "voice" = p0 + gt.
Intervals: paired bootstrap 95%, 10,000 draws by clip, against the named baseline; "(tie)" when it crosses 0; "(small)" when n < 15.

### Speech, per set (baseline: speechmatics)

| Group | Run | n | WER | Names right | Hyper kept | Wrong names | Counts | WER: vs speechmatics, 95% interval | Names right: vs speechmatics, 95% interval | Hyper kept: vs speechmatics, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | speechmatics | 79 | 11.3% | 46.2% | 0.0% | 1 | names 24/52, Hyper 0/1 | baseline | baseline | baseline |
| voice | assemblyai | 79 | 10.2% | 92.3% | 0.0% | 0 | names 48/52, Hyper 0/1 | -3.6 to +1.4 (tie) (n=79) | +32.9 to +61.5 (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | deepgram-list | 79 | 21.7% | 44.2% | 0.0% | 0 | names 23/52, Hyper 0/1 | +8.2 to +12.5 (n=79) | -14.0 to +9.4 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | deepgram-nolist | 79 | 21.9% | 26.9% | 0.0% | 0 | names 14/52, Hyper 0/1 | +8.4 to +12.8 (n=79) | -30.0 to -9.1 (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | gemini-list | 76 | 10.9% | 82.7% | 0.0% | 1 | names 43/52, Hyper 0/1 | -2.2 to +1.8 (tie) (n=76) | +22.0 to +51.9 (n=76) | +0.0 to +0.0 (tie) (n=76) |
| voice | openai-upload | 79 | 7.9% | 67.3% | 0.0% | 1 | names 35/52, Hyper 0/1 | -5.6 to -1.7 (n=79) | +4.9 to +35.9 (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | soniox-list | 79 | 10.5% | 82.7% | 0.0% | 2 | names 43/52, Hyper 0/1 | -3.1 to +1.2 (tie) (n=79) | +21.7 to +52.9 (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | soniox-nolist | 79 | 11.4% | 53.8% | 0.0% | 3 | names 28/52, Hyper 0/1 | -2.2 to +2.1 (tie) (n=79) | -2.2 to +18.5 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | speechmatics-enhanced-list | 79 | 12.6% | 94.2% | 100.0% | 1 | names 49/52, Hyper 1/1 | -0.8 to +3.1 (tie) (n=79) | +35.2 to +63.0 (n=79) | +100.0 to +100.0 (n=79) |
| voice-es | speechmatics | 38 | 11.4% | 52.0% | – | 1 | names 13/25, Hyper 0/0 | baseline | baseline | baseline |
| voice-es | assemblyai | 38 | 11.8% | 100.0% | – | 0 | names 25/25, Hyper 0/0 | -3.3 to +4.2 (tie) (n=38) | +31.6 to +68.4 (n=38) | – (n=38) |
| voice-es | deepgram-list | 38 | 22.2% | 48.0% | – | 0 | names 12/25, Hyper 0/0 | +8.2 to +13.9 (n=38) | -21.1 to +11.1 (tie) (n=38) | – (n=38) |
| voice-es | deepgram-nolist | 38 | 22.6% | 28.0% | – | 0 | names 7/25, Hyper 0/0 | +8.6 to +14.2 (n=38) | -45.0 to -8.3 (n=38) | – (n=38) |
| voice-es | gemini-list | 35 | 11.8% | 88.0% | – | 0 | names 22/25, Hyper 0/0 | -0.9 to +3.2 (tie) (n=35) | +14.3 to +57.9 (n=35) | – (n=35) |
| voice-es | openai-upload | 38 | 9.7% | 64.0% | – | 0 | names 16/25, Hyper 0/0 | -4.0 to +0.2 (tie) (n=38) | -13.3 to +28.2 (tie) (n=38) | – (n=38) |
| voice-es | soniox-list | 38 | 10.9% | 84.0% | – | 0 | names 21/25, Hyper 0/0 | -3.2 to +2.0 (tie) (n=38) | +11.8 to +51.9 (n=38) | – (n=38) |
| voice-es | soniox-nolist | 38 | 11.9% | 60.0% | – | 2 | names 15/25, Hyper 0/0 | -2.1 to +2.9 (tie) (n=38) | -9.5 to +22.2 (tie) (n=38) | – (n=38) |
| voice-es | speechmatics-enhanced-list | 38 | 13.4% | 96.0% | – | 0 | names 24/25, Hyper 0/0 | -0.8 to +4.4 (tie) (n=38) | +26.9 to +62.5 (n=38) | – (n=38) |
| voice-en | speechmatics | 41 | 11.3% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | baseline | baseline | baseline |
| voice-en | assemblyai | 41 | 8.0% | 85.2% | 0.0% | 0 | names 23/27, Hyper 0/1 | -5.9 to -1.1 (n=41) | +23.8 to +70.0 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-list | 41 | 20.9% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | +6.4 to +13.3 (n=41) | -18.2 to +16.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-nolist | 41 | 21.1% | 25.9% | 0.0% | 0 | names 7/27, Hyper 0/1 | +6.4 to +13.4 (n=41) | -27.1 to +0.0 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | gemini-list | 41 | 9.8% | 77.8% | 0.0% | 1 | names 21/27, Hyper 0/1 | -5.1 to +1.6 (tie) (n=41) | +16.3 to +60.9 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | openai-upload | 41 | 5.6% | 70.4% | 0.0% | 1 | names 19/27, Hyper 0/1 | -9.5 to -2.7 (n=41) | +5.6 to +57.1 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-list | 41 | 10.0% | 81.5% | 0.0% | 2 | names 22/27, Hyper 0/1 | -5.3 to +2.2 (tie) (n=41) | +18.2 to +68.2 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-nolist | 41 | 10.8% | 48.1% | 0.0% | 1 | names 13/27, Hyper 0/1 | -4.6 to +3.0 (tie) (n=41) | +0.0 to +26.1 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | speechmatics-enhanced-list | 41 | 11.5% | 92.6% | 100.0% | 1 | names 25/27, Hyper 1/1 | -2.7 to +2.8 (tie) (n=41) | +31.7 to +78.6 (n=41) | +100.0 to +100.0 (n=41) |
| p0 | speechmatics | 50 | 12.3% | 50.0% | – | 0 | names 15/30, Hyper 0/0 | baseline | baseline | baseline |
| p0 | assemblyai | 50 | 9.0% | 93.3% | – | 0 | names 28/30, Hyper 0/0 | -5.9 to -0.9 (n=50) | +25.9 to +64.0 (n=50) | – (n=50) |
| p0 | deepgram-list | 50 | 22.6% | 46.7% | – | 0 | names 14/30, Hyper 0/0 | +6.5 to +14.5 (n=50) | -23.1 to +16.2 (tie) (n=50) | – (n=50) |
| p0 | deepgram-nolist | 50 | 23.1% | 20.0% | – | 0 | names 6/30, Hyper 0/0 | +6.9 to +15.1 (n=50) | -44.8 to -14.8 (n=50) | – (n=50) |
| p0 | gemini-list | 50 | 11.8% | 80.0% | – | 1 | names 24/30, Hyper 0/0 | -2.8 to +1.7 (tie) (n=50) | +12.1 to +52.0 (n=50) | – (n=50) |
| p0 | openai-upload | 50 | 7.2% | 60.0% | – | 1 | names 18/30, Hyper 0/0 | -7.8 to -2.7 (n=50) | -9.4 to +28.6 (tie) (n=50) | – (n=50) |
| p0 | soniox-list | 50 | 10.8% | 76.7% | – | 1 | names 23/30, Hyper 0/0 | -4.1 to +1.2 (tie) (n=50) | +10.7 to +45.8 (n=50) | – (n=50) |
| p0 | soniox-nolist | 50 | 11.7% | 53.3% | – | 1 | names 16/30, Hyper 0/0 | -3.2 to +2.1 (tie) (n=50) | -8.7 to +16.0 (tie) (n=50) | – (n=50) |
| p0 | speechmatics-enhanced-list | 50 | 10.8% | 100.0% | – | 0 | names 30/30, Hyper 0/0 | -3.7 to +0.5 (tie) (n=50) | +33.3 to +71.4 (n=50) | – (n=50) |
| gt | speechmatics | 29 | 10.6% | 40.9% | 0.0% | 1 | names 9/22, Hyper 0/1 | baseline | baseline | baseline |
| gt | assemblyai | 29 | 11.1% | 90.9% | 0.0% | 0 | names 20/22, Hyper 0/1 | -2.9 to +4.5 (tie) (n=29) | +29.4 to +76.5 (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | deepgram-list | 29 | 20.9% | 40.9% | 0.0% | 0 | names 9/22, Hyper 0/1 | +8.2 to +12.6 (n=29) | +0.0 to +0.0 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | deepgram-nolist | 29 | 21.0% | 36.4% | 0.0% | 0 | names 8/22, Hyper 0/1 | +8.3 to +12.6 (n=29) | -9.8 to +0.0 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | gemini-list | 26 | 9.9% | 86.4% | 0.0% | 0 | names 19/22, Hyper 0/1 | -3.3 to +3.2 (tie) (n=26) | +23.1 to +69.2 (n=26) | +0.0 to +0.0 (tie) (n=26) |
| gt | openai-upload | 29 | 8.5% | 77.3% | 0.0% | 0 | names 17/22, Hyper 0/1 | -5.1 to +0.3 (tie) (n=29) | +9.1 to +60.0 (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | soniox-list | 29 | 10.2% | 90.9% | 0.0% | 1 | names 20/22, Hyper 0/1 | -3.7 to +2.7 (tie) (n=29) | +25.0 to +80.0 (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | soniox-nolist | 29 | 11.1% | 54.5% | 0.0% | 2 | names 12/22, Hyper 0/1 | -3.0 to +3.6 (tie) (n=29) | +0.0 to +35.0 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | speechmatics-enhanced-list | 29 | 14.0% | 86.4% | 100.0% | 1 | names 19/22, Hyper 1/1 | +0.5 to +6.3 (n=29) | +23.1 to +68.8 (n=29) | +100.0 to +100.0 (n=29) |
| es30 | speechmatics | 30 | 8.5% | 63.3% | 30.0% | 0 | names 31/49, Hyper 3/10 | baseline | baseline | baseline |
| es30 | assemblyai | 26 | 3.9% | 100.0% | 100.0% | 0 | names 43/43, Hyper 7/7 | -10.5 to +0.0 (tie) (n=26) | +18.4 to +54.1 (n=26) | +33.3 to +100.0 (n=26) |
| es30 | soniox-list | 30 | 4.5% | 85.7% | 40.0% | 0 | names 42/49, Hyper 4/10 | -9.7 to -0.3 (n=30) | +11.5 to +35.3 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| es30 | speechmatics-enhanced-list | 30 | 4.0% | 79.6% | 40.0% | 0 | names 39/49, Hyper 4/10 | -10.1 to -1.0 (n=30) | +4.3 to +30.2 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| gen | speechmatics | 20 | 18.0% | 64.7% | 85.7% | 0 | names 22/34, Hyper 12/14 | baseline | baseline | baseline |
| gen | assemblyai | 20 | 2.7% | 97.1% | 92.9% | 0 | names 33/34, Hyper 13/14 | -24.4 to -7.4 (n=20) | +16.7 to +47.4 (n=20) | +0.0 to +23.1 (tie) (n=20) |
| gen | deepgram-list | 20 | 13.1% | 73.5% | 64.3% | 0 | names 25/34, Hyper 9/14 | -15.3 to +3.9 (tie) (n=20) | -5.9 to +23.7 (tie) (n=20) | -50.0 to +8.3 (tie) (n=20) |
| gen | deepgram-nolist | 20 | 20.8% | 47.1% | 35.7% | 0 | names 16/34, Hyper 5/14 | -7.0 to +11.4 (tie) (n=20) | -33.3 to -2.9 (n=20) | -76.9 to -23.5 (n=20) |
| gen | gemini-list | 20 | 4.9% | 85.3% | 78.6% | 1 | names 29/34, Hyper 11/14 | -22.7 to -5.0 (n=20) | +5.6 to +36.4 (n=20) | -33.3 to +16.7 (tie) (n=20) |
| gen | openai-upload | 20 | 12.0% | 61.8% | 42.9% | 0 | names 21/34, Hyper 6/14 | -17.3 to +4.4 (tie) (n=20) | -21.2 to +16.1 (tie) (n=20) | -69.2 to -16.7 (n=20) |
| gen | soniox-list | 20 | 7.1% | 94.1% | 100.0% | 2 | names 32/34, Hyper 14/14 | -21.1 to -2.2 (n=20) | +14.3 to +45.2 (n=20) | +0.0 to +35.7 (tie) (n=20) |
| gen | soniox-nolist | 20 | 16.4% | 67.6% | 50.0% | 1 | names 23/34, Hyper 7/14 | -14.3 to +10.3 (tie) (n=20) | -18.2 to +22.2 (tie) (n=20) | -61.5 to -12.5 (n=20) |
| gen | speechmatics-enhanced-list | 20 | 10.4% | 79.4% | 92.9% | 5 | names 27/34, Hyper 13/14 | -18.5 to +2.1 (tie) (n=20) | -6.2 to +34.3 (tie) (n=20) | +0.0 to +23.1 (tie) (n=20) |
| long | speechmatics | 8 (small) | 1.8% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | baseline | baseline | baseline |
| long | assemblyai | 8 (small) | 1.7% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.1 to +0.7 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | deepgram-list | 8 (small) | 4.4% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | +1.5 to +3.6 (n=8) | -14.3 to +16.7 (tie) (n=8) | – (n=8) |
| long | deepgram-nolist | 8 (small) | 4.6% | 82.4% | – | 0 | names 14/17, Hyper 0/0 | +1.6 to +4.0 (n=8) | -28.6 to +16.7 (tie) (n=8) | – (n=8) |
| long | gemini-list | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | openai-upload | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-list | 8 (small) | 2.2% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -0.7 to +1.2 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-nolist | 8 (small) | 2.4% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | -0.6 to +1.6 (tie) (n=8) | -15.0 to +25.0 (tie) (n=8) | – (n=8) |
| long | speechmatics-enhanced-list | 8 (small) | 1.8% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | +0.0 to +0.0 (tie) (n=8) | +0.0 to +16.7 (tie) (n=8) | – (n=8) |
| all | speechmatics | 137 | 9.9% | 60.5% | 60.0% | 1 | names 92/152, Hyper 15/25 | baseline | baseline | baseline |
| all | assemblyai | 133 | 7.7% | 96.6% | 90.9% | 0 | names 141/146, Hyper 20/22 | -4.2 to -0.1 (n=133) | +27.1 to +44.4 (n=133) | +9.5 to +47.4 (n=133) |
| all | deepgram-list | 107 | 18.5% | 61.2% | 60.0% | 0 | names 63/103, Hyper 9/15 | +6.3 to +10.3 (n=107) | -6.2 to +10.1 (tie) (n=107) | -50.0 to +8.3 (tie) (n=107) |
| all | deepgram-nolist | 107 | 19.1% | 42.7% | 33.3% | 0 | names 44/103, Hyper 5/15 | +7.0 to +10.9 (n=107) | -25.0 to -8.1 (n=107) | -75.0 to -20.0 (n=107) |
| all | gemini-list | 104 | 8.9% | 86.4% | 73.3% | 2 | names 89/103, Hyper 11/15 | -2.7 to +0.7 (tie) (n=104) | +17.6 to +37.1 (n=104) | -30.8 to +16.7 (tie) (n=104) |
| all | openai-upload | 107 | 7.0% | 70.9% | 40.0% | 1 | names 73/103, Hyper 6/15 | -4.9 to -1.6 (n=107) | +0.8 to +22.2 (n=107) | -66.7 to -15.4 (n=107) |
| all | soniox-list | 137 | 8.3% | 88.2% | 72.0% | 4 | names 134/152, Hyper 18/25 | -3.4 to -0.0 (n=137) | +20.0 to +35.4 (n=137) | +0.0 to +26.1 (tie) (n=137) |
| all | soniox-nolist | 107 | 10.2% | 65.0% | 46.7% | 4 | names 67/103, Hyper 7/15 | -1.8 to +1.8 (tie) (n=107) | -3.3 to +15.1 (tie) (n=107) | -58.8 to -9.1 (n=107) |
| all | speechmatics-enhanced-list | 137 | 9.7% | 86.2% | 72.0% | 6 | names 131/152, Hyper 18/25 | -2.0 to +1.3 (tie) (n=137) | +17.1 to +34.4 (n=137) | +0.0 to +26.3 (tie) (n=137) |

### Commands through the app's router and stage 1 (no model called)

| Run, language | Commands | Transcribed | Routed as a command | Same stage 1 as gold | Pasted as dictation |
|---|---|---|---|---|---|
| speechmatics, es | 17 | 17 | 8 | 7 | 9 |
| speechmatics, en | 8 | 8 | 7 | 7 | 1 |
| speechmatics, all | 25 | 25 | 15 | 14 | 10 |
| speechmatics-enhanced-list, es | 17 | 17 | 10 | 8 | 7 |
| speechmatics-enhanced-list, en | 8 | 8 | 8 | 6 | 0 |
| speechmatics-enhanced-list, all | 25 | 25 | 18 | 14 | 7 |
| assemblyai, es | 17 | 14 | 13 | 13 | 1 |
| assemblyai, en | 8 | 8 | 7 | 7 | 1 |
| assemblyai, all | 25 | 22 | 20 | 20 | 2 |
| soniox-list, es | 17 | 17 | 11 | 9 | 6 |
| soniox-list, en | 8 | 8 | 7 | 7 | 1 |
| soniox-list, all | 25 | 25 | 18 | 16 | 7 |
| soniox-nolist, es | 17 | 7 | 5 | 4 | 2 |
| soniox-nolist, en | 8 | 8 | 2 | 2 | 6 |
| soniox-nolist, all | 25 | 15 | 7 | 6 | 8 |
| deepgram-list, es | 17 | 7 | 6 | 5 | 1 |
| deepgram-list, en | 8 | 8 | 3 | 3 | 5 |
| deepgram-list, all | 25 | 15 | 9 | 8 | 6 |
| gemini-list, es | 17 | 7 | 6 | 6 | 1 |
| gemini-list, en | 8 | 8 | 6 | 6 | 2 |
| gemini-list, all | 25 | 15 | 12 | 12 | 3 |
| openai-upload, es | 17 | 7 | 5 | 5 | 2 |
| openai-upload, en | 8 | 8 | 1 | 1 | 7 |
| openai-upload, all | 25 | 15 | 6 | 6 | 9 |

### AssemblyAI back to back (run B): 20 sessions in one process

| Mode | Passed | Refused | Pattern |
|---|---|---|---|
| Without waiting for close | 10 | 10 | 5 passed, refusals, 5 more after the minute turned, then refusals |
| Waiting for each Termination | 6 | 14 | 6 passed, then refusals |

### Estimated time, key release to cleaned text, per clip (speech + cleanup measured apart)

| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
|---|---|---|---|---|---|---|---|
| sm-none | voice | 79 | 145 / 226 | none | 145 / 226 | 0/79 | 0/0 |
| sm-none | es30 | 30 | 142 / 231 | none | 142 / 231 | 0/30 | 0/0 |
| sm-none | all | 137 | 142 / 226 | none | 142 / 226 | 0/137 | 0/0 |
| sm-luna | voice | 79 | 145 / 226 | 681 / 1504 | 843 / 1667 | 46/79 | 17/79 |
| sm-luna | es30 | 30 | 142 / 231 | 653 / 1502 | 786 / 1676 | 15/30 | 7/30 |
| sm-luna | all | 137 | 142 / 226 | 675 / 1503 | 829 / 1667 | 75/137 | 31/137 |
| sm-haiku | voice | 79 | 145 / 226 | 732 / 1133 | 899 / 1330 | 53/79 | 4/79 |
| sm-haiku | es30 | 30 | 142 / 231 | 664 / 951 | 860 / 1135 | 19/30 | 0/30 |
| sm-haiku | all | 137 | 142 / 226 | 710 / 1068 | 879 / 1281 | 87/137 | 6/137 |
| sm-opus-ref | voice | 79 | 145 / 226 | 2260 / 4133 | 2386 / 4275 | 79/79 | 0/79 |
| sm-opus-ref | es30 | 30 | 142 / 231 | 1881 / 3681 | 2042 / 3793 | 30/30 | 0/30 |
| sm-opus-ref | all | 137 | 142 / 226 | 2127 / 3887 | 2304 / 4034 | 137/137 | 0/137 |
| sm-gemini-fl | voice | 79 | 145 / 226 | 660 / 1451 | 803 / 1581 | 41/79 | 8/79 |
| sm-gemini-fl | all | 107 | 142 / 220 | 658 / 1367 | 801 / 1534 | 54/107 | 9/107 |
| sm-120b | voice | 57 | 140 / 213 | 430 / 892 | 574 / 1018 | 13/57 | 3/57 |
| sm-120b | all | 71 | 140 / 208 | 403 / 1141 | 558 / 1270 | 15/71 | 5/71 |
| sm-qwen | voice | 57 | 140 / 213 | 246 / 481 | 429 / 656 | 4/57 | 0/57 |
| sm-qwen | all | 71 | 140 / 208 | 267 / 484 | 436 / 656 | 4/71 | 1/71 |
| sm-luna-run2 | voice | 79 | 145 / 226 | 905 / 1503 | 1058 / 1649 | 55/79 | 18/79 |
| sm-luna-run2 | all | 107 | 142 / 220 | 787 / 1502 | 938 / 1647 | 66/107 | 23/107 |
| sm-haiku-run2 | voice | 79 | 145 / 226 | 720 / 1133 | 885 / 1306 | 56/79 | 2/79 |
| sm-haiku-run2 | all | 107 | 142 / 220 | 699 / 1133 | 853 / 1306 | 67/107 | 3/107 |
| sm-gemini-fl-run2 | voice | 79 | 145 / 226 | 614 / 941 | 797 / 1114 | 39/79 | 2/79 |
| sm-gemini-fl-run2 | all | 107 | 142 / 220 | 580 / 937 | 784 / 1094 | 48/107 | 4/107 |
| aa-none | voice | 79 | 206 / 321 | none | 206 / 321 | 0/79 | 0/0 |
| aa-none | es30 | 26 | 191 / 258 | none | 191 / 258 | 0/26 | 0/0 |
| aa-none | all | 133 | 204 / 298 | none | 204 / 298 | 0/133 | 0/0 |
| aa-luna | voice | 79 | 206 / 321 | 1193 / 1502 | 1438 / 1724 | 68/79 | 18/79 |
| aa-luna | es30 | 26 | 191 / 258 | 550 / 1491 | 770 / 1657 | 12/26 | 3/26 |
| aa-luna | all | 133 | 204 / 298 | 875 / 1502 | 1096 / 1715 | 100/133 | 27/133 |
| aa-haiku | voice | 79 | 206 / 321 | 660 / 985 | 906 / 1242 | 55/79 | 2/79 |
| aa-haiku | es30 | 26 | 191 / 258 | 701 / 829 | 890 / 1020 | 19/26 | 0/26 |
| aa-haiku | all | 133 | 204 / 298 | 686 / 963 | 890 / 1173 | 92/133 | 3/133 |
| aa-opus-ref | voice | 79 | 206 / 321 | 2053 / 3700 | 2262 / 3968 | 79/79 | 0/79 |
| aa-opus-ref | es30 | 26 | 191 / 258 | 1963 / 3085 | 2217 / 3323 | 26/26 | 0/26 |
| aa-opus-ref | all | 133 | 204 / 298 | 1963 / 3643 | 2181 / 3795 | 132/133 | 0/133 |
| aa-gemini-fl | voice | 79 | 206 / 321 | 712 / 1503 | 968 / 1736 | 50/79 | 24/79 |
| aa-gemini-fl | all | 107 | 205 / 309 | 708 / 1503 | 914 / 1730 | 64/107 | 29/107 |
| sx-none | voice | 79 | 270 / 325 | none | 270 / 325 | 0/79 | 0/0 |
| sx-none | es30 | 30 | 249 / 314 | none | 249 / 314 | 0/30 | 0/0 |
| sx-none | all | 137 | 268 / 330 | none | 268 / 330 | 0/137 | 0/0 |
| sx-luna | voice | 79 | 270 / 325 | 1393 / 1503 | 1621 / 1816 | 73/79 | 35/79 |
| sx-luna | es30 | 30 | 249 / 314 | 1024 / 1501 | 1338 / 1757 | 27/30 | 7/30 |
| sx-luna | all | 137 | 268 / 330 | 1273 / 1503 | 1550 / 1810 | 122/137 | 51/137 |
| sx-haiku | voice | 79 | 270 / 325 | 727 / 981 | 1006 / 1282 | 72/79 | 1/79 |
| sx-haiku | es30 | 30 | 249 / 314 | 702 / 866 | 949 / 1139 | 27/30 | 0/30 |
| sx-haiku | all | 137 | 268 / 330 | 703 / 940 | 990 / 1227 | 122/137 | 2/137 |
| sx-opus-ref | voice | 79 | 270 / 325 | 2135 / 3977 | 2419 / 4212 | 79/79 | 0/79 |
| sx-opus-ref | es30 | 30 | 249 / 314 | 1837 / 3502 | 2170 / 3724 | 30/30 | 0/30 |
| sx-opus-ref | all | 137 | 268 / 330 | 1999 / 3912 | 2278 / 4179 | 137/137 | 0/137 |
| sx-gemini-fl | voice | 79 | 270 / 325 | 819 / 1502 | 1124 / 1797 | 67/79 | 23/79 |
| sx-gemini-fl | all | 107 | 270 / 330 | 873 / 1502 | 1155 / 1797 | 89/107 | 37/107 |
| smE-none | voice | 79 | 197 / 274 | none | 197 / 274 | 0/79 | 0/0 |
| smE-none | es30 | 30 | 187 / 316 | none | 187 / 316 | 0/30 | 0/0 |
| smE-none | all | 137 | 197 / 280 | none | 197 / 280 | 0/137 | 0/0 |

### Cleanup, edits against gold (baseline: sm-none; sm = Speechmatics, aa = AssemblyAI, sx = Soniox transcripts)

| Group | Run | n | Edits/100 | Zero-edit | Answered or ran on | Counts | Edits/100: vs sm-none, 95% interval | Zero-edit: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 79 | 10.64 | 5.1% | 1 | 4/79 | baseline | baseline |
| voice | aa-gemini-fl | 79 | 10.00 | 12.7% | 1 | 10/79 | -2.6 to +1.2 (tie) (n=79) | +1.3 to +15.2 (n=79) |
| voice | aa-haiku | 79 | 16.28 | 11.4% | 3 | 9/79 | -1.4 to +15.5 (tie) (n=79) | +0.0 to +12.7 (tie) (n=79) |
| voice | aa-luna | 79 | 8.93 | 12.7% | 1 | 10/79 | -3.6 to +0.1 (tie) (n=79) | +0.0 to +15.2 (tie) (n=79) |
| voice | aa-none | 79 | 8.64 | 12.7% | 1 | 10/79 | -3.9 to -0.2 (n=79) | +0.0 to +15.2 (tie) (n=79) |
| voice | aa-opus-ref | 79 | 8.40 | 16.5% | 1 | 13/79 | -4.3 to -0.3 (n=79) | +3.8 to +20.3 (n=79) |
| voice | sm-120b | 57 | 11.40 | 5.3% | 1 | 3/57 | -1.3 to +3.7 (tie) (n=57) | +0.0 to +0.0 (tie) (n=57) |
| voice | sm-gemini-fl | 79 | 11.01 | 5.1% | 0 | 4/79 | -0.6 to +1.4 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-gemini-fl-run2 | 79 | 11.49 | 5.1% | 0 | 4/79 | -0.2 to +2.0 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-haiku | 79 | 18.26 | 5.1% | 3 | 4/79 | +1.0 to +17.1 (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-haiku-run2 | 79 | 14.40 | 5.1% | 2 | 4/79 | +0.1 to +9.9 (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-luna | 79 | 10.62 | 5.1% | 1 | 4/79 | -0.6 to +0.6 (tie) (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-luna-run2 | 79 | 10.52 | 7.6% | 1 | 6/79 | -0.8 to +0.6 (tie) (n=79) | -2.5 to +7.6 (tie) (n=79) |
| voice | sm-opus-ref | 79 | 9.80 | 7.6% | 1 | 6/79 | -1.6 to -0.0 (n=79) | +0.0 to +6.3 (tie) (n=79) |
| voice | sm-qwen | 57 | 11.57 | 7.0% | 1 | 4/57 | -0.6 to +2.4 (tie) (n=57) | +0.0 to +5.3 (tie) (n=57) |
| voice | sx-gemini-fl | 79 | 10.27 | 10.1% | 0 | 8/79 | -2.8 to +1.9 (tie) (n=79) | -2.5 to +12.7 (tie) (n=79) |
| voice | sx-haiku | 79 | 19.83 | 10.1% | 3 | 8/79 | -1.3 to +25.9 (tie) (n=79) | -2.5 to +12.7 (tie) (n=79) |
| voice | sx-luna | 79 | 10.84 | 8.9% | 1 | 7/79 | -2.4 to +2.6 (tie) (n=79) | -3.8 to +11.4 (tie) (n=79) |
| voice | sx-none | 79 | 12.29 | 7.6% | 1 | 6/79 | -0.9 to +4.1 (tie) (n=79) | -5.1 to +10.1 (tie) (n=79) |
| voice | sx-opus-ref | 79 | 8.93 | 11.4% | 0 | 9/79 | -4.3 to +0.7 (tie) (n=79) | -1.3 to +15.2 (tie) (n=79) |
| p0 | sm-none | 50 | 9.52 | 8.0% | 0 | 4/50 | baseline | baseline |
| p0 | aa-gemini-fl | 50 | 8.72 | 16.0% | 0 | 8/50 | -2.7 to +1.1 (tie) (n=50) | +0.0 to +18.0 (tie) (n=50) |
| p0 | aa-haiku | 50 | 19.17 | 14.0% | 2 | 7/50 | -1.1 to +25.4 (tie) (n=50) | -2.0 to +14.0 (tie) (n=50) |
| p0 | aa-luna | 50 | 7.85 | 16.0% | 0 | 8/50 | -3.8 to +0.4 (tie) (n=50) | -2.0 to +20.0 (tie) (n=50) |
| p0 | aa-none | 50 | 7.64 | 16.0% | 0 | 8/50 | -4.0 to +0.2 (tie) (n=50) | -2.0 to +20.0 (tie) (n=50) |
| p0 | aa-opus-ref | 50 | 6.55 | 22.0% | 0 | 11/50 | -5.2 to -0.8 (n=50) | +2.0 to +26.0 (n=50) |
| p0 | sm-120b | 41 | 8.82 | 7.3% | 0 | 3/41 | -1.9 to +4.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| p0 | sm-gemini-fl | 50 | 9.58 | 8.0% | 0 | 4/50 | -1.3 to +1.4 (tie) (n=50) | +0.0 to +0.0 (tie) (n=50) |
| p0 | sm-gemini-fl-run2 | 50 | 10.10 | 8.0% | 0 | 4/50 | -0.8 to +2.1 (tie) (n=50) | +0.0 to +0.0 (tie) (n=50) |
| p0 | sm-haiku | 50 | 9.27 | 8.0% | 0 | 4/50 | -1.6 to +1.1 (tie) (n=50) | -6.0 to +6.0 (tie) (n=50) |
| p0 | sm-haiku-run2 | 50 | 9.39 | 8.0% | 0 | 4/50 | -1.3 to +1.2 (tie) (n=50) | -6.0 to +6.0 (tie) (n=50) |
| p0 | sm-luna | 50 | 9.34 | 8.0% | 0 | 4/50 | -1.0 to +0.7 (tie) (n=50) | -6.0 to +6.0 (tie) (n=50) |
| p0 | sm-luna-run2 | 50 | 9.05 | 12.0% | 0 | 6/50 | -1.4 to +0.4 (tie) (n=50) | -4.0 to +12.0 (tie) (n=50) |
| p0 | sm-opus-ref | 50 | 7.80 | 12.0% | 0 | 6/50 | -2.6 to -1.0 (n=50) | +0.0 to +10.0 (tie) (n=50) |
| p0 | sm-qwen | 41 | 8.90 | 9.8% | 0 | 4/41 | -1.1 to +2.8 (tie) (n=41) | +0.0 to +7.3 (tie) (n=41) |
| p0 | sx-gemini-fl | 50 | 8.71 | 12.0% | 0 | 6/50 | -2.9 to +1.2 (tie) (n=50) | -6.0 to +16.0 (tie) (n=50) |
| p0 | sx-haiku | 50 | 13.77 | 12.0% | 2 | 6/50 | -1.8 to +14.2 (tie) (n=50) | -6.0 to +16.0 (tie) (n=50) |
| p0 | sx-luna | 50 | 9.34 | 10.0% | 1 | 5/50 | -2.5 to +2.2 (tie) (n=50) | -8.0 to +12.0 (tie) (n=50) |
| p0 | sx-none | 50 | 11.05 | 8.0% | 1 | 4/50 | -0.7 to +3.8 (tie) (n=50) | -12.0 to +12.0 (tie) (n=50) |
| p0 | sx-opus-ref | 50 | 7.40 | 14.0% | 0 | 7/50 | -4.4 to +0.1 (tie) (n=50) | -6.0 to +18.0 (tie) (n=50) |
| gt | sm-none | 29 | 12.57 | 0.0% | 1 | 0/29 | baseline | baseline |
| gt | aa-gemini-fl | 29 | 12.22 | 6.9% | 1 | 2/29 | -4.6 to +3.5 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | aa-haiku | 29 | 11.30 | 6.9% | 1 | 2/29 | -5.5 to +2.4 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | aa-luna | 29 | 10.80 | 6.9% | 1 | 2/29 | -5.6 to +1.4 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | aa-none | 29 | 10.37 | 6.9% | 1 | 2/29 | -5.9 to +0.8 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | aa-opus-ref | 29 | 11.57 | 6.9% | 1 | 2/29 | -5.0 to +2.5 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | sm-120b | 16 | 18.00 | 0.0% | 1 | 0/16 | -0.5 to +2.3 (tie) (n=16) | +0.0 to +0.0 (tie) (n=16) |
| gt | sm-gemini-fl | 29 | 13.48 | 0.0% | 0 | 0/29 | -0.5 to +2.4 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-gemini-fl-run2 | 29 | 13.88 | 0.0% | 0 | 0/29 | -0.1 to +2.8 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-haiku | 29 | 33.77 | 0.0% | 3 | 0/29 | +3.7 to +45.4 (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-haiku-run2 | 29 | 23.03 | 0.0% | 2 | 0/29 | +1.0 to +25.9 (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-luna | 29 | 12.82 | 0.0% | 1 | 0/29 | -0.6 to +1.3 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-luna-run2 | 29 | 13.05 | 0.0% | 1 | 0/29 | -0.4 to +1.4 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-opus-ref | 29 | 13.26 | 0.0% | 1 | 0/29 | -0.7 to +2.4 (tie) (n=29) | +0.0 to +0.0 (tie) (n=29) |
| gt | sm-qwen | 16 | 18.40 | 0.0% | 1 | 0/16 | -0.5 to +2.8 (tie) (n=16) | +0.0 to +0.0 (tie) (n=16) |
| gt | sx-gemini-fl | 29 | 12.97 | 6.9% | 0 | 2/29 | -5.2 to +5.5 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | sx-haiku | 29 | 30.28 | 6.9% | 1 | 2/29 | -5.1 to +57.5 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | sx-luna | 29 | 13.42 | 6.9% | 0 | 2/29 | -4.9 to +6.0 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | sx-none | 29 | 14.44 | 6.9% | 0 | 2/29 | -3.9 to +7.1 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| gt | sx-opus-ref | 29 | 11.57 | 6.9% | 0 | 2/29 | -6.9 to +4.2 (tie) (n=29) | +0.0 to +17.2 (tie) (n=29) |
| es30 | sm-none | 30 | 8.92 | 0.0% | 0 | 0/30 | baseline | baseline |
| es30 | aa-haiku | 26 | 4.70 | 30.8% | 0 | 8/26 | -9.6 to -0.5 (n=26) | +15.4 to +50.0 (n=26) |
| es30 | aa-luna | 26 | 4.47 | 19.2% | 0 | 5/26 | -9.6 to -0.9 (n=26) | +3.8 to +34.6 (n=26) |
| es30 | aa-none | 26 | 3.99 | 23.1% | 0 | 6/26 | -10.2 to -1.2 (n=26) | +7.7 to +38.5 (n=26) |
| es30 | aa-opus-ref | 26 | 3.79 | 34.6% | 0 | 9/26 | -10.0 to -1.8 (n=26) | +15.4 to +53.8 (n=26) |
| es30 | sm-haiku | 30 | 8.42 | 6.7% | 0 | 2/30 | -1.5 to +0.3 (tie) (n=30) | +0.0 to +16.7 (tie) (n=30) |
| es30 | sm-luna | 30 | 8.69 | 3.3% | 0 | 1/30 | -0.6 to +0.2 (tie) (n=30) | +0.0 to +10.0 (tie) (n=30) |
| es30 | sm-opus-ref | 30 | 7.07 | 16.7% | 0 | 5/30 | -2.8 to -1.1 (n=30) | +3.3 to +30.0 (n=30) |
| es30 | sx-haiku | 30 | 6.03 | 10.0% | 0 | 3/30 | -7.7 to +0.3 (tie) (n=30) | +0.0 to +20.0 (tie) (n=30) |
| es30 | sx-luna | 30 | 6.01 | 6.7% | 0 | 2/30 | -7.6 to +0.2 (tie) (n=30) | +0.0 to +16.7 (tie) (n=30) |
| es30 | sx-none | 30 | 5.42 | 10.0% | 0 | 3/30 | -8.3 to -0.3 (n=30) | +0.0 to +20.0 (tie) (n=30) |
| es30 | sx-opus-ref | 30 | 5.77 | 10.0% | 0 | 3/30 | -7.9 to +0.1 (tie) (n=30) | +0.0 to +20.0 (tie) (n=30) |
| all | sm-none | 137 | 9.68 | 4.4% | 1 | 6/137 | baseline | baseline |
| all | aa-gemini-fl | 107 | 8.00 | 24.3% | 1 | 26/107 | -3.6 to -0.2 (n=107) | +11.2 to +27.1 (n=107) |
| all | aa-haiku | 133 | 11.01 | 24.8% | 3 | 33/133 | -3.3 to +7.6 (tie) (n=133) | +13.5 to +27.8 (n=133) |
| all | aa-luna | 133 | 6.57 | 23.3% | 1 | 31/133 | -4.8 to -1.7 (n=133) | +12.0 to +26.3 (n=133) |
| all | aa-none | 133 | 6.33 | 22.6% | 1 | 30/133 | -5.0 to -1.9 (n=133) | +11.3 to +25.6 (n=133) |
| all | aa-opus-ref | 133 | 6.07 | 28.6% | 1 | 38/133 | -5.3 to -2.1 (n=133) | +16.5 to +32.3 (n=133) |
| all | sm-120b | 71 | 10.86 | 8.5% | 1 | 6/71 | -1.1 to +3.8 (tie) (n=71) | +0.0 to +7.0 (tie) (n=71) |
| all | sm-gemini-fl | 107 | 10.05 | 13.1% | 0 | 14/107 | -0.7 to +1.1 (tie) (n=107) | +2.8 to +13.1 (n=107) |
| all | sm-gemini-fl-run2 | 107 | 10.47 | 13.1% | 0 | 14/107 | -0.4 to +1.7 (tie) (n=107) | +2.8 to +13.1 (n=107) |
| all | sm-haiku | 137 | 13.55 | 11.7% | 3 | 16/137 | -0.0 to +9.3 (tie) (n=137) | +2.9 to +12.4 (n=137) |
| all | sm-haiku-run2 | 107 | 16.21 | 12.1% | 3 | 13/107 | -0.1 to +16.3 (tie) (n=107) | +1.9 to +12.1 (n=107) |
| all | sm-luna | 137 | 9.27 | 10.2% | 1 | 14/137 | -0.9 to +0.1 (tie) (n=137) | +1.5 to +10.2 (n=137) |
| all | sm-luna-run2 | 107 | 9.40 | 13.1% | 1 | 14/107 | -1.1 to +0.1 (tie) (n=107) | +1.9 to +13.1 (n=107) |
| all | sm-opus-ref | 137 | 8.05 | 17.5% | 1 | 24/137 | -2.3 to -1.0 (n=137) | +8.0 to +19.0 (n=137) |
| all | sm-qwen | 71 | 10.18 | 12.7% | 1 | 9/71 | -0.8 to +1.7 (tie) (n=71) | +1.4 to +14.1 (n=71) |
| all | sx-gemini-fl | 107 | 8.63 | 19.6% | 0 | 21/107 | -3.3 to +0.7 (tie) (n=107) | +6.5 to +22.4 (n=107) |
| all | sx-haiku | 137 | 13.48 | 17.5% | 3 | 24/137 | -2.5 to +13.8 (tie) (n=137) | +6.6 to +19.7 (n=137) |
| all | sx-luna | 137 | 8.32 | 16.8% | 1 | 23/137 | -3.3 to +0.4 (tie) (n=137) | +5.8 to +19.0 (n=137) |
| all | sx-none | 137 | 9.10 | 16.1% | 1 | 22/137 | -2.5 to +1.2 (tie) (n=137) | +5.1 to +19.0 (n=137) |
| all | sx-opus-ref | 137 | 7.11 | 19.0% | 0 | 26/137 | -4.5 to -0.8 (n=137) | +8.0 to +21.9 (n=137) |

### Judge (Claude Opus 5.5, effort low, blind, at most 7 outputs per prompt with the sm-none anchor), baseline sm-none

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs sm-none, 95% interval | Faithful: vs sm-none, 95% interval | Sentences: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 79 | 2.82 | 3.35 | 3.75 | 4.99 | 21/79 scored 4 or 5 | baseline | baseline | baseline |
| voice | aa-gemini-fl | 79 | 3.66 | 3.81 | 4.27 | 4.95 | 48/79 scored 4 or 5 | +0.6 to +1.1 (n=79) | +0.2 to +0.7 (n=79) | +0.3 to +0.8 (n=79) |
| voice | aa-haiku | 79 | 3.54 | 3.75 | 4.18 | 4.91 | 43/79 scored 4 or 5 | +0.4 to +1.0 (n=79) | +0.1 to +0.7 (n=79) | +0.2 to +0.7 (n=79) |
| voice | aa-luna | 79 | 3.63 | 3.89 | 4.22 | 4.99 | 46/79 scored 4 or 5 | +0.6 to +1.1 (n=79) | +0.3 to +0.8 (n=79) | +0.2 to +0.7 (n=79) |
| voice | aa-none | 79 | 3.51 | 3.87 | 4.03 | 4.99 | 39/79 scored 4 or 5 | +0.4 to +0.9 (n=79) | +0.3 to +0.8 (n=79) | +0.0 to +0.5 (n=79) |
| voice | aa-opus-ref | 79 | 3.82 | 3.91 | 4.44 | 4.99 | 53/79 scored 4 or 5 | +0.7 to +1.3 (n=79) | +0.3 to +0.8 (n=79) | +0.4 to +0.9 (n=79) |
| voice | sm-120b | 57 | 3.25 | 3.51 | 4.19 | 5.00 | 25/57 scored 4 or 5 | +0.1 to +0.5 (n=57) | -0.1 to +0.2 (tie) (n=57) | +0.1 to +0.6 (n=57) |
| voice | sm-gemini-fl | 79 | 3.30 | 3.52 | 4.18 | 4.86 | 37/79 scored 4 or 5 | +0.3 to +0.7 (n=79) | +0.0 to +0.3 (n=79) | +0.2 to +0.6 (n=79) |
| voice | sm-haiku | 79 | 3.15 | 3.38 | 4.19 | 4.96 | 33/79 scored 4 or 5 | +0.1 to +0.5 (n=79) | -0.2 to +0.2 (tie) (n=79) | +0.2 to +0.7 (n=79) |
| voice | sm-luna | 79 | 3.20 | 3.52 | 4.25 | 4.99 | 31/79 scored 4 or 5 | +0.2 to +0.6 (n=79) | +0.1 to +0.3 (n=79) | +0.3 to +0.7 (n=79) |
| voice | sm-opus-ref | 79 | 3.57 | 3.66 | 4.47 | 4.99 | 45/79 scored 4 or 5 | +0.5 to +1.0 (n=79) | +0.2 to +0.4 (n=79) | +0.5 to +1.0 (n=79) |
| voice | sm-qwen | 57 | 3.40 | 3.53 | 4.44 | 5.00 | 26/57 scored 4 or 5 | +0.3 to +0.7 (n=57) | -0.0 to +0.2 (tie) (n=57) | +0.4 to +0.9 (n=57) |
| voice | sx-gemini-fl | 79 | 3.44 | 3.86 | 4.35 | 4.91 | 39/79 scored 4 or 5 | +0.3 to +0.9 (n=79) | +0.2 to +0.8 (n=79) | +0.3 to +0.9 (n=79) |
| voice | sx-haiku | 79 | 3.54 | 3.77 | 4.38 | 4.96 | 45/79 scored 4 or 5 | +0.4 to +1.1 (n=79) | +0.1 to +0.7 (n=79) | +0.3 to +0.9 (n=79) |
| voice | sx-luna | 79 | 3.30 | 3.85 | 4.19 | 4.99 | 35/79 scored 4 or 5 | +0.2 to +0.8 (n=79) | +0.2 to +0.8 (n=79) | +0.1 to +0.7 (n=79) |
| voice | sx-none | 79 | 2.95 | 3.78 | 4.14 | 4.99 | 23/79 scored 4 or 5 | -0.2 to +0.4 (tie) (n=79) | +0.1 to +0.7 (n=79) | +0.1 to +0.7 (n=79) |
| voice | sx-opus-ref | 79 | 3.73 | 3.95 | 4.47 | 4.97 | 49/79 scored 4 or 5 | +0.6 to +1.2 (n=79) | +0.3 to +0.9 (n=79) | +0.4 to +1.0 (n=79) |
| p0 | sm-none | 50 | 3.06 | 3.50 | 3.88 | 5.00 | 17/50 scored 4 or 5 | baseline | baseline | baseline |
| p0 | aa-gemini-fl | 50 | 3.76 | 3.86 | 4.48 | 5.00 | 32/50 scored 4 or 5 | +0.4 to +1.0 (n=50) | +0.0 to +0.7 (n=50) | +0.3 to +0.9 (n=50) |
| p0 | aa-haiku | 50 | 3.52 | 3.74 | 4.26 | 4.88 | 27/50 scored 4 or 5 | +0.0 to +0.9 (n=50) | -0.2 to +0.7 (tie) (n=50) | +0.1 to +0.7 (n=50) |
| p0 | aa-luna | 50 | 3.78 | 3.94 | 4.50 | 5.00 | 31/50 scored 4 or 5 | +0.4 to +1.0 (n=50) | +0.1 to +0.8 (n=50) | +0.3 to +0.9 (n=50) |
| p0 | aa-none | 50 | 3.62 | 3.92 | 4.28 | 5.00 | 27/50 scored 4 or 5 | +0.2 to +0.9 (n=50) | +0.1 to +0.8 (n=50) | +0.1 to +0.7 (n=50) |
| p0 | aa-opus-ref | 50 | 3.88 | 3.98 | 4.56 | 5.00 | 35/50 scored 4 or 5 | +0.5 to +1.2 (n=50) | +0.1 to +0.8 (n=50) | +0.4 to +1.0 (n=50) |
| p0 | sm-120b | 41 | 3.44 | 3.73 | 4.24 | 5.00 | 21/41 scored 4 or 5 | +0.1 to +0.6 (n=41) | -0.0 to +0.3 (tie) (n=41) | +0.0 to +0.6 (n=41) |
| p0 | sm-gemini-fl | 50 | 3.48 | 3.72 | 4.18 | 4.92 | 27/50 scored 4 or 5 | +0.2 to +0.6 (n=50) | +0.1 to +0.4 (n=50) | +0.1 to +0.5 (n=50) |
| p0 | sm-haiku | 50 | 3.46 | 3.68 | 4.28 | 5.00 | 25/50 scored 4 or 5 | +0.2 to +0.6 (n=50) | +0.0 to +0.3 (n=50) | +0.2 to +0.7 (n=50) |
| p0 | sm-luna | 50 | 3.52 | 3.72 | 4.50 | 5.00 | 26/50 scored 4 or 5 | +0.2 to +0.7 (n=50) | +0.1 to +0.4 (n=50) | +0.4 to +0.9 (n=50) |
| p0 | sm-opus-ref | 50 | 3.70 | 3.80 | 4.50 | 5.00 | 30/50 scored 4 or 5 | +0.4 to +0.9 (n=50) | +0.1 to +0.5 (n=50) | +0.4 to +0.9 (n=50) |
| p0 | sm-qwen | 41 | 3.56 | 3.73 | 4.44 | 5.00 | 20/41 scored 4 or 5 | +0.3 to +0.7 (n=41) | +0.0 to +0.3 (tie) (n=41) | +0.3 to +0.8 (n=41) |
| p0 | sx-gemini-fl | 50 | 3.60 | 3.98 | 4.44 | 4.92 | 27/50 scored 4 or 5 | +0.1 to +0.9 (n=50) | +0.1 to +0.9 (n=50) | +0.2 to +0.9 (n=50) |
| p0 | sx-haiku | 50 | 3.70 | 3.92 | 4.48 | 5.00 | 31/50 scored 4 or 5 | +0.2 to +1.1 (n=50) | +0.0 to +0.8 (tie) (n=50) | +0.2 to +1.0 (n=50) |
| p0 | sx-luna | 50 | 3.60 | 3.98 | 4.38 | 5.00 | 28/50 scored 4 or 5 | +0.1 to +1.0 (n=50) | +0.1 to +0.9 (n=50) | +0.1 to +0.9 (n=50) |
| p0 | sx-none | 50 | 3.14 | 3.88 | 4.30 | 5.00 | 18/50 scored 4 or 5 | -0.3 to +0.5 (tie) (n=50) | +0.0 to +0.8 (tie) (n=50) | +0.1 to +0.8 (n=50) |
| p0 | sx-opus-ref | 50 | 3.88 | 4.10 | 4.58 | 5.00 | 32/50 scored 4 or 5 | +0.4 to +1.2 (n=50) | +0.2 to +1.0 (n=50) | +0.3 to +1.0 (n=50) |
| gt | sm-none | 29 | 2.41 | 3.10 | 3.52 | 4.97 | 4/29 scored 4 or 5 | baseline | baseline | baseline |
| gt | aa-gemini-fl | 29 | 3.48 | 3.72 | 3.90 | 4.86 | 16/29 scored 4 or 5 | +0.7 to +1.4 (n=29) | +0.2 to +1.1 (n=29) | -0.1 to +0.9 (tie) (n=29) |
| gt | aa-haiku | 29 | 3.59 | 3.76 | 4.03 | 4.97 | 16/29 scored 4 or 5 | +0.8 to +1.6 (n=29) | +0.2 to +1.1 (n=29) | +0.0 to +1.0 (tie) (n=29) |
| gt | aa-luna | 29 | 3.38 | 3.79 | 3.72 | 4.97 | 15/29 scored 4 or 5 | +0.6 to +1.4 (n=29) | +0.3 to +1.1 (n=29) | -0.3 to +0.7 (tie) (n=29) |
| gt | aa-none | 29 | 3.31 | 3.79 | 3.59 | 4.97 | 12/29 scored 4 or 5 | +0.5 to +1.3 (n=29) | +0.3 to +1.1 (n=29) | -0.5 to +0.6 (tie) (n=29) |
| gt | aa-opus-ref | 29 | 3.72 | 3.79 | 4.24 | 4.97 | 18/29 scored 4 or 5 | +1.0 to +1.7 (n=29) | +0.3 to +1.1 (n=29) | +0.3 to +1.2 (n=29) |
| gt | sm-120b | 16 | 2.75 | 2.94 | 4.06 | 5.00 | 4/16 scored 4 or 5 | +0.1 to +0.4 (n=16) | -0.3 to +0.0 (tie) (n=16) | +0.1 to +1.0 (n=16) |
| gt | sm-gemini-fl | 29 | 3.00 | 3.17 | 4.17 | 4.76 | 10/29 scored 4 or 5 | +0.2 to +1.0 (n=29) | -0.2 to +0.3 (tie) (n=29) | +0.2 to +1.1 (n=29) |
| gt | sm-haiku | 29 | 2.62 | 2.86 | 4.03 | 4.90 | 8/29 scored 4 or 5 | -0.1 to +0.6 (tie) (n=29) | -0.7 to +0.1 (tie) (n=29) | +0.1 to +1.0 (n=29) |
| gt | sm-luna | 29 | 2.66 | 3.17 | 3.83 | 4.97 | 5/29 scored 4 or 5 | +0.0 to +0.5 (tie) (n=29) | -0.1 to +0.3 (tie) (n=29) | -0.1 to +0.7 (tie) (n=29) |
| gt | sm-opus-ref | 29 | 3.34 | 3.41 | 4.41 | 4.97 | 15/29 scored 4 or 5 | +0.6 to +1.3 (n=29) | +0.1 to +0.6 (n=29) | +0.4 to +1.4 (n=29) |
| gt | sm-qwen | 16 | 3.00 | 3.00 | 4.44 | 5.00 | 6/16 scored 4 or 5 | +0.1 to +1.0 (n=16) | -0.2 to +0.1 (tie) (n=16) | +0.2 to +1.6 (n=16) |
| gt | sx-gemini-fl | 29 | 3.17 | 3.66 | 4.21 | 4.90 | 12/29 scored 4 or 5 | +0.3 to +1.2 (n=29) | +0.1 to +1.0 (n=29) | +0.2 to +1.2 (n=29) |
| gt | sx-haiku | 29 | 3.28 | 3.52 | 4.21 | 4.90 | 14/29 scored 4 or 5 | +0.3 to +1.4 (n=29) | -0.1 to +0.9 (tie) (n=29) | +0.1 to +1.2 (n=29) |
| gt | sx-luna | 29 | 2.79 | 3.62 | 3.86 | 4.97 | 7/29 scored 4 or 5 | -0.1 to +0.9 (tie) (n=29) | +0.0 to +1.0 (tie) (n=29) | -0.2 to +0.9 (tie) (n=29) |
| gt | sx-none | 29 | 2.62 | 3.62 | 3.86 | 4.97 | 5/29 scored 4 or 5 | -0.3 to +0.7 (tie) (n=29) | +0.0 to +1.0 (tie) (n=29) | -0.2 to +0.9 (tie) (n=29) |
| gt | sx-opus-ref | 29 | 3.48 | 3.69 | 4.28 | 4.93 | 17/29 scored 4 or 5 | +0.5 to +1.6 (n=29) | +0.1 to +1.1 (n=29) | +0.2 to +1.3 (n=29) |
| es30 | sm-none | 30 | 2.67 | 3.63 | 3.43 | 4.23 | 9/30 scored 4 or 5 | baseline | baseline | baseline |
| es30 | aa-haiku | 26 | 3.92 | 4.27 | 4.12 | 4.19 | 18/26 scored 4 or 5 | +0.7 to +1.9 (n=26) | +0.0 to +1.3 (tie) (n=26) | +0.3 to +1.3 (n=26) |
| es30 | aa-luna | 26 | 3.92 | 4.31 | 4.23 | 4.19 | 18/26 scored 4 or 5 | +0.7 to +1.9 (n=26) | +0.1 to +1.3 (n=26) | +0.3 to +1.5 (n=26) |
| es30 | aa-none | 26 | 3.54 | 4.23 | 3.65 | 4.12 | 14/26 scored 4 or 5 | +0.3 to +1.5 (n=26) | +0.0 to +1.3 (tie) (n=26) | -0.2 to +0.8 (tie) (n=26) |
| es30 | aa-opus-ref | 26 | 4.35 | 4.62 | 4.73 | 4.23 | 22/26 scored 4 or 5 | +1.2 to +2.2 (n=26) | +0.5 to +1.6 (n=26) | +0.9 to +2.0 (n=26) |
| es30 | sm-haiku | 30 | 3.33 | 3.80 | 4.03 | 4.33 | 13/30 scored 4 or 5 | +0.4 to +1.0 (n=30) | +0.0 to +0.4 (tie) (n=30) | +0.3 to +1.0 (n=30) |
| es30 | sm-luna | 30 | 3.17 | 3.80 | 3.90 | 4.23 | 12/30 scored 4 or 5 | +0.2 to +0.8 (n=30) | -0.0 to +0.4 (tie) (n=30) | +0.2 to +0.8 (n=30) |
| es30 | sm-opus-ref | 30 | 4.03 | 4.40 | 4.57 | 4.33 | 22/30 scored 4 or 5 | +1.0 to +1.8 (n=30) | +0.5 to +1.1 (n=30) | +0.7 to +1.6 (n=30) |
| es30 | sx-haiku | 30 | 3.63 | 4.27 | 4.33 | 4.23 | 17/30 scored 4 or 5 | +0.5 to +1.4 (n=30) | +0.1 to +1.1 (n=30) | +0.4 to +1.4 (n=30) |
| es30 | sx-luna | 30 | 3.70 | 4.43 | 4.10 | 4.23 | 17/30 scored 4 or 5 | +0.6 to +1.5 (n=30) | +0.3 to +1.3 (n=30) | +0.1 to +1.2 (n=30) |
| es30 | sx-none | 30 | 3.40 | 4.30 | 3.90 | 4.23 | 13/30 scored 4 or 5 | +0.3 to +1.2 (n=30) | +0.1 to +1.2 (n=30) | -0.1 to +1.0 (tie) (n=30) |
| es30 | sx-opus-ref | 30 | 3.83 | 4.33 | 4.67 | 4.27 | 18/30 scored 4 or 5 | +0.7 to +1.7 (n=30) | +0.2 to +1.2 (n=30) | +0.7 to +1.8 (n=30) |

### Judge, paired block of 27 live transcripts (baseline: what the app pasted with gpt-oss-20b)

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs app-20b, 95% interval | Faithful: vs app-20b, 95% interval | Sentences: vs app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | app-20b | 27 | 2.56 | 2.85 | 3.81 | 5.00 | 2/27 scored 4 or 5 | baseline | baseline | baseline |
| voice | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| voice | haiku | 27 | 2.67 | 2.81 | 4.00 | 4.85 | 7/27 scored 4 or 5 | -0.3 to +0.5 (tie) (n=27) | -0.3 to +0.3 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| voice | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| voice | luna | 27 | 2.52 | 2.85 | 3.85 | 5.00 | 4/27 scored 4 or 5 | -0.3 to +0.3 (tie) (n=27) | -0.1 to +0.1 (tie) (n=27) | -0.4 to +0.5 (tie) (n=27) |
| voice | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| voice | none | 27 | 2.30 | 2.85 | 3.59 | 5.00 | 1/27 scored 4 or 5 | -0.5 to -0.1 (n=27) | +0.0 to +0.0 (tie) (n=27) | -0.5 to -0.0 (n=27) |
| voice | opus-ref | 27 | 3.30 | 3.30 | 4.48 | 4.93 | 11/27 scored 4 or 5 | +0.4 to +1.1 (n=27) | +0.1 to +0.8 (n=27) | +0.3 to +1.1 (n=27) |
| voice-es | app-20b | 13 (small) | 2.69 | 2.92 | 3.92 | 5.00 | 0/13 scored 4 or 5 | baseline | baseline | baseline |
| voice-es | gemini-fl | 13 (small) | 3.23 | 3.23 | 4.23 | 4.92 | 5/13 scored 4 or 5 | +0.2 to +0.8 (n=13) | +0.1 to +0.5 (n=13) | +0.0 to +0.7 (tie) (n=13) |
| voice-es | haiku | 13 (small) | 2.77 | 3.08 | 4.00 | 5.00 | 3/13 scored 4 or 5 | -0.3 to +0.5 (tie) (n=13) | -0.2 to +0.6 (tie) (n=13) | -0.4 to +0.5 (tie) (n=13) |
| voice-es | haiku-run2 | 13 (small) | 2.92 | 3.00 | 4.08 | 5.00 | 4/13 scored 4 or 5 | -0.2 to +0.7 (tie) (n=13) | -0.3 to +0.5 (tie) (n=13) | -0.4 to +0.7 (tie) (n=13) |
| voice-es | luna | 13 (small) | 2.46 | 2.92 | 3.77 | 5.00 | 0/13 scored 4 or 5 | -0.5 to +0.0 (tie) (n=13) | +0.0 to +0.0 (tie) (n=13) | -0.4 to +0.0 (tie) (n=13) |
| voice-es | luna-run2 | 13 (small) | 3.08 | 3.38 | 4.15 | 5.00 | 3/13 scored 4 or 5 | -0.1 to +0.9 (tie) (n=13) | +0.2 to +0.8 (n=13) | +0.0 to +0.5 (tie) (n=13) |
| voice-es | none | 13 (small) | 2.38 | 2.92 | 3.77 | 5.00 | 0/13 scored 4 or 5 | -0.5 to -0.1 (n=13) | +0.0 to +0.0 (tie) (n=13) | -0.4 to +0.0 (tie) (n=13) |
| voice-es | opus-ref | 13 (small) | 3.54 | 3.54 | 4.54 | 4.92 | 6/13 scored 4 or 5 | +0.4 to +1.3 (n=13) | +0.2 to +1.2 (n=13) | +0.2 to +1.2 (n=13) |
| voice-en | app-20b | 14 (small) | 2.43 | 2.79 | 3.71 | 5.00 | 2/14 scored 4 or 5 | baseline | baseline | baseline |
| voice-en | gemini-fl | 14 (small) | 2.64 | 2.86 | 4.21 | 4.71 | 4/14 scored 4 or 5 | +0.0 to +0.4 (tie) (n=14) | +0.0 to +0.2 (tie) (n=14) | +0.1 to +1.0 (n=14) |
| voice-en | haiku | 14 (small) | 2.57 | 2.57 | 4.00 | 4.71 | 4/14 scored 4 or 5 | -0.5 to +0.8 (tie) (n=14) | -0.6 to +0.1 (tie) (n=14) | -0.6 to +1.1 (tie) (n=14) |
| voice-en | haiku-run2 | 14 (small) | 2.57 | 2.43 | 3.93 | 4.71 | 4/14 scored 4 or 5 | -0.6 to +0.9 (tie) (n=14) | -0.8 to +0.1 (tie) (n=14) | -0.6 to +1.1 (tie) (n=14) |
| voice-en | luna | 14 (small) | 2.57 | 2.79 | 3.93 | 5.00 | 4/14 scored 4 or 5 | -0.4 to +0.7 (tie) (n=14) | -0.2 to +0.2 (tie) (n=14) | -0.6 to +1.0 (tie) (n=14) |
| voice-en | luna-run2 | 14 (small) | 2.57 | 2.79 | 3.71 | 5.00 | 3/14 scored 4 or 5 | -0.4 to +0.7 (tie) (n=14) | +0.0 to +0.0 (tie) (n=14) | -0.8 to +0.9 (tie) (n=14) |
| voice-en | none | 14 (small) | 2.21 | 2.79 | 3.43 | 5.00 | 1/14 scored 4 or 5 | -0.6 to +0.0 (tie) (n=14) | +0.0 to +0.0 (tie) (n=14) | -0.8 to +0.0 (tie) (n=14) |
| voice-en | opus-ref | 14 (small) | 3.07 | 3.07 | 4.43 | 4.93 | 5/14 scored 4 or 5 | +0.3 to +1.1 (n=14) | -0.2 to +0.7 (tie) (n=14) | +0.1 to +1.4 (n=14) |
| gt | app-20b | 27 | 2.56 | 2.85 | 3.81 | 5.00 | 2/27 scored 4 or 5 | baseline | baseline | baseline |
| gt | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| gt | haiku | 27 | 2.67 | 2.81 | 4.00 | 4.85 | 7/27 scored 4 or 5 | -0.3 to +0.5 (tie) (n=27) | -0.3 to +0.3 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| gt | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| gt | luna | 27 | 2.52 | 2.85 | 3.85 | 5.00 | 4/27 scored 4 or 5 | -0.3 to +0.3 (tie) (n=27) | -0.1 to +0.1 (tie) (n=27) | -0.4 to +0.5 (tie) (n=27) |
| gt | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| gt | none | 27 | 2.30 | 2.85 | 3.59 | 5.00 | 1/27 scored 4 or 5 | -0.5 to -0.1 (n=27) | +0.0 to +0.0 (tie) (n=27) | -0.5 to -0.0 (n=27) |
| gt | opus-ref | 27 | 3.30 | 3.30 | 4.48 | 4.93 | 11/27 scored 4 or 5 | +0.4 to +1.1 (n=27) | +0.1 to +0.8 (n=27) | +0.3 to +1.1 (n=27) |
| all | app-20b | 27 | 2.56 | 2.85 | 3.81 | 5.00 | 2/27 scored 4 or 5 | baseline | baseline | baseline |
| all | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| all | haiku | 27 | 2.67 | 2.81 | 4.00 | 4.85 | 7/27 scored 4 or 5 | -0.3 to +0.5 (tie) (n=27) | -0.3 to +0.3 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| all | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| all | luna | 27 | 2.52 | 2.85 | 3.85 | 5.00 | 4/27 scored 4 or 5 | -0.3 to +0.3 (tie) (n=27) | -0.1 to +0.1 (tie) (n=27) | -0.4 to +0.5 (tie) (n=27) |
| all | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| all | none | 27 | 2.30 | 2.85 | 3.59 | 5.00 | 1/27 scored 4 or 5 | -0.5 to -0.1 (n=27) | +0.0 to +0.0 (tie) (n=27) | -0.5 to -0.0 (n=27) |
| all | opus-ref | 27 | 3.30 | 3.30 | 4.48 | 4.93 | 11/27 scored 4 or 5 | +0.4 to +1.1 (n=27) | +0.1 to +0.8 (n=27) | +0.3 to +1.1 (n=27) |

### Judge agreement

- Second judge GPT-6 Luna (effort medium) on 40 his-voice clips, 17 pipelines, 656 outputs: Spearman 0.91 per output, 0.90 on pipeline means.
- Anchor (sm-none) scored again in each prompt: mean spread 0.22 (51 clips), max 1.
- Judge spend: main USD 1.80, paired block USD 0.31, second judge USD 0.03.

## Round 2, with the owner's 8 newest corrections (17 December 2026, late evening)

8 dictations added to gt (7 es, 1 unmarked that reads as Spanish): gt 37, his voice (p0 + gt) 87, all 145. Flash-Lite and the Groq models did not run on the 8 (quota).

### Speech, per set (baseline: speechmatics)

| Group | Run | n | WER | Names right | Hyper kept | Wrong names | Counts | WER: vs speechmatics, 95% interval | Names right: vs speechmatics, 95% interval | Hyper kept: vs speechmatics, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | speechmatics | 87 | 10.8% | 47.4% | 0.0% | 2 | names 27/57, Hyper 0/1 | baseline | baseline | baseline |
| voice | assemblyai | 87 | 10.4% | 91.2% | 0.0% | 1 | names 52/57, Hyper 0/1 | -2.5 to +1.8 (tie) (n=87) | +31.4 to +57.4 (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | deepgram-list | 87 | 22.0% | 42.1% | 0.0% | 1 | names 24/57, Hyper 0/1 | +9.2 to +13.2 (n=87) | -16.9 to +5.7 (tie) (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | deepgram-nolist | 87 | 22.1% | 26.3% | 0.0% | 1 | names 15/57, Hyper 0/1 | +9.4 to +13.3 (n=87) | -31.6 to -11.6 (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | gemini-list | 84 | 11.7% | 82.5% | 0.0% | 2 | names 47/57, Hyper 0/1 | -0.6 to +3.1 (tie) (n=84) | +21.4 to +50.0 (n=84) | +0.0 to +0.0 (tie) (n=84) |
| voice | openai-upload | 87 | 8.7% | 63.2% | 0.0% | 1 | names 36/57, Hyper 0/1 | -4.0 to -0.4 (n=87) | -1.5 to +31.0 (tie) (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | soniox-list | 87 | 10.9% | 82.5% | 0.0% | 3 | names 47/57, Hyper 0/1 | -1.8 to +2.0 (tie) (n=87) | +20.8 to +50.0 (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | soniox-nolist | 87 | 11.7% | 50.9% | 0.0% | 4 | names 29/57, Hyper 0/1 | -1.0 to +2.7 (tie) (n=87) | -7.8 to +14.9 (tie) (n=87) | +0.0 to +0.0 (tie) (n=87) |
| voice | speechmatics-enhanced-list | 87 | 12.7% | 94.7% | 100.0% | 2 | names 54/57, Hyper 1/1 | +0.1 to +3.6 (n=87) | +35.3 to +61.1 (n=87) | +100.0 to +100.0 (n=87) |
| voice-es | speechmatics | 46 | 10.5% | 53.3% | – | 2 | names 16/30, Hyper 0/0 | baseline | baseline | baseline |
| voice-es | assemblyai | 46 | 11.6% | 96.7% | – | 1 | names 29/30, Hyper 0/0 | -1.6 to +3.9 (tie) (n=46) | +28.6 to +60.0 (n=46) | – (n=46) |
| voice-es | deepgram-list | 46 | 22.6% | 43.3% | – | 1 | names 13/30, Hyper 0/0 | +9.7 to +14.6 (n=46) | -26.7 to +4.5 (tie) (n=46) | – (n=46) |
| voice-es | deepgram-nolist | 46 | 22.6% | 26.7% | – | 1 | names 8/30, Hyper 0/0 | +9.9 to +14.6 (n=46) | -44.4 to -12.5 (n=46) | – (n=46) |
| voice-es | gemini-list | 43 | 12.9% | 86.7% | – | 1 | names 26/30, Hyper 0/0 | +1.1 to +4.9 (n=43) | +13.8 to +53.1 (n=43) | – (n=43) |
| voice-es | openai-upload | 46 | 10.4% | 56.7% | – | 0 | names 17/30, Hyper 0/0 | -2.1 to +1.7 (tie) (n=46) | -21.7 to +22.6 (tie) (n=46) | – (n=46) |
| voice-es | soniox-list | 46 | 11.4% | 83.3% | – | 1 | names 25/30, Hyper 0/0 | -1.3 to +3.0 (tie) (n=46) | +13.0 to +48.0 (n=46) | – (n=46) |
| voice-es | soniox-nolist | 46 | 12.2% | 53.3% | – | 3 | names 16/30, Hyper 0/0 | -0.5 to +3.6 (tie) (n=46) | -18.5 to +15.4 (tie) (n=46) | – (n=46) |
| voice-es | speechmatics-enhanced-list | 46 | 13.4% | 96.7% | – | 1 | names 29/30, Hyper 0/0 | +0.5 to +5.0 (n=46) | +28.6 to +59.3 (n=46) | – (n=46) |
| voice-en | speechmatics | 41 | 11.3% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | baseline | baseline | baseline |
| voice-en | assemblyai | 41 | 8.0% | 85.2% | 0.0% | 0 | names 23/27, Hyper 0/1 | -5.9 to -1.1 (n=41) | +23.8 to +70.0 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-list | 41 | 20.9% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | +6.4 to +13.3 (n=41) | -18.2 to +16.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-nolist | 41 | 21.1% | 25.9% | 0.0% | 0 | names 7/27, Hyper 0/1 | +6.4 to +13.4 (n=41) | -27.1 to +0.0 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | gemini-list | 41 | 9.8% | 77.8% | 0.0% | 1 | names 21/27, Hyper 0/1 | -5.1 to +1.6 (tie) (n=41) | +16.3 to +60.9 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | openai-upload | 41 | 5.6% | 70.4% | 0.0% | 1 | names 19/27, Hyper 0/1 | -9.5 to -2.7 (n=41) | +5.6 to +57.1 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-list | 41 | 10.0% | 81.5% | 0.0% | 2 | names 22/27, Hyper 0/1 | -5.3 to +2.2 (tie) (n=41) | +18.2 to +68.2 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-nolist | 41 | 10.8% | 48.1% | 0.0% | 1 | names 13/27, Hyper 0/1 | -4.6 to +3.0 (tie) (n=41) | +0.0 to +26.1 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | speechmatics-enhanced-list | 41 | 11.5% | 92.6% | 100.0% | 1 | names 25/27, Hyper 1/1 | -2.7 to +2.8 (tie) (n=41) | +31.7 to +78.6 (n=41) | +100.0 to +100.0 (n=41) |
| p0 | speechmatics | 50 | 12.3% | 50.0% | – | 0 | names 15/30, Hyper 0/0 | baseline | baseline | baseline |
| p0 | assemblyai | 50 | 9.0% | 93.3% | – | 0 | names 28/30, Hyper 0/0 | -5.9 to -0.9 (n=50) | +25.9 to +64.0 (n=50) | – (n=50) |
| p0 | deepgram-list | 50 | 22.6% | 46.7% | – | 0 | names 14/30, Hyper 0/0 | +6.5 to +14.5 (n=50) | -23.1 to +16.2 (tie) (n=50) | – (n=50) |
| p0 | deepgram-nolist | 50 | 23.1% | 20.0% | – | 0 | names 6/30, Hyper 0/0 | +6.9 to +15.1 (n=50) | -44.8 to -14.8 (n=50) | – (n=50) |
| p0 | gemini-list | 50 | 11.8% | 80.0% | – | 1 | names 24/30, Hyper 0/0 | -2.8 to +1.7 (tie) (n=50) | +12.1 to +52.0 (n=50) | – (n=50) |
| p0 | openai-upload | 50 | 7.2% | 60.0% | – | 1 | names 18/30, Hyper 0/0 | -7.8 to -2.7 (n=50) | -9.4 to +28.6 (tie) (n=50) | – (n=50) |
| p0 | soniox-list | 50 | 10.8% | 76.7% | – | 1 | names 23/30, Hyper 0/0 | -4.1 to +1.2 (tie) (n=50) | +10.7 to +45.8 (n=50) | – (n=50) |
| p0 | soniox-nolist | 50 | 11.7% | 53.3% | – | 1 | names 16/30, Hyper 0/0 | -3.2 to +2.1 (tie) (n=50) | -8.7 to +16.0 (tie) (n=50) | – (n=50) |
| p0 | speechmatics-enhanced-list | 50 | 10.8% | 100.0% | – | 0 | names 30/30, Hyper 0/0 | -3.7 to +0.5 (tie) (n=50) | +33.3 to +71.4 (n=50) | – (n=50) |
| gt | speechmatics | 37 | 9.9% | 44.4% | 0.0% | 2 | names 12/27, Hyper 0/1 | baseline | baseline | baseline |
| gt | assemblyai | 37 | 11.1% | 88.9% | 0.0% | 1 | names 24/27, Hyper 0/1 | -1.4 to +4.1 (tie) (n=37) | +26.3 to +64.3 (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | deepgram-list | 37 | 21.7% | 37.0% | 0.0% | 1 | names 10/27, Hyper 0/1 | +9.7 to +14.0 (n=37) | -21.1 to +0.0 (tie) (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | deepgram-nolist | 37 | 21.6% | 33.3% | 0.0% | 1 | names 9/27, Hyper 0/1 | +9.7 to +13.7 (n=37) | -22.2 to +0.0 (tie) (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | gemini-list | 34 | 11.7% | 85.2% | 0.0% | 1 | names 23/27, Hyper 0/1 | -0.3 to +4.9 (tie) (n=34) | +20.0 to +63.2 (n=34) | +0.0 to +0.0 (tie) (n=34) |
| gt | openai-upload | 37 | 9.6% | 66.7% | 0.0% | 0 | names 18/27, Hyper 0/1 | -2.8 to +1.8 (tie) (n=37) | -8.7 to +46.4 (tie) (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | soniox-list | 37 | 11.0% | 88.9% | 0.0% | 2 | names 24/27, Hyper 0/1 | -1.6 to +3.5 (tie) (n=37) | +21.4 to +70.6 (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | soniox-nolist | 37 | 11.6% | 48.1% | 0.0% | 3 | names 13/27, Hyper 0/1 | -0.9 to +4.1 (tie) (n=37) | -17.6 to +24.3 (tie) (n=37) | +0.0 to +0.0 (tie) (n=37) |
| gt | speechmatics-enhanced-list | 37 | 13.8% | 88.9% | 100.0% | 2 | names 24/27, Hyper 1/1 | +1.5 to +6.3 (n=37) | +25.9 to +65.0 (n=37) | +100.0 to +100.0 (n=37) |
| es30 | speechmatics | 30 | 8.5% | 63.3% | 30.0% | 0 | names 31/49, Hyper 3/10 | baseline | baseline | baseline |
| es30 | assemblyai | 26 | 3.9% | 100.0% | 100.0% | 0 | names 43/43, Hyper 7/7 | -10.5 to +0.0 (tie) (n=26) | +18.4 to +54.1 (n=26) | +33.3 to +100.0 (n=26) |
| es30 | soniox-list | 30 | 4.5% | 85.7% | 40.0% | 0 | names 42/49, Hyper 4/10 | -9.7 to -0.3 (n=30) | +11.5 to +35.3 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| es30 | speechmatics-enhanced-list | 30 | 4.0% | 79.6% | 40.0% | 0 | names 39/49, Hyper 4/10 | -10.1 to -1.0 (n=30) | +4.3 to +30.2 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| gen | speechmatics | 20 | 18.0% | 64.7% | 85.7% | 0 | names 22/34, Hyper 12/14 | baseline | baseline | baseline |
| gen | assemblyai | 20 | 2.7% | 97.1% | 92.9% | 0 | names 33/34, Hyper 13/14 | -24.4 to -7.4 (n=20) | +16.7 to +47.4 (n=20) | +0.0 to +23.1 (tie) (n=20) |
| gen | deepgram-list | 20 | 13.1% | 73.5% | 64.3% | 0 | names 25/34, Hyper 9/14 | -15.3 to +3.9 (tie) (n=20) | -5.9 to +23.7 (tie) (n=20) | -50.0 to +8.3 (tie) (n=20) |
| gen | deepgram-nolist | 20 | 20.8% | 47.1% | 35.7% | 0 | names 16/34, Hyper 5/14 | -7.0 to +11.4 (tie) (n=20) | -33.3 to -2.9 (n=20) | -76.9 to -23.5 (n=20) |
| gen | gemini-list | 20 | 4.9% | 85.3% | 78.6% | 1 | names 29/34, Hyper 11/14 | -22.7 to -5.0 (n=20) | +5.6 to +36.4 (n=20) | -33.3 to +16.7 (tie) (n=20) |
| gen | openai-upload | 20 | 12.0% | 61.8% | 42.9% | 0 | names 21/34, Hyper 6/14 | -17.3 to +4.4 (tie) (n=20) | -21.2 to +16.1 (tie) (n=20) | -69.2 to -16.7 (n=20) |
| gen | soniox-list | 20 | 7.1% | 94.1% | 100.0% | 2 | names 32/34, Hyper 14/14 | -21.1 to -2.2 (n=20) | +14.3 to +45.2 (n=20) | +0.0 to +35.7 (tie) (n=20) |
| gen | soniox-nolist | 20 | 16.4% | 67.6% | 50.0% | 1 | names 23/34, Hyper 7/14 | -14.3 to +10.3 (tie) (n=20) | -18.2 to +22.2 (tie) (n=20) | -61.5 to -12.5 (n=20) |
| gen | speechmatics-enhanced-list | 20 | 10.4% | 79.4% | 92.9% | 5 | names 27/34, Hyper 13/14 | -18.5 to +2.1 (tie) (n=20) | -6.2 to +34.3 (tie) (n=20) | +0.0 to +23.1 (tie) (n=20) |
| long | speechmatics | 8 (small) | 1.8% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | baseline | baseline | baseline |
| long | assemblyai | 8 (small) | 1.7% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.1 to +0.7 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | deepgram-list | 8 (small) | 4.4% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | +1.5 to +3.6 (n=8) | -14.3 to +16.7 (tie) (n=8) | – (n=8) |
| long | deepgram-nolist | 8 (small) | 4.6% | 82.4% | – | 0 | names 14/17, Hyper 0/0 | +1.6 to +4.0 (n=8) | -28.6 to +16.7 (tie) (n=8) | – (n=8) |
| long | gemini-list | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | openai-upload | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-list | 8 (small) | 2.2% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -0.7 to +1.2 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-nolist | 8 (small) | 2.4% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | -0.6 to +1.6 (tie) (n=8) | -15.0 to +25.0 (tie) (n=8) | – (n=8) |
| long | speechmatics-enhanced-list | 8 (small) | 1.8% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | +0.0 to +0.0 (tie) (n=8) | +0.0 to +16.7 (tie) (n=8) | – (n=8) |
| all | speechmatics | 145 | 9.7% | 60.5% | 60.0% | 2 | names 95/157, Hyper 15/25 | baseline | baseline | baseline |
| all | assemblyai | 141 | 8.2% | 96.0% | 90.9% | 1 | names 145/151, Hyper 20/22 | -3.2 to +0.3 (tie) (n=141) | +27.0 to +43.6 (n=141) | +9.1 to +47.4 (n=141) |
| all | deepgram-list | 115 | 19.2% | 59.3% | 60.0% | 1 | names 64/108, Hyper 9/15 | +7.5 to +11.2 (n=115) | -8.3 to +8.1 (tie) (n=115) | -50.0 to +8.3 (tie) (n=115) |
| all | deepgram-nolist | 115 | 19.7% | 41.7% | 33.3% | 1 | names 45/108, Hyper 5/15 | +8.0 to +11.7 (n=115) | -25.8 to -9.5 (n=115) | -73.3 to -20.0 (n=115) |
| all | gemini-list | 112 | 9.9% | 86.1% | 73.3% | 3 | names 93/108, Hyper 11/15 | -1.3 to +1.9 (tie) (n=112) | +17.4 to +36.6 (n=112) | -30.8 to +16.7 (tie) (n=112) |
| all | openai-upload | 115 | 7.9% | 68.5% | 40.0% | 1 | names 74/108, Hyper 6/15 | -3.7 to -0.5 (n=115) | -2.1 to +20.2 (tie) (n=115) | -66.7 to -15.4 (n=115) |
| all | soniox-list | 145 | 8.9% | 87.9% | 72.0% | 5 | names 138/157, Hyper 18/25 | -2.5 to +0.7 (tie) (n=145) | +19.9 to +35.2 (n=145) | +0.0 to +26.1 (tie) (n=145) |
| all | soniox-nolist | 115 | 10.6% | 63.0% | 46.7% | 5 | names 68/108, Hyper 7/15 | -1.0 to +2.3 (tie) (n=115) | -5.8 to +12.7 (tie) (n=115) | -60.0 to -9.1 (n=115) |
| all | speechmatics-enhanced-list | 145 | 10.2% | 86.6% | 72.0% | 7 | names 136/157, Hyper 18/25 | -1.2 to +1.9 (tie) (n=145) | +18.1 to +34.6 (n=145) | +0.0 to +26.7 (tie) (n=145) |

### Judge (Claude Opus 5.5), baseline sm-none

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs sm-none, 95% interval | Faithful: vs sm-none, 95% interval | Sentences: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 87 | 2.84 | 3.39 | 3.67 | 4.99 | 22/87 scored 4 or 5 | baseline | baseline | baseline |
| voice | aa-gemini-fl | 79 | 3.66 | 3.81 | 4.27 | 4.95 | 48/79 scored 4 or 5 | +0.6 to +1.1 (n=79) | +0.2 to +0.7 (n=79) | +0.3 to +0.8 (n=79) |
| voice | aa-haiku | 87 | 3.54 | 3.75 | 4.18 | 4.92 | 47/87 scored 4 or 5 | +0.4 to +1.0 (n=87) | +0.0 to +0.7 (n=87) | +0.3 to +0.8 (n=87) |
| voice | aa-luna | 87 | 3.61 | 3.90 | 4.15 | 4.99 | 49/87 scored 4 or 5 | +0.5 to +1.0 (n=87) | +0.3 to +0.8 (n=87) | +0.2 to +0.7 (n=87) |
| voice | aa-none | 87 | 3.48 | 3.89 | 3.97 | 4.99 | 42/87 scored 4 or 5 | +0.4 to +0.9 (n=87) | +0.3 to +0.7 (n=87) | +0.0 to +0.6 (n=87) |
| voice | aa-opus-ref | 87 | 3.80 | 3.91 | 4.41 | 4.97 | 57/87 scored 4 or 5 | +0.7 to +1.2 (n=87) | +0.3 to +0.8 (n=87) | +0.5 to +1.0 (n=87) |
| voice | sm-120b | 57 | 3.25 | 3.51 | 4.19 | 5.00 | 25/57 scored 4 or 5 | +0.1 to +0.5 (n=57) | -0.1 to +0.2 (tie) (n=57) | +0.1 to +0.6 (n=57) |
| voice | sm-gemini-fl | 79 | 3.30 | 3.52 | 4.18 | 4.86 | 37/79 scored 4 or 5 | +0.3 to +0.7 (n=79) | +0.0 to +0.3 (n=79) | +0.2 to +0.6 (n=79) |
| voice | sm-haiku | 87 | 3.20 | 3.40 | 4.21 | 4.97 | 39/87 scored 4 or 5 | +0.2 to +0.5 (n=87) | -0.2 to +0.2 (tie) (n=87) | +0.3 to +0.8 (n=87) |
| voice | sm-luna | 87 | 3.23 | 3.54 | 4.21 | 4.99 | 35/87 scored 4 or 5 | +0.2 to +0.6 (n=87) | +0.0 to +0.3 (n=87) | +0.3 to +0.7 (n=87) |
| voice | sm-opus-ref | 87 | 3.59 | 3.70 | 4.41 | 4.98 | 51/87 scored 4 or 5 | +0.6 to +0.9 (n=87) | +0.2 to +0.4 (n=87) | +0.5 to +1.0 (n=87) |
| voice | sm-qwen | 57 | 3.40 | 3.53 | 4.44 | 5.00 | 26/57 scored 4 or 5 | +0.3 to +0.7 (n=57) | -0.0 to +0.2 (tie) (n=57) | +0.4 to +0.9 (n=57) |
| voice | sx-gemini-fl | 79 | 3.44 | 3.86 | 4.35 | 4.91 | 39/79 scored 4 or 5 | +0.3 to +0.9 (n=79) | +0.2 to +0.8 (n=79) | +0.3 to +0.9 (n=79) |
| voice | sx-haiku | 87 | 3.52 | 3.74 | 4.33 | 4.94 | 49/87 scored 4 or 5 | +0.4 to +1.0 (n=87) | +0.0 to +0.7 (n=87) | +0.4 to +1.0 (n=87) |
| voice | sx-luna | 87 | 3.25 | 3.82 | 4.14 | 4.99 | 37/87 scored 4 or 5 | +0.1 to +0.7 (n=87) | +0.1 to +0.7 (n=87) | +0.2 to +0.7 (n=87) |
| voice | sx-none | 87 | 2.92 | 3.76 | 4.08 | 4.99 | 24/87 scored 4 or 5 | -0.2 to +0.4 (tie) (n=87) | +0.1 to +0.6 (n=87) | +0.1 to +0.7 (n=87) |
| voice | sx-opus-ref | 87 | 3.70 | 3.91 | 4.43 | 4.93 | 52/87 scored 4 or 5 | +0.6 to +1.2 (n=87) | +0.2 to +0.8 (n=87) | +0.5 to +1.0 (n=87) |
| voice-es | sm-none | 46 | 2.83 | 3.43 | 3.50 | 4.98 | 11/46 scored 4 or 5 | baseline | baseline | baseline |
| voice-es | aa-gemini-fl | 38 | 3.53 | 3.74 | 4.03 | 4.97 | 22/38 scored 4 or 5 | +0.4 to +1.1 (n=38) | +0.0 to +0.7 (n=38) | +0.1 to +0.7 (n=38) |
| voice-es | aa-haiku | 46 | 3.37 | 3.63 | 3.93 | 4.89 | 22/46 scored 4 or 5 | +0.2 to +0.9 (n=46) | -0.2 to +0.5 (tie) (n=46) | +0.1 to +0.8 (n=46) |
| voice-es | aa-luna | 46 | 3.46 | 3.76 | 3.91 | 4.98 | 23/46 scored 4 or 5 | +0.3 to +0.9 (n=46) | +0.0 to +0.6 (n=46) | +0.1 to +0.7 (n=46) |
| voice-es | aa-none | 46 | 3.33 | 3.72 | 3.76 | 4.98 | 19/46 scored 4 or 5 | +0.2 to +0.8 (n=46) | -0.0 to +0.6 (tie) (n=46) | -0.1 to +0.6 (tie) (n=46) |
| voice-es | aa-opus-ref | 46 | 3.63 | 3.76 | 4.20 | 4.96 | 26/46 scored 4 or 5 | +0.5 to +1.1 (n=46) | +0.0 to +0.6 (n=46) | +0.4 to +1.0 (n=46) |
| voice-es | sm-120b | 16 | 3.50 | 3.94 | 4.00 | 5.00 | 8/16 scored 4 or 5 | -0.1 to +0.9 (tie) (n=16) | -0.1 to +0.6 (tie) (n=16) | -0.2 to +0.8 (tie) (n=16) |
| voice-es | sm-gemini-fl | 38 | 3.34 | 3.66 | 3.92 | 4.84 | 17/38 scored 4 or 5 | +0.3 to +0.8 (n=38) | +0.1 to +0.5 (n=38) | +0.1 to +0.5 (n=38) |
| voice-es | sm-haiku | 46 | 3.17 | 3.41 | 4.09 | 4.98 | 21/46 scored 4 or 5 | +0.1 to +0.6 (n=46) | -0.3 to +0.2 (tie) (n=46) | +0.3 to +0.9 (n=46) |
| voice-es | sm-luna | 46 | 3.28 | 3.65 | 4.09 | 4.98 | 19/46 scored 4 or 5 | +0.3 to +0.7 (n=46) | +0.1 to +0.4 (n=46) | +0.3 to +0.9 (n=46) |
| voice-es | sm-opus-ref | 46 | 3.63 | 3.80 | 4.26 | 4.98 | 27/46 scored 4 or 5 | +0.5 to +1.1 (n=46) | +0.2 to +0.6 (n=46) | +0.5 to +1.0 (n=46) |
| voice-es | sm-qwen | 16 | 3.75 | 3.88 | 4.38 | 5.00 | 9/16 scored 4 or 5 | +0.2 to +1.1 (n=16) | -0.1 to +0.5 (tie) (n=16) | +0.3 to +1.1 (n=16) |
| voice-es | sx-gemini-fl | 38 | 3.61 | 3.95 | 4.32 | 4.89 | 20/38 scored 4 or 5 | +0.4 to +1.3 (n=38) | +0.2 to +1.0 (n=38) | +0.3 to +1.1 (n=38) |
| voice-es | sx-haiku | 46 | 3.48 | 3.80 | 4.22 | 4.93 | 25/46 scored 4 or 5 | +0.2 to +1.1 (n=46) | -0.0 to +0.8 (tie) (n=46) | +0.3 to +1.1 (n=46) |
| voice-es | sx-luna | 46 | 3.22 | 3.87 | 4.07 | 4.98 | 19/46 scored 4 or 5 | -0.0 to +0.8 (tie) (n=46) | +0.0 to +0.8 (n=46) | +0.2 to +0.9 (n=46) |
| voice-es | sx-none | 46 | 2.96 | 3.78 | 4.00 | 4.98 | 13/46 scored 4 or 5 | -0.3 to +0.5 (tie) (n=46) | -0.0 to +0.7 (tie) (n=46) | +0.1 to +0.9 (n=46) |
| voice-es | sx-opus-ref | 46 | 3.70 | 3.98 | 4.30 | 4.91 | 27/46 scored 4 or 5 | +0.4 to +1.3 (n=46) | +0.2 to +0.9 (n=46) | +0.4 to +1.2 (n=46) |
| p0 | sm-none | 50 | 3.06 | 3.50 | 3.88 | 5.00 | 17/50 scored 4 or 5 | baseline | baseline | baseline |
| p0 | aa-gemini-fl | 50 | 3.76 | 3.86 | 4.48 | 5.00 | 32/50 scored 4 or 5 | +0.4 to +1.0 (n=50) | +0.0 to +0.7 (n=50) | +0.3 to +0.9 (n=50) |
| p0 | aa-haiku | 50 | 3.52 | 3.74 | 4.26 | 4.88 | 27/50 scored 4 or 5 | +0.0 to +0.9 (n=50) | -0.2 to +0.7 (tie) (n=50) | +0.1 to +0.7 (n=50) |
| p0 | aa-luna | 50 | 3.78 | 3.94 | 4.50 | 5.00 | 31/50 scored 4 or 5 | +0.4 to +1.0 (n=50) | +0.1 to +0.8 (n=50) | +0.3 to +0.9 (n=50) |
| p0 | aa-none | 50 | 3.62 | 3.92 | 4.28 | 5.00 | 27/50 scored 4 or 5 | +0.2 to +0.9 (n=50) | +0.1 to +0.8 (n=50) | +0.1 to +0.7 (n=50) |
| p0 | aa-opus-ref | 50 | 3.88 | 3.98 | 4.56 | 5.00 | 35/50 scored 4 or 5 | +0.5 to +1.2 (n=50) | +0.1 to +0.8 (n=50) | +0.4 to +1.0 (n=50) |
| p0 | sm-120b | 41 | 3.44 | 3.73 | 4.24 | 5.00 | 21/41 scored 4 or 5 | +0.1 to +0.6 (n=41) | -0.0 to +0.3 (tie) (n=41) | +0.0 to +0.6 (n=41) |
| p0 | sm-gemini-fl | 50 | 3.48 | 3.72 | 4.18 | 4.92 | 27/50 scored 4 or 5 | +0.2 to +0.6 (n=50) | +0.1 to +0.4 (n=50) | +0.1 to +0.5 (n=50) |
| p0 | sm-haiku | 50 | 3.46 | 3.68 | 4.28 | 5.00 | 25/50 scored 4 or 5 | +0.2 to +0.6 (n=50) | +0.0 to +0.3 (n=50) | +0.2 to +0.7 (n=50) |
| p0 | sm-luna | 50 | 3.52 | 3.72 | 4.50 | 5.00 | 26/50 scored 4 or 5 | +0.2 to +0.7 (n=50) | +0.1 to +0.4 (n=50) | +0.4 to +0.9 (n=50) |
| p0 | sm-opus-ref | 50 | 3.70 | 3.80 | 4.50 | 5.00 | 30/50 scored 4 or 5 | +0.4 to +0.9 (n=50) | +0.1 to +0.5 (n=50) | +0.4 to +0.9 (n=50) |
| p0 | sm-qwen | 41 | 3.56 | 3.73 | 4.44 | 5.00 | 20/41 scored 4 or 5 | +0.3 to +0.7 (n=41) | +0.0 to +0.3 (tie) (n=41) | +0.3 to +0.8 (n=41) |
| p0 | sx-gemini-fl | 50 | 3.60 | 3.98 | 4.44 | 4.92 | 27/50 scored 4 or 5 | +0.1 to +0.9 (n=50) | +0.1 to +0.9 (n=50) | +0.2 to +0.9 (n=50) |
| p0 | sx-haiku | 50 | 3.70 | 3.92 | 4.48 | 5.00 | 31/50 scored 4 or 5 | +0.2 to +1.1 (n=50) | +0.0 to +0.8 (tie) (n=50) | +0.2 to +1.0 (n=50) |
| p0 | sx-luna | 50 | 3.60 | 3.98 | 4.38 | 5.00 | 28/50 scored 4 or 5 | +0.1 to +1.0 (n=50) | +0.1 to +0.9 (n=50) | +0.1 to +0.9 (n=50) |
| p0 | sx-none | 50 | 3.14 | 3.88 | 4.30 | 5.00 | 18/50 scored 4 or 5 | -0.3 to +0.5 (tie) (n=50) | +0.0 to +0.8 (tie) (n=50) | +0.1 to +0.8 (n=50) |
| p0 | sx-opus-ref | 50 | 3.88 | 4.10 | 4.58 | 5.00 | 32/50 scored 4 or 5 | +0.4 to +1.2 (n=50) | +0.2 to +1.0 (n=50) | +0.3 to +1.0 (n=50) |
| gt | sm-none | 37 | 2.54 | 3.24 | 3.38 | 4.97 | 5/37 scored 4 or 5 | baseline | baseline | baseline |
| gt | aa-gemini-fl | 29 | 3.48 | 3.72 | 3.90 | 4.86 | 16/29 scored 4 or 5 | +0.7 to +1.4 (n=29) | +0.2 to +1.1 (n=29) | -0.1 to +0.9 (tie) (n=29) |
| gt | aa-haiku | 37 | 3.57 | 3.76 | 4.08 | 4.97 | 20/37 scored 4 or 5 | +0.7 to +1.4 (n=37) | +0.1 to +0.9 (n=37) | +0.3 to +1.2 (n=37) |
| gt | aa-luna | 37 | 3.38 | 3.84 | 3.68 | 4.97 | 18/37 scored 4 or 5 | +0.5 to +1.2 (n=37) | +0.2 to +0.9 (n=37) | -0.1 to +0.8 (tie) (n=37) |
| gt | aa-none | 37 | 3.30 | 3.84 | 3.54 | 4.97 | 15/37 scored 4 or 5 | +0.4 to +1.1 (n=37) | +0.2 to +0.9 (n=37) | -0.3 to +0.6 (tie) (n=37) |
| gt | aa-opus-ref | 37 | 3.70 | 3.81 | 4.22 | 4.92 | 22/37 scored 4 or 5 | +0.8 to +1.5 (n=37) | +0.2 to +0.9 (n=37) | +0.5 to +1.2 (n=37) |
| gt | sm-120b | 16 | 2.75 | 2.94 | 4.06 | 5.00 | 4/16 scored 4 or 5 | +0.1 to +0.4 (n=16) | -0.3 to +0.0 (tie) (n=16) | +0.1 to +1.0 (n=16) |
| gt | sm-gemini-fl | 29 | 3.00 | 3.17 | 4.17 | 4.76 | 10/29 scored 4 or 5 | +0.2 to +1.0 (n=29) | -0.2 to +0.3 (tie) (n=29) | +0.2 to +1.1 (n=29) |
| gt | sm-haiku | 37 | 2.84 | 3.03 | 4.11 | 4.92 | 14/37 scored 4 or 5 | +0.0 to +0.6 (tie) (n=37) | -0.5 to +0.1 (tie) (n=37) | +0.4 to +1.1 (n=37) |
| gt | sm-luna | 37 | 2.84 | 3.30 | 3.81 | 4.97 | 9/37 scored 4 or 5 | +0.1 to +0.5 (n=37) | -0.1 to +0.2 (tie) (n=37) | +0.1 to +0.8 (n=37) |
| gt | sm-opus-ref | 37 | 3.43 | 3.57 | 4.30 | 4.95 | 21/37 scored 4 or 5 | +0.6 to +1.2 (n=37) | +0.1 to +0.5 (n=37) | +0.5 to +1.3 (n=37) |
| gt | sm-qwen | 16 | 3.00 | 3.00 | 4.44 | 5.00 | 6/16 scored 4 or 5 | +0.1 to +1.0 (n=16) | -0.2 to +0.1 (tie) (n=16) | +0.2 to +1.6 (n=16) |
| gt | sx-gemini-fl | 29 | 3.17 | 3.66 | 4.21 | 4.90 | 12/29 scored 4 or 5 | +0.3 to +1.2 (n=29) | +0.1 to +1.0 (n=29) | +0.2 to +1.2 (n=29) |
| gt | sx-haiku | 37 | 3.27 | 3.49 | 4.14 | 4.86 | 18/37 scored 4 or 5 | +0.2 to +1.2 (n=37) | -0.2 to +0.7 (tie) (n=37) | +0.3 to +1.2 (n=37) |
| gt | sx-luna | 37 | 2.78 | 3.59 | 3.81 | 4.97 | 9/37 scored 4 or 5 | -0.2 to +0.7 (tie) (n=37) | -0.1 to +0.8 (tie) (n=37) | +0.0 to +0.9 (tie) (n=37) |
| gt | sx-none | 37 | 2.62 | 3.59 | 3.78 | 4.97 | 6/37 scored 4 or 5 | -0.4 to +0.5 (tie) (n=37) | -0.1 to +0.8 (tie) (n=37) | -0.0 to +0.8 (tie) (n=37) |
| gt | sx-opus-ref | 37 | 3.46 | 3.65 | 4.22 | 4.84 | 20/37 scored 4 or 5 | +0.5 to +1.4 (n=37) | -0.0 to +0.8 (tie) (n=37) | +0.4 to +1.3 (n=37) |
| es30 | sm-none | 30 | 2.67 | 3.63 | 3.43 | 4.23 | 9/30 scored 4 or 5 | baseline | baseline | baseline |
| es30 | aa-haiku | 26 | 3.92 | 4.27 | 4.12 | 4.19 | 18/26 scored 4 or 5 | +0.7 to +1.9 (n=26) | +0.0 to +1.3 (tie) (n=26) | +0.3 to +1.3 (n=26) |
| es30 | aa-luna | 26 | 3.92 | 4.31 | 4.23 | 4.19 | 18/26 scored 4 or 5 | +0.7 to +1.9 (n=26) | +0.1 to +1.3 (n=26) | +0.3 to +1.5 (n=26) |
| es30 | aa-none | 26 | 3.54 | 4.23 | 3.65 | 4.12 | 14/26 scored 4 or 5 | +0.3 to +1.5 (n=26) | +0.0 to +1.3 (tie) (n=26) | -0.2 to +0.8 (tie) (n=26) |
| es30 | aa-opus-ref | 26 | 4.35 | 4.62 | 4.73 | 4.23 | 22/26 scored 4 or 5 | +1.2 to +2.2 (n=26) | +0.5 to +1.6 (n=26) | +0.9 to +2.0 (n=26) |
| es30 | sm-haiku | 30 | 3.33 | 3.80 | 4.03 | 4.33 | 13/30 scored 4 or 5 | +0.4 to +1.0 (n=30) | +0.0 to +0.4 (tie) (n=30) | +0.3 to +1.0 (n=30) |
| es30 | sm-luna | 30 | 3.17 | 3.80 | 3.90 | 4.23 | 12/30 scored 4 or 5 | +0.2 to +0.8 (n=30) | -0.0 to +0.4 (tie) (n=30) | +0.2 to +0.8 (n=30) |
| es30 | sm-opus-ref | 30 | 4.03 | 4.40 | 4.57 | 4.33 | 22/30 scored 4 or 5 | +1.0 to +1.8 (n=30) | +0.5 to +1.1 (n=30) | +0.7 to +1.6 (n=30) |
| es30 | sx-haiku | 30 | 3.63 | 4.27 | 4.33 | 4.23 | 17/30 scored 4 or 5 | +0.5 to +1.4 (n=30) | +0.1 to +1.1 (n=30) | +0.4 to +1.4 (n=30) |
| es30 | sx-luna | 30 | 3.70 | 4.43 | 4.10 | 4.23 | 17/30 scored 4 or 5 | +0.6 to +1.5 (n=30) | +0.3 to +1.3 (n=30) | +0.1 to +1.2 (n=30) |
| es30 | sx-none | 30 | 3.40 | 4.30 | 3.90 | 4.23 | 13/30 scored 4 or 5 | +0.3 to +1.2 (n=30) | +0.1 to +1.2 (n=30) | -0.1 to +1.0 (tie) (n=30) |
| es30 | sx-opus-ref | 30 | 3.83 | 4.33 | 4.67 | 4.27 | 18/30 scored 4 or 5 | +0.7 to +1.7 (n=30) | +0.2 to +1.2 (n=30) | +0.7 to +1.8 (n=30) |

### Judge, paired block of 35 live transcripts (baseline: what the app pasted with gpt-oss-20b)

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs app-20b, 95% interval | Faithful: vs app-20b, 95% interval | Sentences: vs app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice-es | app-20b | 21 | 2.76 | 3.14 | 3.57 | 5.00 | 1/21 scored 4 or 5 | baseline | baseline | baseline |
| voice-es | gemini-fl | 13 (small) | 3.23 | 3.23 | 4.23 | 4.92 | 5/13 scored 4 or 5 | +0.2 to +0.8 (n=13) | +0.1 to +0.5 (n=13) | +0.0 to +0.7 (tie) (n=13) |
| voice-es | haiku | 21 | 2.90 | 3.10 | 4.10 | 5.00 | 5/21 scored 4 or 5 | -0.1 to +0.4 (tie) (n=21) | -0.3 to +0.3 (tie) (n=21) | +0.1 to +1.0 (n=21) |
| voice-es | haiku-run2 | 13 (small) | 2.92 | 3.00 | 4.08 | 5.00 | 4/13 scored 4 or 5 | -0.2 to +0.7 (tie) (n=13) | -0.3 to +0.5 (tie) (n=13) | -0.4 to +0.7 (tie) (n=13) |
| voice-es | luna | 21 | 2.71 | 3.24 | 3.67 | 5.00 | 3/21 scored 4 or 5 | -0.3 to +0.2 (tie) (n=21) | -0.1 to +0.3 (tie) (n=21) | -0.1 to +0.4 (tie) (n=21) |
| voice-es | luna-run2 | 13 (small) | 3.08 | 3.38 | 4.15 | 5.00 | 3/13 scored 4 or 5 | -0.1 to +0.9 (tie) (n=13) | +0.2 to +0.8 (n=13) | +0.0 to +0.5 (tie) (n=13) |
| voice-es | none | 21 | 2.48 | 3.19 | 3.48 | 5.00 | 1/21 scored 4 or 5 | -0.5 to -0.0 (n=21) | -0.1 to +0.3 (tie) (n=21) | -0.2 to +0.0 (tie) (n=21) |
| voice-es | opus-ref | 21 | 3.76 | 3.71 | 4.57 | 4.90 | 13/21 scored 4 or 5 | +0.7 to +1.4 (n=21) | +0.1 to +1.0 (n=21) | +0.6 to +1.5 (n=21) |
| gt | app-20b | 35 | 2.63 | 3.00 | 3.63 | 5.00 | 3/35 scored 4 or 5 | baseline | baseline | baseline |
| gt | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| gt | haiku | 35 | 2.77 | 2.89 | 4.06 | 4.89 | 9/35 scored 4 or 5 | -0.2 to +0.5 (tie) (n=35) | -0.4 to +0.1 (tie) (n=35) | +0.0 to +0.9 (tie) (n=35) |
| gt | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| gt | luna | 35 | 2.66 | 3.06 | 3.77 | 5.00 | 7/35 scored 4 or 5 | -0.2 to +0.3 (tie) (n=35) | -0.1 to +0.2 (tie) (n=35) | -0.2 to +0.5 (tie) (n=35) |
| gt | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| gt | none | 35 | 2.37 | 3.03 | 3.46 | 5.00 | 2/35 scored 4 or 5 | -0.5 to -0.1 (n=35) | -0.1 to +0.2 (tie) (n=35) | -0.4 to -0.0 (n=35) |
| gt | opus-ref | 35 | 3.49 | 3.46 | 4.51 | 4.91 | 18/35 scored 4 or 5 | +0.6 to +1.2 (n=35) | +0.1 to +0.8 (n=35) | +0.5 to +1.3 (n=35) |

### Cleanup edits against gold, baseline sm-none

| Group | Run | n | Edits/100 | Zero-edit | Answered or ran on | Counts | Edits/100: vs sm-none, 95% interval | Zero-edit: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 87 | 10.23 | 4.6% | 1 | 4/87 | baseline | baseline |
| voice | aa-gemini-fl | 79 | 10.00 | 12.7% | 1 | 10/79 | -2.6 to +1.2 (tie) (n=79) | +1.3 to +15.2 (n=79) |
| voice | aa-haiku | 87 | 15.77 | 10.3% | 3 | 9/87 | -0.9 to +14.5 (tie) (n=87) | +0.0 to +12.6 (tie) (n=87) |
| voice | aa-luna | 87 | 8.95 | 11.5% | 1 | 10/87 | -3.0 to +0.4 (tie) (n=87) | +0.0 to +13.8 (tie) (n=87) |
| voice | aa-none | 87 | 8.66 | 11.5% | 1 | 10/87 | -3.3 to +0.0 (tie) (n=87) | +0.0 to +13.8 (tie) (n=87) |
| voice | aa-opus-ref | 87 | 8.52 | 14.9% | 1 | 13/87 | -3.5 to +0.1 (tie) (n=87) | +3.4 to +18.4 (n=87) |
| voice | sm-120b | 57 | 11.40 | 5.3% | 1 | 3/57 | -1.3 to +3.7 (tie) (n=57) | +0.0 to +0.0 (tie) (n=57) |
| voice | sm-gemini-fl | 79 | 11.01 | 5.1% | 0 | 4/79 | -0.6 to +1.4 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-gemini-fl-run2 | 79 | 11.49 | 5.1% | 0 | 4/79 | -0.2 to +2.0 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-haiku | 87 | 17.43 | 4.6% | 3 | 4/87 | +1.1 to +15.8 (n=87) | -3.4 to +3.4 (tie) (n=87) |
| voice | sm-haiku-run2 | 79 | 14.40 | 5.1% | 2 | 4/79 | +0.1 to +9.9 (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-luna | 87 | 10.22 | 4.6% | 1 | 4/87 | -0.6 to +0.6 (tie) (n=87) | -3.4 to +3.4 (tie) (n=87) |
| voice | sm-luna-run2 | 79 | 10.52 | 7.6% | 1 | 6/79 | -0.8 to +0.6 (tie) (n=79) | -2.5 to +7.6 (tie) (n=79) |
| voice | sm-opus-ref | 87 | 9.48 | 6.9% | 1 | 6/87 | -1.5 to +0.0 (tie) (n=87) | +0.0 to +5.7 (tie) (n=87) |
| voice | sm-qwen | 57 | 11.57 | 7.0% | 1 | 4/57 | -0.6 to +2.4 (tie) (n=57) | +0.0 to +5.3 (tie) (n=57) |
| voice | sx-gemini-fl | 79 | 10.27 | 10.1% | 0 | 8/79 | -2.8 to +1.9 (tie) (n=79) | -2.5 to +12.7 (tie) (n=79) |
| voice | sx-haiku | 87 | 18.88 | 9.2% | 3 | 8/87 | -1.0 to +23.8 (tie) (n=87) | -2.3 to +11.5 (tie) (n=87) |
| voice | sx-luna | 87 | 10.85 | 8.0% | 1 | 7/87 | -1.8 to +2.9 (tie) (n=87) | -3.4 to +10.3 (tie) (n=87) |
| voice | sx-none | 87 | 12.24 | 6.9% | 1 | 6/87 | -0.3 to +4.2 (tie) (n=87) | -4.6 to +9.2 (tie) (n=87) |
| voice | sx-opus-ref | 87 | 9.04 | 10.3% | 0 | 9/87 | -3.5 to +1.0 (tie) (n=87) | -1.1 to +13.8 (tie) (n=87) |

### Estimated time per clip (speech + cleanup measured apart)

| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
|---|---|---|---|---|---|---|---|
| sm-none | voice | 87 | 145 / 220 | none | 145 / 220 | 0/87 | 0/0 |
| sm-none | es30 | 30 | 142 / 231 | none | 142 / 231 | 0/30 | 0/0 |
| sm-none | all | 145 | 142 / 226 | none | 142 / 226 | 0/145 | 0/0 |
| aa-none | voice | 87 | 206 / 329 | none | 206 / 329 | 0/87 | 0/0 |
| aa-none | es30 | 26 | 191 / 258 | none | 191 / 258 | 0/26 | 0/0 |
| aa-none | all | 141 | 204 / 309 | none | 204 / 309 | 0/141 | 0/0 |
| sx-none | voice | 87 | 270 / 325 | none | 270 / 325 | 0/87 | 0/0 |
| sx-none | es30 | 30 | 249 / 314 | none | 249 / 314 | 0/30 | 0/0 |
| sx-none | all | 145 | 268 / 330 | none | 268 / 330 | 0/145 | 0/0 |
| smE-none | voice | 87 | 197 / 260 | none | 197 / 260 | 0/87 | 0/0 |
| smE-none | es30 | 30 | 187 / 316 | none | 187 / 316 | 0/30 | 0/0 |
| smE-none | all | 145 | 197 / 280 | none | 197 / 280 | 0/145 | 0/0 |
| sm-20b | voice | 57 | 140 / 213 | 323 / 596 | 470 / 771 | 6/57 | 0/57 |
| sm-20b | all | 71 | 140 / 208 | 320 / 550 | 468 / 761 | 6/71 | 0/71 |
| sm-120b | voice | 57 | 140 / 213 | 430 / 892 | 574 / 1018 | 13/57 | 3/57 |
| sm-120b | all | 71 | 140 / 208 | 403 / 1141 | 558 / 1270 | 15/71 | 5/71 |
| sm-qwen | voice | 57 | 140 / 213 | 246 / 481 | 429 / 656 | 4/57 | 0/57 |
| sm-qwen | all | 71 | 140 / 208 | 267 / 484 | 436 / 656 | 4/71 | 1/71 |
| sm-luna | voice | 87 | 145 / 220 | 752 / 1504 | 920 / 1667 | 54/87 | 20/87 |
| sm-luna | es30 | 30 | 142 / 231 | 653 / 1502 | 786 / 1676 | 15/30 | 7/30 |
| sm-luna | all | 145 | 142 / 226 | 698 / 1504 | 843 / 1670 | 83/145 | 34/145 |
| aa-luna | voice | 87 | 206 / 329 | 1228 / 1502 | 1473 / 1739 | 76/87 | 20/87 |
| aa-luna | es30 | 26 | 191 / 258 | 550 / 1491 | 770 / 1657 | 12/26 | 3/26 |
| aa-luna | all | 141 | 204 / 309 | 907 / 1502 | 1134 / 1716 | 108/141 | 29/141 |
| sx-luna | voice | 87 | 270 / 325 | 1393 / 1503 | 1621 / 1816 | 81/87 | 39/87 |
| sx-luna | es30 | 30 | 249 / 314 | 1024 / 1501 | 1338 / 1757 | 27/30 | 7/30 |
| sx-luna | all | 145 | 268 / 330 | 1273 / 1503 | 1550 / 1813 | 130/145 | 55/145 |
| sm-haiku | voice | 87 | 145 / 220 | 754 / 1201 | 912 / 1348 | 61/87 | 4/87 |
| sm-haiku | es30 | 30 | 142 / 231 | 664 / 951 | 860 / 1135 | 19/30 | 0/30 |
| sm-haiku | all | 145 | 142 / 226 | 718 / 1165 | 893 / 1330 | 95/145 | 6/145 |
| aa-haiku | voice | 87 | 206 / 329 | 709 / 1172 | 928 / 1422 | 63/87 | 2/87 |
| aa-haiku | es30 | 26 | 191 / 258 | 701 / 829 | 890 / 1020 | 19/26 | 0/26 |
| aa-haiku | all | 141 | 204 / 309 | 701 / 1053 | 907 / 1313 | 100/141 | 3/141 |
| sx-haiku | voice | 87 | 270 / 325 | 759 / 1192 | 1013 / 1468 | 80/87 | 2/87 |
| sx-haiku | es30 | 30 | 249 / 314 | 702 / 866 | 949 / 1139 | 27/30 | 0/30 |
| sx-haiku | all | 145 | 268 / 330 | 710 / 1090 | 998 / 1349 | 130/145 | 3/145 |
| sm-gemini-fl | voice | 79 | 145 / 226 | 660 / 1451 | 803 / 1581 | 41/79 | 8/79 |
| sm-gemini-fl | es30 | 29 | 143 / 231 | 1276 / 1503 | 1417 / 1679 | 24/29 | 12/29 |
| sm-gemini-fl | all | 136 | 142 / 230 | 685 / 1501 | 862 / 1635 | 78/136 | 21/136 |
| aa-gemini-fl | voice | 79 | 206 / 321 | 712 / 1503 | 968 / 1736 | 50/79 | 24/79 |
| aa-gemini-fl | es30 | 1 | 181 / 181 | 1502 / 1502 | 1683 / 1683 | 1/1 | 1/1 |
| aa-gemini-fl | all | 108 | 205 / 309 | 711 / 1503 | 956 / 1730 | 65/108 | 30/108 |
| sx-gemini-fl | voice | 79 | 270 / 325 | 819 / 1502 | 1124 / 1797 | 67/79 | 23/79 |
| sx-gemini-fl | all | 107 | 270 / 330 | 873 / 1502 | 1155 / 1797 | 89/107 | 37/107 |
| sm-opus-ref | voice | 87 | 145 / 220 | 2400 / 4576 | 2586 / 4715 | 87/87 | 0/87 |
| sm-opus-ref | es30 | 30 | 142 / 231 | 1881 / 3681 | 2042 / 3793 | 30/30 | 0/30 |
| sm-opus-ref | all | 145 | 142 / 226 | 2172 / 4189 | 2341 / 4360 | 145/145 | 0/145 |
| aa-opus-ref | voice | 87 | 206 / 329 | 2177 / 3884 | 2393 / 4076 | 87/87 | 0/87 |
| aa-opus-ref | es30 | 26 | 191 / 258 | 1963 / 3085 | 2217 / 3323 | 26/26 | 0/26 |
| aa-opus-ref | all | 141 | 204 / 309 | 2053 / 3731 | 2251 / 3968 | 140/141 | 0/141 |
| sx-opus-ref | voice | 87 | 270 / 325 | 2171 / 4249 | 2480 / 4572 | 87/87 | 0/87 |
| sx-opus-ref | es30 | 30 | 249 / 314 | 1837 / 3502 | 2170 / 3724 | 30/30 | 0/30 |
| sx-opus-ref | all | 145 | 268 / 330 | 2091 / 4071 | 2337 / 4304 | 145/145 | 0/145 |

AssemblyAI speech with the Groq cleanup times of the same clips (cleanups ran on Speechmatics text):

| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
|---|---|---|---|---|---|---|---|
| aa-20b | voice | 57 | 204 / 287 | 323 / 596 | 535 / 791 | 6/57 | 0/57 |
| aa-20b | all | 71 | 202 / 287 | 320 / 550 | 523 / 777 | 6/71 | 0/71 |
| aa-qwen | voice | 57 | 204 / 287 | 246 / 481 | 495 / 697 | 4/57 | 0/57 |
| aa-qwen | all | 71 | 202 / 287 | 267 / 484 | 492 / 697 | 5/71 | 1/71 |
| aa-120b | voice | 57 | 204 / 287 | 430 / 892 | 641 / 1112 | 18/57 | 3/57 |
| aa-120b | all | 71 | 202 / 287 | 403 / 1141 | 622 / 1300 | 20/71 | 5/71 |

Judge spend for the 8: USD 0.22 (main) and USD 0.10 (paired block).

## Round 2, with the owner's 11 newest corrections (17 December 2026, night)

3 more Spanish dictations added to gt after the 8 above: gt 40 (24 es), his voice (p0 + gt) 90 (49 es), all 148. Flash-Lite and the Groq models did not run on the 11 (quota); Gemini speech refused 1 of the 3.

### Speech, per set (baseline: speechmatics)

| Group | Run | n | WER | Names right | Hyper kept | Wrong names | Counts | WER: vs speechmatics, 95% interval | Names right: vs speechmatics, 95% interval | Hyper kept: vs speechmatics, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | speechmatics | 90 | 11.3% | 46.6% | 0.0% | 2 | names 27/58, Hyper 0/1 | baseline | baseline | baseline |
| voice | assemblyai | 90 | 10.5% | 91.4% | 0.0% | 1 | names 53/58, Hyper 0/1 | -2.8 to +1.4 (tie) (n=90) | +32.6 to +58.5 (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | deepgram-list | 90 | 22.1% | 43.1% | 0.0% | 1 | names 25/58, Hyper 0/1 | +8.8 to +12.8 (n=90) | -15.6 to +8.3 (tie) (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | deepgram-nolist | 90 | 22.2% | 25.9% | 0.0% | 1 | names 15/58, Hyper 0/1 | +9.0 to +12.9 (n=90) | -30.9 to -11.3 (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | gemini-list | 86 | 11.8% | 82.8% | 0.0% | 2 | names 48/58, Hyper 0/1 | -0.7 to +3.0 (tie) (n=86) | +22.4 to +50.8 (n=86) | +0.0 to +0.0 (tie) (n=86) |
| voice | openai-upload | 90 | 8.8% | 63.8% | 0.0% | 1 | names 37/58, Hyper 0/1 | -4.5 to -0.7 (n=90) | +0.0 to +32.7 (tie) (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | soniox-list | 90 | 10.9% | 82.8% | 0.0% | 3 | names 48/58, Hyper 0/1 | -2.4 to +1.5 (tie) (n=90) | +22.2 to +51.3 (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | soniox-nolist | 90 | 11.6% | 51.7% | 0.0% | 4 | names 30/58, Hyper 0/1 | -1.6 to +2.2 (tie) (n=90) | -6.2 to +16.7 (tie) (n=90) | +0.0 to +0.0 (tie) (n=90) |
| voice | speechmatics-enhanced-list | 90 | 13.1% | 94.8% | 100.0% | 2 | names 55/58, Hyper 1/1 | +0.1 to +3.6 (n=90) | +36.2 to +61.8 (n=90) | +100.0 to +100.0 (n=90) |
| voice-es | speechmatics | 49 | 11.3% | 51.6% | – | 2 | names 16/31, Hyper 0/0 | baseline | baseline | baseline |
| voice-es | assemblyai | 49 | 11.7% | 96.8% | – | 1 | names 30/31, Hyper 0/0 | -2.2 to +3.2 (tie) (n=49) | +31.0 to +61.9 (n=49) | – (n=49) |
| voice-es | deepgram-list | 49 | 22.6% | 45.2% | – | 1 | names 14/31, Hyper 0/0 | +9.1 to +13.8 (n=49) | -23.5 to +10.3 (tie) (n=49) | – (n=49) |
| voice-es | deepgram-nolist | 49 | 22.8% | 25.8% | – | 1 | names 8/31, Hyper 0/0 | +9.4 to +13.9 (n=49) | -42.9 to -12.0 (n=49) | – (n=49) |
| voice-es | gemini-list | 45 | 12.9% | 87.1% | – | 1 | names 27/31, Hyper 0/0 | +0.6 to +4.7 (n=45) | +16.7 to +55.6 (n=45) | – (n=45) |
| voice-es | openai-upload | 49 | 10.4% | 58.1% | – | 0 | names 18/31, Hyper 0/0 | -3.0 to +1.1 (tie) (n=49) | -18.2 to +25.0 (tie) (n=49) | – (n=49) |
| voice-es | soniox-list | 49 | 11.4% | 83.9% | – | 1 | names 26/31, Hyper 0/0 | -2.1 to +2.3 (tie) (n=49) | +15.4 to +52.0 (n=49) | – (n=49) |
| voice-es | soniox-nolist | 49 | 12.1% | 54.8% | – | 3 | names 17/31, Hyper 0/0 | -1.4 to +3.0 (tie) (n=49) | -15.4 to +20.0 (tie) (n=49) | – (n=49) |
| voice-es | speechmatics-enhanced-list | 49 | 13.9% | 96.8% | – | 1 | names 30/31, Hyper 0/0 | +0.5 to +4.8 (n=49) | +30.8 to +61.9 (n=49) | – (n=49) |
| voice-en | speechmatics | 41 | 11.3% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | baseline | baseline | baseline |
| voice-en | assemblyai | 41 | 8.0% | 85.2% | 0.0% | 0 | names 23/27, Hyper 0/1 | -5.9 to -1.1 (n=41) | +23.8 to +70.0 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-list | 41 | 20.9% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | +6.4 to +13.3 (n=41) | -18.2 to +16.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-nolist | 41 | 21.1% | 25.9% | 0.0% | 0 | names 7/27, Hyper 0/1 | +6.4 to +13.4 (n=41) | -27.1 to +0.0 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | gemini-list | 41 | 9.8% | 77.8% | 0.0% | 1 | names 21/27, Hyper 0/1 | -5.1 to +1.6 (tie) (n=41) | +16.3 to +60.9 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | openai-upload | 41 | 5.6% | 70.4% | 0.0% | 1 | names 19/27, Hyper 0/1 | -9.5 to -2.7 (n=41) | +5.6 to +57.1 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-list | 41 | 10.0% | 81.5% | 0.0% | 2 | names 22/27, Hyper 0/1 | -5.3 to +2.2 (tie) (n=41) | +18.2 to +68.2 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-nolist | 41 | 10.8% | 48.1% | 0.0% | 1 | names 13/27, Hyper 0/1 | -4.6 to +3.0 (tie) (n=41) | +0.0 to +26.1 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | speechmatics-enhanced-list | 41 | 11.5% | 92.6% | 100.0% | 1 | names 25/27, Hyper 1/1 | -2.7 to +2.8 (tie) (n=41) | +31.7 to +78.6 (n=41) | +100.0 to +100.0 (n=41) |
| p0 | speechmatics | 50 | 12.3% | 50.0% | – | 0 | names 15/30, Hyper 0/0 | baseline | baseline | baseline |
| p0 | assemblyai | 50 | 9.0% | 93.3% | – | 0 | names 28/30, Hyper 0/0 | -5.9 to -0.9 (n=50) | +25.9 to +64.0 (n=50) | – (n=50) |
| p0 | deepgram-list | 50 | 22.6% | 46.7% | – | 0 | names 14/30, Hyper 0/0 | +6.5 to +14.5 (n=50) | -23.1 to +16.2 (tie) (n=50) | – (n=50) |
| p0 | deepgram-nolist | 50 | 23.1% | 20.0% | – | 0 | names 6/30, Hyper 0/0 | +6.9 to +15.1 (n=50) | -44.8 to -14.8 (n=50) | – (n=50) |
| p0 | gemini-list | 50 | 11.8% | 80.0% | – | 1 | names 24/30, Hyper 0/0 | -2.8 to +1.7 (tie) (n=50) | +12.1 to +52.0 (n=50) | – (n=50) |
| p0 | openai-upload | 50 | 7.2% | 60.0% | – | 1 | names 18/30, Hyper 0/0 | -7.8 to -2.7 (n=50) | -9.4 to +28.6 (tie) (n=50) | – (n=50) |
| p0 | soniox-list | 50 | 10.8% | 76.7% | – | 1 | names 23/30, Hyper 0/0 | -4.1 to +1.2 (tie) (n=50) | +10.7 to +45.8 (n=50) | – (n=50) |
| p0 | soniox-nolist | 50 | 11.7% | 53.3% | – | 1 | names 16/30, Hyper 0/0 | -3.2 to +2.1 (tie) (n=50) | -8.7 to +16.0 (tie) (n=50) | – (n=50) |
| p0 | speechmatics-enhanced-list | 50 | 10.8% | 100.0% | – | 0 | names 30/30, Hyper 0/0 | -3.7 to +0.5 (tie) (n=50) | +33.3 to +71.4 (n=50) | – (n=50) |
| gt | speechmatics | 40 | 10.7% | 42.9% | 0.0% | 2 | names 12/28, Hyper 0/1 | baseline | baseline | baseline |
| gt | assemblyai | 40 | 11.2% | 89.3% | 0.0% | 1 | names 25/28, Hyper 0/1 | -2.1 to +3.5 (tie) (n=40) | +28.6 to +66.7 (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | deepgram-list | 40 | 21.8% | 39.3% | 0.0% | 1 | names 11/28, Hyper 0/1 | +9.1 to +13.3 (n=40) | -17.9 to +9.7 (tie) (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | deepgram-nolist | 40 | 21.8% | 32.1% | 0.0% | 1 | names 9/28, Hyper 0/1 | +9.1 to +13.0 (n=40) | -21.4 to +0.0 (tie) (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | gemini-list | 36 | 11.8% | 85.7% | 0.0% | 1 | names 24/28, Hyper 0/1 | -0.6 to +4.7 (tie) (n=36) | +23.1 to +65.2 (n=36) | +0.0 to +0.0 (tie) (n=36) |
| gt | openai-upload | 40 | 9.6% | 67.9% | 0.0% | 0 | names 19/28, Hyper 0/1 | -3.5 to +1.2 (tie) (n=40) | -4.8 to +50.0 (tie) (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | soniox-list | 40 | 11.0% | 89.3% | 0.0% | 2 | names 25/28, Hyper 0/1 | -2.4 to +2.8 (tie) (n=40) | +24.2 to +71.4 (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | soniox-nolist | 40 | 11.6% | 50.0% | 0.0% | 3 | names 14/28, Hyper 0/1 | -1.7 to +3.3 (tie) (n=40) | -13.6 to +28.6 (tie) (n=40) | +0.0 to +0.0 (tie) (n=40) |
| gt | speechmatics-enhanced-list | 40 | 14.3% | 89.3% | 100.0% | 2 | names 25/28, Hyper 1/1 | +1.4 to +5.9 (n=40) | +29.0 to +66.7 (n=40) | +100.0 to +100.0 (n=40) |
| es30 | speechmatics | 30 | 8.5% | 63.3% | 30.0% | 0 | names 31/49, Hyper 3/10 | baseline | baseline | baseline |
| es30 | assemblyai | 26 | 3.9% | 100.0% | 100.0% | 0 | names 43/43, Hyper 7/7 | -10.5 to +0.0 (tie) (n=26) | +18.4 to +54.1 (n=26) | +33.3 to +100.0 (n=26) |
| es30 | soniox-list | 30 | 4.5% | 85.7% | 40.0% | 0 | names 42/49, Hyper 4/10 | -9.7 to -0.3 (n=30) | +11.5 to +35.3 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| es30 | speechmatics-enhanced-list | 30 | 4.0% | 79.6% | 40.0% | 0 | names 39/49, Hyper 4/10 | -10.1 to -1.0 (n=30) | +4.3 to +30.2 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| gen | speechmatics | 20 | 18.0% | 64.7% | 85.7% | 0 | names 22/34, Hyper 12/14 | baseline | baseline | baseline |
| gen | assemblyai | 20 | 2.7% | 97.1% | 92.9% | 0 | names 33/34, Hyper 13/14 | -24.4 to -7.4 (n=20) | +16.7 to +47.4 (n=20) | +0.0 to +23.1 (tie) (n=20) |
| gen | deepgram-list | 20 | 13.1% | 73.5% | 64.3% | 0 | names 25/34, Hyper 9/14 | -15.3 to +3.9 (tie) (n=20) | -5.9 to +23.7 (tie) (n=20) | -50.0 to +8.3 (tie) (n=20) |
| gen | deepgram-nolist | 20 | 20.8% | 47.1% | 35.7% | 0 | names 16/34, Hyper 5/14 | -7.0 to +11.4 (tie) (n=20) | -33.3 to -2.9 (n=20) | -76.9 to -23.5 (n=20) |
| gen | gemini-list | 20 | 4.9% | 85.3% | 78.6% | 1 | names 29/34, Hyper 11/14 | -22.7 to -5.0 (n=20) | +5.6 to +36.4 (n=20) | -33.3 to +16.7 (tie) (n=20) |
| gen | openai-upload | 20 | 12.0% | 61.8% | 42.9% | 0 | names 21/34, Hyper 6/14 | -17.3 to +4.4 (tie) (n=20) | -21.2 to +16.1 (tie) (n=20) | -69.2 to -16.7 (n=20) |
| gen | soniox-list | 20 | 7.1% | 94.1% | 100.0% | 2 | names 32/34, Hyper 14/14 | -21.1 to -2.2 (n=20) | +14.3 to +45.2 (n=20) | +0.0 to +35.7 (tie) (n=20) |
| gen | soniox-nolist | 20 | 16.4% | 67.6% | 50.0% | 1 | names 23/34, Hyper 7/14 | -14.3 to +10.3 (tie) (n=20) | -18.2 to +22.2 (tie) (n=20) | -61.5 to -12.5 (n=20) |
| gen | speechmatics-enhanced-list | 20 | 10.4% | 79.4% | 92.9% | 5 | names 27/34, Hyper 13/14 | -18.5 to +2.1 (tie) (n=20) | -6.2 to +34.3 (tie) (n=20) | +0.0 to +23.1 (tie) (n=20) |
| long | speechmatics | 8 (small) | 1.8% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | baseline | baseline | baseline |
| long | assemblyai | 8 (small) | 1.7% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.1 to +0.7 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | deepgram-list | 8 (small) | 4.4% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | +1.5 to +3.6 (n=8) | -14.3 to +16.7 (tie) (n=8) | – (n=8) |
| long | deepgram-nolist | 8 (small) | 4.6% | 82.4% | – | 0 | names 14/17, Hyper 0/0 | +1.6 to +4.0 (n=8) | -28.6 to +16.7 (tie) (n=8) | – (n=8) |
| long | gemini-list | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | openai-upload | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-list | 8 (small) | 2.2% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -0.7 to +1.2 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-nolist | 8 (small) | 2.4% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | -0.6 to +1.6 (tie) (n=8) | -15.0 to +25.0 (tie) (n=8) | – (n=8) |
| long | speechmatics-enhanced-list | 8 (small) | 1.8% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | +0.0 to +0.0 (tie) (n=8) | +0.0 to +16.7 (tie) (n=8) | – (n=8) |
| all | speechmatics | 148 | 10.1% | 60.1% | 60.0% | 2 | names 95/158, Hyper 15/25 | baseline | baseline | baseline |
| all | assemblyai | 144 | 8.4% | 96.1% | 90.9% | 1 | names 146/152, Hyper 20/22 | -3.5 to +0.1 (tie) (n=144) | +27.3 to +44.1 (n=144) | +9.5 to +47.4 (n=144) |
| all | deepgram-list | 118 | 19.4% | 59.6% | 60.0% | 1 | names 65/109, Hyper 9/15 | +7.2 to +10.9 (n=118) | -7.4 to +9.2 (tie) (n=118) | -50.0 to +8.3 (tie) (n=118) |
| all | deepgram-nolist | 118 | 19.9% | 41.3% | 33.3% | 1 | names 45/109, Hyper 5/15 | +7.8 to +11.3 (n=118) | -25.5 to -9.4 (n=118) | -73.3 to -20.0 (n=118) |
| all | gemini-list | 114 | 10.0% | 86.2% | 73.3% | 3 | names 94/109, Hyper 11/15 | -1.4 to +1.8 (tie) (n=114) | +18.1 to +37.2 (n=114) | -30.8 to +16.7 (tie) (n=114) |
| all | openai-upload | 118 | 8.0% | 68.8% | 40.0% | 1 | names 75/109, Hyper 6/15 | -4.1 to -0.9 (n=118) | -1.1 to +20.8 (tie) (n=118) | -66.7 to -15.4 (n=118) |
| all | soniox-list | 148 | 9.0% | 88.0% | 72.0% | 5 | names 139/158, Hyper 18/25 | -2.8 to +0.4 (tie) (n=148) | +20.4 to +35.5 (n=148) | +0.0 to +26.3 (tie) (n=148) |
| all | soniox-nolist | 118 | 10.7% | 63.3% | 46.7% | 5 | names 69/109, Hyper 7/15 | -1.4 to +2.0 (tie) (n=118) | -4.9 to +13.8 (tie) (n=118) | -60.0 to -9.1 (n=118) |
| all | speechmatics-enhanced-list | 148 | 10.6% | 86.7% | 72.0% | 7 | names 137/158, Hyper 18/25 | -1.1 to +1.9 (tie) (n=148) | +18.5 to +35.2 (n=148) | +0.0 to +26.1 (tie) (n=148) |

### Judge (Claude Opus 5.5), baseline sm-none

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs sm-none, 95% interval | Faithful: vs sm-none, 95% interval | Sentences: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 90 | 2.80 | 3.37 | 3.63 | 4.93 | 22/90 scored 4 or 5 | baseline | baseline | baseline |
| voice | aa-gemini-fl | 79 | 3.66 | 3.81 | 4.27 | 4.95 | 48/79 scored 4 or 5 | +0.6 to +1.1 (n=79) | +0.2 to +0.7 (n=79) | +0.3 to +0.8 (n=79) |
| voice | aa-haiku | 90 | 3.56 | 3.74 | 4.21 | 4.87 | 50/90 scored 4 or 5 | +0.5 to +1.0 (n=90) | +0.1 to +0.7 (n=90) | +0.3 to +0.9 (n=90) |
| voice | aa-luna | 90 | 3.59 | 3.89 | 4.10 | 4.93 | 50/90 scored 4 or 5 | +0.6 to +1.0 (n=90) | +0.3 to +0.8 (n=90) | +0.2 to +0.7 (n=90) |
| voice | aa-none | 90 | 3.47 | 3.88 | 3.92 | 4.93 | 43/90 scored 4 or 5 | +0.4 to +0.9 (n=90) | +0.3 to +0.8 (n=90) | +0.0 to +0.5 (n=90) |
| voice | aa-opus-ref | 90 | 3.80 | 3.91 | 4.41 | 4.93 | 59/90 scored 4 or 5 | +0.8 to +1.2 (n=90) | +0.3 to +0.8 (n=90) | +0.5 to +1.0 (n=90) |
| voice | sm-120b | 57 | 3.25 | 3.51 | 4.19 | 5.00 | 25/57 scored 4 or 5 | +0.1 to +0.5 (n=57) | -0.1 to +0.2 (tie) (n=57) | +0.1 to +0.6 (n=57) |
| voice | sm-gemini-fl | 79 | 3.30 | 3.52 | 4.18 | 4.86 | 37/79 scored 4 or 5 | +0.3 to +0.7 (n=79) | +0.0 to +0.3 (n=79) | +0.2 to +0.6 (n=79) |
| voice | sm-haiku | 90 | 3.19 | 3.41 | 4.20 | 4.91 | 40/90 scored 4 or 5 | +0.2 to +0.6 (n=90) | -0.1 to +0.2 (tie) (n=90) | +0.3 to +0.8 (n=90) |
| voice | sm-luna | 90 | 3.19 | 3.52 | 4.16 | 4.93 | 36/90 scored 4 or 5 | +0.2 to +0.6 (n=90) | +0.0 to +0.3 (n=90) | +0.3 to +0.7 (n=90) |
| voice | sm-opus-ref | 90 | 3.54 | 3.68 | 4.40 | 4.94 | 51/90 scored 4 or 5 | +0.6 to +0.9 (n=90) | +0.2 to +0.4 (n=90) | +0.5 to +1.0 (n=90) |
| voice | sm-qwen | 57 | 3.40 | 3.53 | 4.44 | 5.00 | 26/57 scored 4 or 5 | +0.3 to +0.7 (n=57) | -0.0 to +0.2 (tie) (n=57) | +0.4 to +0.9 (n=57) |
| voice | sx-gemini-fl | 79 | 3.44 | 3.86 | 4.35 | 4.91 | 39/79 scored 4 or 5 | +0.3 to +0.9 (n=79) | +0.2 to +0.8 (n=79) | +0.3 to +0.9 (n=79) |
| voice | sx-haiku | 90 | 3.51 | 3.73 | 4.33 | 4.89 | 50/90 scored 4 or 5 | +0.4 to +1.0 (n=90) | +0.1 to +0.7 (n=90) | +0.4 to +1.0 (n=90) |
| voice | sx-luna | 90 | 3.23 | 3.83 | 4.12 | 4.93 | 37/90 scored 4 or 5 | +0.1 to +0.7 (n=90) | +0.2 to +0.7 (n=90) | +0.2 to +0.8 (n=90) |
| voice | sx-none | 90 | 2.91 | 3.78 | 4.07 | 4.93 | 24/90 scored 4 or 5 | -0.2 to +0.4 (tie) (n=90) | +0.1 to +0.7 (n=90) | +0.2 to +0.7 (n=90) |
| voice | sx-opus-ref | 90 | 3.69 | 3.92 | 4.40 | 4.90 | 53/90 scored 4 or 5 | +0.6 to +1.2 (n=90) | +0.3 to +0.8 (n=90) | +0.5 to +1.0 (n=90) |
| voice-es | sm-none | 49 | 2.76 | 3.39 | 3.45 | 4.88 | 11/49 scored 4 or 5 | baseline | baseline | baseline |
| voice-es | aa-gemini-fl | 38 | 3.53 | 3.74 | 4.03 | 4.97 | 22/38 scored 4 or 5 | +0.4 to +1.1 (n=38) | +0.0 to +0.7 (n=38) | +0.1 to +0.7 (n=38) |
| voice-es | aa-haiku | 49 | 3.41 | 3.63 | 4.00 | 4.80 | 25/49 scored 4 or 5 | +0.3 to +1.0 (n=49) | -0.1 to +0.6 (tie) (n=49) | +0.2 to +0.9 (n=49) |
| voice-es | aa-luna | 49 | 3.43 | 3.76 | 3.84 | 4.88 | 24/49 scored 4 or 5 | +0.4 to +1.0 (n=49) | +0.1 to +0.7 (n=49) | +0.1 to +0.7 (n=49) |
| voice-es | aa-none | 49 | 3.31 | 3.71 | 3.69 | 4.88 | 20/49 scored 4 or 5 | +0.2 to +0.8 (n=49) | +0.0 to +0.6 (n=49) | -0.1 to +0.6 (tie) (n=49) |
| voice-es | aa-opus-ref | 49 | 3.63 | 3.78 | 4.20 | 4.90 | 28/49 scored 4 or 5 | +0.6 to +1.2 (n=49) | +0.1 to +0.7 (n=49) | +0.4 to +1.1 (n=49) |
| voice-es | sm-120b | 16 | 3.50 | 3.94 | 4.00 | 5.00 | 8/16 scored 4 or 5 | -0.1 to +0.9 (tie) (n=16) | -0.1 to +0.6 (tie) (n=16) | -0.2 to +0.8 (tie) (n=16) |
| voice-es | sm-gemini-fl | 38 | 3.34 | 3.66 | 3.92 | 4.84 | 17/38 scored 4 or 5 | +0.3 to +0.8 (n=38) | +0.1 to +0.5 (n=38) | +0.1 to +0.5 (n=38) |
| voice-es | sm-haiku | 49 | 3.16 | 3.43 | 4.08 | 4.88 | 22/49 scored 4 or 5 | +0.2 to +0.7 (n=49) | -0.2 to +0.3 (tie) (n=49) | +0.3 to +0.9 (n=49) |
| voice-es | sm-luna | 49 | 3.20 | 3.61 | 4.00 | 4.88 | 20/49 scored 4 or 5 | +0.3 to +0.7 (n=49) | +0.1 to +0.4 (n=49) | +0.3 to +0.8 (n=49) |
| voice-es | sm-opus-ref | 49 | 3.55 | 3.76 | 4.24 | 4.92 | 27/49 scored 4 or 5 | +0.6 to +1.1 (n=49) | +0.2 to +0.6 (n=49) | +0.5 to +1.1 (n=49) |
| voice-es | sm-qwen | 16 | 3.75 | 3.88 | 4.38 | 5.00 | 9/16 scored 4 or 5 | +0.2 to +1.1 (n=16) | -0.1 to +0.5 (tie) (n=16) | +0.3 to +1.1 (n=16) |
| voice-es | sx-gemini-fl | 38 | 3.61 | 3.95 | 4.32 | 4.89 | 20/38 scored 4 or 5 | +0.4 to +1.3 (n=38) | +0.2 to +1.0 (n=38) | +0.3 to +1.1 (n=38) |
| voice-es | sx-haiku | 49 | 3.47 | 3.80 | 4.22 | 4.84 | 26/49 scored 4 or 5 | +0.3 to +1.1 (n=49) | +0.0 to +0.8 (n=49) | +0.4 to +1.1 (n=49) |
| voice-es | sx-luna | 49 | 3.18 | 3.90 | 4.04 | 4.88 | 19/49 scored 4 or 5 | +0.0 to +0.8 (n=49) | +0.1 to +0.9 (n=49) | +0.2 to +0.9 (n=49) |
| voice-es | sx-none | 49 | 2.94 | 3.82 | 3.98 | 4.88 | 13/49 scored 4 or 5 | -0.2 to +0.6 (tie) (n=49) | +0.1 to +0.8 (n=49) | +0.2 to +0.9 (n=49) |
| voice-es | sx-opus-ref | 49 | 3.67 | 4.00 | 4.27 | 4.86 | 28/49 scored 4 or 5 | +0.5 to +1.3 (n=49) | +0.2 to +1.0 (n=49) | +0.4 to +1.2 (n=49) |
| gt | sm-none | 40 | 2.48 | 3.20 | 3.33 | 4.85 | 5/40 scored 4 or 5 | baseline | baseline | baseline |
| gt | aa-gemini-fl | 29 | 3.48 | 3.72 | 3.90 | 4.86 | 16/29 scored 4 or 5 | +0.7 to +1.4 (n=29) | +0.2 to +1.1 (n=29) | -0.1 to +0.9 (tie) (n=29) |
| gt | aa-haiku | 40 | 3.60 | 3.75 | 4.15 | 4.85 | 23/40 scored 4 or 5 | +0.8 to +1.5 (n=40) | +0.2 to +0.9 (n=40) | +0.4 to +1.3 (n=40) |
| gt | aa-luna | 40 | 3.35 | 3.83 | 3.60 | 4.85 | 19/40 scored 4 or 5 | +0.5 to +1.2 (n=40) | +0.3 to +1.0 (n=40) | -0.1 to +0.7 (tie) (n=40) |
| gt | aa-none | 40 | 3.27 | 3.83 | 3.48 | 4.85 | 16/40 scored 4 or 5 | +0.5 to +1.1 (n=40) | +0.3 to +0.9 (n=40) | -0.3 to +0.6 (tie) (n=40) |
| gt | aa-opus-ref | 40 | 3.70 | 3.83 | 4.22 | 4.85 | 24/40 scored 4 or 5 | +0.9 to +1.5 (n=40) | +0.3 to +1.0 (n=40) | +0.5 to +1.3 (n=40) |
| gt | sm-120b | 16 | 2.75 | 2.94 | 4.06 | 5.00 | 4/16 scored 4 or 5 | +0.1 to +0.4 (n=16) | -0.3 to +0.0 (tie) (n=16) | +0.1 to +1.0 (n=16) |
| gt | sm-gemini-fl | 29 | 3.00 | 3.17 | 4.17 | 4.76 | 10/29 scored 4 or 5 | +0.2 to +1.0 (n=29) | -0.2 to +0.3 (tie) (n=29) | +0.2 to +1.1 (n=29) |
| gt | sm-haiku | 40 | 2.85 | 3.08 | 4.10 | 4.80 | 15/40 scored 4 or 5 | +0.1 to +0.7 (n=40) | -0.4 to +0.2 (tie) (n=40) | +0.4 to +1.2 (n=40) |
| gt | sm-luna | 40 | 2.77 | 3.27 | 3.73 | 4.85 | 10/40 scored 4 or 5 | +0.1 to +0.5 (n=40) | -0.1 to +0.2 (tie) (n=40) | +0.1 to +0.7 (n=40) |
| gt | sm-opus-ref | 40 | 3.35 | 3.52 | 4.28 | 4.88 | 21/40 scored 4 or 5 | +0.6 to +1.1 (n=40) | +0.1 to +0.5 (n=40) | +0.6 to +1.3 (n=40) |
| gt | sm-qwen | 16 | 3.00 | 3.00 | 4.44 | 5.00 | 6/16 scored 4 or 5 | +0.1 to +1.0 (n=16) | -0.2 to +0.1 (tie) (n=16) | +0.2 to +1.6 (n=16) |
| gt | sx-gemini-fl | 29 | 3.17 | 3.66 | 4.21 | 4.90 | 12/29 scored 4 or 5 | +0.3 to +1.2 (n=29) | +0.1 to +1.0 (n=29) | +0.2 to +1.2 (n=29) |
| gt | sx-haiku | 40 | 3.27 | 3.50 | 4.15 | 4.75 | 19/40 scored 4 or 5 | +0.4 to +1.2 (n=40) | -0.1 to +0.8 (tie) (n=40) | +0.4 to +1.3 (n=40) |
| gt | sx-luna | 40 | 2.77 | 3.65 | 3.80 | 4.85 | 9/40 scored 4 or 5 | -0.1 to +0.7 (tie) (n=40) | +0.0 to +0.9 (n=40) | +0.1 to +0.9 (n=40) |
| gt | sx-none | 40 | 2.62 | 3.65 | 3.77 | 4.85 | 6/40 scored 4 or 5 | -0.2 to +0.6 (tie) (n=40) | +0.0 to +0.9 (n=40) | +0.0 to +0.9 (n=40) |
| gt | sx-opus-ref | 40 | 3.45 | 3.70 | 4.17 | 4.78 | 21/40 scored 4 or 5 | +0.6 to +1.4 (n=40) | +0.1 to +0.9 (n=40) | +0.4 to +1.3 (n=40) |

### Judge, paired block of 38 live transcripts (baseline: what the app pasted with gpt-oss-20b)

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs app-20b, 95% interval | Faithful: vs app-20b, 95% interval | Sentences: vs app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| gt | app-20b | 38 | 2.61 | 3.00 | 3.58 | 4.84 | 3/38 scored 4 or 5 | baseline | baseline | baseline |
| gt | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| gt | haiku | 38 | 2.84 | 2.95 | 4.05 | 4.76 | 11/38 scored 4 or 5 | -0.1 to +0.6 (tie) (n=38) | -0.3 to +0.2 (tie) (n=38) | +0.1 to +0.9 (n=38) |
| gt | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| gt | luna | 38 | 2.63 | 3.05 | 3.66 | 4.84 | 8/38 scored 4 or 5 | -0.2 to +0.3 (tie) (n=38) | -0.1 to +0.2 (tie) (n=38) | -0.2 to +0.4 (tie) (n=38) |
| gt | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| gt | none | 38 | 2.34 | 3.03 | 3.37 | 4.84 | 2/38 scored 4 or 5 | -0.4 to -0.1 (n=38) | -0.1 to +0.2 (tie) (n=38) | -0.4 to -0.1 (n=38) |
| gt | opus-ref | 38 | 3.45 | 3.45 | 4.47 | 4.84 | 18/38 scored 4 or 5 | +0.6 to +1.1 (n=38) | +0.2 to +0.8 (n=38) | +0.6 to +1.3 (n=38) |

### Cleanup edits against gold, baseline sm-none

| Group | Run | n | Edits/100 | Zero-edit | Answered or ran on | Counts | Edits/100: vs sm-none, 95% interval | Zero-edit: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 90 | 10.37 | 4.4% | 1 | 4/90 | baseline | baseline |
| voice | aa-gemini-fl | 79 | 10.00 | 12.7% | 1 | 10/79 | -2.6 to +1.2 (tie) (n=79) | +1.3 to +15.2 (n=79) |
| voice | aa-haiku | 90 | 15.54 | 10.0% | 3 | 9/90 | -1.0 to +14.1 (tie) (n=90) | +0.0 to +11.1 (tie) (n=90) |
| voice | aa-luna | 90 | 9.03 | 11.1% | 1 | 10/90 | -3.1 to +0.2 (tie) (n=90) | +0.0 to +13.3 (tie) (n=90) |
| voice | aa-none | 90 | 8.75 | 11.1% | 1 | 10/90 | -3.3 to -0.1 (n=90) | +0.0 to +13.3 (tie) (n=90) |
| voice | aa-opus-ref | 90 | 8.51 | 14.4% | 1 | 13/90 | -3.7 to -0.1 (n=90) | +2.2 to +17.8 (n=90) |
| voice | sm-120b | 57 | 11.40 | 5.3% | 1 | 3/57 | -1.3 to +3.7 (tie) (n=57) | +0.0 to +0.0 (tie) (n=57) |
| voice | sm-gemini-fl | 79 | 11.01 | 5.1% | 0 | 4/79 | -0.6 to +1.4 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-gemini-fl-run2 | 79 | 11.49 | 5.1% | 0 | 4/79 | -0.2 to +2.0 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-haiku | 90 | 17.24 | 4.4% | 3 | 4/90 | +0.9 to +15.2 (n=90) | -3.3 to +3.3 (tie) (n=90) |
| voice | sm-haiku-run2 | 79 | 14.40 | 5.1% | 2 | 4/79 | +0.1 to +9.9 (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-luna | 90 | 10.37 | 4.4% | 1 | 4/90 | -0.5 to +0.6 (tie) (n=90) | -3.3 to +3.3 (tie) (n=90) |
| voice | sm-luna-run2 | 79 | 10.52 | 7.6% | 1 | 6/79 | -0.8 to +0.6 (tie) (n=79) | -2.5 to +7.6 (tie) (n=79) |
| voice | sm-opus-ref | 90 | 9.54 | 6.7% | 1 | 6/90 | -1.5 to -0.1 (n=90) | +0.0 to +5.6 (tie) (n=90) |
| voice | sm-qwen | 57 | 11.57 | 7.0% | 1 | 4/57 | -0.6 to +2.4 (tie) (n=57) | +0.0 to +5.3 (tie) (n=57) |
| voice | sx-gemini-fl | 79 | 10.27 | 10.1% | 0 | 8/79 | -2.8 to +1.9 (tie) (n=79) | -2.5 to +12.7 (tie) (n=79) |
| voice | sx-haiku | 90 | 18.48 | 8.9% | 3 | 8/90 | -1.3 to +23.1 (tie) (n=90) | -2.2 to +11.1 (tie) (n=90) |
| voice | sx-luna | 90 | 10.89 | 7.8% | 1 | 7/90 | -1.7 to +2.7 (tie) (n=90) | -3.3 to +10.0 (tie) (n=90) |
| voice | sx-none | 90 | 12.23 | 6.7% | 1 | 6/90 | -0.4 to +4.0 (tie) (n=90) | -4.4 to +8.9 (tie) (n=90) |
| voice | sx-opus-ref | 90 | 8.98 | 10.0% | 0 | 9/90 | -3.7 to +0.8 (tie) (n=90) | -1.1 to +12.2 (tie) (n=90) |

### Estimated time per clip (speech + cleanup measured apart; aa-20b, aa-qwen, aa-120b use the cleanup times of the Speechmatics run)

| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
|---|---|---|---|---|---|---|---|
| sm-none | voice | 90 | 145 / 220 | none | 145 / 220 | 0/90 | 0/0 |
| sm-none | es30 | 30 | 142 / 231 | none | 142 / 231 | 0/30 | 0/0 |
| sm-none | all | 148 | 142 / 220 | none | 142 / 220 | 0/148 | 0/0 |
| aa-none | voice | 90 | 206 / 329 | none | 206 / 329 | 0/90 | 0/0 |
| aa-none | es30 | 26 | 191 / 258 | none | 191 / 258 | 0/26 | 0/0 |
| aa-none | all | 144 | 205 / 313 | none | 205 / 313 | 0/144 | 0/0 |
| sx-none | voice | 90 | 270 / 325 | none | 270 / 325 | 0/90 | 0/0 |
| sx-none | es30 | 30 | 249 / 314 | none | 249 / 314 | 0/30 | 0/0 |
| sx-none | all | 148 | 268 / 330 | none | 268 / 330 | 0/148 | 0/0 |
| smE-none | voice | 90 | 197 / 260 | none | 197 / 260 | 0/90 | 0/0 |
| smE-none | es30 | 30 | 187 / 316 | none | 187 / 316 | 0/30 | 0/0 |
| smE-none | all | 148 | 197 / 274 | none | 197 / 274 | 0/148 | 0/0 |
| sm-20b | voice | 57 | 140 / 213 | 323 / 596 | 470 / 771 | 6/57 | 0/57 |
| sm-20b | all | 71 | 140 / 208 | 320 / 550 | 468 / 761 | 6/71 | 0/71 |
| sm-120b | voice | 57 | 140 / 213 | 430 / 892 | 574 / 1018 | 13/57 | 3/57 |
| sm-120b | all | 71 | 140 / 208 | 403 / 1141 | 558 / 1270 | 15/71 | 5/71 |
| sm-qwen | voice | 57 | 140 / 213 | 246 / 481 | 429 / 656 | 4/57 | 0/57 |
| sm-qwen | all | 71 | 140 / 208 | 267 / 484 | 436 / 656 | 4/71 | 1/71 |
| aa-20b | voice | 57 | 204 / 287 | 323 / 596 | 535 / 791 | 6/57 | 0/57 |
| aa-20b | all | 71 | 202 / 287 | 320 / 550 | 523 / 777 | 6/71 | 0/71 |
| aa-qwen | voice | 57 | 204 / 287 | 246 / 481 | 495 / 697 | 4/57 | 0/57 |
| aa-qwen | all | 71 | 202 / 287 | 267 / 484 | 492 / 697 | 5/71 | 1/71 |
| aa-120b | voice | 57 | 204 / 287 | 430 / 892 | 641 / 1112 | 18/57 | 3/57 |
| aa-120b | all | 71 | 202 / 287 | 403 / 1141 | 622 / 1300 | 20/71 | 5/71 |
| sm-luna | voice | 90 | 145 / 220 | 752 / 1504 | 920 / 1693 | 57/90 | 22/90 |
| sm-luna | es30 | 30 | 142 / 231 | 653 / 1502 | 786 / 1676 | 15/30 | 7/30 |
| sm-luna | all | 148 | 142 / 220 | 712 / 1503 | 870 / 1676 | 86/148 | 36/148 |
| aa-luna | voice | 90 | 206 / 329 | 1240 / 1502 | 1483 / 1747 | 79/90 | 23/90 |
| aa-luna | es30 | 26 | 191 / 258 | 550 / 1491 | 770 / 1657 | 12/26 | 3/26 |
| aa-luna | all | 144 | 205 / 313 | 1004 / 1502 | 1184 / 1724 | 111/144 | 32/144 |
| sx-luna | voice | 90 | 270 / 325 | 1395 / 1503 | 1646 / 1816 | 84/90 | 42/90 |
| sx-luna | es30 | 30 | 249 / 314 | 1024 / 1501 | 1338 / 1757 | 27/30 | 7/30 |
| sx-luna | all | 148 | 268 / 330 | 1300 / 1503 | 1560 / 1810 | 133/148 | 58/148 |
| sm-haiku | voice | 90 | 145 / 220 | 754 / 1241 | 913 / 1354 | 64/90 | 4/90 |
| sm-haiku | es30 | 30 | 142 / 231 | 664 / 951 | 860 / 1135 | 19/30 | 0/30 |
| sm-haiku | all | 148 | 142 / 220 | 734 / 1165 | 899 / 1330 | 98/148 | 6/148 |
| aa-haiku | voice | 90 | 206 / 329 | 712 / 1179 | 928 / 1431 | 66/90 | 2/90 |
| aa-haiku | es30 | 26 | 191 / 258 | 701 / 829 | 890 / 1020 | 19/26 | 0/26 |
| aa-haiku | all | 144 | 205 / 313 | 709 / 1064 | 912 / 1320 | 103/144 | 3/144 |
| sx-haiku | voice | 90 | 270 / 325 | 762 / 1192 | 1035 / 1468 | 83/90 | 2/90 |
| sx-haiku | es30 | 30 | 249 / 314 | 702 / 866 | 949 / 1139 | 27/30 | 0/30 |
| sx-haiku | all | 148 | 268 / 330 | 717 / 1091 | 1006 / 1356 | 133/148 | 3/148 |
| sm-gemini-fl | voice | 79 | 145 / 226 | 660 / 1451 | 803 / 1581 | 41/79 | 8/79 |
| sm-gemini-fl | es30 | 29 | 143 / 231 | 1276 / 1503 | 1417 / 1679 | 24/29 | 12/29 |
| sm-gemini-fl | all | 136 | 142 / 230 | 685 / 1501 | 862 / 1635 | 78/136 | 21/136 |
| aa-gemini-fl | voice | 79 | 206 / 321 | 712 / 1503 | 968 / 1736 | 50/79 | 24/79 |
| aa-gemini-fl | es30 | 1 | 181 / 181 | 1502 / 1502 | 1683 / 1683 | 1/1 | 1/1 |
| aa-gemini-fl | all | 108 | 205 / 309 | 711 / 1503 | 956 / 1730 | 65/108 | 30/108 |
| sx-gemini-fl | voice | 79 | 270 / 325 | 819 / 1502 | 1124 / 1797 | 67/79 | 23/79 |
| sx-gemini-fl | all | 107 | 270 / 330 | 873 / 1502 | 1155 / 1797 | 89/107 | 37/107 |
| sm-opus-ref | voice | 90 | 145 / 220 | 2400 / 4684 | 2586 / 4869 | 90/90 | 0/90 |
| sm-opus-ref | es30 | 30 | 142 / 231 | 1881 / 3681 | 2042 / 3793 | 30/30 | 0/30 |
| sm-opus-ref | all | 148 | 142 / 220 | 2212 / 4217 | 2381 / 4432 | 148/148 | 0/148 |
| aa-opus-ref | voice | 90 | 206 / 329 | 2177 / 4107 | 2393 / 4253 | 90/90 | 0/90 |
| aa-opus-ref | es30 | 26 | 191 / 258 | 1963 / 3085 | 2217 / 3323 | 26/26 | 0/26 |
| aa-opus-ref | all | 144 | 205 / 313 | 2056 / 3858 | 2262 / 4066 | 143/144 | 0/144 |
| sx-opus-ref | voice | 90 | 270 / 325 | 2171 / 4649 | 2480 / 4974 | 90/90 | 0/90 |
| sx-opus-ref | es30 | 30 | 249 / 314 | 1837 / 3502 | 2170 / 3724 | 30/30 | 0/30 |
| sx-opus-ref | all | 148 | 268 / 330 | 2095 / 4146 | 2345 / 4449 | 148/148 | 0/148 |

Judge spend for the 3: USD 0.06 (main) and USD 0.03 (paired block).

## 18 December 2026: 9 newest corrections, Wispr-style gold split out, Groq 120b and Qwen on the live block

9 Spanish dictations added to gt (all 157 clips). 6 corrections whose gold the owner took from Wispr Flow are set gtw: out of the speech "voice" group (93 clips), kept in cleanup and judge numbers (99). Groq gpt-oss-120b and qwen3.8-27b ran on the 47 live transcripts, paced 7 s, behind groq_guard.sh (93 and 94 requests left before, 45 and 46 after; gpt-oss-20b not called). Measured on 18 December over a home connection.

### Speech, per set, Wispr-style gold as its own group (baseline: speechmatics)

| Group | Run | n | WER | Names right | Hyper kept | Wrong names | Counts | WER: vs speechmatics, 95% interval | Names right: vs speechmatics, 95% interval | Hyper kept: vs speechmatics, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | speechmatics | 93 | 11.1% | 46.7% | 0.0% | 2 | names 28/60, Hyper 0/1 | baseline | baseline | baseline |
| voice | assemblyai | 93 | 10.2% | 91.7% | 0.0% | 1 | names 55/60, Hyper 0/1 | -2.8 to +1.3 (tie) (n=93) | +33.3 to +58.2 (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | deepgram-list | 93 | 22.1% | 43.3% | 0.0% | 1 | names 26/60, Hyper 0/1 | +9.1 to +12.8 (n=93) | -14.8 to +8.0 (tie) (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | deepgram-nolist | 93 | 22.2% | 25.0% | 0.0% | 1 | names 15/60, Hyper 0/1 | +9.3 to +13.0 (n=93) | -31.6 to -12.2 (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | gemini-list | 89 | 11.9% | 83.3% | 0.0% | 2 | names 50/60, Hyper 0/1 | -0.8 to +2.8 (tie) (n=89) | +23.6 to +50.8 (n=89) | +0.0 to +0.0 (tie) (n=89) |
| voice | openai-upload | 93 | 9.1% | 63.3% | 0.0% | 3 | names 38/60, Hyper 0/1 | -3.9 to -0.3 (n=93) | +0.0 to +31.7 (tie) (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | soniox-list | 93 | 11.1% | 83.3% | 0.0% | 4 | names 50/60, Hyper 0/1 | -2.0 to +1.9 (tie) (n=93) | +23.3 to +51.4 (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | soniox-nolist | 93 | 11.9% | 53.3% | 0.0% | 4 | names 32/60, Hyper 0/1 | -1.2 to +2.6 (tie) (n=93) | -4.5 to +18.4 (tie) (n=93) | +0.0 to +0.0 (tie) (n=93) |
| voice | speechmatics-enhanced-list | 93 | 13.0% | 95.0% | 100.0% | 3 | names 57/60, Hyper 1/1 | +0.2 to +3.6 (n=93) | +36.7 to +61.5 (n=93) | +100.0 to +100.0 (n=93) |
| voice-es | speechmatics | 52 | 11.0% | 51.5% | – | 2 | names 17/33, Hyper 0/0 | baseline | baseline | baseline |
| voice-es | assemblyai | 52 | 11.3% | 97.0% | – | 1 | names 32/33, Hyper 0/0 | -2.3 to +3.0 (tie) (n=52) | +31.8 to +60.7 (n=52) | – (n=52) |
| voice-es | deepgram-list | 52 | 22.6% | 45.5% | – | 1 | names 15/33, Hyper 0/0 | +9.5 to +14.0 (n=52) | -21.6 to +9.1 (tie) (n=52) | – (n=52) |
| voice-es | deepgram-nolist | 52 | 22.8% | 24.2% | – | 1 | names 8/33, Hyper 0/0 | +9.8 to +14.1 (n=52) | -43.8 to -13.9 (n=52) | – (n=52) |
| voice-es | gemini-list | 48 | 13.0% | 87.9% | – | 1 | names 29/33, Hyper 0/0 | +0.3 to +4.3 (n=48) | +18.8 to +55.6 (n=48) | – (n=48) |
| voice-es | openai-upload | 52 | 10.8% | 57.6% | – | 2 | names 19/33, Hyper 0/0 | -2.1 to +1.5 (tie) (n=52) | -16.7 to +24.2 (tie) (n=52) | – (n=52) |
| voice-es | soniox-list | 52 | 11.7% | 84.8% | – | 2 | names 28/33, Hyper 0/0 | -1.6 to +2.8 (tie) (n=52) | +17.1 to +51.6 (n=52) | – (n=52) |
| voice-es | soniox-nolist | 52 | 12.4% | 57.6% | – | 3 | names 19/33, Hyper 0/0 | -0.8 to +3.5 (tie) (n=52) | -12.0 to +22.6 (tie) (n=52) | – (n=52) |
| voice-es | speechmatics-enhanced-list | 52 | 13.7% | 97.0% | – | 2 | names 32/33, Hyper 0/0 | +0.7 to +4.7 (n=52) | +32.1 to +60.9 (n=52) | – (n=52) |
| voice-en | speechmatics | 41 | 11.3% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | baseline | baseline | baseline |
| voice-en | assemblyai | 41 | 8.0% | 85.2% | 0.0% | 0 | names 23/27, Hyper 0/1 | -5.9 to -1.1 (n=41) | +23.8 to +70.0 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-list | 41 | 20.9% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | +6.4 to +13.3 (n=41) | -18.2 to +16.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-nolist | 41 | 21.1% | 25.9% | 0.0% | 0 | names 7/27, Hyper 0/1 | +6.4 to +13.4 (n=41) | -27.1 to +0.0 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | gemini-list | 41 | 9.8% | 77.8% | 0.0% | 1 | names 21/27, Hyper 0/1 | -5.1 to +1.6 (tie) (n=41) | +16.3 to +60.9 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | openai-upload | 41 | 5.6% | 70.4% | 0.0% | 1 | names 19/27, Hyper 0/1 | -9.5 to -2.7 (n=41) | +5.6 to +57.1 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-list | 41 | 10.0% | 81.5% | 0.0% | 2 | names 22/27, Hyper 0/1 | -5.3 to +2.2 (tie) (n=41) | +18.2 to +68.2 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-nolist | 41 | 10.8% | 48.1% | 0.0% | 1 | names 13/27, Hyper 0/1 | -4.6 to +3.0 (tie) (n=41) | +0.0 to +26.1 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | speechmatics-enhanced-list | 41 | 11.5% | 92.6% | 100.0% | 1 | names 25/27, Hyper 1/1 | -2.7 to +2.8 (tie) (n=41) | +31.7 to +78.6 (n=41) | +100.0 to +100.0 (n=41) |
| p0 | speechmatics | 50 | 12.3% | 50.0% | – | 0 | names 15/30, Hyper 0/0 | baseline | baseline | baseline |
| p0 | assemblyai | 50 | 9.0% | 93.3% | – | 0 | names 28/30, Hyper 0/0 | -5.9 to -0.9 (n=50) | +25.9 to +64.0 (n=50) | – (n=50) |
| p0 | deepgram-list | 50 | 22.6% | 46.7% | – | 0 | names 14/30, Hyper 0/0 | +6.5 to +14.5 (n=50) | -23.1 to +16.2 (tie) (n=50) | – (n=50) |
| p0 | deepgram-nolist | 50 | 23.1% | 20.0% | – | 0 | names 6/30, Hyper 0/0 | +6.9 to +15.1 (n=50) | -44.8 to -14.8 (n=50) | – (n=50) |
| p0 | gemini-list | 50 | 11.8% | 80.0% | – | 1 | names 24/30, Hyper 0/0 | -2.8 to +1.7 (tie) (n=50) | +12.1 to +52.0 (n=50) | – (n=50) |
| p0 | openai-upload | 50 | 7.2% | 60.0% | – | 1 | names 18/30, Hyper 0/0 | -7.8 to -2.7 (n=50) | -9.4 to +28.6 (tie) (n=50) | – (n=50) |
| p0 | soniox-list | 50 | 10.8% | 76.7% | – | 1 | names 23/30, Hyper 0/0 | -4.1 to +1.2 (tie) (n=50) | +10.7 to +45.8 (n=50) | – (n=50) |
| p0 | soniox-nolist | 50 | 11.7% | 53.3% | – | 1 | names 16/30, Hyper 0/0 | -3.2 to +2.1 (tie) (n=50) | -8.7 to +16.0 (tie) (n=50) | – (n=50) |
| p0 | speechmatics-enhanced-list | 50 | 10.8% | 100.0% | – | 0 | names 30/30, Hyper 0/0 | -3.7 to +0.5 (tie) (n=50) | +33.3 to +71.4 (n=50) | – (n=50) |
| gt | speechmatics | 43 | 10.5% | 43.3% | 0.0% | 2 | names 13/30, Hyper 0/1 | baseline | baseline | baseline |
| gt | assemblyai | 43 | 10.8% | 90.0% | 0.0% | 1 | names 27/30, Hyper 0/1 | -2.1 to +3.1 (tie) (n=43) | +30.0 to +65.0 (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | deepgram-list | 43 | 21.8% | 40.0% | 0.0% | 1 | names 12/30, Hyper 0/1 | +9.4 to +13.4 (n=43) | -16.0 to +9.1 (tie) (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | deepgram-nolist | 43 | 21.8% | 30.0% | 0.0% | 1 | names 9/30, Hyper 0/1 | +9.6 to +13.3 (n=43) | -25.0 to -3.7 (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | gemini-list | 39 | 11.9% | 86.7% | 0.0% | 1 | names 26/30, Hyper 0/1 | -0.7 to +4.2 (tie) (n=39) | +25.0 to +64.3 (n=39) | +0.0 to +0.0 (tie) (n=39) |
| gt | openai-upload | 43 | 10.1% | 66.7% | 0.0% | 2 | names 20/30, Hyper 0/1 | -2.6 to +1.5 (tie) (n=43) | -4.0 to +46.2 (tie) (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | soniox-list | 43 | 11.3% | 90.0% | 0.0% | 3 | names 27/30, Hyper 0/1 | -1.7 to +3.2 (tie) (n=43) | +26.3 to +70.0 (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | soniox-nolist | 43 | 11.9% | 53.3% | 0.0% | 3 | names 16/30, Hyper 0/1 | -1.1 to +3.8 (tie) (n=43) | -10.0 to +30.4 (tie) (n=43) | +0.0 to +0.0 (tie) (n=43) |
| gt | speechmatics-enhanced-list | 43 | 14.1% | 90.0% | 100.0% | 3 | names 27/30, Hyper 1/1 | +1.4 to +5.8 (n=43) | +30.3 to +65.5 (n=43) | +100.0 to +100.0 (n=43) |
| es30 | speechmatics | 30 | 8.5% | 63.3% | 30.0% | 0 | names 31/49, Hyper 3/10 | baseline | baseline | baseline |
| es30 | assemblyai | 26 | 3.9% | 100.0% | 100.0% | 0 | names 43/43, Hyper 7/7 | -10.5 to +0.0 (tie) (n=26) | +18.4 to +54.1 (n=26) | +33.3 to +100.0 (n=26) |
| es30 | soniox-list | 30 | 4.5% | 85.7% | 40.0% | 0 | names 42/49, Hyper 4/10 | -9.7 to -0.3 (n=30) | +11.5 to +35.3 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| es30 | speechmatics-enhanced-list | 30 | 4.0% | 79.6% | 40.0% | 0 | names 39/49, Hyper 4/10 | -10.1 to -1.0 (n=30) | +4.3 to +30.2 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| gen | speechmatics | 20 | 18.0% | 64.7% | 85.7% | 0 | names 22/34, Hyper 12/14 | baseline | baseline | baseline |
| gen | assemblyai | 20 | 2.7% | 97.1% | 92.9% | 0 | names 33/34, Hyper 13/14 | -24.4 to -7.4 (n=20) | +16.7 to +47.4 (n=20) | +0.0 to +23.1 (tie) (n=20) |
| gen | deepgram-list | 20 | 13.1% | 73.5% | 64.3% | 0 | names 25/34, Hyper 9/14 | -15.3 to +3.9 (tie) (n=20) | -5.9 to +23.7 (tie) (n=20) | -50.0 to +8.3 (tie) (n=20) |
| gen | deepgram-nolist | 20 | 20.8% | 47.1% | 35.7% | 0 | names 16/34, Hyper 5/14 | -7.0 to +11.4 (tie) (n=20) | -33.3 to -2.9 (n=20) | -76.9 to -23.5 (n=20) |
| gen | gemini-list | 20 | 4.9% | 85.3% | 78.6% | 1 | names 29/34, Hyper 11/14 | -22.7 to -5.0 (n=20) | +5.6 to +36.4 (n=20) | -33.3 to +16.7 (tie) (n=20) |
| gen | openai-upload | 20 | 12.0% | 61.8% | 42.9% | 0 | names 21/34, Hyper 6/14 | -17.3 to +4.4 (tie) (n=20) | -21.2 to +16.1 (tie) (n=20) | -69.2 to -16.7 (n=20) |
| gen | soniox-list | 20 | 7.1% | 94.1% | 100.0% | 2 | names 32/34, Hyper 14/14 | -21.1 to -2.2 (n=20) | +14.3 to +45.2 (n=20) | +0.0 to +35.7 (tie) (n=20) |
| gen | soniox-nolist | 20 | 16.4% | 67.6% | 50.0% | 1 | names 23/34, Hyper 7/14 | -14.3 to +10.3 (tie) (n=20) | -18.2 to +22.2 (tie) (n=20) | -61.5 to -12.5 (n=20) |
| gen | speechmatics-enhanced-list | 20 | 10.4% | 79.4% | 92.9% | 5 | names 27/34, Hyper 13/14 | -18.5 to +2.1 (tie) (n=20) | -6.2 to +34.3 (tie) (n=20) | +0.0 to +23.1 (tie) (n=20) |
| long | speechmatics | 8 (small) | 1.8% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | baseline | baseline | baseline |
| long | assemblyai | 8 (small) | 1.7% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.1 to +0.7 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | deepgram-list | 8 (small) | 4.4% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | +1.5 to +3.6 (n=8) | -14.3 to +16.7 (tie) (n=8) | – (n=8) |
| long | deepgram-nolist | 8 (small) | 4.6% | 82.4% | – | 0 | names 14/17, Hyper 0/0 | +1.6 to +4.0 (n=8) | -28.6 to +16.7 (tie) (n=8) | – (n=8) |
| long | gemini-list | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | openai-upload | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-list | 8 (small) | 2.2% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -0.7 to +1.2 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-nolist | 8 (small) | 2.4% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | -0.6 to +1.6 (tie) (n=8) | -15.0 to +25.0 (tie) (n=8) | – (n=8) |
| long | speechmatics-enhanced-list | 8 (small) | 1.8% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | +0.0 to +0.0 (tie) (n=8) | +0.0 to +16.7 (tie) (n=8) | – (n=8) |
| all | speechmatics | 157 | 11.0% | 59.1% | 60.0% | 3 | names 97/164, Hyper 15/25 | baseline | baseline | baseline |
| all | assemblyai | 153 | 9.0% | 96.2% | 90.9% | 3 | names 152/158, Hyper 20/22 | -3.5 to -0.4 (n=153) | +28.7 to +45.1 (n=153) | +9.5 to +47.6 (n=153) |
| all | deepgram-list | 127 | 19.7% | 59.1% | 60.0% | 2 | names 68/115, Hyper 9/15 | +6.8 to +10.1 (n=127) | -6.3 to +9.8 (tie) (n=127) | -50.0 to +8.3 (tie) (n=127) |
| all | deepgram-nolist | 127 | 20.2% | 40.0% | 33.3% | 1 | names 46/115, Hyper 5/15 | +7.3 to +10.6 (n=127) | -25.2 to -9.5 (n=127) | -73.7 to -20.0 (n=127) |
| all | gemini-list | 120 | 10.6% | 86.5% | 73.3% | 3 | names 96/111, Hyper 11/15 | -1.5 to +1.5 (tie) (n=120) | +18.9 to +37.4 (n=120) | -31.2 to +16.7 (tie) (n=120) |
| all | openai-upload | 127 | 8.9% | 67.8% | 40.0% | 4 | names 78/115, Hyper 6/15 | -3.8 to -1.1 (n=127) | +0.0 to +20.7 (tie) (n=127) | -66.7 to -15.0 (n=127) |
| all | soniox-list | 157 | 9.8% | 87.2% | 72.0% | 6 | names 143/164, Hyper 18/25 | -2.7 to +0.1 (tie) (n=157) | +20.7 to +35.6 (n=157) | +0.0 to +25.9 (tie) (n=157) |
| all | soniox-nolist | 127 | 11.3% | 63.5% | 46.7% | 5 | names 73/115, Hyper 7/15 | -1.5 to +1.5 (tie) (n=127) | -3.3 to +14.8 (tie) (n=127) | -60.0 to -9.1 (n=127) |
| all | speechmatics-enhanced-list | 157 | 11.7% | 87.2% | 72.0% | 8 | names 143/164, Hyper 18/25 | -0.6 to +1.9 (tie) (n=157) | +19.9 to +36.5 (n=157) | +0.0 to +26.3 (tie) (n=157) |

### Speech, the same with the Wispr-style gold counted in gt (for comparison only)

| Group | Run | n | WER | Names right | Hyper kept | Wrong names | Counts | WER: vs speechmatics, 95% interval | Names right: vs speechmatics, 95% interval | Hyper kept: vs speechmatics, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | speechmatics | 99 | 12.2% | 45.3% | 0.0% | 3 | names 29/64, Hyper 0/1 | baseline | baseline | baseline |
| voice | assemblyai | 99 | 10.9% | 92.2% | 0.0% | 3 | names 59/64, Hyper 0/1 | -3.0 to +0.6 (tie) (n=99) | +35.1 to +60.0 (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | deepgram-list | 99 | 21.8% | 43.8% | 0.0% | 2 | names 28/64, Hyper 0/1 | +7.9 to +11.5 (n=99) | -12.7 to +9.4 (tie) (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | deepgram-nolist | 99 | 22.0% | 25.0% | 0.0% | 1 | names 16/64, Hyper 0/1 | +8.1 to +11.7 (n=99) | -29.8 to -11.1 (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | gemini-list | 92 | 12.2% | 83.3% | 0.0% | 2 | names 50/60, Hyper 0/1 | -0.9 to +2.5 (tie) (n=92) | +23.3 to +50.9 (n=92) | +0.0 to +0.0 (tie) (n=92) |
| voice | openai-upload | 99 | 9.7% | 62.5% | 0.0% | 4 | names 40/64, Hyper 0/1 | -4.1 to -1.0 (n=99) | +1.7 to +31.6 (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | soniox-list | 99 | 11.6% | 81.2% | 0.0% | 4 | names 52/64, Hyper 0/1 | -2.3 to +1.0 (tie) (n=99) | +23.2 to +50.0 (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | soniox-nolist | 99 | 12.2% | 53.1% | 0.0% | 4 | names 34/64, Hyper 0/1 | -1.7 to +1.7 (tie) (n=99) | -3.0 to +19.1 (tie) (n=99) | +0.0 to +0.0 (tie) (n=99) |
| voice | speechmatics-enhanced-list | 99 | 14.1% | 95.3% | 100.0% | 3 | names 61/64, Hyper 1/1 | +0.5 to +3.3 (n=99) | +38.6 to +63.2 (n=99) | +100.0 to +100.0 (n=99) |
| voice-es | speechmatics | 58 | 12.5% | 48.6% | – | 3 | names 18/37, Hyper 0/0 | baseline | baseline | baseline |
| voice-es | assemblyai | 58 | 11.9% | 97.3% | – | 3 | names 36/37, Hyper 0/0 | -2.6 to +1.7 (tie) (n=58) | +35.9 to +63.3 (n=58) | – (n=58) |
| voice-es | deepgram-list | 58 | 22.1% | 45.9% | – | 2 | names 17/37, Hyper 0/0 | +7.6 to +12.0 (n=58) | -17.9 to +12.5 (tie) (n=58) | – (n=58) |
| voice-es | deepgram-nolist | 58 | 22.4% | 24.3% | – | 1 | names 9/37, Hyper 0/0 | +8.0 to +12.1 (n=58) | -39.3 to -11.8 (n=58) | – (n=58) |
| voice-es | gemini-list | 51 | 13.3% | 87.9% | – | 1 | names 29/33, Hyper 0/0 | -0.1 to +3.7 (tie) (n=51) | +18.8 to +55.2 (n=51) | – (n=51) |
| voice-es | openai-upload | 58 | 11.2% | 56.8% | – | 3 | names 21/37, Hyper 0/0 | -2.9 to +0.4 (tie) (n=58) | -12.5 to +24.5 (tie) (n=58) | – (n=58) |
| voice-es | soniox-list | 58 | 12.1% | 81.1% | – | 2 | names 30/37, Hyper 0/0 | -2.2 to +1.5 (tie) (n=58) | +17.2 to +48.5 (n=58) | – (n=58) |
| voice-es | soniox-nolist | 58 | 12.7% | 56.8% | – | 3 | names 21/37, Hyper 0/0 | -1.6 to +2.2 (tie) (n=58) | -8.3 to +23.9 (tie) (n=58) | – (n=58) |
| voice-es | speechmatics-enhanced-list | 58 | 15.0% | 97.3% | – | 2 | names 36/37, Hyper 0/0 | +0.9 to +4.1 (n=58) | +35.7 to +63.6 (n=58) | – (n=58) |
| voice-en | speechmatics | 41 | 11.3% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | baseline | baseline | baseline |
| voice-en | assemblyai | 41 | 8.0% | 85.2% | 0.0% | 0 | names 23/27, Hyper 0/1 | -5.9 to -1.1 (n=41) | +23.8 to +70.0 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-list | 41 | 20.9% | 40.7% | 0.0% | 0 | names 11/27, Hyper 0/1 | +6.4 to +13.3 (n=41) | -18.2 to +16.7 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | deepgram-nolist | 41 | 21.1% | 25.9% | 0.0% | 0 | names 7/27, Hyper 0/1 | +6.4 to +13.4 (n=41) | -27.1 to +0.0 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | gemini-list | 41 | 9.8% | 77.8% | 0.0% | 1 | names 21/27, Hyper 0/1 | -5.1 to +1.6 (tie) (n=41) | +16.3 to +60.9 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | openai-upload | 41 | 5.6% | 70.4% | 0.0% | 1 | names 19/27, Hyper 0/1 | -9.5 to -2.7 (n=41) | +5.6 to +57.1 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-list | 41 | 10.0% | 81.5% | 0.0% | 2 | names 22/27, Hyper 0/1 | -5.3 to +2.2 (tie) (n=41) | +18.2 to +68.2 (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | soniox-nolist | 41 | 10.8% | 48.1% | 0.0% | 1 | names 13/27, Hyper 0/1 | -4.6 to +3.0 (tie) (n=41) | +0.0 to +26.1 (tie) (n=41) | +0.0 to +0.0 (tie) (n=41) |
| voice-en | speechmatics-enhanced-list | 41 | 11.5% | 92.6% | 100.0% | 1 | names 25/27, Hyper 1/1 | -2.7 to +2.8 (tie) (n=41) | +31.7 to +78.6 (n=41) | +100.0 to +100.0 (n=41) |
| p0 | speechmatics | 50 | 12.3% | 50.0% | – | 0 | names 15/30, Hyper 0/0 | baseline | baseline | baseline |
| p0 | assemblyai | 50 | 9.0% | 93.3% | – | 0 | names 28/30, Hyper 0/0 | -5.9 to -0.9 (n=50) | +25.9 to +64.0 (n=50) | – (n=50) |
| p0 | deepgram-list | 50 | 22.6% | 46.7% | – | 0 | names 14/30, Hyper 0/0 | +6.5 to +14.5 (n=50) | -23.1 to +16.2 (tie) (n=50) | – (n=50) |
| p0 | deepgram-nolist | 50 | 23.1% | 20.0% | – | 0 | names 6/30, Hyper 0/0 | +6.9 to +15.1 (n=50) | -44.8 to -14.8 (n=50) | – (n=50) |
| p0 | gemini-list | 50 | 11.8% | 80.0% | – | 1 | names 24/30, Hyper 0/0 | -2.8 to +1.7 (tie) (n=50) | +12.1 to +52.0 (n=50) | – (n=50) |
| p0 | openai-upload | 50 | 7.2% | 60.0% | – | 1 | names 18/30, Hyper 0/0 | -7.8 to -2.7 (n=50) | -9.4 to +28.6 (tie) (n=50) | – (n=50) |
| p0 | soniox-list | 50 | 10.8% | 76.7% | – | 1 | names 23/30, Hyper 0/0 | -4.1 to +1.2 (tie) (n=50) | +10.7 to +45.8 (n=50) | – (n=50) |
| p0 | soniox-nolist | 50 | 11.7% | 53.3% | – | 1 | names 16/30, Hyper 0/0 | -3.2 to +2.1 (tie) (n=50) | -8.7 to +16.0 (tie) (n=50) | – (n=50) |
| p0 | speechmatics-enhanced-list | 50 | 10.8% | 100.0% | – | 0 | names 30/30, Hyper 0/0 | -3.7 to +0.5 (tie) (n=50) | +33.3 to +71.4 (n=50) | – (n=50) |
| gt | speechmatics | 49 | 12.1% | 41.2% | 0.0% | 3 | names 14/34, Hyper 0/1 | baseline | baseline | baseline |
| gt | assemblyai | 49 | 11.6% | 91.2% | 0.0% | 3 | names 31/34, Hyper 0/1 | -2.6 to +1.8 (tie) (n=49) | +34.4 to +67.6 (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | deepgram-list | 49 | 21.5% | 41.2% | 0.0% | 2 | names 14/34, Hyper 0/1 | +7.6 to +11.5 (n=49) | -12.5 to +13.0 (tie) (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | deepgram-nolist | 49 | 21.6% | 29.4% | 0.0% | 1 | names 10/34, Hyper 0/1 | +7.8 to +11.5 (n=49) | -22.2 to -3.1 (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | gemini-list | 42 | 12.4% | 86.7% | 0.0% | 1 | names 26/30, Hyper 0/1 | -0.9 to +3.6 (tie) (n=42) | +25.0 to +63.6 (n=42) | +0.0 to +0.0 (tie) (n=42) |
| gt | openai-upload | 49 | 10.6% | 64.7% | 0.0% | 3 | names 22/34, Hyper 0/1 | -3.4 to +0.4 (tie) (n=49) | +0.0 to +44.0 (tie) (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | soniox-list | 49 | 11.8% | 85.3% | 0.0% | 3 | names 29/34, Hyper 0/1 | -2.3 to +1.8 (tie) (n=49) | +25.0 to +64.9 (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | soniox-nolist | 49 | 12.3% | 52.9% | 0.0% | 3 | names 18/34, Hyper 0/1 | -1.9 to +2.4 (tie) (n=49) | -6.1 to +30.3 (tie) (n=49) | +0.0 to +0.0 (tie) (n=49) |
| gt | speechmatics-enhanced-list | 49 | 15.3% | 91.2% | 100.0% | 3 | names 31/34, Hyper 1/1 | +1.5 to +4.9 (n=49) | +34.6 to +67.9 (n=49) | +100.0 to +100.0 (n=49) |
| es30 | speechmatics | 30 | 8.5% | 63.3% | 30.0% | 0 | names 31/49, Hyper 3/10 | baseline | baseline | baseline |
| es30 | assemblyai | 26 | 3.9% | 100.0% | 100.0% | 0 | names 43/43, Hyper 7/7 | -10.5 to +0.0 (tie) (n=26) | +18.4 to +54.1 (n=26) | +33.3 to +100.0 (n=26) |
| es30 | soniox-list | 30 | 4.5% | 85.7% | 40.0% | 0 | names 42/49, Hyper 4/10 | -9.7 to -0.3 (n=30) | +11.5 to +35.3 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| es30 | speechmatics-enhanced-list | 30 | 4.0% | 79.6% | 40.0% | 0 | names 39/49, Hyper 4/10 | -10.1 to -1.0 (n=30) | +4.3 to +30.2 (n=30) | +0.0 to +33.3 (tie) (n=30) |
| gen | speechmatics | 20 | 18.0% | 64.7% | 85.7% | 0 | names 22/34, Hyper 12/14 | baseline | baseline | baseline |
| gen | assemblyai | 20 | 2.7% | 97.1% | 92.9% | 0 | names 33/34, Hyper 13/14 | -24.4 to -7.4 (n=20) | +16.7 to +47.4 (n=20) | +0.0 to +23.1 (tie) (n=20) |
| gen | deepgram-list | 20 | 13.1% | 73.5% | 64.3% | 0 | names 25/34, Hyper 9/14 | -15.3 to +3.9 (tie) (n=20) | -5.9 to +23.7 (tie) (n=20) | -50.0 to +8.3 (tie) (n=20) |
| gen | deepgram-nolist | 20 | 20.8% | 47.1% | 35.7% | 0 | names 16/34, Hyper 5/14 | -7.0 to +11.4 (tie) (n=20) | -33.3 to -2.9 (n=20) | -76.9 to -23.5 (n=20) |
| gen | gemini-list | 20 | 4.9% | 85.3% | 78.6% | 1 | names 29/34, Hyper 11/14 | -22.7 to -5.0 (n=20) | +5.6 to +36.4 (n=20) | -33.3 to +16.7 (tie) (n=20) |
| gen | openai-upload | 20 | 12.0% | 61.8% | 42.9% | 0 | names 21/34, Hyper 6/14 | -17.3 to +4.4 (tie) (n=20) | -21.2 to +16.1 (tie) (n=20) | -69.2 to -16.7 (n=20) |
| gen | soniox-list | 20 | 7.1% | 94.1% | 100.0% | 2 | names 32/34, Hyper 14/14 | -21.1 to -2.2 (n=20) | +14.3 to +45.2 (n=20) | +0.0 to +35.7 (tie) (n=20) |
| gen | soniox-nolist | 20 | 16.4% | 67.6% | 50.0% | 1 | names 23/34, Hyper 7/14 | -14.3 to +10.3 (tie) (n=20) | -18.2 to +22.2 (tie) (n=20) | -61.5 to -12.5 (n=20) |
| gen | speechmatics-enhanced-list | 20 | 10.4% | 79.4% | 92.9% | 5 | names 27/34, Hyper 13/14 | -18.5 to +2.1 (tie) (n=20) | -6.2 to +34.3 (tie) (n=20) | +0.0 to +23.1 (tie) (n=20) |
| long | speechmatics | 8 (small) | 1.8% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | baseline | baseline | baseline |
| long | assemblyai | 8 (small) | 1.7% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.1 to +0.7 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | deepgram-list | 8 (small) | 4.4% | 88.2% | – | 0 | names 15/17, Hyper 0/0 | +1.5 to +3.6 (n=8) | -14.3 to +16.7 (tie) (n=8) | – (n=8) |
| long | deepgram-nolist | 8 (small) | 4.6% | 82.4% | – | 0 | names 14/17, Hyper 0/0 | +1.6 to +4.0 (n=8) | -28.6 to +16.7 (tie) (n=8) | – (n=8) |
| long | gemini-list | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | openai-upload | 8 (small) | 1.1% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -1.5 to -0.2 (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-list | 8 (small) | 2.2% | 100.0% | – | 0 | names 17/17, Hyper 0/0 | -0.7 to +1.2 (tie) (n=8) | +0.0 to +26.7 (tie) (n=8) | – (n=8) |
| long | soniox-nolist | 8 (small) | 2.4% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | -0.6 to +1.6 (tie) (n=8) | -15.0 to +25.0 (tie) (n=8) | – (n=8) |
| long | speechmatics-enhanced-list | 8 (small) | 1.8% | 94.1% | – | 0 | names 16/17, Hyper 0/0 | +0.0 to +0.0 (tie) (n=8) | +0.0 to +16.7 (tie) (n=8) | – (n=8) |
| all | speechmatics | 157 | 11.0% | 59.1% | 60.0% | 3 | names 97/164, Hyper 15/25 | baseline | baseline | baseline |
| all | assemblyai | 153 | 9.0% | 96.2% | 90.9% | 3 | names 152/158, Hyper 20/22 | -3.5 to -0.4 (n=153) | +28.7 to +45.1 (n=153) | +9.5 to +47.6 (n=153) |
| all | deepgram-list | 127 | 19.7% | 59.1% | 60.0% | 2 | names 68/115, Hyper 9/15 | +6.8 to +10.1 (n=127) | -6.3 to +9.8 (tie) (n=127) | -50.0 to +8.3 (tie) (n=127) |
| all | deepgram-nolist | 127 | 20.2% | 40.0% | 33.3% | 1 | names 46/115, Hyper 5/15 | +7.3 to +10.6 (n=127) | -25.2 to -9.5 (n=127) | -73.7 to -20.0 (n=127) |
| all | gemini-list | 120 | 10.6% | 86.5% | 73.3% | 3 | names 96/111, Hyper 11/15 | -1.5 to +1.5 (tie) (n=120) | +18.9 to +37.4 (n=120) | -31.2 to +16.7 (tie) (n=120) |
| all | openai-upload | 127 | 8.9% | 67.8% | 40.0% | 4 | names 78/115, Hyper 6/15 | -3.8 to -1.1 (n=127) | +0.0 to +20.7 (tie) (n=127) | -66.7 to -15.0 (n=127) |
| all | soniox-list | 157 | 9.8% | 87.2% | 72.0% | 6 | names 143/164, Hyper 18/25 | -2.7 to +0.1 (tie) (n=157) | +20.7 to +35.6 (n=157) | +0.0 to +25.9 (tie) (n=157) |
| all | soniox-nolist | 127 | 11.3% | 63.5% | 46.7% | 5 | names 73/115, Hyper 7/15 | -1.5 to +1.5 (tie) (n=127) | -3.3 to +14.8 (tie) (n=127) | -60.0 to -9.1 (n=127) |
| all | speechmatics-enhanced-list | 157 | 11.7% | 87.2% | 72.0% | 8 | names 143/164, Hyper 18/25 | -0.6 to +1.9 (tie) (n=157) | +19.9 to +36.5 (n=157) | +0.0 to +26.3 (tie) (n=157) |

### Judge (Claude Opus 5.5), baseline sm-none

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs sm-none, 95% interval | Faithful: vs sm-none, 95% interval | Sentences: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 99 | 2.74 | 3.35 | 3.53 | 4.81 | 22/99 scored 4 or 5 | baseline | baseline | baseline |
| voice | aa-gemini-fl | 79 | 3.66 | 3.81 | 4.27 | 4.95 | 48/79 scored 4 or 5 | +0.6 to +1.1 (n=79) | +0.2 to +0.7 (n=79) | +0.3 to +0.8 (n=79) |
| voice | aa-haiku | 99 | 3.52 | 3.73 | 4.12 | 4.74 | 53/99 scored 4 or 5 | +0.5 to +1.0 (n=99) | +0.1 to +0.6 (n=99) | +0.4 to +0.8 (n=99) |
| voice | aa-luna | 99 | 3.56 | 3.87 | 4.03 | 4.81 | 54/99 scored 4 or 5 | +0.6 to +1.1 (n=99) | +0.3 to +0.7 (n=99) | +0.3 to +0.7 (n=99) |
| voice | aa-none | 99 | 3.42 | 3.84 | 3.85 | 4.80 | 46/99 scored 4 or 5 | +0.5 to +0.9 (n=99) | +0.3 to +0.7 (n=99) | +0.1 to +0.6 (n=99) |
| voice | aa-opus-ref | 99 | 3.79 | 3.90 | 4.36 | 4.84 | 64/99 scored 4 or 5 | +0.8 to +1.3 (n=99) | +0.3 to +0.8 (n=99) | +0.6 to +1.1 (n=99) |
| voice | sm-120b | 57 | 3.25 | 3.51 | 4.19 | 5.00 | 25/57 scored 4 or 5 | +0.1 to +0.5 (n=57) | -0.1 to +0.2 (tie) (n=57) | +0.1 to +0.6 (n=57) |
| voice | sm-gemini-fl | 79 | 3.30 | 3.52 | 4.18 | 4.86 | 37/79 scored 4 or 5 | +0.3 to +0.7 (n=79) | +0.0 to +0.3 (n=79) | +0.2 to +0.6 (n=79) |
| voice | sm-haiku | 99 | 3.11 | 3.37 | 4.10 | 4.79 | 40/99 scored 4 or 5 | +0.2 to +0.5 (n=99) | -0.1 to +0.2 (tie) (n=99) | +0.4 to +0.8 (n=99) |
| voice | sm-luna | 99 | 3.16 | 3.51 | 4.11 | 4.81 | 39/99 scored 4 or 5 | +0.3 to +0.6 (n=99) | +0.1 to +0.3 (n=99) | +0.4 to +0.8 (n=99) |
| voice | sm-opus-ref | 99 | 3.55 | 3.68 | 4.34 | 4.86 | 56/99 scored 4 or 5 | +0.6 to +1.0 (n=99) | +0.2 to +0.5 (n=99) | +0.6 to +1.0 (n=99) |
| voice | sm-qwen | 57 | 3.40 | 3.53 | 4.44 | 5.00 | 26/57 scored 4 or 5 | +0.3 to +0.7 (n=57) | -0.0 to +0.2 (tie) (n=57) | +0.4 to +0.9 (n=57) |
| voice | sx-gemini-fl | 79 | 3.44 | 3.86 | 4.35 | 4.91 | 39/79 scored 4 or 5 | +0.3 to +0.9 (n=79) | +0.2 to +0.8 (n=79) | +0.3 to +0.9 (n=79) |
| voice | sx-haiku | 99 | 3.44 | 3.70 | 4.26 | 4.77 | 52/99 scored 4 or 5 | +0.4 to +1.0 (n=99) | +0.1 to +0.6 (n=99) | +0.5 to +1.0 (n=99) |
| voice | sx-luna | 99 | 3.22 | 3.80 | 4.09 | 4.84 | 42/99 scored 4 or 5 | +0.2 to +0.8 (n=99) | +0.2 to +0.7 (n=99) | +0.3 to +0.8 (n=99) |
| voice | sx-none | 99 | 2.89 | 3.74 | 4.03 | 4.81 | 25/99 scored 4 or 5 | -0.1 to +0.4 (tie) (n=99) | +0.1 to +0.6 (n=99) | +0.3 to +0.8 (n=99) |
| voice | sx-opus-ref | 99 | 3.68 | 3.88 | 4.37 | 4.85 | 59/99 scored 4 or 5 | +0.7 to +1.2 (n=99) | +0.3 to +0.8 (n=99) | +0.6 to +1.1 (n=99) |
| voice-es | sm-none | 58 | 2.66 | 3.36 | 3.29 | 4.67 | 11/58 scored 4 or 5 | baseline | baseline | baseline |
| voice-es | aa-gemini-fl | 38 | 3.53 | 3.74 | 4.03 | 4.97 | 22/38 scored 4 or 5 | +0.4 to +1.1 (n=38) | +0.0 to +0.7 (n=38) | +0.1 to +0.7 (n=38) |
| voice-es | aa-haiku | 58 | 3.36 | 3.62 | 3.88 | 4.59 | 28/58 scored 4 or 5 | +0.4 to +1.0 (n=58) | -0.1 to +0.6 (tie) (n=58) | +0.2 to +0.9 (n=58) |
| voice-es | aa-luna | 58 | 3.40 | 3.74 | 3.76 | 4.67 | 28/58 scored 4 or 5 | +0.5 to +1.0 (n=58) | +0.1 to +0.6 (n=58) | +0.2 to +0.7 (n=58) |
| voice-es | aa-none | 58 | 3.26 | 3.67 | 3.60 | 4.66 | 23/58 scored 4 or 5 | +0.3 to +0.9 (n=58) | +0.1 to +0.6 (n=58) | +0.0 to +0.6 (n=58) |
| voice-es | aa-opus-ref | 58 | 3.64 | 3.78 | 4.16 | 4.74 | 33/58 scored 4 or 5 | +0.7 to +1.3 (n=58) | +0.2 to +0.7 (n=58) | +0.6 to +1.1 (n=58) |
| voice-es | sm-120b | 16 | 3.50 | 3.94 | 4.00 | 5.00 | 8/16 scored 4 or 5 | -0.1 to +0.9 (tie) (n=16) | -0.1 to +0.6 (tie) (n=16) | -0.2 to +0.8 (tie) (n=16) |
| voice-es | sm-gemini-fl | 38 | 3.34 | 3.66 | 3.92 | 4.84 | 17/38 scored 4 or 5 | +0.3 to +0.8 (n=38) | +0.1 to +0.5 (n=38) | +0.1 to +0.5 (n=38) |
| voice-es | sm-haiku | 58 | 3.03 | 3.36 | 3.93 | 4.67 | 22/58 scored 4 or 5 | +0.2 to +0.6 (n=58) | -0.2 to +0.2 (tie) (n=58) | +0.4 to +0.9 (n=58) |
| voice-es | sm-luna | 58 | 3.16 | 3.57 | 3.95 | 4.67 | 23/58 scored 4 or 5 | +0.3 to +0.7 (n=58) | +0.1 to +0.4 (n=58) | +0.4 to +0.9 (n=58) |
| voice-es | sm-opus-ref | 58 | 3.55 | 3.74 | 4.17 | 4.78 | 32/58 scored 4 or 5 | +0.7 to +1.2 (n=58) | +0.2 to +0.6 (n=58) | +0.6 to +1.1 (n=58) |
| voice-es | sm-qwen | 16 | 3.75 | 3.88 | 4.38 | 5.00 | 9/16 scored 4 or 5 | +0.2 to +1.1 (n=16) | -0.1 to +0.5 (tie) (n=16) | +0.3 to +1.1 (n=16) |
| voice-es | sx-gemini-fl | 38 | 3.61 | 3.95 | 4.32 | 4.89 | 20/38 scored 4 or 5 | +0.4 to +1.3 (n=38) | +0.2 to +1.0 (n=38) | +0.3 to +1.1 (n=38) |
| voice-es | sx-haiku | 58 | 3.36 | 3.72 | 4.12 | 4.64 | 28/58 scored 4 or 5 | +0.3 to +1.1 (n=58) | +0.0 to +0.7 (tie) (n=58) | +0.5 to +1.2 (n=58) |
| voice-es | sx-luna | 58 | 3.17 | 3.83 | 4.00 | 4.72 | 24/58 scored 4 or 5 | +0.1 to +0.9 (n=58) | +0.1 to +0.8 (n=58) | +0.4 to +1.0 (n=58) |
| voice-es | sx-none | 58 | 2.90 | 3.74 | 3.93 | 4.67 | 14/58 scored 4 or 5 | -0.1 to +0.6 (tie) (n=58) | +0.1 to +0.7 (n=58) | +0.3 to +0.9 (n=58) |
| voice-es | sx-opus-ref | 58 | 3.66 | 3.91 | 4.24 | 4.78 | 34/58 scored 4 or 5 | +0.6 to +1.4 (n=58) | +0.2 to +0.9 (n=58) | +0.6 to +1.3 (n=58) |
| gt | sm-none | 49 | 2.41 | 3.20 | 3.16 | 4.61 | 5/49 scored 4 or 5 | baseline | baseline | baseline |
| gt | aa-gemini-fl | 29 | 3.48 | 3.72 | 3.90 | 4.86 | 16/29 scored 4 or 5 | +0.7 to +1.4 (n=29) | +0.2 to +1.1 (n=29) | -0.1 to +0.9 (tie) (n=29) |
| gt | aa-haiku | 49 | 3.51 | 3.71 | 3.98 | 4.59 | 26/49 scored 4 or 5 | +0.8 to +1.4 (n=49) | +0.2 to +0.8 (n=49) | +0.4 to +1.2 (n=49) |
| gt | aa-luna | 49 | 3.33 | 3.80 | 3.55 | 4.61 | 23/49 scored 4 or 5 | +0.6 to +1.2 (n=49) | +0.3 to +0.9 (n=49) | +0.0 to +0.8 (n=49) |
| gt | aa-none | 49 | 3.22 | 3.76 | 3.41 | 4.59 | 19/49 scored 4 or 5 | +0.5 to +1.1 (n=49) | +0.2 to +0.8 (n=49) | -0.1 to +0.6 (tie) (n=49) |
| gt | aa-opus-ref | 49 | 3.69 | 3.82 | 4.16 | 4.67 | 29/49 scored 4 or 5 | +1.0 to +1.6 (n=49) | +0.3 to +0.9 (n=49) | +0.7 to +1.3 (n=49) |
| gt | sm-120b | 16 | 2.75 | 2.94 | 4.06 | 5.00 | 4/16 scored 4 or 5 | +0.1 to +0.4 (n=16) | -0.3 to +0.0 (tie) (n=16) | +0.1 to +1.0 (n=16) |
| gt | sm-gemini-fl | 29 | 3.00 | 3.17 | 4.17 | 4.76 | 10/29 scored 4 or 5 | +0.2 to +1.0 (n=29) | -0.2 to +0.3 (tie) (n=29) | +0.2 to +1.1 (n=29) |
| gt | sm-haiku | 49 | 2.76 | 3.06 | 3.92 | 4.57 | 15/49 scored 4 or 5 | +0.1 to +0.6 (n=49) | -0.4 to +0.1 (tie) (n=49) | +0.4 to +1.1 (n=49) |
| gt | sm-luna | 49 | 2.80 | 3.29 | 3.71 | 4.61 | 13/49 scored 4 or 5 | +0.2 to +0.6 (n=49) | -0.0 to +0.2 (tie) (n=49) | +0.3 to +0.9 (n=49) |
| gt | sm-opus-ref | 49 | 3.39 | 3.55 | 4.18 | 4.71 | 26/49 scored 4 or 5 | +0.7 to +1.3 (n=49) | +0.2 to +0.6 (n=49) | +0.7 to +1.3 (n=49) |
| gt | sm-qwen | 16 | 3.00 | 3.00 | 4.44 | 5.00 | 6/16 scored 4 or 5 | +0.1 to +1.0 (n=16) | -0.2 to +0.1 (tie) (n=16) | +0.2 to +1.6 (n=16) |
| gt | sx-gemini-fl | 29 | 3.17 | 3.66 | 4.21 | 4.90 | 12/29 scored 4 or 5 | +0.3 to +1.2 (n=29) | +0.1 to +1.0 (n=29) | +0.2 to +1.2 (n=29) |
| gt | sx-haiku | 49 | 3.18 | 3.47 | 4.04 | 4.53 | 21/49 scored 4 or 5 | +0.4 to +1.2 (n=49) | -0.1 to +0.7 (tie) (n=49) | +0.5 to +1.3 (n=49) |
| gt | sx-luna | 49 | 2.84 | 3.61 | 3.80 | 4.67 | 14/49 scored 4 or 5 | +0.0 to +0.8 (n=49) | +0.0 to +0.8 (n=49) | +0.3 to +1.0 (n=49) |
| gt | sx-none | 49 | 2.63 | 3.59 | 3.76 | 4.61 | 7/49 scored 4 or 5 | -0.1 to +0.6 (tie) (n=49) | +0.0 to +0.8 (n=49) | +0.2 to +1.0 (n=49) |
| gt | sx-opus-ref | 49 | 3.47 | 3.65 | 4.16 | 4.69 | 27/49 scored 4 or 5 | +0.7 to +1.4 (n=49) | +0.1 to +0.8 (n=49) | +0.6 to +1.4 (n=49) |

### Judge, paired block of 47 live transcripts (baseline: what the app pasted with gpt-oss-20b)

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs app-20b, 95% interval | Faithful: vs app-20b, 95% interval | Sentences: vs app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| gt | app-20b | 47 | 2.57 | 3.00 | 3.40 | 4.57 | 4/47 scored 4 or 5 | baseline | baseline | baseline |
| gt | gemini-fl | 27 | 2.93 | 3.04 | 4.22 | 4.81 | 9/27 scored 4 or 5 | +0.2 to +0.6 (n=27) | +0.0 to +0.3 (n=27) | +0.1 to +0.7 (n=27) |
| gt | haiku | 47 | 2.77 | 2.98 | 3.81 | 4.51 | 12/47 scored 4 or 5 | -0.0 to +0.4 (tie) (n=47) | -0.2 to +0.2 (tie) (n=47) | +0.1 to +0.7 (n=47) |
| gt | haiku-run2 | 27 | 2.74 | 2.70 | 4.00 | 4.85 | 8/27 scored 4 or 5 | -0.2 to +0.6 (tie) (n=27) | -0.4 to +0.1 (tie) (n=27) | -0.3 to +0.7 (tie) (n=27) |
| gt | luna | 47 | 2.66 | 3.11 | 3.57 | 4.57 | 10/47 scored 4 or 5 | -0.1 to +0.3 (tie) (n=47) | -0.0 to +0.3 (tie) (n=47) | -0.1 to +0.5 (tie) (n=47) |
| gt | luna-run2 | 27 | 2.81 | 3.07 | 3.93 | 5.00 | 6/27 scored 4 or 5 | -0.1 to +0.6 (tie) (n=27) | +0.0 to +0.4 (n=27) | -0.3 to +0.6 (tie) (n=27) |
| gt | none | 47 | 2.36 | 3.04 | 3.23 | 4.57 | 3/47 scored 4 or 5 | -0.4 to -0.1 (n=47) | -0.0 to +0.1 (tie) (n=47) | -0.3 to -0.0 (n=47) |
| gt | opus-ref | 47 | 3.51 | 3.53 | 4.38 | 4.72 | 24/47 scored 4 or 5 | +0.7 to +1.2 (n=47) | +0.3 to +0.8 (n=47) | +0.7 to +1.3 (n=47) |

### Judge, separate pass on the live block: 120b and Qwen with 20b in the same prompts, and the Opus reference where it existed (22 of 42); 5 of 47 refused by the judge

| Group | Run | n | Overall | Faithful | Sentences | Paragraphs | Counts | Overall: vs app-20b, 95% interval | Faithful: vs app-20b, 95% interval | Sentences: vs app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|---|---|
| gt | app-20b | 42 | 2.52 | 3.10 | 3.33 | 4.55 | 3/42 scored 4 or 5 | baseline | baseline | baseline |
| gt | 120b | 42 | 2.98 | 3.14 | 3.98 | 4.60 | 8/42 scored 4 or 5 | +0.2 to +0.7 (n=42) | -0.1 to +0.3 (tie) (n=42) | +0.3 to +1.0 (n=42) |
| gt | opus-ref | 22 | 3.50 | 3.45 | 4.55 | 4.86 | 11/22 scored 4 or 5 | +0.6 to +1.3 (n=22) | +0.1 to +0.9 (n=22) | +0.3 to +1.3 (n=22) |
| gt | qwen | 42 | 3.07 | 3.17 | 3.98 | 4.60 | 10/42 scored 4 or 5 | +0.3 to +0.8 (n=42) | -0.1 to +0.3 (tie) (n=42) | +0.3 to +1.0 (n=42) |

### Cleanup edits against gold on the live block (120b and Qwen against 20b)

| Group | Run | n | Edits/100 | Zero-edit | Answered or ran on | Counts | Edits/100: vs live47-app-20b, 95% interval | Zero-edit: vs live47-app-20b, 95% interval |
|---|---|---|---|---|---|---|---|---|
| gt | live47-app-20b | 47 | 9.91 | 0.0% | 0 | 0/47 | baseline | baseline |
| gt | e2e-live47-groq-120b | 47 | 10.84 | 0.0% | 0 | 0/47 | -0.9 to +2.3 (tie) (n=47) | +0.0 to +0.0 (tie) (n=47) |
| gt | e2e-live47-groq-qwen | 47 | 10.70 | 0.0% | 0 | 0/47 | -1.5 to +3.3 (tie) (n=47) | +0.0 to +0.0 (tie) (n=47) |

Groq cleanup time on the live block, p50 / p90 ms: 120b 602 / 957, Qwen 336 / 627; 0 of 47 over the 1.5 s deadline for both. Estimated totals on the live block (times.py): Speechmatics + Qwen 466 / 824 (6/47 over 800 ms), AssemblyAI + Qwen 535 / 915 (10/47), Speechmatics + 120b 737 / 1130 (17/47). 20b's cleanup time on these dictations is not recorded (History keeps whole-dictation spans only); timed later, see "18 December 2026, evening".

### Cleanup edits against gold, baseline sm-none

| Group | Run | n | Edits/100 | Zero-edit | Answered or ran on | Counts | Edits/100: vs sm-none, 95% interval | Zero-edit: vs sm-none, 95% interval |
|---|---|---|---|---|---|---|---|---|
| voice | sm-none | 99 | 10.51 | 4.0% | 1 | 4/99 | baseline | baseline |
| voice | aa-gemini-fl | 79 | 10.00 | 12.7% | 1 | 10/79 | -2.6 to +1.2 (tie) (n=79) | +1.3 to +15.2 (n=79) |
| voice | aa-haiku | 99 | 15.11 | 9.1% | 3 | 9/99 | -1.1 to +12.7 (tie) (n=99) | +0.0 to +11.1 (tie) (n=99) |
| voice | aa-luna | 99 | 9.21 | 10.1% | 1 | 10/99 | -2.9 to +0.1 (tie) (n=99) | +0.0 to +12.1 (tie) (n=99) |
| voice | aa-none | 99 | 8.93 | 10.1% | 1 | 10/99 | -3.2 to -0.1 (n=99) | +0.0 to +12.1 (tie) (n=99) |
| voice | aa-opus-ref | 99 | 8.60 | 13.1% | 1 | 13/99 | -3.7 to -0.3 (n=99) | +2.0 to +16.2 (n=99) |
| voice | sm-120b | 57 | 11.40 | 5.3% | 1 | 3/57 | -1.3 to +3.7 (tie) (n=57) | +0.0 to +0.0 (tie) (n=57) |
| voice | sm-gemini-fl | 79 | 11.01 | 5.1% | 0 | 4/79 | -0.6 to +1.4 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-gemini-fl-run2 | 79 | 11.49 | 5.1% | 0 | 4/79 | -0.2 to +2.0 (tie) (n=79) | +0.0 to +0.0 (tie) (n=79) |
| voice | sm-haiku | 99 | 16.89 | 4.0% | 3 | 4/99 | +1.1 to +14.1 (n=99) | -3.0 to +3.0 (tie) (n=99) |
| voice | sm-haiku-run2 | 79 | 14.40 | 5.1% | 2 | 4/79 | +0.1 to +9.9 (n=79) | -3.8 to +3.8 (tie) (n=79) |
| voice | sm-luna | 99 | 10.39 | 4.0% | 1 | 4/99 | -0.7 to +0.5 (tie) (n=99) | -3.0 to +3.0 (tie) (n=99) |
| voice | sm-luna-run2 | 79 | 10.52 | 7.6% | 1 | 6/79 | -0.8 to +0.6 (tie) (n=79) | -2.5 to +7.6 (tie) (n=79) |
| voice | sm-opus-ref | 99 | 9.70 | 6.1% | 1 | 6/99 | -1.6 to +0.0 (tie) (n=99) | +0.0 to +5.1 (tie) (n=99) |
| voice | sm-qwen | 57 | 11.57 | 7.0% | 1 | 4/57 | -0.6 to +2.4 (tie) (n=57) | +0.0 to +5.3 (tie) (n=57) |
| voice | sx-gemini-fl | 79 | 10.27 | 10.1% | 0 | 8/79 | -2.8 to +1.9 (tie) (n=79) | -2.5 to +12.7 (tie) (n=79) |
| voice | sx-haiku | 99 | 18.06 | 8.1% | 3 | 8/99 | -1.0 to +21.1 (tie) (n=99) | -2.0 to +10.1 (tie) (n=99) |
| voice | sx-luna | 99 | 11.07 | 7.1% | 1 | 7/99 | -1.6 to +2.6 (tie) (n=99) | -3.0 to +9.1 (tie) (n=99) |
| voice | sx-none | 99 | 12.40 | 6.1% | 1 | 6/99 | -0.2 to +3.9 (tie) (n=99) | -4.0 to +8.1 (tie) (n=99) |
| voice | sx-opus-ref | 99 | 9.32 | 9.1% | 0 | 9/99 | -3.4 to +0.9 (tie) (n=99) | -1.0 to +12.1 (tie) (n=99) |

### Estimated time per clip

| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
|---|---|---|---|---|---|---|---|
| sm-none | voice | 99 | 148 / 220 | none | 148 / 220 | 0/99 | 0/0 |
| sm-none | es30 | 30 | 142 / 231 | none | 142 / 231 | 0/30 | 0/0 |
| sm-none | all | 157 | 143 / 220 | none | 143 / 220 | 0/157 | 0/0 |
| aa-none | voice | 99 | 207 / 329 | none | 207 / 329 | 0/99 | 0/0 |
| aa-none | es30 | 26 | 191 / 258 | none | 191 / 258 | 0/26 | 0/0 |
| aa-none | all | 153 | 205 / 309 | none | 205 / 309 | 0/153 | 0/0 |
| sx-none | voice | 99 | 272 / 330 | none | 272 / 330 | 0/99 | 0/0 |
| sx-none | es30 | 30 | 249 / 314 | none | 249 / 314 | 0/30 | 0/0 |
| sx-none | all | 157 | 268 / 330 | none | 268 / 330 | 0/157 | 0/0 |
| smE-none | voice | 99 | 190 / 259 | none | 190 / 259 | 0/99 | 0/0 |
| smE-none | es30 | 30 | 187 / 316 | none | 187 / 316 | 0/30 | 0/0 |
| smE-none | all | 157 | 192 / 274 | none | 192 / 274 | 0/157 | 0/0 |
| sm-20b | voice | 57 | 140 / 213 | 323 / 596 | 470 / 771 | 6/57 | 0/57 |
| sm-20b | all | 71 | 140 / 208 | 320 / 550 | 468 / 761 | 6/71 | 0/71 |
| sm-120b | voice | 57 | 140 / 213 | 430 / 892 | 574 / 1018 | 13/57 | 3/57 |
| sm-120b | all | 71 | 140 / 208 | 403 / 1141 | 558 / 1270 | 15/71 | 5/71 |
| sm-qwen | voice | 57 | 140 / 213 | 246 / 481 | 429 / 656 | 4/57 | 0/57 |
| sm-qwen | all | 71 | 140 / 208 | 267 / 484 | 436 / 656 | 4/71 | 1/71 |
| aa-20b | voice | 57 | 204 / 287 | 323 / 596 | 535 / 791 | 6/57 | 0/57 |
| aa-20b | all | 71 | 202 / 287 | 320 / 550 | 523 / 777 | 6/71 | 0/71 |
| aa-qwen | voice | 57 | 204 / 287 | 246 / 481 | 495 / 697 | 4/57 | 0/57 |
| aa-qwen | all | 71 | 202 / 287 | 267 / 484 | 492 / 697 | 5/71 | 1/71 |
| aa-120b | voice | 57 | 204 / 287 | 430 / 892 | 641 / 1112 | 18/57 | 3/57 |
| aa-120b | all | 71 | 202 / 287 | 403 / 1141 | 622 / 1300 | 20/71 | 5/71 |
| sm-luna | voice | 99 | 148 / 220 | 812 / 1504 | 1001 / 1689 | 66/99 | 24/99 |
| sm-luna | es30 | 30 | 142 / 231 | 653 / 1502 | 786 / 1676 | 15/30 | 7/30 |
| sm-luna | all | 157 | 143 / 220 | 752 / 1504 | 918 / 1678 | 95/157 | 38/157 |
| aa-luna | voice | 99 | 207 / 329 | 1228 / 1502 | 1475 / 1747 | 87/99 | 26/99 |
| aa-luna | es30 | 26 | 191 / 258 | 550 / 1491 | 770 / 1657 | 12/26 | 3/26 |
| aa-luna | all | 153 | 205 / 309 | 1004 / 1502 | 1186 / 1739 | 119/153 | 35/153 |
| sx-luna | voice | 99 | 272 / 330 | 1393 / 1503 | 1621 / 1816 | 93/99 | 44/99 |
| sx-luna | es30 | 30 | 249 / 314 | 1024 / 1501 | 1338 / 1757 | 27/30 | 7/30 |
| sx-luna | all | 157 | 268 / 330 | 1273 / 1503 | 1550 / 1810 | 142/157 | 60/157 |
| sm-haiku | voice | 99 | 148 / 220 | 779 / 1294 | 959 / 1478 | 73/99 | 7/99 |
| sm-haiku | es30 | 30 | 142 / 231 | 664 / 951 | 860 / 1135 | 19/30 | 0/30 |
| sm-haiku | all | 157 | 143 / 220 | 750 / 1201 | 911 / 1354 | 107/157 | 9/157 |
| aa-haiku | voice | 99 | 207 / 329 | 731 / 1251 | 945 / 1468 | 74/99 | 6/99 |
| aa-haiku | es30 | 26 | 191 / 258 | 701 / 829 | 890 / 1020 | 19/26 | 0/26 |
| aa-haiku | all | 153 | 205 / 309 | 713 / 1172 | 918 / 1422 | 111/153 | 7/153 |
| sx-haiku | voice | 99 | 272 / 330 | 783 / 1312 | 1055 / 1625 | 91/99 | 6/99 |
| sx-haiku | es30 | 30 | 249 / 314 | 702 / 866 | 949 / 1139 | 27/30 | 0/30 |
| sx-haiku | all | 157 | 268 / 330 | 726 / 1163 | 1008 / 1404 | 141/157 | 7/157 |
| sm-gemini-fl | voice | 79 | 145 / 226 | 660 / 1451 | 803 / 1581 | 41/79 | 8/79 |
| sm-gemini-fl | es30 | 29 | 143 / 231 | 1276 / 1503 | 1417 / 1679 | 24/29 | 12/29 |
| sm-gemini-fl | all | 136 | 142 / 230 | 685 / 1501 | 862 / 1635 | 78/136 | 21/136 |
| aa-gemini-fl | voice | 79 | 206 / 321 | 712 / 1503 | 968 / 1736 | 50/79 | 24/79 |
| aa-gemini-fl | es30 | 1 | 181 / 181 | 1502 / 1502 | 1683 / 1683 | 1/1 | 1/1 |
| aa-gemini-fl | all | 108 | 205 / 309 | 711 / 1503 | 956 / 1730 | 65/108 | 30/108 |
| sx-gemini-fl | voice | 79 | 270 / 325 | 819 / 1502 | 1124 / 1797 | 67/79 | 23/79 |
| sx-gemini-fl | all | 107 | 270 / 330 | 873 / 1502 | 1155 / 1797 | 89/107 | 37/107 |
| sm-opus-ref | voice | 99 | 148 / 220 | 2675 / 5534 | 2868 / 5774 | 99/99 | 0/99 |
| sm-opus-ref | es30 | 30 | 142 / 231 | 1881 / 3681 | 2042 / 3793 | 30/30 | 0/30 |
| sm-opus-ref | all | 157 | 143 / 220 | 2360 / 4629 | 2545 / 4778 | 157/157 | 0/157 |
| aa-opus-ref | voice | 99 | 207 / 329 | 2279 / 5102 | 2466 / 5281 | 99/99 | 1/99 |
| aa-opus-ref | es30 | 26 | 191 / 258 | 1963 / 3085 | 2217 / 3323 | 26/26 | 0/26 |
| aa-opus-ref | all | 153 | 205 / 309 | 2107 / 4107 | 2374 / 4253 | 152/153 | 1/153 |
| sx-opus-ref | voice | 99 | 272 / 330 | 2306 / 4805 | 2616 / 5077 | 99/99 | 0/99 |
| sx-opus-ref | es30 | 30 | 249 / 314 | 1837 / 3502 | 2170 / 3724 | 30/30 | 0/30 |
| sx-opus-ref | all | 157 | 268 / 330 | 2135 / 4277 | 2419 / 4572 | 157/157 | 0/157 |

Spend on 18 December: paid speech and cleanup on the 9 clips about USD 0.35 (run on 17 December night); judges USD 0.22 + 0.10 + 0.42 in Anthropic credits; Groq on the free plan.

## 18 December 2026, evening: gpt-oss-20b timed on the same 42 real dictations

Machine: the owner's Mac (Apple silicon), home network. Free Groq plan. gpt-oss-20b, reasoning
effort low (the app's setting), deadline 1500 ms, paced 7 s. Run 22:19 to 22:25 CET: 99 requests
left before (read after the first probe), 56 after: 42 cleanups and the closing probe, no retries. Qwen's run on these dictations was at about 14:10.

| Pipeline (42) | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Cleanup fallbacks |
| --- | --- | --- | --- | --- | --- |
| Speechmatics + 20b | 148 / 223 | 316 / 604 | 481 / 770 | 4/42 | 0/42 |
| Speechmatics + Qwen | 148 / 223 | 344 / 675 | 480 / 860 | 6/42 | 0/42 |
| AssemblyAI + 20b | 208 / 329 | 316 / 604 | 537 / 842 | 7/42 | 0/42 |
| AssemblyAI + Qwen | 208 / 329 | 344 / 675 | 558 / 939 | 10/42 | 0/42 |

Qwen minus 20b per dictation (cleanup total): mean +31 ms, 95% bootstrap −17 to +80 (10,000
resamples, seed 1); p90 difference −136 to +229 ms; Qwen faster on 15 of 42.
