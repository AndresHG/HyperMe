# Pill setFrame spike, 21 December 2026 (spec 1192, slice 0)

Spec 1192, R-7 and D-5: after one `setFrame:display:` on the pill panel, does WebKit draw the old
layout displaced for any frame? Numbers only.

**Run 1: inconclusive.** It saw nothing wrong, but it sampled too sparsely to prove R-7 either way.

**Run 2, with the rule below: inconclusive at all 5 pins.** The VM's display missed ticks inside
the step windows (gaps of 33 to 48 ms at three pins), and complete frames came up to 0.4 to 14 ms
past the 1.25 P limit at all five. By the coordinator's rule, set before the run, an inconclusive
rerun because of the VM's display sends spec 1192 back to the gates, with no third variant. One
frame at the end pin was misplaced by 120 pt; being inconclusive, the run does not count it for or
against R-7.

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

**Why this is the third version.** The first rule written here (3 consecutive complete frames
within 50 ms of each step, no gap over 20 ms between any two lines) could say "conclusive" when
the first frames after a step were never seen (review of `1eface2`). The second closed those
holes, but an honest run would almost surely have come out inconclusive: it took no account of
the time `setFrame:display:` blocks the main thread, and it failed a whole pin for one late tick
anywhere in the sample (review of `511dcda`). The coordinator accepted this one before any rerun,
as the last change to the rule, with the bound on the first frame after `stepped` set by the final
check (option A: by the second tick).

**Terms.**
- Each step has two times from the spike: `step`, just before `setFrame:display:`, and
  `stepped`, just after it returned.
- **B** is the time between them. The main thread, and so the marker, was blocked for that long.
- **P** is the display's period: 1000 / its ticks a second (`# vsync`).
- A step's **window** runs from `step` to 100 ms after `stepped`.

A pin's sample is **conclusive** only when all of these hold:

1. **The display.**
   - It ticks 55 to 65 times a second over the whole sample.
   - Inside every step's window, no gap between two ticks exceeds 20 ms. The tick times come
     from the sampler's `# vsync_ms` line.
   - Otherwise the verdict names the display as the cause.
2. **Every frame after every step, complete frames only.** Idle lines never count.
   - The first complete frame after `stepped` comes at or before the second display tick after
     it (from `# vsync_ms`), plus 0.5 ms for rounding. The resize may miss the first tick,
     never two. The tick it came on (1 or 2) is reported for each step.
   - From that frame to the end of the window, no gap between complete frames exceeds 1.25 P.
   - Otherwise the verdict names the stream as the cause.
3. **Steps and stops.**
   - Exactly eight steps, grow and shrink in turn, each with its `stepped`.
   - The spike exited 0.
   - The stream is ScreenCaptureKit's, and its mode line has no `stopped=`.
4. **The pinned point.**
   - It is measured once, from the window server's frame of the first complete frame before the
     first step, in top-left points:
     - x: maxX − 164 for end, minX + 4 for start, and midX − 80 for centre, top and bottom;
     - y: minY + 4 for top, maxY − 44 for bottom, and midY − 20 for the others.
   - Before the first step, every complete frame's capsule on screen (its screen rect plus its
     box) is within 1 pt of that point. Otherwise the screen rect and the window frame do not
     share coordinates.

Otherwise it is **inconclusive**, whatever it saw.

- **The answer.** The spike's answer comes only when the five pins are each conclusive and each
  reported once: "conclusive: clean" or "conclusive: not clean". The verdict names the frames
  that were not clean apart from the steps blocked over P.
- **Not clean, from the first step on:**
  - **displaced:** a frame's box is more than 1 pt from where the pin puts it in an image of its
    own size;
  - **misplaced:** a frame's capsule on screen is more than 1 pt from the pinned point. Lag
    frames count too, and a frame without a screen rect is misplaced;
  - **blank** or **cut** frames;
  - **blocked:** a step whose B is over P. A block longer than one display frame is the stall
    the spike looks for, never an allowance.
- **What no rule can see.** A frame composed and dropped within B, or at the first tick after
  it.
- **Reported, not judged.**
  - B for every step, and the largest B per pin. The rerun's results list both.
  - For each step, the tick after `stepped` that its first complete frame came on.
  - Frames before the first step, counted apart.
  - The longest gap between complete frames outside the windows.
