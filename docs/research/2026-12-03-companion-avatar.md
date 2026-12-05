# HyperMe as a companion on the screen: scope and how to build it

**Date:** 3 December 2026. **For:** the owner, through the 0.2 coordinator, on spec
[391](../../specs/391-dot-quick-sheet/spec.md). **Preview:**
[round two](../ux/companion-avatar-round-2.html), the characters to choose from, and
[round one](../ux/companion-avatar.html), the first sketch of the states (open them in a browser).
**Status:** the owner chose the character and the way to make it, and turned down Rive's paid
plan, on 3 December 2026 ("Decided by the owner" below). Hyper is now built natively with Core
Animation ("How Hyper is built, with no paid plan"); the Rive sections further down stay as the
record of the earlier recommendation. Rounds three and four, Hyper alone, are [hyper.html](../ux/hyper.html).
**Round five, 4 December 2026:** [hyper-round-5.html](../ux/hyper-round-5.html) puts depth ("a 3D
version"), size, feet, the dictating look, a reaction to the open panel and the working look to the
owner as questions 12 to 18 ("Asked by the owner, 4 December 2026 (round five)" below). He
answered the same day ("Decided by the owner, 4 December 2026 (round five)" below): more volume, no
feet, today's bars, presenting the panel with a hand, the dot circling while working, the panel up
and to the left; the size (72 or 96 pt) is picked later on his own desktop. On 4 December 2026,
after the test copy, he chose 96 pt and alive waiting ("Decided by the owner, 4 December 2026 (the
test copy)" below). Questions 4 and 6 stay
open. Spec 391 is amended separately, agreed with the 0.2 coordinator.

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

## Asked by the owner, 4 December 2026 (round five)

Said directly to the style coordinator (dictated), after he chose to see states and size on one
page. These are asks, not yet decisions; the options are in
[hyper-round-5.html](../ux/hyper-round-5.html), and spec 391 is amended only after he answers.
*He answered the same day: see
["Decided by the owner, 4 December 2026 (round five)"](#decided-by-the-owner-4-december-2026-round-five).
This section stays as the record of what was asked.*

- "I like the current Hyper version that we have, but I don't know if we could do some like a 3D
  version of it, to be a bit more, you know. Because the two dimensions are a bit meh. If we could
  do three dimensions it would be great."
- "when the panel, you know when you click on Hyper and the panel is opened, I think it would be
  cool to do some extra animation, like Hyper looking. Like the panel should be in the top left of
  the head of Hyper. And I don't know, like doing some effect with hands or looking at the panel
  instead of looking at me."
- "when it's weighting, like the shapes, yeah, like something like moving the legs a little bit
  or something like that. It would also be great." (Dictated: by "weighting" he means waiting.)
- "the bars when I'm dictating they're moving too fast. They should be like slow waves or
  something like that I think."

The last ask changes what he said earlier the same day: he had chosen "B. Bars" for dictating and
said of the bars and the small movements "Good as they are" (D-11). It is recorded here as a new
ask, not yet a decision; D-11 stands until he picks one of round five's options. *He then kept
today's bars and withdrew this ask himself, so D-11 stands (see the decisions below).*

Where the panel sits ("the top left of the head of Hyper") is behaviour, which the 0.2 coordinator
owns (spec 391, R-10: today the sheet is centred on the bubble). Round five shows Hyper's reaction
in both places and passes the question on (question 18); how Hyper reacts does not depend on it.

### What round five offers

Each question has two or three options, one recommended, and each option says what it would cost
to build natively. The page keeps round four's rig: every state, reaction and small movement is a
set of pose numbers (listed at the bottom of the page), and the Swift version eases between the
same numbers.

| Question | Options | Recommended, and why |
| --- | --- | --- |
| Depth | A, flat as built today; B, more volume with the same technique; C, a real 3D model (shown as a 2D imitation, and labelled so wherever it is picked or drawn) | B: most of the 3D feeling; nothing new at rest and the same memory are expected, not measured; the morph into the pill unchanged |
| Size | 60 pt (today), 72 pt, 96 pt, at real size on light and dark with a Dock-like bar | 72 pt: the smallest size where feet, hands and a turned head read |
| Waiting | Two small feet, still at rest, and one more small movement: A, a weight shift; B, a foot tap; C, a small shuffle; or all three; or no feet | A: the calmest, and the whole body moves, so it reads when small |
| Dictating | A, slower, smoothed bars; B, a slow wave that flows on its own, its height following the voice; C, three wide soft shapes | B: it is what he described, and each level only sets a height (its cost is expected to match the bars; not measured) |
| Panel open | A, looks at the panel; B, looks and presents it with a hand; C, leans towards it. Each is one short movement that settles into a still pose | B: it answers both the hands and the looking |
| Working | A, round four's thinking (looks up, the dot circles its head); B, the dot breathes slowly (what R-51 asks for; not built yet: `HyperActivity` returns Hyper to its waiting mode while working); C, a light sweeps the visor | A: he saw it on the earlier pages, and it reads when small |

How each dictating option is driven from one level, set at most 30 times a second, each setting
drawing once: A sets the eleven bar heights in one transaction and Core Animation eases them; B's
flow is a repeating animation in the render tree and each level animates the wave's path between
same-point shapes of different height; C sets three heights eased at three speeds. In every
option the level is smoothed with a fast rise and a slow fall, and the violet dot pulses with it.

Two things on the page are there only to show an option and are not offered or costed. In section
1 Hyper follows the pointer, so the volume can be seen turning; the real Hyper does not follow the
pointer, and nowhere else on the page does it. The comparisons called "built today" are the Hyper
of the test copies: the normal build on the owner's Mac still shows the placeholder dot.

### Real 3D (option C): what was checked, 4 December 2026

HyperMe's minimum is macOS 13.0 (`app/src-tauri/tauri.conf.json`, `minimumSystemVersion`). Apple's
pages were read on 4 December 2026 through the data file behind each documentation page (listed
under "Sources"). No measurement was made; anything not confirmed on a fetched page says
"unverified".

- **SceneKit is deprecated.** Apple's SceneKit page: introduced in macOS 10.8, deprecated in macOS
  26.0, with the banner "SceneKit is deprecated, use RealityKit instead. For more information, see
  WWDC25 session 288". That session says: "This is a soft deprecation, meaning that existing
  applications that use SceneKit will continue to work", "SceneKit is now entering maintenance
  mode. Apple will only fix critical bugs", and for a new app "SceneKit is not recommended".
  `SCNView` is macOS 10.8 and later, so it covers HyperMe's minimum.
- **SceneKit can be still at rest.** `SCNView.rendersContinuously` is `false` by default: "the view
  redraws its contents only when something in its scene graph change or animates". While
  something animates it draws with Metal in the app. That its drawing counts in HyperMe's own
  process is inferred from the renderer exposing the app's Metal device and command queue; no
  fetched page states it (unverified).
- **RealityKit's useful parts need macOS 15.** `ARView` is macOS 10.15 and later with a virtual
  camera; SwiftUI's `RealityView` is macOS 15.0 and later; `BlendShapeWeightsComponent` (one shape
  changing into another, which the morph into the pill needs) is macOS 15.0 and later;
  `RealityRenderer` is macOS 15 and later. So RealityKit would mean either raising the minimum
  from 13 to 15 or keeping today's Hyper for macOS 13 and 14.
- **RealityKit draws all the time on the Mac.** An Apple engineer wrote on the developer forums
  (August 2022) that `renderOptions` is not available on macOS and "the frame rate of your app is
  set to the frame rate of the display". No documented way to pause `ARView` or `RealityView` was
  found. That breaks "nothing runs per frame at rest" unless the view is removed whenever Hyper is
  still (unverified whether that is cheap).
- **A see-through window is unverified for both engines.** `SCNView.backgroundColor` says only
  "SceneKit displays this color behind the contents of the rendered scene"; `ARView`'s backgrounds
  are a colour, a skybox or the camera feed, with no mention of transparency. Hyper's panel is
  transparent, so this needs a test before anything else.
- **Cost.** Apple publishes no CPU or memory figures. Developer reports on Apple's forums, not
  measured by us and not confirmed by Apple: an empty `ARView` on macOS at about 65% CPU against
  0% for the same scene in SceneKit (March 2026); about 1 GB for a simple cube on the macOS 13
  beta (August 2022); on iOS an empty RealityKit scene at about 330 MB against about 80 MB for
  SceneKit (November 2020). Hyper's whole app is 57 to 62 MB today.
- **The morph into the pill.** SceneKit's `SCNMorpher` needs its targets to be "topologically
  identical" to the base shape (Apple's `SCNMorpher` page), so the pill has to be sculpted into the
  model as a second shape with the same points. Whether RealityKit's blend shapes need the same is
  unverified: the `BlendShapeWeightsComponent` page does not say. The voice inside the pill would
  stay flat layers drawn on top (our reading, not tested).
- **Pre-rendered frames.** A layer's `contents` is animatable (Apple's Core Animation guide,
  "Animatable Properties"), so a film of Hyper could be played by Core Animation, but the guide's
  [Core Animation Basics](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html)
  page warns: "You would typically not use Core Animation to replace the content of a view 60
  times a second, such as in a cartoon". Whether such a film costs
  nothing in HyperMe's process is unverified. Memory by arithmetic: one frame at 120 pt on a 2x
  screen is 240 x 240 x 4 = 230,400 bytes, so 60 frames are about 13.8 MB, and a pill frame of
  480 x 240 doubles that; at 96 pt, 100 frames are about 14.7 MB. HEVC video with alpha plays in
  `AVPlayerLayer` with a transparent background since macOS Catalina (WWDC 2019 session 506), at a
  decoder's cost while it plays (not measured). Either way each movement is fixed when it is
  rendered: no head that follows the pointer, and every state, size and reaction needs its own set.
