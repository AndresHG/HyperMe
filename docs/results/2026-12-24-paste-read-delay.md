# When an app reads the clipboard after a paste, 24 December 2026

For [#1390](https://github.com/AndresHG/hyperme/issues/1390): how long HyperMe should leave a
dictation on the clipboard before it puts the user's own contents back (`RESTORE_AFTER`).

- **Machine:** the maintainer's Mac, HyperMe 0.3.4 in daily use. No network in this step.
- **Source:** macOS's own log, read once, read only. It keeps these lines for some hours only.
- **Set:** all 32 dictations of that day still in the log, all into one Electron app (Claude).
- **Measure:** from the start of the trace's insert step to the app's read of the clipboard.

| Pastes | Read after | Pasted again by hand within 10 s |
| --- | --- | --- |
| 30 | 29 to 382 ms | none seen |
| 1 | 413 ms | yes |
| 1 | 552 ms | yes |

| Wait | Read before the wait ended | Read after it |
| --- | --- | --- |
| 500 ms (before) | 31 of 32 | 1 |
| 2 s (after) | 32 of 32 | 0 |

**What it does not show**

- The 2 s row is worked out from the same 32 times, not from a second run.
- The 413 ms paste was read in time and still did not appear. Why is not known; the longer wait may
  not help it.
- One app, one day, 32 pastes. The slowest read possible is not known: 2 s is about 3.6 times the
  slowest one seen, not a measured limit.
- Pastes older than the log cannot be counted: the trace says "pasted" for all of them (#1396).

**Cost:** none from key release to text. For 2 s after a dictation, instead of 0.5 s, ⌘V by hand
pastes the dictation (#1395), and the old clipboard's contents stay in memory.
