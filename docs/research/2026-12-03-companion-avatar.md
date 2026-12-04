# HyperMe as a companion on the screen: scope and how to build it

**Date:** 3 December 2026. **For:** the owner, through the 0.2 coordinator, on spec
[391](../../specs/391-dot-quick-sheet/spec.md). **Preview:**
[round two](../ux/companion-avatar-round-2.html), the characters to choose from, and
[round one](../ux/companion-avatar.html), the first sketch of the states (open them in a browser).
**Status:** the owner chose the character and the way to make it, and turned down Rive's paid
plan, on 3 December 2026 ("Decided by the owner" below). Hyper is now built natively with Core
Animation ("How Hyper is built, with no paid plan"); the Rive sections further down stay as the
record of the earlier recommendation. Round three, Hyper alone, is [hyper.html](../ux/hyper.html).
Questions 2, 3, 4 and 6 and the new questions 9 to 11 are open. Spec 391 is amended only after they are answered.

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

## Decided by the owner, 3 December 2026

Relayed by the 0.2 coordinator, who quoted him:

- **The character:** "A: Hyper", the speed pill standing up in frosted glass, with a visor face,
  the violet dot over its head and the trails as a scarf (round two, A).
- **Who makes it:** "By week refine and remix a community" (dictated). The coordinator reads it
  as "both: we refine and remix a community [character]": no designer for now. We refine Hyper
  ourselves and take from a CC BY Rive community character where it helps (its state machine,
  rig or motion), with credit in `NOTICE.md`. That reading is the coordinator's, not the owner's
  words; this note follows it.
- **Rive's paid plan:** "No, find another way, and if we need to implement something, let's see if
  there are existing libraries and best practices" (relayed by the 0.2 coordinator). So no paid plan
  of any tool, and nothing that ships with a splash screen or watermark.
- **CC BY artwork (question 8):** "Yes, artwork only (Recommended)" (relayed): CC BY 4.0 for artwork
  files only, credited in `NOTICE.md` and Settings → About; code stays MIT, Apache-2.0 or BSD. Asked
  directly whether to add it to `CLAUDE.md`, the owner answered "Record it in the note only", so it
  lives here, not in `CLAUDE.md`. The chosen route uses no such artwork yet.

- **Hyper's look (round three, [hyper.html](../ux/hyper.html)):** "the last render from Hyper… I like
  it, looks great". One change, to dictating: "let's remove the two dashes on the left and let's have
  the purple… the small purple bubble on the left. Like same as we currently have with the red and
  the white, but with the stylish from Hyper" (dictated, said directly in the avatar session). So
  while dictating Hyper is today's recording pill in Hyper's glass: the violet dot on the left where
  the red dot is today, the voice waves beside it, no trails. Done in the page the same day.

## Decided by the owner, 4 December 2026

After testing the real Hyper on his Mac (`docs/results/2026-12-04-hyper-gate.md`):

- **The numbers:** "Accept both (Recommended)" (relayed by the 0.2 coordinator): Hyper merges with
  alive at 0.062% CPU and key-down to recording at about 60 ms, a miss that was there before Hyper;
  a separate task works on recording under 50 ms (spec 391, D-10).
- **The look:** "Looks great. I think we want to change the dictation animation, and on waiting, I
  would like to include some Hyper small movement from time to time (small move and only from time
  to time), but some shake or small movement to left or right, or like moving the feet or something
  like that. Just to show that it is alive or something like that. The rest looks great" (relayed).
  So while waiting, every 20 to 60 s at random, one short movement: a shake, a lean left or right,
  or a hop; none with Reduce motion.
- **Dictating:** of four options on the page (round four), "B. Bars" (said directly in the avatar
  session): rounded bars beside the violet dot that jump with each syllable, and the dot pulses with
  the voice. They replace the three waves.

