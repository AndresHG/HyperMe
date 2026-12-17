# Speech and cleanup providers, measured on the owner's clips, 17 December 2026

Theme A, thread 2. The owner wants to choose, with numbers, the speech provider (a word list
together with automatic Spanish or English) and the cleanup model (his complaints: a pause after a
comma becomes a full stop; paragraph breaks go missing). Numbers only are in
[the results](../results/2026-12-17-speech-and-cleanup-providers.md); this note gives the verdict,
what is his to choose, how it was measured and what the vendors say. It follows
[the 30 November note](2026-11-30-speech-providers.md).

Labels: **[M]** measured here on the owner's clips; **[V]** from a vendor page opened on
17 December 2026 (what the vendor *says*); **[U]** a third party or unverified.

## Verdict

**Speech [M].** AssemblyAI's realtime STT-3.7 with the word list is the best streaming result on
his clips: 8.4% WER, 98 of 103 list names right with none wrong, "Hyper" kept 13 of 15, and the
final text 205 ms after release (p90 313 ms). Soniox with the list is second (9.0%, 92 names, 4
wrong, "Hyper" 14 of 15, 270 ms) at a third of the price. Speechmatics `melia-1`, today's, is the
fastest (142 ms) and as accurate on his own dictations, but its realtime model takes no word list
with automatic language, and it gets 61 of 103 names. The word list is worth having: on Soniox it
lifts names from 67 to 92 and "Hyper" from 7 to 14 of 15.

- On the 29 dictations he corrected himself (his real use), Speechmatics, Soniox and AssemblyAI
  are level (10.2 to 11.1% WER). The difference between them is names and "Hyper", not his voice.
- Google's `gemini-transcribe-live-1` with the list is close in accuracy (8.9%, 89 names) but
  slower (456 ms median, 609 ms p90), and on 17 December it hit the free quota and refused 3
  clips for "high demand".
- OpenAI's upload is the most accurate (7.0%) but is not streamed: 644 ms at the median and
  1.3 s at p90. Deepgram Nova-3 `multi` is the least accurate (18.5%), list or not.
- Language is not a problem for any of them: the text came out in the clip's language on 106 to
  107 of 107 clips. OpenAI's own language label is unreliable (it said "es" on 13 English clips).
- Neither AssemblyAI nor Soniox is a provider in the app today: choosing one means building it.
- Risk: on his AssemblyAI account, sessions run back to back were refused after about five
  ("Too many concurrent sessions"), even though each one ended cleanly. One session every 12 s
  worked. Dictations quick in a row could hit this; it must be checked before a switch.

**Cleanup [M].** Every model makes the text better than no cleanup (the blind judge, +0.6 of 5),
but the judge cannot tell the models apart: every gap between them sits inside its 95% interval.
So the choice rests on time, fallbacks, answering instead of cleaning, and his two complaints:

| Model | Time p50 / p90 | Over the 1.5 s deadline | Answered instead of cleaning | His two complaints |
| --- | --- | --- | --- | --- |
| Groq `gpt-oss-20b` (today) | 320 / 550 ms | 0 of 71 | text not kept | not scored (replay stopped) |
| Groq `qwen3.8-27b` | 267 / 484 ms | 1 of 71 | 1 of 71 | 15 full stops added on its 71 clips (raw 19, Luna 14, Flash-Lite 13); 2 of 8 breaks |
| Groq `gpt-oss-120b` | 403 / 1141 ms | 5 of 71 | 1 of 71 | as Qwen |
| GPT-6 Luna | 678 to 787 / 1.5 s | 14 to 24 of 107 | 1 of 107 | 0 to 4 of 16 breaks |
| Haiku 5.5 | about 710 / 1.1 s | 1 to 6 of 107 | 3 to 6 of 107 | 3 to 4 of 16 breaks |
| Gemini 3.1 Flash-Lite | 580 to 658 / 941 to 1396 ms | 4 to 9 of 107 | 0 of 107 | **10 to 11 of 16 breaks**, fewest full stops added (22 to 23 against 27 raw) |

