# Quick panel, slice 0 (spec 1049): the web panel's baseline and the child-window spike

- Date: 18 December 2026
- Machine: GitHub-hosted runner, macOS 26.7.3 (25G342), Apple M1 (Virtual)
- Build: b61fab4, release; the rig build (`--features rig,custom-protocol`) for the baseline, the
  `gate391` build for the by-hand run
- Tool: `scripts/quick-panel-spike.sh`, in `.github/workflows/quick-panel-spike.yml`
- Run: <https://github.com/AndresHG/HyperMe/actions/runs/50202182664> (artifact `quick-panel-spike`).
  The run before it, <https://github.com/AndresHG/HyperMe/actions/runs/50190435494>, found the cause
  of the drift (below).
- Not checked: macOS 13 to 15 (no runner has them); the owner's Mac (runs A and B, scheduled by the
  coordinator). Everything here holds on the runner; the owner's Mac confirms it.
- Not measured in slice 0: the resize cursor of 5.3, and the text caret drawn on screen (the
  text-field rounds check key status, the field editor and typed text, not a drawn caret).

## Today's web panel (the baseline for R-18 to R-21)

20 opens of 20, by real clicks on Hyper (the gesture helper), each closed with Escape
(`HYPERME_DEV_KEYS=1`). Times run from the `click` mark to the `drawn sheet` mark.

| Click on Hyper to the panel's first frame with content | First open | Median | 90th | Slowest | Timed (after the first) |
| --- | --- | --- | --- | --- | --- |
| ms | 596.0 | 56.0 | 66.6 | 116.0 | 19 |

The median moves between runner runs: 42.4, 43.0 and 56.0 ms over the last three, all under R-32's
100 ms. Slice 1 compares with that spread, not with one number.

| State | App (MB) | App and WebKit helpers (MB) | Processor, app and helpers (% of one core) |
| --- | --- | --- | --- |
| Hyper alone, settled (over 30 s) | 21.2 | 50.4 | 0.33 |
| Panel open (20th open, 2 s after; over 100 s, as R-21) | 21.2 | 59.2 | 0.63 |
| 30 s after it closed (over 30 s) | 21.3 | 56.4 | 0.26 |

The same run's `gate-391.sh --only sheet` (below) gives 47.5 ms at the median. It is not the same
measure: it times all 21 opens, the first included, and rounds its percentiles, where the table
above leaves the first open out.

## The child-window spike (7.4, risk 1)

A 96 pt stand-in for Hyper, at the level below the Dock's, with a 420 × 520 non-activating child
panel 8 pt to its left. A press calls `performDrag(with:)`. The pointer is posted at the HID level,
leftwards across the screen, then back to the right: 840 events paced for 120 a second, of which the
runner managed 32 a second (25.9 s in all, steps of about 1.8 pt), so the display, at about
60 frames a second, saw Hyper move in most frames.

| | |
| --- | --- |
| Display frames sampled (CVDisplayLink, window-server bounds) | 2005 |
| Frames where Hyper moved (outside the 150 ms after a re-frame) | 791 |
| Of those, the child's offset changed by over 1 pt | 0 |
| Main-thread timer ticks during the drag | 2372 |
| Drag events this program received during the drag | 837 |
| Hop to Hyper's other side, mid-drag | yes |
| Shrink from 520 to 400 pt, mid-drag | yes |
| Child's offset from Hyper after the hop / the shrink / the drop | 104, −424 / 104, −304 / 104, −304 (asked 104, −424 / 104, −304) |

The three questions:

1. **Does the child follow in the same frame?** Yes. In 791 display frames where the window server
   moved Hyper, the child's offset never changed.
2. **Does Swift get pointer samples while the window server drags?** Yes. `performDrag(with:)`
   returns at once (in under a millisecond) and the window server goes on dragging. The main thread
   runs throughout (2372 timer ticks), and a local monitor sees the drag events (837).
3. **Can the child be re-framed mid-drag?** Yes, to the point, **when it is placed from Hyper's
   frame as AppKit holds it** (`hyper.frame`).

How the third answer was found. Run 50190435494 placed the hop from the press frame plus the
pointer's move (5.2) and the shrink from the window server's frame. Both were off, each by exactly
the gap between the frame used and AppKit's `hyper.frame` at that moment:

| Re-frame | Frame used (x) | AppKit's `hyper.frame` (x) | Offset asked | Offset held |
| --- | --- | --- | --- | --- |
| Hop, press plus pointer | 426.4 | 433.0 | 104 | 97 (104 − 6.6) |
| Shrink, window server | 602.0 | 600.0 | 104 | 106 (104 + 2) |

So the window server keeps the child at its offset from the parent's frame as AppKit last holds it,
not from where the parent is on screen. Run 50202182664 placed both from `hyper.frame`, and both
held 104 exactly, though at the shrink AppKit's frame was 12 pt behind the window server's (590
against 602). The spike now fails past 1 pt.

**For 5.2 (slice 1):** during a drag, the hop and the shrink take Hyper's frame from `hyper.frame`,
not from press plus pointer and not from the window server. Press plus pointer stays only for
deciding *when* to hop. With that, R-19's 1 pt held on the runner. The child-window path is the one
to build; whether the hide-and-show fallback is needed on the owner's Mac waits for run B. 5.2's
text is amended in the slice 1 PR.

## The text field, hidden and shown three times (7.4, risk 2)

| Round | Child is key | Field editor is the field's | A posted "x" landed |
| --- | --- | --- | --- |
| 1 | yes | yes | yes |
| 2 | yes | yes | yes |
| 3 | yes | yes | yes |

This checks focus and typing, not that a caret is drawn on screen. AC-9's live check covers the
drawn caret.

## SwiftUI linked and never opened (7.3, risk 4)

| Idle 96 pt panel | Footprint, run 1 (MB) | Run 2 (MB) |
| --- | --- | --- |
| AppKit only | 7.34 | 7.32 |
| SwiftUI linked (an `NSHostingView` never built) | 7.32 | 7.34 |

**Decision for 7.3:** linking SwiftUI costs under 0.1 MB at rest (the same in three runs), within
R-20's 1 MB, so SwiftUI in an `NSHostingView` is allowed by 7.3. AppKit stays the default; a slice
that wants SwiftUI says why in its PR.

## The owner's by-hand run, played on the runner first

`scripts/gate-391.sh --only sheet` with stdin from the script. The gesture helper does the person's
steps: 20 clicks on Hyper, each closed by a click on the desktop; a 21st open left for 100 s; a
click outside. On his Mac the step reads: click the terminal first, then Hyper, then press Return,
so the click that focuses the terminal does not close the panel. The script checks the panel is
open at the start and the end of the 100 s, and writes n/a, which fails the run, otherwise. Exit 0,
passed. 21 opens, 21 closed by a click outside. HyperMe was never active or key, over 172 focus
checks.

| Copy and its WebKit helpers | Memory (MB) | CPU (% of one core) |
| --- | --- | --- |
| Hyper alone, settled (over 30 s) | 49.1 | 0 |
| Panel open (over 100 s) | 58.6 | 0.12 |
| 30 s after it closed (over 30 s) | 54.6 | 0 |

An early runner pass counted the copy alone (19 MB): the `--only sheet` path never listed the
WebKit processes from before the copy started. It now lists them, and writes n/a, which fails
the run, when no helper is found.
