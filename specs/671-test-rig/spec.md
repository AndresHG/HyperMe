# The test rig: a machine runs every step before the owner does

**Status:** approved by the owner in full on 8 December 2026 (slices 0 and 1 earlier the same day;
the rest, with Q-1 to Q-3, by his own button answers relayed by the General Coordinator; section 12).
**Issue:** [#671](https://github.com/AndresHG/hyperme/issues/671). **Size:** L: it adds a seam to the
capture code, a developer tool, CI jobs and a rule for every later spec, and it needs several pull
requests.
**Written against:** `master` at 472fe20.
**Traces to:** the way of building the owner adopted on 8 December 2026
(`docs/research/2026-12-08-how-we-build.md`, sections 2.2, 4 and 8.1, on `master`). His
answer on order (8.1, point 6): the rig is built beside his feedback list, not before it, starting
with the late microphone start ([#645](https://github.com/AndresHG/hyperme/issues/645)). His answer
on money (point 5): anything with a cost is priced and brought to him before it is bought.
**Related:** #645 (the first user of slice 1), #441 (key-down speed), #670 (the gates as files; the
verifier is defined there), the build-speed work in `.github/workflows/` (another thread).

## 1. Problem and goal

In 0.2 the hands-on checks were the slowest part of the work:

- Three hands-on steps given to the owner in one sitting were wrong (a step that contradicted the
  spec, a step in the wrong place, a step for a slice that had moved).
- Every test copy appears on the Mac he works on, one at a time, in a slot he has to give.
- Real faults were found only by him using the app. With a Bluetooth microphone the time from
  key-down to recording was 194 to 439 ms against a budget of under 50 ms, so the first words, and
  with them "Hyper", were cut (#645). The numbers were in the local trace store. Nothing watched
  them.

**Goal:** no step reaches the owner unless a machine ran it first, and what still needs a person
is a short list that is known on day one of a version.

This spec decides the layers of the rig, the first slice (a replay microphone), the budget report,
how windows and the look are checked, the nightly live job, and how the verifier gate uses all of
it. It writes no product behaviour: nothing the user sees changes.

## 2. Two corrections to the brief

Reading the code changed two things the research note and the hand-over notes say.

1. **The native bubble already has off-screen reference renders.** Spec 391 AC-20 added them:
   `crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperMeBubbleTests/OffscreenRender.swift`
   renders Hyper and the bubble's drawing through `CARenderer` on a Metal texture, with 108
   approved images in `Tests/HyperReferences/`, and `swift test` runs them in the Mac job. What is
   missing is narrower: the label beside the bubble, the bubble as a window (shadow, place, the
   pill panel next to it), a sheet of all renders for the design gate, and a rule that a render
   test which did not run counts as failed. This spec extends that harness. It does not add a
   second one.
2. **The approved page images are never compared in CI.** `app/ui-tests/approved/` holds 112
   images made on a Mac. The `pages` job runs on Linux with `--ignore-snapshots`
   (`.github/workflows/ci.yml`, `npm run test:behaviour`), so a page that looks wrong passes every
   check until someone runs the comparison by hand on a Mac. Closing this is cheap and comes
   early (slice 4).

Also noted: the repository is public since the 0.1 release, so GitHub's standard Mac runners cost
nothing (section 9). The `plan` job in `ci.yml` still has a branch for a private repository.

## 3. Words

- **Rig:** all the automatic checks together, and the tools that run and report them.
- **Layer:** one kind of check (section 4). Lower layers are faster and run more often.
- **Replay microphone:** a made-up input device for tests. It plays a clip on a clock the test
  controls, with a set start delay, gaps and device changes.
- **Air:** the sound a clip says was in the room, on a timeline that starts at key-down. Every
  made-up device hears the same air, each with its own delay.
- **Lost lead:** the milliseconds of air between key-down and the first sample that reaches speech
  recognition. Today it equals the device's start delay.
- **Rig build:** a build of the app with the Cargo feature `rig`. It is never a release build. It
  can swap the microphone, the providers and the key presses for scripted ones.
- **Ledger:** for one spec, the table of each `AC-n` with its result: passed, failed, not run, or
  needs a person, each with evidence.
- **Needs a person:** a criterion no machine can check. It carries one reason code from section 6.
- **Needs his Mac:** a check a script runs unattended on the owner's Mac, in a slot the
  coordinator manages, because a shared runner cannot stand in for his hardware. Code M.
- **Machine half:** the part of a hands-on step the rig can run. A step is given to the owner only
  after its machine half passed on the same build.
- **Approved image:** a reference picture a screenshot is compared with.
- **Probe:** a short job that tries something on a GitHub Mac runner and writes down what
  happened, before anything is designed around it.

## 4. The layers

Times are estimates until the slice that builds a layer measures it and writes the number to
`docs/results/`. "Runner" is a GitHub-hosted standard Mac runner (`macos-26`, 3 cores).

| Layer | What it is | Replaces, of today's hands-on checks | Cannot check | Time per run | Runs |
| --- | --- | --- | --- | --- | --- |
| 1 | Unit tests; command tests with Tauri's in-process test runtime (`tauri::test`) | logic and command wiring | anything with a window, a device or another app | today's `cargo test` | every pull request (exists) |
| 2 | The replay microphone under the capture code | "the first words are cut", a device that starts late, drops out or goes away | what a real headset does; it replays a model of one | under 10 s | every pull request |
| 3 | Speech results as text: invented utterances through the router; the owner's own samples with saved transcripts on his Mac | "does it still catch Hyper" after a change to routing or cleanup | whether live speech recognition hears the name; that needs a paid call | seconds in CI; 1 to 2 minutes on his Mac | text sets on every pull request (exists in part); his samples on his yes |
| 4 | Page tests with mocked commands and approved images; the bubble's off-screen renders | "the card looks stretched", the look of every web page and of Hyper | native window chrome, real data, focus | 6 to 10 runner minutes | every pull request that touches pages or the bubble |
| 5 | End-to-end tests that drive a rig build's real pages | click-through of windows and cards with the real commands behind them | the native bubble, focus in other apps, hover and drag (the driver sends a bare click) | 12 to 20 runner minutes cold, 5 to 8 warm | pull requests that touch the app or pages; never on the owner's Mac |
| 6 | A nightly live job on a clean runner: a virtual microphone, a small fixture app, window captures | focus taken from the other app, paste, the secure-field rule, the native look; a watch on idle memory and CPU | real headsets, first permission prompts, taste, a budget in megabytes (a runner is not his Mac) | 25 to 35 runner minutes | nightly, after the owner's yes (section 9) |
| 7 | A nightly budget report from the trace store | one-off speed measurements; the watch that was missing on 5 December | anything the traces do not record | under 10 s, no runner | nightly on the owner's Mac; and inside layer 6 |
| 8 | The owner, and unattended runs on his Mac | | | | the short list of section 6 |

What each layer needs from the others: layers 5 and 6 need the rig build (slice 6). Layer 6 needs
the probe (slice 5) to say what a runner allows. Layer 7 needs nothing new in the app.

## 5. Requirements

### The rules of the rig

- **R-1** The rig shall never call a paid API and never need a key. A check that needs a paid call
  is not part of the rig; it is a run the owner starts (reason P5).
- **R-2** The rig shall add no dependency to the app outside MIT, Apache-2.0 or BSD. A tool under
  another licence may be installed on a CI runner; it is never linked, bundled or copied into the
  repository.
- **R-3** The repository shall hold no audio file and no transcript of real speech. Clips are
  generated by code from tones (section 7.2). Utterance texts in the repository are invented.
- **R-4** The rig shall send nothing anywhere by itself, with two stated exceptions inside GitHub:
  a CI job may upload artifacts of its own run, and a red nightly job may open or update one
  tracking issue that names checks and holds numbers only. The nightly report on the owner's Mac
  writes local files only.
- **R-5** On the owner's Mac the rig shall open no window, play no sound, post no key or mouse
  event and start no copy of the app, with one stated exception: the unattended runs coded M
  (section 6), which the coordinator starts in the slot it already manages. Such a run opens no
  window; a run that sends the app its own key presses shows the recording pill while it lasts.
  Layers 1 to 4 and 7 meet the rule by construction. Everything that starts a rig build or posts
  input refuses to run unless it is on a GitHub-hosted runner.
- **R-6** The rig shall never stop, replace or write to the owner's installed app or its data. The
  budget report opens his trace store read-only, through a reader that cannot write.
- **R-7** A release build shall contain no rig code: the features `rig` and `replay` are off, and
  a check fails if the release build's feature tree or its binary names them.
- **R-8** A check that was expected and did not run shall count as failed. A skipped test, a
  measure with nothing to measure, and a report that is out of date never show as passed.
- **R-9** A layer 1 to 4 check shall give the same result on every run: no real sleeps, no real
  clock, no network.
- **R-10** A check in layers 5 or 6 that fails and then passes on a retry twice in seven days
  shall move to a quarantine list in the repository, with a named owner and an end date at most
  14 days out. A quarantined check still runs and is still reported; it does not turn a job red
  until its end date.

**Checks added red** (spec 1049, slice 1; approved by the coordinator, 18 December 2026). A check
may be added before the code it checks, failing, so the slice that builds the code turns it
green. It then goes on `rig/awaiting-checks.txt`, in the same pull request, with the spec and slice
that will make it pass (`<live|e2e>::<check> <spec>/<slice>`). While it is listed, its own `not ok`,
reported exactly once, does not turn the live night or the end to end run red; its `ok`, a skip, a
missing line or a second line does (R-8 still holds: a check that did not run is red). The slice
that makes it pass takes it off the list in its own pull request. A name on the list that is not a
check, or a list that cannot be read, is red. Unlike the quarantine (R-10), the list is for checks
that have never passed, and it has no end date: its slice ends it.

### The replay microphone (slices 0 and 1)

- **R-11** The capture code shall reach the system's audio input, its threads and its waits only
  through one seam (section 7.1). Everything that decides which stream starts, when, and which
  audio is kept sits above it. The seam also tells the policy the kind of an input (built-in,
  Bluetooth, USB, virtual, other) from a cache filled off key-down, so that a start can decide
  by kind without asking the system.
- **R-12** While a test runs, a replay device shall deliver the clip's air on a clock the test
  moves, in buffers of the device's own size, rate and channel count.
- **R-13** A replay device shall be able to: take a set time to open; block for a set time when
  started; deliver nothing for a set time after it starts; deliver buffers of zeros for a set
  time after it starts; fail to start a set number of times; go silent for a stretch; go away at
  a set time; and stop being the default input a set time after that.
- **R-14** A test shall be able to read, for one dictation: the lost lead, which of the clip's
  words reached speech recognition and for how long, whether any air arrived twice or out of
  order, and how many streams were opened and device lists read.
- **R-15** Behaviour with a real device shall not change in slice 1, and a real key-down shall be
  no slower.
- **R-16** The fix for #645 shall be made above the seam and proved through it. The shape of a
  real headset's late start shall be measured before that fix is designed (slice 0, AC-8); until
  the measurement exists, every test of a late start runs every start shape of R-13.

### The budget report (slice 2)

- **R-17** A command shall read a trace store and print, for a window of days, the measures of
  section 7.4 with their counts, as numbers only.
- **R-18** The command shall open the store with a reader that cannot write: no schema change, no
  retention, no writer thread.
- **R-19** When a measure is over its threshold with enough dictations behind it, the report shall
  be red and say which measure, by how much, and since which day.
- **R-20** When a measure finds nothing to measure although dictations were traced, the report
  shall be red and say "not measured".
- **R-21** On the owner's Mac the report shall run nightly without him, read the installed app's
  store, and write to a local folder. It shall also sample the running app's memory and CPU when
  the app is running, without touching it. A result older than 36 hours shall count as red.
- **R-22** Thresholds shall be set from a table of the owner's own past days, and shall change
  only by a pull request that shows which days turn red.
- **R-23** Numbers reach `docs/results/` only through a pull request a session opens, as today.

### The look (slices 4 and 8)

- **R-24** Every approved page image shall be compared on every pull request that changes a page,
  on a Mac runner with a pinned system version.
- **R-25** From slice 4 on, approved images, for pages and for the bubble, shall be made by a job
  on that runner, never on a developer's Mac.
- **R-26** Each run that renders the bubble or the pages shall keep one sheet of its images as an
  artifact, for the design gate.

### End to end and live (slices 5 to 8)

- **R-27** A rig build shall take a scenario: its own folders for data and logs, an empty secret
  store, a replay or real microphone, scripted providers and scripted key presses. With no
  scenario it behaves as a test copy does today. Meetings are recorded from made-up streams, or,
  with `real_streams` in the scenario, from macOS's own, which ask at every opening whether this is
  a GitHub-hosted Mac and open nothing on any other (#1630).
- **R-28** Before layer 5 or 6 is designed in detail, a probe shall record what a runner allows
  (section 7.6). Each later slice is built on what the probe found, not on what was read.
- **R-29** The nightly live job shall be switched on only after the owner's yes.
- **R-30** When a nightly job is red, one tracking issue shall say so; when it is green again the
  issue is closed.

### The verifier and the owner's steps (slice 3)

- **R-31** Every new spec shall tag each `AC-n` with the check that proves it or with a reason it
  needs a person or his Mac, before it is approved.
- **R-32** A command shall print a spec's ledger from the last run of its checks.
- **R-33** A hands-on step shall be given to the owner only when its machine half passed on the
  build he will use.
- **R-34** The words of a hands-on step (what to do, what to expect) shall come from the test
  that is its machine half: the steps the test names and the texts it asserts. The list is
  generated, with a count and an estimate of minutes.

## 6. What still needs a person, and what needs only his Mac

A closed list. A criterion with none of these codes is a machine's job.

| Code | Reason | Example |
| --- | --- | --- |
| P1 | Real audio hardware | a Bluetooth headset switching to its microphone |
| P2 | First permission prompts and keychain dialogs on a clean account | the walkthrough from first launch to a pasted dictation |
| P3 | Taste | does a pose, a motion or a wording feel right. Judged in one batch from the rig's images where a still image is enough |
| P4 | His own accounts, and anything that really leaves the app | Google, GitHub or Linear sign-in; a draft saved in his Gmail |
| P5 | A paid run on his keys or his own samples | the quality harness on his samples. A machine runs it; he starts it, knowing the count and the cost |
| P6 | The week of daily use | a gate's week without the other dictation app |
| P7 | An app that needs an account or a licence on the runner | paste into Slack or Mail |
| M | His Mac, not him: an unattended run in the coordinator's slot | idle memory against a budget in megabytes; a before-and-after on real hardware |

**M** is not hands-on, but it is honest to list it: a shared runner is too noisy and too unlike
his Mac to hold a budget of 100 MB or a difference of 1 MB. Such a run is a script on a test copy
that opens no window (`scripts/measure-idle.sh`), in a slot the coordinator already manages. The
probe measures how much two identical runs differ on a runner; if that is under 1 MB, the
before-and-after checks move from M to layer 6. The probe measured 0.36 and 0.67 MB between idle
runs of a debug build's main process only (`docs/results/2026-12-09-rig-probe.md`); that is not yet the
measure this rule asks for, so the checks stay M until slice 8 measures the release rig build
with WebKit's helpers.

### Past acceptance criteria that needed a person

The specs below are not edited (an implemented spec is not changed). This table is where their
live criteria are re-sorted. "With the rig" names the layer that takes the check once that layer
exists and, for layers 5 and 6, once the probe allows it. Until then the check stays as it is.

| Spec | Criterion | What was checked by hand | With the rig | What stays |
| --- | --- | --- | --- | --- |
| 25 | AC-2 | key-down to first sample, 50 presses | 7 (his own use, nightly) | P1 for a real headset |
| 25 | AC-10 | release to paste, 50 dictations | 7 | nothing |
| 25 | AC-12 | paste and clipboard in each app | 6 for apps on the runner (TextEdit, Notes, Safari, Chrome) | P7: Slack, Mail |
| 25 | AC-14 | password field records nothing | 6 (secure field in the fixture app) | nothing |
| 25 | AC-17 | the pill never takes focus | 6 | nothing |
| 25 | AC-19 | idle memory and CPU, 10 minutes after 20 dictations | 6 and 7 as a watch | M |
| 25 | AC-21 | fresh account through the walkthrough | pages in 4 | P2 |
| 93 | AC-7 | his 50 samples with the learned dictionary | | P5 |
| 93 | AC-16 | idle with learning on | 6 as a watch | M |
| 93 | AC-17 | the watcher sees edits, per app | 6 for apps on the runner | P7 for the rest |
| 96 | AC-15 | release to text with the recommended pair | | P5 |
| 97 | AC-4a, AC-14 | Google sign-in and sync on his account | | P4 |
| 97 | AC-12 | a draft appears only after Enter | 5 with a local fake server | P4 once, on real Gmail |
| 98 | AC-1, AC-15 | one Home window; dictation while Home is open | 5, 6 | nothing |
| 98 | AC-2 | footprint after closing Home, in megabytes | 6 as a watch | M |
| 98 | AC-3 | Dock icon; the pill never takes focus | 6 | nothing |
| 98 | AC-8 | search under 50 ms on 10k items | 1 as a timed test with a wide limit | nothing |
| 92 | AC-9 | presence to morning card | 1 as a timed test | nothing |
| 92 | AC-18 | task list speed; idle growth under 5 MB | 1 for speed | M for idle |
| 151 | AC-9 | 30 edits judged right | | P5 and P3 |
| 151 | AC-12 | ⌘Z restores in each app | 6 for apps on the runner | P7 for the rest |
| 151 | AC-17 | release to replaced | 7 | nothing |
| 166 | AC-15 | Gmail approval persists | | P4 |
| 182 | AC-10 | trace cost in memory, within 2 MB | | M |
| 182 | AC-11 | trace cost in time | 1 (the timed test that exists) | nothing |
| 200 | AC-11 | Diagnostics opens fast; idle unchanged | 5 with a wide limit | M for idle |
| 200 | AC-12 | he files a real issue with a bundle | | P4 |
| 232 | AC-11 | calendar query speed | 1 | nothing |
| 232 | AC-12 | calendar opens fast; memory limits | 5 for speed | M for memory |
| 232 | AC-20 | spoken event on his account | 5 with a fake server | P4 once |
| 235 | AC-10 | page size; footprint within 1 MB | 1 for the size of the built pages | M for footprint |
| 257 | AC-5 | Home with Settings within 130 MB | 6 as a watch | M |
| 267 | AC-9 | save samples and score them | 5 with invented samples | P5 for scoring with live providers |
| 27 | AC-14 | 40 command samples judged | 3 for routes | P5 and P3 for fields |
| 27 | AC-15 | release to card | 7 | nothing |
| 27 | AC-16 | idle unchanged; key-down | 7 for key-down | M for idle |
| 27 | live halves of AC-3, 7, 8, 10, 11 | as in its `live-check.md` | 5 and 6 | P4 where a real tracker is written to |
| 271 | AC-13 | 30 spoken questions, first word; idle | 7 for the first word | M for idle |
| 381 | AC-20 | invented 30-thread set judged | | P5 |
| 381 | AC-21 | card and summary speed | not yet: the report has no mail measure | his own use, read from the traces by hand, until it has |
| 381 | AC-22 | reply and draft on his account | 5 with a fake server | P4 once |
| 391 | AC-3 | the other app stays in front through hover, drag, sheet | 6 with scripted input | nothing |
| 391 | AC-16, AC-23 | clicks to first frame, drag lag, idle footprint | 6 for focus and first frame | M for footprint; P3: whether a drag feels smooth |
| 507 | AC-51a | idle with deep runs on, within 1 MB | | M |
| 507 | AC-51 to AC-53 | runs on his Claude Code login | | P4 |
| 560 | AC-24, AC-33 | command bench and speed before and after | | P5 |
| 567 | AC-20, AC-21 | stage-2 bench and first week | | P5 |
| 577 | AC-18 | the Draft beside Hyper, dictated into, parked | 5 for the flow, 6 beside Hyper | P3 from the rig's images |
| 577 | AC-19 | idle with the 0.3 switch, within 1 MB | | M |

Of 49 rows: 12 leave the owner and his Mac entirely once layers 5 to 7 exist. 13 need only his
Mac, in an unattended run (M). 13 keep one part with him: an account, an app, a real headset, a
clean account, or a judgement he can make from the rig's images. 10 stay his whole: paid runs on
his samples and checks on his own accounts. One waits for a measure the report does not have yet.

## 7. Design in short

`design.md` has the detail. This section holds what a reader needs to judge the spec.

### 7.1 The seam the replay microphone and the fix for #645 share

Today (`crates/hyperme-platform/src/microphone.rs`):

- The engine knows only `hyperme_core::traits::Microphone` (`start`, `stop`). Audio reaches it as
  `Event::Audio` frames on a channel. The trace's `mic_start` span runs from the dictation's start
  to the first frame the engine handles (`DictationTrace::first_audio`).
- `CpalMicrophone` implements that trait. In one type it holds the policy (which device, reuse or
  rebuild, the stream prepared at launch, the rescue when a device goes away) and the calls to
  `cpal`. Its only test seam is the private trait `Playable`, which covers `play_or_rebuild`.
- `Pipeline::push(&[f32])` turns device samples into 20 ms frames. It does not know about devices.

A fake at the `Microphone` trait cannot prove #645. The audio is lost below it, and the engine
cannot bring it back; a fake there would pass only if it did not lose the audio in the first place.

**The seam:** a trait below the policy and above `cpal`, here called `InputBackend`. Through it the
policy lists the inputs, asks for the default, reads an input's format, opens a stream with a
callback for samples and one for errors, starts and pauses a stream, reads the kind of an input,
reads the clock, starts a short-lived job and waits. `Playable` is folded into it. `CpalMicrophone`
becomes the policy over any backend; the app keeps using it with the `cpal` backend under the same
name. A second backend, `ReplayBackend`, is compiled only for tests and for the feature `replay`.

Threads and waits go through the seam because the policy starts two short-lived threads today
(`prepare` at launch, `rescue` when a device goes away) and sleeps between rescue tries. On a
test's clock those must run in a fixed order, or a test of a device going away depends on how the
machine schedules threads. `Muting` in `hyperme_core::microphones` already takes its timer this
way, for the same reason.

**The kind of input is part of the seam from slice 1.** Both realistic fixes for #645 (keeping a
Bluetooth input ready for a short while after a dictation, or starting on the built-in microphone
and handing over) must know at the moment of a start whether the chosen input is Bluetooth. So the
seam answers `kind(device)` from a cache and never asks the system on the caller's thread; the
policy has the cache filled off key-down (when the stream is prepared at launch, and after a stop
for an input whose kind is not yet known). An input first seen at key-down has no kind yet, and the
policy treats it as it does today. In slice 1 nothing decides by kind; the replay backend models it
so the fix can.

**What changes for it:** `microphone.rs` is split into the policy, the `cpal` backend and the
replay backend. No behaviour changes: what is new on a real device is one read of the kind per
input, off key-down. No change to the `Microphone` trait, to the engine, or to
`app/src-tauri/src`.

**Who writes it:** this is the live dictation path, and #645 changes the same file. One thread
is the only writer of the audio code: the 0.2 coordinator's thread, which fixes #645. It writes
slice 0 (the headset measurement), then slice 1 as its first pull request on that code, with two
independent reviews, then the fix, then slice 2b. The owner gave his word on 8 December 2026
(relayed by the General Coordinator): #645 is fixed first and ships in 0.3.0; there is no
separate 0.2.1. Slices 0 and 1 can start as soon as this spec is approved.

### 7.2 The clips, and what is asserted

Clips are generated by code when a test runs. No audio file is in the repository, nothing is
recorded, and nothing in them is speech, so nothing in them can be personal.

A clip is a list of "words" on the air's timeline. Each word is a tone of its own pitch, 300 ms
long with soft edges, so a test can tell which words are in a stretch of audio and for how long.
Under the words runs a quiet room, so that quiet air is never the same as a buffer of zeros;
since #702 it never sounds the same twice, so a test can also tell air that arrives twice or out
of order (`design.md` 3.3).

| Clip | Air, from key-down | Used for |
| --- | --- | --- |
| `name-first` | 80 ms quiet; word 1 (stands for "Hyper") 80 to 380 ms; words 2 to 4 after it; key-up at 1600 ms | the #645 case |
| `name-at-once` | word 1 from 0 to 300 ms: the user speaks as the key goes down | the hardest case |
| `gap` | steady words; the device is silent from 600 to 900 ms | a drop-out |
| `switch` | steady words; the first device goes away at 700 ms and a second, `built-in`, becomes the default 120 ms later | hand-over, with one failed rescue try on the way |

Device models, with numbers from our own measurements:

| Model | Cost | Source |
| --- | --- | --- |
| `built-in` | opening a stream takes 95 ms; listing devices 5 ms; `play` blocks 45 ms and the first sample comes as it returns | `microphone.rs` (90 to 100 ms, #441; 2 to 8 ms), `docs/results/2026-12-04-keydown-breakdown.md` (42 to 66 ms) |
| `bluetooth`, three shapes | as `built-in` to open; then the start is late by 200, 300 or 450 ms, as one of: `play` blocks that long; `play` returns and no buffer comes; `play` returns and buffers of zeros come | #645: 194 to 439 ms from key-down to recording |

Which of the three shapes a real headset has is not known, and the fix depends on it: audio a
headset never captured cannot be brought back by keeping earlier audio, so "blocks", "silent" and
"zeros" each rule different fixes in or out. #645's own second criterion asks only for key-down
times before and after, not for the shape. This spec therefore asks for it first, as slice 0,
before the fix is designed (AC-8): one run with the owner's headset connected (P1). It also
measures how long the headset stays ready after a stop, by leaving 3, 30 and 90 seconds between one
stop and the next start, because a fix that keeps the input ready needs that number.

The marks that exist cannot tell the shapes apart by themselves: the app's own timed key presses
last 100 ms, shorter than a late start, and `first sample` is stamped on the first buffer whatever
it holds, so buffers of zeros look like a healthy start. The run therefore holds each start for at
least 1.5 s and adds the time of the first frame that is not all zeros, read from the frames
outside the audio thread (`design.md` 3.6). Quiet must not pass for zeros: the capture code rounds
very quiet samples down to zero, and a microphone the system has not allowed delivers nothing but
zeros. So a steady sound plays in the room during the run, a start with no sound in it is reported
as "no sound" and never as a shape, and a run with too many of those is void. Until the results
file exists, every test of a late start runs all three shapes. A model is only as true as the
measurement behind it, which is why a real headset stays P1 even after the fix.

Assertions:

- **Slice 1 pins today's fault.** With each `bluetooth` shape at 300 ms and `name-first`, word 1
  reaches the engine for less than half its length. This test passes today. It proves the rig
  sees the fault, and it is the hand-over to #645. The ledger shows it as "pins known fault
  #645", not as a plain pass.
- **The fix for #645 changes that test, under the same name,** to what #645's first criterion
  asks: for each shape and for delays of 200, 300 and 450 ms, word 1 of `name-first` reaches
  speech recognition for at least 90% of its length, word 1 of `name-at-once` for at least 80%,
  every word arrives once and in order, and no stretch of air arrives twice. The judge is the
  words heard, not a timing. The test does not care how the fix works, only that the words are
  there. The two percentages are proposals; #645 sets them when the owner has chosen the fix.
- **The app adds nothing of its own to a start.** With `built-in` and a stream prepared at
  launch, `start` opens no stream and reads no device list, the lost lead is at most 55 ms (the
  device's 45 ms plus one 10 ms buffer), and the first frame is sent at most 20 ms after the
  first sample. Without a prepared stream the same start pays for the build: the lost lead is
  the device's 95 ms to open plus 45 ms to start. A launch-time build and a key-down open one
  stream between them, whichever comes first. That a key-down arriving in the middle of the
  build waits for it is held by the policy's lock and by the slice's two reviews: the test
  clock runs one thing at a time and cannot show it, and no test claims to.

  This is a check of logic on a made-up clock, with our measured costs charged to the calls that
  have them. It fails when a change puts a build, a device list or a wait back on key-down. It
  does not hold the 50 ms budget itself: that is watched by layer 7 on real days. On the owner's
  Mac the built-in microphone alone takes about 58 ms at the median, a miss spec 391 already
  accepted (D-10).

### 7.3 The same replay through the quality harness

`crates/hyperme-quality/src/replay.rs` already replays a sample through the app's engine by
sending frames itself. Slice 1b gives it `--input-delay-ms`: frames go through a replay device
that starts late. Without the option it sends frames as today, unchanged. That gives the one
thing layer 2 cannot: on the owner's own samples, with live speech recognition, is "Hyper" still
caught when the input starts 300 ms late, before and after the fix. It is a paid run on his key
(P5), a few cents, started on his yes.

### 7.4 The budget report

A new subcommand, `hyperme-quality budgets`, reads a trace store and prints a table for the last
day and the last 7 days. It uses the same query code as the Diagnostics view, through a new
reader that opens the file read-only and can do nothing else (R-18). Today's `TraceStore::open`
would not do: it sets up the schema, starts a writer and runs retention, which deletes old rows.

| Measure | From | Budget | Starting threshold for red |
| --- | --- | --- | --- |
| Key-down to recording | `mic_start` span of dictations: dictation start to the first frame handled, so first sample plus up to one 20 ms frame. Dictations released before any audio came are counted with their full length | under 50 ms to the first sample (`CLAUDE.md`; spec 25 AC-2: 90th under 80 ms) | more than 5% of dictations over 150 ms, or median over 100 ms |
| Key release to cleaned text | end of `capture` to start of `insert` | under 800 ms | median over 800 ms, or 90th percentile over 1200 ms (spec 25 AC-10) |
| Release to command card | as `scripts/measure-commands.sh` | spec 27 AC-15 | median over 1.0 s or 90th over 1.5 s |
| Release to an answer's first word | as `scripts/measure-questions.sh` | spec 271 AC-13 | median over 1.5 s |
| Release to replaced, voice edits | end of `capture` to end of `insert`, dictations that carry an edit | spec 151 AC-17 | median over 1.0 s or 90th over 1.5 s |
| Idle memory, all processes | `footprint` of the running app and its helpers | under 100 MB | over 100 MB |
| Idle CPU | CPU time over 60 s with no dictation | near 0% | over 0.5% (spec 25 AC-19) |

Rules:

- A measure needs at least 20 dictations in the window (10 for commands, questions and edits);
  below that it shows "too few" and is not red.
- A measure that finds no rows at all while the window holds dictation traces is "not measured"
  and red: a renamed span must not look like a quiet day.
- **The key-down thresholds above are starting values, not agreed ones.** #645 gives only counts
  over 150 ms for four days: 3.7% on 29 November, then 6.7%, 30% and 60% on 5 to 7 December. A
  line at 5% separates them, but four days cannot show how often a normal day crosses it, and the
  median line cannot be checked against them at all. So slice 2 starts with a table of the
  owner's last 30 days from this same command (numbers only, to `docs/results/`, on his yes,
  Q-2). The thresholds are then set from that table in the same pull request, which lists the
  days that turn red and why. The built-in microphone's known miss (about 58 ms to the first
  sample, so about 70 ms in this measure) must sit under the median line on a normal day.

Where the numbers land: on the owner's Mac a nightly job (launchd, as `scripts/clean-builds.sh`
runs) writes `~/Library/Logs/HyperMe/budgets/<date>.md` and `latest.json`. The coordinator reads
`latest.json` at the start of its day; a red result, or one older than 36 hours, is its first
item. When red it opens or updates one issue with the numbers (Q-3), and at the end of each
version it adds the version's table to `docs/results/` by pull request, in the form the owner
allowed in Q-2 (speeds and shares per day, never how many dictations). Inside the nightly live
job the same command reads that job's own store for key-down only, and there "too few" counts as
failed. Text, app names and device names never appear: the report reads span names, times,
outcomes and counts only.

### 7.5 Windows end to end, and the look

- **Pages, approved images:** the tool that is already here, Playwright's `toHaveScreenshot`
  (Apache-2.0), on WebKit. New: a job on a pinned Mac runner (`macos-26`) runs the comparison.
  It first compares the 112 images as they are, made on the owner's Mac. The bubble's references
  were also made on a Mac and compare on the runner today, so the pages may too. Only if they do
  not are they made again on the runner. From then on new images come from an "approve images"
  job, started by hand on a branch, which keeps the new images and a side-by-side sheet as
  artifacts; the thread commits them to its pull request.
- **The bubble:** the harness that is already here (`OffscreenRender.swift`, `CARenderer`). New:
  renders for the label and for hover and hands-free as the bubble shows them; the renders kept
  as one sheet; a step that fails the job when a reference file was compared by no render or
  when the list of renders differs from the list kept beside the references (a plain count would
  not do: some of Hyper's cases compare against another case's file); and a comparison job that
  fails if it is run in recording mode.
  `swift-snapshot-testing` (MIT) was looked at and not taken: it draws a view through
  `cacheDisplay`, which would flatten Hyper's perspective as `CALayer.render` does, and its own
  tests skip their view images on GitHub's runners.
- **The bubble as a window** (shadow, place, the pill panel beside it) cannot be drawn off
  screen. It is captured on the runner in layer 6 with `scripts/check-corners.swift`, which
  already captures HyperMe's windows one by one.
- **End to end:** WebdriverIO's Tauri service with its embedded driver
  (`@wdio/tauri-service`, `@wdio/tauri-plugin`, `tauri-plugin-wdio-webdriver`, all MIT;
  `tauri-plugin-wdio`, MIT or Apache-2.0), the route Tauri's documentation gives for macOS. The
  plugins are compiled only into a rig build. It reaches the web pages of the real app and can
  switch between windows by label. It does not reach the native bubble, and its click is one
  bare click event, so hover and drag stay with layers 4 and 6. Whether it builds on our
  toolchain, passes the licence check with everything it brings in, and reaches the pill panel
  is for the probe.

### 7.6 The nightly live job

Built in two steps, because several things are unknown and can only be settled by trying.

**The probe (slice 5)** is one job, run by hand, that writes to `docs/results/`: whether a binary
started from the job's shell may use the microphone, post key and mouse events, read another
app's focus through Accessibility, listen for the hotkey, and capture windows; whether a virtual
input device installs without a restart; whether the end-to-end driver builds, passes the licence
check and reaches the pill panel; how long a rig build takes; and how much the footprint of two
identical runs differs. GitHub's runner image grants Accessibility, event posting and screen
capture to its own shell, and one open dictation app runs live microphone and Accessibility tests
this way; whether our app inherits the grants is not documented anywhere. For each "no" the
fallback is written down in advance (`design.md` section 8).

**The job (slice 8)** then does, as far as the probe allows:

1. Builds a rig build and signs it as a test binary.
2. Installs a virtual input device and makes it the default input. The device is BlackHole,
   whose source is GPL-3.0 and whose installer is the maker's own: it is a tool on the runner,
   installed by Homebrew, never linked, bundled or copied. `switchaudio-osx` (MIT) sets the
   default.
3. Plays a generated tone into it. No speech and no system voice: Apple's licence does not allow
   publishing its voices' output, and the job needs sound, not words. Speech recognition and
   cleanup are scripted stand-ins inside the rig build.
4. Starts a small fixture app from the repository: a window with a text field and a secure field,
   which writes down every time it gains or loses focus and what was pasted into it.
5. Runs at least 20 scripted dictations and a set of scripted gestures and checks: the fixture
   app stays in front and keeps its selection through the bubble, the pill, a card and the quick
   sheet; the text lands in the fixture's field and the clipboard is put back; the secure field
   records nothing; window captures of the bubble, the pill and a card match their approved
   images; idle memory and CPU are inside a wide limit; key-down in the job's own traces is
   inside its threshold.
6. Fails if any check in its list did not run (R-8). Keeps captures, logs and the report as
   artifacts.

This is what `scripts/gate-391.sh` does with the owner's hand, done by a machine: the same log of
focus after each bubble event, the same way of finding the app's helper processes, the same
footprint and CPU method. Those parts move into a file both scripts use. `gate-391.sh` itself
keeps asking a person; it gets no scripted mode, so nothing that posts input can be started on
the owner's Mac by a flag.

### 7.7 The verifier and the owner's steps

- **Tags.** In a spec, each criterion ends with its tags: `[check: <names>]`, tests by name;
  `[job: <step>]`, a named step of a CI job; `[record: <file>]`, a results file that must
  exist, for evidence taken once; `[needs a person: P<n>]`; `[needs his Mac: M]`. A tag is a
  name the ledger can look up, never a phrase (`design.md` 10.1 and 10.2 say how names are
  formed). Tests keep citing their `AC-n`, as now.
- **The ledger.** `scripts/rig-ledger.sh <spec folder>` reads the tags and the test reports for
  the current commit and prints one line per criterion: passed, failed, not run, pins a known
  fault, needs a person, or needs his Mac, with the test's full name and the run. A name must
  match exactly one test across all reports; a name that matches none is "not run", and one that
  matches two is "failed". A check passed when it passed on every runner where it ran.
- **Steps come from the test.** A page or end-to-end test that is the machine half of a hands-on
  step names its actions as steps (Playwright's `test.step`, and the same in the end-to-end
  suite) and records each text it asserts. The reports carry both. A spec's `live-check.md`
  lists, per hands-on step, only the criterion, the reason code and the name of that test, plus
  at most one line saying how the real thing differs from the run ("on your own Gmail account").
  The command prints the owner's list from the test's own step names and asserted texts, only
  for tests that passed on the commit of the build he will use (`HyperMeGitCommit` in the
  installed app). Anything else is printed for the coordinator as "not ready", with the reason.
  A step that needs hardware or a prompt and has no page test (P1, P2) takes its words the same
  way from the script that is its machine half.
- **The verifier gate** (`.claude/agents/verifier.md`, written under #670) runs the ledger,
  answers per criterion with the ledger's line, and hands the owner only the generated list,
  with its count and minutes. It does not write steps in prose.

## 8. Acceptance criteria

Each names its check. The names are the tests the slices will write. Numbers are kept from
the reviewed draft, so AC-8 stands first, out of order.

**Slice 0, measuring a real headset (first, and before the fix for #645 is designed)**

- **AC-8** Before the fix for #645 is designed, a results file holds, for a real Bluetooth headset
  as the input, at least 20 starts with 3 s from one stop to the next start, 10 with 30 s and 5
  with 90 s, each held for at least 1.5 s while a steady sound plays in the room: the times of `mic
  play`, `mic started`, `first sample` and the first frame that is not all zeros, all from the
  start. A start with no such frame is listed as "no sound", not as a shape; the run is void if any
  of the 20 starts on the built-in microphone, or more than one start in ten on the headset, has no
  sound. The file says which start shape the headset shows and after how long a pause the late
  start comes back. Nothing is sent to a provider and no audio is kept. The `bluetooth` model cites
  the file. `[check: micstart::the_first_sound_is_found]` `[needs a person: P1, about 15 minutes
  with his headset connected and a sound playing in the room, and one microphone prompt if macOS
  asks]`

**Slice 1, the replay microphone**

- **AC-1** With each `bluetooth` shape at 300 ms and `name-first`, word 1 reaches the engine for
  less than half its length; with `name-at-once`, for none of it. The ledger marks this test as
  pinning #645. `[check: replay::late_start_first_words, pins #645]`
- **AC-2** With `built-in` and a prepared stream: `start` opens no stream, reads no device list and
  asks the system for no kind; the lost lead is at most 55 ms; the first frame is sent at most 20
  ms after the first sample. The kind of a prepared input is known at `start` from the cache; an
  input first seen at key-down has none until the next start. `[check:
  replay::a_prepared_start_adds_one_buffer_at_most, replay::the_kind_is_read_off_key_down]`
- **AC-3** With `built-in` and no prepared stream, `start` opens exactly one stream and the lost
  lead is 140 ms within one buffer. `start` asks the system for no kind, prepared or not. A
  launch-time build and a `start` open one stream between them, in either order. (A `start` in the
  middle of the build is held by the lock and the reviews, not by a test.) `[check:
  replay::an_unprepared_start_pays_for_the_build, replay::prepare_and_start_open_one_stream,
  replay::the_kind_is_read_off_key_down]`
- **AC-4** With `gap`, the engine gets the words before and after the gap, each once. With
  `switch`, capture goes on from the second device after at least one failed try, and no word
  that starts more than 300 ms after the first device went away is cut.
  `[check: replay::a_gap_keeps_both_sides, replay::a_lost_device_hands_over]`
- **AC-5** The replay suite runs in under 10 s on a made-up clock, with no sleep, no thread of its
  own, no device and no network, on Linux and macOS, and two runs deliver the same samples in the
  same order. `[check: replay::runs_are_identical]` `[job: Replay suite under 10 s (spec 671, AC-5)]`
- **AC-6** The release build's feature tree (`cargo tree -p hyperme-app -e features` with the
  release features) names neither `replay` nor `rig`, the release scripts do not pass them, and the
  release binary holds no symbol from the replay or rig modules. The symbol check first finds a
  symbol it knows is there, so a stripped binary cannot pass it. `[check:
  release_build::no_rig_in_a_release]` `[job: Release guard, the binary (spec 671, AC-6)]`
- **AC-7** On the owner's Mac with the built-in microphone, key-down marks from the commit before
  slice 1 and from slice 1, taken in turns in one sitting (`HYPERME_PERF_TAPS=20`, three rounds
  each), have medians of `first sample` less `press` within 5 ms of each other; the load average is
  recorded. `[needs his Mac: M]`
- **AC-9** Every test of `microphone.rs` that passes before slice 1 passes after it, unchanged in
  what it asserts. `[check: microphone::*]`

**Slice 1b, through the quality harness**

- **AC-10** `hyperme-quality run --input-delay-ms 300` with stand-in providers sends the engine
  each sample's audio less its first 300 ms, within one frame. Without the option the frames sent
  are those sent today. `[check: replay::an_input_delay_cuts_the_lead]`

**Slice 2, the budget report**

- **AC-11** `docs/results/` holds the table of the owner's last 30 days from this command, per day:
  median, 90th percentile and share over 150 ms for key-down, the medians of the other measures,
  and whether the day had enough dictations to count (not how many). The pull request that adds it
  sets the thresholds and lists the days that are red under them. `[needs his Mac: M, after his yes
  to Q-2]`
- **AC-12** On a store built from that recorded table, each recorded day has the colour the pull
  request listed. `[check: budgets::recorded_days_keep_their_colours]`
- **AC-13** On a made-up store, each measure's median and 90th percentile equal a table computed
  by hand; a measure with too few dictations is "too few", not red.
  `[check: budgets::numbers_match_the_table, budgets::too_few_is_not_red]`
- **AC-14** On a store with 50 dictation traces whose `mic_start` spans carry another name, the
  report is red and says key-down was not measured. `[check: budgets::nothing_to_measure_is_red]`
- **AC-15** The report's output for a store whose fields hold made-up words, app names and device
  names contains none of them. `[check: budgets::numbers_only]`
- **AC-16** The command cannot write: on a store that holds traces older than every retention
  window and traces whose history item is gone, the main file's bytes and the row counts of both
  tables are unchanged after a run, both while another connection holds the store open for writing
  (and writes nothing during the run, so a checkpoint of its own cannot change the file) and when
  none does. `[check: budgets::reads_without_writing]`
- **AC-17** The nightly script, given a stand-in store, writes the report and `latest.json` in
  under 10 s, starts no process but the report and the samplers, and its check of `latest.json`
  is red for a red result and for one older than 36 hours. Run in the Mac job.
  `[check: scripts/test-budget-nightly.sh]`

**Slice 2b, the kind of input**

- **AC-18** A dictation's trace carries the kind of input it used, as the seam gave it at the
  start: one of five fixed words, or "unknown", and never a device's name. The report gives
  key-down per kind.
  `[check: trace::input_kind_is_a_fixed_word, budgets::key_down_per_kind]`

**Slice 3, the ledger and the steps**

- **AC-19** For a made-up spec and made-up reports from two runners, the ledger prints passed,
  failed, not run, pins a known fault, needs a person and needs his Mac correctly; a name that
  matches two tests is failed; a check that failed on one runner is failed; the command exits
  non-zero when any line is failed or not run. `[check: scripts/test-rig-ledger.sh]`
- **AC-20** The owner's list is built only from the step names and asserted texts in the report
  of each step's own test, starts with the build, the count of steps and the minutes, and leaves
  out, into "not ready" with a reason, every step whose test failed, did not run, or ran on
  another commit. `[check: scripts/test-rig-ledger.sh]`
- **AC-21** A `spec.md` added to the repository after slice 3 merges fails the check when a
  criterion has no tag. Specs added before are not checked. `[check: scripts/test-rig-ledger.sh]`
  `[job: spec tags]`

**Slice 4, the look on the runner**

- **AC-22** A job on `macos-26` compares every approved page image and fails on a difference above
  the threshold: Playwright's `ssim-cie94` comparator at 0 differing pixels, against images made
  on that runner. Amended 11 December 2026 (item T-5): the threshold set before, pixelmatch at
  0.2% of pixels, passed a 2-point change of a card's corner radius on every image, because
  pixelmatch does not count anti-aliased pixels and a rounded corner is nearly all of them
  (`docs/results/2026-12-11-look-on-runner.md`). `[job: pages-look]`
- **AC-23** The "approve images" job, run on a branch, produces new page and bubble images and a
  side-by-side sheet as artifacts and commits nothing. Every run of the look jobs uploads its
  sheet. `[record: docs/results/<date>-look-on-runner.md, which links one run of each job]`
- **AC-24** The bubble's renders cover: rest, listening, working, done, error, the sheet open to
  two sides, the waiting mark, the label shown, hover, and hands-free. Each render prints its name
  and the reference it was compared with. The job fails when a reference file was compared by no
  render, when the list of renders differs from the list kept beside the references, and when the
  comparison is run with recording on. `[check: BubbleRenderTests::*, HyperRenderTests::*]` `[job:
  bubble references]`

**Slice 5, the probe**

- **AC-25** `docs/results/` holds the probe's answers, yes, no or partly with the evidence, for
  each question of `design.md` section 8, from a run on `macos-26`. `[record:
  docs/results/<date>-rig-probe.md]`

**Slices 6 to 8, the rig build, end to end, the live job**

AC-27 belongs to each of the three: every slice that adds an entry point adds its case to
`scripts/test-rig-guards.sh`.

- **AC-26** A rig build started with a scenario writes only under the scenario's folders: after
  a run, `HyperMe` and `HyperMe Dev` under Application Support and `HyperMe` under Logs are
  unchanged, and the secret store in use counted no read of the keychain. A scenario whose
  folder is, or is inside, one of those is refused. `[check: rig::a_scenario_is_sealed,
  rig::a_real_folder_is_refused, rig::the_sealed_run_compares_every_real_place,
  scripts/rig-sealed.sh]`
- **AC-27** `scripts/rig-e2e.sh`, `scripts/rig-live.sh`, the helper that posts gestures, and a rig
  build given a scenario each stop with a message and start nothing unless `GITHUB_ACTIONS` is
  `true` and `RUNNER_ENVIRONMENT` is `github-hosted`. `[check: scripts/test-rig-guards.sh,
  rig::a_scenario_needs_a_hosted_runner]`
- **AC-28** The end-to-end suite opens Home, changes a setting and finds it in the scenario's
  config file, runs a scripted dictation and finds it in History, and opens and closes Home twice
  with one window each time. `[check: e2e::home_opens_once, e2e::a_setting_reaches_the_config,
  e2e::a_dictation_reaches_history]`
- **AC-29** The live job's list of checks is in the repository; a run in which any did not run, or
  with fewer than 20 scripted dictations traced, is red. `[job: live checks counted]`
- **AC-30** In the live job the fixture app is in front and holds its selection after each of:
  the bubble shown, a click on it, the quick sheet opened and closed, a dictation, a card shown
  and dismissed. The dictated text is in the fixture's field, the clipboard holds what it held
  before, and a dictation into the secure field records nothing.
  `[check: live::focus_stays, live::paste_lands, live::secure_field_is_silent]`
- **AC-31** Window captures of the bubble, the pill and one card match approved images made on
  the runner. `[check: live::native_look]`
- **AC-32** A red nightly run opens one tracking issue or adds to the open one, with check names
  and numbers only; the next green run closes it. `[record: docs/results/<date>-rig-live.md, which
  links one red run and one green run]`
- **AC-33** The live workflow has no schedule while section 12 of this spec records no yes from the
  owner to Q-1. `[check: scripts/test-rig-guards.sh]`
- **AC-8b-1** The live job ends with a soak: 30 scripted dictations over 30 minutes in one rig
  build. Memory growth over 5 MB between the 5th dictation and the 30th, or any crash file of the
  run, is red; a soak with fewer than 30 dictations traced, or a memory reading it could not take,
  is "not measured" and never green. Added by the test-system plan (T-7, from layer 2 of
  `docs/research/2026-12-10-how-we-test.md`), 10 December 2026, before its code. `[check:
  live::soak]`

**The rules, in every slice**

- **AC-34** No test added by this spec reads a key, and none opens a network connection beyond
  localhost. The first is held by the job; the second by each slice's review, which is told to
  look for it. `[job: tests without keys]`
- **AC-35** The repository tracks no audio file (`.wav`, `.mp3`, `.m4a`, `.flac`, `.ogg`, `.aiff`,
  `.caf`); it tracks none today. `[job: no audio files]`

## 9. Costs

The repository is public. GitHub's standard hosted runners are free and unlimited for public
repositories, Mac included
([billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions),
[prices](https://docs.github.com/en/billing/reference/actions-runner-pricing), read 8 December
2026 and again on 9 December 2026 by the probe, whose runs GitHub's timing report shows with 0
billable minutes). Larger Mac runners (labels ending in `-large` or `-xlarge`) are never free;
the rig does not use one.

| Item | Runner minutes | Cost now (public) | If the repository were private (0.062 USD per minute) |
| --- | --- | --- | --- |
| Layers 1 to 3 | inside today's jobs | 0 | 0 extra |
| Layer 4 on the Mac, per pull request that touches pages or the bubble | 6 to 10 | 0 | 0.37 to 0.62 USD |
| Layer 5, per pull request that touches the app or pages | about 10 cold, 5 warm (measured by the probe: the debug build with the driver's plugins took 5.2 minutes cold and 2.0 to 2.3 warm, the whole job 9.9 cold and 5.2 to 6.4 warm) | 0 | 0.31 to 0.62 USD |
| Layer 6, per night | 25 to 35 | 0 | 1.55 to 2.17 USD; about 47 to 65 USD a month |
| Layer 7 | none | 0 | 0 |
| The probe, once | measured: 7.4 to 12.2 per run (two Mac jobs), 3 runs and one job re-run, 29 Mac minutes in all | 0 | 0.46 to 0.76 USD a run |
| Slice 0, the headset measurement, once | none | 0; about 15 minutes of the owner's headset | the same |
| Slice 1b on his samples, per run | none | a few US cents of speech recognition on his key | the same |

Runner minutes are estimates except where marked measured; each slice writes the measured
number to `docs/results/` (the probe's are in `docs/results/2026-12-09-rig-probe.md`). Queue time
is extra and not ours to bound: the probe's Mac jobs waited 2.5 to 10 minutes, and one was
cancelled by GitHub after 20 minutes in the queue under a notice of capacity limits on macOS
arm64.
Nothing is bought. Free minutes are not free time: Mac jobs queue when several run at once, so
layers 4 and 5 run beside the existing Mac job, not after it, and only on pull requests that
touch what they check. The live job still waits for the owner's yes (R-29): it is a nightly job
in his project, and the answer changes if the repository's visibility ever does.

## 10. Prior art and reuse

What is in the repository, and what happens to it.

| Already here | What it does | In the rig |
| --- | --- | --- |
| `app/ui-tests/` (Playwright, WebKit, `mock-tauri.js`, 112 approved images) | page behaviour and look with mocked commands | Layer 4 as it is. New: the comparison runs on a Mac runner |
| `OffscreenRender.swift`, `BubbleRenderTests`, `HyperRenderTests`, 108 references | Hyper and the bubble drawn off screen | Layer 4 for the bubble. Extended, not replaced |
| `app/src-tauri/tests/design_tokens.rs` | every page held to the design tokens | Layer 1, unchanged |
| `tauri::test` in `settings.rs` and `tasks/tests.rs` | commands run in-process without a window | Layer 1, the pattern for more command tests |
| `crates/hyperme-core/tests/common/mod.rs` (`Harness`, `FakeSpeech`, paused time) | the engine on a made-up clock | Layer 1. The replay microphone does not copy these fakes: its engine-level test goes through the quality harness's replay |
| `Playable` and `play_or_rebuild` in `microphone.rs` | a small seam for one function | Generalised into the backend seam of slice 1 |
| `Muting`'s injected timer in `hyperme_core::microphones` | waits a test runs by hand | The pattern for the seam's jobs and waits |
| `crates/hyperme-quality` (`replay`, `replay_raw`, the text sets in `sets/`) | samples through the app's engine; routes checked offline | Layer 3. Gains `--input-delay-ms` and the `budgets` subcommand. It already depends on `hyperme-platform`, so neither adds a build |
| The queries of `TraceStore` (`stage_percentiles`, `traces_since`), `hyperme_core::diagnostics::compute`, `timing::percentile` | medians and 90th percentiles from the trace store | The queries become functions both the store and the new read-only reader call. One set of queries, two ways to open |
| `scripts/measure-commands.sh`, `measure-questions.sh`, `measure-voice-edits.sh` | release to card, to first word, to replaced | Their queries move into the budget report; the first two scripts then call it |
| `scripts/measure-idle.sh`, `measure-pill.sh` | idle memory and CPU of a test copy | They stay as the M runs on a real Mac. Their sampling is what the nightly sample and layer 6 use |
| `scripts/gate-391.sh`, `app/src-tauri/src/gate391.rs` | focus after each bubble event, drag lag, idle, with the owner's hand | Layer 6 does the same with scripted input. The focus log, the helper-process search and the parsing move into a shared file; the gate itself stays a person's |
| `HYPERME_PERF_TAPS`, `perf_taps` in `runtime.rs` | the app sends itself key presses | Generalised into the scenario's scripted keys in a rig build |
| `scripts/check-corners.swift` | captures each HyperMe window and checks its corners | Layer 6's window captures |
| Test copies under `HyperMe Dev`, `install::is_test_copy`, `sign_test_binary` | a copy that keeps its own data and opens nothing | A rig build is a test copy that goes one step further: folders per run and no keychain |
| `MemorySecretStore` in `hyperme_core::secrets` | a secret store with nothing behind it | The scenario's secret store |
| `HYPER_RECORD`, `npm run update`, `HYPERME_BLESS` | three ways to rewrite approved files | Kept. The "approve images" job calls the first two on the runner |
| Live-check files in specs 27, 151, 235 and 271, and `live-check-ac20.md` in 232 | hands-on steps written by hand | Replaced, for new specs, by steps generated from tests (section 7.7) |
| `scripts/clean-builds.sh` and its launchd job | a daily job on the owner's Mac | The nightly budget report is installed the same way |

Libraries and tools looked at, each read at its source on 8 December 2026:

| Tool | Licence | Verdict | Source |
| --- | --- | --- | --- |
| Playwright 1.59 (in use) | Apache-2.0 | kept for pages | [snapshots](https://playwright.dev/docs/test-snapshots) |
| `@wdio/tauri-service`, `@wdio/tauri-plugin`, `tauri-plugin-wdio-webdriver` 1.5 | MIT | taken for layer 5, in rig builds only, after the probe | [Tauri](https://v2.tauri.app/develop/tests/webdriver/), [WebdriverIO](https://webdriver.io/docs/desktop-testing/tauri/), [the plugin's limits](https://github.com/webdriverio/desktop-mobile/blob/main/packages/tauri-plugin-webdriver/README.md) |
| `tauri-plugin-wdio` 1.5 | MIT or Apache-2.0 | the same | as above |
| Tauri's `tauri-driver` | MIT or Apache-2.0 | no macOS support; not usable | [repository](https://github.com/tauri-apps/tauri/tree/dev/crates/tauri-driver) |
| CrabNebula's driver | paid key | not taken | Tauri's page above |
| `swift-snapshot-testing` 1.19 | MIT | not taken (section 7.5) | [repository](https://github.com/pointfreeco/swift-snapshot-testing): `Snapshotting/NSView.swift` draws with `cacheDisplay`; its tests skip view images when `GITHUB_WORKFLOW` is set |
| `@wdio/visual-service` | MIT | not taken: Playwright already holds the page images, and its use with the Tauri service is not documented | [docs](https://webdriver.io/docs/visual-testing/) |
| BlackHole 0.7 | source GPL-3.0; the compiled installer is the maker's, all rights reserved | a tool on the runner only (R-2) | [repository and its LICENSE](https://github.com/ExistentialAudio/BlackHole) |
| `switchaudio-osx` | MIT | a tool on the runner | [repository](https://github.com/deweller/switchaudio-osx) |
| The pattern of live tests on a hosted Mac | MIT (the example) | followed: a virtual input, generated sound, a job that fails when a suite did not run | [the example](https://github.com/AssemblyAI/blurt/pull/411), [the runner image's grants](https://github.com/actions/runner-images/blob/main/images/macos/scripts/build/configure-tccdb-macos.sh) |
| cargo-nextest | MIT or Apache-2.0 | belongs to the build-speed work; the ledger reads whatever report CI writes | [retries](https://nexte.st/docs/features/retries/) |
| A system voice for clips | Apple's licence, section 2.F: no recording, publishing or redistribution of the voices' output | not usable | [macOS licence](https://www.apple.com/legal/sla/docs/macOSTahoe.pdf) |
| Piper for generated speech | the maintained engine is GPL-3.0-or-later; the MIT one is archived | not needed: no speech is committed or played | [licensing](https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/LICENSING.md) |
| A cassette crate for WebSocket streams | none mature found (unverified beyond the research pass) | not needed: providers are scripted behind their traits | |
| Virtual Macs on the owner's machine | Apple allows two | not taken: hosted runners do the job at no cost, and audio in a guest is only partly supported | the research note, section 2.2 |

The research note is on `master` (`docs/research/2026-12-08-how-we-build.md`); this spec does
not depend on it for any source listed here.

## 11. Non-goals

- Fixing #645. This spec gives it a seam and a test; the fix and its behaviour are its own.
- Any change to what the user sees.
- Emulating a real Bluetooth headset. It cannot be done; the model replays measured delays.
- A model that judges screenshots as a gate. It may sort findings for the design gate later.
- Running layers 5 or 6 on the owner's Mac, or virtual Macs there.
- A scripted mode for `scripts/gate-391.sh`, or anything else that could post input on his Mac.
- Changing `.github/workflows/` beyond adding the jobs named here; job layout, caching and the
  fast path for documents belong to the build-speed work.
- Rewriting past specs' criteria or their live-check files. Section 6 re-sorts them in one place.
- A mail measure in the budget report. It is added when mail's traces are next touched.
- Linux and Windows live jobs. Layers 1 to 3 already run on Linux; the rest follows the ports.
- Telemetry of any kind. The budget report never leaves the Mac by itself.

## 12. Decisions and open questions

### Decided in this spec

- **D-1** The seam is below the capture policy, not at the `Microphone` trait (section 7.1).
  Rejected: a fake microphone at the trait, because the lost audio cannot be shown there.
- **D-2** Clips are tones generated by code. Rejected: clips from a system voice (Apple's licence
  forbids publishing them), clips from an open speech engine (its engine is GPL, and words are
  not needed), clips recorded by the owner (a voice is personal).
- **D-3** Slice 1 pins today's fault with a passing test, and the fix changes it under the same
  name. Rejected: a failing or ignored test waiting for the fix, which the rules on placeholders
  forbid.
- **D-4** The budget report is a subcommand of the quality harness. Rejected: a new crate (one
  more thing to build in every worktree), and shell with `sqlite3` (the percentile code and the
  queries already exist in Rust).
- **D-5** The Mac runner is where images are compared, so from slice 4 it is also where new ones
  are made. The images that exist are kept if they compare there. Rejected: remaking all 112
  first, which would hide whether anything had already drifted.
- **D-6** The bubble keeps its own render harness. Rejected: a snapshot library (section 7.5).
- **D-7** Layers 5 and 6 run only on hosted runners. Rejected: virtual Macs or a second account
  on the owner's Mac.
- **D-8** The live job is designed after a probe. Rejected: designing it from documentation,
  which does not say what our app may do on a runner.
- **D-9** Thresholds for key-down are set from 30 of the owner's own days, not from the four in
  #645. Rejected: fixing them now, which would make their test true by construction.
- **D-10** Threads and waits go through the seam. Rejected: real threads joined by a condition,
  which leaves the order of a rescue to the scheduler and can deadlock a test.
- **D-11** The words of a hands-on step come from its test. Rejected: hand-written steps
  filtered by a search for their text among all tests, which a common label always passes.
- **D-12** `gate-391.sh` gets no scripted mode; the live job has its own script. Rejected: a
  flag on a script the owner runs on his Mac.
- **D-13** Memory budgets in megabytes stay on his Mac as unattended runs (M). Rejected: calling
  them a machine's job on a runner whose numbers are not his Mac's.

### For the owner, in plain words

Each is one decision, with its options. The first option is the one this spec recommends. With
no answer, the last line of each applies.

**Q-1. Should the nightly check in GitHub's cloud run by itself once it is built?**
It tries HyperMe on a clean Mac that GitHub provides: it dictates into a test app and checks
that focus, pasting and the look are right. It costs nothing while the project is public, uses
about 30 minutes of GitHub's machines a night, and never touches your Mac. When it finds a
problem it opens one public issue with the names of the checks and numbers from its own
scripted run, never from your use.

- **A. Yes, every night once it is built** (recommended: it is free, and it is the only check
  of focus and pasting that does not need you).
- **B. Not yet.** It is built and started by hand when needed, and you are asked again once it
  has run that way for two weeks.

With no answer: B. The job gets no schedule (AC-33).

**Q-2. May a small nightly job on your Mac read HyperMe's own timing log?**
It reads only how long things took and how many dictations there were, never what you said, and
it looks for one minute at how much memory and processor your running HyperMe uses, without
touching it. The nightly result stays on your Mac. Two things would be published in the project:
once, a table of your last 30 days, to set the alarm levels; and at the end of each version, the
same table for that version. Both tables give speeds and percentages for each day, and whether
the day had enough dictations to count, not how many you made.

- **A. Yes to both** (recommended: the alarm levels are then set from your real days, and
  anyone can check them).
- **B. Yes to the nightly job, but keep the tables on my Mac.** What is published is the alarm
  levels and how many days were over them.
- **C. No.** Nothing reads the log on your Mac. Speed is then checked only by the cloud check's
  own scripted runs, if Q-1 allows it, and by the measurements you are asked for one at a time.

With no answer: C. Under B, AC-11's file holds the levels and the number of red days only, and
AC-12 is tested on made-up days. Under C, slice 2 delivers the report without its third and
last steps, and its starting levels stay marked "not agreed".

**Q-3. When that nightly report turns red, may the coordinator open a public issue about it
without asking you each time?** Issue 645 was opened this way, after asking you.

- **A. Yes, with speeds and percentages only, never how many dictations you made** (recommended:
  the problem is written down the same morning, and it shows no more than the tables of Q-2).
- **B. Yes, with the daily counts too,** as issue 645 has them.
- **C. Ask me each time.**

With no answer: C. Q-3 matters only if Q-2 is A or B.

### The owner's answers, 8 December 2026

Given by his own clicks on the General Coordinator's questions, quoted as he chose them:

- **Q-1:** "Yes, every night (Recommended)", option A. The nightly cloud check gets its schedule
  once built.
- **Q-2:** "Yes to both (Recommended)", option A. The nightly job reads the timing log on his Mac,
  and both tables are published.
- **Q-3:** "Yes, speeds only (Recommended)", option A. A red report opens a public issue with
  speeds and percentages only, never how many dictations he made.
- **The rest of the spec:** "Approve (Recommended)". Slices 0 and 1 were approved earlier that day
  ("Yes, start (Recommended)").

## 13. Pre-mortem

It is three months later and the rig failed. Why?

1. **The replay model was wrong, the test was green, and the first words were still cut.** The
   shape is measured on a real headset (AC-8); until then all three shapes are tested (R-16);
   the judge is the words heard; a real headset stays on the owner's list (P1).
2. **The nightly report was red so often that nobody looked.** Thresholds come from his own 30
   days, with the built-in microphone's known miss under the line (R-22, AC-11); they change
   only with the days shown.
3. **The nightly job was red for reasons that were not the app's.** One tracking issue, not one
   per night (R-30); the quarantine rule (R-10).
4. **A check silently stopped running and everything stayed green.** R-8: a step in each job
   that holds what ran against a list (AC-24, AC-29), "not run" in the ledger (AC-19), "not
   measured" in the report (AC-14), a stale report counted as red (AC-17).
5. **The report damaged his store.** A reader that cannot write (R-18), tested on old rows
   (AC-16).
6. **A test could not fail.** Costs are charged on the made-up clock (AC-2, AC-3); the
   thresholds' test uses recorded days (AC-12); the fault is pinned and named as such (AC-1).
7. **Approved images drifted with every runner image update.** The runner's version is pinned
   (R-24); a difference on a pull request that touched no page is reported as "the runner
   changed", with the "approve images" job as the fix.
8. **The rig grew a second copy of things that existed.** Section 10 names what is reused; each
   slice's pull request says what it generalised.
9. **Rig code reached a release.** R-7 and AC-6.
10. **The end-to-end driver could not reach what mattered, and a week was spent finding out.**
    The probe comes first (D-8); if the driver cannot reach the pill panel, layer 5 covers Home
    and Settings only, and the pill stays with layers 4 and 6.
11. **The owner's steps were still wrong.** Their words come from a test that passed on his
    build (R-33, R-34, AC-20).
12. **The seam slowed key-down.** AC-7 measures it, and the refactor gets two reviews.
13. **The rig took the screen or the pointer after all.** R-5 and AC-27, and no scripted mode on
    the gate he runs (D-12).
14. **The budget report leaked something personal.** It reads names of spans, times, outcomes
    and counts, AC-15 checks its output, and what may be published is his to decide (Q-2, Q-3).
15. **The nightly did not run because the Mac was asleep.** launchd runs a missed job at wake,
    and a result older than 36 hours is red (R-21).

## 14. Design review

Both passes ran in a clean context on the first draft (commit e77c77f, "the test rig (draft,
before the design review)"), each reading the code the spec touches.
Their findings and what was done, in the order they gave them.

### Architect pass: REVISE, blocked on B1 to B4

| # | Finding | Answer |
| --- | --- | --- |
| B1 | The report cannot use `TraceStore`'s readers and be read-only: `open` sets up the schema, starts a writer and runs retention, which deletes rows | Accepted. R-18, section 7.4, `design.md` 4.1: a read-only reader, the queries shared as functions over a connection; AC-16 tests old rows and row counts, with and without a writer |
| B2 | The test clock cannot make a rescue deterministic with real threads, and a sleep on the test clock can deadlock | Accepted. D-10, R-11, `design.md` 2.2 and 3.2: jobs and waits go through the seam; the replay backend runs jobs in order on the test's thread; buffers are never delivered inside `play` |
| B3 | At engine level `mic_start` is too small by the time `play` blocks, because tokio's paused clock cannot move during `start` | Accepted. The timing bound is proved at policy level on the backend's clock (AC-2); the engine-level test asserts only the audio received (`design.md` 3.4) |
| B4 | AC-2 did not catch a build or a device list put back on key-down, because only `play` cost time | Accepted. The model charges opening and listing (section 7.2); AC-2 counts opens and lists; AC-3 pins the unprepared cost |
| 1 | The Bluetooth model's shape decides which fixes pass, and #645's second criterion does not ask for it | Accepted. Three shapes (R-13, R-16); AC-8 asks for the measurement |
| 2 | The seam sketch missed: the format before the callback, an opaque device handle instead of an id, three kinds of error, `Send` on the stream; `InputKind` was speculative | Accepted. `design.md` 2.2; the kind of input moved to slice 2b with its own criterion (AC-18) |
| 3 | The existing tree check cannot see features; a workspace test turns `replay` on for the app; the plugins' licences are checked with all features | Accepted. AC-6 names the feature tree and the binary; `design.md` 6 notes the harmless unification; the licence check is a probe question, and a new licence goes to the owner |
| 4 | `withGlobalTauri` is already on; every file in `capabilities/` is included automatically | Accepted. `design.md` 7: the rig's capability file lives outside that folder |
| 5 | Sealing a run needs the logs folder and a way to see keychain reads | Accepted. R-27, AC-26: folders for data and logs, `MemorySecretStore` with a counter |
| 6 | The gate build disables keys and clicks, and a scripted mode on `gate-391.sh` could move the owner's pointer | Accepted. D-12, section 7.6, `design.md` 9: the focus log is shared, the gate's two switches stay the gate's, the live job has its own script, AC-27 guards everything that posts input |
| 7 | The ledger's matching was hand-waved | Accepted. Section 7.7, `design.md` 10: exact unique names, pass on every runner, asserted texts recorded by the tests |
| 8 | "With 0 it sends what it sends today" is false through a device | Accepted. AC-10: without the option, today's source unchanged |
| 9 | Measures disagreed with Diagnostics on `no_audio`; the median line could not be checked; "three-day" against four | Accepted. Section 7.4 counts dictations released before audio; thresholds come from 30 days (D-9); the fixture wording is gone |
| 10 | Where AC-13's test runs was unsaid | Accepted. AC-17: in the Mac job |
| 11 | Requirements without criteria; AC-27 in no slice; slice 2b's criterion; `release_build.rs` | Accepted. AC-23 (sheets), AC-32 (tracking issue), AC-35 (no audio), AC-20 (count and minutes); the rules' criteria apply to every slice; section 7.1 says `app/src-tauri/src` |
| 12 | Slice 6 depended on slice 1, which waits with #645 | Accepted. Section 7.1 and `tasks.md`: slice 1 can start on approval; slice 6 no longer needs it |
| 13 | XCTest reports methods, not renders; a count against the cases passes when a case is deleted | Accepted. AC-24, tightened again by the confirmation pass |
| 14 | A pinned fault shows as "passed" | Accepted. The ledger's "pins a known fault" line; the test keeps its name through the fix |

### Critic pass: REVISE, eight blockers

| # | Finding | Answer |
| --- | --- | --- |
| 1 | The report can delete rows from the owner's store, and the read-only test would not notice | Accepted, as architect B1 |
| 2 | Key-down thresholds would be red on normal days; their test was fitted to four days; spec 25's tail rule was dropped silently | Accepted. D-9, R-22, AC-11, AC-12; section 7.4 states how the measure relates to spec 25 AC-2 and keeps the known miss under the line |
| 3 | The wired-budget test could not fail on a made-up clock, and 55 ms is above the 50 ms the brief names | Accepted, as architect B4. Section 7.2 says plainly that the 50 ms is held by layer 7, not by this test |
| 4 | The fix could pass the model and fail on real headsets | Accepted, as architect 1; zeros added as a shape; the judge is words heard |
| 5 | The report could stay green while nothing is measured | Accepted. R-20, R-21, AC-14, AC-17, AC-29; pre-mortem 4 and 15 |
| 6 | Section 6 gave the rig rows it cannot check (memory within megabytes, measures the report lacks) | Accepted. Code M and D-13; the table is re-sorted and recounted; a voice-edit measure is added; mail is listed as not yet |
| 7 | Steps were still written by hand, and the text search was weak | Accepted. D-11, R-34, section 7.7, AC-20 |
| 8 | The guard missed the scripted gate and the gesture helper, and `CI` is easy to set | Accepted. D-12, AC-27: hosted-runner variables, on every entry point |
| 9 | "Specs numbered above 671" misses a spec for an older issue | Accepted. AC-21 |
| 10 | Reading his copy's log was assumed, and the issue's public nature was not said | Accepted. Q-2 and Q-3 |
| 11 | Slice 2b had no criterion and its field leaked into slice 1 | Accepted. AC-18 |
| 12 | AC-3 was loose: the switch's timing, the second device, `name-at-once` | Accepted. Section 7.2 and AC-1, AC-4 |
| 13 | AC-6 had no number | Accepted. AC-7: runs in turns, medians within 5 ms |
| 14 | The three files disagreed in places; "byte-for-byte" cannot be met | Accepted. `tasks.md` names shared files; AC-6 checks symbols |
| 15 | The render count could pass with renders missing | Accepted, as architect 13; the states are named |
| 16 | Claims about outside tools had no source | Accepted. Section 10 links each |
| 17 | The reason for making images on the runner was contradicted by the bubble's references | Accepted. D-5 and section 7.5: compare first, remake only if needed |
| 18 | Smaller gaps: R-4 and the issue; the quarantine rule; the runner label | Accepted. R-4, R-10, `macos-26` pinned |

Not changed: nothing was rejected.

### Confirmation pass: FIX FIRST, three blockers

A third reviewer in a clean context read the revision (commit 2314541) against the code. It confirmed
the answers to B1 to B3, the description of the gate, the CI steps and the counts of images, and
that the three files agree on criteria and cross-references. It found:

| # | Finding | Answer |
| --- | --- | --- |
| 1 | A count of renders against reference files passes with cases deleted: four of Hyper's cases compare against another case's file (124 renders, 108 files) | Accepted. AC-24, section 7.5, `design.md` 5.3: every reference must be compared, and the list of renders is held against a list kept beside the references |
| 2 | AC-8's marks cannot tell the shapes apart: the timed presses last 100 ms, and `first sample` is stamped on a buffer of zeros too | Accepted. AC-8, section 7.2, `design.md` 3.6: starts held 1.5 s by a tool that drives the capture code alone, and the first buffer that is not all zeros |
| 3 | AC-27 covers scripts that slices 7 and 8 add, but only slice 6 owned it | Accepted. AC-27 is a criterion of slices 6, 7 and 8a; each adds its case to the guard test |
| 4 | The nightly of slice 2 borrowed helpers from a file slice 8 creates | Accepted. `design.md` 4.5 and `tasks.md`: slice 2 creates `scripts/sample-lib.sh` from `measure-idle.sh`'s sampling; slice 8a's `gate-lib.sh` holds only the focus log |
| 5 | R-5 said no copy of the app starts on his Mac, and the M runs start one | Accepted. R-5 names the exception and says the pill shows |
| 6 | AC-1's tag did not say it pins #645 | Accepted |
| 7 | `cargo test` prints no file name for integration tests and adds `tests::` for unit tests; shell tests had no report | Accepted. `design.md` 10.2 defines the names |
| 8 | Several of this spec's own tags were phrases, and AC-33's reason was not on the closed list | Accepted. Tags are `check`, `job` or `record`; AC-33 is a test |
| 9 | A key-down in the middle of the launch-time build cannot be shown on a clock that runs one thing at a time | Accepted. AC-3 and section 7.2 say so; the test covers both orders, the lock and the reviews hold the rest |
| 10 | AC-7 compared absolute times | Accepted: `first sample` less `press` |
| 11 | A stripped binary would pass the symbol check | Accepted. AC-6 |
| 12 | Another connection's checkpoint can change the file's bytes | Accepted. AC-16 |
| 13 | `tasks.md` disagreed with itself on which steps wait for Q-2 | Accepted |

Not verified by any pass, and left to the slices: how closely the runner's WebKit matches the
owner's Mac (slice 4), SQLite's read-only behaviour on a store whose `-shm` file is missing
(AC-16 tests it), the count of the 49 rows in section 6, and everything the probe asks.

### After the reviews: asked by the thread that will build slices 0 and 1

The 0.2 coordinator's thread, which fixes #645, read sections 7.1 and 7.2 and `design.md` 2 and
4.4 on 8 December 2026, found the seam workable, and asked for three changes.

| # | Asked | Answer |
| --- | --- | --- |
| a | The kind of input belongs in the seam from slice 1, cached per input and read off key-down: both realistic fixes decide by kind at the moment of a start | Accepted. R-11, section 7.1, AC-2, `design.md` 2.2 and 3.1. This reverses part of the answer to architect 2, which had moved the kind out of slice 1 as speculative; the builder of the fix has now said what needs it. Slice 2b keeps only the trace field and the report per kind (AC-18) |
| b | The headset measurement must come before the fix is designed: keeping earlier audio cannot bring back what the headset never captured, so the fix depends on the shape | Accepted. Slice 0 in `tasks.md`; R-16, section 7.2, AC-8, `design.md` 3.6. The tool runs on today's capture code, so it needs nothing from slice 1. It also measures how long the headset stays ready after a stop |
| c | Section 7.1 still waited for the owner's word on #645, which he gave on 8 December 2026; name the one writer of the audio code | Accepted. Section 7.1 and `tasks.md` |

A fourth clean-context read of these changes against the code answered FIX FIRST with two blockers
and eight smaller points, all accepted: a quiet room or a refused microphone permission would have
read as "zeros", so the run now has a sound in the room, a "no sound" result and a rule for a void
run (AC-8, `design.md` 3.6); learning the kind "after each stop for the default input" named the
wrong input and did not say where the lock is released (`design.md` 2.2); AC-2 alone would have let
a `learn` into an unprepared `start` (AC-3); how the tool reads the marks, what "3 s apart" means
and whose name the microphone prompt shows were unsaid (`design.md` 3.6); and Q-2 and Q-3
contradicted each other on the daily counts (section 12, AC-11: the published tables no longer hold
counts). The fixes to this last read were not read again. Not verified: whether `objc2-core-audio`
0.3.2 as enabled gives the transport type and the lookup from `cpal`'s device id; how quiet a real
headset is in a quiet room.
