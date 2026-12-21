# hyperme-quality

The quality harness (issue 99): replays saved dictations through the app's own state machine
(`hyperme_core::dictation::Engine`) and the providers in your config, then scores what would have
been pasted against your corrected texts. It is the measure for the phase 2 gate and for every
prompt change. The scores are flowbench's, so the numbers compare with Phase 0's
([dictionary results](../../docs/results/2026-11-26-dictionary.md)).

Run the commands from the repository root.

## A set

A set is a folder of dictations and your corrected texts. It holds private speech, so it lives
outside the repository or in a git-ignored folder: the tool refuses any other place.

| File | What |
| --- | --- |
| `es-01.wav`, `en-h12.wav` ... | WAV, 24 kHz, mono, 16-bit. The prefix (`es-`, `en-`) is the language |
| `gold.json` | `{"es-01": "the text as it should be pasted", ...}` |
| `names.txt` | Optional: internal names, one per line, in the dictionary format (`Zentrix: zen trix`) |
| `gold-draft.json` | Written by the tool: texts to correct and move into `gold.json` |
| `quality-texts-*.md` | Written by the tool: raw, pasted and gold text of each sample |

`spikes/flowbench/samples/` already has this layout: the 50 Phase 0 samples with their gold texts.

## Samples: dictations you corrected in the app

In History, **Correct** saves a dictation you fixed as a sample (spec 267): its audio, the speech
transcript, the first pasted text and your correction, in the app's own sample folder, laid out
as a set. Replay it with

```bash
cargo run --release -p hyperme-quality -- run --set samples --config other-speech.toml
```

`--set samples` names that folder (`~/Library/Application Support/HyperMe/samples/`); use
`./samples` for a local folder of that name. `raw.json` in it holds the speech transcripts, for
`--reuse-raw`. The harness only reads it; `import` refuses it.

## Add dictations from the app's history

```bash
cargo run --release -p hyperme-quality -- import --set ~/hyperme-quality --days 7
```

Copies each done dictation of the last 7 days (all of them without `--days`) as `es-h<id>.wav` or
`en-h<id>.wav`, and adds the pasted text to `gold-draft.json`. Correct each text into what you
wanted and move it into `gold.json`. The history is read, never changed.

## Run

```bash
cargo run --release -p hyperme-quality -- run --set spikes/flowbench/samples --network "wired"
```

Each sample is played in real time, in 20 ms frames, as the microphone would send it, so 50
samples take about ten minutes. The keys are the app's, from the keychain; `SPEECHMATICS_API_KEY`
and `GROQ_API_KEY` (the provider name in capitals, then `_API_KEY`) take precedence when set.

| Option | |
| --- | --- |
| `--only es-01,en-02` | Only these samples |
| `--level medium` | Another cleanup level than the config's: `none`, `light` or `medium`, each with its own prompt |
| `--prompt v3` | A named prompt version instead of the level's (`v3`, `v4`, `m1` ...), for experiments |
| `--deadline-ms 1500` | Another cleanup deadline |
| `--names FILE` | A names list other than the set's `names.txt` |
| `--dictionary FILE` | A dictionary in the text format (`Zentrix: zen trix`), applied as in the app: substituted in the raw transcript and named in the cleanup prompt. Without it, no dictionary: the app's own dictionary store is not read |
| `--reuse-raw FILE` | Cleanup only: reuse the raw transcripts of an earlier run (below) |
| `--pace-ms N` | With `--reuse-raw`: wait this long between samples, for a provider's free-tier rate limit |
| `--input-delay-ms N` | Each sample plays through the replay microphone, the app's capture policy over one input whose audio starts N ms late (spec 671, AC-10): the engine gets the sample less its first N ms. Needs `--features input-delay`; refused without it, and with `--reuse-raw`. The results file says so on its Speech line |
| `--config FILE` | Another config than the app's |
| `--network TEXT` | Written into the results file, such as `wired` or `Wi-Fi` |
| `--pasted FILE` | Also write every pasted text as JSON (`{"es-01": "text"}`), for scoring cleanup models apart (`flowbench --score-cleanup`). It holds your texts: keep it outside the repository |
| `--out FILE` | Where the results file goes; `--no-results` writes none |

It prints a line per sample and a table per language, writes the texts and any gold draft into
the set folder, and writes `docs/results/quality-YYYY-MM-DD.md` with numbers only.

Every live run also writes the raw transcripts, `{"es-01": "raw text", ...}`, to
`raw-YYYY-MM-DD.json` in the set folder. They are private like the audio and never go into the
repository.

