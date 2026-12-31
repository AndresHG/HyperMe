- **Beyond AC-28**, two tests for steps of `docs/results/0-3-1-hands-on-steps.md`, as the
  coordinator's verifier found them on the runner:
  - **M-14 proven for the test copy:** `e2e::restart_quits_a_test_copy` clicks Settings'
    "Restart HyperMe", and the test copy quits with status 0 and does not start again.
  - **M-9 proven with a stand-in model:** `e2e::a_typed_question_reaches_chat` types "Hyper, what
    is a leap year?". It reads the thread's question and title in the store, which must start
    with "what is a leap year" and not with "Hyper", as the step's own checks do. Chat must then
    show it. The real model stage is not in it: the cleanup stand-in answers fixed text.
  - **Not proven:**
    - M-1: the menu-bar menu is native;
    - M-3: it needs a mail connector in the scenario;
    - M-7, M-8 and M-10: they need a stand-in that answers with tool calls.

  What it would take is #953.
- **Every test reports once:** the tests are functions in `scripts/rig-e2e-lib.sh`. A run is red
  unless each listed test printed exactly one `ok` or `not ok`, and `e2e.yml` also requires one
  `ok` line per test from the report. `scripts/test-rig-e2e.sh` runs the tests offline against
  stand-ins, in the Rig scripts lint job, and checks four things:
  - a wait that times out fails;
  - each test against an app that shows nothing prints `not ok`;
  - a test needs every check it reads;
  - a run with a test missing, doubled or none at all is red.
# Design: the test rig

Companion to `spec.md`. Written against `master` at 472fe20. Code is cited by name; line numbers
move. Revised after the architect and critic passes (`spec.md` section 14).

## 1. Where each piece lives

```
crates/hyperme-platform/src/microphone/
  mod.rs        the capture policy over any backend (today's CpalMicrophone logic), Pipeline
  backend.rs    the seam: InputBackend, InputStream, Input, Format, StreamError
  cpal.rs       the cpal backend (today's choose, build, input_stream, real threads)
  replay.rs     ReplayBackend, the test clock, device models  cfg(any(test, feature = "replay"))
  clips.rs      generated clips and the word detector         cfg(any(test, feature = "replay"))
crates/hyperme-platform/src/trace_store.rs
                queries as functions over a connection; a read-only reader beside TraceStore
crates/hyperme-quality/src/
  replay.rs     gains a device source (--input-delay-ms)
  budgets.rs    the budget report (subcommand `budgets`)
  micstart.rs   real starts of a real input, numbers only (subcommand `mic-start`, AC-8)
app/src-tauri/
  Cargo.toml    feature `rig` (off by default; never in a release)
  src/rig.rs    scenario: folders, secret store, microphone, providers, keys  cfg(feature = "rig")
  rig/          the rig's Tauri config and capability file (outside `capabilities/`)
app/ui-tests/   as today
app/e2e/        the WebdriverIO suite (slice 7)
rig/fixture/    the fixture app for the live job (Swift, AppKit)   (slice 8)
rig/probe/      the probe's small programs                          (slice 5)
rig/live-checks.txt, rig/quarantine.txt
scripts/
  rig-ledger.sh, test-rig-ledger.sh           the ledger and the owner's steps
  budget-nightly.sh, test-budget-nightly.sh   the nightly on the owner's Mac
  sample-lib.sh                               footprint, CPU, helper processes (slice 2)
  gate-lib.sh                                 the focus log's parsing (slice 8a)
  rig-e2e.sh, rig-live.sh, test-rig-guards.sh
```

No new crate. The replay backend sits in `hyperme-platform` because the policy's own tests need
it, and a test-support crate that the platform crate depended on for its tests would be a cycle.
`hyperme-quality` already depends on `hyperme-platform` and `hyperme-core`, so the report and
the device source add no build.

## 2. The backend seam (slice 1)

### 2.1 Today

`CpalMicrophone` holds `Arc<Core>`; `Core` holds the event channel, the provider's rate, the
user's `Preference` and a `Mutex<State>` with the built stream and `recording`.

- `start`: under the lock, reuse a healthy stream on the first preference, else `choose` a
  device (which lists devices when there is a preference), reuse or `build`; set `reset`;
  `play_or_rebuild`; write the perf marks after the lock is released.
- `stop`: `pause` (or drop when the pause fails); write the first-buffer marks.
- `prepare(granted)`: build a paused stream on a short-lived thread at launch, under the lock,
  so a key-down meanwhile waits for it and reuses it.
- `rescue`: the stream's error callback starts a thread; it moves capture to the next choice,
  up to six tries with a 50 ms sleep between them.
- `Pipeline::push(&[f32])` is called from the audio callback: mix to mono, resample, frame, send
  `Event::Audio` with `try_send`. It takes no lock and never blocks.
- `cpal` is called from `choose`, `build`, `input_stream`, `device_name`, `warm_up`,
  `microphones`, and through `Built.stream` (`play`, `pause`).

### 2.2 The seam

A sketch. The implementer may change names and signatures; the boundary is what is fixed.

```rust
/// One input the system offers. `device` is the backend's own handle: the policy passes it
/// back and never looks inside, so opening needs no second search of the device list.
pub struct Input<D> { pub name: String, pub device: D }

pub struct Format { pub rate: u32, pub channels: u16 }

/// Why a stream's error callback fired.
pub enum StreamError {
    Passing,   // log it; the stream goes on
    Lost,      // the stream is dead, the device is still there: open it again
    Gone,      // the device went away: move to the next choice
}

/// The kind of an input. Never a device's name.
pub enum InputKind { BuiltIn, Bluetooth, Usb, Virtual, Other }

/// What the capture policy needs from the system's audio input.
pub trait InputBackend: Send + Sync + 'static {
    type Device: Clone + Send;
    type Stream: InputStream;

    fn inputs(&self) -> Vec<Input<Self::Device>>;
    fn default_input(&self) -> Option<Input<Self::Device>>;
    /// Whether two handles are the same device, for "the choice changed".
    fn same(&self, a: &Self::Device, b: &Self::Device) -> bool;
    /// Read before a stream is opened: the Pipeline is built from it.
    fn format(&self, device: &Self::Device) -> Result<Format, String>;
    /// The kind of `device`, from the backend's cache. Never asks the system: `None` when
    /// the kind has not been learnt yet.
    fn kind(&self, device: &Self::Device) -> Option<InputKind>;
    /// Asks the system for the kind of `device` and keeps it. Called off key-down only.
    fn learn(&self, device: &Self::Device);
    /// Opens `device`, paused. `on_audio` gets interleaved f32 samples on the audio thread.
    fn open(
        &self,
        device: &Self::Device,
        on_audio: Box<dyn FnMut(&[f32]) + Send>,
        on_error: Box<dyn FnMut(StreamError) + Send>,
    ) -> Result<Self::Stream, String>;

    /// The clock the perf marks and the first-buffer times use.
    fn now_ns(&self) -> u64;
    /// Runs a short job off the caller's thread (`prepare`, `rescue`).
    fn spawn(&self, name: &'static str, job: Box<dyn FnOnce() + Send>);
    /// Waits between rescue tries.
    fn sleep(&self, d: Duration);
}

pub trait InputStream: Send {
    fn play(&self) -> Result<(), String>;
    fn pause(&self) -> Result<(), String>;
}
```

- **Above the seam (the policy):** `State`, `start`, `stop`, `prepare`, `rescue`,
  `play_or_rebuild`, the reuse rules, `Preference` and `pick`, `Shared`'s flags, `Pipeline`, the
  perf marks. Anything a fix for #645 adds belongs here: audio kept from another input while the
  chosen one starts, a stream kept running, a change of which input is chosen.
