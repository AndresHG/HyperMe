# Design: the test rig

Companion to `spec.md`. Written against `master` at 472fe20. Code is cited by name; line numbers
move.

## 1. Where each piece lives

```
crates/hyperme-platform/src/microphone/
  mod.rs        the capture policy over any backend (today's CpalMicrophone logic), Pipeline
  backend.rs    the seam: InputBackend, InputStream, InputInfo
  cpal.rs       the cpal backend (today's choose, build, input_stream)
  replay.rs     ReplayBackend, the clock, device models      cfg(any(test, feature = "replay"))
  clips.rs      generated clips and the word detector        cfg(any(test, feature = "replay"))
crates/hyperme-quality/src/
  replay.rs     gains a device source (--input-delay-ms)
  budgets.rs    the budget report (subcommand `budgets`)
app/src-tauri/
  Cargo.toml    feature `rig` (off by default; never in a release)
  src/rig.rs    scenario: data folder, microphone, providers, keys     cfg(feature = "rig")
app/ui-tests/   as today; a second config for the Mac comparison
app/e2e/        the WebdriverIO suite (slice 7)
rig/fixture/    the fixture app for the live job (Swift, AppKit)        (slice 8)
scripts/
  rig-ledger.sh, test-rig-ledger.sh         the ledger and the owner's steps
  budget-nightly.sh, test-budget-nightly.sh the nightly on the owner's Mac
  rig-e2e.sh, rig-live.sh, test-rig-guards.sh
```

No new crate. The replay backend sits in `hyperme-platform` because the policy's own tests need
it and a test-support crate that the platform crate depends on for tests would be a cycle.

## 2. The backend seam (slice 1)

### 2.1 Today

`CpalMicrophone` holds `Arc<Core>`; `Core` holds the event channel, the provider's rate, the
user's `Preference` and a `Mutex<State>` with the built stream and `recording`.

- `start`: reuse a healthy stream on the first preference, else `choose` a device, reuse or
  `build`; set `reset`; `play_or_rebuild`; write the perf marks after the lock is released.
- `stop`: `pause` (or drop when the pause fails); write the first-buffer marks.
- `prepare(granted)`: build a paused stream on a short-lived thread at launch.
- `rescue`: when the stream's error callback reports a lasting error mid-dictation, move to the
  next choice, up to six tries 50 ms apart.
- `Pipeline::push(&[f32])` is called from the audio callback: mix to mono, resample, frame, send
  `Event::Audio`.
- `cpal` is called from `choose`, `build`, `input_stream`, `device_name`, `warm_up`,
  `microphones`, and through `Built.stream` (`play`, `pause`).

### 2.2 The seam

A sketch. The implementer may change names and signatures; the boundary is what is fixed.

```rust
/// One input the system offers.
pub struct InputInfo {
    pub id: InputId,        // stable while connected; compares equal for the same device
    pub name: String,       // as the system shows it; Settings lists it
    pub kind: InputKind,    // BuiltIn, Bluetooth, Usb, Virtual, Other
}

pub struct Format { pub rate: u32, pub channels: u16 }

/// What the capture policy needs from the system's audio input.
pub trait InputBackend: Send + Sync + 'static {
    type Stream: InputStream;
    fn inputs(&self) -> Vec<InputInfo>;
    fn default_input(&self) -> Option<InputInfo>;
    /// Opens `input`, paused. `on_audio` gets interleaved f32 samples from the audio thread;
    /// `on_error` says whether the stream is lost for good.
    fn open(
        &self,
        input: &InputId,
        on_audio: Box<dyn FnMut(&[f32]) + Send>,
        on_error: Box<dyn FnMut(StreamLost) + Send>,
    ) -> Result<(Self::Stream, Format), String>;
    /// The clock the perf marks and the first-buffer times use.
    fn now_ns(&self) -> u64;
}

pub trait InputStream {
    fn play(&self) -> Result<(), String>;
    fn pause(&self) -> Result<(), String>;
}
```

