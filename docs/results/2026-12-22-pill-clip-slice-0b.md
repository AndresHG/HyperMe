# Pill clip design, slice 0b (spec 1192)

The M-sized check of the clip design before any product slice
(`specs/1192-pill-motion/spec.md`, "Slice 0b"). Numbers only. The thresholds and fallbacks below
were fixed in the spec before the run; this file does not change them.

- Run: not yet (`.github/workflows/pill-clip.yml`, by hand). Run id: —
- Runner: GitHub-hosted `macos-26`. macOS —, image —
- Display: — (slice 0 read 1024 x 768 at scale 1.00)
- Commit: —

## (a) Memory and CPU at the worst-case stage

- Run: not yet (`.github/workflows/pill-clip.yml`, label `pill-stage`, or by hand). Run id: —
- What runs: one rig build in the release profile on both sides, with `HYPERME_STAGE=worst` set on
  one side only (the web view at 3008 x 1692 pt), in alternating rounds; `HYPERME_PILL_DEMO=working`
  passed to both sides for the working state (`scripts/idle-compare.sh --after-env`, `--env`).
- Rounds: 3 per side of 180 s, plus 1 unmeasured round first. Spread: the largest round mean minus
  the smallest.
- WebKit helpers counted through `scripts/sample-lib.sh`'s helper finder. Zero helpers found is
  inconclusive; so is a round without a WebContent, a GPU or a Networking helper, or with another
  number of helpers than the first round.
- CPU is every process's (the app and its helpers), as AC-19's is; a process that came or went
  during a round makes it inconclusive.
- Proof of the stage: the copy's own answer at both ends of each round (`GET /rig/stage`): the web
  view's real size, its window's, whether the panel could be seen, and what it showed. The window
  keeps the pill's size on both sides, so its bounds would not tell. The web view must be
  3008 x 1692 pt on the one side and no larger than its window on the other. The answer also has
  the display's scale; any value but 1 is inconclusive, since times 4 converts from scale 1.
- A footprint of 0 for any process, or a CPU sum of 0 for a round, is a failed reading:
  inconclusive.
- The app's own process is outside the spec's memory rule. Its difference is reported on a line of
  its own; when that times 4 is 10 MB or more, a run that would pass is inconclusive.

| State | Side | Round | Helpers found | Helpers' footprint (MB) | App footprint (MB) | CPU, every process (%) | Web view (pt) | Window (pt) | Scale |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| at rest | unset | — | — | — | — | — | — | — | — |
| at rest | worst | — | — | — | — | — | — | — | — |
| working | unset | — | — | — | — | — | — | — | — |
| working | worst | — | — | — | — | — | — | — | — |

- App's own process, worst minus unset, times 4: at rest —, working —

| Rule (fixed beforehand) | At rest | Working | Pass |
| --- | --- | --- | --- |
| Helpers' footprint, worst minus unset, times 4 (scale 2 against the VM's 1), under 10 MB | — | — | — |
| Idle CPU at rest under 0.5% (`measure-idle.sh` AC-19) | — | not judged | — |
| Idle CPU at rest with the variable no more than without it plus its spread | — | not judged | — |
| Owner's Mac total, 76.5 to 79.4 MB (`2026-12-04-hyper-gate-2.md`), plus the converted difference, under 100 MB | — | — | — |

The last row adds a number from the owner's Mac to one from the hosted VM: two machines.

Written before the run:

- **A near miss on the CPU spread is run once more.** It is one when both hold:
  - the only failure in the whole run, both states, is "no more than without it plus its spread",
    and neither state was inconclusive;
  - the worst mean minus the "at most" figure, as the report's CPU line prints both, is 0.010 or
    less. (`ps` counts in steps of 0.01 s, so the true margin moves in steps of 1/540 point: five
    steps, 0.0093, print as 0.009 or 0.010; six, 0.0111, print as 0.011 or 0.012.)

  Then the whole workflow is run once more, and its results replace the first run's for both states,
  whatever they are. Both runs are reported. Any other fail stands the first time. Why: with no
  floor in the rule, the review's simulation gave about 7% false fails for a stage that costs
  nothing.
- **"The app's own process grew" is not run again in search of a pass**: it goes to the gates. A run
  that was NOT MEASURED, or inconclusive for its setup, may be run again once its cause is named here.
- **One repeat in total**, whatever the reason, except a failed reading or a wrong setup: those are
  capped at two repeats.
- **"moving" says only that Reduce motion is off**, not that the shimmer draws. The evidence of
  motion is the working pill's reported CPU.
- **The proof of the stage is the native web view's frame**, not the page's own `innerWidth` and
  `innerHeight`, which are not read.
- **The window server's memory is not counted.** The footprints are the app's and its helpers';
  anything WindowServer holds for the larger layer does not show here.

Fallback if (a) fails (fixed beforehand): one stage per kind of view (pill, card, sheet); a pill or
card to the sheet becomes a `Snap` with today's flicker of a frame. That goes to the owner as D-13.

## (b) The native layer lands with the window

