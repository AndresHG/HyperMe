# Pill setFrame spike, 21 December 2026 (spec 1192, slice 0)

Spec 1192, R-7 and D-5: after one `setFrame:display:` on the pill panel, does WebKit draw the old
layout displaced for any frame? Numbers only.

**Run 1: inconclusive.** It saw nothing wrong, but it sampled too sparsely to prove R-7 either way.
It is neither a pass nor a fail. A rerun with the rule below was prepared and has not run yet.

## Run 1

- Run: `live.yml` dispatched on `spike/1192-setframe` at `8999267`, run 50878297073, 21 December 2026.
- Runner: GitHub-hosted `macos-26`, macOS 26.7.3 (25G342), Apple M1 (Virtual), image macos26
  20261215.0569.1.
- Display: scale 1.00, read from the sampler's frames. The report's display line was empty
  (`system_profiler` gave no resolution or refresh rate on the VM), so the refresh rate was not read.
- Harness: an AppKit panel holding a WKWebView, not the app's own pill panel. The panel is
  borderless, non-activating and transparent. The capsule is 160 × 40 px with a 4 px margin,
  pinned by flex. Each pin had four steps, 1 s apart, alternating 200 ↔ 320 pt wide (start,
  centre, end) or 60 ↔ 120 pt tall (top, bottom).
- Mode: ScreenCaptureKit (`sck`) at all five pins and in all three fixture cases that need it.
  The `start` pin's header says
  `stopped="Failed to find any displays or windows to capture"`. Its window closed about 40 ms
  before the sample ended.

### One setFrame:display: per step

| Pin | Lines | Complete | Displaced | Worst (pt) | Blank | Cut | Lag | Steps | Complete frames within 50 ms of a step | Longest gap between lines (ms) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| start | 575 | 7 | 0 | 0.2 | 3 | 0 | 0 | 4 | 2 | 919.1 |
| centre | 263 | 10 | 0 | 0.2 | 1 | 0 | 0 | 4 | 6 | 985.5 |
| end | 259 | 8 | 0 | 0.0 | 1 | 0 | 0 | 4 | 6 | 985.7 |
| top | 649 | 8 | 0 | 0.0 | 1 | 0 | 0 | 4 | 6 | 943.7 |
| bottom | 740 | 5 | 0 | 0.0 | 2 | 0 | 0 | 4 | 2 | 473.7 |

Notes on the table:
- "Complete frames within 50 ms of a step" is summed over the pin's four steps. At every pin,
  at least one step had no complete frame within 50 ms after it.
- The longest gap counts the time from the last line to the end of the sample.
- All 8 blank frames (complete frames with no capsule) came before the page's first non-blank
  frame. At the start pin that was 1,268 ms into the sample, after two of its steps. So the
  first steps resized a page that had not drawn yet.

### The sampler on its fixture (`live::pixel_sampler`)

Red:

| Case | Mode | Complete frames | Result |
| --- | --- | --- | --- |
| inset | sck | 3 | not cut, box where drawn |
| overflow | sck | 3 | 3 of 3 cut |
| slide | sck | 30 in 2.32 s (12.5 a second) | longest gap 1,288.3 ms; box x 36.0 to 176.5; 26 cut |
| fallback | screencapture | 13 (6.0 a second) | not cut |

### Timing of the lines

- **Idle lines are frequent between stalls.** While the stream runs, lines (mostly `idle`)
  came about 4.5 ms apart. That is the configured `minimumFrameInterval` of 1/240.
- **The stalls.** The stream sent no line at all for these stretches:
  - pins start, centre, end and bottom: 474 to 986 ms between two lines;
  - pin top: none between lines, but its last line came 943 ms before the sample ended;
  - fixture inset: 208 ms; fixture slide: 999 ms (1,288 ms between two complete frames);
  - fixture overflow: none, its longest gap was 13 ms.