- **Above the seam (the policy):** `State`, `start`, `stop`, `prepare`, `rescue`,
  `play_or_rebuild`, the reuse rules, `Preference` and `pick`, `Shared`'s flags, `Pipeline`, the
  perf marks. Anything a fix for #645 adds belongs here: audio kept from another input while the
  chosen one starts, a stream kept running, a change of which input is chosen.
- **Below the seam (a backend):** finding devices, the default, formats, building a stream,
  converting sample types to f32, the stream's `play` and `pause`, and telling a lasting error
  from a passing one (`needs_rebuild`).
- `Playable` goes away: `play_or_rebuild` takes an `InputStream`. Its three tests keep their
  fake stream.
- `CpalMicrophone` stays the name the app uses: a type alias for the policy over the `cpal`
  backend, with `new`, `with_preference` and `prepare` as now. `app/src-tauri` does not change in
  slice 1. `warm_up` and `microphones` stay free functions over the `cpal` backend.
- `InputKind` is new. The `cpal` backend fills it from the device's transport type where the
  platform says (Core Audio does), else `Other`. Slice 1 only carries it; nothing reads it until
  the budget report asks for a split by kind (section 4.4).

### 2.3 Cost on the real path

The audio callback already calls `Pipeline::push` once per device buffer. With the seam it does
so through one boxed closure: one indirect call per buffer, about every 10 ms. `start` gains
nothing: the same calls in the same order. AC-6 measures it with the marks that exist
(`mic start`, `mic play`, `mic started`, `first sample`).

### 2.4 Risks of the refactor

| Risk | Guard |
| --- | --- |
| A lock is now held across a backend call that was outside it, or the reverse | The diff keeps each lock's scope; two reviews are told this is the costly failure |
| The error callback's `Weak<Core>` cycle changes and a stream outlives the microphone | The existing drop behaviour gets a replay test: after the microphone is dropped, the backend holds no stream |
| `prepare` races a key-down differently | A replay test starts a dictation while `prepare` is building: one stream, reused |
| Sample conversion moves and changes level | The Pipeline tests are unchanged (AC-7); a replay test compares delivered samples with the clip |

## 3. The replay backend

### 3.1 Model

```
Scenario
  air: Clip                      mono f32 at 48 kHz, a function of time since key-down
  inputs: [Device]               each hears the same air
  default: name, and changes of default at set times
Device
  name, kind, format (rate, channels), buffer (frames per callback)
  play_blocks: Duration          time `play` takes before it returns
  silent_after_play: Duration    after `play`, no callback for this long; that air is lost
  play_fails: u32                the first n calls to `play` fail
  gaps: [(at, length)]           no callbacks in these stretches; that air is lost
  gone_at: Option<Duration>      the error callback fires with "lost for good"; no more audio
```

A device that is playing and past its silence delivers, for each buffer period that has passed,
the air of that period, resampled to its rate and copied to its channels. Two devices playing at
once deliver the same air independently, so a fix that listens to a second input while the first
one starts is exercised honestly.

### 3.2 The clock

- **Test clock (default):** nothing moves by itself. `advance(d)` moves time forward in steps of
  the smallest buffer period and delivers due buffers in time order on the calling thread.
  `play` on a device with `play_blocks` moves the clock by that much before it returns, as a real
  blocking call would to its caller. No thread, no sleep: runs are identical (AC-4).
- **Real-time clock (rig builds, slice 6):** one thread delivers buffers at wall-clock pace.
  Used when the whole app runs with a replay microphone.

The policy's short-lived threads (`prepare`, `rescue`) stay real threads. Tests that involve them
join on a condition the replay backend exposes ("no stream is being built"), not on a sleep.
`rescue`'s 50 ms wait between tries takes its sleep from the backend's clock so the test clock
can skip it; this is the one place the policy asks the backend for time besides `now_ns`.