- **Fastest and steadiest:** Qwen 3.8 27B on Groq. It and today's `gpt-oss-20b` are the only ones
  well inside the 800 ms budget at p90.
- **Paragraph breaks:** only Gemini Flash-Lite keeps them (10 to 11 of 16; the next best 4 of 16). It
  also adds breaks the gold text does not have (9 to 13), and its slow tail misses the deadline on
  4 to 8% of dictations.
- **Full stop after a comma pause:** no model fixes it well. Against the gold text, raw
  Speechmatics has 27 extra full stops; the models leave 21 to 34. Speechmatics puts the stop
  there, and the cleanup prompt keeps most of them.
- **Haiku 5.5** sometimes answers the dictation ("I can't send messages…") instead of cleaning
  it: 3 to 6 times in 107, more than any other model; one run doubled its mean edits.
- **GPT-6 Luna** misses the 1.5 s deadline on 13 to 22% of dictations, so the raw text is pasted.

**Groq limits [M].** The Groq account the app uses allows **10 requests a minute and 100 a day per
model** (read from its 429 replies). The replays used up `gpt-oss-20b`'s day, so the owner's app
fell back to raw text for a while on 17 December; on a heavy day of his own it would do the same.
Any Groq model, today's included, needs a higher Groq tier or a second provider as fallback.

## What the owner chooses

1. **Speech:** stay on Speechmatics (fast, no word list), or build AssemblyAI (best names and
   accuracy, $0.30/h, its back-to-back session limit to check first), or Soniox (close second,
   $0.12/h). Recommendation: AssemblyAI, after a check of dictations a few seconds apart.
2. **Cleanup model:** Qwen 3.8 27B on Groq for speed (a preview model), or Gemini 3.1 Flash-Lite
   for paragraph breaks at the cost of a slow tail. Recommendation: Qwen on Groq, with Flash-Lite
   tried again with a shorter deadline; the comma full stops need a prompt change, not a model.
3. **Groq plan:** raise the Groq tier (paid Developer tier) so 100 a day is not a ceiling, or
   keep a fallback provider. This is needed whatever the cleanup choice, as long as Groq is used.

## The bias of the judge, stated plainly

The judge is a Claude model (Opus 5.5) and one candidate is a Claude model (Haiku 5.5); a judge
may favour text like its own. Against that:

- the judge never saw a model name: candidates were shuffled per clip and called "Text 1", "Text
  2"…, identical texts scored once;
- it scored against the owner's own gold text, his corrected dictations where they exist (27 of
  107), on a fixed rubric of five criteria;
- the raw transcript was a hidden candidate, as an anchor;
- the measured counts (edits, full stops, breaks, fallbacks, run-ons) need no judge at all.

Haiku came out no better than the others (3.38 overall against 3.48 to 3.52), so there is no sign
of the bias here, but the test cannot rule it out. The judge's "paragraphs" score sits near 5
for everyone and does not see the missing breaks the counts show; trust the counts for breaks.

## How it was measured [M]

Machine: the owner's Mac (Apple silicon), home network, 17 December 2026.

**Clips.** 107 clips, about 22 minutes, in four sets. All audio and texts stay on the Mac; only
counts and scores are in this repository.

| Set | Clips | What |
| --- | --- | --- |
| p0 | 50 | The phase 0 clips (25 Spanish, 25 English), the owner's voice, with gold texts |
| gt | 29 | Dictations the owner corrected in History (spec 267): his real use, his corrections as gold. One sample of unknown language was left out |
| gen | 20 | The generated command clips of #1020 ("Hyper, …" with 17 names per language) |
| long | 8 | New for this note: invented dictations of 25 to 31 seconds read by macOS voices, with 16 paragraph breaks and 24 pauses, 8 of them after a comma |

