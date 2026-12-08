# The microphone start with a Bluetooth headset after the fix (#645 AC-8), 8 December 2026

Measured with `hyperme-quality mic-start --only headset --headset default --as-dictation`
(spec 671, slice 0), release build at cd8e14c (the 0.3.0 install build), on the owner's Mac,
from about 23:15 CET, with music playing aloud in the room and no dictation. Each start is held
1.5 s. Numbers only: no audio was kept and nothing was sent. Every start is in
[2026-12-08-headset-start-after-fix.tsv](2026-12-08-headset-start-after-fix.tsv).

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, macOS 26.6.2
- Input: a Bluetooth headset as the system's default input. `--as-dictation` chooses the
  microphone as a dictation does with "With Bluetooth headphones, listen with the Mac's
  microphone" on (the default), so the built-in microphone is expected.
- Network: not involved
- Run: exit 0, 35 of 35 starts recorded; the tool's void rule says the run counts. The headset
  disconnected for about 10 s during the second round and came back; no start was affected.

| Pause between starts | Starts | Play returned, median / p90 | First sample, median / p90 | First sound, median / p90 | First sound, min to max | Shape |
| --- | --- | --- | --- | --- | --- | --- |
| 3 s | 20 | 58 / 67 ms | 56 / 66 ms | 78 / 87 ms | 66 to 94 ms | on time: 20 |
| 30 s | 10 | 76 / 82 ms | 72 / 80 ms | 93 / 101 ms | 77 to 107 ms | on time: 10 |
| 90 s | 5 | 78 / 88 ms | 78 / 85 ms | 99 / 104 ms | 85 to 104 ms | on time: 5 |

## What the numbers say

- All 35 starts recorded from the built-in microphone and none from the headset, so the
  headset's microphone was never opened and its audio never dropped to call quality.
- First sound is under 150 ms at the median in every round (78, 93 and 99 ms), against about
  840 ms before the fix ([2026-12-08-headset-start.md](2026-12-08-headset-start.md)). AC-8
  passes.
- A Mac with only a headset, or with its lid closed, still uses the headset and its late start;
  this run does not measure that case.