**Squash-merge planned.** This pull request is to be squash-merged with an edited message, so the
name dropped from round two (it clashes with another company's product), still in one commit message
on the branch, does not reach `master`.

## How Hyper is built, with no paid plan (checked 3 December 2026)

Rive's free plan cannot give a clean file: its pricing page says "Free exports play a Rive splash
screen. Any paid plan exports without it". The splash is data inside the `.riv`, which the open
runtime plays when the file's manifest marks it (`watermark.cpp` and `ManifestAsset::hasWatermark()`
in rive-runtime). Its command line documents a watermark on publishing below the paid plan; whether
a local build, signed out, carries it is unverified (two readings of the docs disagree), so it stays
a later check, not the plan. Removing a watermark from a free export is not an option. The only open tools that write `.riv` files
without the editor are a one-person npm package (MIT, version 0.1.1) and code with no licence, so
they fail the reuse rule. rive-ios is also a prebuilt dynamic framework whose bundled parts include
licences outside MIT, Apache-2.0 or BSD (HarfBuzz's old MIT, libpng, zlib, IJG). So Rive is out.

| Route | Licence | Free way to author | Rust drives state and level | At rest | CC BY art |
| --- | --- | --- | --- | --- | --- |
| **Core Animation layers with a state machine in Swift (chosen)** | Part of macOS; PocketSVG (MIT, maintained) turns SVG paths into `CGPath` | Hand-drawn SVG, kept in the repository and checked in the browser preview, as `hyper.html` already is | A state number and a 0-to-1 level over the existing swift-rs bridge; the level moves the wave layers only while listening | Repeating `CAAnimation`s (blink, breath) run in Core Animation's render tree, so HyperMe does no work per frame; with "Still" nothing is attached at all. To be measured | Yes, as SVG with credit |
| Lottie (lottie-ios, Apache-2.0) for canned moments, native layers for the waves | Apache-2.0 | Glaxnimate (GPL-3.0, a tool we never ship), hand-written JSON | Markers for segments; its fast engine refuses a live value per frame, so the waves stay native | Fast engine renders through Core Animation | Only if redrawn: a Rive file does not convert |
| dotLottie or ThorVG | MIT | LottieFiles tools (free tier limits), JSON | Numeric inputs to a state machine; dotlottie-rs could link from Rust | Draws every frame on the CPU while animating | As above |
| Rive | Player MIT; editor paid | Free plan only with a splash or watermark | Data binding | Draws in HyperMe's own process | Yes, but any export carries the splash |
| SpriteKit | Part of macOS | Sprites | Actions | Its own frame loop | Rarely useful |

**Why Core Animation.** It is Apple's own animation system, the standard way Mac apps animate, with no
new runtime and no licence exception. It suits a character made of a few rounded shapes, which is
what Hyper is: the morph into the pill is the body's rounded rectangle changing size and corner, the
face fading out and the waves fading in, all animatable layer properties. Apple's guide says the
render tree "performs the actual animations", so a looping blink costs HyperMe almost nothing; the
voice waves are the only part that changes every frame, and only while you dictate, from a display
link that macOS 14 stops when the view is hidden. Reduce motion comes from
`NSWorkspace.accessibilityDisplayShouldReduceMotion`. The cost is our own animation work, which the
browser preview has already set out state by state.

**Fallback:** Lottie (lottie-ios, Apache-2.0) with an animation written as JSON or made in a free
editor, the waves staying native.

**How it is made.** Every shape that morphs (the body into the pill, each mouth) is drawn with the
same points in every pose, since `CAShapeLayer.path` morphs only between such paths; Hyper's body is
a rounded rectangle whose size and corner animate, which needs no path morph at all. The browser preview is the source of the poses: each state is a set of numbers
(tilt, eye height, mouth, where the dot is, how far it is lying down), and the Swift version eases
between the same numbers. Hyper's parts stay separate layers (body, rim and gloss, visor, eyes,
brows, mouths, hands, scarf, the dot and its glow, waves), so blink, breath and gestures play
together. The red mark, the icon by the head and the speech bubbles stay where spec 391 puts them.
A CC BY community file can still lend a shape or an idea, redrawn as SVG with credit; none is needed
for round three.