- **Below the seam (a backend):** finding devices, the default, formats, building a stream,
  converting sample types to f32, the stream's `play` and `pause`, sorting an error into the
  three kinds (today's `needs_rebuild` and the "gone" test), starting a thread, sleeping.
- `Playable` goes away: `play_or_rebuild` takes an `InputStream`. Its three tests keep their
  fake stream.
- `CpalMicrophone` stays the name the app uses: a type alias for the policy over the `cpal`
  backend, with `new`, `with_preference` and `prepare` as now. `app/src-tauri/src` does not
  change in slice 1. `warm_up` and `microphones` stay free functions over the `cpal` backend.
- The `cpal` backend's `spawn` is `std::thread::Builder` with the thread names used today; its
  `sleep` is `std::thread::sleep`; its `now_ns` is `perf_marks::uptime_ns`.
- **The kind of input** is part of the seam from slice 1, because the fix for #645 must decide
  by it at the moment of a start. `cpal` 0.18 does not give it; the `cpal` backend's `learn`
  reads Core Audio's transport type through `objc2-core-audio`, which the platform crate
  already depends on, and keeps the answer per device. On macOS `cpal`'s device id is the
  device's UID, so `learn` first turns it into a Core Audio device. Whether the crate's enabled
  features give both calls is slice 1's first thing to confirm; it was not checked for this
  spec. `kind` only looks in the cache.
- **Where `learn` is called, and under which lock.** Never in `start`, prepared or not.
  `prepare` calls it for the input it prepared, after it has released the state lock. `stop`
  reads the built stream's device under the lock it already holds; only if `kind` is `None` for
  that device does it `spawn` a job, and the job calls `learn` holding no lock. So a device is
  asked about once, and nothing is added to key-down or to the engine's thread at key-up. The
  backend's own cache lock is never held across the system call. The input learnt is the one
  the stream was built on, which with a preference set is not the system's default. An input
  first seen at key-down has no kind at that start, and the policy does with it what it does
  today. In slice 1 nothing decides by kind.

### 2.3 Cost on the real path

The audio callback already calls `Pipeline::push` once per device buffer. With the seam it does
so through one boxed closure: one indirect call per buffer, about every 10 ms. `start` makes the
same calls in the same order, and the device handle is kept so nothing is looked up twice. AC-7
measures it with the marks that exist (`mic start`, `mic play`, `mic started`, `first sample`).

### 2.4 Risks of the refactor

| Risk | Guard |
| --- | --- |
| A lock is now held across a backend call that was outside it, or the reverse | The diff keeps each lock's scope; two reviews are told this is the costly failure |
| The audio callback comes to take the policy lock | It must not: on a real device it would stall the audio thread. On the test clock it deadlocks at once, by design, because buffers are delivered on the test's thread |
| The error callback's `Weak<Core>` changes and a stream outlives the microphone | A replay test: after the microphone is dropped, the backend holds no stream and no job |
| `prepare` races a key-down differently | AC-3 covers both orders of a launch-time build and a `start`. A `start` in the middle of the build is not testable on the test clock (3.2); the lock's scope in the diff and the two reviews hold it |
| Sample conversion moves and changes level | The Pipeline tests are unchanged (AC-9); a replay test compares delivered samples with the clip |
| Learning the kind adds a system call or a lock somewhere on the way to a start | AC-2 and AC-3: on the replay backend `learn` costs time and is counted; `start` makes none, prepared or not. The call after `stop` runs as a job that holds no lock; the reviews check the lock's scope in the diff |
| The three error kinds are sorted differently from today | `only_lasting_stream_errors_force_a_rebuild` is kept and extended to the third kind |

## 3. The replay backend

### 3.1 Model

```
Scenario
  air: Clip                      mono f32 at 48 kHz, a function of time since key-down
  inputs: [Device]               each hears the same air
  default: name, and changes of default at set times
  list_takes: Duration           the cost of `inputs()` (5 ms)
Device
  name, format (rate, channels), buffer (frames per callback)
  kind: InputKind                what `learn` finds
  learn_takes: Duration          the cost of `learn` (2 ms until slice 1 measures it)
  open_takes: Duration           the cost of `open` (95 ms)
  play_blocks: Duration          time `play` takes before it returns
  silent_after_play: Duration    after `play` returns, no callback for this long; that air is lost
  zeros_after_play: Duration     after `play` returns, callbacks carry zeros for this long
  play_fails: u32                the first n calls to `play` fail
  gaps: [(at, length)]           no callbacks in these stretches; that air is lost
  gone_at: Option<Duration>      the error callback fires with `Gone`; no more audio
```

A device that is playing and past its silence delivers, for each buffer period that has passed,
the air of that period, resampled to its rate and copied to its channels. Two devices playing at
once deliver the same air independently, so a fix that listens to a second input while the first
one starts is exercised honestly. The backend counts calls to `open`, `inputs` and `learn`, for
AC-2 and AC-3.

The costs come from our own measurements: opening a stream 90 to 100 ms (#441, the comment on
`prepare`), listing devices 2 to 8 ms (`docs/results/2026-11-27-mic-choice-cost.md`), `play` on
the built-in microphone 42 to 66 ms (`docs/results/2026-12-04-keydown-breakdown.md`). The cold
first query of the default device (89 ms, which `warm_up` moves off key-down) is not modelled.

### 3.2 The clock

**Test clock (default).** One thread, the test's. Nothing moves by itself.

- `open`, `inputs`, `play` and `sleep` each add their cost to the clock and return. They deliver
  nothing.
- `spawn` puts the job in a queue.
- `advance(d)` moves time forward in steps of the smallest buffer period. At each step it first
  runs every queued job to its end, in the order they were queued, then delivers the buffers
  that are due, in time order. A job that calls `sleep` moves the clock; buffers that fell due
  meanwhile are delivered at the next step.
- An error callback that calls `spawn` (the rescue) therefore runs at the next step, always at
  the same point. No real thread, no real sleep, no condition to wait on: two runs are identical
  (AC-5), and a rescue that waits cannot deadlock against the test.

The policy calls the backend while holding its own lock (`start` holds it across `open` and
`play`). That is safe on the test clock because those calls only add to the clock; nothing is
delivered until `advance`, which the test calls with the lock free.

**Real-time clock (rig builds, slice 6).** Jobs run on real threads and one thread delivers
buffers at wall-clock pace. Used when the whole app runs with a replay microphone on a runner.

### 3.3 Clips and the detector

- `Clip::words(&[(word, start_ms, length_ms)])`: each word is a sine of its own pitch (eight
  pitches between 400 and 1800 Hz, far enough apart to tell at 24 kHz), amplitude 0.5, with 10 ms
  raised-cosine edges. Under everything the room: quiet noise, at most 0.01, made from hashed
  values at 4000 a second joined by a smooth curve, so every run hears the same room. Quiet air
  is then never a run of zeros, and no stretch of air sounds like another at any shift of a
  millisecond or more (#702; this replaced a steady 150 Hz tone, which looked the same at every
  moment, and then quiet tones near odd multiples of 100 Hz, which nearly repeated every 10 ms).
- `heard(pcm, rate) -> Vec<Heard { word, from_ms, to_ms }>`: energy at each word's pitch per
  20 ms frame (Goertzel), a word counted where its pitch holds most of the frame's energy.
- `lost_lead(pcm, rate, clip) -> Duration`: how much air from key-down is missing at the start
  of what was delivered. Leading buffers of zeros count as missing. The delivered audio is placed
  on the air's timeline by its first word edge.
- `repeats(pcm, rate, clip)`: air that arrives twice or out of order (a fix that joins two
  inputs must not double a stretch or send it late). Each 10 ms block of delivered audio is
  placed on the air's timeline by comparing it sample by sample with the clip, after a 5 ms comb
  (`x[n] - x[n - rate / 200]`) on both sides that cancels every word's pitch (all multiples of
  200 Hz), so the room places a block even inside a word. A block fits where its error is under
  a share of the room's energy there, not the air's, so a word's edge cannot loosen the match.
  Then, between each two stretches, every sample is given to the first, to neither (zeros, and
  the few samples where the two meet) or to the second, where the errors add up least, so a
  join is found to the sample. A stretch counts for the part of it at or before air already
  delivered (#702). Its floor: without a resampler, a stretch within 2 ms (5 ms short when it
  starts at key-down, the comb's delay), a shift of 3 samples or less is one stretch, and a
  piece under 10 ms between two stretches is not seen (of two swapped, the shorter counts);
  through a resampler, a repeat within about 30 ms of a word's edge may be missed or
  undercounted by up to 30 ms, and at 44.1 kHz (not a multiple of 200 Hz) no block inside a
  word is placed. The device models run at 16 and 48 kHz.

The four named clips and the device models are in `spec.md` section 7.2.

### 3.4 Two levels of test

1. **Policy level** (`hyperme-platform`, unit tests beside the policy): the policy over a
   `ReplayBackend`, frames read from the event channel. All timing is on the backend's clock:
   the lost lead, and the time from `start` to the first frame sent. AC-1 to AC-5, the risks of
   2.4, and every existing behaviour that had no test for want of a device: reuse on the first
   preference, a rebuild when the chosen device changes, the rescue, `prepare` without
   permission.
2. **Engine level** (`hyperme-quality`, `tests/replay.rs`): the app's `Engine` with the quality
   harness's stand-in providers, fed by the policy over a `ReplayBackend`. It asserts only what
   the speech session received (the stand-in keeps the audio): the same words as at policy
   level. This covers the engine's own buffer of audio that arrives before the speech session
   opens. It asserts no timing: the engine's trace runs on tokio's paused clock, which cannot
   move while `mic.start()` runs, so a `mic_start` read there would be too small. The span
   itself is already covered by `crates/hyperme-core/tests/trace.rs`.

   The helper drives both clocks from one loop: before each `advance` step of the device it
   moves tokio's clock by the same amount, so frames reach the engine in order.

### 3.5 What slice 1 hands to #645

- The seam, with the policy unchanged, and the kind of the chosen input known at a start.
- `replay::late_start_first_words`, which passes and states today's loss, for three shapes.
- The helpers `heard`, `lost_lead`, `repeats`, and the counts of opens and lists.
- A place for the measured model: the `bluetooth` model's constants, each with the results file
  it came from, and AC-8's measurement of the shape.

The order for the one thread that writes the audio code: slice 0 measures the real headset's shape
(AC-8); the fix is designed from that shape; slice 1 lands the seam and corrects the model's
constants from the measurement; the fix changes the pinned test, under the same name, to #645's
first criterion and sees it fail, is made above the seam, and sees it pass. If the owner chooses a
fix that does not recover audio (for example, showing "listening" only once audio flows), #645's
criterion changes with that choice; the rig reports the words heard either way.

### 3.6 Measuring a real headset (AC-8)

The marks that exist do not show the shape of a late start. `perf_taps` holds each press for
100 ms, so with a start 200 to 450 ms late the stream stops before a buffer arrives; and
`Pipeline::push` stamps `first sample` on the first callback whatever it holds, so buffers of
zeros look like a healthy start. Holding longer in the app would open a speech session with the
room's audio, which a measurement must not do.

Slice 0 therefore adds `hyperme-quality mic-start`: the capture code and nothing else. It uses
`CpalMicrophone` through the `Microphone` trait and its event channel, as the app does, so it
runs on today's code before slice 1 and unchanged after it. No engine, no provider, no window,
no file of audio. macOS only: the marks are written only there.

```
HYPERME_PERF_LOG=<temporary file> \
  hyperme-quality mic-start --input <name> --starts 20 --hold-ms 1500 --pause-s 3
```

- **One microphone per round,** built once with the preference naming the input, and
  `prepare(true)` before the first start: later starts then reuse a paused stream, which is
  what the app does and what must be measured.
- **The marks.** The capture code writes `mic start`, `mic play`, `mic started` and, in `stop`,
  `first sample` to the file named by `HYPERME_PERF_LOG`, which it reads once at its first
  mark. The variable is therefore set by whoever starts the tool, not by the tool (setting it
  in the process would need `unsafe`, which the workspace denies). After each `stop` the tool
  reads the new lines and takes each time from `mic start`. A missing `first sample` is
  printed as "none". The file is deleted at the end.
- **The first sound.** The tool reads the frames from the event channel, off the audio thread,
  and notes with `perf_marks::uptime_ns` when the first frame that is not all zeros arrives.
  Nothing in `Pipeline::push` changes.
- **The pause** is from one stop to the next start, since the question is how long the headset
  stays ready after a stop.
- **Quiet is not zeros.** The resampler rounds samples to whole numbers, so sound below about
  -90 dBFS arrives as exact zeros, and a headset that suppresses noise can be that quiet in a
  quiet room. A microphone the system has not allowed delivers only zeros too. So a steady
  sound plays in the room for the whole run, from another device or the Mac's own speakers
  (music or a video is fine; it is not kept). A start with no non-zero frame within its hold is
  printed as "no sound", never as a shape. The run is void, and done again, if any start on
  the built-in microphone has no sound, or more than one start in ten on the headset.

From the four numbers the shape follows: `play` returning late is "blocks"; `play` returning
early and the first sample late is "silent"; the first sample early and the first sound late is
"zeros".

One run of AC-8 is four rounds: with the headset, 20 starts with a 3 s pause, 10 with 30 s and
5 with 90 s (about 14 minutes), which shows after how long a pause the late start comes back;
then 20 starts on the built-in microphone (one minute). `--input` picks the input by name
through the preference the policy already has; the results file says "the headset" and
"built-in", never a name.

**Who runs it and what it needs.** The 0.2 coordinator's thread writes the tool and runs it, in
the slot the General Coordinator gives it. From the owner it needs about 15 minutes with his
headset connected as he normally uses it and something playing aloud in the room, in which he
does not dictate or take a call. Sound he is playing through the headset drops in quality while
a start is held, as it does in a call, and macOS shows its microphone mark. The tool is started
from a terminal or from Claude Code, so if macOS asks, it asks whether that app may use the
microphone, and a yes stays with that app. That prompt is his to answer, which is why AC-8 is
P1 and not M.

## 4. The budget report

### 4.1 Command and reader

```
hyperme-quality budgets --db <history.sqlite3> [--days 7] [--require <measure>]...
                        [--sample-pid <pid>] [--json <file>] [--out <file>]
```

- **A reader that cannot write.** `TraceStore::open` sets the journal mode, creates the schema,
  may add a column, starts a writer thread and runs retention; every reader method opens another
  such connection. The report must use none of that. Slice 2 turns the store's queries into
  functions over a `&Connection` and adds `TraceReader::open_read_only(path)`, which opens with
  `SQLITE_OPEN_READ_ONLY` and offers only those functions. `TraceStore` calls the same functions,
  so Diagnostics and the report run one set of queries.
- **A store in use.** The store is in WAL mode. A read-only connection reads a snapshot while
  the app writes. When no other connection is open and the store's `-shm` file is missing,
  SQLite needs to create it beside the store to read a WAL database; that file holds no data and
  the app makes the same one whenever it runs. AC-16 covers both cases and asserts on the main
  file's bytes and the row counts. If the reader cannot open, it exits 2; it never falls back to
  a mode that can write, and it never copies the store, which also holds dictation texts.
- **Queries.** Those of `stage_percentiles` and `traces_since`, `diagnostics::compute` for
  release to text, and the two of `measure-commands.sh` and `measure-questions.sh` moved into
  Rust. The report's filters are stated in its output where they differ from the Diagnostics
  view (dictation traces only; dictations released before any audio counted in key-down).
- Exit code: 0 green, 1 red, 2 could not read. `--json` writes the machine-readable result.
  `--require <measure>` makes "too few" for that measure count as failed (the live job).

### 4.2 Measures

| Measure | Query | Notes |
| --- | --- | --- |
| Key-down to recording | duration of `mic_start` for traces of kind `dictation` | The span starts at the engine's `dictate`, under 1 ms after the key event on the owner's Mac, and ends when the engine handles the first 20 ms frame. A span marked `no_audio` ran until key release without a frame: it is counted with that length, and shown as its own count too |
| Release to cleaned text | start of `insert` less end of `capture`, outcomes `pasted` and `copied` | as the timing log's `total_ms` |
| Release to card | trace duration less end of `capture`, outcome `acted` | as `measure-commands.sh` |
| Release to first word | `first_token` of the `answer` span of a `question` trace, joined to its dictation | as `measure-questions.sh` |
| Release to replaced | end of `insert` less end of `capture`, dictations with `edit_read` set | as `measure-voice-edits.sh`, from the trace instead of the timing log |
| Counts | dictations by outcome; share of `failed` | context, not a budget |

Each as count, median and 90th percentile and, for key-down, the share over 150 ms; per day and
for the last 7 days. Percentiles by nearest rank, as the code that exists.

### 4.3 Red, too few, not measured

The thresholds are data in one table in `budgets.rs`, each row with the spec and criterion it
comes from and the results file that justified it.

- **Red:** over threshold with enough rows. The result names the measure, the value, the
  threshold and the first day in the window that alone would have been red.
- **Too few:** fewer rows than the minimum. Not red, unless `--require` names the measure.
- **Not measured:** no rows for the measure while the window holds at least 20 dictation traces.
  Red.

How key-down's measure relates to the budget: the budget and spec 25 AC-2 are about the first
sample (median under 50 ms, 90th under 80 ms). `mic_start` ends up to one 20 ms frame later.
The owner's built-in microphone reaches its first sample at about 58 ms at the median, so a
normal day's median in this measure is about 70 ms. The 30-day table (AC-11) shows the real
spread; the thresholds are set above a normal day and below the days of #645.

### 4.4 The kind of input (slice 2b)

The trace did not say which kind of input a dictation used, so a Bluetooth day and a built-in
day could not be told apart. The seam knows the kind since slice 1 (2.2). Slice 2b writes it to the
dictation's trace as a declared field, one of `built_in`, `bluetooth`, `usb`, `virtual`,
`other`, or `unknown` when the input was first seen at that key-down, and never a device's name.
The report gains key-down per kind. **The field is built** (#1224): `input` on the `mic_start`
span, read when the first frame arrives, so it is the microphone that recorded; a display's
microphone is `usb`. The report per kind is left. It lands after #645's fix, by the same thread, so two
threads are never in the dictation path at once. Without it the report still turns red; it only
cannot say why.

### 4.5 The nightly on the owner's Mac

`scripts/budget-nightly.sh`, installed as a launchd job the way the cleaning job is
(`docs/CLEANUP.md`), after the owner's yes to Q-2:

1. Finds the installed app's store: `~/Library/Application Support/HyperMe/history/history.sqlite3`.
   If it is not there, writes "no store" and ends.
2. If a process is running from `~/Applications/HyperMe.app`, takes its pid and its WebKit
   helpers (by responsible process, from `sample-lib.sh`) and samples `footprint` once and CPU
   time over 60 s. It sends the process nothing.
3. Runs `hyperme-quality budgets` from a release build of the tool kept outside any worktree
   (`~/Library/Application Support/HyperMe Dev/tools/`, replaced when the coordinator updates
   it), so no build runs at night.
4. Writes `~/Library/Logs/HyperMe/budgets/<date>.md` and `latest.json`. Keeps 60 days.

`scripts/sample-lib.sh` is the sampling `measure-idle.sh` does today (footprint per process,
CPU time, the search for helper processes), moved into one file that `measure-idle.sh` and the
nightly both source. `measure-idle.sh` behaves as before.

It opens nothing and shows nothing. launchd runs a job that was missed while the Mac slept when
it wakes. `budget-nightly.sh --check` is what the coordinator runs at the start of its day: red
when `latest.json` is red or older than 36 hours.

"Keep timing traces" off means no store to read; the report says so and is not red.

The script's test (`test-budget-nightly.sh`) runs in the Mac job, where `footprint` exists and
the tool is built, against a stand-in store and a stand-in process.

## 5. The look

### 5.1 Pages

- `app/ui-tests/playwright.config.mjs` stays. The `pages` job on Linux keeps running behaviour
  only: Linux draws fonts differently and must not hold images.
- A new job `pages-look` on `macos-26` (the label is pinned; `macos-latest` moves) runs
  `npm test`, with comparison. The Playwright WebKit build is cached by version, as on Linux.
- First run: the 112 images as they are. If they pass, nothing is remade. If they fail, the
  "approve images" job makes them again on the runner and the design gate reads the sheet: the
  remade images must show no change a person can see.
- The comparison (amended 11 December 2026, T-5): Playwright's `ssim-cie94` comparator at 0
  differing pixels, set in `app/ui-tests/playwright.config.mjs`. The pixelmatch threshold before
  (0.2%) let a 2-point change of a card's corner radius through on every image, since pixelmatch
  skips anti-aliased pixels. Renders on one machine are byte for byte the same run to run, so 0
  holds on the runner; images from another Mac differ by up to 0.54% and are not compared
  ([results](../../docs/results/2026-12-11-look-on-runner.md)).
- From then on a developer's Mac is not a source of approved images; `npm run update` stays for
  looking at a change locally, and its output is not committed.
- The job prints the runner image's version next to any failure. When a pull request that
  touches nothing under `app/web` or `app/ui-tests` fails the comparison, the message says the
  runner image changed and names the "approve images" job.

### 5.2 The "approve images" job

`workflow_dispatch` on a branch, with a choice of `pages`, `bubble`, `native` (from slice 8) or
all:

1. Runs `npm run update` and/or `HYPER_RECORD=1 swift test --filter RenderTests`.
2. Builds one HTML sheet: for each image that changed, the old one, the new one and the
   difference, light and dark side by side.
3. Uploads the images and the sheet as artifacts. It has read permission only and commits
   nothing.

The thread downloads the artifact (`gh run download`), commits the images to its pull request
and links the sheet. The design gate reads the sheet; the owner sees it only when the gate
passes a taste question to him (P3).

### 5.3 The bubble

- `BubbleRenderTests` has eight cases today: rest, listening, working, done, error, sheet-open,
  sheet-below, waiting. Slice 4 adds the label shown, hover, and hands-free, each light and dark.
  `HyperRenderTests` already covers Hyper's own states at 72 and 96 pt.
- `HYPER_RENDER_OUT` is set in CI and the folder uploaded as the run's sheet.
- Which renders ran: all renders run inside a few XCTest methods, and XCTest reports methods,
  not renders. A count would not do either: four of Hyper's cases (`sameAs`) compare against
  another case's file, so today 124 renders compare against 108 files, and cases could be
  deleted while a count against the files still passed. Instead each render prints one line,
  its own name and the reference it compared with, and a job step checks two things: every
  file in `Tests/HyperReferences/` was compared by at least one render, and the list of render
  names equals `Tests/HyperReferences/renders.txt`, a list kept in the repository. Deleting a
  case then needs an edit to that list, which the pull request shows.
- In recording mode every comparison is skipped (the tests `continue` after writing). The
  comparison job fails at once when `HYPER_RECORD` is set.
- What off-screen renders cannot show (the window's shadow, the label panel's place, the pill
  panel beside the bubble) is captured in layer 6.

## 6. The rig build (slice 6)

Feature `rig` on `hyperme-app`, off by default, turning on `hyperme-platform/replay`. With it,
and only when `HYPERME_RIG=<scenario.toml>` is set, `runtime::wire` reads a scenario:

```toml
data_dir = "/tmp/rig-123/data"     # config, history, traces
logs_dir = "/tmp/rig-123/logs"     # timing log, warnings, crash files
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

- **Where it may run:** the scenario loader stops the app with a message unless
  `GITHUB_ACTIONS` is `true` and `RUNNER_ENVIRONMENT` is `github-hosted` (AC-27). A rig build
  with a scenario opens windows; it must not be startable on the owner's Mac by setting one
  variable.
- **Folders:** today every test copy shares `HyperMe Dev`, and the timing and warnings logs go
  to `~/Library/Logs/HyperMe` whatever the data folder is. A scenario gives both. `rig.rs`
  refuses a folder that is, or is inside, `HyperMe` or `HyperMe Dev` under Application Support
  or `HyperMe` under Logs (AC-26).
- **Secrets:** a test copy reads the real keychain read-only, in `wire` and in about a dozen
  other places. In a scenario the secret store is `hyperme_core::secrets::MemorySecretStore`,
  empty, wrapped to count reads that would have gone to the keychain; the test asserts zero.
- **Providers:** scripted speech and cleanup implementing the provider traits in-process, a few
  dozen lines each in `rig.rs`. No server and no key.
- **Keys:** `perf_taps` generalised: it already sends key events on the event tap's channel on a
  timer. The scenario gives the times. On a hosted runner a key posted at the HID level also
  reaches a session event tap like the hotkey's (the probe, section 8.1), so the live job may
  post real key events instead and pass through the tap itself.
- **The focus log:** `gate391.rs` logs `hm_bubble_focus` after each bubble event. Under the
  feature `gate391` it also sends hotkey presses to a dead channel and makes clicks do nothing,
  so the owner's own copy keeps working beside the gate. The live job needs the log without
  those two switches. The logging moves to a small module both features use; the two switches
  stay under `gate391` only.
- **Never in a release:** `bundle-macos.sh` and `release-macos.sh` build with
  `-p hyperme-app` and do not pass the feature. `tests/release_build.rs` asserts that. The CI
  step that checks the release tree changes to `cargo tree -p hyperme-app -e features` with the
  release features, which shows features where the present `-e normal` does not, and fails on
  `rig`, `replay` or `tauri-plugin-wdio`. A last check lists the release binary's symbols for
  the rig and replay modules (AC-6).
- **A harmless side effect, stated:** in a workspace-wide `cargo test`, `hyperme-quality`'s use
  of `hyperme-platform/replay` turns that feature on for the app's test build too. The replay
  code is then compiled and not reachable: only `rig.rs` constructs it. Release builds are per
  package and are not affected.
- With the feature on and no `HYPERME_RIG`, the app behaves as any test copy.
- Slice 6 does not need slice 1: until the replay backend has merged, a scenario's microphone
  source can only be `system`.

### 6.1 As built (slice 6, T-6)

Where the build differs from the plan above, and why:

- **Providers are the app's own clients on loopback stand-ins**, not trait implementations in
  `rig.rs`. The app's engine takes the concrete `any::Speech` and `any::Cleanup`, so in-process
  stand-ins would need a variant in `hyperme-providers/src/any.rs`, a `provider` file: R-4
  (`scripts/version-gate.sh`) would then ask for a paid provider check before the next release
  candidate, for a test-only change. Instead the rig writes two providers into the scenario's
  first `config.toml` (`rig-speech`, Speechmatics' protocol on `ws://127.0.0.1:<port>/v2`;
  `rig-cleanup`, OpenAI chat completions on `http://127.0.0.1:<port>/v1`, also every task's
  model), both `key_required = false`, chosen through the same edits Settings makes. The
  stand-ins answer with the scenario's words, so the run goes through the real provider code
  with no key and no network beyond loopback, and no provider file changes. A restart within a
  run finds the ports in that config.
- **The keychain in memory** is `KeychainStore::in_memory` in `hyperme-platform` (feature `rig`),
  one store shared by the provider and connector keychains, with a count of every call to the
  real Keychain (`keychain_calls`). The two places that make keychain stores
  (`settings::provider_keychain_for`, `connectors::connector_keychain`) return it under a
  scenario. `scripts/rig-sealed.sh` reads the count from the cleanup stand-in
  (`GET /rig/keychain-calls`) at the end of a real run.
- **The guard** checks, besides the two variables, a macOS runner image and the login user
  `runner` read with `id -un`, as `rig/probe/guard.sh` does; the scripts source that guard.
- **Deferred to the slice that uses them:** the replay microphone (`source = "replay"`, the live
  job, slice 8), the shared focus log (slice 8, its first user), and `tauri-plugin-wdio` in the
  release tree check (slice 7, which adds the plugin; done there, 7.1). The feature `rig` therefore does not turn
  on `hyperme-platform/replay` yet.
- **A real run, not only unit tests, backs AC-26:** the workflow `rig-build.yml` (a file of its
  own; `ci.yml` has one writer) builds the rig build on `macos-26`, runs
  `scripts/test-rig-guards.sh` against it, and runs `scripts/rig-sealed.sh`: one scripted press
  dictates into History, the real folders are compared before and after, and the Keychain count
  is zero. "The real folders" there are the installed and dev apps' data and log folders and,
  under their two bundle identifiers, what macOS and WebKit keep per app: `~/Library/WebKit`,
  `Caches`, `HTTPStorages` and `Preferences`. A rig build run from `target/` has no bundle;
  anything WebKit keeps for it under its executable's name is the rig's own, on a fresh runner.

## 7. End to end (slice 7)

- WebdriverIO with `@wdio/tauri-service`, `driverProvider: 'embedded'`. The two Rust plugins are
  optional dependencies behind `rig`, registered only then. The frontend's `@wdio/tauri-plugin`
  import is included by Vite only when `HYPERME_RIG_PAGES` is set, as the gallery page is
  included only with `HYPERME_GALLERY`.
- `withGlobalTauri` is already on in the shipped `tauri.conf.json`; nothing changes there. The
  two capability permissions the plugins need go in `app/src-tauri/rig/capability.json`, named
  by a second Tauri config merged for rig builds. It must not sit in `capabilities/`: every file
  in that folder is included in every build.
- `deny.toml` checks licences with all features on, so everything the two plugins bring in is
  checked from the pull request that adds them. Whether that passes is a probe question. A
  licence outside the allowed list goes to the owner before the slice continues.
- The suite starts the rig build with a scenario. `scripts/rig-e2e.sh` has the same guard as the
  scenario loader.
- First tests (AC-28): Home opens once; a setting changed in the page is in the scenario's
  `config.toml`; a scripted dictation appears in History; closing and opening Home leaves one
  window. Each test names its actions as steps and records the texts it asserts (section 10.3).
- Known limits, from the plugin's own documentation: a click is one synthetic `click` event (no
  pointer or mouse events), and keys are emulated. Hover, drag and anything native are not
  tested here.
