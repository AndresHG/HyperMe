# Hyper in the native bubble: the owner's gate (spec 391), 2026-12-04

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2
- Build: cb23a2f, release with `gate391`
- Tool: `scripts/gate-391.sh --only hyper`
- Phases logged: still 1253320.4691175001 alive 1253488.4697159168 listening 1253593.4705092085 gestures 1253698.4690532917 

| Idle (app and its new WebKit helpers) | Footprint | Footprint, app | CPU (share of one core) | CPU, app | Window |
| --- | --- | --- | --- | --- | --- |
| Hyper still | 63.3 MB | 24.0 MB | .020% | .020% | 100 s |
| Hyper alive | 63.3 MB | 24.0 MB | .062% | .037% | 80 s |
| Hyper listening | 63.3 MB | 24.0 MB | .787% | .762% | 80 s |

| Hotkey tap to | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Recording | 60.2 | 69.0 | 238.8 | 20 |
| Hyper's first listening frame | 60.6 | 69.4 | 239.6 | 20 |
| Pill's first frame | 73.7 | 87.9 | 279.9 | 20 |

| Focus | |
| --- | --- |
| Gestures | click 10, drag_ended 21, drag_started 21, entered 26, left 25 |
| Focus checks (at once and 300 ms later) | 205 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 21 / 21 |

| Drag | ms |
| --- | --- |
| Pointer event to bubble moved, median / 95th / slowest | 1.07 / 3.40 / 12.08 |
| Between moves, median / 95th | 8.34 / 9.13 |
| Steps / drags / longest drag | 12101 / 21 / 89.0 s |

Budgets: idle within 2 MB of the bead (74.3 MB, gate of 3 December 2026) and 0.0% CPU (R-34,
R-35); key-down to recording under 50 ms and the first listening frame no slower than 0.1's pill
(111.9 ms median, same gate) (R-50, R-52); never active or key (R-2).

## Verdict

- **R-34 passes.** Idle footprint of the copy and its new WebKit helpers is 63.3 MB in every mode,
  11 MB under the bead (74.3 MB). Hyper's layers do not grow it between still, alive and listening.
- **R-35 passes for still** (0.020% of one core over 100 s, the app's own housekeeping; nothing is
  animated). Alive costs 0.062% (the render server runs the repeating animations); listening
  0.79%, which is during dictation and not idle.
- **Key-down to recording misses (R-50, R-52), as before Hyper.** Tap to recording is 60.2 ms median against 50 ms. Recording
  comes before anything is drawn, and the native bubble gate of 3 December 2026 read 66.8 ms (the
  0.1 bead 70.2 ms), so the miss is in the path to recording, not in Hyper.
- **The first listening frame passes (R-50).** Hyper's first listening frame is 60.6 ms median, 0.4 ms after recording and
  51 ms faster than 0.1's pill (111.9 ms). The web pill, still drawn alongside, is 73.7 ms.
- **R-2 passes.** 205 focus checks over 10 clicks and 21 drags: HyperMe was never active and no
  HyperMe window was key. Clicks only log in this copy.
- Drags follow the pointer in 1.07 ms median (3.40 ms at the 95th), over 12,101 steps.

## Owner's decision

On the two numbers that are not 0.0% or under 50 ms, alive at 0.062% CPU (R-35) and key-down to
recording at about 60 ms (R-50, R-52, already over before Hyper), the owner chose "Accept both
(Recommended)": Hyper merges with these numbers, and a separate task works on getting recording
under 50 ms (owner, 4 December 2026, relayed by the 0.2 coordinator). On the look: "Looks great. I
think we want to change the dictation animation, and on waiting, I would like to include some
Hyper small movement from time to time (small move and only from time to time) ... The rest looks
great" (same day).
