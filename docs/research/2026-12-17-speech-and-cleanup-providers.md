# Speech and cleanup providers, measured on the owner's clips, 17 December 2026

Theme A, thread 2. The owner wants to choose, with numbers, the speech provider (a word list
together with automatic Spanish or English) and the cleanup model (his complaints: a pause after a
comma becomes a full stop; paragraph breaks go missing). Numbers only are in
[the results](../results/2026-12-17-speech-and-cleanup-providers.md); this note gives the verdict,
what is his to choose, how it was measured and what the vendors say. It follows
[the 30 November note](2026-11-30-speech-providers.md).

Labels: **[M]** measured here on the owner's clips; **[V]** from a vendor page opened on
17 December 2026 (what the vendor *says*); **[U]** a third party, an older reference, or unverified.

Words used below:

- **WER**: the share of words wrong against the owner's corrected text (lower is better).
- **p50 / p90**: the median time, and the time nine dictations in ten beat.
- **Wrong names**: a list word written where it was not said (not a misspelt name).
- **Own voice**: the 79 clips in the owner's voice (p0 and his corrected History dictations,
  gt). The other 28 are machine voices reading invented text whose names are all on the word list.

## Verdict

**Speech [M].** On his own voice the three good streaming providers are level on words, and the
word list decides it on names:

| Own voice, 79 clips | WER | Names right (of 52) | Wrong names | Final text p50 / p90 |
| --- | --- | --- | --- | --- |
| AssemblyAI STT-3.7 realtime, list | 10.2% | 48 | 0 | 206 / 329 ms |
| Soniox `stt-rt-v6`, list | 10.5% | 43 | 2 | 270 / 330 ms |
| Speechmatics `melia-1` (today) | 11.3% | 24 | 1 | 145 / 230 ms |

- AssemblyAI with the word list is the recommendation: as accurate as the others on his voice,
  and twice the names Speechmatics gets. On all 107 clips it leads too (8.4% WER, 98 of 103
  names, "Hyper" kept 13 of 15), but that lead is mostly the machine-voice clips, where every
  name is on the list.
- Soniox is a close second at less than half the price [V: $0.12 against $0.30 an hour]; its list
  sometimes writes a list word that was not said (2 on his voice, 4 on all clips).
- Speechmatics is the fastest of the accurate ones (Deepgram is as fast but twice as wrong), but
  its realtime model takes no word list with automatic language [V], so names stay weak.
- The word list is worth having: on Soniox it lifts names on his voice from 28 to 43 of 52.
- "Hyper" at the start was tested almost only in machine-voice clips (14 of 15), so how often each
  keeps it in his voice is not measured here.
- Google's `gemini-transcribe-live-1` with the list: 10.9% WER and 43 names on his voice
  (76 of 79 clips: it refused 3 for "high demand", and hit the free quota), 457 ms at the median.
- OpenAI's upload is the most accurate on his voice (7.9%) but is not streamed: 666 ms at the
  median and 1.3 s at p90. Deepgram Nova-3 `multi` is the least accurate (21.7%), list or not.
- Language is not a problem: the text came out in the clip's language on 106 to 107 of 107 clips.
  OpenAI's own language label is unreliable (it said "es" on 13 English clips).