- The plugin's repository states a newer Rust than this workspace's minimum on its main branch;
  the 1.5 line is what the probe builds. 1.5.1 built on the stable toolchain and states Rust
  1.77, under the workspace's 1.90; `tauri-plugin-wdio-webdriver` 2.0.0-next.1 states 1.92, over
  it, so the 2.0 line waits until the workspace's minimum moves (section 8.1).
- The probe drove the embedded server with curl through the W3C endpoints, without Node; slice 7
  may keep WebdriverIO for its runner and reports, or do the same.
- Settings is a sheet inside Home's page, not a window: the driver reaches it in `home`, as
  the probe did with `.settings`.
- Versions are pinned exactly, as `swift-rs` is.

### 7.1 As built (slice 7, T-6)

Where the build differs from the plan above, and why:

- **curl over the W3C endpoints, not WebdriverIO** (allowed above). `scripts/rig-e2e.sh` talks to
  the embedded server as `rig/probe/run-driver.sh` did, so there is no `app/e2e/`, no Node
  package and no `@wdio/tauri-plugin` import in the pages (`vite.config.ts` is unchanged): the
  W3C `execute/sync` call reaches each page without it. Its report is TAP with `# e2e` as its
  first line, so the ledger names its tests `e2e::home_opens_once` and so on, as section 10's
  table asks.
