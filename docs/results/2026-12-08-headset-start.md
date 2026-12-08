# A Bluetooth headset's microphone starts late (#645), 8 December 2026

Measured with `hyperme-quality mic-start` (spec 671, slice 0, AC-8), release build at 69b6206,
on the owner's Mac, from 16:09 CET, with music playing aloud in the room and no dictation. Each
start is held 1.5 s. Numbers only: no audio was kept and nothing was sent. Every start is in
[2026-12-08-headset-start.tsv](2026-12-08-headset-start.tsv).

- Machine: MacBook Pro (MacBookPro18,3), Apple M1 Pro, macOS 26.6.2
- Inputs: a Bluetooth headset (wireless earbuds, the system's default input) and the built-in
  microphone. The app's capture code is used unchanged: the stream is built once, then `play` on
  start and `pause` on stop, as shipped in 0.2.0.
- Network: not involved
- Run: 959 s, exit 0, 55 of 55 starts recorded; the tool's void rule says the run counts.

Times are from the start call. "Play returned" is when the stream's `play` returned; "first
sample" is the first audio callback; "first sound" is the first 20 ms frame that is not all
zeros.

| Input | Pause between starts | Starts | Play returned, median / p90 | First sample, median / p90 | First sound, median / p90 | First sound, min to max | Shape |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Headset | 3 s | 20 | 50 / 79 ms | 274 / 330 ms | 840 / 972 ms | 755 to 1030 ms | zeros: 20 |
| Headset | 30 s | 10 | 100 / 115 ms | 286 / 318 ms | 853 / 899 ms | 793 to 916 ms | zeros: 10 |
| Headset | 90 s | 5 | 99 / 113 ms | 298 / 336 ms | 839 / 881 ms | 796 to 881 ms | zeros: 5 |
| Built-in | 3 s | 20 | 65 / 76 ms | 65 / 75 ms | 86 / 97 ms | 68 to 128 ms | on time: 20 |

Gap from the first sample to the first sound (buffers that arrive but carry only zeros):

| Input | Pause | Median | Min to max |
| --- | --- | --- | --- |
| Headset | 3 s | 571 ms | 480 to 725 ms |
| Headset | 30 s | 551 ms | 501 to 699 ms |
| Headset | 90 s | 541 ms | 501 to 581 ms |
| Built-in | 3 s | 21 ms | 16 to 22 ms |

## What the numbers say

- Every headset start is late in the same shape: `play` returns fast, the first callback comes
  at about 280 ms, and then about 550 ms of all-zero buffers follow before real sound. The
  "blocks" and "silent" shapes did not occur.
- The pause before a start makes no difference (median 839 to 853 ms at 3 s, 30 s and 90 s), so
  the headset does not stay ready between starts while the stream is paused.
- About 0.85 s at the start of every headset dictation is lost; the built-in microphone loses
  about 0.09 s. A "Hyper" said at key-down falls inside the lost part.
- During the run the headset's playback dropped in volume and quality at each start and came
  back at each stop (the owner heard it): macOS moves the headset to its call mode while its
  microphone is open.

## Not measured here

- Whether keeping the stream running between dictations removes the gap (the fix #645 designs).
- Other Bluetooth headsets, or the headset as input with another output.
