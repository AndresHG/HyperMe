# The test rig: a machine runs every step before the owner does

**Status:** draft. Not approved. Approval is the owner's, asked by the coordinator.
**Issue:** [#671](https://github.com/AndresHG/hyperme/issues/671). **Size:** L: it adds a seam to the
capture code, a developer tool, CI jobs and a rule for every later spec, and it needs several pull
requests.
**Written against:** `master` at 472fe20.
**Traces to:** the way of building the owner adopted on 8 December 2026
(`docs/research/2026-12-08-how-we-build.md`, sections 2.2, 4 and 8.1, in pull request 664). His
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
| 6 | A nightly live job on a clean runner: a virtual microphone, a small fixture app, window captures | focus taken from the other app, paste, the secure-field rule, the native look, idle memory and CPU | real headsets, first permission prompts, taste | 25 to 35 runner minutes | nightly, after the owner's yes (section 9) |
| 7 | A nightly budget report from the trace store | one-off speed measurements; the watch that was missing on 5 December | anything the traces do not record | under 10 s, no runner | nightly on the owner's Mac; and inside layer 6 |
| 8 | The owner | | | | the short list of section 6 |

What each layer needs from the others: layers 5 and 6 need the rig build (slice 6). Layer 6 needs
the probe (slice 5) to say what a runner allows. Layer 7 needs nothing new in the app.

## 5. Requirements

### The rules of the rig

- **R-1** The rig shall never call a paid API and never need a key. A check that needs a paid call
  is not part of the rig; it is a run the owner starts (reason P5).
- **R-2** The rig shall add no dependency to the app outside MIT, Apache-2.0 or BSD. A tool under
  another licence may be installed on a CI runner; it is never linked, bundled or copied into the
  repository.
- **R-3** The repository shall hold no recorded audio and no transcript of real speech. Clips are
  generated by code from tones (section 7.2). Utterance texts in the repository are invented.
- **R-4** The rig shall send nothing anywhere. A CI job may upload artifacts of its own run to the
  same GitHub run; the nightly report on the owner's Mac writes local files only.
- **R-5** On the owner's Mac the rig shall open no window, play no sound and start no copy of the
  app. Layers 1 to 4 and 7 meet this by construction. Layers 5 and 6 run only on a CI runner; their
  scripts refuse to start unless `CI` is set.
- **R-6** The rig shall never stop, replace or write to the owner's installed app or its data. The
  budget report opens his trace store read-only.
- **R-7** A release build shall contain no rig code: the feature `rig` is off, and a check fails
  if the release scripts or the default dependency tree name it.
- **R-8** A check that was expected and did not run shall count as failed. A skipped test never
  shows as passed.
- **R-9** A layer 1 to 4 check shall give the same result on every run: no real sleeps, no real
  clock, no network. A check that passes only on a retry is treated as the build-speed work's
  quarantine rule says, not hidden.

### The replay microphone (slice 1)

- **R-10** The capture code shall reach the system's audio input only through one seam (section
  7.1). Everything that decides which stream starts, when, and which audio is kept sits above it.
- **R-11** While a test runs, a replay device shall deliver the clip's air on a clock the test
  moves, in buffers of the device's own size, rate and channel count.
- **R-12** A replay device shall be able to: block for a set time when started; deliver nothing
  for a set time after it starts, losing that air; fail to start a set number of times; go silent
  for a stretch; go away at a set time; and stop being the default input at a set time.
- **R-13** A test shall be able to read, for one dictation: the lost lead, which of the clip's
  words reached speech recognition and for how long, whether any audio arrived twice or out of
  order, and the `mic_start` time the trace recorded.
- **R-14** The seam shall add no measurable time to a real key-down, and behaviour with a real
  device shall not change in slice 1.
- **R-15** The fix for #645 shall be made above the seam and proved through it.

### The budget report (slice 2)

- **R-16** A command shall read a trace store read-only and print, for a window of days, the
  measures of section 7.4 with their counts, as numbers only.
- **R-17** When a measure is over its threshold with enough dictations behind it, the report shall
  be red and say which measure, by how much, and since which day.
- **R-18** On the owner's Mac the report shall run nightly without him, read the installed app's
  store, and write to a local folder. It shall also sample the running app's memory and CPU when
  the app is running, without touching it.
- **R-19** Numbers reach `docs/results/` only through a pull request a session opens, as today.

### The look (slices 4 and 8)

- **R-20** Every approved page image shall be compared on every pull request that changes a page,
  on the same kind of machine that made the image.
- **R-21** Approved images, for pages and for the bubble, shall be made by a CI job on a runner,
  never on a developer's Mac, and shall change only in a pull request that shows the old and the
  new image.
- **R-22** Each run that renders the bubble or the pages shall keep one sheet of all its images as
  an artifact, for the design gate.