- **The driver runs only under a scenario.** `tauri-plugin-wdio-webdriver` starts its server in
  its own setup and needs no capability for `execute/sync`, so a capability is not the boundary:
  `main.rs` registers the two plugins only when `rig::driver_on()`, that is, once `head` has
  accepted a scenario, which it does only on a hosted runner. A rig build started without one
  is a test copy with no driver (`rig::tests::the_driver_needs_a_scenario`; review 1 of PR 934).
- **The capability** is `app/src-tauri/rig/tauri.rig.json`, the probe's file, passed as
  `TAURI_CONFIG` to the e2e build only. The suite needs none of `wdio:*` today; the file stays
  because it is the configuration the probe proved; a build without it has not been tried.
  A capability list there replaces the one built from `capabilities/`, so it names every file
  there; `rig::tests::the_rig_config_keeps_every_capability`
  holds that, and that no shipped capability grants the driver.
- **How the suite acts:** it calls the app's own Tauri commands from the pill's page
  (`sheet_review` to open Home or History, `sheet_ask` for the box, `sheet_pop_out` for a Chat
  thread), `window.openSettings`, a `change` event on Privacy's selects, and `click()` on the
  Settings banner's Restart button. Home is closed with the W3C close-window call, which runs the
  window's own close; `home_opens_once` fails if that leaves it open. It sends its two opens at
  once and counts every window against the count before Home, so a second window under any label
  is seen. The scripted press comes at 20 s, before any window is opened.
