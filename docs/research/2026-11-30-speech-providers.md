# Speech providers for dictation: accuracy, speed and cost, 30 November 2026

The owner asked whether Speechmatics is still the right speech provider, or whether OpenAI's
transcription (which felt more accurate elsewhere), Wispr's model or another provider would do better.
Three things matter, in this order:

- accuracy on long dictations in Spanish and English;
- the final text within about 300 ms of key release ("2 seconds is horrible");
- a cost well under the $12 to $15 a month of Wispr Flow.

Labels:

- **[M]**: measured here on the owner's clips.
- **[V]**: from a vendor page opened on 30 November 2026. This shows what the vendor *says*.
- **[U]**: from a search snippet or a third party.

## Verdict after measuring, 30 November [M]

All four candidates ran on the same 54 clips, on a wired network, with the same Groq `v3` cleanup.
WER is on the 50 test clips with fillers removed.

| Provider | Raw text after release, median / p90 | WER es / en / all | $/hour |
| --- | --- | --- | --- |
| **Speechmatics `melia-1` (current)** | **~110 / 145 ms** | 11.1% / 8.5% / 9.8% | 0.40 |
| OpenAI `gpt-transcribe`, streamed | 752 / 1121 ms | **10.0% / 5.9% / 8.0%** | 0.27 |
| Soniox `stt-rt-v6` | 285 / 331 ms | 11.8% / 12.2% / 12.0% | **0.12** |
| Google `gemini-3.5-transcribe-live` | ~410 / ~510 ms | 15.5% / 11.7% / 13.7% | ≈0.55 (free tier) |

**Keep Speechmatics.** It is the fastest by far and the second most accurate. It costs about
$1.35 a month at the owner's use. The two runners-up each fail one condition:

- OpenAI is more accurate but too slow.
- Soniox is cheaper but less accurate in English.

The open question is long dictations of 1 to 3 minutes, where accuracy may matter more than a
second of waiting. Settling it needs fair gold texts for long clips.

## Answer (before the measurements of 30 November)

1. **OpenAI `gpt-transcribe` is the most accurate model we have measured on the owner's voice.**
   On the 50 phase 0 clips it scores 6.6% word error rate (WER). Speechmatics `melia-1` scores 9.8%
   and Wispr Flow's own speech text 12.2% [M]. It gets 12 of 50 clips exactly right, against 5 for
   Speechmatics. This matches the owner's impression.
2. **It was not fast enough in the way we used it.** We uploaded the whole clip after key release,
   and the transcript took 561 ms at the median and 927 ms at the 90th percentile [M].
   Speechmatics streaming takes about 110 ms. OpenAI's streaming model, `gpt-live-transcribe`, is
   fast but much less accurate: 17.7% WER [M].
3. **Streaming does not make it faster (measured 30 November).** We sent `gpt-transcribe` audio
   *while the key was held*, over OpenAI's realtime session, and committed the turn at key
   release. Its final text then came **752 ms** after release at the median and 1,121 ms at the
   90th percentile [M]. That is slower than uploading, and about 7 times slower than Speechmatics.
   Its accuracy lead on the same run: 8.0% WER against 9.8%, and in Spanish only 10.0% against
   11.1% (see "Rerun of 30 November"). So `gpt-transcribe` cannot replace Speechmatics for
   push-to-talk. It is still worth considering for long dictations, where accuracy matters more
   than a second of waiting.
4. **Cost is not the deciding factor.** At the owner's measured use (about 9 minutes of dictation a
   day), every serious provider costs **under $2 a month**. At a heavy hour a day, every one except
   `gpt-live-transcribe` stays under $12, and most under $8. `gpt-transcribe` costs $0.0045 a minute,
   less than Speechmatics `melia-1` at $0.0067 [V].
5. **Speechmatics has two weak points we did not know about.** `melia-1` supports no custom
   vocabulary, so the personal dictionary cannot steer its recognition [V]. Its free plan allows
   only 2 sessions at once, which caused 62 failed dictations on 28 and 29 November [M].