- **Who makes the model, with no paid tool.** Blender is "GPL 3.0 or later", and its manual says
  "The GPL only applies to the Blender application and not the artwork you create with it"
  (Blender's repository; blender.org's own licence page could not be fetched, so its wording is
  unverified). Blender exports `.usdz` and USD, with shape keys as USD blend shapes and armatures
  as skeletons, and glTF (its exporter is Apache-2.0). Apple's Reality Composer Pro 3 is free but
  "requires macOS 26.5 or later"; Reality Converter is no longer listed. Sculpting, rigging and
  animating a character is a different skill from the drawing done so far; time is not estimated.
- **Licences.** SceneKit and RealityKit are part of macOS. Google's Filament is Apache-2.0 with a
  Metal backend, but it would be a new renderer in HyperMe's process; not looked at further.

**Reading.** A real model is possible, but it is the only option in round five that could break
the budgets, and at 60 to 96 pt it looks close to B. The one engine that fits macOS 13 and can be
still at rest is the deprecated one. So round five recommends B and leaves C for later: if he
still wants it after seeing B on his Mac, the first step is a measured spike of an `SCNView` in
the transparent panel (does it draw on a see-through window, what it adds to memory, what it
costs while a movement plays).

## Decided by the owner, 4 December 2026 (round five)