**Word list.** 38 terms: the owner's dictionary, the phase 0 vocabulary, the #1020 names and the
invented names of the long set. Every provider that takes a list got the same one.

**Speech.** `flowbench --no-cleanup`, each clip streamed in 100 ms chunks at speaking pace, end
of speech sent at "key release". Time is from release to the final text. OpenAI is an upload
(pipeline A) for accuracy only. Scores, per language:

- **WER**: word errors per word of the gold text, lowercased, punctuation and fillers dropped.
- **Edits/100**: character edits per 100 characters, case and punctuation counted.
- **Names right**: list terms in the gold text that the transcript has (103 in all).
- **Hyper kept**: "Hyper" in the first three words where the gold starts with it (15 clips).
- **Wrong language**: the text's detected language is not the clip's.

**Cleanup.** The Speechmatics transcripts of the same run, replayed through the app's own engine
and prompt (`hyperme-quality run --reuse-raw`, prompt `v5`, the app's 1.5 s deadline, the same
dictionary), one config per model that differs from the owner's only in `[cleanup]`. Scores
against the gold text: zero-edit, edits per 100 characters (mean and median), **answered or ran
on** (pasted text over 1.5 times the gold's length and 40 characters longer: the model answered
the dictation instead of cleaning it), full stops added or lost against the gold, paragraph
breaks kept, fillers left, fallbacks (the raw text pasted after the deadline), time.

**Blind judge.** Claude Opus 5.5 (effort low) scored each cleanup from 1 to 5 on faithful,
sentences, paragraphs, clean and overall, against the owner's gold text, with the raw transcript
shown. Candidates were shuffled per sample and named only "Text 1", "Text 2"…; identical texts
were scored once. The raw transcript with no cleanup was a candidate too, as an anchor.

**Caveats.**

- 107 clips, of which 29 are the owner's real dictations; gen and long are machine voices
  reading invented text, and the gen and long names are all in the list, which favours the word
  list. The by-set table in the results shows each set apart.
- One run per speech provider. Cleanup: three runs for Luna and Haiku (they vary: Haiku's mean
  edits ran 15.0, 16.2 and 31.4), two for Flash-Lite, one for Groq.
- Groq covers 71 clips because of its daily limit; those 71 are all the English clips and the
  first 16 Spanish ones, so its numbers lean English. Tables on the same 71 clips are given.
- The `gpt-oss-20b` replay was stopped to give the owner's app its quota back, so today's model
  has times but no scored texts. What his app pasted for the 27 corrected dictations was judged
  instead; those came from his own live transcripts, not the replayed ones, so the comparison is
  rough.
- AssemblyAI (76 of 107 clips) and Gemini (77 of 104) ran one clip per process because of the account
  limits above; their times are still from release to final text.
- Prices are list prices; the cost per 1,000 dictations below assumes about 430 input tokens and
  50 to 150 output tokens a dictation (the `v5` prompt, the dictionary and a 170-character text).

## What the vendors say (field scan, 17 December 2026) [V]

### Speech: the three questions per provider

The owner's wish is a word list together with automatic language, limited to Spanish and English.

