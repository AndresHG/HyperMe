# Quick sheet live check (spec 391, slice 3), 4 December 2026

- Machine: MacBookPro18,3, macOS 26.6.2
- Build: 651bf25, release with `gate391`
- Tool: `scripts/gate-391.sh --only sheet`

| Click on the bubble to the sheet's first frame | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Opened | 32.7 | 38.1 | 79.9 | 14 |

| Closed by | Times |
| --- | --- |
| Bubble | 13 |
| Idle | 1 |

| Focus | |
| --- | --- |
| Gestures | click 27, entered 4, left 4 |
| Focus checks (at once and 300 ms later) | 70 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 0 / 0 |


Budget: click to first frame with content under 100 ms at the median (R-32); never active or key
(R-2).

The tables above are the second run (build 651bf25): 13 open-and-close clicks on the bubble, then
the pointer resting on the sheet for about 2½ minutes and moved away. The sheet closed by itself
285 s after it opened, about 2 minutes after the pointer left (R-26). The slowest open (79.9 ms)
is the first one, which loads the sheet's code (R-34).

The first run (build 82f2780) followed the full checklist, with TextEdit in front: 28 opens,
closed 15 times by a click on the bubble, 8 by a click outside (into TextEdit and onto the
desktop, each click landing where it was aimed), 4 by Esc, 1 by the start of a drag and 1 by the
idle timer. ↓, ⌘2 and ⌘4 moved the selection and switched the tabs, and a typed letter let the
keys go ("Click to choose"). Its timing marks were lost to a cleanup error of the session, not of
the app. Its idle close came 90 s after the pointer left, because the timer looked at the pointer
only every two minutes; 651bf25 looks every 5 s, and the second run shows the fix.

Not checked live: a second screen (none attached), and the hotkey closing the sheet (a gate
copy's hotkey does nothing; covered by tests).