6. **Wispr's model is not an option.** Canto-2 (23 November) claims 5.9% Spanish WER on Wispr's own
   evaluation [V]. Its developer API, however, has no public price, and access goes through a
   contract [V].

## Measured on the owner's 50 clips [M]

These are the 50 clips of phase 0 (25 Spanish, 25 English, 4.6 to 18.3 s, one of 33 s), scored
against the owner's gold texts. The gold texts were drafted from the raw Speechmatics (run 12) and
OpenAI (run 13) transcripts, and the owner checked the 15 doubtful ones by ear. They therefore
favour neither of those two, but they may slightly disadvantage Wispr.

How each column is scored:

- **WER** compares words after lowercasing and removing punctuation, so it measures recognition
  only.
- **Edits/100** counts character edits per 100 characters of gold, punctuation included.
- **Exact** counts clips that need no edit at all.

Script: a scratch copy of the earlier scoring; the transcripts stay on the owner's Mac.

| Output | WER es | WER en | WER all | Edits/100 | Exact |
| --- | --- | --- | --- | --- | --- |
| **OpenAI `gpt-transcribe`, raw (upload after release)** | **8.5%** | **4.6%** | **6.6%** | **5.6** | **12/50** |
| Speechmatics `melia-1` EU, raw (streaming) | 11.1% | 8.5% | 9.8% | 7.2 | 5/50 |
| Wispr Flow, speech text (`asr`) | 13.4% | 10.8% | 12.2% | 8.6 | 8/50 |
| Wispr Flow, formatted output | 13.1% | 14.7% | 13.9% | 10.9 | 4/50 |
| OpenAI `gpt-live-transcribe`, raw (streaming, delay minimal) | 19.0% | 16.3% | 17.7% | 13.0 | 1/50 |
| OpenAI `gpt-transcribe` + Groq cleanup `v1` | 9.7% | 13.7% | 11.7% | 9.7 | 7/50 |
| Speechmatics + Groq cleanup `v3`, live (for reference, [2026-11-26](../results/2026-11-26-wispr-comparison.md)) | | | | 7.6 | 5/50 |

What the numbers say:

- **Speech is where most of the gap is.** `gpt-transcribe`'s raw text alone (5.6 edits per 100
  characters) needs fewer edits than our best cleaned output so far (7.6).
- **The old `v1` cleanup made OpenAI's text worse** (5.6 to 9.7). It rewrites too much. The stricter
  `v3` prompt that replaced it has not been run on OpenAI's transcripts. That replay is free: the
  transcripts are on disk and it needs only the Groq cleanup.
- **Speed, from run 13** (key release to final transcript, median / 90th percentile):
  `gpt-transcribe` upload 561 / 927 ms, `gpt-live-transcribe` 663 / 729 ms, and Speechmatics
  110 / 145 ms in run 12.

Limits of this test:

- **One set of clips, recorded on one day.** All the clips are short, while the owner also dictates
  for several minutes: the owner's history has dictations of 2 to 4.6 minutes. Upload time grows
  with length, but streaming time does not, so the long case still needs measuring.
- **Language detection.** HyperMe's history has four 2-second dictations detected as Galician,
  Turkish, German and Hungarian [M]. OpenAI takes a `languages` list (Spanish and English only),
  which would rule that out [V].

### Rerun of 30 November [M]

Wired network, the same Mac. Speech was `gpt-transcribe` on both pipelines. The cleanup was Groq
`gpt-oss-20b`, effort low, with prompt `v3`. The set was the 50 clips plus the owner's 4
"Correct for ground truth" clips from History (3 to 34 s).

Speed, from key release, median / 90th percentile, all 54 clips:

| Mode | Final transcript | Cleaned text |
| --- | --- | --- |
| Upload after release | 572 / 895 ms | 946 / 1333 ms |
| Streamed while speaking, committed at release | 752 / 1121 ms | 1101 / 1579 ms |

Accuracy, WER, the 50 clips:

| Mode | es | en | All | Exact |
| --- | --- | --- | --- | --- |
| Upload | 9.0% | 5.3% | 7.2% | 11/50 |
| Streamed | 10.0% | 5.9% | 8.0% | 11/50 |
| Speechmatics `melia-1` (run 12, for comparison) | 11.1% | 8.5% | 9.8% | 5/50 |

The upload score is close to 25 November's 6.6%, so the result is stable.

On the 4 ground-truth clips, Speechmatics scores better: 8.3% against 13.4%. That comparison is
biased, though. In History the owner corrects the app's own Speechmatics text, so those gold texts
start from Speechmatics' wording. A fair long-clip test needs gold texts written without either
provider's transcript in front of the owner, or many more clips.

### Soniox `stt-rt-v6`, 30 November [M]

The setup was the same: wired network, 54 clips, Groq `v3` cleanup, language hints es and en, no
custom terms. At key release the session sends 200 ms of silence, then `finalize`, as Soniox's
docs ask.

| Measure | Soniox | Speechmatics `melia-1` | `gpt-transcribe` streamed |
| --- | --- | --- | --- |
| Final transcript after release, median / p90 | 285 / 331 ms | ~110 / 145 ms (run 12) | 752 / 1121 ms |
| Cleaned text after release, median / p90 | 617 / 803 ms | 444 / 570 ms (26 Nov) | 1101 / 1579 ms |
| Raw WER, 50 clips (es / en / all) | 12.8% / 15.1% / 13.9% | 11.1% / 8.5% / 9.8% | 10.0% / 5.9% / 8.0% |
| Raw WER with fillers ("uh", "eh", "um") removed | 11.8% / 12.2% / 12.0% | 11.1% / 8.5% / 9.8% | |
| Cleaned, edits per 100 characters | 8.9 | 7.6 (26 Nov, `v3` live) | 6.8 |
| Price per hour | $0.12 | $0.40 | $0.27 |

What this shows:

- **Fillers explain part of Soniox's raw score.** Soniox writes down fillers that the gold texts
  leave out and that Speechmatics drops on its own: 21 of its 59 inserted words.
- **Without fillers it is still behind Speechmatics.** It is close in Spanish (11.8% against 11.1%)
  and clearly worse in English (12.2% against 8.5%).
- **It is fast enough and much cheaper,** but not more accurate.
- **Not tried yet: custom terms** (`context.terms`), which would help with names.

### Gemini 3.5 Transcribe Live, 30 November [M]

The setup was the same, with manual activity detection (`activityStart` and `activityEnd`), audio
resampled to 16 kHz, automatic language detection and `VERBATIM` mode.

- **Free-tier quota.** The first pass lost 16 of 54 clips to Google's free-tier quota ("You
  exceeded your current quota") at session setup. A second pass ran those 16 with no failures.
  The figures below merge the two passes.
- **Speed.** Final transcript 408 / 507 ms (first pass) and 421 / 509 ms (second pass). Cleaned
  text about 770 / 900 ms.
- **Accuracy.** Raw WER on the 50 clips was 16.2% Spanish and 12.2% English, 14.2% overall. With
  fillers removed: 15.5% / 11.7% / 13.7%. Cleaned, 9.3 edits per 100 characters.
- **Owner's 4 corrected clips:** 16.6%.

This is the weakest Spanish of the four. It matches the 17.7% that Wispr's Canto-2 post gives for
Gemini 3.5 Live [V].

## The field, 30 November 2026

### Prices and features

Prices are for streaming unless marked "file". Latency is the vendor's own claim unless marked.