- **Beyond AC-28**, two tests for steps of `docs/results/0-3-1-hands-on-steps.md`:
  `e2e::a_typed_question_reaches_chat` (M-9: "Hyper, what is a leap year?" typed reaches a Chat
  thread without the name) and `e2e::restart_quits_a_test_copy` (M-14: Settings' "Restart
  HyperMe" quits a test copy, which does not start again). The other `[mac]` steps that passed by
  hand on 11 December are not proven here: M-1 is the menu-bar menu, native, out of the driver's
  reach; M-3 needs a connected mail account with a tool turned off; M-7, M-8 and M-10 need the
  Commands model to answer with tool calls, and the cleanup stand-in answers text only.
- **Never in a release:** `release_build::no_rig_in_a_release` also fails when
  `tauri-plugin-wdio` is among the crates of a release build, and `scripts/release-symbols.sh`
  fails on its symbols.

## 8. The probe (slice 5)

One workflow, `workflow_dispatch` only, on `macos-26`. It builds small test programs, not the
app, except for the last four questions. Each answer goes to
`docs/results/<date>-rig-probe.md` as yes, no or partly, with the command and its output.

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
| Do the driver's plugins build on our toolchain and pass `cargo deny`? | a branch with the two plugins behind a feature |
| Does the driver reach Home, Settings and the pill panel? | that build, three window labels |
| How long does such a build take, cold and warm? | the job's own times |
| How much does the footprint of two identical idle runs differ? | the same binary twice, `footprint` after 60 s |

For each "no", the fallback is fixed in advance:

| If not allowed | Then |
| --- | --- |
| Microphone | the live job uses the replay microphone at real-time pace; the real capture path stays with layer 7 and P1 |
| Listening for the hotkey | keys come from the scenario; the tap itself stays a hands-on check (P2, with permissions) |
| Posting events | paste is checked by the fixture reading the clipboard the app set, not by the paste landing; gestures on the bubble are not run, and spec 391's focus table stays the owner's gate |
| Accessibility | focus is read from the fixture's own log and `NSWorkspace`, which need no permission |
| Window capture | the native look stays with off-screen renders and P3 |
| The plugins do not build or pass the licence check | layer 5 waits; the owner is asked only if a licence is the reason |
| The pill panel in the driver | layer 5 covers Home and Settings; the pill stays with layers 4 and 6 |
| Footprint differs by more than 1 MB between identical runs | before-and-after memory checks stay M |

### 8.1 What the probe found (slice 5)

The answers, with run ids and evidence, are in `docs/results/2026-12-09-rig-probe.md`. In short,
on `macos-26` (macOS 26.7.2, image 20261130.0538.1, System Integrity Protection off):

- **Who gets the grants.** A binary started from the job's shell, unsigned (ad hoc) or signed
  with a self-signed identity, may post events, read another app's focused field through
  Accessibility (asking that app's own element),
  create the hotkey's event tap and see posted keys in it, capture another process's window, and
  record from the default input. The image grants them to its own shell and agent in TCC's
  databases, and a child of the job inherits them. An app bundle started with `open`
  (LaunchServices, outside the job's process tree) gets none of them: Accessibility and screen
  capture are refused, its tap is created but stays disabled, and its microphone hangs, not
  yet asked, likely waiting on a permission prompt. Written into TCC's databases for its bundle
  identifier, as the image does for its own tools, the bundle gets all of them.
- **Microphone.** The runner has no microphone, only "Apple Virtual Sound Device" (silence).
  BlackHole installs from Homebrew in 10 to 15 seconds without a reboot; it appears after the
  audio daemon is restarted, and `switchaudio-osx` makes it the default input and output. A tone
  played into it comes back through cpal from the shell, a signed copy and a granted bundle.
- **Driver.** The two plugins at 1.5.1 build on the stable toolchain and pass `cargo deny`
  with every feature on. Driven with curl through the W3C endpoints, the embedded server lists
  the web windows by label (`home`, `pill`), reaches both pages, and finds Settings after the
  page's own `openSettings` is called. Their capability, passed as `TAURI_CONFIG` to a plain
  `cargo build`, is enough; nothing goes into `capabilities/`.
- **Build time** of a debug test build with the plugins: about 5 minutes cold, 2 warm.
- **Footprint.** Idle runs of that debug build differed by 0.36 MB (two runs) and 0.67 MB
  (three runs) in the main process.
  The helpers were not counted and the build is not the release one, so this alone does not
  move a check from M.
- **Not answered: the system-wide focus.** Asking the system-wide Accessibility element which
  app has the focus failed (-25204) in every run, from every launcher. The field watcher asks the
  system-wide element for the focused element; slice 8 checks that call first, and if it fails
  too, the fixture's own log and `NSWorkspace` give the focus, as the Accessibility fallback says.

So none of the fallbacks in the table above applies to a rig build started from the job's
shell, except the last one, which stays until it is measured as written below, and possibly
the Accessibility one for the system-wide read (above). Two rules
follow for slices 6 to 8: the rig build is started from the job's shell (not `open`), or, when a
bundle is needed, its grants are written into TCC's databases first by a step that runs only on
a hosted runner; and the native bubble stays outside the driver, as section 7 says.

## 9. The live job (slice 8)

`scripts/rig-live.sh`, run by a workflow: by hand at first, on a schedule once the owner has
said yes.

- **Guard:** the script and the helper that posts gestures stop unless on a hosted runner
  (AC-27). `gate-391.sh` is not given a scripted mode.
- **Grants:** the job starts the rig build from its own shell, which passes on the runner's
  grants; a bundle started with `open` has none unless a hosted-only step writes them into
  TCC's databases first (section 8.1).
- **The virtual input:** BlackHole installs in 10 to 15 seconds and needs the audio daemon
  restarted, not the Mac (section 8.1).
- **Shared with the gate:** sampling comes from `scripts/sample-lib.sh` (slice 2), which
  `gate-391.sh` now sources too. `scripts/gate-lib.sh` holds what `gate-391.sh` does today to find
  the copy's helper processes, sample `footprint` and CPU time, and parse the focus log.
  `gate-391.sh` sources it and behaves as before; its own test of that is its report on the
  same log before and after the move.
- **The fixture app** (`rig/fixture/`, Swift, AppKit, about 150 lines): one window with a text
  field holding known text with a known selection, and a secure field. It appends a line to a
  log on each activation, deactivation, key-window change and text change. It can go full
  screen on a command-line flag. It is built by `swiftc` in the job; it is not part of any
  product.
- **Dictations:** at least 20, from the scenario's keys, with a tone playing into the virtual
  input. The report runs with `--require key-down`.
- **Gestures:** a helper posts mouse events at the bubble's place, which the focus log gives.
- **Checks and their names** are listed in `rig/live-checks.txt`; the job's last step compares
  the list with what ran (AC-29). A check added before the code it checks is also on
  `rig/awaiting-checks.txt` (spec section 5, "Checks added red"): its `not ok` is expected until
  its slice takes it off, and its `ok` is red. The end to end run (`$tests` in
  `scripts/rig-e2e-lib.sh`, judged by `e2e_verdict`) reads the same list.
- **Memory and CPU** get wide limits on a shared runner (idle memory under 130 MB, CPU under
  2%): the job is there to catch a leak or a busy loop. It does not hold the budget; that stays
  with layer 7 and the M runs.
- **Approved captures** for the native look are made on the runner by the "approve images" job.
- **One retry** (of each part since 9.3) of the whole job on failure, with both results kept. A check that passes only on
  the retry is listed in the tracking issue as unreliable; twice in seven days puts it in
  `rig/quarantine.txt` with a name and an end date (R-10).
- **Red:** the workflow opens or updates one issue labelled `harness`, titled "Nightly rig is
  red", with the failing check names, numbers and the run link. Green closes it (AC-32).

### 9.1 As built (slice 8a, T-7)

Where the build differs from the plan above, and why:

- **The rig build is e2e's**, with the driver, and the driver only reads: whether the quick
  sheet (`#sheet`) or a card (`#card`) is shown, and the pill's "Not available in password
  fields". Every action is a scripted press of the scenario or a real gesture. Reusing the
  end-to-end pieces: `scripts/rig-e2e-lib.sh`'s driver calls, waits, report lines, `sql`, `stop`
  (moved there from `rig-e2e.sh` so both scripts share it) and `tally`, which makes a check
  reported other than once red; no second driver.
- **No `scripts/gate-lib.sh` yet.** Focus is read from the fixture's own log and `NSWorkspace`
  (the Accessibility fallback of section 8, since the system-wide focus read failed in the
  probe), not from `gate391`'s focus log, so the live job shares no parsing with
  `gate-391.sh`, and `gate-391.sh` is unchanged. The bubble's place comes from the window list
  (`scripts/rig-windows.swift list`), by the rule `scripts/rig-app-start.sh` checks the bubble
  with, not from the focus log. The idle sample of 8b uses `scripts/sample-lib.sh`, which
  `gate-391.sh` does not source yet; whether a `gate-lib.sh` earns its place is decided in 8b.
- **The fixture and the gesture helper** are in `rig/fixture/` (`Fixture.swift`, modelled on the
  probe's; `Gesture.swift`). The fixture takes its commands from a control file (focus a field,
  set the selection, write its state, write its text), and logs `inactive` and `unkey` the moment
  they happen, so a focus lost and won back between two checks is still seen. Both refuse off a
  hosted runner, as the probe's programs do.
- **Two runs of the app.** A scenario has one transcript, so the answer card comes from a second
  run whose transcript is a question ("hyper what is a leap year": the question row of the
  default keywords). Between the runs the fixture is not watched; a real click in its field puts
  it in front again before each run's moments.
- **The secure field** is proven silent only when the press into it was seen: the pill said "Not
  available in password fields". A press never seen is "not run", never silent.
- **Moments:** the bubble shown, the click on it, the quick sheet open, the sheet closed by
  Escape, each of the 20 dictations, the card shown, the card dismissed by Escape. A gesture must
  leave the selection as it was; a dictation moves the caret by its text.
- **`rig/quarantine.txt` and the one retry** come in 8b with the schedule: nothing can move into
  quarantine before a check runs nightly.
- **The workflow** is started by hand only (`workflow_dispatch`), in a concurrency group of its
  own (`live-rig`), apart from e2e's `e2e-<pull request>` (issue 953); its offline test runs on
  Linux on pull requests (`live-tools.yml`), and its guards on `rig-build.yml`'s Mac.

### 9.2 As built (slice 8b, T-7)

- **The night.** `live.yml` runs at 03:00 UTC (AC-33: spec section 12 records the owner's yes to
  Q-1, and `scripts/test-rig-guards.sh` holds the schedule to it; `live-tools.yml` runs that
  check on Linux too, since a schedule could be added by a change to `live.yml` or the spec
  alone). The first try runs the three runs of the app below; when it is red, a second try runs
  runs 1 and 2 only (`--no-soak`), and the night is judged on the two merged
  (`merge_reports`). The design's "one retry of the whole job" became a retry without the soak:
  the whole job is about 45 minutes, and the soak's result does not change on a second look. So
  only a red check the retry runs again starts it (`needs_retry`), and the soak, idle and budgets
  keep the first try's line, red or not measured, in the issue, the summary and the ledger. A hand
  start without the soak is judged without those three (`judged_quarantine`); a night never is.
  Its report's exit line leaves them out too (`live_close`, and `merge_reports` after a retry;
  issue 1156), so the ledger reads its other checks as they ran; the three stay `# SKIP`, not run.
  A broken quarantine list is named in the issue (`live::quarantine_list: failed`).
- **Run 3, the soak (AC-8b-1).** 30 scripted dictations a minute apart into the fixture, in one
  rig build. The app's physical footprint with its WebKit helpers (`scripts/sample-lib.sh`, as
  `budget-nightly.sh` samples it) after the 5th and after the 30th; the crash files of the job
  (each run's `logs/crashes`, and the system's reports of a HyperMe process since the job began).
- **The app's memory** is the app with the WebKit helpers macOS holds responsible with it: held
  against the app itself (opened from the Finder, as on the owner's Mac) or against the same
  process as the app (started from a shell, as on the runner, where every process is held against
  the runner's agent: trials 9 and 10 read the app alone, 24 MB). With no helper read it is not a
  total, and the soak and idle say not measured (`helper_pids`, `memory_total`). Each reading is
  kept in `run3/memory.txt`, and run 1 takes one too, so a run without the soak shows it.
- **Idle (design 9's wide limits).** After the soak: 30 s to settle, a minute's processor time and
  the footprint; red over 130 MB or 2% of one core (`live::idle`).
- **The budget report (4.1).** `hyperme-quality budgets --require key_down` on run 3's store,
  with `--now-ms` a day ahead so the run's own day is the one whole day read (the schedule keeps
  the run away from midnight). Key-down must be measured; its value against the owner's
  thresholds is said and not red, since a shared runner is not his Mac and the budget stays with
  layer 7 (`live::budgets`).
- **The native look (AC-31).** The bubble at rest, the pill saying "Not available in password
  fields", and the answer card are captured from the window server (`screencapture -o -l`, no
  shadow) and compared with `rig/look/<name>.png` by `scripts/rig-windows.swift compare`: a pixel
  differs when a channel is off by more than 24 of 255; a window over 1% of its pixels changed, or
  of another size, is red; one with no capture or no approved image is not measured. Approved
  images come from a green live run's evidence (`look/`), not from `approve-images.yml`: a
  capture needs the whole live run, which that workflow would repeat. The design gate reads
  them before they are committed. The window tool is compiled once per run: as a script it
  compiles on each call (1.4 to 4.6 s), longer than the 2 s secure-field notice, and trials 8 to 10
  captured the pill after it had gone. A capture of one or two colours is taken again for 3 s, and
  one still blank is red.
- **A hand start may leave the soak out** (the `soak` input, default on), to check runs 1 and 2 in
  about 10 minutes; a scheduled night always soaks (`scripts/test-rig-live.sh` holds that).
- **Not measured** is TAP's skip (`ok <check> # SKIP not measured: …`): the ledger reads it as
  not run, and `live_verdict` as red. Every check reaches the report through `report_check` and
  the verdict `scripts/test-rig-live.sh` pins to it, never a bare `ok` (the verifier of PR 959).
- **Quarantine (R-10)** uses the existing list, `.config/quarantine.txt`, with the platform
  `live` (`live live <check> @owner #issue <date>`), checked by `scripts/ci-quarantine.sh`, not a
  second list in `rig/`. A quarantined check still runs and is reported, marked
  "(quarantined)", and is not red until its date; one that did not report is still red.
- **The tracking issue (AC-32)** is written by `live-report.yml`, apart from `live.yml` so the job
  that posts input holds no write permission. It acts on scheduled runs of `master` only: a
  hand-started green run must not close a red night's issue, which R-3 would then read as red
  with no issue. A red night, or one green only on the retry ("unreliable", which lists the
  checks), opens the issue "Nightly rig is red" or adds to it; a green night closes it. Check
  names and numbers only.
- **R-3 and the morning report** read `live.yml` from `scripts/nightly-jobs.txt`. From the merge
  until the first scheduled night, R-3 is red for it ("no finished nightly run"); the tests show
  that answer, and the answers after a green night and a red night with its issue open.

**How a red night is told from noise.** One green run was all slice 8a had. Before the schedule
is relied on: two hand-started runs of this pull request's head, both green or green only on the
retry, with any unreliable check named (the evidence is in the pull request). After the merge,
each night: a check red at the first try and ok on the retry is unreliable, which keeps the run
green and puts it in the tracking issue; on its second unreliable night within seven days (read
from every issue with the title, open or closed, `scripts/live-report.sh`) the issue says
"quarantine due (spec 671 R-10)", and a person moves it to the quarantine with an owner and a
date; a check red twice in one night is a red night. Memory is read in bytes (`footprint -f bytes`,
not the whole MB it rounds to), and a crash report of a WebKit helper since the job began counts
as a crash, since a helper that starts again reads as less memory.

**The fixed waits**, each a floor on something the script cannot observe, every other wait is a
poll with a deadline (`until_n`):

| Wait | Where | Why |
| --- | --- | --- |
| 1 s, 1 s, 0.5 s, 1 s | `front` | after a click, a focus, a selection, for the fixture to log its state |
| 2 s | the bubble shown | the bubble's entrance animation, before its capture |
| 0.5 s | between history reads | poll interval |
| 0.3 s | the notice | poll interval |
| 3 s, 1 s | the secure field | the press's whole recording would have ended; the fixture's state |
| 1 s | each gesture | the helper's click or key to be delivered |
| 1 s | the card shown | the card's entrance animation, before its capture |
| 3 s | the 5th and 30th soak dictation | the paste and its trace written, before a memory reading |
| 30 s, 60 s | idle | settle, then the processor sample |
| 60 ms, 300 ms | `Gesture.swift` | between a click's events; after the move before a click |
| up to 2 s | `Gesture.swift` | after a press or a release, until the button reads that way (#1221) |

### 9.3 In two parts (30 December 2026)

The whole list once took 88 minutes at the first try (run 52693767707, the meetings' checks last), and its
retry 56, so a red night no longer fitted the job's 150 minutes. The limit stays; the list is in two parts, each
a job of `live.yml` on a Mac of its own, with its own retry.

| Part | What it runs | First try | Retry | Lock |
| --- | --- | --- | --- | --- |
| `desk` | every check but the long part's | about 39 min | about 39 min | none |
| `long` | `panel_open_ms`, the soak, idle, budgets, the six meetings with real streams | about 54 min | about 23 min | about 3 min |

The minutes are estimates from that run's files, with run 1, which both parts make; the builds take about 7 more.

- **Which check is whose** is the heading it stands under in `rig/live-checks.txt` (`== part <name>`);
  `live_part_of_start` says which part makes a start of the app. `scripts/test-rig-live-parts.sh` holds that every
  check is in exactly one part that `live.yml` starts, and that a section of `rig-live.sh` is of one part.
- **Limits of their own** for the first try (70 min), the retry (50) and the lock (10): 130 together, so none
  takes the time of what comes after it. The lock is the last of `long`.
- **Crash files.** The soak counts those of its own job. `desk` counts its own, and one is a red line
  (`crash_files`) that no retry takes away.
- **One word, one report.** Each part is judged by `scripts/rig-live-verdict.sh`. A last job on Linux makes the
  night's word, the tracking issue's words and the ledger's report from both, under the names they had. It is red
  when a part is red, gave no word, or when a check was not reported once by the two together.
- **By hand, no retry makes a red one pass.** On a run that a person starts, a check red (or not measured, or not
  reported) at the first try and ok on the retry is `not ok` in the report, is named, and its job is red. A night keeps
  R-10's "unreliable". A quarantined check is left as R-10 has it.

## 10. The ledger and the owner's steps (slice 3)

### 10.1 Tags

```
- **AC-9** Every test of `microphone.rs` ... `[check: microphone::*]`
- **AC-6** ... `[check: release_build::no_rig_in_a_release]` `[job: Release guard, the binary (spec 671, AC-6)]`
- **AC-25** ... `[record: docs/results/<date>-rig-probe.md]`
- **AC-7** ... `[needs his Mac: M]`
- **AC-8** ... `[needs a person: P1, about 15 minutes with his headset connected]`
```

| Tag | Passed when |
| --- | --- |
| `check: a, b` | every named test passed (10.2). `a::*` means every test under that path, and at least one |
| `check: a, pins #n` | the same, and the line reads "pins a known fault #n" instead of "passed" |
| `job: <step>` | a step of that exact name succeeded in a CI run for the commit (`gh run view --json jobs`) |
| `record: <file>` | a file matching the path exists under `docs/results/`; for evidence taken once |
| `needs a person: Pn` | never by the ledger; the code must be on the closed list of `spec.md` section 6 |
| `needs his Mac: M` | never by the ledger |

A criterion may carry several tags; all must pass. A tag is a name, never a phrase.

### 10.2 Reports and matching

Reports for a commit are gathered in one folder: CI jobs upload theirs as artifacts, and a local
run writes to `target/rig-reports/`. Each report gives tests a full name:

| Report | Full name of a test |
| --- | --- |
| Rust unit tests (`cargo test`, or nextest's JUnit file once the build-speed work brings nextest in) | the crate, then the module path as printed, with any `tests` segment dropped: `hyperme_platform::microphone::replay::late_start_first_words` |
| Rust integration tests | the crate, then the test file's name, taken from the "Running tests/<file>.rs" line, then the test: `hyperme_quality::budgets::numbers_match_the_table` |
| Swift (`swift test`) | `Class::method` |
| Playwright and WebdriverIO (their JSON reports, which also carry step names and annotations) | the suite's short name, then the test's own id given in its title: `e2e::home_opens_once` |
| Shell test scripts | the script's path, then the case: each script prints `ok <case>` or `not ok <case>` per case. A tag that names only the script means every case |
| The live job | `live::<name>`, from `rig/live-checks.txt`, with a result per line |

Matching: a check's name matches a test when it equals the test's full name or a suffix of it
that starts at a `::`. It must match exactly one test across all reports of the commit. No match
is "not run"; two or more is "failed", with both names shown. A check that ran on several
runners passed only if it passed on each.

`scripts/rig-ledger.sh specs/<n>-<slug>` prints:

```
AC-1  pins #645        hyperme_platform::microphone::replay::late_start_first_words   run 123, 472fe20
AC-7  needs his Mac    M
AC-12 not run          budgets::recorded_days_keep_their_colours
```

The script is POSIX shell with `python3` for parsing, as `gate-391.sh` is, and has its own test
script with made-up reports, run in the `scripts` job.

### 10.3 Steps from tests

A test that is the machine half of a hands-on step is written so its report can be read by a
person:

```js
test('the draft opens beside Hyper', async ({ page }, testInfo) => {
  await test.step('With a mail thread open in Waiting, click Draft', async () => { ... });
  await see(page, testInfo, 'Reply to');     // asserts the text and records it
  await see(page, testInfo, 'Save draft');
});
```

`see` is one small helper: it runs the assertion and adds the text to the test's annotations.
Playwright's JSON report then holds the step names and the texts; the end-to-end suite does the
same.

A spec's `live-check.md` holds one block per hands-on step, with no step text of its own:

```
### AC-18
reason: P3
machine: the draft opens beside Hyper
differs: on your own mail account, with a real thread
```

`scripts/rig-ledger.sh --steps specs/<n>-<slug> --build <commit>` prints the owner's list:

- a block is included only if its `machine` test passed on `<commit>`;
- what to do is the test's step names, in the test's order; what to expect is the texts the
  test recorded; `differs` is printed once, marked as the one line a person wrote;
- the list starts with the build, the count of steps and an estimate (one minute per step
  unless the block gives another).

Blocks left out are printed for the coordinator with the reason. For P1 and P2, where the
machine half is a script, the script prints its own steps with a `--steps` flag and the ledger
uses those.

Against the three wrong steps of 0.2: a step that contradicts the spec cannot be printed,
because its words are those of a test that passed; a step in the wrong place cannot be printed,
because the order is the test's own; a step for a slice that moved is "not ready", because its
test did not run on that build.

### 10.4 The verifier

The agent file is #670's. This spec gives it three commands (ledger, steps, budgets) and one
rule: its answer per criterion is the ledger's line, and it does not write steps in prose.

### 10.5 Which specs are checked

The check that every criterion carries a tag applies to each `spec.md` whose first commit comes
after the merge of slice 3 (`git log --diff-filter=A`). Spec numbers are issue numbers and say
nothing about age.

## 11. Failure modes

| What goes wrong | What happens |
| --- | --- |
| A runner image update changes font rendering | `pages-look` fails on a pull request that touched no page; the message names the image version and the "approve images" job |
| Homebrew cannot install the virtual device one night | the live job's audio checks are "not run", the job is red, the tracking issue says which step |
| The trace store is mid-write | the report reads a snapshot; on a read error it exits 2 and the nightly writes "could not read", which the coordinator's check treats as red after 36 hours |
| The owner turns "Keep timing traces" off | the report says there is nothing to read; not red |
| A span is renamed | "not measured", red |
| The nightly stops running | `latest.json` grows old; red after 36 hours |
| The replay model is wrong | section 3.5: the model is corrected from a measurement; P1 stays |
| A test is renamed and its tag is not | the ledger shows "not run" and exits non-zero |
| The driver's plugin stops being maintained | layer 5 is one slice with pinned versions; layers 4 and 6 do not depend on it |
| A rig scenario points at a real folder | refused (AC-26) |
| Someone starts a rig build or the live script on the owner's Mac | it stops with a message (AC-27) |

## 12. Budgets of the rig itself

| Thing | Limit |
| --- | --- |
| Replay suite (layer 2) | under 10 s |
| Budget report | under 10 s on a store of 10,000 traces |
| Nightly on the owner's Mac | under 90 s, no window, no sound, no network |
| Added to a pull request's wait by layer 4 on the Mac | under 10 minutes of work, beside the Rust job; queue time is not ours to bound |
| The app's release build | no rig or replay symbol; no rig feature in its tree |
| Key-down on a real device after slice 1 | medians of `first sample` within 5 ms (AC-7) |

## 13. Test plan

| Layer | Test file or job | Criteria |
| --- | --- | --- |
| 2 | `crates/hyperme-platform/src/microphone/` unit tests; `crates/hyperme-quality/tests/replay.rs`; `src/micstart.rs` unit test | AC-1 to AC-5, AC-8 (the tool's own test), AC-9, AC-10 |
| 1 | `app/src-tauri/tests/release_build.rs`; the tree step in CI | AC-6 |
| his Mac | `hyperme-quality mic-start` (AC-8, slice 0, with his headset), `HYPERME_PERF_TAPS` (AC-7), one read of 30 days (AC-11), in the coordinator's slot | AC-7, AC-8, AC-11 |
| 7 | `crates/hyperme-quality/tests/budgets.rs`; `scripts/test-budget-nightly.sh` (Mac job) | AC-12 to AC-17 |
| 1 | `crates/hyperme-core/tests/trace.rs`; `tests/budgets.rs` | AC-18 |
| gate | `scripts/test-rig-ledger.sh` | AC-19 to AC-21 |
| 4 | job `pages-look`; `BubbleRenderTests`; the "approve images" job | AC-22 to AC-24 |
| probe | the probe workflow and its results file | AC-25 |
| 5 | `app/src-tauri` rig tests; `app/e2e/`; `scripts/test-rig-guards.sh` | AC-26, AC-27, AC-28 |
| 6 | `scripts/rig-live.sh`, `rig/live-checks.txt`; `scripts/test-rig-guards.sh` | AC-27, AC-29 to AC-33 |
| all | the no-key CI; the `scripts` job | AC-34, AC-35 |