### 3.3 Clips and the detector

- `Clip::words(&[(word, start_ms, length_ms)])`: each word is a sine of its own pitch (eight
  pitches between 400 and 1800 Hz, far enough apart to tell at 24 kHz), amplitude 0.5, with 10 ms
  raised-cosine edges. Between words: silence.
- `heard(pcm, rate) -> Vec<Heard { word, from_ms, to_ms }>`: energy at each word's pitch per
  20 ms frame (Goertzel), a word counted where its pitch holds most of the frame's energy.
- `lost_lead(pcm, rate, clip) -> Duration`: the offset in the air of the first delivered sample.
  At the provider's rate with one channel the samples are compared directly; at other rates, by
  the first word's edge.
- `repeats(pcm, rate, clip)`: stretches of air that arrive twice (a fix that splices two inputs
  must not double a word).

The four named clips and the two device models are in `spec.md` section 7.2.

### 3.4 Two levels of test

1. **Policy level** (`hyperme-platform`, unit tests beside the policy): the policy over a
   `ReplayBackend`, frames read from the event channel. AC-1 to AC-4, the risks of 2.4, and
   every existing behaviour that had no test for want of a device: reuse on the first
   preference, a rebuild when the chosen device changes, the rescue, `prepare` without
   permission.
2. **Engine level** (`hyperme-quality`, `tests/replay.rs`): the app's `Engine` with the quality
   harness's stand-in providers, fed by the policy over a `ReplayBackend`. It asserts what the
   speech session received (the stand-in keeps the audio) and the `mic_start` span the trace
   recorded. This covers the engine's own buffer of audio that arrives before the speech session
   opens. `replay.rs` already builds the engine with stand-ins; it gains a source enum: frames
   sent by the replay itself (today), or a device.

The engine runs on tokio's paused clock and the device on the replay clock. The test helper
moves both in the same 10 ms steps.

### 3.5 What slice 1 hands to #645

- The seam, with the policy unchanged.
- `replay::a_late_device_loses_its_start`, which passes and states today's loss as a number.
- The helpers `heard`, `lost_lead`, `repeats`.
- A place for the measured model: the `bluetooth` model's constants, each with the results file
  it came from.

#645 then: measures the real headset (its AC-2) and corrects the model; changes that test to
its AC-1 assertion and sees it fail; makes the fix above the seam; sees it pass. If the owner
chooses a fix that does not recover audio (for example, showing "listening" only once audio
flows), #645's AC-1 changes with that choice; the rig reports the lost lead either way.

## 4. The budget report

### 4.1 Command

```
hyperme-quality budgets --db <history.sqlite3> [--days 7] [--sample-pid <pid>] [--json <file>] [--out <file>]
```

- Opens the file with SQLite's read-only flag. The store is in WAL mode and the app may be
  writing; a read-only connection reads a consistent snapshot and takes no write lock. It never
  runs retention, migrations or `PRAGMA` that write.
- Uses `TraceStore`'s reader where one exists (`traces_since`, `stage_percentiles`) and
  `hyperme_core::diagnostics::compute` for the release-to-text numbers, so the report and the
  Diagnostics view cannot disagree. The two queries of `measure-commands.sh` and
  `measure-questions.sh` move into Rust beside them; the scripts become thin callers.
- Exit code: 0 green, 1 red, 2 could not read. `--json` writes the machine-readable result.

### 4.2 Measures

| Measure | Query | Notes |
| --- | --- | --- |
| Key-down to recording | duration of `mic_start` for traces of kind `dictation`, leaving out `no_audio` | The span starts at the engine's `dictate`, under 1 ms after the key event on the owner's Mac, and ends when the engine handles the first 20 ms frame |
| Release to cleaned text | start of `insert` less end of `capture`, outcomes `pasted` and `copied` | as the timing log's `total_ms` |
| Release to card | trace duration less end of `capture`, outcome `acted` | as `measure-commands.sh` |
| Release to first word | `first_token` of the `answer` span of a `question` trace, joined to its dictation | as `measure-questions.sh` |
| Counts | dictations by outcome; share of `failed` | context, not a budget |

