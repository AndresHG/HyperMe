# Native bubble gate (spec 391, slice 1a), 2026-12-03

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2
- Build: 07e1870 with `bundle.macOS.minimumSystemVersion` 13.0 (committed after the run), release with `gate391`
- Tool: `scripts/gate-391.sh` (`footprint`, `ps`, perf marks, the gate's log)

| Idle, 100 s (app and its new WebKit helpers) | Footprint | CPU time (share) |
| --- | --- | --- |
| 0.1 bead (preview off) | 74.3 MB | 3.14 s (3.140%) |
| Native bubble | 58.5 MB | 0.42 s (0.420%) |
| Native bubble, ringed | 58.5 MB | 0.35 s (0.350%) |

| Hotkey tap to | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Recording, 0.1 bead | 70.2 | 370.6 | 370.6 | 6 |
| Recording, native bubble | 66.8 | 74.1 | 177.5 | 20 |
| Pill's first frame, 0.1 bead | 111.9 | 118.6 | 118.6 | 5 |
| Pill's first frame, native bubble | 150.1 | 175.7 | 206.0 | 20 |

| Focus | |
| --- | --- |
| Gestures | drag_ended 2, drag_started 2, entered 6, left 6, screens_changed 4 |
| Focus checks (at once and 300 ms later) | 40 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 2 / 2 |

| Drag | ms |
| --- | --- |
| Pointer event to bubble moved, median / 95th / slowest | 0.11 / 3.87 / 13.27 |
| Between moves, median / 95th | 8.59 / 9.56 |
| Steps / drags / longest drag | 284 / 2 / 1.5 s |

Budgets: idle within 2 MB of the bead and 0.0% CPU (R-34, R-35); key-down to recording under
50 ms and the pill's first frame no slower than 0.1 (R-50, R-52); the bubble under the pointer at
the display's rate (R-33); never active or key (R-2).

## Verdict: not passed

| Budget | Result |
| --- | --- |
| Idle memory within 2 MB of the bead (R-34) | Pass: 58.5 MB against 74.3 MB |
| Idle CPU 0.0% (R-35) | Miss: 0.42% (0.35% ringed); the 0.1 bead itself measured 3.14% in the same window |
| Key-down to recording under 50 ms (R-50) | Miss for both: median 66.8 ms native, 70.2 ms bead; unchanged by the bubble |
| Pill's first frame no slower than 0.1 (R-52) | Miss: median 150.1 ms against 111.9 ms (the bead run timed only 5 of 20 taps) |
| Bubble under the pointer at the display rate (R-33) | Pass: 0.11 ms median from event to move, moves every 8.6 ms (120 Hz) |
| Never active or key (R-2) | Pass: 0 of 40 checks |

Gestures were fewer than planned: 2 drags (the longest 1.5 s, no 30 s drag), 6 hovers, no
clicks. The first attempt the same day failed at launch: tauri-build set the release deployment
target to 10.13, so the Swift concurrency library was looked up through `@rpath`; fixed by
`bundle.macOS.minimumSystemVersion` 13.0 before this run.

## Gesture rerun, same day (`scripts/gate-391.sh --only gestures`, same build)

The owner never saw the run's notifications: `display notification` from `osascript` posts as
Script Editor, which has no entry in this Mac's Notifications settings, so macOS dropped them
(whether a Focus was on could not be read; its state is protected). The gestures above are
therefore not the owner's. The rerun told him when to start and stop in the session instead.

| Focus | |
| --- | --- |
| Gestures | drag_ended 3, drag_started 3, entered 6, left 6 |
| Focus checks (at once and 300 ms later) | 35 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 3 / 3 |

| Drag | ms |
| --- | --- |
| Pointer event to bubble moved, median / 95th / slowest | 0.57 / 9.47 / 28.17 |
| Between moves, median / 95th | 8.86 / 10.16 |
| Steps / drags / longest drag | 301 / 3 / 1.0 s |

Again far fewer gestures than asked (10 hovers, 10 clicks, 10 drags and one of 30 s): no click
reached the test bubble. Not explained yet; the owner's own HyperMe draws its bubble at the same
bottom-centre spot, so his gestures may have gone to his copy.

## Pill first frame, cause and fix (R-52), same day

Copies of 20 hotkey taps each (`HYPERME_PERF_TAPS`), ms from the tap:

| Copy | Recording, median / 90th | Pill's first frame, median / 90th | Timed |
| --- | --- | --- | --- |
| Native bubble, panel ordered out at rest (before) | 75.6 / 87.3 | 158.0 / 170.5 | 20 |
| 0.1, "Show while idle" off (panel ordered out) | 77.5 / 86.1 | 162.1 / 173.7 | 20 |
| Native bubble, empty panel kept on screen (after) | 70.2 / 86.9 | 87.2 / 106.8 | 18 |
| 0.1 bead, same build | 67.3 / 75.8 | 94.0 / 108.0 | 20 |

The cost was waking WebKit in an ordered-out panel, not the bubble: 0.1 with its panel ordered
out is as slow. With the empty panel kept on screen (no shadow, letting clicks through) the first
frame is no slower than the bead's: R-52 passes. Key-down to recording is unchanged, and still
over R-50's 50 ms for both, as before this work. Two taps of the "after" copy were not timed; it
started behind the keychain prompt that follows each rebuild, which likely cut its run short.

This build also has the window server's drag and the 60 pt cell; its drag and focus are not
measured yet (the next gesture run waits for the new look).
