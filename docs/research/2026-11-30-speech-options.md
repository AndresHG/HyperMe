# Speech-to-text beyond Speechmatics, 30 November 2026

Research for the owner's question of 30 November 2026: Speechmatics' quality and cost, which other
hosted models to put in the benchmark, local models, training our own model, and whether Wispr
Flow could run underneath. A research track run in parallel, outside any version (owner, 30 November 2026); the
fine-tune and local items go to Later (#261). No code was changed.

## 1. Summary

- **Where we stand.** On the owner's 50 samples, our pipeline (Speechmatics `melia-1` EU, then Groq
  cleanup `v3`) needed 7.6 edits per 100 characters against Wispr Flow's 11.6, and was faster
  (444 ms median against Wispr's own 529 ms) ([wispr comparison](../results/2026-11-26-wispr-comparison.md)).
  The gap is **names**: Wispr got 4 of 7 internal names right, we got 0, because `melia-1` with
  `language: multi` refuses `additional_vocab`. That comparison is now stale: Wispr shipped
  **Canto-2** on 23 November 2026 and must be measured again.
- **Cost is not the problem.** At 30 minutes of dictation a working day (11 h a month),
  Speechmatics costs about USD 4.40 a month at our catalogue's USD 0.40/h. Soniox would be
  about USD 1.30.
- **Add two providers to the harness:** Soniox `stt-rt-v6` and AssemblyAI `3.7-Realtime`. Both
  stream, detect Spanish and English in one model, and take custom terms in streaming, which is
  what the names gate needs. ElevenLabs Scribe realtime is the third candidate.
- **Do not train a model from scratch.** It is out of reach. A LoRA fine-tune of Whisper on the
  owner's voice is feasible on a Mac, but only pays off with local dictation (Later) and with
  about 1 to 3 hours of verbatim-labelled audio, which we do not have yet.
- **Wispr Flow underneath: technically there is an API, practically no.** It is enterprise-only by
  approval, unpriced, a competitor's service, and its terms forbid using its output to train models.

## 2. Hosted speech: candidates

Prices per audio hour, USD. Latency is time to the final segment, median / p95, from the Pipecat
benchmark as published by Soniox (vendor-run, November 2026). WER is semantic WER from the same
run: compare within the column only. All figures are from vendor-authored pages; our own harness
is the only measure that counts.

| Provider, model | Streams | Real-time $/h | Latency ms | Semantic WER | es + en in one stream | Custom terms in streaming | Source |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Speechmatics** `melia-1` (today) | yes | 0.40 (our catalogue, 26 Nov); 0.20 per AssemblyAI's page (17 Nov), to check | 369 / 438 (`linden-1`) | 1.11% | yes | **no** with `multi` (refused, our run) | [1], [2], our results |
| **Soniox** `stt-rt-v6` | yes | **0.12** | **266 / 324** | **0.74%** | yes, 60+ languages in one model | yes | [2], [3] |
| **AssemblyAI** `3.7-Realtime` | yes | 0.30 (keyterms included, up to 100) | 307 / 401 (`universal-3-6-pro`) | 0.89% | yes, auto-detect and code-switching | yes | [1], [2] |
| ElevenLabs Scribe v2 / v3 realtime | yes | 0.22 to 0.39 (sources disagree) | 281 / 348 | 3.05% | yes, 90+ languages | yes, keyterms | [1], [2], [3] |
| Deepgram Nova-3 multilingual | yes | 0.29 to 0.75 | 247 / 298 | 1.32% | yes | yes, paid add-on | [1], [2]; **our run 11 failed: language right on 36 of 38** |
| Cartesia `ink-2` | yes | 0.43 | 299 / 328, p99 1584 | 1.14% | not stated | not stated | [2] |
| Google `gemini-3.5-transcribe-live` | yes | 0.54 | 458 / 532 | 1.93% | not stated | not stated | [2] |
| Mistral Voxtral Mini realtime | yes | not stated | 525 / 973 | 4.49% | yes | not stated | [2] |
| OpenAI `gpt-live-transcribe` | yes | 1.02 | 740 / 878 | 2.41% | yes | prompt only | [2]; **our run 13 failed the speed gate** |
| Groq `whisper-large-v3-turbo` | **no**, upload after release | **0.04** | 216x real time | | yes | prompt only | [4] |
| Aqua Avalon | no, batch | 0.39 | | | yes | prompt | [3] |

Spanish specifically: Wispr's own Canto-2 table (its internal Spanish dictations) gives Canto-2
5.9%, **Soniox v6 5.9%**, Deepgram Nova-3 6.5%, OpenAI 7.5%, AssemblyAI 8.6% [5]. Soniox ties
Wispr's new model on Wispr's own Spanish data.

**Recommendation for the harness.** Soniox first (cheapest, fastest, best on both vendor tables
and on Wispr's Spanish table), AssemblyAI second (keyterms included, strong English). ElevenLabs
third if either fails. Deepgram and OpenAI were already measured and failed. Groq Whisper is worth
one cheap run as an upload pipeline (A) and as a possible fallback, since a 10 s clip at 216x is
short work, but it adds an upload after release.

Each needs a streaming client behind the speech trait (`crates/hyperme-providers`, like
`speechmatics.rs`) and an entry in `default-providers.toml`; the harness then runs it with
`--config`. Check each provider's current docs before coding (CLAUDE.md working rules).

## 3. Local models on Apple Silicon

Already measured on the 50 samples ([local meetings](../results/2026-11-26-local-meetings.md)), WER:

| Engine | es | en | Load |
| --- | --- | --- | --- |
| Wispr Flow's speech engine (Canto-1 era), reference | 13.4% | 10.8% | |
| Whisper large-v3-turbo (MLX) | 14.6% | 12.2% | GPU 86%, 1.3 GB |
| Parakeet TDT 0.6B v3 (MLX) | 14.1% | 19.2% | switches to English on long Spanish |
| Apple SpeechAnalyzer | 15.2% | 14.6% | Neural Engine, near zero |

Local is close to the hosted engines but not better, loads the GPU, and is a Later item by the
owner's decision (dictation stays on cloud speech in version 1). Parakeet on the Neural Engine
through FluidAudio (Apache-2.0, CoreML) is the light option to recheck when #261 starts.

## 4. Training our own model

**How Wispr does it** (from its own posts [5], [6]): Canto "starts from a model pretrained on
millions of hours of speech and text", then supervised fine-tuning and reinforcement learning
(GRPO, with an entity-aware reward). Canto-2 is "10 times larger than Canto-1", trained on a
broader mix including "multilingual examples from our data flywheel": corrections from users who
opted into data sharing. At runtime the model gets the user's dictionary and is trained to use a
term only when it is said: hard-term recall 69.2% for Canto-2 against 41.2% for Canto-1. Their
posts describe no separate LLM cleanup step, though the product's output is formatted text.

**From scratch: not viable.** It needs a pretrained base on millions of hours and a flywheel of
corrections from many users. We have one speaker.

**Fine-tune: feasible, not yet worth it.**

- Method: LoRA on Whisper large-v3 or large-v3-turbo. Full fine-tuning of turbo needs 40+ GB of
  memory [7]; LoRA fits a Mac. One study ran it on a Mac Studio M4 Max, 64 GB: one speaker, 3 h 22 min
  of audio, WER 30.4% to 12.4% on large-v3 [8]. That speaker has dysarthria, so the gain is far
  larger than a typical voice would see. A guide claims 30 to 60% fewer errors on domain terms
  with 1 to 3 hours [7] (not measured there).
- Data we have: the 50 gold samples (about 7.6 minutes) plus the samples the owner keeps from
  History (spec 267). We would need about 1 to 3 hours: 400 to 1,000 dictations of about 10 s.
- Labels: a speech model learns from **verbatim** text (what was said, fillers and all). Our gold
  texts are what should be pasted, with fillers and false starts removed. They are good for
  scoring the pipeline, wrong as ASR training targets. Samples would need a verbatim field.
- What it buys: a model of the owner's voice and names. But it serves only the owner, means local
  inference (GPU load) or hosting it ourselves, and every other user of an open-source app would
  have to train their own. Runtime custom terms (section 2) aim at the same names problem with
  none of that.
- Never use Wispr Flow output as training labels: its terms forbid it (section 5).

Verdict: keep collecting samples, since they are the evaluation set either way. Revisit a LoRA
fine-tune as an experiment with Later (#261) once there is at least an hour of verbatim samples
and the hosted providers with custom terms have been measured.

## 5. Wispr Flow underneath

- **There is an API** (the "Voice Interface API": WebSocket and REST, 16 kHz PCM, 100+ languages).
  It returns Wispr's cleaned text, and takes the app, a dictionary, the text box contents, even a
  screenshot [9].
- **Access is closed:** "Flow API is only available by exclusive access. Your organization must be
  approved by the Flow team". Billed by usage tokens under a contract; no public price [9].
- **Consumer terms** (updated 19 August 2026) forbid access "by any means other than our publicly
  supported interfaces", reverse engineering, and using "the AI Features or any Output to develop,
  train or improve any AI or machine learning models" [10]. Driving the desktop app as a backend is
  out; our benchmark only measures it, which those clauses do not name.
- For HyperMe it would mean a competitor's service as our core, every user needing an approved
  Wispr account, and their cleanup replacing ours. Not recommended, even as an option.

## 6. Next steps

Decided by the owner on 30 November 2026: add **Soniox**, **AssemblyAI** and **Groq Whisper**
(already a provider for cleanup, and cheap) to the harness, as a parallel research track tied to
no version. The fine-tune and local models stay in Later (#261).

1. Re-run the Wispr Flow comparison with Canto-2 on the 50 samples.
2. Soniox `stt-rt-v6` streaming client and catalogue entry; harness run with the names as custom terms.
3. AssemblyAI `3.7-Realtime` the same.
4. Groq `whisper-large-v3-turbo` as an upload after release (pipeline A), with the names in the prompt.
5. Check Speechmatics' current price (USD 0.40 or 0.20) and whether a newer model takes vocabulary with `multi`.
6. Results to `docs/results/`, then pick the default and the fallback from the numbers.

## Sources

1. AssemblyAI, speech-to-text API pricing guide, 18 November 2026 (vendor): https://www.assemblyai.com/blog/speech-to-text-api-pricing
2. Soniox, pricing comparison and benchmarks (Pipecat STT benchmark), September to November 2026 (vendor): https://soniox.com/compare/stt/pricing, https://soniox.com/benchmarks
3. Aqua Voice, best speech-to-text APIs, 28 October 2026 (vendor): https://aquavoice.com/blog/best-speech-to-text-api
4. Groq, `whisper-large-v3-turbo`: https://console.groq.com/docs/model/whisper-large-v3-turbo
5. Wispr Flow, Canto-2, 23 November 2026: https://wisprflow.ai/canto-2
6. Wispr Flow, Canto, 17 September 2026: https://wisprflow.ai/canto
7. Botmonster, fine-tune Whisper for domain speech: https://botmonster.com/ai/fine-tune-whisper-domain-specific-speech-recognition/
8. Condado and Lobo, DIY customized speech recognition, arXiv 2611.11327: https://arxiv.org/pdf/2611.11327
9. Wispr Flow API docs: https://api-docs.wisprflow.ai/
10. Wispr Flow terms of service: https://wisprflow.ai/terms-of-service
