# Quick panel, slice 0 (spec 1049): the web panel's baseline and the child-window spike

- Date: 18 December 2026
- Machine: GitHub-hosted runner, macOS 26.7.3 (25G342), Apple M1 (Virtual)
- Build: 0de0cc2, release; the rig build (`--features rig,custom-protocol`) for the baseline, the
  `gate391` build for the by-hand run
- Tool: `scripts/quick-panel-spike.sh`, in `.github/workflows/quick-panel-spike.yml`
- Run: <https://github.com/AndresHG/HyperMe/actions/runs/50180508165> (artifact `quick-panel-spike`)
- Not checked: macOS 13 to 15 (no runner has them); the owner's Mac (runs A and B, scheduled by the
  coordinator)

## Today's web panel (the baseline for R-18 to R-21)

20 opens of 20, by real clicks on Hyper (the gesture helper), each closed with Escape
(`HYPERME_DEV_KEYS=1`). Times run from the `click` mark to the `drawn sheet` mark.

| Click on Hyper to the panel's first frame with content | First open | Median | 90th | Slowest | Timed (after the first) |
| --- | --- | --- | --- | --- | --- |
| ms | 245.3 | 42.4 | 58.8 | 113.9 | 19 |

| State | App (MB) | App and WebKit helpers (MB) | Processor, app and helpers, over 30 s (% of one core) |
| --- | --- | --- | --- |
| Hyper alone, settled | 21.6 | 52.9 | 0.76 |
| Panel open (20th open, 2 s after) | 21.5 | 64.0 | 0.56 |
| 30 s after it closed | 21.4 | 61.1 | 0.20 |

The same run's `gate-391.sh --only sheet` (below) gives 42.6 ms at the median over 21 opens, and
49.1, 58.7 and 55.6 MB for the gate copy and its helpers.

## The child-window spike (7.4, risk 1)

A 96 pt stand-in for Hyper, at the level below the Dock's, with a 420 × 520 non-activating child
panel 8 pt to its left. A press calls `performDrag(with:)`. The pointer is posted at the HID level:
leftwards across the screen, then back to the right.

| | |
| --- | --- |
| Display frames sampled (CVDisplayLink, window-server bounds) | 1997 |
| Frames where Hyper moved | 812 |
| Of those, the child's offset changed by over 1 pt | 0 |
| Main-thread timer ticks during the drag | 2807 |
| Drag events this program received during the drag | 838 |
| Hop to Hyper's other side, mid-drag | yes |
| Shrink from 520 to 400 pt, mid-drag | yes |
| Child's offset from Hyper (x) before the hop / after the hop / after the shrink | −428 / 102 / 111 (expected −428 / 104 / 104) |

The three questions:

1. **Does the child follow in the same frame?** Yes. In 812 display frames where the window server
   moved Hyper, the child's offset never changed.
2. **Does Swift get pointer samples while the window server drags?** Yes. `performDrag(with:)`
   returns at once (in under a millisecond) and the window server goes on dragging. The main thread runs throughout
   (2807 timer ticks), and a local monitor sees the drag events (838).
3. **Can the child be re-framed mid-drag?** Yes, and it stays attached afterwards, but **not to
   1 pt from the press-and-pointer frame**. Placed from "the frame at the press plus the pointer's
   move" (5.2), the hop landed 2 pt off and the shrink 7 pt off. Each then held its wrong offset
   for the rest of the drag. The window server's Hyper is not where press-plus-pointer puts it.

**Decision for 5.2:** the child-window path ships on macOS 26; the hide-and-show fallback is not
needed there. One change for slice 1: the hop and the shrink take Hyper's frame from the window
server (`CGWindowListCreateDescriptionFromArray` on Hyper's window number, read in the same pass),
not from press plus pointer. That holds R-19's 1 pt; AC-6 checks it per frame. 5.2's text is
amended in the slice 1 PR.

## The text field, hidden and shown three times (7.4, risk 2)

| Round | Child is key | Field editor is the field's | A posted "x" landed |
| --- | --- | --- | --- |
| 1 | yes | yes | yes |
| 2 | yes | yes | yes |
| 3 | yes | yes | yes |

The vanishing cursor reported elsewhere did not show here. AC-9's live check still covers it.

## SwiftUI linked and never opened (7.3, risk 4)

| Idle 96 pt panel | Footprint, run 1 (MB) | Run 2 (MB) |
| --- | --- | --- |
| AppKit only | 7.36 | 7.34 |
| SwiftUI linked (an `NSHostingView` never built) | 7.37 | 7.37 |

**Decision for 7.3:** linking SwiftUI costs under 0.1 MB at rest, within R-20's 1 MB, so SwiftUI
in an `NSHostingView` is allowed by 7.3. AppKit stays the default; a slice that wants SwiftUI
says why in its PR.

## The owner's by-hand run, played on the runner first

`scripts/gate-391.sh --only sheet` with stdin from the script. The gesture helper does the person's
steps: 20 clicks on Hyper, each closed by a click on the desktop; a 21st click left open; a click
outside. Exit 0, passed. 21 opens, 21 closed by a click outside. HyperMe was never active or key,
over 172 focus checks.

| Copy and its WebKit helpers | Memory (MB) | CPU over 30 s (% of one core) |
| --- | --- | --- |
| Hyper alone, settled | 49.1 | 0 |
| Panel open | 58.7 | 0.06 |
| 30 s after it closed | 55.6 | 0.13 |

The first runner pass counted the copy alone (19 MB): the `--only sheet` path never listed the
WebKit processes from before the copy started. It now lists them, and writes n/a, which fails
the run, when no helper is found.
