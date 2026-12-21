# Performance and fluidity, 21 December 2026

Feedback item 49 (owner, 17 December 2026; launched 21 December): is HyperMe light, quick and
fluid on the Mac? Part (a), the measurements. Numbers only. The ranked findings and their fixes
go to the coordinator, who brings them to the owner before any fix starts.

- Date: 21 December 2026.
- Machine: MacBookPro18,3, macOS 26.6.2, for the page frames and the timing log. GitHub-hosted
  `macos-26` (arm64) for idle.
- Network: the frames used none. The timing log covers whatever network the owner was on when
  he dictated. Idle used the runner's network, and no provider was called.
- Build: master at `b733d0f`, for the pages. Idle is from the 0.3.3 candidate (`493a116`).
- No test copy was started on the owner's Mac, and no window opened on his screen. The
  installed app was not touched. Its timing log was read only, numbers only.

## 1. The CLAUDE.md budgets

| Budget | Target | Measured | Source | Verdict |
| --- | --- | --- | --- | --- |
| Idle memory | under 100 MB | 20.0 MB (main process only, no window) | `idle-check.yml`, run 50649332003, 3 rounds of 180 s a side | holds for the main process; whole app not measured since 27 Nov (below) |
| Idle CPU | near 0% | 0.019% (rounds 0.011 to 0.033%), 0.43 wake-ups/s | same run | holds |
| Key-down to recording | under 50 ms | median 73 ms, 90th 124 ms, none of 47 under 50 ms (minimum 57 ms); 0% over 150 ms | `timing.tsv` `first_audio_ms`, last 7 days | missed by every dictation |
| Key release to cleaned text | under 800 ms | median 539 ms, 90th 969 ms, 21.3% over 800 ms | `timing.tsv` `total_ms`, last 7 days (47 dictations) | median holds, tail misses |

The whole log, 29 November to 18:37 on 21 December, about 22 days (488 dictations; 487 with a key-down time): key-down median 83 ms, 90th 264 ms, 20.9% over 150 ms.
Release to text: median 562 ms, 90th 867 ms, 13.3% over 800 ms.

By provider, last 7 days:

| Speech + cleanup | Dictations | Key-down median / 90th ms | Release to text median / 90th ms | Over 800 ms |
| --- | --- | --- | --- | --- |
| Speechmatics + Groq | 44 | 67 / 124 | 531 / 842 | 15.9% |
| Speechmatics + Anthropic | 1 | 76 (one dictation) | 952 (one dictation) | - |
| AssemblyAI + Anthropic | 2 | 61 and 83 (the two dictations) | 2365 and 2451 (the two) | both, each about 100 words |

Dictations of 40 words or fewer, last 7 days (18): release to text median 324 ms, 90th 815 ms.

Percentiles are nearest rank, as the budget report and Diagnostics count them. The log was cut at
18:37 local time on 21 December 2026, when this file was written; AssemblyAI dictations logged
later that evening move the 7-day tail a lot, so read these as that moment's numbers.

Notes:
- `first_audio_ms` is key-down to the first captured frame. The budget report's key-down measure
  is the trace store's microphone span. They are close, not the same.
- The idle check starts the binary with no window, so the WebKit helpers (GPU, Networking, one
  WebContent per open page) are left out. The last whole-app footprint is from 27 November
  (`2026-11-27-idle-memory-hands-free.md`, build 442e2af): 60.5 MB in all with the pill page
  loaded and no other window, 0.04% CPU; `2026-11-27-diagnostics-live.md` has about 60 MB with
  Settings closed (its 77.8 MB is RSS, which counts shared pages and is not the budget's measure).
  An earlier build, after dictation, summed to 109 MB with a second WebContent process that was
  never identified. The native bubble, the native quick panel (spec 1049) and the pages added
  since have not been measured together.
- The nightly budget report (`scripts/budget-nightly.sh`) is not installed on this Mac. There is
  no report tool in `HyperMe Dev/tools` and no `Logs/HyperMe/budgets`, so no report has read the
  trace store here.

## 2. The web pages' frames

These numbers come from headless WebKit (Playwright 1.59.1, WebKit 2272), the engine of the app's
web view. It ran the built pages with `app/ui-tests/mock-tauri.js`, at device scale 2, light
appearance, viewport 900x600 (pill 360x60, sheet 420x520). Each scenario ran three times; the
ranges below cover all three.

How the numbers were taken:
- Frame intervals come from a `requestAnimationFrame` loop.
- Input to frame runs from the page's own handler to the second animation frame after it. One
  frame is about 17 ms, so 25 to 33 ms means the change was on screen one or two frames after
  the input.
- The probe script is in the session notes, not in the repository.

| Scenario | Frame rate | 95th frame | Longest | Frames over 20 ms / over 50 ms | Input to frame |
| --- | --- | --- | --- | --- | --- |
| Home, idle 3 s | 60.1 to 60.2 fps | 17 to 18 ms | 18 to 23 ms | 0-1 / 0 | - (no running animation) |
| Today, hover across the task rows, 3 passes | 63.1 to 63.4 fps | 18 ms | 18 to 24 ms | 0-3 / 0 | 31 ms median, 33 ms longest |
| Sidebar click to another section | - | - | - | - | 25 to 30 ms |
| History, 120 wheel steps over 2,000 items (5 pages loaded, 489 DOM nodes) | 60.0 fps | 17 to 18 ms | 18 to 23 ms | 0-1 / 0 | - |
| Web quick sheet, open (lazy import and rise) | 56.3 to 57.8 fps | 37 to 39 ms | 37 to 39 ms | 1-2 / 0 | 49 to 50 ms from the event to the first frame |
| Web quick sheet, tab click | - | - | - | - | 23 to 32 ms |
| Pill, bead to recording (animates `width`, `height`) | 51.3 to 61.2 fps | 18 to 19 ms | 18 to 103 ms (one run) | 0-1 / 0-1 | 24 to 28 ms |
| Voice canvas while recording | 29 to 31 redraws a second (capped at 30) | - | - | - | - |

What this cannot show:
- The native window's own resizes and moves. The NSPanel's `set_size` and `set_position`, the
  200 ms wait before it shrinks, and the native shadow's refresh at 40 and 220 ms all happen
  outside the page, and headless WebKit has a fixed viewport.
- A 120 Hz display. The headless frame clock is 60 Hz.
- The Swift bubble and the native quick panel. The rig's live checks (`scripts/rig-live.sh`) can
  reach them, but no frame measure exists there yet.