**The spike, next.** Inside the native bubble from slice 1 (PR 413): Hyper's body, face, dot and waves
as Core Animation layers, and three modes measured on the owner's Mac by pid, with one test copy the
coordinator agrees to: still, alive (blink, breath, a gesture now and then) and listening with the
level at 30 a second. Measured: idle CPU and memory against R-34 and R-35 and `CLAUDE.md`'s budgets,
and the first listening frame against 0.1.

## Recommendation in short

1. **In 0.2:** the companion on the Mac. It covers every state of today's pill (listening, working,
   done, failed), plus thinking, "something new" with an icon and a red mark, and speech bubbles
   that say in text what 0.2 already knows. The answer, preview and alert cards open beside it, as
   they do beside the bubble now (QS-12).
2. **Later:** speaking aloud, which needs a voice, a setting and privacy rules. Mail news comes in
   0.3 with mail.
3. *Replaced on 3 December 2026: built with Core Animation, since the owner turned down Rive's paid
   plan ("How Hyper is built, with no paid plan"). The earlier text:* **Built with Rive,** an existing library, as the owner asked. Its player is MIT, it has state machines
   that blend one state into the next, and it can follow a live number such as the voice level.
   We build Hyper in Rive ourselves, partly from a remixed community character ("How Hyper gets
   built"). The C interface stays the same whichever
   library draws it (a state number and a voice level), so the drawing can be swapped inside Swift.
   **Fallback:** Core Animation in code, if a one-day check finds that Rive will not link into our
   Swift package, or that it costs too much at rest.
4. **Still at rest by default,** with "alive" as a setting once it has been measured.
5. **Hyper, refined by us and remixed from a community character,** on the coordinator's reading of the owner's answer (above). A Rive
   designer stays a later option, if our version falls short (about $4,000 and up for our brief,
   3 to 4 weeks; published prices, not quotes).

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
| **Rive** (rive-ios) | Player MIT, no runtime fees. The editor is a paid, proprietary web tool: files exported on the free plan show Rive's splash screen; the Cadet plan, about $9 per designer a month, exports without it. The editable source opens only in Rive's editor | Swift Package, shipped as a prebuilt framework (6.31.0); macOS 13.1 and later; AppKit through SwiftUI's hosting view or the older runtime's view (to check) | About 1.7 MB to download, 4.7 MB installed (Rive's figures for iOS; macOS not published) | Draws with Metal inside HyperMe's own process, so its drawing counts against HyperMe's CPU. Whether it stops drawing on its own when nothing moves is unverified (the docs show a manual pause, `isPaused`) | Data binding: set a number (the voice level, every frame is fine) or fire a trigger from Swift; the state machine blends states | Whoever edits in Rive's editor (we do, for now). Marketplace files are CC BY 4.0 |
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

**The check before choosing (the Rive spike, which joins slice 1a's measured gate):** link rive-ios into the
`HyperMeBubble` package that swift-rs links statically. Whether Rive's framework is static or
dynamic is not known; a dynamic one has to sit inside the app bundle. Then measure idle and
animating CPU and memory on the owner's Mac, in HyperMe's own process (Rive draws there), and
confirm it draws nothing at rest, pausing it when nothing moves if it does not stop on its own. If either fails, use Core Animation and draw a simpler
character in code.

Lottie is not recommended: no state machine, no live morph, and per-frame drawing on the main
thread for anything its fast engine does not support.

## Routes to a finished character

The previews are an agent's drawing in SVG: they settle the states, the morph and the identity,
but not the finish of a real character (light, weight, timing, the small motions that make it feel
alive). Checked on 3 December 2026:

| Route | Cost | Time | Fit for this public repository | How good it can get |
| --- | --- | --- | --- | --- |
| (a) Refine it ourselves, in code (Core Animation) or by hand in Rive | Our time; Rive's Cadet plan, about $9 a month per editor | Weeks | Our own work, MIT OR Apache-2.0 | Limited: about the level of round two |
| (b) Remix a Rive community character | Free; $9 a month to export without the splash screen | Days | Rive's terms put community files under CC BY 4.0, which allows commercial use and changes, with credit to the creator (in `NOTICE.md` and the About box) and a note of what changed. The file stays CC BY, labelled apart from the code | Medium: bound by someone else's design, and not ours to own |
| (c) Commission a Rive designer from our brief | One Rive Expert's published packages: $2,400 for 6 states without talking, $4,000 and up for 10 states with lip sync and the `.rev` source; another from $1,500 with the source, number of states not stated. Contra's guide gives $3,000 to $15,000 and more for complex interactive work. Our brief (9 states, talking, the source) is about $4,000 and up | 2 to 4 weeks | Good, if the contract assigns the work to the project or licenses it CC BY and delivers the editable `.rev` source. A plain "commercial rights" clause is not enough for a public repository | High: a character of its own |
| (d) Rive's AI agent or its command line (text files in Git), then polish by hand | Usage limits on the free and Cadet plans; credits on higher plans | 1 to 3 weeks | Our own work | Unverified: no independent review of its characters found |
| Stock packs (Envato, IconScout) | $15 to $50 | Days | **Does not fit**: their licences forbid passing on the source files | Medium |
| Lottie with AI generation | Low | Days | A second player, and Lottie's own licence for free files | Low to medium; no rigged characters found |

Community characters close to what we need (all CC BY, with a state machine; fetched today):
[AI Orb Mascot](https://rive.app/community/files/28088-53050-ai-orb-mascot/) (idle, typing, answer
received and error, with data binding: the closest to our states),
[Robot Mascot](https://rive.app/marketplace/27784-52502-robot-mascot/),
[Robot expressions](https://rive.app/marketplace/18720-35184-robot-expressions) (five expressions,
the face follows the cursor), [Robo buddy](https://rive.app/community/files/5067-10219-robo-buddy),
and, for the wave state only,
[Voice Input Animation](https://rive.app/marketplace/16248-30608-voice-input-animation). Two points
are unverified: whether a remixed file exported on the free plan also shows the splash screen, and
whether "Download" gives the editable source or only the playable file.

**Taken: (a) and (b),** on the coordinator's reading of the owner's answer ("Decided by the owner"
above). This note had recommended (c), a designer; that stays the option
for later if our version falls short.

## The brief (for us now, and for a designer later)

- **Identity:** HyperMe's logo and colours (`docs/brand/`, `docs/DESIGN.md`): the white speed pill,
  the violet dot `#8F74FF`, the two trails, the dark tile `#26262B` to `#111113`, Hyper violet
  `#7C5CFF`. Hyper, from round two, is the starting point; a remixed community file lends its
  state machine, rig or motion, never its look.
- **States**, as one data-bound enum `state`: waiting, listening, thinking, something new, telling
  you, done, failed, plus hover (a wave) and dragging. Every state blends into every other.
- **Live inputs:** a number `level` from 0 to 1 for the voice waves, set up to 30 times a second while
  listening; a trigger or number for the mouth while it talks; triggers for one-off reactions (hop,
  spark). Data binding, not the older state-machine inputs (Rive's guidance).
- **The morph:** on listening, the character turns into the logo's pill with live voice waves inside
  and the violet dot at its end, within about 300 ms, and turns back at the end. Recording never
  waits for it.
- **Layers:** blink and breath, mouth, body and secondary motion on separate layers, so they play
  together (as in Duolingo's character, with head and body as separate nested artboards).
- **Sizes:** 72, 96 and 120 pt, crisp at each, readable on dark and light desktops; room for a red
  mark and an icon by the head.
- **Motion rules:** still at rest unless "alive" is chosen; every effect finite or lasting only while
  its state lasts; a Reduce motion version where effects become fades or still poses.
- **Budgets:** file under 1 MB (Duolingo's is under 1 MB); nothing drawn at rest; idle and animating
  cost measured on the owner's Mac before it ships.
- **Delivery:** the `.riv` file, the editable `.rev` source, a list of the bound names, and the
  licence (assignment to the project or CC BY), recorded in `NOTICE.md`.

## How Hyper gets built

Checked on 3 December 2026 against Rive's pages (Sources).

**The community files to remix.** All are CC BY 4.0 on Rive's pages, and Rive's terms let any user
remix, change and use community files. What each holds inside (view model names, properties,
whether a number drives the waves) is not on the pages; it is checked when the file is opened.

| Use | File | What the page shows |
| --- | --- | --- |
| The state machine (first choice) | [AI Orb Mascot](https://rive.app/community/files/28088-53050-ai-orb-mascot/) by aln.omrv, 26 June 2026 | One state machine; it blinks and breathes at rest, leans in while you type, jumps when an answer arrives and winces on an error, all driven by data binding: the closest to waiting, listening, thinking, telling and failed |
| The voice waves | [Voice Input Animation](https://rive.app/marketplace/16248-30608-voice-input-animation) by jillianw, 22 January 2025 | Idle, listening and processing states; whether a number drives the waves is unverified (if not, we add one) |
| Expressive eyes (only if needed) | [Robot - expressions](https://rive.app/marketplace/18720-35184-robot-expressions) by deborah.n.oliveira, 1 April 2025 | Five expressions; the face follows the cursor |

**Credit.** CC BY 4.0 asks for the title, the author, a link to the source, a link to the licence,
a note of what changed, and any copyright or disclaimer notice the creator supplied, kept as given.
It goes in a new "Artwork" section of `NOTICE.md` and in Settings → About
(`app/web/src/settings/About.svelte`). Draft for `NOTICE.md`:

> **Hyper, the companion animation** (`hyper.riv`) is adapted from:
> - "AI Orb Mascot" by aln.omrv, https://rive.app/community/files/28088-53050-ai-orb-mascot/,
>   licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Changes: redrawn as
>   HyperMe's speed-pill character (frosted glass, visor face, violet dot, trail scarf); the state
>   machine and view model renamed and extended for HyperMe's states.
> - "Voice Input Animation" by jillianw,
>   https://rive.app/marketplace/16248-30608-voice-input-animation,
>   licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Changes: wave motion
>   reused, recoloured and driven by a number for the microphone level.
> - If used: "Robot - expressions" by deborah.n.oliveira,
>   https://rive.app/marketplace/18720-35184-robot-expressions, licensed under CC BY 4.0
>   (https://creativecommons.org/licenses/by/4.0/). Changes: eye shapes and timing adapted to the visor.
>
> HyperMe's own changes are under MIT OR Apache-2.0; the original parts stay under CC BY 4.0.

**Who does what, with which tools.**

- **The owner, in Rive's editor (a few clicks):** a free Rive account; Remix on each chosen file;
  "Download Backup" in the file browser, which gives the editable `.rev`; a look at the result and
  small fixes to curves where text is clumsy; and the plan decision (question 7).
- **Agents, as text:** Rive's command line turns a `.rev` into Rive Markup Language, an XML text format
  (`rive create --from-rev`). The RML lives in Git. In it agents draw Hyper's shapes, set its fills,
  animations, state machine and view model (an enum for the state, a number for the voice level),
  and check it without a window: `--verify`, `--screenshot` to a PNG, `--data` to set values,
  `--advance` to step time and `--test` for test scripts. Gradients and bones are not documented
  in RML yet (unverified); where text cannot do them, the owner does them in the editor.
- **Swift and the web page, as code:** the panel, the rive-ios view, and the C interface that sets
  the view model's values stay in Swift. The red mark, the icon by the head, the speech bubbles and
  the cards stay outside Rive, in Swift or the existing web page.

**Limits to know.**

- **The command line is Rive's own tool.** No licence is published for it, so it is treated as
  proprietary. It is a build tool, like the editor, and never ships in HyperMe; the player that ships
  (rive-ios) is MIT. `rive create` writes its own `AGENTS.md` and `CLAUDE.md`, so it runs in a
  separate folder and never over the repository's files.
- **Publishing needs an account.** Making, previewing and testing need no sign-in. Exporting the
  `.riv` the app plays needs `rive login`. On the free plan that `.riv` carries Rive's watermark and
  splash screen, and the plan allows 50 publishes a month. The Cadet plan (about $9 a month) removes
  both and allows 500 (question 7). So the `.riv` is published by hand and committed. The RML is checked locally before each commit; running Rive's command line in CI (a
  download, maybe a login) is a separate decision, not taken here.
- **Editable source:** the `.rev` and the RML are kept in the repository next to the `.riv`, so
  anyone can rebuild it with a Rive account.

## Next slices

These come after the spec 391 amendment. The Rive spike joins slice 1a's measured gate (which
merges with slice 1); Hyper's states replace the look work in slices 6b (look B's states) and 9:

1. **Rive spike inside the Swift bubble.** Link rive-ios into the `HyperMeBubble` package (static or
   dynamic is unknown; a dynamic framework must be embedded in the app bundle), play a first Hyper
   (the remixed state machine with Hyper's body), and measure on the owner's Mac, by pid, with one
   test copy: idle CPU and memory still, against R-34 (idle memory within 2 MB of the 0.1 bead) and
   R-35 (0.0% idle CPU, nothing animates at rest); alive, measured and recorded against `CLAUDE.md`'s
   "near 0%" (R-35 changes only if the owner picks alive, question 3); whether every part bundled
   in rive-ios is MIT, Apache-2.0 or BSD; CPU while listening with the level at 30 a
   second; key-down to recording and to the first listening frame against 0.1; and the drag on the
   real-size character. If Rive fails the link or the budgets, Core Animation in code is the fallback.
2. **Hyper's states.** The state enum and the voice level wired from Rust after the Recording status
   (R-52), the morph into the pill, the mark and icon, the speech bubbles and cards beside it, Reduce
   motion, and still or alive per the owner's answer.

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
- **Idle memory.** Spec 391's R-34 holds the bubble to within 2 MB of today's bead (R-50 holds the
  native one to it), inside the app's 100 MB budget. Rive's player and one character may add a few
  MB, which would break R-34: the spike measures it, and either it fits or R-34 is amended with the
  owner's yes.

## What follows in spec 391

Once questions 2, 3, 4, 6, 7 and 8 are answered, spec 391 is amended in a new pull request, with his words and date:

- the bubble becomes the companion, and the pill and ring become its states (D-9 and the logo-pill
  look replaced);
- R-46, R-51 and R-53 are rewritten;
- the Rive spike joins slice 1a's gate, and Hyper's states replace the look work in slices 6b and 9;
- the cell grows to the companion's size;
- the words move into the bubble beside it.

Slice 1's Swift skeleton stays: the panel, the link, and the events and commands are the same.

## Questions for the owner

1. **Which character?** *Answered, 3 December 2026: "A: Hyper".*
2. **How big?** 72, 96 or 120 pt.
3. **Alive or still when nothing happens?** Still costs nothing. Alive blinks and waves now and then,
   at a small, steady battery cost that we would measure on your Mac first. Recommended: still to
   start, and alive as a setting once measured.
4. **Speaking aloud later?** In 0.2 it tells you things in a bubble. Saying them out loud comes
   after, with a setting. Recommended: yes, later.
5. **Who makes the finished character?** *Answered, 3 December 2026: "By week refine and remix a
   community" (the coordinator's reading: we refine Hyper and remix a community character; no
   designer for now).*
6. **Show your words while you talk?** A bubble beside the companion could show the words as you
   speak, which the pill does not do today. It depends on the speech provider. Recommended: not in
   0.2; keep the waves only.
7. **Rive's paid plan when it ships?** *Answered, 3 December 2026: "No, find another way" (relayed);
   Hyper is built with Core Animation.* The question as asked: On the free plan the file the app plays carries Rive's logo
   (a watermark and a short splash screen). The Cadet plan, about $9 a month for one person,
   removes it. Recommended: free while we build and measure, Cadet before the first release that
   shows Hyper.
8. **May the repository hold CC BY artwork?** *Answered, 3 December 2026: "Yes, artwork only
   (Recommended)", recorded in this note only, at his word.* The question as asked: The remixed Rive files would stay under CC BY 4.0 (free
   to use and change, with credit), next to code that is MIT OR Apache-2.0. Like the few other
   licences you allowed by name, this would be a named exception for these files only, credited in
   `NOTICE.md` and Settings → About. Recommended: yes.

9. **Does Hyper look right?** *Answered, 3 December 2026: "I like it, looks great", with one change to
   dictating (above).*
10. **Dictating:** *answered with question 9: the glass pill with the violet dot on the left.*
11. **Motion when waiting:** too much, too little or right?

## Sources

Added 3 December 2026 for the route without a paid plan:
[Rive pricing](https://rive.app/pricing), [Rive CLI commands](https://rive.app/docs/cli/reference/commands.md),
[Rive format](https://rive.app/docs/runtimes/advanced-topic/format.md),
[rive-runtime dependencies](https://github.com/rive-app/rive-runtime/tree/main/dependencies),
[rive-generator on npm](https://registry.npmjs.org/@stevysmith/rive-generator),
[lottie-ios](https://github.com/airbnb/lottie-ios) (value providers in the Core Animation engine:
`Sources/Private/CoreAnimation/ValueProviderStore.swift`), [Glaxnimate formats](https://docs.glaxnimate.org/en/formats.html),
[PocketSVG](https://github.com/pocketsvg/PocketSVG), [ThorVG](https://github.com/thorvg/thorvg),
[dotlottie-ios](https://github.com/LottieFiles/dotlottie-ios),
[Core Animation basics](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html),
[NSView.displayLink](https://developer.apple.com/documentation/appkit/nsview/displaylink(target:selector:)),
[Reduce motion](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducemotion).

Earlier:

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
- Routes: [Rive terms of service](https://rive.app/docs/legal/terms-of-service.md) (community
  content under CC BY 4.0), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
  [Contra: Rive animators](https://contra.com/hire/rive-animators),
  [a Rive Expert's packages](https://contra.com/s/YvUEsmgk-interactive-rive-characters-and-mascots),
  [another's](https://contra.com/s/2QXrvEmo-interactive-mascot-design-and-rive-animation),
  [Rive agents](https://rive.app/agents), [Rive AI agent](https://rive.app/docs/editor/ai-agent),
  [Duolingo's Lily in Rive](https://rive.app/blog/duolingo-s-ai-powered-video-call-brings-lily-to-life),
  [Rive state machines](https://rive.app/docs/editor/state-machine/state-machine),
  [ThemeForest licence FAQ](https://themeforest.net/licenses/faq),
  [IconScout licence](https://help.iconscout.com/iconscout-digital-physical-license-policy),
  [LottieFiles licensing](https://help.lottiefiles.com/animation-licensing-basics-)
- Remix and command line: [remixing community files](https://rive.app/blog/remixing-files-in-the-rive-community),
  [file browser](https://rive.app/docs/editor/interface-overview/file-browser),
  [CLI overview](https://rive.app/docs/cli/overview.md),
  [CLI getting started](https://rive.app/docs/cli/getting-started.md),
  [CLI commands](https://rive.app/docs/cli/reference/commands.md),
  [CLI for agents](https://rive.app/docs/cli/agents), [RML](https://rive.app/docs/runtimes/advanced-topic/rml.md),
  [agent or CLI](https://rive.app/docs/editor/ai/agent-vs-cli.md),
  [CC attribution practice](https://wiki.creativecommons.org/Recommended_practices_for_attribution),
  [Voice Input Animation](https://rive.app/marketplace/16248-30608-voice-input-animation)
- Excluded: [spline-ios](https://github.com/splinetool/spline-ios),
  [Spine runtimes licence](https://esotericsoftware.com/spine-runtimes-license)
