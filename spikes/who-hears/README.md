# who-hears

The run of [who hears a voice](../../docs/research/2026-12-25-who-hears-a-voice.md) (issue
[#1384](https://github.com/AndresHG/HyperMe/issues/1384)): the careful level, `earshot` and Apple's sound
classifier on the same sound, by the rule written there. Run on 25 December 2026:
[the result](../../docs/results/2026-12-25-who-hears-a-voice.md).

It never downloads, and opens no microphone, no system sound and no window. The sound stays in
`~/.hyperme-private/who-hears` (or `$WHO_HEARS`), never in the repository; what it prints goes to `docs/results/`.
It needs a Mac, `python3` with numpy, and some 2.5 GB of disk: 0.95 to download, 0.7 of clips, and room to work.

| File | What |
| --- | --- |
| `sources.json` | What to download by hand: address, size, fingerprint |
| `sound.py` | Makes the clips and the starts, with a fixed seed |
| `src/main.rs` | The level and `earshot`: what each piece of sound scored |
| `classifier.swift`, `labels.txt` | The same for Apple's classifier, and the labels that count as a person speaking |
| `run.py` | The lines, the tuning, the limits, the tables |
| `dry.py` | The same on made-up sound and made-up answers, with known results |

## Run, from this folder, in this order

Build (it downloads `earshot`, 56 KB):

```bash
CARGO_INCREMENTAL=0 cargo build --release --locked && swiftc -O -swift-version 5 classifier.swift -o classifier
```

**Before any sound is heard**, compare `labels.txt` with Apple's own list, correct it and commit it. The classifier
stops at a label it does not know:

```bash
./classifier known
```

The part that needs no other download. All of it has to be `ok`:

```bash
python3 -B run.py dry
```

With the downloads in `~/.hyperme-private/who-hears`, their fingerprints. The songs' are known. OpenSLR and AMI give
none, so `--note` writes down those of the files that came, once, and that is committed before the next step:

```bash
python3 -B run.py check --note
```

Then the run. `judge` hears the judging set once; asked again, it only prints:

```bash
python3 -B run.py make && python3 -B run.py tune && python3 -B run.py cost && python3 -B run.py judge
```

After the run, for the classifier only: three calls of 5 minutes in one process, 2 minutes apart, 21 minutes in all on a
quiet Mac (a load of 8 or more and it does not count). Held to: 15% of a core, 400 MB, and at most 10 MB more than before the first
call, both 10 seconds (the plan) and 2 minutes (the spec) after each; Apple's service (`aned`) at most 10 MB more at the end.
`out/rounds.log` has every sample with its time and load, and the busiest programs while the load is 8 or more; it is not for the repository:

```bash
python3 -B run.py rounds
```

It broke the limit of memory on 25 December, letting go without `end`. To see why, five calls of a minute, some 16 minutes
in all (what decides: `docs/research/2026-12-25-detector-memory.md`):

```bash
./classifier labels.txt 3 tidy A.wav B.wav    # two pieces of the tuning sound with nobody in them, as `rounds` takes
```

If `make` stops, delete `out/` and begin again: the seed gives the same clips. It also stops if a voice or a song is in
both sets, or a far voice is not in the room of its own meeting. If a program dies or leaves a file out, `tune` and
`judge` stop and keep nothing: run them again.

## What the plan does not say, and what was done

- **When a "yes" counts.** Only sound that ends after the first word counts, so noise of before cannot "hear" it. The
  same in the starts with speech. In keys and music, what counts is what comes after their 5 quiet seconds.
- **A failure** is also a wrong answer where nobody speaks: the meeting stays open.
- **Zeros** are 10 of the 40 quiet clips to judge, and 5 of the 20 to tune. The starts do not go through the codec.
- **Keys** are at -50 to -25 dB and music at -35 to -15 dB, as in T-12; the keys over a room of -60 dB.
- **The 3 from Spain** get 6 clips besides, outside every limit.
- **The classifier's windows** overlap by half, Apple's default.
- **"Says yes more easily"**: the lower first number, then the lower second one.
- **The made-up far room** is of 60 m³, with the strength of the echo worked out from the distance.
