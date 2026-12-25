# Quick panel: how soon the native panel shows (spec 1049, AC-13)

- Date: 25 December 2026
- Machine: GitHub-hosted runner `macos-26-arm64` (image 20261215.0569), macOS 26.7.3 (25G342), a
  virtual machine; its chip is not in the log
- Build: df5000d, the rig build. ede886c, #1330's head, differs from it in two end to end scripts, a
  Swift test, the spec and the approved images; no app code and no live script
- Tool: run 2g of `scripts/rig-live.sh`, `live::panel_open_ms`
- Run: <https://github.com/AndresHG/HyperMe/actions/runs/51739706395>, green at the first try, every check of it
- Not checked here: the owner's Mac, a 120 Hz display (#1506), memory and CPU (#1458)

## What was measured

Real clicks on Hyper, each panel closed with a real Escape. The time runs from the click to the
panel's first frame with content, by the app's own marks, both taken two display refreshes after the
content is drawn. The web panel's time also counts its page's call to Rust, a few ms.

The two panels take turns on the same runner: six starts of the app each, and in each start a first
open and ten more.

## Result: green, and the native panel is a little slower

The rule: red when the native panel's median over the 60 ordinary opens is more than one frame
(16.7 ms) slower than the web panel's, or when an open is missing. The first opens are printed and
not judged.

**In ordinary opens the native panel is slower than the web one, by 4.8 ms at the median** (interval
2.4 to 7.0, which leaves out 0). That is less than one frame, so the rule holds, but it is not "no
slower": the first rule would have been red here too. The native median was the higher one in all
six starts. For the first open the interval holds 0, so this run does not say which panel is faster.

| | Web panel, median (ms) | Native panel, median (ms) | Native slower by (ms) | 95% interval |
| --- | --- | --- | --- | --- |
| Ordinary opens, 60 each | 53.1 | 57.9 | 4.8 | 2.4 to 7.0 |
| First opens, 6 each, not judged | 197.5 | 157.9 | -39.6 | -98.5 to 44.8 |

The median of the ten ordinary opens, start by start:

| Start | 1 | 2 | 3 | 4 | 5 | 6 | Spread |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Web panel (ms) | 53.8 | 51.2 | 53.5 | 51.8 | 52.9 | 54.3 | 3.1 |
| Native panel (ms) | 54.7 | 58.7 | 59.0 | 56.1 | 55.2 | 58.9 | 4.3 |

The interval draws the opens again without regard to the start they came from. So the
starts were compared too: with a spread of 15 ms or more between a panel's medians the interval
would be too narrow, and the margin of one frame worth another look. That limit is not in the spec
or the script; the thread that wrote this set it for itself before the run. The spreads are 3.1 and
4.3 ms.

## The rule changed after results were seen

The first rule was "no slower at the median and on the first open", with one start a side. Live run
51713773706 (f202c1d, 25 December 2026) was red under it, twice:

| Try | Ordinary opens, web and native: median (ms) | First open, web and native (ms) |
| --- | --- | --- |
| First | 56.2 and 57.0, 19 opens each | 252.3 and 355.4 |
| Second | 53.0 and 59.3, 19 opens each | 150.5 and 113.5 |

The first opens pointed in opposite directions, and one a side cannot tell the panels apart. So the
coordinator changed the rule the same day: six starts a side, a margin of one frame for the ordinary
opens, the first opens only reported (spec 1049, R-18). Those two tries are not in the result above:
they were made on an older commit and with another number of starts.

## What this does not say

- Nothing about the owner's Mac: this is a virtual machine with another display.
- Nothing about which panel's first open is faster: six a side are too few to tell.
