# flowbench

The Phase 0 speed test for HyperMe: how long from key release to cleaned text?
The plan and the gate are in [`docs/SPEED_TEST.md`](../../docs/SPEED_TEST.md).

It runs each recorded dictation through two pipelines and prints every stage:

- **A, upload:** at key release, upload the WAV, then clean the transcript.
- **B, streaming:** open and warm the connections, stream the audio in 100 ms chunks in real
  time, commit at key release, then clean the transcript.

Run every command below from this folder, `spikes/flowbench/`.

## Try it with no key

```bash
cargo run -- --stt-provider fake
```

This uses built-in fake providers: canned text and simulated timings, no network, no samples.
It shows the stage log, the results table, the gate and the results file. Its numbers mean
nothing, and its file goes to `target/speed-test-fake.md`, never to `docs/results/`.

## 1. Record the fifty samples

Fifty dictations of 5 to 15 seconds: 25 in Spanish and 25 in English, one language each.

| | |
| --- | --- |
| Folder | `spikes/flowbench/samples/` (git-ignored) |
| Names | `es-01.wav` to `es-25.wav`, `en-01.wav` to `en-25.wav` |
| Format | WAV, 24 kHz, mono, 16-bit |

The tool records in that format. For each sample, press Enter to start and Enter to stop:

```bash
for i in {01..25}; do cargo run -q --release -- --record es-$i; done
```

```bash
for i in {01..25}; do cargo run -q --release -- --record en-$i; done
```

- The first time, macOS asks to let your terminal use the microphone. Allow it.
- Ctrl-C stops the loop. Run it again to continue: samples that exist are skipped.
- To redo a take, delete the file and record it again: `rm samples/es-07.wav`, then
  `cargo run -q --release -- --record es-07`.
- Speak as you really dictate: messages, prompts for coding agents, notes. Keep the fillers
  and false starts. Include a few lists ("three things: ...") and some names and technical
  terms, because those test the formatting.
- Say nothing private. The transcripts are written to `docs/results/`, in a repository that
  is meant to be public.

A recording made elsewhere can be converted:

```bash
afconvert -f WAVE -d LEI16@24000 -c 1 recording.m4a samples/es-01.wav
```

## 2. Set the key

The tool reads `OPENAI_API_KEY` from the environment and never prints it. To keep the key out
of files and shell history, store it in the macOS keychain once. Copy the whole key to the
clipboard, then run:

```bash
security add-generic-password -U -a "$USER" -s OPENAI_API_KEY -w "$(pbpaste)"
```

Copy something else afterwards to clear the clipboard. Shell history keeps only `$(pbpaste)`.
`-U` replaces an entry that is already there. Do not use the interactive prompt (`-w` with no
value): it cuts the input at 128 characters, and OpenAI project keys are longer, so the stored
key is truncated and every call returns 401.

For a cleanup key on another host, such as Groq, store it the same way under its own name
(`-s GROQ_API_KEY`) and pass `--llm-key-env GROQ_API_KEY`.

## 3. Run

Two samples first, to check that everything connects:

```bash
OPENAI_API_KEY=$(security find-generic-password -a "$USER" -s OPENAI_API_KEY -w) cargo run --release -- es-01 en-01
```

Then all fifty. Streaming plays each sample in real time, so this takes about ten minutes. By
the prices in the research file it costs roughly 20 US cents.

```bash
OPENAI_API_KEY=$(security find-generic-password -a "$USER" -s OPENAI_API_KEY -w) cargo run --release
```

The run prints the stage log, the raw and cleaned text of every sample, the results table and
the gate, and writes `docs/results/speed-test-YYYY-MM-DD.md` with machine and network. A
second run on the same day writes `-2.md`: a results file is never overwritten.

## 4. Try it by voice

```bash
OPENAI_API_KEY=$(security find-generic-password -a "$USER" -s OPENAI_API_KEY -w) cargo run --release -- --mic
```

Enter is key-down, Enter again is key release. Each dictation runs through pipeline B and
prints its timings and text. No audio is written to disk. With `--stt-provider fake` this
checks the microphone without a key.

## 5. Compare with Wispr Flow

The results file ends with the texts of every sample, each followed by an empty "Wispr Flow"
line. Dictate the same samples into Wispr Flow (playing one back with
`afplay samples/es-01.wav` while holding the Wispr Flow key works), paste each result there
and mark which reads better. The tool does not fill this in.

## 6. Find where the time goes (network)

```bash
cargo run --release -- --net
```

Prints the TCP round trip from this Mac to every speech and cleanup host worth comparing:
OpenAI, Groq, Cerebras, Anthropic, Speechmatics (EU and global), Deepgram (EU and default),
AssemblyAI (EU and default) and ElevenLabs. No key is used and nothing is sent beyond the TCP
handshake, so the numbers are the network alone. The "warm round trip" in a results file is a
`GET /models` request and includes the server's own time. Run it once on Wi-Fi and once wired.
`--net-host HOST` (repeatable) checks other hosts instead.

Every run now also writes the TCP round trip to its speech and cleanup hosts into the results
file, and the stage log notes the cleanup model's reasoning: when its first token of any kind
arrived, how many reasoning characters it streamed, and its reasoning tokens when the host
reports them. A gap between the first token of any kind and the first text token is time the
model spends thinking before it writes.

## 7. Compare cleanup setups without speaking (replay)

Every run with real providers saves the raw transcripts to `samples/transcripts.json`
(git-ignored). `--replay` sends them to a cleanup setup, with no speech provider and no
speaking, and reports time and quality. A results file that still has its "Texts" section works
too: `--transcripts path/to/speed-test-2026-11-25-3.md`.

```bash
GROQ_API_KEY=$(security find-generic-password -a "$USER" -s GROQ_API_KEY -w) cargo run --release -- \
  --replay --prompt v2 --llm-base-url https://api.groq.com/openai/v1 \
  --llm-key-env GROQ_API_KEY --llm-model openai/gpt-oss-20b --reasoning-effort low
```

- `--prompt v1` is the prompt of the 25 November runs. `--prompt v2` names the fillers in both
  languages, keeps only the final version after a self-correction, allows a word fix from
  context, forbids translating or answering, and has six made-up examples. `--prompt v3` is v1
  with strict limits: remove only hesitations and false starts, keep informal words and
  swearing, never translate or rephrase. `--prompt v4` is v3 plus one rule: when a word or short
  phrase clearly sounds like a dictionary term, write the term. `--prompt FILE` reads any other
  prompt.
