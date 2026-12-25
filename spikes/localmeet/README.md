# localmeet

A spike for the meeting note-taker ([#20](https://github.com/AndresHG/hyperme/issues/20)): how
well do local speech and language models work on the owner's Mac, and how much load do they
put on it? Results: [`docs/results/2026-11-26-local-meetings.md`](../../docs/results/2026-11-26-local-meetings.md).

It reads the flowbench samples and gold texts from `../flowbench/samples/` (git-ignored) and
writes transcripts to `out/` (git-ignored). Only the numbers it prints belong in `docs/results/`.
It calls no paid API and needs no key. Models download from Hugging Face on first use
(about 1.6 GB for Whisper turbo, 1.2 GB for Parakeet, 2.3 GB for Qwen3 4B).

## Set up

```bash
uv venv -p 3.12 && uv pip install mlx-whisper parakeet-mlx mlx-lm jiwer psutil soundfile scipy
```

```bash
xcrun swiftc -parse-as-library -O apple/main.swift -o apple/applestt
```

Apple's recognizer needs macOS 26. The first run installs its Spanish and English models.

## Run

Run from this folder. `gpu.sh` samples GPU use every 0.5 s into a file until it is stopped.

```bash
./gpu.sh out/gpu-apple.txt & P=$!; nice -n 10 .venv/bin/python apple_bench.py; kill $P
```

```bash
nice -n 10 .venv/bin/python stt_bench.py whisper-turbo
```

`stt_bench.py` also takes `whisper-small`, `parakeet` and `parakeet-stream`. Then the cleanup
and summary, on the raw text of one engine:

```bash
nice -n 10 .venv/bin/python llm_bench.py mlx-community/Qwen3-4B-Instruct-2507-4bit apple
```

Python is used here because the MLX model ports are Python packages. The product stays Rust
(`CLAUDE.md`); this folder is a measurement tool only.

## The owner's Mac: 0.8 and 0.9 together

`sitting.sh VOICES.wav OUT` takes about 19 minutes with the Mac alone, 2 of them his: what a call costs, how fast the dictation key
still is (from the same program and from another one), and how loud the speakers come back into the microphone. It keeps no sound
and no words, and checks that itself. `sitting.sh VOICES.wav OUT dry` opens no microphone and plays nothing.
It stops before asking for anything unless the Mac's own microphone and speakers are chosen, and closes within a second when
Terminal does, however that ends. **Only the dry run has been made** (24 December 2026, to the end): what needs a stream is not proven yet.

## Google Meet: 0.10 and O-3

`uv run watch.py OUT NAME [STEP ...]` shows each step of a call and notes, second by second, which app uses the microphone or plays sound.
It opens no stream, records nothing and needs no permission; an app that is not a call app is written as "another app". It is for the
owner's own short call (O-3), in Chrome: `watch.py OUT meet-his-chrome`.

`meet_chrome.py` makes the call of 0.10 by itself, in Chrome with a profile of its own (`~/.hyperme-private/meet-profile`), with the same notes:

1. `uv run meet_chrome.py OUT dry` needs nobody: no window, no microphone, no sound. The page is a stand-in of ours, so it proves the program
   and nothing about Meet. Tried on 24 December 2026, whole; and `real`'s early endings with a pretend microphone: turned up in the middle, not going
   to zero, a button missing, stopped twice while tidying. Each put the volume back and left nothing running.
2. `uv run meet_chrome.py OUT signin`, once: somebody signs the project's test account in by hand, and quits that Chrome.
3. `uv run meet_chrome.py OUT real`, about 6 minutes, in a turn at the Mac: a window opens, the microphone is muted and turned down, and comes back at the
   end. Zero volume alone is not silence: on the Mac's own microphone it is only 12 dB less. Twice a second it checks that nothing has changed, and if it has,
   it kills that Chrome; so up to about a second of the room could reach Meet, where nobody else is. Whether muting makes real silence has not been listened to.
   Chrome may tell Meet that the Mac has muted the microphone, and Meet may then act differently at its own mute: say so beside these numbers. The mute of
   R-14 is decided by the owner's call (O-3), with a live microphone. macOS may ask for the microphone for Chrome the first time. **Never run yet:** the names of Meet's buttons are from memory. If one is
   not there it stops and says which are, writing only words from its own list, never a name or the call's address.

If it is killed with no time to end (`kill -9`), the microphone stays muted and at zero: System Settings, Sound, Input. The next run refuses to start until it is put right.
Safari is never driven: its automatic windows start signed out, and need "Allow Remote Automation", a setting of the owner's.

`streams.sh OUT dry|mic|both` opens the meeting's own streams, those that HyperMe uses, in an app called "HyperMe sound test". `dry` runs all of it on a
made-up tone and asks for nothing. `mic` and `both` are only for when the owner is there and has said yes.