- **Where it lives.** `spikes/pill-setframe/analyse.sh` applies the rule. `test-analyse.sh`
  holds it with 49 offline cases, plus run 1's own files, which are still inconclusive. Among
  the cases:
  - blocks of 2, 5 and 10 ms and of P − 0.5 ms: clean;
  - a resize that misses the ticks up to 2, 5, 8 or 12 ms after `stepped`: clean, with each
    first frame on tick 1 or 2. A first frame after the second tick: inconclusive;
  - blocks of P + 0.5 ms and 20 ms: not clean (blocked);
  - a frame dropped after the block: inconclusive;
  - a 35 ms tick gap outside every window: conclusive. Inside a window: inconclusive;
  - a mid-transition frame with the new origin and the old size: not clean;
  - lag at the wrong screen x: not clean;
  - the reviews' earlier holes: late frames, 59.9 Hz, jitter, three steps, 120 Hz, an early
    stop, `stopped=` and duplicate pins.

## What changed for run 2

- **Sampler (PR 1201, `602af4e` and `3c20b1c`):**
  - `minimumFrameInterval` is 1/240, and the mode line names it (`interval=`);
  - the mode line names the captured window's display: its size, scale, AppKit's frame rate
    and the display mode's refresh;
  - a display link on that display counts its ticks while sampling (`# vsync`) and writes each
    tick's time on the frames' clock (`# vsync_ms`);
  - `# cost` gives the sample's seconds to the millisecond.
- **Harness (`spike/1192-setframe`):**
  - a 2 × 2 pt native marker sits above the web view. It is a layer-backed view whose colour a
    CADisplayLink on the main thread changes at every display tick, at 2 to 4% alpha (under the
    sampler's threshold of 32 of 255). Every display frame is then complete, unless the main
    thread is blocked, and the marker is never in the box or counted as a cut. The page has no
    animation loop;
  - the spike steps only after two things: run.sh's go (the sampler's first line has arrived),
    then the page's first paint;
  - it makes eight steps, 0.5 s apart, each logged as `step` and `stepped`;
  - it stays on screen until run.sh's stop, after the sampler has ended;
  - run.sh records the spike's exit status.

## Run 2

- Run: `live.yml` on `spike/1192-setframe` at `e9f1bfb`, run 50900645137, attempt 3, 21 December
  2026. Attempts 1 and 2 never started: no hosted Mac took the job (0 steps, no runner).
- Runner: macOS 26.7.3 (25G342), Apple M1 (Virtual), image macos26 20261215.0569.1.
- Display: 1024 × 768, scale 1.00, 60 fps, refresh 60.0, interval 1/240; 471 vsync ticks in
  8.02 s (58.6 a second), longest tick gap 93.3 ms.

### One setFrame:display: per step

| Pin | Lines | Complete | Displaced | Misplaced | Blank | Cut | Blocked | Largest B (ms) | First frame on tick (8 steps) | Slowest first frame after stepped (ms) | Longest gap in a window (ms) | Limit 1.25 P (ms) | Longest tick gap in a window (ms) | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| start | 520 | 430 | 0 | 0 | 0 | 0 | 0 | 1.7 | 2,2,2,2,2,2,2,2 | 16.7 | 23.1 | 21.3 | 16.7 | inconclusive: step 4, a 21.7 ms gap between complete frames |
| centre | 470 | 449 | 0 | 0 | 0 | 0 | 0 | 1.6 | 2,1,2,2,2,2,2,2 | 15.3 | 23.0 | 21.6 | 16.7 | inconclusive: step 7, a 23.0 ms gap |
| end | 460 | 453 | 1 | 1 | 0 | 0 | 0 | 3.1 | 1,2,2,1,2,2,2,2 | 12.9 | 33.3 | 21.6 | 48.3 | inconclusive: step 2, a 48.3 ms tick gap and a 28.9 ms gap |
| top | 463 | 448 | 0 | 0 | 0 | 0 | 0 | 1.2 | 2,1,2,2,1,2,2,2 | 14.8 | 35.4 | 21.6 | 42.3 | inconclusive: step 8, a 36.3 ms tick gap; step 1, a 22.2 ms gap |
| bottom | 487 | 451 | 0 | 0 | 1 | 0 | 0 | 1.7 | 2,2,2,1,2,2,1,1 | 15.1 | 23.3 | 21.6 | 33.0 | inconclusive: step 4, a 33.0 ms tick gap and a 23.3 ms gap |

- **B** (setFrame's block of the main thread) was 0.5 to 3.1 ms in all 40 steps, never over P.
- **The misplaced frame**, end pin at 1,639.9 ms: the capsule box sat at x 36 in a 320 pt image,
  120 pt left of the pinned point (on screen at 328, 364 against 448, 364), with the window
  already at its grown size and place.
- **Before step 1**, 23 to 48 frames a pin had no capsule yet (the page's first paint); these
  are outside the judged steps.
- **The sampler on its fixture** (`live::pixel_sampler`): red (1). Slide 51 frames in 2.38 s
  (21.0 a second), a gap of 1,222.3 ms; 58.0 vsync ticks a second, longest 59.3 ms.