Each as count, median, 90th percentile and, for key-down, the share over 150 ms; for the last day
and the last 7 days. Percentiles by nearest rank, as the code that exists.

### 4.3 Red

As `spec.md` section 7.4. The rule is data in one table in `budgets.rs`, each row with the spec
and criterion it comes from. A red result names the measure, the value, the threshold and the
first day in the window on which that day alone would have been red.

The three-day fixture for AC-9 is built from #645's table: 104 dictations with 7 over 150 ms is
6.7% and red; 54 with 2 over is 3.7% and green.

### 4.4 A split by input kind

The trace does not say which kind of input a dictation used, so a Bluetooth day and a built-in
day cannot be told apart in the report. Adding a declared field `input_kind` to the dictation's
trace (one of five fixed words, never a device name) needs a line in the engine or the platform
glue and a new field in `trace.rs`. It is slice 2b, after #645's fix has merged, so two threads
are never in the dictation path at once. Without it the report still turns red; it only cannot
say why.

### 4.5 The nightly on the owner's Mac

`scripts/budget-nightly.sh`, installed as a launchd job the way the cleaning job is
(`docs/CLEANUP.md`):

1. Finds the installed app's store: `~/Library/Application Support/HyperMe/history/history.sqlite3`.
   If it is not there, writes "no store" and ends.
2. If a process is running from `~/Applications/HyperMe.app`, takes its pid and its WebKit
   helpers (by responsible process, as `gate-391.sh` does) and samples `footprint` once and CPU
   time over 60 s. It sends the process nothing.
3. Runs `hyperme-quality budgets` from a release build of the tool kept outside any worktree
   (`~/Library/Application Support/HyperMe Dev/tools/`, replaced when the coordinator updates
   it), so no build runs at night.
4. Writes `~/Library/Logs/HyperMe/budgets/<date>.md` and `latest.json`. Keeps 60 days.

It opens nothing and shows nothing. The coordinator reads `latest.json` at the start of its day.

"Keep timing traces" off means no store to read; the report says so and is not red.

## 5. The look

### 5.1 Pages

- `app/ui-tests/playwright.config.mjs` stays. The `pages` job on Linux keeps running behaviour
  only: Linux draws fonts differently and must not hold images.
- A new job `pages-look` on `macos-26` runs `npm test` (with comparison). The Playwright WebKit
  build is cached by version, as on Linux.
- Baselines: `approved/` is made again once on the runner by the "approve images" job. From then
  on a developer's Mac is not a source of approved images; `npm run update` stays for looking at
  a change locally, and its output is not committed.
- The job prints the runner image's version next to any failure. When a pull request that
  touches nothing under `app/web` or `app/ui-tests` fails the comparison, the message says the
  runner image changed and names the "approve images" job.

### 5.2 The "approve images" job

`workflow_dispatch` on a branch, with a choice of `pages`, `bubble` or both:

1. Runs `npm run update` and/or `HYPER_RECORD=1 swift test --filter RenderTests`.
2. Builds one HTML sheet: for each image that changed, the old one, the new one and the
   difference, light and dark side by side.
3. Uploads the images and the sheet as artifacts. It has read permission only and commits
   nothing.

The thread downloads the artifact (`gh run download`), commits the images to its pull request
and links the sheet. The design gate reads the sheet; the owner sees it only when the gate
passes a taste question to him (P3).

### 5.3 The bubble

- `BubbleRenderTests` gains cases for the label (`set_label`) and for hover and hands-free as
  the bubble shows them. `HyperRenderTests` already covers Hyper's own states at 72 and 96 pt.
