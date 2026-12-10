# Key-down to recording in each Bluetooth case, on the replay rig (#723 AC-12), 10 December 2026

The output of `cargo test -p hyperme-platform key_down_to_recording_in_each_bluetooth_case --
--nocapture` (spec 671's replay microphone, `crates/hyperme-platform/src/microphone/replay.rs`).
The test asserts each number within 10 ms (recording) and 30 ms (first sound), so a change to the capture policy that moves one by more fails it.

These are **modelled** numbers, not a measurement on hardware. The rig adds the costs we measured
before to its clock: opening a stream 95 ms (#441, 90 to 100 ms), `play` on the Mac's own
microphone 45 ms (docs/results/2026-12-04-keydown-breakdown.md, 42 to 66 ms), a device list 5 ms
(docs/results/2026-11-27-mic-choice-cost.md, 2 to 8 ms), and the measured headset's start: first
buffer at 280 ms, real sound from 830 ms (docs/results/2026-12-08-headset-start.md).

- Machine: any; the rig's clock does not depend on the machine (run on an M-series Mac).
- Network: not involved. No audio device was opened.
- Budget: key-down to recording under 50 ms (CLAUDE.md, "Budgets").

| Case | Key-down to recording | Key-down to first sound |
| --- | --- | --- |
| Bluetooth default, Mac's microphone in its place, stream kept from launch | 45 ms | 45 ms |
| The same, first start with no stream built yet | 145 ms | 145 ms |
| Lid closed, a display's microphone in its place, stream kept | 45 ms | 45 ms |
| Lid closed, no display microphone: the headset | 5 ms | 835 ms |
| The Mac's microphone hears nothing: left after 300 ms for the headset | 45 ms | 1275 ms |

## What the numbers say

- With the stream kept (every start after launch), the redirect is within the 50 ms budget: the
  45 ms are `play` on the Mac's own microphone, as for any dictation on it.
- A first start with no stream built pays for the build (145 ms); launch builds it ahead so this
  happens only when a key-down beats that build.
- The headset case meets the budget to "recording" (5 ms, one device list) but its first sound is
  835 ms late: the headset's own start, which no choice of HyperMe's can shorten.
- A microphone that hears nothing costs that one dictation about 1.3 s before the first sound; the
  next dictations go straight to the headset (835 ms) until the system's inputs or the lid read
  change.