### End to end and live (slices 5 to 8)

- **R-23** A rig build shall take a scenario: its own data folder, a replay or real microphone,
  scripted providers and scripted key presses. With no scenario it behaves as a test copy does
  today.
- **R-24** Before layer 5 or 6 is designed in detail, a probe shall record what a runner allows
  (section 7.6). Each later slice is built on what the probe found, not on what was read.
- **R-25** The nightly live job shall be switched on only after the owner's yes on its cost.
- **R-26** When a nightly job is red, one tracking issue shall say so, with numbers only.

### The verifier and the owner's steps (slice 3)

- **R-27** Every new spec shall tag each `AC-n` with the check that proves it or with "needs a
  person" and a reason code, before it is approved.
- **R-28** A command shall print a spec's ledger from the last run of its checks.
- **R-29** A hands-on step shall be given to the owner only when its machine half passed on the
  build he will use, and every text the step tells him to expect is asserted by a passing check.
- **R-30** The list of hands-on steps shall be generated from the ledger, with a count and an
  estimate of minutes, and shall not be written by hand.

## 6. What stays "needs a person"

A closed list of reasons. A criterion with none of these is a machine's job.

| Code | Reason | Example |
| --- | --- | --- |
| P1 | Real audio hardware | a Bluetooth headset switching to its microphone; hand-over between two real devices |
| P2 | First permission prompts and keychain dialogs on a clean account | the walkthrough from first launch to a pasted dictation |
| P3 | Taste | does a pose, a motion or a wording feel right. Judged in one batch from the rig's images where a still image is enough |
| P4 | His own accounts, and anything that really leaves the app | Google, GitHub or Linear sign-in; a draft saved in his Gmail |
| P5 | A paid run on his keys or his own samples | the quality harness on his samples. A machine runs it; he starts it, knowing the count and the cost |
| P6 | The week of daily use | a gate's week without the other dictation app |
| P7 | An app that needs an account or a licence on the runner | paste into Slack or Mail |

### Past acceptance criteria that needed a person

The specs below are not edited (an implemented spec is not changed). This table is where their
live criteria are re-sorted. "With the rig" names the layer that takes the check once that layer
exists and, for layers 5 and 6, once the probe allows it. Until then the check stays as it is.

| Spec | Criterion | What was checked by hand | With the rig | Stays with a person |
| --- | --- | --- | --- | --- |
| 25 | AC-2 | key-down to first sample, 50 presses | 7 (his own use, nightly), 6 (virtual device) | P1 for a real headset |
| 25 | AC-10 | release to paste, 50 dictations | 7 | no |
| 25 | AC-12 | paste and clipboard in each app | 6 for apps on the runner (TextEdit, Notes, Safari, Chrome) | P7: Slack, Mail |
| 25 | AC-14 | password field records nothing | 6 (secure field in the fixture app) | no |
| 25 | AC-17 | the pill never takes focus | 6 | no |
| 25 | AC-19 | idle memory and CPU | 6 and 7 | no |
| 25 | AC-21 | fresh account through the walkthrough | pages in 4 | P2 |
| 93 | AC-7 | his 50 samples with the learned dictionary | | P5 |
| 93 | AC-16 | idle with learning on | 6 | no |
| 93 | AC-17 | the watcher sees edits, per app | 6 for apps on the runner | P7 for the rest |
| 96 | AC-15 | release to text with the recommended pair | | P5 |
| 97 | AC-4a, AC-14 | Google sign-in and sync on his account | | P4 |
| 97 | AC-12 | a draft appears only after Enter | 5 with a local fake server | P4 once, on real Gmail |
| 98 | AC-1, AC-15 | one Home window; dictation while Home is open | 5, 6 | no |
| 98 | AC-2, AC-3 | footprint after closing; Dock icon; focus | 6 | no |
| 98 | AC-8 | search under 50 ms on 10k items | 1 as a timed test with a wide limit | no |
| 92 | AC-9, AC-18 | morning card and task list speed | 1 as timed tests; 6 for idle | no |
| 151 | AC-9 | 30 edits judged right | | P5 and P3 |
| 151 | AC-12 | ⌘Z restores in each app | 6 for apps on the runner | P7 for the rest |
| 151 | AC-17 | release to replaced | 7 | no |
| 166 | AC-15 | Gmail approval persists | | P4 |
| 182 | AC-10, AC-11 | trace cost in memory and time | 6; the timed test that exists | no |
| 200 | AC-11 | Diagnostics opens fast | 5 with a wide limit | no |
| 200 | AC-12 | he files a real issue with a bundle | | P4 |
| 232 | AC-11, AC-12 | calendar speed and memory | 1, 5, 6 | no |
| 232 | AC-20 | spoken event on his account | 5 with a fake server | P4 once |
| 235 | AC-10 | page size and footprint | 1 (size of the built pages), 6 | no |
| 257 | AC-5 | Home with Settings within memory | 6 | no |
| 267 | AC-9 | save samples and score them | 5 with invented samples | P5 for scoring with live providers |
| 27 | AC-14 | 40 command samples judged | 3 for routes | P5 and P3 for fields |
| 27 | AC-15, AC-16 | release to card; idle; key-down | 7, 6 | no |
| 27 | live halves of AC-3, 7, 8, 10, 11 | as in its `live-check.md` | 5 and 6 | P4 where a real tracker is written to |
| 271 | AC-13 | 30 spoken questions, first word | 7 | no |
| 381 | AC-20 | invented 30-thread set judged | | P5 |
| 381 | AC-21 | card and summary speed | 7 | no |
| 381 | AC-22 | reply and draft on his account | 5 with a fake server | P4 once |
| 391 | AC-3 | the other app stays in front through hover, drag, sheet | 6 with synthetic input | no |
| 391 | AC-16, AC-23 | clicks to first frame, drag lag, idle | 6 | P3: whether a drag feels smooth |
| 507 | AC-51a | idle with deep runs on | 6 | no |
| 507 | AC-51 to AC-53 | runs on his Claude Code login | | P4 |
| 560 | AC-24, AC-33 | command bench and speed before and after | | P5 |
| 567 | AC-20, AC-21 | stage-2 bench and first week | | P5 |
| 577 | AC-18 | the Draft beside Hyper, dictated into, parked | 5 for the flow, 6 beside Hyper | P3 from the rig's images |
| 577 | AC-19 | idle with the 0.3 switch | 6 | no |