Dictated to the style coordinator directly. His first reply, on the letters of
[hyper-round-5.html](../ux/hyper-round-5.html):

> "So starting from the top first one like B, more volume I think it's fine. Then the size. I am
> between 72 points and 96 points. I'm not sure if the size that I see here is like real, but
> between one of those two. Then on the weight in a small fit, I think it's maybe better without
> fit, I'm thinking now. It's like a robot that is floating in the air. I think it's maybe better
> without fit. Then in number four, dictating I think today fast parse is better. I think I like
> the current ones. And then on number five, when the panel opens, yes, the B, the recommended. I
> think I like that one. I don't know if I would move the yes, I think that that one is fine.
> Whenever it's working, yes, the recommended A is good."

(Dictated: "weight" is waiting, "fit" is feet, "fast parse" is fast bars.)

Then the style coordinator asked two questions. On size, offered "On my desktop, later
(Recommended)", "72 pt" or "96 pt", he chose "On my desktop, later (Recommended)". On where the
panel opens, offered "Centred above, as today (Recommended)" or "Up and to the left", he answered:

> "I think,.I think it's better to do it up and left. with a rule as you mentioned when it is on the
> left side. the reason is: Generally speaking I will have it on on the sides of the screen, so it's
> not like blocking my view. So generally speaking it will be on the like Hyper will be on the right
> bottom side of my screen. So that's why I think it's interesting to open it in the top left. And
> yes, of course, you will have to be like flexible to depending on where Hyper is on the screen to
> open the panel on a different place. But that's my reasoning."