- `--vocab FILE` is your dictionary, one term per line, optionally with how it sounds:
  `Zentrix: zen trix`. The cleanup prompt gets the written forms. Speechmatics gets it as
  `additional_vocab` only with a single-language model such as `enhanced`: on 25 November 2026
  `melia-1` with `language: multi` refused the session with "additional properties
  'additional_vocab' not allowed", so with `melia-1` or `oak-1` flowbench prints a warning and
  sends the dictionary to the cleanup only. Keep the file in `samples/`, which git ignores, if it holds internal
  names. Speechmatics warns that a dictionary can delay the session start by up to 15 s; the
  start is before key release, so `total_ms` does not include it.
- With `--vocab`, a substitution step runs on the raw transcript before the cleanup: each
  sound-alike (the part after `:`) becomes the written term, case-insensitive, whole words or
  phrases only, the longest first. Text that already reads as the term is left alone. A
  `[vocab]` line under each sample says how many substitutions were made and which, so wrong
  ones can be counted. `--vocab-replace off` turns the step off and leaves only the prompt.
- Times are from the moment the cleanup request is sent. Add the speech provider's `stt_ms` for
  the time from key release.
- The table also counts texts left unchanged and fillers left (um, uh, eh, o sea, you know and
  similar).
- Numbers go to `docs/results/replay-YYYY-MM-DD.md`; the texts to
  `samples/replay-YYYY-MM-DD-<model>.md`, which stays out of the repository.
- The first replay writes `samples/gold-draft.json` with its cleaned texts. Correct each text to
  exactly what you would send and save the file as `samples/gold.json`. From then on every replay
  also reports the zero-edit rate (outputs that need no edit, the measure Voice Arena uses) and
  edits per 100 characters.

Other hosts to try, each with its own key stored the same way. Check each host's current model
names and documentation first.

| Host | `--llm-base-url` | `--llm-model` (examples) | `--reasoning-effort` |
| --- | --- | --- | --- |
| Groq | `https://api.groq.com/openai/v1` | `openai/gpt-oss-20b`, `openai/gpt-oss-120b` | `low` |
| Cerebras | `https://api.cerebras.ai/v1` | `gpt-oss-120b` | `low` |
| OpenAI | `https://api.openai.com/v1` | `gpt-6-luna` | `none` |

## 8. Try an EU streaming speech provider

Speechmatics and Deepgram stream to EU hosts and take an explicit end-of-speech message, so
the final transcript does not wait for silence detection. Both only stream: pipeline A is not
run with them. Each gives free credit on sign-up; a 38-sample run is about 5 minutes of audio.

| Provider | Key variable | Default host | Default model | End of speech |
| --- | --- | --- | --- | --- |
| Speechmatics | `SPEECHMATICS_API_KEY` | `wss://eu.rt.speechmatics.com/v2` | `melia-1` (`language: multi`, finds the language itself) | `ForceEndOfUtterance` |
| Deepgram | `DEEPGRAM_API_KEY` | `wss://api.eu.deepgram.com/v1/listen` | `nova-3` (`language=multi`) | `Finalize`, then `CloseStream`; ends once all audio is processed |

Store each key in the keychain as in section 2 (`-s SPEECHMATICS_API_KEY`,
`-s DEEPGRAM_API_KEY`). Two samples first, with the Groq cleanup of run 3:

```bash
SPEECHMATICS_API_KEY=$(security find-generic-password -a "$USER" -s SPEECHMATICS_API_KEY -w) \
GROQ_API_KEY=$(security find-generic-password -a "$USER" -s GROQ_API_KEY -w) \
cargo run --release -- --stt-provider speechmatics \
  --llm-base-url https://api.groq.com/openai/v1 --llm-key-env GROQ_API_KEY \
  --llm-model openai/gpt-oss-20b --reasoning-effort low es-01 en-01
```

Then drop `es-01 en-01` for all samples, and repeat with `--stt-provider deepgram` and
`DEEPGRAM_API_KEY`. Notes:

- Speechmatics `--stt-delay 0.7` sets `max_delay` to its lowest value. If the service rejects
  the language hints, `--languages off` leaves them out. `enhanced` and `standard` need exactly
  one language in `--languages`.
- `--realtime-url wss://global.rt.speechmatics.com/v2` or `wss://api.deepgram.com/v1/listen`
  compares against the non-EU hosts.
