# Cleaning text while the user speaks

Research of 1 December 2026 for [#220](https://github.com/AndresHG/hyperme/issues/220), a 0.3
research thread in [RELEASES.md](../RELEASES.md). The question: should HyperMe clean finished
sentences during a long dictation, so that key release to cleaned text stays under the 800 ms
budget for long dictations too?

## Recommendation: not yet

Do not build cleanup during speech for 0.3. Make two small changes now instead (below), and come
back to it when one of the triggers at the end of this section fires.

The numbers behind this:

- **Long dictations are rare.** Of the 95 dictations pasted by the owner's installed app between
  27 and 30 November 2026, 4 (4%) were longer than 60 s and 16 (17%) longer than 30 s. The app
  stops a dictation at 120 s (`max_length_s`), so no dictation can be much worse than the worst
  one seen.
- **Length costs about 6 ms per second of speech.** Release to text grows by 6.3 ms for each
  second of audio in the app's traces, consistent with Phase 0's run 12 (weak fit, r 0.23). Up to
  60 s the length adds at most about 400 ms, and the median of every band up to 60 s stays under
  800 ms.
- **3 of the 4 over 60 s miss the budget (median 1237 ms); most misses (14 of 17) are shorter
  dictations.** The 4 dictations over 60 s took 796, 1180, 1294 and 1634 ms. That is the problem
  #220 describes, and it is real, but it touches about 1 dictation in 30.
- **The tail at short lengths is a bigger problem than length.** Dictations of 10 to 20 s had a
  90th percentile of 1253 ms; 14 of the 17 dictations over 800 ms were shorter than 60 s. Cleanup
  during speech does not help those: their time goes to the network and the model's first token,
  not to the length of the text.
- **Cleanup during speech touches the most fragile path in the app.** It needs a new event stream
  out of the speech session, a second state machine running while the user still talks, and
  cleanup by pieces, which breaks the `v5` list and paragraph rule and self-corrections across
  sentences (section 5). The saving, about 0.5 to 0.9 s, lands on 4% of dictations.
- **Money is not the issue.** Cleaning sentence by sentence costs at most about USD 0.0003 more for a 2 min
  dictation (section 6).

**Do now (each size S):**

1. **A deadline that grows with length.** Cleanup has a fixed 1500 ms deadline, after which the raw
   transcript is pasted. The 120 s dictation's cleanup took 1058 ms and the 85 s one 1070 ms: a
   slower network on a long dictation pastes raw text, which loses more than it saves. The voice
   edit section of the config (`[edit]`) already has `deadline_ms_per_100_words` and
   `deadline_max_ms`; the dictation cleanup
   should get the same (for example 1500 ms plus 250 ms per 100 words over 100).
2. **Release to text by length in Diagnostics.** The trace store already keeps the capture length,
   the speech and cleanup times and the word count. A line "over 60 s: n, median, p90" makes the
   trigger below visible without a research session.

**Come back to it when any of these holds:**

- more than 10% of dictations are over 60 s, over at least two weeks;
- the length limit goes past 120 s (hands-free mode with no limit, or meetings-style dictation);
- the median over 60 s is above 1200 ms after the deadline change;
- the speech provider changes to one whose final arrives later as length grows.

When it does, build the cheaper design first: **clean the finished transcript in parallel pieces at
release** (design B in section 4), and only then, if needed, cleanup during speech (design C).

## 1. How latency grows with length today

### Sources

| Source | What | n | Lengths |
| --- | --- | --- | --- |
| The app's trace store (spec 182), owner's Mac | Real dictations, 27 to 30 November 2026, Speechmatics `melia-1`, Groq `openai/gpt-oss-20b`, level `light` (`v5`). Read for span times and word counts only; no text left the store | 91 with cleanup (95 pasted, 4 short) | 1 to 120 s, median 7.3 s |
| Phase 0 run 12 ([full benchmark](../results/2026-11-25-full-benchmark.md)) | flowbench, wired, the 50 samples, prompt `v1` | 50 | 4.6 to 33.1 s |

Release is the end of the `capture` span; text is the end of `insert` (pasted). That is a few ms
later than the app's own `total_ms`, which ends at the start of `insert`
(`crates/hyperme-core/src/trace.rs:524`). Machine: MacBook Pro
M1 Pro, 16 GB, macOS 26.6.2. The app's dictations were on whatever network the owner had; run 12
was wired.

### By length band (app traces)

Milliseconds from key release, median / 90th percentile.

| Audio | n | Words, median | Speech | Cleanup | Release to text | Over 800 ms |
| --- | --- | --- | --- | --- | --- | --- |
| under 10 s | 52 | 9 | 190 | 318 | 544 / 723 | 3 |
| 10 to 20 s | 16 | 44 | 292 | 406 | 709 / 1253 | 5 |
| 20 to 30 s | 7 | 59 | 256 | 523 | 724 / 974 | 3 |
| 30 to 60 s | 12 | 109 | 254 | 374 | 619 / 913 | 3 |
| over 60 s | 4 | 237 | 282 | 955 | 1237 / 1634 | 3 |
| All | 91 | 17 | 209 | 371 | 599 / 929 | 17 |

The four longest: 120 s (246 words) 1634 ms, 107 s (264 words) 1180 ms, 95 s (227 words) 796 ms,
85 s (193 words) 1294 ms. One of the 91 fell back to the raw transcript.

### Linear fit

| Source | Measure | Fixed part | Per second of audio | Per word | r |
| --- | --- | --- | --- | --- | --- |
| App traces | release to text | 532 ms | 6.3 ms | 2.6 ms | 0.57 |
| App traces | cleanup | 308 ms | 4.7 ms | 1.95 ms | 0.54 |
| App traces | speech (final transcript) | 216 ms | 1.6 ms | 0.67 ms | 0.35 |
| Run 12 (stage log, n 50; weak fit) | release to text | 382 ms | 6.3 ms | 2.3 ms | 0.23 |

The owner speaks about 2.6 words a second. Most of the growth is cleanup: the model writes back the
whole text, about 1.3 output tokens a word, and output time scales with it. Groq states "1000+ t/s"
for `gpt-oss-20b` ([launch post](https://groq.com/blog/day-zero-support-for-openai-open-models),
August 2025); the fit gives about 500 to 650 tokens a second end to end, which includes the prompt
and reasoning tokens. Speech grows a little too, since the final words wait for
`ForceEndOfUtterance`.

From the fit, the 800 ms budget is met up to about 40 s on the fit and missed past about 60 s:
910 ms at 60 s and about 1290 ms at 120 s, close to the 1237 ms median seen.

### Not measured, and why

No new measurement was run. A flowbench or `hyperme-quality` run needs the owner's Speechmatics and
Groq keys, and the samples to answer the quality question (section 5) must be long, which the 50
Phase 0 samples are not (only one is over 20 s). See "For the coordinator".

## 2. What Speechmatics gives

Read on 1 December 2026; none of these pages shows a date.

- **Finals arrive during the session.** `AddTranscript` "contains the final transcript of a part of
  the audio", and the session flow shows it sent repeatedly while audio streams, before
  `EndOfStream` ([API reference](https://docs.speechmatics.com/api-ref/realtime-transcription-websocket)).
  HyperMe already receives them: `Collector` in
  [speechmatics.rs](../../crates/hyperme-providers/src/speechmatics.rs) appends each one and hands
  over the whole text only at the forced end of utterance. So no partials are needed: finished
  sentences are on the Mac before release today, and only the plumbing to use them is missing.
- **Finals lag speech by `max_delay`.** Range 0.7 to 4 s, **default 4**; the docs recommend 2.0 for
  most uses (about 1% accuracy loss against batch) and 0.7 to 1.5 for voice agents (under 5%)
  ([output page](https://docs.speechmatics.com/speech-to-text/realtime/output)). HyperMe sends no
  `max_delay`, so the last few seconds before release are always cleaned after release. With
  `max_delay_mode` `flexible` (the default) a final may wait longer while a number or date is said.
- **Partials** (`AddPartialTranscript`, off by default with `enable_partials`) change until their
  final and are "usually 10-25% lower" in accuracy, punctuation and capitals included. Cleaning
  partials would clean text that later changes; finals are the right input.
- **Finals are not said to be revised.** The docs say only that partials change until the final.
- **No sentence boundaries.** Finals carry words and punctuation; nothing marks a sentence end.
  A segmenter has to cut at `.`, `?` or `!` (and `¿`/`¡` attach to the next word, which `Collector`
  already handles).
- **`melia-1` has no silence-based end of utterance.** `end_of_utterance_silence_trigger` is for
  Enhanced and Standard only; `melia-1` rejects it and expects `ForceEndOfUtterance`
  ([turn detection](https://docs.speechmatics.com/speech-to-text/realtime/turn-detection)). That is
  what HyperMe does at release, and it means pauses cannot be used as cut points from the server.

## 3. How others do it

- **Wispr Flow** (closed). Its budget is "within 700ms of when they stop speaking", split as speech
  under 200 ms, LLM under 200 ms and network under 200 ms
  ([Technical challenges](https://wisprflow.ai/research/technical-challenges), 26 September 2025).
  That frames cleanup as work after the stop; the page does not say so outright. Its help centre
  says "a long dictation can finish in several parts, each with its own processing time"
  ([accuracy and limitations](https://docs.wisprflow.ai/articles/4048537120-what-to-expect-from-flow-accuracy-and-known-limitations),
  "last updated 6 days ago" on 1 December 2026). Whether those parts are cleaned during speech,
  in parallel after release, or in sequence is **unverified**; no public source says.
  Our own measure on the 50 short samples: Wispr's `e2eLatency` 529 / 680 ms
  ([comparison](../results/2026-11-26-wispr-comparison.md)), length effect not measured.
- **AssemblyAI** describes dictation cleanup as "a second pass that runs after speech recognition"
  on complete audio ([Inside dictation cleanup](https://www.assemblyai.com/blog/dictation-cleanup),
  18 November 2026). **Blurt**, its MIT reference app, makes "one HTTP request per utterance" after
  key-up and sends recordings past a 120 s cap to the batch endpoint
  ([README](https://github.com/AssemblyAI/blurt), read 1 December 2026).
- **Open-source apps.** None of those checked cleans with a language model during speech. Handy
  streams local speech but has no cloud cleanup ([FIELD.md](../FIELD.md)); OpenWispr, Calliop and
  MacParakeet clean after the stop, by their READMEs; FluidVoice (GPL-3.0, ideas only) shows words
  live but does not say how its rewrite runs. Search on 1 December 2026; the sources were READMEs,
  not code, so this is **unverified** beyond what they state.

So no product or project we can check does what #220 proposes. That is not proof it is wrong, but
there is no design to borrow either.

## 4. Designs

| | Design | Release to text at 120 s (estimate) | What changes | Quality risk |
| --- | --- | --- | --- | --- |
| A | Today, plus a deadline that grows with length | about 1.2 to 1.6 s, never raw | One config field and its use | None |
| B | Clean the finished transcript in parallel pieces at release | about 0.7 to 0.9 s | `clean` only: split, call k times at once, join | Seams between pieces |
| C | Clean finished sentences during speech, the tail at release | about 0.6 to 0.7 s | Speech trait, engine state machine, cleanup, cancel, voice commands | Seams, plus text cleaned before the speaker corrects it |

Estimates: B is speech (about 280 ms) plus the slowest of k pieces of about 50 words (300 to 450 ms;
the slowest of several parallel calls is worse than the median of one). C is speech plus the tail
since the last committed piece, at least the last `max_delay` seconds: about 10 to 40 words, 300 to
400 ms. These are reasoned from the fit, not measured.

B gets most of C's gain with a fraction of its risk: no new events from the speech session, no work
while the user talks, nothing to throw away on cancel (19 of 175 traced dictations were cancelled),
and it can be measured as a cleanup-only replay on stored transcripts.

## 5. What cleaning in pieces costs in quality

Shared by B and C; C adds the last point.

- **Lists and paragraphs.** `light` uses `v5`, whose formatting rule turns "three or more items" into
  a lead-in and a list, and a topic change into a paragraph. A list spoken across sentences
  ("first … second … and third …") lands in two or three pieces; no piece sees three items. Mitigation:
  never cut a piece while a list cue (`FORMAT_CUES` in
  [cleanup.rs](../../crates/hyperme-providers/src/cleanup.rs)) is open, and leave paragraph breaks to
  the seams (a seam is a natural paragraph break, which may be wrong).
- **Self-corrections across a sentence end.** "We meet on Monday. No, sorry, Tuesday." The `v3` rule
  "keep only the correction" needs both sentences. Mitigation: give each piece the previous piece's
  cleaned text as read-only context, and do not cut after a sentence that starts with a correction
  word. In C, a correction can also come after a piece was already cleaned, which then cannot be
  undone without cleaning it again.
- **Dictionary.** Substitution runs on the raw transcript before cleanup and is per word, so it is
  unaffected. The dictionary line in the prompt is repeated per piece: correct, but more tokens.
- **Tone and app style.** `AppStyle::finish` runs on the joined text, so it is unaffected if it
  stays after the join. The app line goes into every piece's prompt.
- **Language.** One language per dictation (CLAUDE.md), detected once; every piece gets the same
  hint, so a short piece cannot flip it.
- **Voice commands.** The router reads the whole transcript ("Hyper, …" at the start). In C, a piece
  cleaned before the router decides would be wasted or, worse, pasted. In B the router runs first,
  as today.
- **Short pieces.** Under 4 words skips cleanup today (R-13). Pieces must be cut by sentence and
  joined to at least about 30 words, or they gain nothing and lose context.

How large these losses are is the open question, and only a replay answers it (below).

## 6. What it costs in money

Groq `openai/gpt-oss-20b` lists at USD 0.075 per million input tokens and 0.30 per million output
tokens (third-party roundups citing GroqCloud, October 2026; the launch price was 0.10 and 0.50; to
be checked on [groq.com/pricing](https://groq.com/pricing) before any decision).

| Case | Calls | Input tokens | Output tokens | Cost |
| --- | --- | --- | --- | --- |
| 120 s dictation today | 1 | about 500 prompt + 330 text = 830 | about 330 | USD 0.00016 |
| Same, 8 pieces with context | 8 | 8 × 500 + 330 + 8 × 60 context = 4,810 | about 330 | USD 0.00046 |

About USD 0.0003 more per long dictation with 8 pieces, an upper bound: with the cap of 4 pieces
below (2,570 input tokens) it is about USD 0.0001 more. Either way it is a few cents a month at 4%
long dictations, and money does not decide this. **Rate limits** might: on 27 November, replays at
1000 ms between samples hit Groq's free-tier rate limit, and "about a third of the Spanish samples
fell back to the raw text" ([cleanup levels](../results/2026-11-27-cleanup-levels.md)). B sends up
to 4 calls in the same second. A user on the free tier could see 429s and a raw paste; B must fall
back per piece, and cap the pieces at 4.

## 7. Risks to the dictation path (design C)

- **Trait change.** `LiveSession::finish` returns one `Transcript`. C needs finals as they arrive,
  so every speech provider (Speechmatics, the OpenAI realtime fallback, the local one) gets a new
  stream of segments, and the fallback switch mid-dictation must restart the pieces.
- **Two clocks in the engine.** Cleanup calls in flight while capture still runs; at release the
  engine waits on the tail and every earlier piece, with one deadline over all of them. Cancel,
  Retry and a dropped connection each have to discard or finish pieces correctly. The review rules
  ask two reviews for engine code; this is the code that broke dictation in the past.
- **Audio-history and Retry.** A retried dictation replays the stored audio through speech, then
  cleanup: it would have to take the same path, or use B.
- **Partial work billed.** Pieces cleaned for a dictation that is then cancelled or turned into a
  voice command are paid for and thrown away.
- **Quota.** The Speechmatics session itself is unchanged, so its concurrent-session quota is not
  touched.

## 8. If it is built: slices and a spec outline

Size L (it changes the engine), so a spec with AC-n first. Do B, measure, and only then decide on C.

**Before any code: the measurement (owner's keys, see below).**

**Design B slices**

1. A sentence splitter for transcripts (pure function, tests on Spanish and English punctuation,
   `¿…?`, numbers like `3.5`, abbreviations), joining to pieces of 30 to 80 words, never cutting
   inside an open list cue or after a correction word.
2. `clean` cuts dictations over a threshold (for example 120 words) into at most 4 pieces, cleans them
   at once with the previous piece's raw text as context, joins with a space or a paragraph break,
   then runs the app style once. Each piece falls back to its own raw text on error or deadline.
3. Trace fields: pieces, slowest piece, fallbacks per piece; Diagnostics shows them.
4. A `[cleanup] parallel_from_words` setting (off by default until the replay passes, then on).

**Spec outline (B)**

- Problem and numbers (sections 1 and 4 here).
- R-n: when a dictation is split; how pieces are cut; context given to each; join; deadline per
  piece and overall; fallback per piece; trace fields; free-tier rate limits.
- AC-n: release to text over 60 s at or under 900 ms median on the long replay set; edits per 100
  characters on the long set no worse than one call by more than 0.3 (the noise seen on 27
  November was 0.2); lists of three items spoken across sentences still formatted; no change for
  dictations under the threshold (all 50 Phase 0 samples score as today).
- Non-goals: cleanup during speech (design C), partials, streaming text into the field.

**Design C, later, if B is not enough:** a `segments()` stream on `LiveSession`; `max_delay` set to
2.0; pieces committed once a sentence end is older than the last final; the router decides on the
first piece before anything is cleaned; the same R-n and AC-n as B, plus cancel and Retry.

## For the coordinator: measurements that need the owner

Each needs the owner's Groq key (free tier, no spend) and, for the first, the owner's time.

1. **Long samples.** Ten to twenty dictations of 60 to 120 s, with lists and self-corrections, in
   Spanish and English, recorded by the owner and kept on his Mac like the 50, with corrected texts.
   Public read speech (LibriSpeech and the like) has no fillers, corrections or lists, so it would
   not test what breaks.
2. **A cleanup-only replay** in `hyperme-quality` on those transcripts: one call against B with 2,
   3 and 4 pieces. Reports edits per 100 characters, lists kept, and the time of the slowest piece.
   Paced at 2500 ms, as on 27 November.
3. **Optional:** the same replay with Speechmatics `max_delay` 2.0 on the live path, to see whether
   finals then arrive early enough for C to have anything to clean before release.

## Sources

- App trace store, `~/Library/Application Support/HyperMe/history/history.sqlite3`, tables `trace`
  and `span`, 95 pasted dictations, read 1 December 2026 (numbers only).
- [Full benchmark, 25 November 2026](../results/2026-11-25-full-benchmark.md) and its run 12 stage
  log (kept on the owner's Mac).
- Speechmatics: [real-time API reference](https://docs.speechmatics.com/api-ref/realtime-transcription-websocket),
  [output](https://docs.speechmatics.com/speech-to-text/realtime/output),
  [turn detection](https://docs.speechmatics.com/speech-to-text/realtime/turn-detection), read 1
  December 2026.
- Groq: [gpt-oss launch post](https://groq.com/blog/day-zero-support-for-openai-open-models);
  pricing from [a roundup citing GroqCloud](https://www.morphllm.com/groq-pricing), October 2026,
  unverified against Groq's own page.
- Wispr Flow: [Technical challenges](https://wisprflow.ai/research/technical-challenges),
  [accuracy and limitations](https://docs.wisprflow.ai/articles/4048537120-what-to-expect-from-flow-accuracy-and-known-limitations).
- AssemblyAI: [Inside dictation cleanup](https://www.assemblyai.com/blog/dictation-cleanup),
  [Blurt](https://github.com/AssemblyAI/blurt).