What that decides:

1. **Depth:** B, more volume. Real 3D is not pursued.
2. **Size:** 72 or 96 pt, picked on his own desktop from one short test copy when Hyper goes into
   the real bubble. The cell stays 60 pt until then. *He picked 96 pt after the test copy (D-15).*
3. **Feet:** none. The small movements while waiting stay as they are (shake, lean left or right,
   hop). He withdrew his ask for leg movement himself ("a robot that is floating in the air").
4. **Dictating:** today's bars stay. D-11 stands, and he withdrew the slow-waves ask himself.
5. **When the panel opens:** B, Hyper looks at the panel and presents it with a hand, then holds
   the pose while it is open.
6. **Working:** A, Hyper looks up and the violet dot circles its head. This differs from spec 391
   R-51's "the dot breathes slowly", which is amended with the spec.
7. **Where the panel opens:** up and to the left of Hyper's head when Hyper is at the bottom right,
   with a rule that follows where Hyper is on the screen. The rule, and spec 391 R-10, belong to the
   behaviour side (the 0.2 coordinator), which has his words; he has not seen a rule yet.

**What follows.** The looks (more volume, presenting the panel, the dot circling while working) are
being built in `Hyper.swift` in their own pull request, not yet wired into the bubble. Spec 391 is
amended separately, agreed with the 0.2 coordinator.

## Decided by the owner, 4 December 2026 (the test copy)

Said directly to the style coordinator, after Hyper went into the real bubble (PR 483) and he
watched it in test copies at 60, 72 and 96 pt. The size sentence about "midium size" and the red-dot
sentence were said while the 60 pt run was on screen; "96 pt, the bigger one" while the last 96 pt
run was on screen.

- **Waiting:** offered "Decide in the test copy (Recommended)", "Breathe and blink all day" or
  "Still, small movements only", he first chose "Decide in the test copy (Recommended)". After the
  test copy, asked which he preferred, he chose "Breathe and blink". Hyper waits alive, with the
  small movement every 20 to 60 s (spec 391, D-13).
- **Size:** watching the 60 pt run, "if the test I am seeing are with midium size, we definitely
  want the bigger size."; after seeing 72 and 96 pt, "96 pt, the bigger one". He also told the 0.2
  coordinator "Yes, 96 pt" (relayed). The cell is 96 pt since PR 504 (D-15).
- **Dictating:** "when we are dictating, we should change the purple ball to red one. the other
  things can remain the same way". The dot is the pill's recording red while dictating (D-14).