Of 44 rows, 22 leave the owner entirely once layers 5 to 7 exist, 10 keep one account or app
check, and 12 stay his: nine paid runs on his samples or logins (P5, P4), and the checks that need
real hardware, a clean account or taste.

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

**The seam:** a trait below the policy and above `cpal`, here called `InputBackend`: list the
inputs, name the default, open a stream on one input with a callback for samples and one for
errors; a stream can `play` and `pause`. `Playable` is folded into it. `CpalMicrophone` becomes
the policy over any backend; the app keeps using it with the `cpal` backend under the same name.
A second backend, `ReplayBackend`, is compiled only for tests and for the feature `replay`.

**What changes for it:** `microphone.rs` is split into the policy, the `cpal` backend and the
replay backend. No behaviour changes. No change to the `Microphone` trait, to the engine, or to
`app/src-tauri`.

**Who writes it:** this is the live dictation path, and #645 changes the same file. One writer
holds it: the thread that fixes #645 makes slice 1 its first pull request, with two independent
reviews, and the fix its second.

### 7.2 The clips, and what is asserted

Clips are generated by code when a test runs. No audio file is in the repository, nothing is
recorded, and nothing in them is speech, so nothing in them can be personal.

A clip is a list of "words" on the air's timeline. Each word is a tone of its own pitch, 300 ms
long with soft edges, so a test can tell which words are in a stretch of audio and for how long.

| Clip | Air, from key-down | Used for |
| --- | --- | --- |
| `name-first` | 80 ms quiet; word 1 (stands for "Hyper") 80 to 380 ms; words 2 to 4 after it; key-up at 1600 ms | the #645 case |
| `name-at-once` | word 1 from 0 to 300 ms: the user speaks as the key goes down | the hardest case |
| `gap` | steady words; the device is silent from 600 to 900 ms | a drop-out |
| `switch` | steady words; the device goes away at 700 ms and another becomes the default | hand-over |

Device models, with numbers from our own measurements:

| Model | Start | Source |
| --- | --- | --- |
| `built-in` | `play` blocks 45 ms; the first sample comes as it returns | `docs/results/2026-12-04-keydown-breakdown.md`: 42 to 66 ms |
| `bluetooth` | `play` returns, then nothing for 200, 300 or 450 ms | #645: 194 to 439 ms from key-down to recording |

Whether a real headset blocks in `play` or returns and stays silent is not measured yet. #645's
own acceptance asks for that measurement (its AC-2); the model takes its numbers from it. A model
is only as true as the measurement behind it, which is why a real headset stays P1.

Assertions:

- **Slice 1 pins today's fault.** With the `bluetooth` model at 300 ms, the lost lead is 300 ms
  (within one device buffer) and word 1 of `name-first` is cut. This test passes today. It proves
  the rig sees the fault, and it is the hand-over to #645.
- **The fix for #645 replaces that test** with the one #645's AC-1 asks for: with a start delay
  of 200, 300 and 450 ms, word 1 of `name-first` reaches speech recognition for at least 90% of
  its length, every word arrives once and in order, and no stretch of air arrives twice. The test
  does not care how the fix works (audio kept from another input, a stream that is already
  running, or another way), only that the words are there.