- `HYPER_RENDER_OUT` is set in CI and the folder uploaded as the run's sheet.
- A count step: the job reads the test log for the number of renders compared and fails when it
  is below the number of cases in the tests (R-8). Today a missing Metal device fails the test
  through `XCTUnwrap`; the count guards the other way a render could vanish, a filter or a
  condition that skips it.
- What off-screen renders cannot show (the window's shadow, the label panel's place, the pill
  panel beside the bubble) is captured in layer 6.

## 6. The rig build (slice 6)

Feature `rig` on `hyperme-app`, off by default, turning on `hyperme-platform/replay`. With it,
and only when `HYPERME_RIG=<scenario.toml>` is set, `runtime::wire` reads a scenario:

```toml
data_dir = "/tmp/rig-123"          # config, history, traces, logs: all under here
[microphone]
source = "replay"                  # or "system" (the live job's virtual device)
clip = "name-first"
model = "built-in"
[speech]
transcript = "hyper add a task to call the bank"   # invented
delay_ms = 120
[cleanup]
text = "Add a task to call the bank."
[[keys]]                           # scripted presses on the channel the event tap uses
at_ms = 2000
hold_ms = 1600
```

- **Data folder:** today every test copy shares `HyperMe Dev`, which is why `gate-391.sh` backs
  up and restores its config. A scenario's folder makes a run sealed (AC-21) and lets runs go in
  parallel. `runtime::data_dir` gains one branch under `cfg(feature = "rig")`.
- **Providers:** scripted speech and cleanup implementing the provider traits in-process. They
  live in `app/src-tauri/src/rig.rs`; they are a few dozen lines each and need no server and no
  key, so the keychain is never read.
- **Keys:** `perf_taps` generalised: it already sends key events on the event tap's channel on a
  timer. The scenario gives the times.
- **Never in a release:** `bundle-macos.sh` and `release-macos.sh` do not pass the feature;
  `tests/release_build.rs` asserts that, and the CI step that checks the release dependency tree
  for the trace exporters also checks for `tauri-plugin-wdio*` and the feature (AC-5).
- With the feature on and no `HYPERME_RIG`, the app behaves as any test copy.

`gate391` stays its own feature until layer 6 has replaced the owner's part of that gate; then a
follow-up folds it into `rig`.

## 7. End to end (slice 7)

- WebdriverIO with `@wdio/tauri-service`, `driverProvider: 'embedded'`. The two Rust plugins are
  optional dependencies behind `rig`, registered only then. The frontend's `@wdio/tauri-plugin`
  import is included by Vite only when `HYPERME_RIG_PAGES` is set, as the gallery page is
  included only with `HYPERME_GALLERY`. `withGlobalTauri` and the two capability permissions go
  in a second Tauri config file merged for rig builds, so the shipped config is untouched.
- The suite starts the rig build with a scenario, on a runner. `scripts/rig-e2e.sh` refuses
  without `CI` (R-5).
- First tests (AC-22): Home opens once; a setting changed in the page is in the scenario's
  `config.toml`; a scripted dictation appears in History; closing and opening Home leaves one
  window.
- Known limits, from the plugin's own documentation: a click is one synthetic `click` event (no
  pointer or mouse events), and keys are emulated. Hover, drag and anything native are not
  tested here.
- The plugin's repository states a newer Rust than this workspace's minimum on its main branch;
  the 1.5 line is what the probe builds. If it does not build on our toolchain, layer 5 waits and
  the spec's order does not change: layers 1 to 4, 6 and 7 do not depend on it.
- Versions are pinned exactly, as `swift-rs` is.

## 8. The probe (slice 5)

One workflow, `workflow_dispatch` only, on `macos-26`. It builds small test binaries, not the
app, except for the last two questions. Each answer goes to `docs/results/<date>-rig-probe.md`
as yes, no or partly, with the command and its output.