The numbers at 60 pt are in [the gate's results](../results/2026-12-04-hyper-gate-60.md). The 72 and
96 pt runs were stopped at 270 s and wrote no report. Delivered since: the sheet's side with the
sheet-open command (PR 487), and the 96 pt cell with the bubble's references at 96 pt (PR 504).
Still open:

- the ring's look (a placeholder in the bubble);
- the hover label's look;
- the ask box's look;
- the two sets of bars while dictating (Hyper's pill and the web pill beside it);
- the owner's review of the 96 pt numbers (`docs/results/2026-12-05-hyper-gate-96.md`, 5 December 2026);
- questions 4 and 6 above.

## Said by the owner, 5 December 2026 (the installed Hyper)

Said directly to the style coordinator, about the Hyper in his installed app (96 pt, more volume,
no feet, waiting alive, the red dot while dictating):

> "I think the current size of Hyper avatar is good and I think the animations are also good, like
> we may want in the future to improve them a little bit, but for now it's more than fine."

So Hyper itself stays as it is; small improvements to the animations may come later. The things
around Hyper, still open above, are put to him in
[hyper-round-6.html](../ux/hyper-round-6.html), each with lettered options and one recommendation.
**Open, not decided** (answered later the same day; see the next section):

1. How Hyper shows that something waits: A, a small violet ring round the dot (recommended,
   keeps QS-6); B, a small red mark with an icon by the head (changes QS-6's violet); C, the dot
   turning into the icon (adds an icon to QS-6). No number on Hyper in any of them.
2. The hover label: A as today; B refined in the same place (recommended); C beside the head with
   a hint of Hyper's glass.
3. While dictating, one set of bars: A, Hyper's pill only, as pull request 506 does (merged into
   master on 5 December 2026; recommended, his yes confirms it); B, both, as before pull
   request 506. (The 0.2 coordinator installed master 8ce53d9, which has pull requests 506 and
   515, on his Mac the night of 4 to 5 December; see the next section.) His
   words about the installed build, relayed by the 0.2 coordinator (5 December 2026): "now I'm
   dictating and I see the old black pill and the new Avatar transformed into a dictation pill. So
   it's a bit weird."
4. The short words beside Hyper: A, the pill's own capsule (recommended); B, a speech bubble with
   a tail (an exception to U-8). And an error with Retry: A, today's red-edged capsule
   (recommended); B, a small card that says the words are saved.
5. Working with Reduce motion on: A, as built (a still pose looking up, the dot at rest); B, the
   dot held beside the head, up and to the right (recommended).
6. When Hyper tells you something, a preview for later: A, as drawn (recommended); B, quieter;
   C, the card only.

**Decided, not a question on the page:** hands-free on Hyper's own pill. His words, relayed by the
0.2 coordinator (5 December 2026): "when I do the double FN. It only works on the old pill. The new
pill doesn't work. We should. You can also ask the style coordinator to create the style for this or
create it yourself. Just mimic, like just copying what we have. But yes, we definitely need to fix
this." Hyper's dictation pill gets the ✕ and ✓ in the old pill's look; the behaviour side built
it in pull request 515 (merged 5 December 2026, and in the build installed on his Mac the night of
4 to 5 December). Round six shows a drawing from it, not the built thing.

## Decided by the owner, 5 December 2026 (round six)

The owner answered the style coordinator directly, one question at a time, by clicking an option
on each. These are picks, not his own words; the labels in quotation marks are the options he
clicked.

1. Something waits: he picked "B: red mark with an icon". Asked which colour, since the dot is red
   while dictating (D-14) and he had chosen violet on 2 December, he picked "Same mark, in amber"
   (the other options were "Red, as drawn" and "Same mark, in violet"). So the mark is B's (its
   place by the head, top right, its size and its icons: a tick for a task, a calendar for a
   meeting, a plug for a connector that needs a yes) in amber, with no number on Hyper. This
   replaces the violet ring of 2 December (QS-6).
2. The hover label: he picked "A: as built today".
3. One set of bars while dictating: he picked "A: yes, only Hyper's pill", after using the build
   with pull request 506 since the night of 4 to 5 December: the 0.2 coordinator installed master
   8ce53d9 on his Mac that night and reported it to the style coordinator; 8ce53d9 has pull
   requests 506 and 515.
4. The short words beside Hyper: he picked "A: today's dark pill". An error with Retry: he picked
   "A: today's error pill".
5. Working with Reduce motion: he picked "A: as built".
6. When Hyper tells you something (later, a direction only): he picked "A: hop, glance, talk".

What each means for building:

- Only the mark is new work: B's mark in amber, with a short finite moment when something arrives
  (a pop and three slow pulses), then still; with Reduce motion only a fade, with no change of
  size. The count
  stays in the hover label and the sheet's Waiting tab. Rust must tell the bubble what waits (a
  task, a meeting, a connector), a change to the bubble's commands that is the behaviour side's
  and not agreed yet; spec 391 records the decision as D-16. The behaviour side proposed it on
  5 December 2026 (final only once its slice 5 pull request is reviewed): one command carrying the
  single most urgent kind (nothing, task, meeting, connector, or other), with connector before
  meeting before task before other; Swift only draws it. "Other" covers dictionary suggestions now
  and mail drafts in 0.3; the page proposes a plain dot for it, since it has no single meaning and
  a bell would repeat what the mark already says (only proposed). Which amber is still open:
  [hyper-round-6.html](../ux/hyper-round-6.html), section 1, draws three (the light-appearance
  values of `--color-orange` and `--color-orange-text`, and a deep amber #d97706 between them)
  and recommends the deep amber, the only one where the white icon reaches 3:1. The mark uses one
  fixed colour in both appearances, not a token lookup. Still open too: while Hyper works right
  after a dictation the dot's orbit crosses the mark; the page asks whether the dot passes behind
  the mark (recommended: the mark stays and comes back as soon as Hyper stands up from the pill) or
  the mark fades while working (it comes back when working ends).
- 2, 4a, 4b and 5 stay as built: nothing to do.
- 3 confirms pull request 506 (merged into master on 5 December 2026, installed that night).
- 6 is a direction for later, when cards rise on their own; nothing is built for it now.

## Defaults taken by the style coordinator, 5 December 2026

The owner did not pick the two choices round six left open (which amber, and 1b: the mark while
Hyper works). His words, relayed by the General Coordinator on 5 December 2026 (not said to the
style coordinator directly):

> "On style used red or amber or whatever, I don't care now. Things should work and I will provide
> more feedback when I start using it."

So the style coordinator's defaults apply. They are defaults, not his picks, and stay open to his
feedback after daily use:

- **The amber:** the deep amber, #d97706, one fixed colour in both appearances (not a token
  lookup). The white icon on it is 3.2:1, the only one of the three drawn where it reaches 3:1.