- **Budget on a wired input.** With `built-in`, the app adds at most one device buffer (10 ms) to
  the device's own start: the lost lead is at most 55 ms, and the `mic_start` span is at most the
  lost lead plus one 20 ms frame. This is a check of logic on a made-up clock: it fails if the
  app waits for something before starting the stream. The real 50 ms is watched by layer 7. On
  the owner's Mac the built-in microphone itself takes about 58 ms at the median, a miss spec 391
  already accepted (D-10).

### 7.3 The same replay through the quality harness

`crates/hyperme-quality/src/replay.rs` already replays a sample through the app's engine by
sending frames itself. Slice 1b lets it send them through a replay device instead, with
`--input-delay-ms`. That gives the one thing layer 2 cannot: on the owner's own samples, with live
speech recognition, is "Hyper" still caught when the input starts 300 ms late, before and after
the fix. It is a paid run on his key (P5), a few cents, started on his yes.

### 7.4 The budget report

A new subcommand, `hyperme-quality budgets`, reads a trace store with the reader the Diagnostics
view already uses and prints a table. Window: the last day and the last 7 days.

| Measure | From | Budget in `CLAUDE.md` | Red when |
| --- | --- | --- | --- |
| Key-down to recording | `mic_start` span: dictation start to the first frame handled. It includes one 20 ms frame | under 50 ms | median over 70 ms, or more than 5% of dictations over 150 ms |
| Key release to cleaned text | end of `capture` to start of `insert` | under 800 ms | median over 800 ms, or 90th percentile over 1200 ms (spec 25 AC-10) |
| Release to command card | as `scripts/measure-commands.sh` | spec 27 AC-15 | median over 1.0 s or 90th over 1.5 s |
| Release to an answer's first word | as `scripts/measure-questions.sh` | spec 271 AC-13 | median over 1.5 s |
| Idle memory, all processes | `footprint` of the running app and its helpers | under 100 MB | over 100 MB |
| Idle CPU | CPU time over 60 s with no dictation | near 0% | over 0.5% (spec 25 AC-19) |

A measure needs at least 20 dictations in the window (10 for commands and questions); below that
it shows "too few" and is not red. The thresholds for key-down are checked against the four days
in #645: 29 November is green, 5, 6 and 7 December are red.

Where the numbers land: on the owner's Mac a nightly job (launchd, as `scripts/clean-builds.sh`
runs) writes `~/Library/Logs/HyperMe/budgets/<date>.md` and `latest.json`. The coordinator reads
`latest.json` at the start of its day; when it is red it opens or updates one issue with the
numbers, and at the end of each version it adds the version's table to `docs/results/` by pull
request. Inside the nightly live job the same command reads that job's own store and fails the
job when red. Text, app names and device names never appear: the report reads span names, times,
outcomes and counts only.

### 7.5 Windows end to end, and the look

- **Pages, approved images:** the tool that is already here, Playwright's `toHaveScreenshot`
  (Apache-2.0), on WebKit. New: a Mac job runs the comparison; the 112 images are made again once
  on the runner; an "approve images" job, started by hand on a branch, makes new images and keeps
  them with a side-by-side sheet as an artifact, and the thread commits them to the pull request.
- **The bubble:** the harness that is already here (`OffscreenRender.swift`, `CARenderer`). New:
  renders for the label and for the hover and hands-free states the bubble adds; the renders kept
  as one sheet; references made on the runner by the same "approve images" job
  (`HYPER_RECORD=1`). `swift-snapshot-testing` (MIT) was looked at and not taken: it draws through
  `cacheDisplay`, which flattens Hyper's perspective, and its own tests skip their view images on
  GitHub's runners.
- **The bubble as a window** (shadow, place, the pill panel beside it) cannot be drawn off
  screen. It is captured on the runner in layer 6 with `scripts/check-corners.swift`, which
  already captures HyperMe's windows one by one.
- **End to end:** WebdriverIO's Tauri service with its embedded driver
  (`@wdio/tauri-service`, `tauri-plugin-wdio-webdriver`, both MIT; `tauri-plugin-wdio`, MIT or
  Apache-2.0), the route Tauri's documentation gives for macOS. The plugins are compiled only
  into a rig build. It reaches the web pages of the real app, including switching between windows
  by label. It does not reach the native bubble, and its click is a bare click event, so hover
  and drag stay with layers 4 and 6. Whether it can reach the pill panel is for the probe.

### 7.6 The nightly live job

Built in two steps, because three things are unknown and can only be settled by trying.