| Question | How |
| --- | --- |
| May a binary started from the job's shell record from the microphone? | open the default input with `cpal` and count callbacks |
| Does a virtual input install without a restart, and become the default? | Homebrew cask, restart the audio daemon, list inputs |
| May it post key and mouse events? | post a key to a text field in a tiny window and read the field |
| May it read another app's focus and text through Accessibility? | `AXIsProcessTrusted`, then read the fixture's field |
| May it listen for a global key, as the hotkey does? | create the event tap the app creates, post a key, count |
| May it capture another process's windows? | `scripts/check-corners.swift` against a tiny window |
| Is a Metal device present for `CARenderer`? | already answered yes by today's Mac job; recorded |
| Do the grants hold for a signed test binary, and for an app bundle? | repeat the above from both |
| Does the end-to-end driver reach Home, Settings and the pill panel? | a rig build with the plugin, three window labels |
| How long does a rig build take, cold and warm? | the job's own times |

For each "no", the fallback is fixed in advance:

| If not allowed | Then |
| --- | --- |
| Microphone | the live job uses the replay microphone at real-time pace; the real capture path stays with layer 7 and P1 |
| Listening for the hotkey | keys come from the scenario; the tap itself stays a hands-on check (P2, with permissions) |
| Posting events | paste is checked by the fixture reading the clipboard the app set, not by the paste landing |
| Accessibility | focus is read from the fixture's own log and `NSWorkspace`, which need no permission |
| Window capture | the native look stays with off-screen renders and P3 |
| The pill panel in the driver | layer 5 covers Home and Settings; the pill stays with layers 4 and 6 |

## 9. The live job (slice 8)

`scripts/rig-live.sh`, run by a scheduled workflow once the owner has said yes.

- **The fixture app** (`rig/fixture/`, Swift, AppKit, about 150 lines): one window with a text
  field holding known text with a known selection, and a secure field. It appends a line to a
  log on each activation, deactivation, key-window change and text change. It can go full
  screen on a command-line flag. It is built by `swiftc` in the job; it is not part of any
  product.
- **Gestures:** `gate-391.sh` gains `--gestures scripted`: instead of asking the owner to hover,
  click and drag, a helper posts mouse events at the bubble's place (the gate log already gives
  it). The focus table and the drag table are parsed as today.
- **Checks and their names** are listed in `rig/live-checks.txt`; the job's last step compares
  the list with what ran (AC-23).
- **Thresholds for memory and CPU** are wide on a shared runner (idle memory under 130 MB, CPU
  under 2%): the job is there to catch a leak or a busy loop, not to hold the budget. The budget
  is held by layer 7 on a real Mac.
- **Approved captures** for the native look are made on the runner by the "approve images" job,
  with a third choice, `native`.
- **One retry** of the whole job on failure, with both results kept. A check that passes only on
  the retry is listed in the tracking issue as unreliable; twice in a week sends it to
  quarantine under the build-speed work's rule.
- **Red:** the workflow opens or updates one issue labelled `harness`, titled "Nightly rig is
  red", with the failing check names and the run link. Green closes it.

## 10. The ledger and the owner's steps (slice 3)

### 10.1 Tags