- **1b, the mark while Hyper works:** A, the dot passes behind the mark, which stays shown while
  Hyper works; after a dictation the mark is back as soon as Hyper stands up from the pill.

Built natively in Hyper's drawing (`Hyper.swift`, `HyperEffects.swift`) with these defaults; the
bubble calls it once the behaviour side's `hm_bubble_set_waiting(kind)` lands. Setting what
waits never plays the moment, so what already waits at start shows still; the moment plays only
when Rust says something arrived (the ring's breathe).

Also decided the same day: hands-free keeps the ✕ in place of the red dot on Hyper's pill. After
his hands-on checks the owner picked "Keep ✕ (Recommended)", relayed by the 0.2 coordinator.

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
2. **How big?** 72, 96 or 120 pt. *Asked again as question 13; answered 4 December 2026: 72 or 96 pt,
   picked later on his own desktop. After the test copy the same day: "96 pt, the bigger one" (D-15).*
3. **Alive or still when nothing happens?** Still costs nothing. Alive blinks and waves now and then,
   at a small, steady battery cost that we would measure on your Mac first. Recommended: still to
   start, and alive as a setting once measured. *Answered, 4 December 2026, after the test copy:
   "Breathe and blink" (D-13).*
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
11. **Motion when waiting:** *answered, 4 December 2026: a small movement every 20 to 60 s (D-11).*

Round five, 4 December 2026 ([hyper-round-5.html](../ux/hyper-round-5.html), section 8), all
answered the same day ("Decided by the owner, 4 December 2026 (round five)" above):

12. **How solid should Hyper look?** *Answered: B, more volume.*
13. **How big?** (Question 2 again.) *Answered: "On my desktop, later (Recommended)": 72 or 96 pt,
    picked from a test copy on his desktop. After the test copy: "96 pt, the bigger one" (D-15).*
14. **Small feet, and which foot movement while waiting?** *Answered: no feet; the small movements
    stay as they are.*
15. **What replaces the fast bars while dictating?** *Answered: nothing; today's bars stay (D-11).
    Later the same day, watching the test copy, he asked for the dot to be red while dictating (D-14).*
16. **How should Hyper react when the panel opens?** *Answered: B, looks and presents it with a hand.*
17. **How should Hyper look while it works?** *Answered: A, the dot circles its head.*
18. **Where should the panel sit?** *Answered: up and to the left when Hyper is at the bottom right,
    with a rule that follows where Hyper is; the rule is the 0.2 coordinator's.*

## Sources

Added 4 December 2026 for real 3D (round five), all fetched that day. Apple's documentation pages
were read through their data files, `https://developer.apple.com/tutorials/data/documentation/<path>.json`:
[SceneKit](https://developer.apple.com/documentation/scenekit),
[SCNView](https://developer.apple.com/documentation/scenekit/scnview),
[rendersContinuously](https://developer.apple.com/documentation/scenekit/scnview/renderscontinuously),
[SCNSceneRenderer](https://developer.apple.com/documentation/scenekit/scnscenerenderer),
[SCNView.backgroundColor](https://developer.apple.com/documentation/scenekit/scnview/backgroundcolor),
[SCNMorpher](https://developer.apple.com/documentation/scenekit/scnmorpher),
[ARView](https://developer.apple.com/documentation/realitykit/arview),
[RealityView](https://developer.apple.com/documentation/realitykit/realityview),
[RealityRenderer](https://developer.apple.com/documentation/realitykit/realityrenderer),
[BlendShapeWeightsComponent](https://developer.apple.com/documentation/realitykit/blendshapeweightscomponent),
[Core Animation](https://developer.apple.com/documentation/quartzcore).
Also: [WWDC25 session 288, Bring your SceneKit project to RealityKit](https://developer.apple.com/videos/play/wwdc2025/288/),
[WWDC19 session 506, HEVC video with alpha](https://developer.apple.com/videos/play/wwdc2019/506/),
[Core Animation guide, animatable properties](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/AnimatableProperties/AnimatableProperties.html)
(page dated 9 March 2015, for `contents` being animatable),
[Core Animation guide, Core Animation Basics](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html)
(page dated 9 March 2015, for the warning about replacing a view's content 60 times a second),
[Apple's AR tools page](https://developer.apple.com/augmented-reality/tools/),
developer forum threads [712594](https://developer.apple.com/forums/thread/712594) (August 2022),
[817695](https://developer.apple.com/forums/thread/817695) (March 2026),
[667657](https://developer.apple.com/forums/thread/667657) (November 2020) and
[787674](https://developer.apple.com/forums/thread/787674) (June 2025, Reality Converter),
[Blender's licence](https://projects.blender.org/blender/blender/raw/branch/main/release/license/license.md),
[Blender manual, licence](https://projects.blender.org/blender/blender-manual/raw/branch/main/manual/getting_started/about/license.rst),
[Blender manual, USD](https://projects.blender.org/blender/blender-manual/raw/branch/main/manual/files/import_export/usd.rst),
[glTF-Blender-IO](https://github.com/KhronosGroup/glTF-Blender-IO),
[Filament](https://github.com/google/filament).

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
