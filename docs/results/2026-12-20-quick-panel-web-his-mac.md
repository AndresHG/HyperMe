# Quick sheet live check (spec 391, slice 3), 2026-12-20

- Machine: MacBookPro18,3, macOS 26.6.2
- Build: master 32a89f2, release with `gate391` (spec 1049, slice 0's run A, by hand on the owner's Mac)
- Script: `scripts/gate-391.sh` at 4648e24 (with `LC_NUMERIC=C`, #1152)
- Tool: `scripts/gate-391.sh --only sheet`

| Click on the bubble to the sheet's first frame | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Opened | 31.2 | 33.3 | 242.5 | 31 |

| Copy and its WebKit helpers (spec 1049, slice 0) | Memory (MB) | CPU over 30 s (% of one core) |
| --- | --- | --- |
| Hyper alone, settled | 52.6 | 0 |
| Panel open (over 100 s) | n/a | n/a |
| 30 s after it closed | 78.6 | 0 |

The open row is n/a because the panel was not open for the whole 100 s window after step 3's
Return, so the script took no reading. The same script reads that row when the panel stays open:
56.9 MB and 0.06 % in the hosted machine pass under es_ES (run 50629225294).
The second run (2026-12-20-quick-panel-web-his-mac-2.md) reads it: 85.2 MB.

| Closed by | Times |
| --- | --- |
| Bubble | 4 |
| Outside | 27 |

| Focus | |
| --- | --- |
| Gestures | click 35, clicked_outside 27, entered 30, left 30 |
| Focus checks (at once and 300 ms later) | 244 |
| HyperMe active, bubble key or any HyperMe window key | 0 |
| Drags started / ended | 0 / 0 |

| Drag | ms |
| --- | --- |
| Pointer event to bubble moved, median / 95th / slowest | nan / nan / nan |
| Between moves, median / 95th | nan / nan |
| Steps / drags / longest drag | 0 / 0 / 0.0 s |

Budget: click to first frame with content under 100 ms at the median (R-32); never active or key
(R-2).
