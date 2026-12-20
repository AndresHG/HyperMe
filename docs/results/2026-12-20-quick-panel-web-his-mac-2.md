# Quick sheet live check (spec 391, slice 3), 2026-12-20, second run

- Machine: MacBookPro18,3, macOS 26.6.2
- Build: master 32a89f2, release with `gate391` (spec 1049, slice 0's run A again, by hand on the owner's Mac, for the open row)
- Script: `scripts/gate-391.sh` at 4648e24 (with `LC_NUMERIC=C`, #1152)
- Tool: `scripts/gate-391.sh --only sheet`

| Click on the bubble to the sheet's first frame | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Opened | 48.0 | 55.3 | 113.7 | 21 |

| Copy and its WebKit helpers (spec 1049, slice 0) | Memory (MB) | CPU over 30 s (% of one core) |
| --- | --- | --- |
| Hyper alone, settled | 52.3 | 0 |
| Panel open (over 100 s) | 85.2 | .04 |
| 30 s after it closed | 77.2 | .03 |

| Closed by | Times |
| --- | --- |
| Outside | 21 |

| Focus | |
| --- | --- |
| Gestures | click 21, clicked_outside 21, entered 25, left 25 |
| Focus checks (at once and 300 ms later) | 184 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 0 / 0 |

| Drag | ms |
| --- | --- |
| Pointer event to bubble moved, median / 95th / slowest | nan / nan / nan |
| Between moves, median / 95th | nan / nan |
| Steps / drags / longest drag | 0 / 0 / 0.0 s |

Budget: click to first frame with content under 100 ms at the median (R-32); never active or key
(R-2).