| Provider, model | Auto language | Limit to es + en | Word list with auto language | Streaming | $/hour | EU host |
| --- | --- | --- | --- | --- | --- | --- |
| Speechmatics `melia-1` (today) | yes | hints only | **no**: realtime `melia-1` rejects `additional_vocab` ("coming soon") | yes | 0.40 | yes |
| Speechmatics Enhanced | no, one language per session | n/a | yes, one language only | yes | 0.80 | yes |
| Deepgram Nova-3 `multi` | yes | no (hint) | **yes**, stated: `keyterm` works for monolingual and multilingual | yes | 0.35 + keyterms ~0.08 | yes |
| Soniox `stt-rt-v6` | yes | **yes**, `language_hints_strict` (best effort) | yes in practice (`context.terms`; measured below) | yes | 0.12 | yes |
| AssemblyAI STT-3.7 realtime | yes, code-switches | no (bias) | `keyterms_prompt` (100); with auto language not stated (measured below) | yes | 0.30, billed per second the session is open | yes |
| Google `gemini-transcribe-live-1` | yes | no (bias) | **yes**, the doc example pairs an empty language list with `customVocabulary` (1,000) | yes | ~0.38 (free tier exists) | not stated |
| OpenAI `gpt-transcribe` (upload) | yes | `languages` list | `keywords` and a prompt | no (upload) | 0.27 | no EU named |
| OpenAI `gpt-live-transcribe` | not stated | `languages` list | `keywords` | yes | 1.02 | no EU named |
| ElevenLabs Scribe v3 Live | multilingual mode | not stated | keyterms (100); with auto language not stated | yes | 0.22 + 0.05 | Enterprise only |
| Mistral Voxtral realtime 3 | yes | no | `context_bias`; with auto language not stated | yes | 0.48 | not stated |
| Microsoft Azure Speech | yes, from 4 to 10 candidates | **yes**, a fixed candidate set | phrase list (200), multilingual | yes | not read | yes |
| Microsoft MAI-Transcribe-2 streaming | yes | not stated | no biasing in streaming | yes | not read | not stated |
| Google Chirp 3 | yes (`auto`) | yes, a language set | PhraseSet | yes | ~0.96 | yes |
| Gladia Solaria-3 | yes | expected languages | custom vocabulary | yes | not read | yes |
| xAI Grok Voice Transcribe 2 | not stated | not stated | 100 terms | yes | 0.20 | not stated |
| Cartesia `ink-preview` | not stated | not stated | 500 keyterms | yes | not read | not stated |
| Groq Whisper | yes | no | prompt (224 tokens) | no | 0.04 to 0.11 | not stated |

Measured here: the first seven rows (Speechmatics `melia-1`, Deepgram, Soniox, AssemblyAI,
Gemini, OpenAI upload). The rest have no key here and nothing was signed up for: they are
candidates only.

### Cleanup: fast models

