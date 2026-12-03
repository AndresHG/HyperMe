# HyperMe as a companion on the screen: scope and how to build it

**Date:** 3 December 2026. **For:** the owner, through the 0.2 coordinator, on spec
[391](../../specs/391-dot-quick-sheet/spec.md). **Preview:**
[docs/ux/companion-avatar.html](../ux/companion-avatar.html) (open it in a browser).
**Status:** a proposal. Nothing here is decided until the owner answers the questions at the end.

Library facts were checked on 3 December 2026 against the pages listed under "Sources". No
published CPU or memory figures were found for any option, so cost claims below come from how each
option draws, and are marked as estimates.

## What the owner asked

On 3 December 2026, after trying the first native bubble (a 22 pt placeholder), the owner said
(dictated, relayed by the 0.2 coordinator):

- "it's like your companion that will be there… imagine is like a small robot. This is a small
  HyperMe… you will speak to me, Hey, you have a notification… Not a small dot."
- "instead of keeping the dot and the pill… when I'm dictating, the HyperMe avatar… [is] doing
  some gesture to me… moving slightly the hands or something like that or smiling to me… But I
  start dictating and it transforms, the avatar transforms into… these waves… we can just put some
  email icon on top of the head… or on the side of the HyperMe avatar."
- "please like drill from external library like existing libraries. Don't invent the code."

So on the Mac there is **one surface**: a HyperMe character that replaces the dot and the recording
pill. It waits with small gestures, turns into voice waves while you dictate, and carries icons
and a red mark for news. You click it to open the sheet. Linux and Windows keep today's dot and pill.

## Recommendation in short

1. **In 0.2:** the companion on the Mac. It covers every state of today's pill (listening, working,
   done, failed), plus thinking, "something new" with an icon and a red mark, and speech bubbles
   that say in text what 0.2 already knows. The answer, preview and alert cards open beside it, as
   they do beside the bubble now (QS-12).
2. **Later:** speaking aloud, which needs a voice, a setting and privacy rules. Mail news comes in
   0.3 with mail.
3. **Built with Rive,** an existing library, as the owner asked (question 5). Its player is MIT, it has state machines
   that blend one state into the next, and it can follow a live number such as the voice level.
   A designer draws the character in Rive's editor. The C interface stays the same whichever
   library draws it (a state number and a voice level), so the drawing can be swapped inside Swift.
   **Fallback:** Core Animation in code, if a one-day check finds that Rive will not link into our
   Swift package, or that it costs too much at rest.
4. **Still at rest by default,** with "alive" as a setting once it has been measured.

## What changes for the dot, the pill and the sheet