**The probe (slice 5)** is one job, run by hand, that writes to `docs/results/`: whether a binary
started from the job's shell may use the microphone, post key and mouse events, read another
app's focus through Accessibility, listen for the hotkey, and capture windows; whether a virtual
input device installs without a restart; whether the end-to-end driver reaches the pill panel;
and how long a rig build takes there. GitHub's runner image grants some of these to its own
shell, and one open dictation app runs live microphone and Accessibility tests this way; whether
our app inherits the grants is not documented anywhere.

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
5. Runs scripted dictations and gestures against the app and checks: the fixture app stays in
   front and keeps its selection through the bubble, the pill, a card and the quick sheet; the
   text lands in the fixture's field and the clipboard is put back; the secure field records
   nothing; window captures of the bubble, the pill and a card match their approved images; idle
   memory and CPU are inside a wide limit; the budget report on the job's own traces is green.
6. Fails if any check in its list did not run (R-8). Keeps captures, logs and the report as
   artifacts.

This is `scripts/gate-391.sh` with a machine in place of the owner's hand: the same log of focus
after each bubble event, the same footprint and CPU method. The script is given a second source
of gestures; it is not rewritten.

### 7.7 The verifier and the owner's steps

- **Tags.** In a spec, each criterion ends with one tag: `[check: <name>]`, naming a test, a
  suite or a job, or `[needs a person: P<n>]`. Tests keep citing their `AC-n`, as now.
- **The ledger.** `scripts/rig-ledger.sh <spec folder>` reads the tags and the last test reports
  for the current commit and prints one line per criterion: passed, failed, not run, or needs a
  person, with the test's name and the run. "Not run" is never shown as passed.
- **Steps.** A spec's `live-check.md` (several specs have one) holds one block per hands-on
  step: the criterion, the reason code, the check that is its machine half, what to do, and what
  to expect. The command prints the list for the owner only for blocks whose machine half passed
  on the commit of the build he will use (`HyperMeGitCommit` in the installed app), and whose
  expected texts are found among the strings a passing page or end-to-end test asserts. A block
  that fails either test is printed for the coordinator as "not ready", with the reason.