| Model | Host | $/M tokens in / out | Reasoning fully off? |
| --- | --- | --- | --- |
| `openai/gpt-oss-20b` (today) | Groq | 0.17 / 0.36 (the app's catalogue says 0.075 / 0.30: #1032) | no, `low` is the least |
| `openai/gpt-oss-120b` | Groq | 0.33 / 0.71 | no, `low` is the least |
| `qwen/qwen3.8-27b` (preview) | Groq | 0.80 / 4.00 | yes, `none` |
| `gpt-oss-120b` | Cerebras | 0.35 / 0.75 | not stated |
| `qwen-3.8-27b` | Cerebras | 0.99 / 1.49 | yes |
| `claude-haiku-5-5` | Anthropic | 0.10 / 0.50 | yes, thinking disabled |
| `gpt-6-luna` | OpenAI | 0.10 / 0.50 | yes, `none` |
| `gemini-3.1-flash-lite` | Google | 0.25 / 1.50 | no, `minimal` is the least |

Cerebras has no key here: listed, not measured.

## Public benchmarks, next to ours [U]

Our sets are small (107 clips, 22 minutes), so here is what larger public tests say. They are
batch tests on public read or broadcast speech, not dictation, and not the realtime models we
stream.

| Source | Language | Results (WER, lower is better) |
| --- | --- | --- |
| Open ASR Leaderboard paper, v4, 27 March 2026 | Spanish | ElevenLabs Scribe v2 2.33, AssemblyAI Universal-3 Pro 2.34, Speechmatics Enhanced 2.78, Cohere 2.81, Voxtral Small 3.04, Whisper large v3 3.65, Parakeet v3 3.73 |
| Artificial Analysis, speech to text (no date on the page) | English | Scribe v3 1.87, MAI-Transcribe 2.5 1.88, Gemini Transcribe 1 2.14, Grok 2.23, AssemblyAI STT-3.7 2.44, Soniox v6 2.86, GPT Transcribe 3.25, Speechmatics Melia 4.80, Deepgram Nova-3 5.10 |

The live Hugging Face leaderboard (v1.18.1, 7 December) did not load as text, so its current
table is unverified. Both public tests rank Speechmatics Melia and Deepgram Nova-3 below the
leaders in English, which agrees with our English numbers below.

### Cleanup cost per 1,000 dictations (estimate)

| Model | USD per 1,000 dictations |
| --- | --- |
| GPT-6 Luna, Haiku 5.5 | about 0.07 |
| Groq `gpt-oss-20b` | about 0.13 |
| Gemini 3.1 Flash-Lite | about 0.20 |
| Groq `gpt-oss-120b` | about 0.25 |
| Groq `qwen3.8-27b` | about 0.55 |

All are cents a month at the owner's pace; cost does not decide this.

## Spent

About USD 1.00 of the USD 5 cap (speech about 0.85, cleanup about 0.15), estimated from list
prices. Anthropic credits for the judge, apart from the cap: USD 0.95.

## The harness

What this note added, all under `spikes/flowbench` and `crates/hyperme-quality`:

- `flowbench --samples-dir DIR --no-cleanup --speech-json FILE`: any samples folder, speech only,
  one JSON line per clip; `--pipelines`, `--soniox-strict`, and AssemblyAI as a provider.
- `flowbench --score-speech FILE` and `--score-cleanup FILE`: the scores above, per language and
  set, from those files and the folder's `gold.json`.
- `hyperme-quality run --pasted FILE`: writes what was pasted per sample, for scoring.
- `spikes/flowbench/judge/cleanup_judge.py`: the blind judge.

## Sources

All opened on 17 December 2026 unless marked otherwise.

Speech, vendor pages:

- Speechmatics: [models](https://docs.speechmatics.com/speech-to-text/models),
  [languages](https://docs.speechmatics.com/speech-to-text/languages),
  [custom dictionary](https://docs.speechmatics.com/speech-to-text/features/custom-dictionary)
  (realtime `melia-1` rejects `additional_vocab`), [pricing](https://www.speechmatics.com/pricing).
- Deepgram: [keyterm prompting](https://developers.deepgram.com/docs/keyterm),
  [multilingual code-switching](https://developers.deepgram.com/docs/multilingual-code-switching),
  [streaming reference](https://developers.deepgram.com/reference/speech-to-text/listen-streaming),
  [regional endpoints](https://developers.deepgram.com/reference/regional-endpoints),
  [pricing](https://deepgram.com/pricing).
- Soniox: [models](https://docs.soniox.com/stt/models),
  [language hints](https://docs.soniox.com/stt/concepts/language-hints),
  [language restrictions](https://docs.soniox.com/stt/concepts/language-restrictions),
  [context](https://docs.soniox.com/stt/concepts/context),
  [data residency](https://docs.soniox.com/stt/data-residency),
  [pricing](https://soniox.com/pricing).
- AssemblyAI: [streaming WebSocket spec](https://assemblyai.com/docs/streaming/api-spec/streaming-websocket.md),
  [keyterms prompting](https://www.assemblyai.com/docs/streaming/keyterms-prompting),
  [endpoints and data zones](https://assemblyai.com/docs/streaming/endpoints-and-data-zones.md),
  [session errors](https://assemblyai.com/docs/streaming/common-session-errors-and-closures.md),
  [Dictation API](https://www.assemblyai.com/docs/dictation), [pricing](https://www.assemblyai.com/pricing).
- Google: [live transcription](https://aistudio.google.com/docs/live-api/live-transcribe),
  [pricing](https://aistudio.google.com/docs/pricing),
  [Chirp 3](https://docs.cloud.google.com/speech-to-text/v2/docs/chirp_3-model).
- OpenAI: [speech to text](https://developers.openai.com/api/docs/guides/speech-to-text),
  [realtime transcription](https://developers.openai.com/api/docs/guides/realtime-transcription),
  [gpt-transcribe](https://developers.openai.com/api/docs/models/gpt-transcribe),
  [gpt-live-transcribe](https://developers.openai.com/api/docs/models/gpt-live-transcribe),
  [pricing](https://developers.openai.com/api/docs/pricing).
- ElevenLabs: [speech to text](https://elevenlabs.io/docs/capabilities/speech-to-text),
  [realtime reference](https://elevenlabs.io/docs/api-reference/speech-to-text/v-1-speech-to-text-realtime),
  [data residency](https://elevenlabs.io/docs/overview/administration/data-residency),
  [API pricing](https://elevenlabs.io/pricing/api).
- Mistral: [realtime transcription](https://docs.mistral.ai/studio/audio/speech-to-text/transcribe-in-realtime),
  [context bias](https://docs.mistral.ai/studio/audio/speech-to-text/bias-context-and-vocabulary),
  [Voxtral realtime 3](https://docs.mistral.ai/models/voxtral-mini-transcribe-realtime-3-0).
- Microsoft: [language identification](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-identification),
  [phrase lists](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/improve-accuracy-phrase-list),
  [MAI-Transcribe](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/mai-transcribe),
  [pricing](https://azure.microsoft.com/en-us/pricing/details/speech/).
- Gladia: [custom vocabulary](https://docs.gladia.io/chapters/audio-intelligence/custom-vocabulary),
  [pricing](https://www.gladia.io/pricing).
- xAI: [Grok Voice Transcribe 2](https://grok.com/news/grok-voice-transcribe-2).
- Cartesia: [STT models](https://docs.cartesia.ai/build-with-cartesia/stt-models), [pricing](https://cartesia.ai/pricing).
- NVIDIA: [NIM ASR](https://docs.nvidia.com/nim/speech/latest/asr/index.html).
- Groq: [speech to text](https://console.groq.com/docs/speech-to-text).

Public benchmarks:

- Open ASR Leaderboard paper, [arXiv 2510.06961 v4](https://arxiv.org/html/2510.06961v4)
  (version of 27 March 2026). The live leaderboard
  ([Hugging Face space](https://huggingface.co/spaces/hf-audio/open_asr_leaderboard)) did not load
  as text on 17 December, so its current table is unverified.
- [Artificial Analysis, speech to text](https://artificialanalysis.ai/speech-to-text): the page
  shows no date for its run.

Cleanup models:

- Groq: [models and prices](https://console.groq.com/docs/models),
  [reasoning](https://console.groq.com/docs/reasoning),
  [gpt-oss-120b](https://console.groq.com/docs/model/openai/gpt-oss-120b).
- Cerebras: [models](https://inference-docs.cerebras.ai/models/overview),
  [pricing](https://www.cerebras.ai/pricing).
- OpenAI: [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna),
  [pricing](https://developers.openai.com/api/docs/pricing).
- Google: [models](https://aistudio.google.com/docs/models),
  [thinking](https://aistudio.google.com/docs/thinking), [pricing](https://aistudio.google.com/docs/pricing).
- Anthropic: model ids, prices and thinking rules from the Claude API reference bundled with
  Claude Code (models table cached 3 November 2026): Haiku 5.5 $0.10 / $0.50, Opus 5.5 $4 / $20
  per million tokens.
- Third-party speed figures: Artificial Analysis model pages for
  [gpt-oss-20b](https://artificialanalysis.ai/models/gpt-oss-20b/providers),
  [gpt-oss-120b](https://artificialanalysis.ai/models/gpt-oss-120b/providers),
  [Haiku 5.5](https://artificialanalysis.ai/models/claude-haiku-5-5),
  [GPT-6 Luna](https://artificialanalysis.ai/models/gpt-6-luna) [U].