`rig/clip/Clip.swift`: a WKWebView at a 900 x 640 pt stage in a pill-sized panel, pinned by R-7's
block; its page paints a pattern that reads each point's place; ScreenCaptureKit (an `SCStream`
on the window) keeps two frames a block: the first displayed after the block's end, which is the
step's and is judged, and the first displayed during the block (after its start, at or before its
end), which is kept apart as evidence. Verdict by `rig/clip/verdict.sh`. A frame displayed after
the block's end that went by unread makes the step `unread`, inconclusive: the first frame after
the block was not judged, and a later frame never takes its place. A frame goes by unread when it
came while the end was not yet known and the during slot was full, or when it was blank or had no
pixels or content rect to read. Idle frames (nothing changed) are not new frames and are ignored.
The paths left where a later frame could be judged in its place: a sample buffer with no
attachments, no status or a status this SDK does not know, or no display time. Those cannot be
placed in time, so they are ignored (`rig/clip/Clip.swift`, the first guard of the sample callback). "Blank" here means any status that is not complete (and not idle). A frame the stream never
delivers at all leaves no trace: it is bounded only by the two-tick rule (a first frame more than
two display ticks after its block is inconclusive).

Idle frames are written as `idle` lines when they come after a block's start, and counted in the
report: in all, after a block's end, during a block, and with no step line. They are evidence only and change no
verdict. An idle frame after the end while `during` holds the only complete image is the case the
review flagged: the step's own image was never delivered as complete, so the frame judged is the
next complete one, and a strip the screen showed in between would not be seen. The "after a
block's end" count is an upper bound on that case: it also counts idle frames after the step's
frame was already read, until the block is closed. Zero there rules the case out for the run. Idle
lines of a block with no step line (a run that stopped) are counted in the total and in a
"with no step line" count.

Frame times are printed to 0.01 ms. A run whose matched screen-rect readings mix kinds is not
judged.

- Idle frames: — in all, — after a block's end, — during a block, — with no step line.

- Verdict: —
- `clipsToBounds` of the content view: —
- Display tick: — ms (must be 1000 / fps to 0.1 ms, or the run is not judged). This catches only a
  header that disagrees with itself, not a display whose real rate differs from the maximum AppKit
  reports.
- Frames during the block (from `run.sh`'s summary): —
- Evidence lines (`evidence:` in the verdict): —

| Case | Verdict | Steps clean | Steps failed | Steps inconclusive | Latest first frame after a block (ms) |
| --- | --- | --- | --- | --- | --- |
| centre pin, grow and shrink | — | — | — | — | — |
| end pin, grow and shrink | — | — | — | — | — |
| centred to clamped | — | — | — | — | — |
| `Switch`, frames not nested | — | — | — | — | — |
| drag, window and web view together | — | — | — | — | — |

The drag case moves the window and the stage together, so the pattern never shifts inside the
window: it can catch only an unpainted strip, not a misalignment.

- Old or new frame: the drag's frames are all the same size, so which window a frame shows is told
  only by its place on screen (`SCStreamFrameInfo.screenRect`, macOS 13.1 and later; its
  coordinates are not documented, so AppKit's and top-left, points and pixels, are all tried). A
  frame with no screenRect, in a step whose old and new frames are the same size, is `unplaced`
  and inconclusive; one whose screenRect matches neither is `other`. A clean drag step therefore
  means the moved window was seen. A match counts only when the image's own size is that window's
  too. Each step's screenRect and the reading that matched are in the run's `screenrect` lines.
  Screen rects matched this run (from `run.sh`'s "Screen rects matched" line): —
- Each block's event draws one point of the pattern again with its own colour (the point under the
  window's top-left), so the canvas changes and every block gives a new complete frame, a move alone
  included; what is read does not change.

Rule (fixed beforehand): a fail is an exposed region more than 1 pt from its place, an unpainted
strip, or a `resize` event or a change of `innerWidth` or `innerHeight` during any case, read on
the first frame displayed after each block. A frame displayed more than two ticks after the block
is inconclusive, never clean. Said beforehand: this is likely inconclusive on the VM (capture gaps
of 0.2 to 1.2 s in run 50900645137).

A frame displayed during a block is outside that rule, so it is not judged: a strip or
misalignment seen in one is reported here as evidence for the gates (the verdict's `evidence:`
lines), and never turns a case red, because the rule was fixed before the run.

If `# stopped` were to appear just before `# end` on every hosted run, it would be the harness's
own `stopCapture` calling `didStopWithError`; the harness marks its own stops first and writes no
`# stopped` for them, so a `# stopped` line is a stream that stopped by itself.

- If inconclusive: the slices go ahead; paint rests on D-12 and on AC-5's e2e checks; no check sees
  the first frame on screen ("not automated yet, #1216" on D-17).
- If it saw an unpainted strip or a misaligned frame: the spec goes back to the gates; for a strip,
  the fallback is the first frame at opacity 0 in a `Grow` or a `Switch` (D-17).
- What it cannot see: the window's edge and the layer landing in different composited frames
  ("not automated yet, #1210", D-12).