- **The verifier gate** (`.claude/agents/verifier.md`, written under #670) runs the ledger,
  answers per criterion, and hands the owner only the generated list, with its count and minutes.

## 8. Acceptance criteria

Each names its check. The names are the tests the slices will write.

**Slice 1, the replay microphone**

- **AC-1** With the `bluetooth` model at 300 ms and `name-first`, today's code gives a lost lead
  of 300 ms within one device buffer, and word 1 is heard for less than half its length.
  `[check: replay::a_late_device_loses_its_start]`
- **AC-2** With `built-in`, the lost lead is at most 55 ms and `mic_start` is at most the lost
  lead plus 20 ms. `[check: replay::a_wired_start_adds_one_buffer_at_most]`
- **AC-3** With `gap`, the audio that reaches speech recognition has the words before and after
  the gap, each once. With `switch`, capture goes on from the second device and no word after
  the switch is lost for more than the second device's start.
  `[check: replay::a_gap_keeps_both_sides, replay::a_lost_device_hands_over]`
- **AC-4** The replay suite runs in under 10 s on a made-up clock, with no sleep, no device and no
  network, on Linux and macOS, and gives the same samples on every run.
  `[check: replay::runs_are_identical; the suite's time in the job log]`
- **AC-5** A release build's dependency tree and the release scripts do not name `replay` or
  `rig`. `[check: release_build::no_rig_in_a_release]`
- **AC-6** With a real device, key-down marks before and after slice 1 agree within the run's own
  spread (`HYPERME_PERF_TAPS=20`, as `docs/results/2026-12-04-keydown-breakdown.md`). It is the
  "before" run #645 needs anyway, so it costs one slot, not two.
  `[needs a person: P1, one unattended run in the coordinator's slot]`
- **AC-7** Every test of `microphone.rs` that passes before slice 1 passes after it, unchanged in
  what it asserts. `[check: the existing microphone tests]`

**Slice 1b, through the quality harness**

- **AC-8** `hyperme-quality run --input-delay-ms 300` with stand-in providers sends the engine
  each sample's audio less its first 300 ms; with 0 it sends what it sends today.
  `[check: quality replay::an_input_delay_cuts_the_lead]`

**Slice 2, the budget report**

- **AC-9** On a made-up store with the counts of #645's four days, the report is green for
  29 November and red for 5, 6 and 7 December, and names key-down to recording.
  `[check: budgets::the_days_of_645]`
- **AC-10** On a made-up store, each measure's median and 90th percentile equal a table computed
  by hand, and a measure with too few dictations is "too few", not red.
  `[check: budgets::numbers_match_the_table, budgets::too_few_is_not_red]`
- **AC-11** The report's output for a store whose fields hold made-up words, app names and device
  names contains none of them. `[check: budgets::numbers_only]`
- **AC-12** The command opens the store read-only: run against a store, the file's bytes and its
  write time are unchanged, and it works while another process holds the store open.
  `[check: budgets::reads_without_writing]`
- **AC-13** The nightly job on the owner's Mac writes the report and `latest.json`, takes under
  10 s plus the 60 s CPU sample, opens nothing and starts no copy of the app.
  `[check: scripts/test-budget-nightly.sh with a stand-in store; needs a person: P6 for the first
  week of real nights]`

**Slice 3, the ledger and the steps**

- **AC-14** For a made-up spec with five tagged criteria and a made-up test report, the ledger
  prints passed, failed, not run and needs a person correctly, and exits non-zero when any is
  failed or not run. `[check: scripts/test-rig-ledger.sh]`
- **AC-15** A step whose machine half failed, did not run, or ran on another commit is not in the
  owner's list; it is in the "not ready" list with its reason. A step whose expected text no
  passing test asserts is treated the same. `[check: scripts/test-rig-ledger.sh]`
- **AC-16** A spec whose criteria lack a tag fails the check, for specs numbered above 671. Older
  specs are not checked. `[check: scripts/test-rig-ledger.sh; the CI step that runs it]`

**Slice 4, the look on the runner**

- **AC-17** The Mac job compares every approved page image and fails on a difference above the
  threshold that is already set (0.2% of pixels). `[check: the pages-look job]`
- **AC-18** The "approve images" job, run on a branch, produces new page and bubble images and a
  side-by-side sheet as artifacts, and changes nothing by itself.
  `[check: one recorded run, linked in the pull request]`
- **AC-19** The bubble's renders cover the label and every state the bubble can show; if the
  render suites report fewer renders than the list in the test, the job fails.
  `[check: BubbleRenderTests; the count step in the job]`

**Slice 5, the probe**

- **AC-20** `docs/results/` holds the probe's answers, yes or no with the evidence, for each
  question of section 7.6, from a run on `macos-26`. `[check: the results file exists and each
  question has an answer]`

**Slices 6 to 8, the rig build, end to end, the live job**

- **AC-21** A rig build started with a scenario uses only the scenario's data folder: after a
  run, `HyperMe` and `HyperMe Dev` under Application Support are unchanged, and the keychain was
  not read. `[check: rig::a_scenario_is_sealed]`
- **AC-22** The end-to-end suite opens Home, changes a setting and finds it in the scenario's
  config file, runs a scripted dictation and finds it in History, and opens and closes Home twice
  with one window each time. `[check: e2e suite]`
- **AC-23** The live job's list of checks is in the repository; a run in which any did not run is
  red. `[check: the count step in the job]`
- **AC-24** In the live job the fixture app is in front and holds its selection after each of:
  the bubble shown, a click on it, the quick sheet opened and closed, a dictation, a card shown
  and dismissed. The dictated text is in the fixture's field, the clipboard holds what it held
  before, and a dictation into the secure field records nothing.
  `[check: live::focus_stays, live::paste_lands, live::secure_field_is_silent]`
- **AC-25** Window captures of the bubble, the pill and one card match approved images made on
  the runner. `[check: live::native_look]`
- **AC-26** The live job is off until the owner's yes is recorded in section 12; the workflow has
  no schedule before that. `[needs a person: the owner's yes on cost]`

**The rules**

- **AC-27** No test added by this spec opens a network connection beyond localhost or reads a
  key. `[check: the existing no-key CI; review]`
- **AC-28** `scripts/rig-e2e.sh` and `scripts/rig-live.sh` exit with a message and start nothing
  when `CI` is not set. `[check: scripts/test-rig-guards.sh]`

## 9. Costs

The repository is public. GitHub's standard hosted runners are free and unlimited for public
repositories, Mac included
([billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions),
[prices](https://docs.github.com/en/billing/reference/actions-runner-pricing), read 8 December
2026). Larger Mac runners are never free; the rig does not use one.

| Item | Runner minutes | Cost now (public) | If the repository were private (0.062 USD per minute) |
| --- | --- | --- | --- |
| Layers 1 to 3 | inside today's jobs | 0 | 0 extra |
| Layer 4 on the Mac, per pull request that touches pages or the bubble | 6 to 10 | 0 | 0.37 to 0.62 USD |
| Layer 5, per pull request that touches the app or pages | 12 to 20 cold, 5 to 8 warm | 0 | 0.31 to 1.24 USD |
| Layer 6, per night | 25 to 35 | 0 | 1.55 to 2.17 USD; about 47 to 65 USD a month |
| Layer 7 | none | 0 | 0 |
| The probe, once | about 30 | 0 | about 1.90 USD |
| Slice 1b on his samples, per run | none | a few US cents of speech recognition on his key | the same |

All runner minutes are estimates; each slice writes the measured number to `docs/results/`.
Nothing is bought. The live job still waits for the owner's yes (R-25): free minutes are still a
nightly job in his project, and the answer changes if the repository's visibility ever does.

## 10. Prior art and reuse

What is in the repository, and what happens to it.

| Already here | What it does | In the rig |
| --- | --- | --- |
| `app/ui-tests/` (Playwright, WebKit, `mock-tauri.js`, 112 approved images) | page behaviour and look with mocked commands | Layer 4 as it is. New: the comparison runs on a Mac runner, and the runner makes the images |
| `OffscreenRender.swift`, `BubbleRenderTests`, `HyperRenderTests`, 108 references | Hyper and the bubble drawn off screen | Layer 4 for the bubble. Extended, not replaced |
| `app/src-tauri/tests/design_tokens.rs` | every page held to the design tokens | Layer 1, unchanged |
| `tauri::test` in `settings.rs` and `tasks/tests.rs` | commands run in-process without a window | Layer 1, the pattern for more command tests |
| `crates/hyperme-core/tests/common/mod.rs` (`Harness`, `FakeSpeech`, paused time) | the engine on a made-up clock | Layer 1. The replay microphone does not copy these fakes: its engine-level tests go through the quality harness's replay |
| `Playable` and `play_or_rebuild` in `microphone.rs` | a small seam for one function | Generalised into the backend seam of slice 1 |
| `crates/hyperme-quality` (`replay`, `replay_raw`, the text sets in `sets/`) | samples through the app's engine; routes checked offline | Layer 3. Gains `--input-delay-ms` and the `budgets` subcommand |
| `TraceStore::stage_percentiles`, `hyperme_core::diagnostics::compute`, `timing::percentile` | medians and 90th percentiles from the trace store | The budget report calls them. No second reader |
| `scripts/measure-commands.sh`, `measure-questions.sh` | release to card and to first word, by `sqlite3` | Their two queries move into the budget report; the scripts then call it |
| `scripts/measure-idle.sh`, `measure-pill.sh` | idle memory and CPU of a test copy | Their sampling (footprint, helpers found by responsible process) is what the nightly sample and layer 6 use. They stay for runs on a real Mac |
| `scripts/gate-391.sh`, `app/src-tauri/src/gate391.rs` | focus after each bubble event, drag lag, idle, with the owner's hand | Layer 6 is this gate with scripted gestures. The focus log and its parsing are reused |
| `HYPERME_PERF_TAPS`, `perf_taps` in `runtime.rs` | the app sends itself key presses | Generalised into the scenario's scripted keys in a rig build |
| `scripts/check-corners.swift` | captures each HyperMe window and checks its corners | Layer 6's window captures |
| Test copies under `HyperMe Dev`, `install::is_test_copy`, `sign_test_binary` | a copy that keeps its own data and opens nothing | A rig build is a test copy that goes one step further: a data folder per run |
| `HYPER_RECORD`, `npm run update`, `HYPERME_BLESS` | three ways to rewrite approved files | Kept. The "approve images" job calls the first two on the runner |
| Live-check files in specs 27, 151, 232, 235, 271 | hands-on steps written by hand | The format of section 7.7 is these files with a machine half per step |
| `scripts/clean-builds.sh` and its launchd job | a daily job on the owner's Mac | The nightly budget report is installed the same way |

Libraries and tools looked at:

| Tool | Licence | Verdict |
| --- | --- | --- |
| Playwright 1.59 (in use) | Apache-2.0 | kept for pages |
| `@wdio/tauri-service`, `@wdio/tauri-plugin`, `tauri-plugin-wdio-webdriver` 1.5 | MIT | taken for layer 5, in rig builds only, after the probe |
| `tauri-plugin-wdio` 1.5 | MIT or Apache-2.0 | the same |
| Tauri's `tauri-driver` | MIT or Apache-2.0 | no macOS support; not usable |
| CrabNebula's driver | paid key | not taken |
| `swift-snapshot-testing` 1.19 | MIT | not taken (section 7.5) |
| `@wdio/visual-service` | MIT | not taken: Playwright already holds the page images, and its use with the Tauri service is not documented |
| BlackHole | source GPL-3.0; installer the maker's own | a tool on the runner only (R-2) |
| `switchaudio-osx` | MIT | a tool on the runner |
| cargo-nextest | MIT or Apache-2.0 | belongs to the build-speed work; the rig only reads its test report |
| A cassette crate for WebSocket streams | none mature found | not needed: providers are scripted behind their traits |
| Piper for generated speech | engine GPL-3.0 since its move | not needed: no speech is committed or played |
| Virtual Macs on the owner's machine | Apple allows two | not taken: hosted runners do the job at no cost, and audio in a guest is only partly supported |

Sources for the tools are in the research note, section 2.2, and were read again for this spec
on 8 December 2026.

## 11. Non-goals

- Fixing #645. This spec gives it a seam and a test; the fix and its behaviour are its own.
- Any change to what the user sees.
- Emulating a real Bluetooth headset. It cannot be done; the model replays measured delays.
- A model that judges screenshots as a gate. It may sort findings for the design gate later.
- Running layers 5 or 6 on the owner's Mac, or virtual Macs there.
- Changing `.github/workflows/` beyond adding the jobs named here; job layout, caching and the
  fast path for documents belong to the build-speed work.
- Rewriting past specs' criteria. Section 6 re-sorts them in one place.
- Linux and Windows live jobs. Layers 1 to 3 already run on Linux; the rest follows the ports.
- Telemetry of any kind. The budget report never leaves the Mac by itself.

## 12. Decisions and open questions

### Decided in this spec

- **D-1** The seam is below the capture policy, not at the `Microphone` trait (section 7.1).
  Rejected: a fake microphone at the trait, because the lost audio cannot be shown there.
- **D-2** Clips are tones generated by code. Rejected: clips from a system voice (Apple's licence
  forbids publishing them), clips from an open speech engine (its engine is GPL, and words are
  not needed), clips recorded by the owner (a voice is personal).
- **D-3** Slice 1 pins today's fault with a passing test, and the fix replaces it. Rejected: a
  failing or ignored test waiting for the fix, which the rules on placeholders forbid.
- **D-4** The budget report is a subcommand of the quality harness. Rejected: a new crate (one
  more thing to build in every worktree), and shell with `sqlite3` (the percentile code and the
  store reader already exist in Rust).
- **D-5** Approved images are made on the runner. Rejected: made on the owner's Mac, as today,
  which is why CI cannot compare them.
- **D-6** The bubble keeps its own render harness. Rejected: a snapshot library (section 7.5).
- **D-7** Layers 5 and 6 run only on hosted runners. Rejected: virtual Macs or a second account
  on the owner's Mac.
- **D-8** The live job is designed after a probe. Rejected: designing it from documentation,
  which does not say what our app may do on a runner.
- **D-9** The thresholds of section 7.4 are starting values, fitted to the four days in #645 and
  to spec 25's own gates. They change by pull request, with the days that made the case.

### For the owner, in plain words

- **Q-1** The nightly job on a clean Mac in GitHub's cloud costs nothing while the project is
  public, about 30 minutes of their machine a night. May it be switched on once it is built?
  (Default: off until he says yes.)
- **Q-2** The nightly speed report on his own Mac reads times and counts from his copy's local
  log, never text, and keeps the result on his Mac. When it turns red, may the coordinator open
  an issue with those numbers without asking each time, as was done for #645? (Default: yes for
  red days only; a full table goes to `docs/results/` once per version by pull request.)
- **Q-3** That same nightly job looks at his running copy's memory and CPU for one minute,
  without touching it. Is that fine? (Default: yes.)

## 13. Pre-mortem

It is three months later and the rig failed. Why?

1. **The replay model was wrong, the test was green, and the first words were still cut.** The
   model's numbers come from a measurement on the real headset (#645 AC-2), the model's source is
   written beside it (section 7.2), and a real headset stays on the owner's list (P1).
2. **The nightly job was red so often that nobody looked.** One tracking issue, not one per
   night (R-26); a check that fails twice in a week for reasons that are not the app's goes to
   quarantine with an owner and an end date, by the build-speed work's rule.
3. **A check silently stopped running and everything stayed green.** R-8, with a count step in
   each job (AC-19, AC-23) and "not run" in the ledger (AC-14).
4. **Approved images drifted with every runner image update.** Images are made on the runner
   (D-5), the job names the runner image it ran on, and a difference on a pull request that
   touched no page is reported as "the runner changed", with the "approve images" job as the fix.
5. **The rig grew a second copy of things that existed.** Section 10 names what is reused; each
   slice's pull request says what it generalised.
6. **Rig code reached a release.** R-7 and AC-5.
7. **The end-to-end driver could not reach what mattered, and a week was spent finding out.**
   The probe comes first (D-8); if the driver cannot reach the pill panel, layer 5 covers Home and
   Settings only, and the pill stays with layers 4 and 6.
8. **The owner's steps were still wrong.** A step is printed only when its machine half passed on
   his build and its expected text is asserted by a test (R-29, AC-15).
9. **The seam slowed key-down.** AC-6 measures it, and the refactor gets two reviews.
10. **The rig took the screen after all.** R-5 and AC-28.
11. **The budget report leaked something personal.** It reads names of spans, times, outcomes
    and counts, and AC-11 greps its output.

## 14. Design review

Filled in after the architect and critic passes.
