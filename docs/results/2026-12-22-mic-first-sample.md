# The first captured sample on an idle microphone, 22 December 2026

The run of `docs/research/2026-12-22-mic-start.md`, section 5, item 1, for issue 1224 (AC-6).
Numbers only.

- Date: 22 December 2026, 12:15:33 to 12:44:44 CET.
- Machine: MacBookPro18,3 (10 cores), macOS 26.6.2, on mains power.
- Network: not used; every tap is cancelled before any audio is sent.
- Build: a release test copy from `72ab416`. The one commit after it at the time of the run,
  `218e008`, changes tests only.
- Method: `scripts/mic-first-sample.sh`, 20 synthetic taps 90 s apart, under `caffeinate -i`. The
  taps start inside the app, so the event tap's delivery of a real key is not in these numbers.
- Load: `iostat` every 5 s. The one-minute load was 8.5 at the start. No runner job ran.

## Result

Median / 90th percentile (nearest rank), in ms.

| Measure | All 20 taps | 16 taps, load under 20 | 14 taps, also CPU at least 10% idle |
| --- | --- | --- | --- |
| **Key-down to first sample, perf marks** | **57.2 / 109.5** | **54.5 / 76.1** | **54.5 / 68.0** |
| First sample, trace (`first_sample_ms`) | 55.4 / 87.6 | 53.4 / 75.0 | 53.4 / 65.8 |
| First 20 ms frame, trace (`first_audio_ms`) | 74.2 / 111.0 | 72.7 / 97.5 | 72.5 / 87.1 |
| First sample to first frame, trace | 21.1 / 23.3 | 21.1 / 21.5 | 21.1 / 21.4 |
| Key-down to the microphone's start call | 2.1 / 7.4 | 2.1 / 4.9 | 2.1 / 4.9 |
| Start call to first sample | 53.3 / 76.5 | 52.6 / 71.6 | 52.6 / 64.9 |

- **Under 50 ms:** 5 of all 20 taps; 4 of the 16.
- **Where the time goes:** macOS starting the input device is nearly all of it. HyperMe's own part,
  before the start call, is about 2 ms at the median.
- **The old measure reads high:** the first 20 ms frame reaches the dictation 21 ms after the first
  sample, at the median.
- **Clocks (AC-6):** the trace and the perf marks differ by 1.1 ms at the median, so the check
  (2 ms at the median) passed. On the 16 taps the most they differ is 4.6 ms.

## Taps under load

The load limit of 20 was set before the run, as its start condition. The CPU limit was chosen after
seeing the data, so it is only a check on the first. Load is the highest one-minute average, and
idle CPU the lowest sample, from 10 s before a tap to 5 s after it.

| Tap | First sample, marks | First sample, trace | First frame, trace | Start call | Load | Idle CPU | Marked |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 58.2 | 57.9 | 70.3 | 0.5 | 10.2 | 19% |  |
| 2 | 56.1 | 54.3 | 75.5 | 2.4 | 8.6 | 44% |  |
| 3 | 76.1 | 75.0 | 97.5 | 4.6 | 13.6 | 1% | CPU |
| 4 | 60.5 | 56.5 | 77.0 | 7.4 | 15.9 | 47% |  |
| 5 | 52.9 | 52.5 | 72.5 | 0.8 | 9.3 | 46% |  |
| 6 | 45.1 | 44.8 | 65.2 | 0.7 | 5.9 | 70% |  |
| 7 | 63.3 | 62.2 | 81.9 | 2.3 | 6.2 | 49% |  |
| 8 | 59.1 | 57.9 | 78.9 | 2.4 | 4.0 | 65% |  |
| 9 | 52.9 | 48.3 | 69.5 | 4.9 | 4.3 | 48% |  |
| 10 | 109.5 | 109.0 | 130.5 | 2.4 | 9.2 | 27% |  |
| 11 | 52.6 | 51.4 | 72.6 | 1.6 | 8.1 | 38% |  |
| 12 | 52.2 | 51.8 | 72.9 | 0.9 | 8.6 | 3% | CPU |
| 13 | 73.4 | 72.4 | 95.7 | 1.4 | 29.1 | 20% | load |
| 14 | 49.6 | 49.3 | 70.3 | 0.5 | 33.5 | 51% | load |
| 15 | 68.0 | 65.8 | 87.1 | 3.1 | 9.7 | 80% |  |
| 16 | 47.2 | 45.5 | 66.7 | 1.9 | 5.4 | 60% |  |
| 17 | 45.0 | 44.6 | 65.8 | 0.5 | 7.1 | 59% |  |
| 18 | 113.6 | 108.6 | 156.8 | 23.1 | 62.4 | 0% | load, CPU |
| 19 | 131.0 | 87.6 | 111.0 | 54.6 | 32.6 | 28% | load |
| 20 | 49.5 | 49.0 | 69.2 | 0.8 | 13.3 | 45% |  |

## What to keep in mind

- **Tap 10 took 109.5 ms with no heavy load in the log** (load 9.2, CPU at least 27% idle). It stays
  in every column. One slow start in 16 is too few to say how often this happens.
- **The 90th percentiles are rough:** with 14 to 20 taps each rests on one tap.
- **Under load the trace can read low.** It starts when the engine takes the key-down, not at the
  press. On tap 19 it read 87.6 ms where the marks read 131.0. A week of `first_sample_ms` will
  miss that wait.
- **Disk activity was not logged.** A disk search by another session ran on this Mac from about 12:18 for some
  minutes; those taps are judged by load and CPU only.
- These are synthetic taps on one Mac and its current input device. The week of real dictations
  still sets the budget.