| Today (0.1 and spec 391 as approved) | With the companion (Mac, 0.2 preview on) | Linux, Windows, preview off |
| --- | --- | --- |
| The bead or bubble at rest | The companion at rest: a smile, still or alive (question 3) | Unchanged |
| The recording pill: voice bars, then short words ("Pasted", "Nothing heard", errors with Retry), and ✕ and ✓ when hands-free | The companion turns into voice waves. The short words show in a small bubble beside it, and the ✕ and ✓ buttons sit in that bubble | Unchanged |
| Cards: answer, command preview (waits for Enter), alert, the morning card | The same cards, opened beside the companion on the side with more room (spec 391's beside rule) | Unchanged |
| The ring when something waits | A red mark, plus an icon by the head for what waits (calendar, task; mail in 0.3) | Unchanged |
| The quick sheet, opened by a click | The same sheet, opened from the companion | Linux and Windows: a click opens Home (R-49) |

The sheet, its tabs and its pieces from Home (D-7) do not change. The pill's web page stays: it
draws the cards and the sheet, and with the companion on it no longer draws the recording capsule.

### Where the words go, so nothing is lost

The pill shows no live transcript today. While you talk it shows voice bars; afterwards it shows a
short word or message (`app/src-tauri/src/pill.rs`, `change_for()`). With the companion:

- **Voice bars** become the companion's waves.
- **The short words** ("Pasted", "Copied", "Nothing heard", "Not available in password fields",
  "Replaced · ⌘Z to undo", errors with Retry) show in a small bubble beside the companion, for the
  same time the pill shows them now.
- **Hands-free** keeps its ✕ (cancel) and ✓ (done) buttons, in that bubble.
- **Cards** keep their content and keys and open beside the companion.
- **Live words while you talk**, as in the preview, are new. They need the speech provider's partial
  results. Whether every provider we support sends them is not checked here. This is a question
  (question 6), not a requirement.

## What fits 0.2, and what comes later

| Piece | 0.2 | Later | Why |
| --- | --- | --- | --- |
| The companion, its states and morphs, drag and snap | Yes | | It replaces the bubble work already in spec 391 |
| Red mark and icon by the head | Yes, for meetings soon, tasks due, things waiting and answers | Mail in 0.3 | These are the sources 0.2 has (spec 391's ring, R-13) |
| Speech bubbles in text | Yes | | What 0.2 already says in cards and labels |
| Speaking aloud ("Hey, you have a notification") | | After 0.2 | Needs text-to-speech: either the Mac's own voices or a provider, a new setting, and rules for when it may speak (never in a call, never secrets aloud). A provider would also widen the privacy boundary in `CLAUDE.md` |
| "Someone sent you an email" | | 0.3 | Needs 0.3's mail (spec 381) |
| Live words while you talk | Question 6 | | Depends on partial results from the speech provider |

## Libraries (checked 3 December 2026)

| Option | Licence | How it links | Size | At rest | Driving states from Rust | Who draws it |
| --- | --- | --- | --- | --- | --- | --- |
| **Rive** (rive-ios) | Player MIT, no runtime fees. The editor is a paid, proprietary web tool: files exported on the free plan show Rive's splash screen; the Cadet plan, about $9 per designer a month, exports without it. The editable source opens only in Rive's editor | Swift Package, shipped as a prebuilt framework (6.31.0); macOS 13.1 and later; AppKit through SwiftUI's hosting view or the older runtime's view (to check) | About 1.7 MB to download, 4.7 MB installed (Rive's figures for iOS; macOS not published) | Draws with Metal inside HyperMe's own process, so its drawing counts against HyperMe's CPU. Whether it stops drawing on its own when nothing moves is unverified (the docs show a manual pause, `isPaused`) | Data binding: set a number (the voice level, every frame is fine) or fire a trigger from Swift; the state machine blends states | A designer in Rive's editor. Marketplace files are CC BY 4.0 |
| Lottie (lottie-ios) | Apache-2.0 | Prebuilt framework, about 8 MB for all platforms; macOS 10.15 | Not published | Core Animation engine, which falls back to per-frame drawing on the main thread for unsupported features | Markers, progress, values; no state machine and no morph between drawings | After Effects (paid) |
| dotLottie (dotlottie-ios) | MIT | Swift Package; macOS 11 | Not published | Software renderer by default; Metal renderer experimental | State machine events | LottieFiles tools |
| SwiftUI | Part of macOS | Built in, inside an `NSHostingView`; keyframe and phase animation need macOS 14 | 0 | A paused timeline stops updating | State values, animatable shapes | Code |
| Core Animation | Part of macOS | Built in | 0 | With no animation attached, nothing is drawn | Layer properties; shape paths morph only when they share the same points | Code |
| SpriteKit, RealityKit | Part of macOS | Built in; RealityKit's view needs macOS 15 | 0 | Pausable | Actions, entities | Sprites, 3D tools; heavy for a 100 pt character |
| Spline, Spine | Excluded | | | | | Spline's runtime licence is not stated; Spine needs an editor licence for every user of the product |

**Why Rive.** It is the only option with a real state machine that blends one state into the next
(idle, then waves, then thinking) and follows a live number. Duolingo drives its characters' poses
and mouth shapes this way. The player is MIT and small, and it can be paused at rest (whether it stops on its own is unverified). The cost: the
editor is proprietary and paid, so whoever draws the character needs a Rive account and the plan
that removes the splash screen. The open-source repository would hold the exported `.riv` file and
the `.rev` backup, and changing the character needs Rive's editor.

**The check before choosing (one day, added to slice 1a's measurements):** link rive-ios into the
`HyperMeBubble` package that swift-rs links statically. Whether Rive's framework is static or
dynamic is not known; a dynamic one has to sit inside the app bundle. Then measure idle and
animating CPU and memory on the owner's Mac, in HyperMe's own process (Rive draws there), and
confirm it draws nothing at rest, pausing it when nothing moves if it does not stop on its own. If either fails, use Core Animation and draw a simpler
character in code.

Lottie is not recommended: no state machine, no live morph, and per-frame drawing on the main
thread for anything its fast engine does not support.

## Budgets

- **Key-down to recording under 50 ms.** Unchanged and untouched. The recorder starts on the
  hotkey. Rust tells the companion "listening" only after the Recording status, from the same place
  that tells the pill today (`show_statuses`, spec 391 R-52). The morph is never on the recorder's
  path, so it cannot delay recording. The voice level is sent at most 30 times a second, and only
  while recording.
- **First frame no slower than 0.1.** The pill's first frame becomes the companion's first
  listening frame. It is measured the same way (`scripts/measure-pill.sh`) against 0.1 before it
  merges.
- **Idle CPU near 0%.** Still at rest costs nothing: Core Animation draws nothing with no animation
  attached, and Rive is paused when nothing moves (whether it stops on its own is unverified). "Alive" (blinks, a wave now and then) keeps the Mac drawing it at the display's
  rate. With Core Animation the drawing runs in the window server and HyperMe stays near 0%; with Rive
  the drawing runs in HyperMe's own process, so it counts against HyperMe's idle budget. Either
  way it costs a little CPU, GPU and battery all day. **Estimate:** under 1% of one core;
  not measured. A middle way is to play a gesture every so often and stop drawing in between.
- **Idle memory under 100 MB.** Rive's player and one small character should add a few MB;
  measured in the same check.

## What follows in spec 391

If the owner says yes, spec 391 is amended in a new pull request, with his words and date:

- the bubble becomes the companion, and the pill and ring become its states (D-9 and the logo-pill
  look replaced);
- R-46, R-51 and R-53 are rewritten;
- slices 1a, 6b and 9 change, and slice 1a gains the Rive check;
- the cell grows to the companion's size;
- the words move into the bubble beside it.

Slice 1's Swift skeleton stays: the panel, the link, and the events and commands are the same.

## Questions for the owner

1. **Which character?** A, the logo turned into a little robot that becomes the logo's pill when
   you dictate; B, the violet orb with a face; or C, the app icon as a little screen-headed robot.
   The preview shows all three.
2. **How big?** 72, 96 or 120 pt.
3. **Alive or still when nothing happens?** Still costs nothing. Alive blinks and waves now and then,
   at a small, steady battery cost that we would measure on your Mac first. Recommended: still to
   start, and alive as a setting once measured.
4. **Speaking aloud later?** In 0.2 it tells you things in a bubble. Saying them out loud comes
   after, with a setting. Recommended: yes, later.
5. **Is the design tool all right?** The character would be drawn in Rive. Its player is free and
   open source, but the drawing tool costs about $9 a month per designer to export without Rive's
   logo, and anyone who changes the character needs a Rive account (Rive's Cadet plan). Recommended: yes. The other
   choice is to draw it in code: free, with a simpler character.
6. **Show your words while you talk?** A bubble beside the companion could show the words as you
   speak, which the pill does not do today. It depends on the speech provider. Recommended: not in
   0.2; keep the waves only.

## Sources

Fetched 3 December 2026:

- Rive: [rive-ios](https://github.com/rive-app/rive-ios),
  [licence](https://github.com/rive-app/rive-ios/blob/main/LICENSE),
  [Package.swift](https://raw.githubusercontent.com/rive-app/rive-ios/main/Package.swift),
  [releases](https://github.com/rive-app/rive-ios/releases), [pricing](https://rive.app/pricing),
  [Apple runtime](https://rive.app/docs/runtimes/apple/apple),
  [data binding](https://rive.app/docs/runtimes/apple/data-binding.md),
  [runtime sizes](https://rive.app/docs/runtimes/runtime-sizes.md),
  [resource usage](https://rive.app/docs/runtimes/apple/resource-usage.md),
  [exporting](https://rive.app/docs/editor/exporting/exporting-for-runtime.md),
  [marketplace](https://rive.app/docs/community/marketplace-overview),
  [Duolingo's characters](https://blog.duolingo.com/world-character-visemes)
- Lottie: [lottie-ios](https://github.com/airbnb/lottie-ios),
  [lottie-spm](https://raw.githubusercontent.com/airbnb/lottie-spm/main/Package.swift),
  [LottieFiles licence](https://lottiefiles.com/page/license),
  [dotlottie-ios](https://github.com/LottieFiles/dotlottie-ios)
- Apple:
  [KeyframeAnimator](https://developer.apple.com/documentation/swiftui/keyframeanimator),
  [TimelineView](https://developer.apple.com/documentation/swiftui/timelineview),
  [NSHostingView](https://developer.apple.com/documentation/swiftui/nshostingview),
  [CAShapeLayer.path](https://developer.apple.com/documentation/quartzcore/cashapelayer/path),
  [CAReplicatorLayer](https://developer.apple.com/documentation/quartzcore/careplicatorlayer),
  [SKView.isPaused](https://developer.apple.com/documentation/spritekit/skview/ispaused),
  [RealityView](https://developer.apple.com/documentation/realitykit/realityview)
- Excluded: [spline-ios](https://github.com/splinetool/spline-ios),
  [Spine runtimes licence](https://esotericsoftware.com/spine-runtimes-license)
