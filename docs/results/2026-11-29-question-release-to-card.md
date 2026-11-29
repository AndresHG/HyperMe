# Questions: release to the answer card, in the engine

**Date:** 29 November 2026. **Specs:** [271](../../specs/271-chat/spec.md) slice 4 with spec 27 slice 8.
**Machine:** MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2. **Network:** none (no provider is called).
**Load:** busy, other sessions building on the same Mac (load average { 61.81 33.33 26.20 } at the end), so the
tails are noisy. Compare the medians.

## How

`cargo test --release -p hyperme-core --test questions_overhead -- --ignored --nocapture`.
Every provider is a fake that answers at once, so each number is the engine's own work. Runs
alternate in blocks of 50 (20 blocks, 1,000 questions each).

- **Before:** "Hyper, what's on today?" with no question handler, as when the 0.2 preview is off:
  cleaned and pasted. Key release to text.
- **After:** the same words with Chat's handler set: key release to `Question`, the moment the
  engine calls the handler, which puts up the answer card (Thinking…) at once.

## Results, microseconds

| Engine | p50 | p90 | p99 |
| --- | --- | --- | --- |
| Before: release to text (pasted, no handler) | 388 | 2828 | 10218 |
| After: release to Question (card shown) | 431 | 3841 | 15190 |

## Reading

Handing a question to Chat costs the engine about as much as pasting it did: well under a
millisecond at the median, against spec 27's budget of 1 s from release to card. The answer's
own time (release to first word, spec 271 AC-13, budget 1.5 s at the median) depends on the
answers model and is measured live on the owner's Mac.