```
- **AC-7** Every test of `microphone.rs` ... `[check: the existing microphone tests]`
- **AC-6** ... `[needs a person: P1, one unattended run in the coordinator's slot]`
```

A check's name is matched against test names in the last reports for the commit: `cargo test`
or nextest output, the Swift test log, Playwright's and WebdriverIO's reports, and the live
job's check list. A name that matches nothing is "not run".

### 10.2 The ledger

`scripts/rig-ledger.sh specs/<n>-<slug>`:

```
AC-1  passed          replay::a_late_device_loses_its_start      ci run 123, 472fe20
AC-6  needs a person  P1                                         machine half: not applicable
AC-9  not run         budgets::the_days_of_645
```

Reports are read from a folder the CI jobs upload to and a local run writes to
(`target/rig-reports/`). The script is POSIX shell with `python3` for parsing, as
`gate-391.sh` is, and has its own test script with made-up reports, run in the `scripts` job.

### 10.3 A step

In a spec's `live-check.md`:

```
### Step 3
criterion: AC-18
reason: P3
machine: e2e::the_draft_opens_beside_hyper
do: With a mail thread open in Waiting, click Draft.
expect: "Reply to"
expect: "Save draft"
```

`scripts/rig-ledger.sh --steps specs/<n>-<slug> --build <commit>` prints the owner's list:

- a step is included only if `machine` passed on `<commit>`;
- each `expect` text must be found among the strings asserted by passing page or end-to-end
  tests for that commit (the tests' reports list their assertions' texts; for Playwright, the
  spec file is searched for the string in an `expect` of a test that passed);
- the list starts with the build, the count of steps and an estimate (one minute per step
  unless the step says otherwise).

Steps left out are printed for the coordinator with the reason. The three wrong steps of 0.2
would each have been stopped: the step that contradicted the spec expected a text no test
asserted; the step in the wrong place had no passing machine half at that place; the step for a
moved slice named a check that did not run on that build.

### 10.4 The verifier

The agent file is #670's. This spec gives it three commands (ledger, steps, budgets) and one
rule: its answer per criterion is the ledger's line, and it does not write steps in prose.

## 11. Failure modes

| What goes wrong | What happens |
| --- | --- |
| A runner image update changes font rendering | `pages-look` fails on a pull request that touched no page; the message names the image version and the "approve images" job |
| Homebrew cannot install the virtual device one night | the live job's audio checks are "not run", the job is red, the tracking issue says which step |
| The trace store is locked or mid-write | the report reads a snapshot; on a read error it exits 2 and the nightly writes "could not read", not red |
| The owner turns "Keep timing traces" off | the report says there is nothing to read; not red |
| The replay model is wrong | section 3.5: the model is corrected from a measurement; P1 stays |
| A test name is renamed and its tag is not | the ledger shows "not run" and exits non-zero |
| The plugin for the driver stops being maintained | layer 5 is one slice with pinned versions; layers 4 and 6 do not depend on it |
| A rig scenario points at a real data folder | `rig.rs` refuses a `data_dir` that is, or is inside, `HyperMe` or `HyperMe Dev` |

## 12. Budgets of the rig itself

| Thing | Limit |
| --- | --- |
| Replay suite (layer 2) | under 10 s |
| Budget report | under 10 s on a store of 10,000 traces |
| Nightly on the owner's Mac | under 90 s, no window, no sound, no network |
| Added to a pull request's wait by layer 4 on the Mac | under 10 minutes, in parallel with the Rust job |
| The app's release build | unchanged: no rig code, same size |
| Key-down on a real device after slice 1 | within the spread of the run before it |

## 13. Test plan

| Layer | Test file or job | Criteria |
| --- | --- | --- |
| 2 | `crates/hyperme-platform/src/microphone/` unit tests; `crates/hyperme-quality/tests/replay.rs` | AC-1 to AC-4, AC-7, AC-8 |
| 1 | `app/src-tauri/tests/release_build.rs` | AC-5 |
| 7 | `crates/hyperme-quality/tests/budgets.rs`; `scripts/test-budget-nightly.sh` | AC-9 to AC-13 |
| gate | `scripts/test-rig-ledger.sh`, `scripts/test-rig-guards.sh` | AC-14 to AC-16, AC-28 |
| 4 | job `pages-look`; `BubbleRenderTests`; the "approve images" job | AC-17 to AC-19 |
| probe | the probe workflow and its results file | AC-20 |
| 5 | `app/src-tauri` rig tests; `app/e2e/` | AC-21, AC-22 |
| 6 | `scripts/rig-live.sh`, `rig/live-checks.txt` | AC-23 to AC-26 |
