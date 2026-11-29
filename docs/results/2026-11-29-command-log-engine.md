# Command log and stage spans in the engine, 29 November 2026

Spec 27, slice 9 ([#284](https://github.com/AndresHG/hyperme/issues/284)), and the 0.2 rule
"measure the dictation path before and after". This change does two things on the command path:

- It runs the command handler inside a `command` span of the dictation's trace, so the stages
  (`router`, `classifier`, `fields`) are recorded in it.
- It writes the command log row when the command ends. That write happens on a blocking thread
  (`tauri::async_runtime::spawn_blocking`), never on the engine's task, so the engine doesn't
  wait for it.

Every provider and the handler are fakes that answer at once, so these numbers are the engine's
own work.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-11-29, 22:15 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2; load average about 7 (other sessions building) |
| Tool | `cargo test --release -p hyperme-core --test commands_overhead -- --ignored --nocapture` |
| Runs | 20 warm-up rounds, then 20 blocks of 50 dictations per row, rows alternating |
| After | This branch |
| Before | The same tree with the engine's one new line, the `command` span around the handler, reverted |

## Numbers

Microseconds, nearest rank. In each table, "before" and "after" in the row names mean without
and with a command handler, as in [the command path's
results](2026-11-29-command-path-engine.md). The "Before" table is the tree without the span.

### After (with the `command` span)

| Engine, µs | p50 | p90 | p99 |
| --- | --- | --- | --- |
| Key-down to recording, no command handler | 36 | 66 | 242 |
| Key-down to recording, plain dictation | 31 | 64 | 308 |
| Key-down to recording, command | 38 | 62 | 272 |
| Release to text, no command handler | 87 | 199 | 801 |
| Release to text, plain dictation | 77 | 206 | 739 |
| Release to command handed over (instant handler) | 79 | 160 | 1252 |

### Before (without the span)

| Engine, µs | p50 | p90 | p99 |
| --- | --- | --- | --- |
| Key-down to recording, no command handler | 49 | 76 | 261 |
| Key-down to recording, plain dictation | 47 | 71 | 260 |
| Key-down to recording, command | 49 | 76 | 365 |
| Release to text, no command handler | 93 | 199 | 603 |
| Release to text, plain dictation | 88 | 205 | 900 |
| Release to command handed over (instant handler) | 84 | 178 | 493 |

## What this means

- **Hand-over:** release to the command handed over is 79 µs at the median with the span and
  84 µs without. The span is lost in noise at p50 and p90. The p99 rows differ by about 0.75 ms
  in both directions between runs on this busy machine, which is scheduling, not the span.
- **Plain dictations:** these do not go through the span. Key-down to recording and release to
  text are unchanged within noise.
- **Budget:** release to card is under 1 s (R-34), and these engine numbers are four orders of
  magnitude below it. The rest of release to card is speech and the stages' model calls (see
  `docs/results/2026-11-29-command-stages.md`).
- **The log write:** it adds nothing to release to card. The row is written when the command
  ends, after its card has shown, on a blocking thread.

## The log write against the next key-down (review of PR 365)

The row is written on a blocking thread, but it holds the history lock. The engine's
`history.begin()` takes that same lock, and the done card's step is often let go exactly when
the next dictation starts. The write now holds the lock for the insert alone, with no trace
cleanup (`runtime::with_history_store`, the pattern the usage totals use).

`cargo test --release -p hyperme-platform --test command_log -- --ignored --nocapture`: 1000
writes on a real file that already holds 1500 rows, same machine, load average about 5.

| log_command, µs | p50 | p90 | p99 | max |
| --- | --- | --- | --- | --- |
| 1000 writes | 713 | 839 | 4369 | 125243 |

- **Key-down to recording does not wait for it.** The engine shows Recording (and plays the
  sound) before `history.begin()` takes the lock (`dictation.rs`, `emit(Status::Recording)`
  comes before `history.begin`).
- **The worst case only delays `begin()`.** A slow write, 0.7 ms at the median and one 125 ms
  outlier in 1000 (most likely an fsync on this busy disk), makes `begin()` wait. Meanwhile the
  microphone's frames queue in the 1024-frame channel, about 20 s of audio, so nothing is lost
  or late in the recording.
- **Not done: a write queue of its own.** Rows don't go to a dedicated history writer queue,
  because the history has no such queue today: the usage totals also lock the store directly on
  a blocking thread. If one is added, the command log should use it too.

## Not measured

- **The stage spans with real stages:** the fake handler doesn't run the stages. Their spans
  cost a few microseconds against model calls of hundreds of milliseconds.
- **Release to card on the owner's Mac** with the real models: AC-15 (slice 10), measured with
  `scripts/measure-commands.sh`.
