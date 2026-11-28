# Pill first frame and memory, 2026-11-28

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2
- Build: 2c5725b, release
- Tool: `scripts/measure-pill.sh` (20 hotkey taps in the app; `footprint`, `vmmap --summary`)

| Hotkey press to first pill frame | ms |
| --- | --- |
| Median | 80.8 |
| 90th percentile | 109.9 |
| Slowest | 197.1 |
| Taps timed / missed | 20 / 0 |

| Memory (app and its WebKit helpers) | Footprint | CG image regions |
| --- | --- | --- |
| Idle, pill hidden | 54.2 MB | none |
| After the pill showed | 65.5 MB | none |
| Home with Settings open | 111.5 MB | none |

Budgets: idle under 100 MB, Home open up to 130 MB.

Notes:

- Two earlier runs on the same build, same day: first frame median 95.2 and 75.8 ms, 90th
  percentile 118.3 and 130.6 ms; memory 54.4 / 64.4 / 108.5 MB. The manual numbers of the same
  day (idle 55 MB, Home with Settings 102 to 112 MB) agree.
- No process (the app or its WebKit helpers) had a "CG image" region at any of the three points,
  so the 8 MB region seen by hand does not come from showing the pill or opening Home.
- The time includes the microphone start (about 45 ms, docs/results/2026-11-26-mic-start-latency.md):
  the state machine shows Recording once capture has started.