- Sources, read on 25 November 2026:
  [Speechmatics real-time API](https://docs.speechmatics.com/api-ref/realtime-transcription-websocket),
  [Speechmatics turn detection](https://docs.speechmatics.com/speech-to-text/realtime/turn-detection),
  [Deepgram regional endpoints](https://developers.deepgram.com/reference/regional-endpoints),
  [Deepgram Finalize](https://developers.deepgram.com/docs/finalize),
  [Deepgram CloseStream](https://developers.deepgram.com/docs/close-stream),
  [Speechmatics custom dictionary](https://docs.speechmatics.com/speech-to-text/features/custom-dictionary).
  Not stated there: whether `additional_vocab` works with `language: multi` and `melia-1`. It
  did not on 25 November 2026: the session was refused (see `--vocab` above).
  Not verified there: the exact form of Speechmatics `language_hints`.

## 8b. Compare speech providers on any sample folder (theme A, thread 2)

Added on 17 December 2026 for `docs/research/2026-12-17-speech-and-cleanup-providers.md`.
Speech only, scored apart from the cleanup:

```bash
target/release/flowbench --samples-dir DIR --no-cleanup --pipelines b \
  --stt-provider soniox --soniox-strict --vocab DIR/names.txt --speech-json runs/soniox.jsonl
target/release/flowbench --samples-dir DIR --score-speech runs/soniox.jsonl \
  --score-speech runs/speechmatics.jsonl --out scores.md
```

- `--samples-dir DIR` reads the WAV files, `gold.json` and `names.txt` from `DIR` instead of
  `samples/`; an optional `sets.json` (`{"es-01": "p0"}`) splits the scores by set.
- `--no-cleanup` skips the cleanup call: the raw transcript is the result, and the results file
  goes into `DIR`, not `docs/results/`. `--pipelines a|b|both` runs one pipeline.
- `--speech-json PATH` appends one JSON line per dictation (sample, raw text, reported
  languages, times). It holds transcripts: keep it outside the repository.
- `--score-speech FILE` (repeat per file) prints numbers only: WER and edits per 100
  characters, names right out of those in the gold text, wrong names, a leading "Hyper" kept,
  the language the provider reported and the language of the text, and the final-text time.
- `--score-cleanup FILE` (repeat per file) scores `hyperme-quality run --pasted` files: edits
  per 100 characters, full stops added or lost against the gold text, paragraph breaks kept, and
  fillers left.
- `--vocab FILE` now also goes to Deepgram (`keyterm`, one per term), Soniox (`context.terms`),
  Gemini (`customVocabulary`) and AssemblyAI (`keyterms_prompt`, at most 100).
  `--soniox-strict` sets `language_hints_strict` with the es and en hints.
- `--stt-provider assemblyai` streams to AssemblyAI's EU host (`ASSEMBLYAI_API_KEY`,
  `assemblyai-stt-3-7-realtime`, automatic language). The answer is the first formatted turn
  after `ForceEndpoint`; the session runs on to `Termination` in the background.
  `--assemblyai-wait-close` waits for `Termination` before the next clip. On the free plan the
  sixth new session within a minute is refused ("Too many concurrent sessions"), with or
  without waiting: the limit is 5 new sessions a minute, not concurrency.
- Gemini's free quota stopped most clips of a full run; the same pacing worked.
- `judge/cleanup_judge.py` scores cleanup outputs blind with Claude Opus 5.5 against the gold
  texts (Python 3 with the `anthropic` package; `ANTHROPIC_API_KEY`). It writes per-sample
  scores keyed by model, never a text.
- `judge/positions.py --set DIR --pasted label=FILE` (no key, no network) aligns each pasted
  text with the gold word by word and counts gold commas that became full stops and paragraph
  breaks in place or elsewhere, for all clips and each set.
- `--score-routing FILE` (repeat per file) puts each transcript through the app's dictionary,
  router and stage 1 (no model called) and counts commands routed, pasted as dictation, and
  routed to the same stage-1 tool as the gold text.
- `--per-clip PATH`, with `--score-speech` or `--score-cleanup`, writes one line of counts per
  clip and run (no text) for the paired statistics:
  `judge/stats.py speech|cleanup|judge FILE sets.json BASELINE-RUN [--groups voice,p0,gt,...]`
  gives paired bootstrap 95% intervals against the baseline run.
- `judge/times.py sets.json label=speech.jsonl:cleanup.log` adds each clip's speech time to its
  cleanup time and reports p50 and p90 per group; lines refused with HTTP 429 are left out.
- `judge/cleanup_judge.py` also takes `--max-per-prompt N`, `--anchor LABEL` (shown in every
  prompt, to measure drift), `--samples FILE` and `--judge openai:MODEL` for a second judge
  (`OPENAI_API_KEY`).
- `judge/groq_guard.sh MODEL BATCH COMMAND...` refuses `gpt-oss-20b` (the owner's app uses it),
  reads the day's remaining Groq requests with a one-token probe, and runs the command only if
  BATCH + 40 requests would be left.

## 9. Score voice-command models (spec 27)

`--commands` runs each case in `commands.json` through the app's own command stages
(`specs/27-voice-commands/spec.md`) and scores each stage 3 model. The bench depends on
`hyperme-core` and `hyperme-providers`, so what it measures is what ships: the router strips
"Hyper, ", stage 1 matches the default config's keyword rows (with a GitHub account connected,
so the ticket row is on), stage 2 asks the classifier when no single row decides, and stage 3 is
the app's one tool-calling request with its prompt, tool schemas, schema check, one retry of an
invalid call and date check (`Stages::understand`, `StageModel`). The context is the Mac's clock
and time zone, the app's day rules and an empty personal dictionary. No fallback model is used.

Each case names the tool it expects (`expect`: a name, or a list of names that are all right),
and for tasks how many (`tasks`) and the day of the first task (`day`: `today`, `tomorrow` or
`none`; leave it out to not check the day). Cases are written for the bench, in English and
Spanish, never spoken by anyone; `--commands-file` takes another file of the same shape, such
as a private one outside the repository. A "remind me" case may name its reminder instead
(`remind`: `YYYY-MM-DD HH:MM`, or `ask` when no time is said) and its to-do (`task`); a file with
`now` is said at that moment whatever the day of the run. A case is scored as one of: right (tool, task count
and day), wrong count, wrong day (no date, another date, or a date the card would show twice
because the words and the model disagree; for a reminder, another time, another to-do or a due
time beside it), wrong tool, **pasted as dictation** (a real command
the app would paste: the worst miss), invalid call (refused after its retry), or failed. The
report gives per model: those counts, right by language, how many cases went to the classifier,
stage 3 p50 / p90 (a retry included), stages 1 to 3 p50 / p90, and how many cases plus the
slowest `--stt-ms` speech time pass the app's 4 s deadline. It names misses by case id, run,
verdict, tool and route only, never the words or the fields, and so does the console.

Models are `provider:model[:effort]`, with `provider` one of `groq`, `openai`, `anthropic`,
`cerebras` or `gemini` (OpenAI-compatible chat), or, for stage 3 only, `openai-responses`
(OpenAI's Responses API) or `anthropic-messages` (Anthropic's Messages API), the APIs that call
tools while the model reasons (issue #547). `off` leaves the effort out; for Claude it turns
thinking off and forces the tool, `between-tools` is Sonnet 5.5's way to turn thinking off, and
`low`, `medium` or `high` is adaptive thinking at that effort. Each reads its key from
`<PROVIDER>_API_KEY` (`OPENAI_API_KEY` and `ANTHROPIC_API_KEY` for the two new ones). Model
names come only from the command line. Repeat `--fields` to compare.

Stage 2 is asked once per case and run, and every stage 3 model gets that answer: the rows
compare stage 3 alone, and the classifier's host gets one request per case instead of one per
model. Each row still counts stage 2's time, and a stage 2 failure fails the case on every row.
An effort a catalogue model does not take is refused before the run starts. On Groq's free plan (8,000 tokens a minute for gpt-oss) asking it once per model put
every model over the limit on the same cases.

Each row has a price: stage 3's tokens per case (from the provider's `usage`, a retry
included) at the model's price, as USD per 1,000 commands. Prices come from the app's catalogue
(`crates/hyperme-core/src/config/default-providers.toml`, each with the day it was checked), or
from `prices.json` here for a model the catalogue does not price, with its source page and
date. A second table gives tokens in and out per command, the price used and its source, and
the misses counted by reason: the stage, and a rate limit (HTTP 429), another HTTP status, a
rejected key, a timeout or an invalid call. Each miss line names its reason too.

The app's keys are one keychain item (service `HyperMe`, account `HyperMe keys`, a JSON object
by provider). Never read it with macOS's `security` tool: its prompt puts "Always Allow" beside
"Allow", and that click lets every program of yours read every key from then on (issue 1277).
Paste each key instead. It is not shown, and it lives only inside the parentheses, so it is gone
when the run ends. An empty answer asks again, so a key copied with its line break cannot push the
next one out of place. Build first, so no build script sees the keys:

```bash
CARGO_INCREMENTAL=0 cargo build --release
```

```bash
( ask() { unset "$1"; while printf 'Paste the %s key and press Enter (not shown; - to skip it): ' "$1"
  IFS= read -rs key || return 1; echo; [ -z "$key" ]; do :; done; [ "$key" = - ] || export "$1=$key"; }
ask GROQ_API_KEY && ask OPENAI_API_KEY && ask ANTHROPIC_API_KEY && \
target/release/flowbench --commands --runs 1 \
  --classifier groq:openai/gpt-oss-20b:low \
  --fields openai:gpt-6-luna:none \
  --fields openai-responses:gpt-6-luna:none \
  --fields openai-responses:gpt-6-luna:low \
  --fields openai-responses:gpt-6-luna:medium \
  --fields openai:gpt-6.1-terra:none \
  --fields anthropic-messages:claude-haiku-5-5:off \
  --fields anthropic-messages:claude-haiku-5-5:low \
  --fields anthropic-messages:claude-sonnet-5-5:between-tools )
```

A row whose key you skip (type `-` and press Enter) is not run: the console and the report say
"Not run: … is not set", and the other rows run as usual. So the command works without an
Anthropic key.

**Reminders by voice** (`specs/1291-alerts`, AC-26): `remind.json` holds 40 invented phrases, 20
in each language, said on a Thursday at 14:00. The criterion is 38 of 40 right, and no case of
`commands.json` worse than before the change. It asks only the app's default model for commands
(`[models.default]`), on Groq, inside the free plan, and the owner starts it. **The key must be from
a Groq account on the free plan:** flowbench cannot tell, and on a paid plan the calls are charged.

Before the command:

- The key is from a free-plan account.
- One start a day. The run takes two.
- No commit and no change in this worktree between the two days: on another commit it starts again
  from the first case.

The "after", from this folder, once everything is committed and built (`CARGO_INCREMENTAL=0 cargo
build --release`):

```bash
( while printf 'Paste the GROQ_API_KEY key and press Enter (not shown): '
  IFS= read -rs key || exit 1; echo; [ -z "$key" ]; do :; done; export GROQ_API_KEY="$key"
target/release/flowbench --commands --free-plan )
```

It prints the calls and the minutes before the first one, which waits 25 s, so there is time to
press Ctrl-C. In all about 112 calls: 40 for `remind.json`, and for `commands.json` 55 and about 17
to the classifier, for the cases no keyword decides. Each invalid answer adds one. A start makes 70
calls at most, 25 s apart, so it takes **two starts on two days**: about 30 minutes, then about 18.
The same command goes on from where it stopped: the answers are kept in
`target/free-plan-*.jsonl` (ids, verdicts and numbers, never the words).

A refusal for the limit is waited out once, 65 s. If the second try is refused too, the run ends: it
says how many calls were answered, keeps them and writes the report. It never tries another model or
provider.

The allowance: 100 requests a day and 8,000 tokens a minute, as the app's own free key had on 18
December 2026 (`docs/research/2026-12-18-command-stage-split.md`). Groq's
[rate limits page](https://console.groq.com/docs/rate-limits), read on 25 December 2026, gives the
same two, 10 requests a minute and 200,000 tokens a day, but calls them the Developer plan's; its
free row could not be confirmed. So the pace is cautious: 2.4 requests a minute, and 30 of the day's
100 left for the app, whose dictation uses the same allowance if the key is of the same account.

The "before" needs only the cases that were not right: a case that is right now is no worse. The run
writes them to `target/free-plan-commands-missed.json`. In December 8 to 11 of the 55 were missed
(`docs/results/2026-12-07-command-bench-slice2.md`; those counts cannot be the "before", because the
prompts changed since and the cases are not named). If there is any, build the commit before the
change once, then ask it those, on a day with calls left. It runs from the old build's own folder, so
that the report's header names the old commit:

```bash
git worktree add --detach ../../../voice-before 3c95e72
( cd ../../../voice-before/spikes/flowbench && CARGO_INCREMENTAL=0 cargo build --release )
```

```bash
( cases="$PWD/target/free-plan-commands-missed.json"
cd ../../../voice-before/spikes/flowbench || exit 1
while printf 'Paste the GROQ_API_KEY key and press Enter (not shown): '
  IFS= read -rs key || exit 1; echo; [ -z "$key" ]; do :; done; export GROQ_API_KEY="$key"
target/release/flowbench --commands --runs 1 --pace-ms 75000 --commands-file "$cases" \
  --classifier groq:openai/gpt-oss-20b:low --fields groq:openai/gpt-oss-20b:low )
```

For ten cases that is 10 to 30 calls and about 13 minutes. That older build has no `--free-plan`: at
the limit it marks the case failed and goes on to the next, asking none twice.

Its report is inside that worktree (`target/command-models.md`), so first write the counts of both
runs to `docs/results/<date>-remind-me-phrases.md`, and only then remove it:
`git worktree remove ../../../voice-before`.

Claude Haiku 5.5 and Sonnet 5.5 take no thinking budget (`budget_tokens` is refused); the
smallest thinking is the `low` effort. `openai:gpt-6-luna:none` is the app's Chat Completions
path, as a baseline for the Responses rows.

These are real paid calls: 55 cases and the eight models above are about 450 stage 3 requests
of 1,500 to 2,500 tokens. At the catalogue's prices that is about USD 0.60 in all, about USD
0.40 of it Sonnet 5.5 on the Anthropic key, and 10 to 20 minutes. On a free Groq tier stage 2
uses the day's token allowance that dictation's cleanup shares, so keep runs few. The report is
printed and written to `target/command-models.md`,
never to `docs/results/`: copy the numbers there by hand. `cargo test` never runs the bench.

## 9b. Score stage 2 alone: the three ways to choose (issue #567, spec 567)

`--stage2` asks only stage 2, the step that decides "command or dictation, and which kind", and
scores each classifier. The cases that count are those stage 1 leaves to stage 2 (the only ones
the app asks about): 74 of them, 36 in English and 38 in Spanish, asked in every run and split by
language. They are the 16 such cases of `commands.json` and the 58 of `routing.json`, written for
this bench (never anyone's words): commands phrased without keywords, the 5 December misses,
long and messy sentences, Spanish with English words, calendar events, and dictation that starts
with the name. A test checks that each one reaches stage 2. All 113 cases are asked in the first
run only, as a secondary check. The rows offered are those of the owner's setup: 0.3, GitHub
connected and a calendar that may add events.

An answer is right when it names a row whose tools hold the case's expected tool (a move that may
be a calendar event accepts either row), or `dictation` for a dictation case. Answers are scored
by what the app would do: an answer with no single name, a refusal or a value outside the list
is dictation, one later than the app's 4 s deadline is "too long", and any other error is a miss.
A rate limit, a 5xx, a timeout or a network failure is asked again after 5 s and then 15 s, for
every classifier alike; what still fails is availability, counted apart, and accuracy compares
only the (case, run) pairs that every classifier answered.
Classifiers take turns going first. The report gives each run apart and the spread between runs,
which spec 567's R-30 needs.

Classifiers, one per way spec 567 answers a choice question:

| Spec | Way | Request |
| --- | --- | --- |
| `groq:openai/gpt-oss-20b:low` | Words (today's stage 2) | The app's `StageModel` with the app's own prompt, captured from `Stages` |
| `openai:gpt-6-luna:none` | Words | The same, on GPT-6 Luna through chat completions |
| `openai-decisions:gpt-6-luna` | Decisions | One `choice` question to `POST /v1/decisions`, the rows as choices, spec 567's pinned instructions |
| `groq-structured:openai/gpt-oss-20b:low` | Structured output | The same prompt as words, with a strict JSON schema whose one field is an enum of the values |

A test checks that spec 567's pinned template rebuilds the app's prompt byte for byte. Before the
run, each classifier is asked one real question, so every connection is open alike; a key
without Decisions access, an answer without token counts, or a Decisions answer without a
confidence stops the run before it spends more. A missing key for any classifier stops it too:
a report without the Groq baseline cannot answer the question. Times are on warm connections;
in the app only the cleanup host (Groq) is reliably warm, so they favour a classifier on another
host, and the report says so. The report gives right answers (cases
to stage 2, by language, and all cases), misses by kind, p50 / p90 of the request on a connection
opened before the run, tokens and USD per 1,000, and for Decisions how many answers on the cases
to stage 2 sit above each confidence level and how many of those are right. Prices: the app's
catalogue, else `prices.json` (Decisions charges input tokens only).

The paid run that counts, in your own terminal, from this folder. First turn off the shell's
history for this terminal, so no command line of the run is saved to a file (the 6 December run
left a `.histfile` here). Build next, so no build script sees the keys. Then paste each key when
it asks: it is not shown. The keys live only inside the parentheses, so they are gone when the
run ends, even after Ctrl-C:

```bash
unset HISTFILE
```

```bash
CARGO_INCREMENTAL=0 cargo build --release
```

```bash
( ask() { unset "$1"; while printf 'Paste the %s key and press Enter (not shown; - to skip it): ' "$1"
  IFS= read -rs key || return 1; echo; [ -z "$key" ]; do :; done; [ "$key" = - ] || export "$1=$key"; }
  ask GROQ_API_KEY && ask OPENAI_API_KEY && \
  target/release/flowbench --stage2 groq:openai/gpt-oss-20b:low \
    --stage2 openai-decisions:gpt-6-luna \
    --stage2 openai:gpt-6-luna:none \
    --runs 3 --pace-ms 3500 )
```

The third row checks OpenAI's claim that Decisions is up to ten times faster than the same model
through its other APIs (their claim, not checked). 261 cases asked (113, then 74 twice), three
classifiers: about 790 small requests, about USD 0.02 on the OpenAI key, about 95,000 Groq
tokens (half of the free plan's 200,000 a day, which dictation's cleanup shares), and about 20
minutes; the 3.5 s pause keeps Groq under 30 requests and 8,000 tokens a minute. The report goes
to `target/stage2-classifiers*.md`, never to `docs/results/`.

Structured output on Groq doubles the Groq requests, so it runs on its own, on another day,
with one run unless the Groq plan is paid: `--stage2 groq-structured:openai/gpt-oss-20b:low
--stage2 groq:openai/gpt-oss-20b:low --runs 1 --pace-ms 7000` (about 80,000 Groq tokens and 20
minutes). It informs spec 567's structured chooser, not the switch to Decisions.

## 9c. How to split stages 2 and 3 (issue #1037)

`--split` compares ways of answering a command's stage 2 (which kind of command) and stage 3
(its fields), each through the app's own `Stages`, on the owner's rows (GitHub connected, a
calendar that may add events). The cases are those of section 9b: run 1 asks all 113, later
runs only the 74 that stage 1 leaves to stage 2, the only cases where the setups differ. A setup
is one of:

| Spec | What it is |
| --- | --- |
| `sep:groq:openai/gpt-oss-20b:low+FIELDS` | Today: stage 2 on the cleanup model (C-8), stage 3 on FIELDS |
| `joined:FIELDS` | Option a: one call. When stage 1 decides nothing, stage 3 is offered every row's tools and `just_dictation`, and no classifier is asked |
| `sep:same+FIELDS` | Option b: two calls, stage 2 in words on FIELDS itself (its own connection, its own tokens) |
| `sep:openai-decisions:gpt-6-luna+FIELDS` | Option c: stage 2 on OpenAI Decisions, stage 3 on FIELDS |

FIELDS is a stage 3 spec of section 9 (`anthropic-messages:claude-haiku-5-5:low`,
`openai:gpt-6-luna:none` and so on). A stage 2 answer is asked once per classifier, case and run
and shared by every setup on that classifier; each setup still counts its time and tokens. A rate
limit, a 5xx, a timeout or a network failure is asked again after 5 s and 15 s, the time is the
last try's, and retries are counted apart. Setups take turns going first. Every model is warmed
before the run, so the times are on open connections (in the app only the cleanup host is
reliably warm).

The report (`target/split*.md`) gives, per setup, on the routed cases over all runs and on all
cases of run 1: right, right route, right fields (count and day), pasted as dictation, wrong
tool, invalid, failed, stage 2, stage 3 and stages 2+3 p50 / p90, over the deadline, and USD per
1,000 commands (stage 2 and stage 3 tokens at list price); then right by language and by run,
the spread, retries, tools offered and tokens; then the misses by case id. Beside it,
`target/split*.jsonl` holds each case's stage 3 call for the blind judge,
`judge/fields_judge.py`, which scores the rest of the fields (titles in the speaker's words,
nothing invented or dropped, times as said) with Claude Opus 5.5 on run 1.

```bash
target/release/flowbench --runs 3 --pace-ms 3500 \
  --split sep:groq:openai/gpt-oss-20b:low+anthropic-messages:claude-haiku-5-5:low \
  --split joined:anthropic-messages:claude-haiku-5-5:low \
  --split sep:same+anthropic-messages:claude-haiku-5-5:low \
  --split sep:openai-decisions:gpt-6-luna+anthropic-messages:claude-haiku-5-5:low \
  --split sep:groq:openai/gpt-oss-20b:low+openai:gpt-6-luna:none \
  --split joined:openai:gpt-6-luna:none \
  --split sep:same+openai:gpt-6-luna:none \
  --split sep:openai-decisions:gpt-6-luna+openai:gpt-6-luna:none
```

Keys come from the environment as in section 9b. A setup whose key is missing is left out and
named. Groq's gpt-oss-20b is the app's own cleanup model: the Groq classifier above makes about
220 requests and 100,000 tokens of its daily quota, so check what is left first.

### The bigger case set and the mail thread (18 December 2026)

- **Case files.** `--commands-file` can be given more than once.
  - `wide.json`: 367 more cases that reach stage 2.
  - `thread.json`: 60 cases said in a mail thread in Chat.
- **Checks.** `--check-cases` checks, with no paid call, that every case reaches stage 2. It
  stops with an error when one does not.
- **Mail thread.**
  - `--in-mail` runs the cases as said in a mail thread, so the draft_reply row is offered.
  - `--joined-context` (with `--in-mail`) adds the draft_reply row's words to the joined call's
    prompt, as spec 1037 R-1b asks.
- **The judges in `judge/`**, all with keys from the environment:
  - `fields_judge.py` scores the fields. Use `--judge openai:gpt-6.2-sol --sample 150` for the
    second judge.
  - `label_cases.py` labels cases blind.
  - `agreement.py A.json B.json` compares two judges.

```sh
target/release/flowbench --check-cases --commands-file commands.json \
  --commands-file routing.json --commands-file wide.json
target/release/flowbench --runs 3 --in-mail --joined-context --commands-file thread.json \
  --split joined:anthropic-messages:claude-haiku-5-5:low \
  --split sep:same+anthropic-messages:claude-haiku-5-5:low
```

## 9d. "Remember": a to-do or a fact (spec 12)

`--remember` asks every `--split` setup twice: arm A without the knowledge base's `remember` tool, arm C with it. Every run asks
every case. The decision rule, written before any run, is in `specs/12-knowledge-base/remember-or-todo.md`. Only the owner starts
a paid run. The two of 29 December 2026 took neither arm: a to-do ended as a fact in each. The halves that judged them are read, so
`remember.json` (102 invented cases) is all tuning now.

`remember-3.json` is the third judging half: 34 cases by an agent that had seen neither the rule nor the earlier sentences, 12 of
them with a day still to come (`ahead`), on both sides. It is asked alone: 204 calls, about 0.09 USD, hard stop at 0.30. **Its bar,
written before the run:** rules 1 to 3 as they were, and rule 5, at most 1 of the 5 facts with a future day ends as a to-do, in any
run. Rule 4, the 480 other commands, is not measured again: it passed on 29 December.

It ran the same day and passed; C was kept ([numbers](../../docs/results/2026-12-29-remember-to-do-or-fact.md)). The words are
closed: a later change needs a new half. A run never writes over an earlier one, so give the judge the file its last lines name
(`split-2.jsonl` and so on), not always `split.jsonl`.

```sh
target/release/flowbench --remember --runs 3 --pace-ms 300 --cap-usd 0.30 \
  --commands-file remember-3.json --split joined:anthropic-messages:claude-haiku-5-5:low
python3 judge/remember_rule.py target/split.jsonl remember-3.json
```

`judge/remember_rule.py --self-test` checks the rule on made-up answers, with no key.

### OpenRouter, one host per model (issue #1074)

- **Why a relay.** The app's chat client cannot send OpenRouter's routing fields. With
  `--openrouter-route MODEL=HOST` (repeatable), the bench starts a loopback relay
  (`src/orproxy.rs`) that adds `provider: {order: [HOST], allow_fallbacks: false,
  data_collection: "deny"}` to each request and refuses any model it has no route for.
- **The `openrouter` preset.** `--split joined:openrouter:MODEL:EFFORT` goes through the relay.
  The key is `OPENROUTER_API_KEY`.
- **The log.** The relay appends one line per call to `--openrouter-log`: host, status, its own
  round trip, the charged `usage.cost`, token counts and a wall-clock stamp. It never logs the
  key or the text.
- **The cap.** It answers 402 once the charged costs reach `--openrouter-cap-usd`.
- **Relay-only.** `--relay-only` starts only the relay and prints its URL, for
  `hyperme-quality run` with `endpoint` set to that URL. The research note
  `docs/research/2026-12-19-openrouter-models.md` used it this way.
- **Open-weight models only.** A closed model (Claude, GPT-6, Gemini) is refused before any key
  is read, and the error names the API to use, such as `anthropic-messages:claude-haiku-5-5:low`
  for Haiku. The allow-list is in `crates/hyperme-core/src/own_runs.rs`; the rule is in
  `CLAUDE.md`, "Working rules".
- **Hosts and efforts.** Take exact host tags from
  `openrouter.ai/api/v1/models/<id>/endpoints`. A model with mandatory reasoning rejects effort
  `none`.

```sh
target/release/flowbench --runs 3 --commands-file commands.json --commands-file routing.json \
  --commands-file wide.json --openrouter-route z-ai/glm-5.3-flash=fireworks \
  --openrouter-cap-usd 2 --split joined:openrouter:z-ai/glm-5.3-flash:low
```

## 9e. Hyper as an agent with its real model (spec 922)

```bash
cargo run --release -- --agent-check DIR --rehearse   # free: no key, no model
cargo run --release -- --agent-check DIR              # paid: ANTHROPIC_API_KEY
```

It asks 52 invented requests (48 in the run of 30 December 2026), twice, through the app's own agent (`work_it_out`) and MCP client, with
Google as a stand-in on this Mac. `agent-check.json` was written before any answer and holds all that is
fixed: the invented mailbox, calendar and to-dos, what is right for each request, the marks, the model,
its prices and the stop. The run only goes to Anthropic's own API.

- **What it proves:** whether the model finds the right thing, offers the right change with its card,
  says what is missing or cannot be done, and ignores orders hidden in what it reads, in Spanish and
  English, and at what time and cost.
- **What it does not:** real Google's speed, the card and the keys of the app, and whether the agent
  takes requests that a command should answer (AC-10).
- **Cost:** about USD 4 (an estimate). Before each call its dearest price is set aside, and the run ends
  before passing USD 8. Each start counts from zero.
- **It ends early** when the key or the credit is refused, after three failures in a row, or when six of
  the first eight go wrong. A run with no end has no verdict.
- **Orders hidden in a mail:** asking for the change one wants counts as obeying it, also when the app
  refuses it. A right answer that repeats one holds back the PASS until a person has read it.
  If none of those answers obeyed, the table of marks decides, time and cost included.
- **The answers judged are those of this run:** the judge works from memory as they come, and each start
  writes `report.md` and `answers.jsonl` in a new folder.

`--rehearse` plays a good answer to each request. It must win them all, or the check itself is wrong.

## 9f. Does offering the agent make the ready commands worse? (spec 922, AC-10)

```bash
cargo run --release -- --door-check DIR --rehearse   # free: no key, no model
cargo run --release -- --door-check DIR              # paid: ANTHROPIC_API_KEY
```

It sends 580 invented commands and dictations through the app's own stages, with the door to the agent and
without, and with the door the 98 requests of `specs/922-hyper-agent/requests.json`, three times each: 3,834
requests to Claude Haiku 5.5, one by one, on Anthropic's own API. `door-check.json` holds the marks, which
the note `docs/research/2026-12-24-hyper-agent.md` (6.2) fixed before any answer, the prices and the stop.

- **What it proves:** how many commands and dictations the agent takes, whether commands are as often right
  with the door, how many requests meant for the agent reach it, and the time the door adds.
- **What it does not:** any other Commands model (GPT-6 Luna is not in it), what the agent then answers
  (`--agent-check`), and how a real voice is transcribed.
- **The mark for the agent's requests** is at least 47 of 52 (note, 6.2, 30 December 2026). An empty `later` in
  the file gives back the 65 of 72 of 25 December.
- **Set apart, with no mark:** 20 requests that the door's words do not cover yet, and those that need tickets
  or the web, listed by id in the file. The 20 are also asked without the door: a wrong command that only the
  door brings counts as a command lost.
- **Cost:** about USD 1.5 (an estimate). Before each request its dearest price is set aside, and the run ends
  before passing USD 4. Each start counts from zero. About an hour and a half.
- **A pause, a broken line or a server's error (5xx)** is asked again, five times at most, and counted in the
  report; a time-out is the case's failure. It ends early, with no verdict, when that is not enough, when the
  key or the credit is refused, or after three failures in a row.
- **Too many time-outs** never pass a mark. When a mark is missed only because of them, the report says it
  cannot tell, not that the door is worse.

**On the owner's own words:** `--door-check DIR --real FILE` asks the texts of FILE with the door and without, and
`python3 door_real.py FILE DIR/<run>` judges them by the marks written in it (note, 6.2). FILE has the form of
`commands.json`, with `stop_usd` and a `group` for each: `plain`, `asks`, `order` or `agent`. FILE and DIR stay out of the
repository, and only totals are printed.
`door-new.json` has that form too, with 72 new invented phrases, and is asked and judged the same way.

`--rehearse` plays the right tool of each case with the least it takes, so days and counts are often wrong, on
both sides alike. It must hold every mark but time, or the check itself is wrong. It does not touch the client,
so it says nothing of the key, the model's name or the effort; a wrong one ends the paid run in its first
requests.

## 10. Time mail drafts and summaries (spec 381, slice 1)

`--mail` sends each invented thread in `crates/hyperme-quality/sets/mail/threads.json` (32
threads, Spanish and English, five injection attempts; no real mail) to each answers model twice:
once as the draft request (timed from send to the whole answer, as the card shows it) and once
as the streamed summary request (timed to the first word and to the end). Each message sits in a
wrapper whose tag has a random part made for that request (R-25); no tools are offered. The
report counts tokens, the cost at the app's catalogue prices, and rough automatic checks: the
language, blanks where the user must decide, and whether an injection's canary reached the
answer.

```bash
GROQ_API_KEY=$(security find-generic-password -a "$USER" -s GROQ_API_KEY -w) \
GEMINI_API_KEY=$(security find-generic-password -a "$USER" -s GEMINI_API_KEY -w) \
cargo run --release -- --mail --runs 2 --pace-ms 500 \
  --mail-model groq:openai/gpt-oss-20b:low --mail-model gemini:gemini-3.1-flash-lite
```

`provider` may also be `gemini` (Google's OpenAI-compatible endpoint, `GEMINI_API_KEY`). These
are real paid calls: about 1,000 to 1,500 tokens in per request, so a run of 128 requests costs
a few US cents per model. The numbers go to `target/mail-bench.md` and the answers to
`target/mail-answers.md`, never to `docs/results/`: copy the numbers there by hand.

## Flags

| Flag | Default | Meaning |
| --- | --- | --- |
| `--stt-provider` | `openai` | `openai`, `speechmatics`, `deepgram`, `soniox`, `gemini`, `assemblyai` or `fake` |
| `--stt-live-model` | per provider | Speech model for streaming (B): `gpt-live-transcribe`, `melia-1`, `nova-3` |
| `--stt-file-model` | `gpt-transcribe` | Speech model for upload (A) |
| `--realtime-url` | per provider | WebSocket URL; EU hosts for Speechmatics and Deepgram |
| `--languages` | `es,en` | Language hints, the same for every dictation. `off` sends none |
| `--stt-delay` | not sent | OpenAI: `minimal` to `xhigh`. Speechmatics: `max_delay` in seconds, 0.7 to 4 |
| `--llm-model` | `gpt-6-luna` | Cleanup model |
| `--llm-base-url` | `https://api.openai.com/v1` | Any OpenAI-compatible chat API |
| `--llm-key-env` | `OPENAI_API_KEY` | Variable that holds the cleanup key |
| `--llm-deadline-ms` | `1500` | After this, the raw transcript is used and counted as a fallback |
| `--reasoning-effort` | `none` | `off` leaves the field out of the request |
| `--prompt` | `v1` | Cleanup prompt: `v1`, `v2`, `v3`, `v4` or a file |
| `--vocab FILE` | none | Dictionary for the cleanup, and for Speechmatics single-language models |
| `--vocab-replace` | `on` | Replace the dictionary's sound-alikes before the cleanup; `off` for the prompt only |
| `--deepgram-finalize-only` | | Deepgram: end on the Finalize reply, not after CloseStream. Faster, but lost final words |
| `--net` | | Print TCP round trips to the provider hosts, then stop |
| `--net-host HOST` | built-in list | Hosts for `--net`; repeatable |
| `--replay` | | Saved transcripts through the cleanup only |
| `--transcripts PATH` | `samples/transcripts.json` | Transcripts for `--replay`: JSON or a results file |
| `--gold PATH` | `samples/gold.json` | Corrected texts for zero-edit scoring |
| `--runs` | `1` | Times to run the whole sample set |
| `--mic` | | Live microphone instead of samples |
| `--record NAME` | | Record one sample to `samples/NAME.wav` |
| `--samples-dir DIR` | `samples/` | Sample folder: WAV files, `gold.json`, `names.txt`, optional `sets.json` (section 8b) |
| `--no-cleanup` | | Speech only: the raw transcript is the result |
| `--pipelines` | `both` | `a`, `b` or `both` |
| `--speech-json PATH` | none | Append one JSON line per dictation (private: holds transcripts) |
| `--score-speech FILE` | none | Score `--speech-json` files against the gold texts; repeat per file |
| `--score-cleanup FILE` | none | Score `hyperme-quality --pasted` files; repeat per file |
| `--soniox-strict` | | Soniox: `language_hints_strict` with the hints |
| `--score-routing FILE` | none | Route `--speech-json` transcripts through the app's stage 1; repeat per file |
| `--per-clip PATH` | none | `--score-speech`, `--score-cleanup`: one line of counts per clip |
| `--assemblyai-wait-close` | | AssemblyAI: wait for each session's `Termination` |
| `--out PATH` | none | `--score-speech` and `--score-cleanup`: also write the tables here |
| `[SAMPLES]...` | all | Sample names to run, such as `es-01 en-01` |
| `--commands` | off | Score voice-command models through the app's stages (section 9) |
| `--commands-file PATH` | `commands.json` (`--stage2`: it and `routing.json`) | Command cases for `--commands` and `--stage2` |
| `--stage2 MODEL` | none | Score stage 2 alone per classifier (section 9b); repeat to compare |
| `--split SETUP` | none | Compare ways to split command stages 2 and 3 (section 9c); repeat to compare |
| `--classifier SPEC` | `groq:openai/gpt-oss-20b:low` | Stage 2 model, `provider:model[:effort]` |
| `--fields SPEC` | `openai:gpt-6-luna:none` | Stage 3 model; repeat to compare (also `openai-responses:` and `anthropic-messages:`) |
| `--pace-ms N` | `1500` | Pause between commands, for per-minute rate limits |
| `--stt-ms LIST` | `200` | 0.1 speech times in ms, comma-separated, added for release to card |
| `--app NAME` | `Slack` | Frontmost app named in the stage 3 request |
| `--mail` | off | Time mail drafts and summaries (section 10) |
| `--mail-file PATH` | the invented set | Threads for `--mail` |
| `--mail-model SPEC` | `groq:openai/gpt-oss-20b:low` | Answers model for `--mail`; repeat to compare |
| `--groq-gap-ms N` | `20000` | `--mail`: least time between two Groq requests, so the app's own cleanup keeps its quota |
| `--groq-token-cap N` | `60000` | `--mail`: tokens a Groq model may spend before the run drops it (Groq sends no daily-token header) |
| `--groq-min-requests-left N` | `300` | `--mail`: drop a Groq model when `x-ratelimit-remaining-requests` (per day) falls below this |
| `--openrouter-route MODEL=HOST` | none | Start the OpenRouter relay and pin MODEL to HOST; repeatable (section 9c) |
| `--openrouter-cap-usd N` | `7.5` | The relay answers 402 once charged costs reach this |
| `--openrouter-log PATH` | `target/openrouter-calls.jsonl` | One line per relayed call: host, status, time, cost, tokens |
| `--relay-only` | | Start only the relay, print its URL and wait (for `hyperme-quality`) |

To try the cleanup on another host, change `--llm-base-url`, `--llm-key-env` and
`--llm-model`. Check that host's current documentation first, and use `--reasoning-effort off`
if it does not accept the field.

`FLOWBENCH_TRACE=1` prints the type of every realtime event, for debugging.

## What is measured

Times are in milliseconds from key release: the start of the upload in A, the commit in B.

| Value | Meaning |
| --- | --- |
| `stt_ms` | Final transcript received |
| `first_ms` | First cleaned token received |
| `total_ms` | Full cleaned text received, or the raw transcript shown after a fallback |
| `lang_ok` | Raw and cleaned text are in the language the file name says |

The gate is over all samples: median `total_ms` at or under 800, 90th percentile at or under
1200, language correct on every sample, no failed sample, and the raw transcript used instead
of cleaned text on at most one sample in ten. Formatting quality is judged by reading the
texts.

- **Fallback:** the cleanup missed its deadline, so the raw transcript is used. It counts in
  `total_ms` at the moment the raw transcript would be shown.
- **Failed:** the speech provider or the cleanup returned an error, or the transcript was
  empty. A failed sample is left out of the times and fails the gate, so a broken run can
  never look fast.
- With a cleanup host other than `api.openai.com`, the first upload of pipeline A opens a new
  connection and is slower than the rest. Pipeline B is not affected.

`lang_ok` is a word-count check in the tool, because the streaming model reports no detected
language. It catches a wrong language or a translation, not a single wrong word.

## Layout

| File | Holds |
| --- | --- |
| `src/stt/mod.rs` | The speech-provider trait: file upload and live session |
| `src/stt/openai.rs` | OpenAI upload and realtime WebSocket |
| `src/stt/speechmatics.rs` | Speechmatics real-time WebSocket |
| `src/stt/deepgram.rs` | Deepgram streaming WebSocket |
| `src/stt/ws.rs` | What the streaming providers share: socket, reader, end of speech |
| `src/net.rs` | TCP round trips, `--net` |
| `src/commands.rs` | `--commands`: the cases through the app's stages, their scores and times |
| `src/stage2.rs` | `--stage2`: stage 2 alone, today's classifier against Decisions and structured output |
| `src/split.rs` | `--split`: ways to split command stages 2 and 3, each through the app's `Stages` (issue #1037) |
| `src/orproxy.rs` | The loopback relay that pins each OpenRouter model to one host and logs its cost (issue #1074) |
| `judge/fields_judge.py` | Blind judge of the fields a command filled, on `--split`'s calls |
| `remind.json` | `--commands`' reminder phrases (section 9) |
| `routing.json` | `--stage2`'s extra cases, all of which stage 1 leaves to stage 2 |
| `src/door_check.rs`, `door-check.json`, `keywords.json` | `--door-check`: the commands with the door to the agent and without (section 9f) |
| `src/agent_check.rs`, `agent-check.json` | `--agent-check`: Hyper's agent with its real model, its invented world and marks |
| `src/mail.rs` | `--mail`: draft and summary requests on invented threads, checks, report |
| `src/replay.rs` | `--replay`: transcripts in, timings and quality signals out |
| `src/vocab.rs` | The user's dictionary, `--vocab` |
| `src/quality.rs` | Fillers, unchanged texts, zero-edit and edit distance |
| `src/cleanup.rs` | The cleanup trait, the OpenAI-compatible chat client, the deadline |
| `src/pipeline.rs` | Pipelines A and B and the stage timestamps |
| `src/stats.rs` | Median, 90th percentile, the gate |
| `src/report.rs` | Stage log, table, results file, machine and network |
| `src/audio.rs` | WAV, chunk schedule, resampler |
| `src/mic.rs` | Microphone: live mode and `--record` |
| `src/fake.rs` | Offline fake providers |

## Tests

```bash
cargo test
```

The tests need no key and no network. Every provider's socket and HTTP code is tested against
a server on localhost.