| Provider and model | $/min | $/hour | Custom words | Latency to final text | Spanish |
| --- | --- | --- | --- | --- | --- |
| Soniox `stt-rt-v6` (3 Nov 2026) | 0.002 | 0.12 | context (domain, terms) | 266 ms median, English, Soniox's own test [V] | 5.9% WER, tied with Canto-2 on Wispr's evaluation [V] |
| ElevenLabs `scribe_v3_live` | 0.0037 (+0.0008 for keyterms) | 0.22 | up to 10,000 keyterms | about 150 ms [V]; 72 to 81 ms by third parties [U] | 90+ languages; no Spanish figure |
| OpenAI `gpt-transcribe` (file, or a committed turn over realtime) | 0.0045 | 0.27 | prompt, keywords, `languages` | none published; **561 ms [M] as upload** | **8.5% [M]** |
| AssemblyAI STT-3.7-Realtime | 0.005 | 0.30 | 100 keyterms and a prompt | 86 ms on the voice-agent variant [V] | 8.6% (older model, Wispr's evaluation) [V] |
| Deepgram Nova-3 Multilingual | 0.0058 (promotion; list 0.0092) | 0.35 | keyterms +0.0013/min | none | wrong language on 2 of 38 clips [M, 25 Nov] |
| Speechmatics `melia-1` (current default) | 0.0067 | 0.40 | **none on Melia** | **110 ms [M]** | **11.1% [M]** |
| Mistral Voxtral Mini Transcribe Realtime 3 | 0.008 | 0.48 | context biasing | "sub-500 ms" [V] | open 2602 weights: 3.3% FLEURS-es at 480 ms delay [V] |
| Google `gemini-3.5-transcribe-live` (preview) | ≈0.009, **free tier** | ≈0.55 | 1,000 terms | "sub-second" [V] | none published |
| AssemblyAI Dictation API (streamed HTTP, cleanup included) | 0.0103 | 0.62 | keyterms and a prompt | none | none published |
| OpenAI `gpt-live-transcribe` | 0.017 | 1.02 | prompt, keywords | **663 ms [M]** | **19.0% [M]** |
| Groq `whisper-large-v3-turbo` (file only, no streaming) | 0.0007 | 0.04 | prompt | upload after release | 12% WER, Groq's figure [V] |
| Wispr Canto-2 | contract only | n/a | n/a | 700 ms budget (Canto-1) [V] | 5.9% on Wispr's evaluation [V] |

Sources [V]:

- Speechmatics: [pricing](https://www.speechmatics.com/pricing), [models](https://docs.speechmatics.com/speech-to-text/models)
- OpenAI: [`gpt-transcribe`](https://developers.openai.com/api/docs/models/gpt-transcribe), [`gpt-live-transcribe`](https://developers.openai.com/api/docs/models/gpt-live-transcribe), [transcription guide](https://developers.openai.com/api/docs/guides/transcription)
- Soniox: [pricing](https://soniox.com/pricing), [benchmarks](https://soniox.com/benchmarks)
- ElevenLabs: [API pricing](https://elevenlabs.io/pricing/api), [models](https://elevenlabs.io/docs/overview/models)
- AssemblyAI: [pricing](https://www.assemblyai.com/pricing)
- Deepgram: [pricing](https://deepgram.com/pricing)
- Mistral: [Voxtral 3](https://mistral.ai/news/voxtral-3/), [Voxtral Mini 4B Realtime 2602](https://huggingface.co/mistralai/Voxtral-Mini-4B-Realtime-2602)
- Google: [Gemini pricing](https://aistudio.google.com/docs/pricing), [live transcription](https://aistudio.google.com/docs/live-api/live-transcribe)
- Groq: [speech-to-text docs](https://console.groq.com/docs/speech-to-text)
- Wispr: [Canto-2](https://wisprflow.ai/canto-2), [API billing](https://api-docs.wisprflow.ai/usage_billing)

Notes:

- **No one publishes a neutral Spanish streaming benchmark.** The only cross-vendor Spanish figures
  come from Wispr's own Canto-2 post: Canto-2 5.9%, Soniox v6 5.9%, Deepgram Nova-3 6.5%, OpenAI's
  "GPT Transcribe" 7.5%, AssemblyAI 8.6%, Gemini 3.5 Live 17.7% [V]. That evaluation uses Wispr's
  own data.
- **Independent English boards rank differently.** Artificial Analysis (files, mostly English) puts
  ElevenLabs Scribe v3 first at 1.95% and Microsoft MAI-Transcribe-2 third at 2.04% ($0.10/hour,
  promotional, batch only) [V]. `gpt-transcribe` is reported at 3.31% [U].
- **Voice Arena** (US English, Mac apps, judged by language models) ranks Function Voice 1 first at
  82.7% zero-edit. Wispr Flow is at 79.3% and ChatGPT Dictation at 64.3%. It does not measure
  latency yet [V].
- **OpenAI.** We found no OpenAI product called "Transcribe" that types into any app. ChatGPT's
  Live Dictation (18 November) works inside ChatGPT only, and OpenAI does not name its model [V].
  The API models that HyperMe can use are `gpt-transcribe` and `gpt-live-transcribe`. The older
  `gpt-4o-*-transcribe` models and `whisper-1` shut down on 26 February 2027 [V].

## Cost per month

Speech alone, at list prices. Cleanup on Groq `gpt-oss-20b` adds cents a month (see
[2026-11-26-local-meetings](../results/2026-11-26-local-meetings.md)).

- **200 minutes** is the measured use: 45 minutes over 5 days in HyperMe's history (26 to
  30 November) [M], one stuck 16-hour recording left out. That is about 9 minutes and 1,000 words a
  day, over 22 working days.
- **660 minutes** is 30 minutes on each of 22 working days.
- **1,320 minutes** is 60 minutes on each of 22 working days.

| Provider | 200 min (measured use) | 660 min (30 min a day) | 1,320 min (1 h a day) |
| --- | --- | --- | --- |
| Soniox v6 | $0.40 | $1.32 | $2.64 |
| ElevenLabs Scribe v3 Live, with keyterms | $0.90 | $2.97 | $5.94 |
| OpenAI `gpt-transcribe` | $0.90 | $2.97 | $5.94 |
| AssemblyAI STT-3.7 | $1.00 | $3.30 | $6.60 |
| Deepgram Nova-3 Multilingual (promotion) | $1.16 | $3.83 | $7.66 |
| Speechmatics `melia-1` | $1.34 | $4.42 | $8.84 |
| Gemini 3.5 Transcribe Live | $1.80 (or free tier) | $5.94 | $11.88 |
| AssemblyAI Dictation API (cleanup included) | $2.06 | $6.80 | $13.60 |
| OpenAI `gpt-live-transcribe` | $3.40 | $11.22 | $22.44 |
| Wispr Flow Pro, for comparison | $12 to $15 | $12 to $15 | $12 to $15 |

Speechmatics' free plan comes with $100 of credit, but only 2 sessions at once. The paid plan gives
50 sessions [V].

## What to do

Steps 1 to 3 are cheap and settle the question. Step 4 depends on their results.

1. **Replay the `v3` cleanup on run 13's `gpt-transcribe` transcripts.** This needs no new speech
   calls and costs only Groq cleanup. It tells whether `gpt-transcribe` plus `v3` beats the current
   7.6 edits per 100 characters.
2. **Done on 30 November:** `gpt-transcribe` as a committed turn is too slow (752 ms median); see
   above.
3. **Soniox, done on 30 November:** fast and the cheapest, but less accurate than Speechmatics,
   mainly in English (see above). **Gemini 3.5 Transcribe Live, done on 30 November:** the least
   accurate, and its free tier hits its quota within one test run.
   ElevenLabs is left out by the owner's choice (30 November). Add 1 to 3 minute clips once the
   owner has corrected some in History.
4. **Choose by one rule:** the most accurate provider whose 90th percentile from key release to text
   stays under the budget.
   - If `gpt-transcribe` committed turns pass, it becomes the default.
   - If they fail, there are two choices: stream with the most accurate fast provider, or use
     `gpt-transcribe` only for dictations long enough that its wait matters less than its accuracy.
     The second is the owner's call: it trades speed for accuracy on long speeches.

Whatever wins, keep Speechmatics as a fallback provider. It is already built, and it is the only one
measured at about 110 ms on the owner's voice.
