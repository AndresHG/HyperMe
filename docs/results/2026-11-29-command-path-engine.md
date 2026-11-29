# Command path in the engine, 29 November 2026

Spec 27, slice 6 ([#281](https://github.com/AndresHG/hyperme/issues/281)), PR B, and the 0.2
rule "measure the dictation path before and after": what handing commands to the command
handler adds to the engine. Measured with every provider and the handler as fakes that answer
at once, so the numbers are the engine's own work, not the models'.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-11-29, 19:30 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2; load average about 8 (other sessions building) |
| Tool | `cargo test --release -p hyperme-core --test commands_overhead -- --ignored --nocapture` |
| Runs | 20 warm-up rounds, then 20 blocks of 50 dictations per row, rows alternating |
| Before | The 0.2 engine with voice edits on and no command handler: master before this change |
| After | The same with the command handler set; a plain dictation, and a command handed over |

## Numbers

Microseconds, nearest rank.

| Engine, µs | p50 | p90 | p99 |
| --- | --- | --- | --- |
| Key-down to recording, before (no command handler) | 26 | 54 | 423 |
| Key-down to recording, after, plain dictation | 26 | 60 | 337 |
| Key-down to recording, after, command | 23 | 57 | 746 |
| Release to text, before, plain dictation | 68 | 186 | 1295 |
| Release to text, after, plain dictation | 70 | 190 | 1492 |
| Release to command handed over (instant handler) | 53 | 147 | 1204 |

## What this means

- Key-down to recording is unchanged within noise and four orders of magnitude inside the 50 ms
  budget (R-34). The command path adds nothing before release: the handler is called only after
  the transcript is routed.
- A plain dictation with the command handler set takes the same path as before (the router
  already ran for voice edits), within noise.
- From release, the engine hands a command over in about 50 µs at the median. Release to card is
  then the handler's stages: speech (about 190 ms median, from the dictation traces) plus stage 3
  on the default Commands model (Groq `openai/gpt-oss-20b`, 356 ms median), and stage 2 when the
  keywords do not decide (306 ms), per `docs/results/2026-11-29-command-stages.md`.

## Not measured

- Release to card on the owner's Mac with the real models and the real card: AC-15, slice 10.
- Idle memory and CPU with commands on (AC-16): the handler is built at launch but holds only an
  app handle; its models are built per command. Slice 10 measures it with the rest.
