# Voice edits: what they add to the dictation path, in the engine

**Date:** 29 November 2026. **Spec:** [151](../../specs/151-voice-edits/spec.md), slice 3 (AC-1, AC-18 in part).
**Machine:** MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2. **Network:** none (no provider is called).
**Load:** busy. Other sessions were building on the same Mac (load average 26 to 51), so the tails (p90, p99) are noisy. Compare the medians.

## How

`cargo test --release -p hyperme-core --test voice_edits_overhead -- --ignored --nocapture`.

Every provider and the selection reader are fakes that answer at once, so each number is the engine's own work:

- **Edits off (0.1):** no edits given to the engine, as when the 0.2 preview switch is off.
- **Edits on:** the same dictation, with text selected. The probe runs on tokio's blocking pool, then the spec 27 router.
- **Edit:** "Hyper, make this shorter" over a selection, with a model that answers at once.

Runs alternate in blocks of 50 (20 blocks, 1,000 dictations each) so that drift hits each engine alike.

## Results, microseconds

| Engine | p50 | p90 | p99 |
| --- | --- | --- | --- |
| Key-down to recording, edits off (0.1) | 22 | 118 | 3437 |
| Key-down to recording, edits on | 21 | 108 | 3456 |
| Key-down to recording, edit | 21 | 75 | 4672 |
| Release to text, edits off (0.1) | 53 | 313 | 4563 |
| Release to text, edits on, plain dictation | 51 | 233 | 4077 |
| Release to replaced, edit (instant model) | 46 | 185 | 3712 |

## Reading

- Key-down to recording is the same with edits on, against a budget of 50 ms (R-31). The probe starts after `Recording` is sent, on its own thread (AC-1 checks this with a probe that takes 200 ms).
- Release to text for a plain dictation is the same within noise. The router reads at most the first few words, and the probe has long finished by release.
- The edit path's own engine work is as small as a dictation's. What an edit costs is the model call and the paste, measured live in slice 5.

## Not measured here

- Live numbers on the owner's Mac: Groq and the recommended cleanup model, 30 edits of up to 100 words through Accessibility, and the copy path (AC-17). That needs the timing fields of slice 4 and the owner's hands.
- Idle memory and CPU with the feature on, and peak memory during a 2,000-word edit (AC-18). The design adds no thread, timer or observer at idle; the live check confirms it.

## Accessibility reads, live (review of PR 324)

`cargo test --release -p hyperme-platform --test selection_live -- --ignored --nocapture`, 30 runs, same Mac.

From this session the test binary has no Accessibility permission. Every probe answered `Unknown`: p50 67 µs, p90 72 µs. One call took 99.7 ms, which is the 100 ms messaging timeout the probe sets on the app's element. So the cap holds, but this is not a timing of real reads.

The worst case by design is about five AX messages for the probe and four for the focus check, each capped at 100 ms. Both now run on tokio's blocking pool:

- The probe runs during recording. Key release waits for it only if it is still running after the transcript.
- The focus check runs before the paste. Esc cancels during it: a 400 ms check is cancelled in under 100 ms (`a_slow_focus_check_stays_cancellable`).

Real read times come from the owner's Mac in slice 5. The timing log's `selection_read_ms` records them for every edit.