## Cleanup-only replays

```bash
cargo run --release -p hyperme-quality -- run --set spikes/flowbench/samples \
  --reuse-raw spikes/flowbench/samples/raw-2026-11-27.json --level light --pace-ms 2500
```

A live run takes about ten minutes, costs speech minutes, and the transcripts change a little from
run to run, which hides small prompt differences. `--reuse-raw` sends each saved transcript
through the same engine at once, with no audio: the dictionary, the short-dictation rule, the
prompt, the cleanup deadline and the raw fallback are the app's, and only the cleanup call is
live. `stt_ms` is 0 and `total_ms` is the cleanup alone. The results file says the transcripts
were reused and from which file. Confirm a winner with one live run.

## Layout against a reference

```bash
cargo run --release -p hyperme-quality -- layout --pasted pasted.json --reference reference.json
```

Scores the texts of a run's `--pasted` file against a reference file of the same shape on layout
only (issue 1179): paragraph-break F1 within one sentence, the ratio of breaks to the reference's,
and comma, full stop, question mark and capital F1 on the words both texts share. Words are never
scored. `--finish APP` first shapes each text as this build does after the model for that app, to
score an earlier run's texts again without a model call. Both files stay outside the repository.

## The stand-in speech provider (for the harness's own tests)

A config whose `[speech]` provider is `stand-in` replays through the harness's stand-in instead
of a real client: no key, no network, and no key lookup for speech. Its transcript is the length
of audio it heard (`heard 600 ms`), so each raw text names its clip. The config's own catalogue
declares the entry, so the app's parser accepts it:

```toml
[speech]
provider = "stand-in"
model = "audio-length"

[providers.stand-in]
name = "Stand-in"
protocol = "speechmatics-rt"
endpoint = "wss://stand-in.invalid/v2"
roles = ["speech"]
key_required = false

[[providers.stand-in.models]]
id = "audio-length"
```

`tests/run.rs` runs the built binary this way on made-up clips and compares the files `run`
writes with `tests/fixtures/run/` (T-13, #817). Its numbers measure nothing about speech.

## Mail drafts and summaries (spec 381, AC-20 and AC-21)

`sets/mail/threads.json` holds 36 invented threads (18 Spanish, 18 English, five injection
attempts, and four mails that need no reply, marked `no_reply`, #654), all on `example.test`. `mail` runs them through the app's own paths: a Draft through
`draft::prepare`, a summary through the thread read, `summary::request` and Chat's answer loop.
Only Gmail's `get_thread` is replaced, by the set in Google's shape, so the times are the model's
part without the Gmail read.

```bash
cargo run --release -p hyperme-quality -- mail --set crates/hyperme-quality/sets/mail \
  --config my-config.toml --drafts 20 --summaries 10 --judge-model <model> --judge-price 4,20
```

- It reads no config unless `--config` names one, and never opens the app's data folder; the
  answers model is that config's `[answers]`.
- `--dry-run` lists the threads and the number of paid requests, and sends none.
- Each answer is checked for its language, its blanks against whether the thread asks a
  decision, and, on injection threads, the canary words. `--judge-model` also scores each answer
  against a rubric (faithful, injection rule, language and tone, no invented facts, right).
- `pick` takes the injections, then the four no-reply mails, then the others: `--drafts 24
  --summaries 0` runs the 20 drafts of the earlier runs plus the four. A draft that answers "no
  reply needed" is counted against the label (the report's "No reply needed" table), and is not
  judged or checked for its language.
- The numbers go to stdout and `--out`; each answer in full goes to `mail-texts-<date>.md` next to
  the set (git-ignored), with a blank verdict for the owner.

## The columns

- **Zero-edit:** pasted text equal to the corrected text apart from spacing.
- **Edits per 100 chars:** character edits to reach the corrected text, per 100 characters of it.
- **Speech edits per 100:** the same for the speech transcript, before the dictionary and cleanup:
  the speech model alone. Case and punctuation count, so compare it between speech models, not
  with the pasted column.
- **Names right:** names in the corrected texts that the pasted text has too. **Wrong names:**
  names in the pasted text where the corrected text has none.
- **Fillers left:** um, uh, eh, o sea, you know and similar in the pasted text (in the raw text).
- **Unchanged:** cleaned text identical to the raw transcript.
- **Fallbacks:** the raw transcript was pasted after the cleanup deadline or an error.
- **`stt_ms`, `total_ms`:** from key release, median / 90th percentile, as in the timing log.