- **The slide case points to stale content.** Its box x was 40.2 at 561 ms and 78.0 at
  1,849 ms, but the capsule moves 60 pt a second, so it should have been about 117 by then.
  After the stall came a frame at 136.5, 23 ms later. So the first frame after the stall was
  stale content, not a frame the fixture drew at that moment.
- **Rate between stalls.** After the stall, complete slide frames came 15 to 40 ms apart, about
  42 a second. The box moved about 1.5 to 2 pt per frame.

## The rule for the rerun, fixed before it runs

The first rule written here (3 consecutive complete frames within 50 ms of each step, no gap over
20 ms between any two lines, idle ones included) could say "conclusive" when the first frames
after a step were never seen (review of `1eface2`). The coordinator accepted this one in its
place before any rerun. A pin's sample is **conclusive** only when all of these hold:

1. **The display.** The sampler's `# vsync` line says 55 to 65 ticks a second, with no gap
   between ticks over 20 ms. Its period P is 1000 / ticks a second. Otherwise the pin is
   inconclusive and the verdict names the display as the cause.
2. **Every frame after every step, complete frames only.** Idle lines never count. After each
   step:
   - the first complete frame comes within 1.25 P of it;
   - no gap between two complete frames exceeds 1.25 P, from the step to 100 ms after it. The
     gap across the step itself counts too, from the last complete frame before it to the first
     after.

   A miss names the stream as the cause.
3. **Steps and stops.**
   - Exactly eight steps, grow and shrink in turn.
   - The spike exited 0.
   - The stream is ScreenCaptureKit's, and its mode line has no `stopped=`.
4. **The screen rect.** Before the first step, each complete frame's capsule on screen (the
   frame's screen rect plus its box) is within 1 pt of where the window server's frame puts it.
   Otherwise the two do not share coordinates.

Otherwise it is **inconclusive**, whatever it saw.

- **The answer.** The spike's answer comes only when the five pins are each conclusive and
  each reported once: "conclusive: clean" or "conclusive: not clean".
- **Not clean.** From the first step on, a frame is not clean when it is:
  - displaced: its box is more than 1 pt from where the pin puts it in an image of its own size;
  - misplaced: its capsule on screen is more than 1 pt from where the pin puts it in the
    window frame. A frame of the old size (lag) is clean only when its screen rect puts it
    right;
  - blank; or
  - cut.
- **Before the first step.** Frames before it are counted apart.
- **Where it lives.** `spikes/pill-setframe/analyse.sh` applies the rule. `test-analyse.sh`
  holds it with 29 offline cases, one for each hole the review built:
  - complete frames only 30 ms after a step;
  - a 59.9 Hz display;
  - jitter;
  - three steps;
  - 120 Hz with the first frame dropped;
  - a dropped first frame at 60 Hz;
  - lag at the wrong screen x;
  - an early stop;
  - `stopped=`;
  - duplicate pins.

## What changed for the rerun (not run)

- **Sampler (PR 1201, `602af4e`):**
  - `minimumFrameInterval` is 1/240, and the mode line names it (`interval=`);
  - the mode line names the captured window's display: its size, scale, AppKit's frame rate
    and the display mode's refresh;
  - a display link on that display counts its own ticks while sampling (`# vsync`). That
    separates a stalled display from a stalled stream;
  - `# cost` gives the sample's seconds to the millisecond.
- **Harness (`spike/1192-setframe`):**
  - a 2 × 2 pt native marker sits above the web view. It is a layer-backed view whose colour a
    CADisplayLink changes at every display tick, at 2 to 4% alpha (under the sampler's
    threshold of 32 of 255). Every display frame is then complete, and the marker is never in
    the box or counted as a cut. The page has no animation loop;
  - the spike steps only after two things: run.sh's go (the sampler's first line has arrived),
    then the page's first paint;
  - it makes eight steps, 0.5 s apart;
  - it stays on screen until run.sh's stop, after the sampler has ended;
  - run.sh records the spike's exit status.
