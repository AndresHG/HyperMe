# Animations made for the black pill (25 December 2026)

Input for [#1435](https://github.com/AndresHG/HyperMe/issues/1435). Three directions beside today's fade, on
[a page that plays them](../ux/black-pill-motion.html). Nothing is built or decided: the owner chooses, and only
that one is specified. The first black pill ([#1364](https://github.com/AndresHG/HyperMe/issues/1364)) keeps its 120 ms fade.

**The ask** (owner, 24 December 2026, relayed by the coordinator): "quizá avisa al hilo de las animaciones para que
prepare una nuevas con el nuevo diseño y que quede bien". Hyper's animations of today stay as they are.

**The costly failure:** an animation that delays the start of recording or the paste.

## How Wispr Flow does it

Read on 25 December 2026. The app itself was not looked at, and no source gives a size, a time or a curve.

| What | Source | How sure |
| --- | --- | --- |
| "A small floating bubble showing your dictation status: resting, recording, or processing" | [Wispr's help](https://docs.wisprflow.ai/articles/1790396454-move-and-dock-the-flow-bar-on-desktop) | Its own words |
| Hands-free: a stop icon and an X on the bar; a start sound once the microphone records | [Wispr's help](https://docs.wisprflow.ai/articles/6391241694-use-flow-hands-free) | Its own words |
| The bar at rest expands into moving white bars that follow the volume | [a design reference kept by another project](https://cdn.jsdelivr.net/npm/@agent-native/core@0.124.6/corpus/templates/clips/desktop/design-refs/wispr-ux.md) | Second hand |
| On release the bars stop; the pasted text is the only sign of success | the same | Second hand |

Two products that copy it give numbers, their own and not Wispr's:
[Freestyle](https://freestylevoice.com/blog/floating-pill) has 14 bars that rise fast and fall slowly (0.55 and 0.22 a
step); [OwO Speak](https://github.com/OwO-Workshop/owo-speak/issues/24) changes shape in 180 to 220 ms and at once with reduced motion.

**What we take:** a small thing that opens into bars, and bars that rise at once and fall softly. **What is ours:**
Wispr's bar opens from a bar. Ours opens from a character, so the change can say it is still Hyper.

## The directions

| | Turning into the pill | Listening | Going back |
| --- | --- | --- | --- |
| **0. Fade** (baseline, #1364) | 120 ms, opacity only | Each level runs from the middle bar outwards | 120 ms fade |
| **1. It opens** | The capsule opens from Hyper's body to both sides; the bars rise from the middle | As the baseline | The same, reversed |
| **2. The visor** (recommended) | Hyper's black visor grows into the pill; his two eyes become the bars beside the middle one | From the middle; a bar rises at once and falls softly | Those two bars become his eyes, already looking up |
| **3. The dot** | Hyper's dot turns red, drops into its seat and the pill unrolls from it | Levels run from the dot to the right; the dot beats with the voice | The dot jumps back over his head and starts circling |

In 1, 2 and 3 held to hands-free opens the last 20 pt and ✕ and ✓ come up in place; in the baseline it changes at once.

**Recommended: 2.** The pill and Hyper's visor are the same black, so it is the only one where the pill is a part of
Hyper and not something that covers him, and all of it happens inside the pill's own window. The case against it:
at 180 ms few will see the eyes become bars; they will see a black shape that grows from his face.

## What holds for all

- Recording starts on key-down. The change is told to the bubble only at the Recording status, as spec 1364's R-17.
  The paste waits for no animation.
- One number drives the change, from 0 (Hyper) to 1 (the pill). A change cut short goes on from the number on screen.
  On the page, cut at 40 and at 90 ms, every direction ended with Hyper whole and no pill.
- ✕ and ✓ take presses at their final place from their first frame.
- The window has its final size from the start; only what is drawn in it opens.
- Reduce motion: the plain 120 ms fade.
- At the screen's edge and at 96 pt beside an open panel each direction ends on the same rectangle as #1364.
- The times are the tokens': 180 ms with `--easing`. Most of the move is then over by 80 ms. The page can play it at 300 ms
  to compare; that would be a new token, so it is part of the owner's choice.

The rule "motion moves with transform and opacity only" (`docs/themes/hyper-panel-look.md`) is about pages. Here the
capsule's bounds are animated, by Core Animation, outside the app's process and with no layout. A scaled capsule would
flatten its round ends. This needs a line in that rule if 1, 2 or 3 is chosen.

## Cost

| | CPU while dictating | CPU idle | Main risk |
| --- | --- | --- | --- |
| 0 | Not measured for the black pill. Today's glass pill: 0.712% (`docs/results/2026-12-05-hyper-gate-96.md`) | 0: no window, animation or timer | None |
| 1 | Expected as 0: 11 bars, 30 times a second | 0 | macOS's window shadow may lag while it opens |
| 2 | Expected as 0; one more sum for each level | 0 | The visor and eyes must match Hyper's to the point at the change-over |
| 3 | Expected slightly above 0: 12 layers instead of 11 | 0 | The dot crosses from Hyper's window to the pill's; at the screen's edge its seat is outside Hyper's window |

**"Expected" is reasoning from what is redrawn, not a measurement.** The rule, before any run: the chosen direction is built only
as a trial first and measured beside the fade, in the same build and run, with `scripts/pill-spike.sh`. It passes with spec 1364's
limits (section 7): no later first frame, at most 1.0% listening and 0.10% at rest.

## What the page cannot tell

It is a drawing in a browser with a made-up voice. It says nothing about the frame rate, the shadow or the change-over between
two windows on a real Mac. Pictures of every state, made on Linux in WebKit: [`docs/ux/black-pill-motion/`](../ux/black-pill-motion/)
(rows 0 to 3; columns: 30% and 70% open, held, 40% to hands-free, hands-free, going back).

## Left out

- A pill that overshoots and settles, as Dynamic Island does: it moves for longer on something done dozens of times a day,
  and the design system has one curve.
- A glow or a colour that follows the voice: the white bars are what the owner asked for.