- Neither AssemblyAI nor Soniox is a provider in the app today: choosing one means building it.
- Risk: on his AssemblyAI account, sessions run back to back were refused after about five ("Too
  many concurrent sessions"). The harness did not wait for each session's end before opening the
  next, so the cause may be the harness or the account's tier; one session every 12 s worked. Quick
  dictations in a row must be checked before a switch.

**Cleanup [M].** Every model scores better than no cleanup with the blind judge (about +0.6 of 5),
but the judge cannot tell the models apart: every gap between them sits inside its 95% interval.
One sign about today's model: what the owner's app pasted with Groq `gpt-oss-20b` on his 27 judged
corrected dictations scored 2.67 overall, the same as no cleanup, and the lowest on faithful
(2.96). That is rough (his live transcripts, not the replayed ones, and no other model ran on the
same text), but it is the only judged number for today's model.

So the choice rests on time, fallbacks, answering instead of cleaning, and his two complaints. The
same 71 clips for every model (all 55 English, 16 Spanish; Groq stopped at its daily limit), run 1;
time is the cleanup alone, from its start:

| Model, 71 clips | Cleanup p50 / p90 | Fallbacks (1.5 s deadline) | Far longer than gold | Comma became full stop (of about 130) | Breaks in place (of 8) / elsewhere |
| --- | --- | --- | --- | --- | --- |
| No cleanup | n/a | n/a | n/a | 9 | 0 / 0 |
| Groq `gpt-oss-20b` (today) | 320 / 550 ms | 0 | text not kept | text not kept | text not kept |
| Groq `qwen3.8-27b` | 267 / 484 ms | 1 | 0 | 5 | 1 / 2 |
| Groq `gpt-oss-120b` | 403 / 1141 ms | 5 | 0 | 7 | 1 / 2 |
| GPT-6 Luna | 613 / 1503 ms | 13 | 0 | 5 | 0 / 2 |
| Haiku 5.5 | 682 / 983 ms | 3 | 0 | 6 | 1 / 3 |
| Gemini 3.1 Flash-Lite | 635 / 1367 ms | 6 | 0 | 7 | 4 / 7 |

On all 107 clips (16 breaks, all in the long set), across their runs: Luna 14 to 24 fallbacks,
Haiku 1 to 6, Flash-Lite 4 to 9; Flash-Lite puts 8 of 16 breaks in place (others 0 or 1) and
12 to 15 elsewhere; commas that became full stops: raw 15 of 214, the models 11 to 15.

- **Fastest and steadiest:** Qwen 3.8 27B on Groq. With speech added (key release to cleaned
  text, the 800 ms budget), roughly: AssemblyAI plus Qwen about 210 + 270 ms at the median and
  330 + 480 ms at p90, so at the edge of the budget at p90; Speechmatics plus today's 20b about
  145 + 320 and 230 + 550 ms. These are sums of two separate measurements, not measured end to end.
- **Paragraph breaks:** only Gemini Flash-Lite puts them in, and half land in the right place; it
  puts more in the wrong places. No model does this well.
- **Full stop after a comma:** Speechmatics writes a full stop at about 7% of the commas in his
  gold text, and the models fix only a few of them. The generated comma pauses of the long set
  rarely produced one (2 of 23), so the complaint shows in his voice, not in machine voices. Why
  the models keep them (the prompt, or the model) is not tested here.
- **Haiku 5.5** sometimes answers the dictation ("I can't send messages…", read in the texts)
  instead of cleaning it: 2, 2 and 5 clips in its three runs; no other model did.
- **GPT-6 Luna** misses the deadline on 13 to 22% of dictations, so the raw text is pasted.
- The deadline is counted from the cleanup's start, not from key release, so a slower speech
  provider does not add cleanup fallbacks. Every fallback above was a missed deadline, not an
  error (Groq's 429s are left out).

**Groq limits [M].** The Groq account the app uses allows **10 requests a minute and 100 a day per
model** (read from its 429 replies). The replays used up `gpt-oss-20b`'s day, so the owner's app
fell back to raw text for a while on 17 December; on a heavy day of his own it would do the same.
Any Groq model, today's included, needs a higher Groq tier or a second provider as fallback.

## What the owner chooses

1. **Speech:** stay on Speechmatics (fast, weak on names), or build AssemblyAI (twice the names on
   his voice, $0.30 an hour [V], its back-to-back session limit to check first), or Soniox (close
   second, $0.12 an hour [V]). Recommendation: AssemblyAI, after a check of dictations a few
   seconds apart.
2. **Cleanup model:** Qwen 3.8 27B on Groq for speed (a preview model [V], on the same Groq
   account limits; its numbers lean English, with 16 Spanish clips). No model is better on
   quality by the judge; Flash-Lite alone adds paragraph breaks, half of them right. Recommendation:
   Qwen on Groq, checked on more Spanish dictations once the Groq limit is raised; the comma full
   stops and paragraph breaks need their own work, which no model choice solves.
3. **Groq plan:** raise the Groq tier (the paid Developer tier [V]) so 100 a day is not a ceiling,
   or keep a fallback provider. This is needed whatever the cleanup choice, as long as Groq is used.

## The bias of the judge, stated plainly

The judge is a Claude model (Opus 5.5) and one candidate is a Claude model (Haiku 5.5); a judge
may favour text like its own. Against that:

- the judge never saw a model name: candidates were shuffled per clip and called "Text 1", "Text
  2"…, identical texts scored once;
- it scored against the owner's own gold text, his corrected dictations where they exist, on a
  fixed rubric of five criteria;
- the measured counts (edits, full stops, breaks, fallbacks, long outputs) need no judge at all.

The raw transcript was a candidate too, as an anchor, but it was not blind: the judge was shown
the raw transcript, so it could tell which candidate was unchanged. Haiku came out no better than
the others (3.38 overall against 3.48 to 3.52), so there is no sign of the bias here, but the
test cannot rule it out. The judge ran once, at effort low. Its "paragraphs" score sits near 5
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
(pipeline A) for accuracy only. Scores, per language and per set:

- **WER**: word errors per word of the gold text, lowercased, punctuation and fillers dropped.
- **Edits/100**: character edits per 100 characters, case and punctuation counted.
- **Names right**: list terms in the gold text that the transcript has (103 in all, 52 in his
  voice). **Wrong names**: list terms in the transcript that the gold text does not have.
- **Hyper kept**: "Hyper" in the first three words where the gold starts with it (15 clips).
- **Wrong language**: the text's detected language is not the clip's.

**Cleanup.** The Speechmatics transcripts of the same run, replayed through the app's own engine
and prompt (`hyperme-quality run --reuse-raw`, prompt `v5`, the app's 1.5 s deadline, the same
dictionary), one config per model that differs from the owner's only in `[cleanup]`. Time is the
cleanup alone (`stt_ms` is 0 in a replay). Scores against the gold text: zero-edit, edits per 100
characters (mean and median), **far longer than gold** (over 1.5 times the gold's length and 40
characters longer; a length test, read by hand: the long Haiku outputs were answers), sentence
ends and paragraph breaks by count, fillers left, fallbacks (the raw text pasted). **Where they
land** (`spikes/flowbench/judge/positions.py`): the pasted text is aligned with the gold word by
word, and each gold comma that became a sentence end, and each gold break with a break at the
same place, is counted; breaks where the gold has none are "elsewhere".

**Blind judge.** Claude Opus 5.5 (effort low) scored each cleanup from 1 to 5 on faithful,
sentences, paragraphs, clean and overall, against the owner's gold text, with the raw transcript
shown. Candidates were shuffled per sample and named only "Text 1", "Text 2"…; identical texts
were scored once. The raw transcript with no cleanup was a candidate too, as an anchor.

**Caveats.**

- 107 clips, of which 79 are in the owner's voice (29 his real dictations); gen and long are
  machine voices reading invented text, and their names are all in the list, which favours the
  word list. The verdict gives his-voice numbers; the results show each set apart.
- One run per speech provider. Cleanup: three runs for Luna and Haiku (they vary: Haiku's mean
  edits ran 15.0, 16.2 and 31.4), two for Flash-Lite, one for Groq.
- Groq covers 71 clips because of its daily limit; those 71 are all the English clips and the
  first 16 Spanish ones, so its numbers lean English. Tables on the same 71 clips are given.
- The `gpt-oss-20b` replay was stopped to give the owner's app its quota back, so today's model
  has times but no scored texts. What his app pasted for 27 of the 29 corrected dictations (the
  app's history has no `gpt-oss-20b` text for the other 2) was judged
  instead; those came from his own live transcripts, not the replayed ones, so the comparison is
  rough.
- AssemblyAI (76 of 107 clips) and Gemini (77 of 104) ran one clip per process because of the account
  limits above; their times are still from release to final text.
- Prices are list prices; the cost per 1,000 dictations below assumes about 430 input tokens and
  100 output tokens a dictation, reasoning included, for every model (the `v5` prompt, the
  dictionary and a 170-character text).
- The bootstrap intervals were computed by hand from the judge's per-clip scores (4,000
  resamples, paired by clip); the script is not committed.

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
table is unverified. Artificial Analysis ranks Speechmatics Melia and Deepgram Nova-3 below the
leaders in English; in our English clips Deepgram is last and Speechmatics middling (results,
by language).

### Cleanup cost per 1,000 dictations (estimate)

| Model | USD per 1,000 dictations |
| --- | --- |
| GPT-6 Luna, Haiku 5.5 | about 0.09 |
| Groq `gpt-oss-20b` | about 0.11 |
| Groq `gpt-oss-120b` | about 0.21 |
| Gemini 3.1 Flash-Lite | about 0.26 |
| Groq `qwen3.8-27b` | about 0.74 |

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
  per million tokens. [U]: an older reference, not a page opened on 17 December.
- Third-party speed figures: Artificial Analysis model pages for
  [gpt-oss-20b](https://artificialanalysis.ai/models/gpt-oss-20b/providers),
  [gpt-oss-120b](https://artificialanalysis.ai/models/gpt-oss-120b/providers),
  [Haiku 5.5](https://artificialanalysis.ai/models/claude-haiku-5-5),
  [GPT-6 Luna](https://artificialanalysis.ai/models/gpt-6-luna) [U].
