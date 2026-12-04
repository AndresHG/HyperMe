# Hyper spike (spec 391), 2026-12-03

Hyper drawn with Core Animation layers inside the native bubble (`Hyper.swift`, stacked on PR 413
at cc0a370), one test copy, stopped by its pid.

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2; the owner's own HyperMe running alongside
- Build: release, `HYPERME_HYPER_SPIKE`, Hyper at 120 pt
- Tool: `scripts/hyper-spike.sh` (`footprint`, `ps`); each window 60 s, from 20 s to 80 s into its phase

| Window (60 s) | What was on screen | Footprint, app | Footprint, app and new WebKit helpers | CPU, app | CPU, app and helpers | CPU, WindowServer |
| --- | --- | --- | --- | --- | --- | --- |
| 20 to 80 s | Today's placeholder bubble (launch tail) | 19.0 MB | 30.0 MB | 0.716% | 0.733% | 31.2% |
| 110 to 170 s | Placeholder, then Hyper still for the last 10 s (see below) | 22.0 MB | 55.4 MB | 3.066% | 4.833% | 32.2% |
| 200 to 260 s | Hyper alive | 22.0 MB | 54.2 MB | 0.083% | 0.100% | 35.1% |
| 290 to 350 s | Hyper listening, level 30 a second | 22.0 MB | 54.2 MB | 0.750% | 0.766% | 31.8% |

CPU is a share of one core. WindowServer draws the whole screen for every app, so its share moves
with whatever else was on screen; it is an upper bound for what Hyper adds there, not Hyper's cost.

**The still phase was not measured cleanly.** The phase log shows it started 160 s after the bubble
was created instead of 90 s (alive and listening started on time, at 181 s and 271 s). The likely
cause is App Nap deferring the first timer of a background app. So the second window is mostly
the placeholder, plus WebKit helpers that started meanwhile (the jump from 30.0 to 55.4 MB is
helpers, not Hyper: the app alone went from 19.0 to 22.0 MB). The spike now holds an activity
assertion against App Nap for a rerun.

## Against the budgets

| Budget | Result |
| --- | --- |
| Idle memory within 2 MB of the bead (R-34; bead 74.3 MB, gate of the same day) | Pass: 54.2 MB with Hyper, app and helpers. The app alone grew 3.0 MB from the placeholder to Hyper (19.0 to 22.0 MB) |
| Idle CPU 0.0% (R-35), alive | HyperMe: 0.083% (0.100% with helpers), against the native bubble's 0.42% in the gate. Core Animation runs the loops, so this process does almost nothing. WindowServer was 3 to 4 points higher than in the other windows, which may be the cost of drawing Hyper's loops at the display's rate; it cannot be told apart from other screen activity here |
| Idle CPU 0.0% (R-35), still | Not measured cleanly (above). Still attaches no animation (tested in `HyperTests`), so it should cost what the placeholder costs; this is an inference to confirm in the rerun |
| Listening | HyperMe: 0.75% for redrawing three waves 30 times a second. This is only while dictating, and the real level comes from Rust instead of the spike's timer |

Not measured here: key-down to recording and the first listening frame (no hotkey taps in this
run), and the morph's look on screen.
