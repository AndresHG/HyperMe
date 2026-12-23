# Slices: the test rig

Each slice ends in one pull request into `master`, with its `## Lessons` filled and every check
green. Sizes are S, M or L as in `CONTRIBUTING.md`. No slice starts before the spec is approved.
AC-34 and AC-35 (no network or key in a test, no audio file in the repository) hold in every
slice.

Order: the rig started with the late microphone start (#645; the owner, 8 December 2026).
Slices 1b, 2, 3 and 5 are in 0.3.1, each with its own issue (the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, by button: "Sí, las 4
piezas (Recomendado)"). Slices 2b, 4 and 6 to 8 are not in 0.3.1; he was told that driving the
app end to end without him comes in the version after.

| # | Slice | Size | Needs | Criteria | Reviews |
| --- | --- | --- | --- | --- | --- |
| 0 | Measuring a real headset: the `mic-start` tool and one run | S | the spec approved; about 15 minutes of the owner's headset | AC-8 | one (it calls the audio code and changes none of it) |
| 1 | The replay microphone: the backend seam with the kind of input, the replay backend, clips, the pinned fault | M | the spec approved | AC-1 to AC-7, AC-9 | two (live dictation path) |
| 1b | The replay device in the quality harness (`--input-delay-ms`) | S | 1 | AC-10 | one |
| 2 | The budget report and the nightly on the owner's Mac | M | Q-2, answered "A" on 8 December 2026 | AC-11 to AC-17 | one |
| 2b | The kind of input, which the seam has since slice 1, on the dictation trace, and key-down per kind in the report | S | 1, 2, and #645's fix merged | AC-18 | two (dictation path) |
| 3 | The ledger, the tags and the owner's steps | M | nothing | AC-19 to AC-21 | one |
| 4 | The look on the runner: page images compared on a Mac, the "approve images" job, the bubble's missing renders and the count | M | nothing | AC-22 to AC-24 | one, and the design gate on any new image |
| 5 | The probe of a hosted Mac runner | S | nothing | AC-25 | one |
| 6 | The rig build: scenario, sealed folders, scripted providers and keys, the guards | M | 5 | AC-26, AC-27, AC-6 again | two (it touches `runtime::wire`) |
| 7 | End to end with the embedded driver | M | 5, 6 | AC-28, AC-27 for its script | one |
| 8 | The nightly live job: fixture app, scripted gestures, focus, paste, native look, idle, soak | L, in two pull requests | 5, 6; the owner's yes to Q-1 for the schedule | AC-29 to AC-33, AC-8b-1, AC-27 for its scripts | two (it posts input to other apps) |

## Status (9 December 2026)

From `master` at 5ad51d7. Q-1 to Q-3 were all answered "A" on 8 December 2026
([spec section 12](spec.md)), so nothing here waits for an owner answer.

| # | Status |
| --- | --- |
| 0 | Built: the tool in PR 695 and PR 710, the headset run's results in PR 713 (`docs/results/2026-12-08-headset-start.md`), all merged 8 December 2026 |
| 1 | Built: PR 700, merged 8 December 2026. AC-7's run, step 4, the binary symbol check and AC-5's CI job were deferred to [#702](https://github.com/AndresHG/hyperme/issues/702) (0.3.1) |
| 1b | Built in [#753](https://github.com/AndresHG/hyperme/issues/753): `run --input-delay-ms N` behind the harness's own `input-delay` feature, AC-10 by `replay::an_input_delay_cuts_the_lead` (in the replay suite); the live run on his samples waits for his yes (P5) |
| 2 | Not started: no `budgets.rs` on `master`. In 0.3.1: [#754](https://github.com/AndresHG/hyperme/issues/754) |
| 2b | Half built in [#1224](https://github.com/AndresHG/hyperme/issues/1224): the kind on the trace (`mic_start.input`). Left: key-down per kind in the report ([#860](https://github.com/AndresHG/hyperme/issues/860)) |
| 3 | Built in [#755](https://github.com/AndresHG/hyperme/issues/755): `scripts/rig-ledger.sh`, its test, the CI step `spec tags`, `see` and the JSON report in `app/ui-tests/`. CI does not yet upload its reports for the ledger to read ([#764](https://github.com/AndresHG/hyperme/issues/764)); until it does, the ledger reads local runs |
| 4 | Not started: no `pages-look` job on `master` |
| 5 | Done in its pull request for [#756](https://github.com/AndresHG/hyperme/issues/756) (0.3.1), waiting for the verifier and merge: `rig/probe/`, the workflow `rig-probe.yml`, the answers in `docs/results/2026-12-09-rig-probe.md` and `design.md` section 8.1. The driver's plugins stay on the unmerged branch `rig/756-wdio-plugins` |
| 6 | Built in T-6 (`docs/plans/2026-12-10-test-system.md`): the `rig` feature, `rig.rs`, `scripts/test-rig-guards.sh`, `scripts/rig-sealed.sh` and the workflow `rig-build.yml`; what differs from the design is in `design.md` 6.1. Waiting for its reviews, the verifier and merge |
| 7 | Built in T-6 after slice 6: the two driver plugins behind `rig`, `app/src-tauri/rig/tauri.rig.json`, `scripts/rig-e2e.sh` (curl over W3C, no `app/e2e/`) and the workflow `e2e.yml`; what differs from the design is in `design.md` 7.1. Waiting for its reviews, the verifier and merge |
| 8 | 8a built in T-7 (`docs/plans/2026-12-10-test-system.md`): `rig/fixture/`, `scripts/rig-live.sh` and `rig-live-lib.sh`, `rig/live-checks.txt`, `live.yml` by hand only, `live-tools.yml`; what differs from the design is in `design.md` 9.1. 8b in T-7's second pull request: the native look (`rig/look/`, `rig-windows.swift compare`), the soak, idle and the budget report as run 3 of `rig-live.sh`, the schedule, the one retry without the soak and the quarantine (`.config/quarantine.txt`, platform `live`), the tracking issue (`live-report.yml`, `scripts/live-report.sh`), `live.yml` in `scripts/nightly-jobs.txt`; what differs is in `design.md` 9.2. AC-32's record (one red and one green scheduled night) waits for the nights after the merge |

## Who may run beside whom

At most three to five writing threads at once, as the adopted note says. Files that more than
one slice edits, and how that is handled:

| Files | Slices | Rule |
| --- | --- | --- |
| `crates/hyperme-platform/src/microphone*` | 1, #645's fix, 2b | one writer of the audio code: until 0.3.0 is published, the 0.2 coordinator's session (it fixed #645); after that, a thread the one coordinator starts; in that order |
| `crates/hyperme-quality/src/main.rs`, `src/replay.rs` | 0, 1, 1b, 2 | 0 and 2 each add their own file (`micstart.rs`, `budgets.rs`) and one subcommand arm in `main.rs`, rebased on whichever merged first; 1 before 1b |
| `crates/hyperme-platform/src/trace_store.rs` | 2, 2b | 2 before 2b |
| `.github/workflows/` | 1 and 6 (the tree step), 3 (one step), 4 (two jobs), 5 (one workflow), 7, 8 | each change agreed with the build-speed thread, which owns those files; new workflows are new files |
| `app/src-tauri/tests/release_build.rs` | 1, 6 | 1 adds the test, 6 extends it |
| `scripts/gate-391.sh` | 8a | only to source `sample-lib.sh` and `gate-lib.sh`; no change in what it does |
| `scripts/measure-idle.sh` | 2 | only to source `sample-lib.sh`; no change in what it does |
| `scripts/test-rig-guards.sh` | 6, 7, 8a | 6 creates it; 7 and 8a each add the case for the entry point they add |

Slices 0, 1, 2, 3, 4 and 5 can start once the spec is approved; 0 and 1 are one thread's, in
that order or side by side.

**The order around #645** (owner, 8 December 2026: #645 is fixed first and ships in 0.3.0; there
is no separate 0.2.1): slice 0's measurement, then the design of the fix, which depends on the
shape the measurement shows; slice 1 can be written while the fix is designed; then the fix,
proved through slice 1's seam; then slice 2b.

## Slice 0: measuring a real headset (S)

**Who:** until 0.3.0 is published, the 0.2 coordinator's session, which fixed #645 and is the
one writer of the audio code; it wrote the tool and runs it in the slot it is given. After that,
a thread the one coordinator starts.

**Files:** `crates/hyperme-quality/src/micstart.rs` and one subcommand arm in `main.rs`;
`docs/results/<date>-headset-start.md` (numbers only). No file of the audio code changes.

**Steps:**
1. The function that finds the first frame that is not all zeros, with its test. Then the tool
   (`design.md` 3.6): one `CpalMicrophone` per round through the `Microphone` trait, prepared
   once, starts held 1.5 s, the marks the capture code already writes (read from the file named
   by `HYPERME_PERF_LOG`) and the first sound, numbers only.
2. One run with the owner's headset and a steady sound in the room: 20 starts with 3 s from one
   stop to the next start, 10 with 30 s, 5 with 90 s; then 20 starts on the built-in
   microphone. A start without sound is "no sound"; the run is void and done again if any
   built-in start, or more than one headset start in ten, has none. AC-8.
3. The results file says which shape the late start has ("blocks", "silent" or "zeros") and
   after how long a pause it comes back. The design of the fix for #645 starts from it.

**What it needs from the owner:** about 15 minutes with his headset connected as he normally
uses it and music or a video playing aloud in the room (from his phone or the Mac's speakers),
in which he does not dictate or take a call. If macOS asks, it asks whether the app that starts
the tool (the terminal or Claude Code) may use the microphone; a yes stays with that app. Sound
he is playing through the headset drops in quality meanwhile, as in a call. Nothing is sent
anywhere and no audio is kept.

**Done when:** the results file is merged and #645's issue links it.

## Slice 1: the replay microphone (M)

**Who:** the one writer of the audio code (the 0.2 coordinator's session until 0.3.0 is
published, then a thread the one coordinator starts), as its first pull
request on that code. It can start when the spec is approved, beside slice 0; it does not wait
for the design of the fix.

**Files:** `crates/hyperme-platform/src/microphone.rs` becomes `microphone/{mod,backend,cpal,
replay,clips}.rs`; `crates/hyperme-platform/Cargo.toml` (feature `replay`);
`crates/hyperme-quality/src/replay.rs` and `tests/replay.rs` (a device source for the
engine-level test);
`app/src-tauri/tests/release_build.rs`; the tree step in CI.

**Steps, tests first:**
1. The replay backend, the test clock, the clips and the detector, with their own tests: the
   detector finds the words of a generated clip; `lost_lead` counts leading zeros as lost; two
   runs are identical. AC-5.
2. The policy-level tests against the seam as it will be: AC-1 (three shapes, pinned), AC-2
   and AC-3 (with the kind known at a start and no system call for it in `start`), AC-4, and the
   risks of `design.md` 2.4. They do not compile yet.
3. Split `microphone.rs` along the seam until they compile and pass, with the existing tests
   unchanged in what they assert. AC-9.
4. The engine-level test through the quality harness: what the speech stand-in received. AC-1.
5. The release guard: the feature tree, the scripts, the binary's symbols. AC-6.
6. In the coordinator's slot on the owner's Mac, unattended: `HYPERME_PERF_TAPS=20`, three
   rounds on the commit before and three on this one, in turns, numbers to `docs/results/`.
   AC-7. This run is also #645's "before".
7. The `bluetooth` model's constants are set from slice 0's results file and cite it. If that
   file does not exist yet, every test runs all three shapes until it does.

**Not in this slice:** any change of behaviour with a real device; any change to the engine,
the `Microphone` trait or `app/src-tauri/src`; any decision by the kind of input (the fix);
the kind on the trace (slice 2b).

**The costly failure, for the reviewers:** a dictation that does not start, or starts later, on
a real device after a refactor that was meant to change nothing; a lock held across a call
where it was not before.

**Done when:** AC-1 to AC-6 and AC-9 pass in CI on Linux and macOS; AC-7's numbers are in
`docs/results/`; the fix for #645 has what `design.md` 3.5 lists.

## Slice 1b: the replay device in the quality harness (S)

**Files:** `crates/hyperme-quality/src/{main,replay}.rs`, `tests/replay.rs`.

`run --input-delay-ms N` sends each sample through a replay device that starts N ms late.
Without the option the source is today's, unchanged. Tested with stand-in providers (AC-10).
With live speech recognition it runs only when the owner starts it (P5: his key, a few US
cents, his yes with the count).

## Slice 2: the budget report (M)

**Files:** `crates/hyperme-quality/src/{main,budgets}.rs`, `tests/budgets.rs`;
`crates/hyperme-platform/src/trace_store.rs` (the queries become functions over a connection;
`TraceReader::open_read_only`); `scripts/measure-commands.sh`, `scripts/measure-questions.sh`,
`scripts/measure-voice-edits.sh` (become callers where the report now holds their query);
`scripts/sample-lib.sh` (the sampling of `measure-idle.sh`, which now sources it);
`scripts/budget-nightly.sh`, `scripts/test-budget-nightly.sh`; a short section in
`docs/CLEANUP.md` or a new `docs/BUDGETS.md` on how the nightly is installed.

**Steps, tests first:**
1. The read-only reader and its test, before anything else reads a real store. AC-16.
2. The measures on made-up stores. AC-13, AC-14, AC-15.
3. After the owner's yes to Q-2: one read of his last 30 days, in the coordinator's slot. The
   table goes to `docs/results/`; the same pull request sets the thresholds and lists the days
   that are red under them. AC-11. Then the test that holds those colours. AC-12.
4. The nightly script and its test in the Mac job. AC-17.
5. The coordinator installs the nightly on the owner's Mac. What it does when the result is
   red follows the owner's answer to Q-3.

Without a yes to Q-2 the slice still delivers steps 1, 2 and 4 with the starting thresholds of
`spec.md` section 7.4, marked as not agreed, and the report runs only in the live job.

**The costly failure:** the report writes to, locks or slows the owner's store, deletes a row,
or prints anything that is not a number.

## Slice 2b: the kind of input on the trace (S)

After #645's fix has merged, by the one writer of the audio code at that time. One declared field on the dictation's trace:
the kind the seam gave at the start, five fixed words or "unknown". The report gains key-down per
kind. AC-18. Two reviews.

## Slice 3: the ledger and the steps (M)

**Files:** `scripts/rig-ledger.sh`, `scripts/test-rig-ledger.sh`; one step in the `scripts` job;
`app/ui-tests/` (the `see` helper and the JSON reporter in the config; no test changes its
assertions); `specs/README.md` (the tags and the step-block format); `CONTRIBUTING.md` (one
paragraph). The verifier's agent file belongs to #670 and is changed there.

**Steps, tests first:** a made-up spec and made-up reports of each kind `design.md` 10.2 lists,
from two runners (AC-19); the steps
from a made-up Playwright report, with a failed test, a test that did not run and a test from
another commit (AC-20); the script; the check that specs added from now on are tagged (AC-21);
then this spec's own criteria are the first real ledger.

**The costly failure:** a line that says "passed" for a check that did not run, or a step
handed to the owner that no machine ran.

## Slice 4: the look on the runner (M)

**Files:** `.github/workflows/` (the `pages-look` job and the "approve images" workflow);
`crates/hyperme-platform/swift/HyperMeBubble/Tests/` (three new states, a line per render,
`HyperReferences/renders.txt`, references for the new states made on the runner); a small
script that builds the side-by-side sheet. `app/ui-tests/approved/` changes only if the first
comparison fails.

**Steps:**
1. The `pages-look` job on `macos-26`, comparing the 112 images as they are. AC-22. Its first
   run settles the open point: do images made on the owner's Mac compare on the runner?
2. The "approve images" job and the sheet. AC-23. If step 1 failed, this job makes the page
   images again and the design gate reads the sheet: no change a person can see, or the sheet
   goes to the owner once (P3).
3. The bubble's three new states, the step that holds every reference and the list of
   renders, the refusal to compare with recording on. AC-24.

## Slice 5: the probe (S)

**Files:** one workflow, started by hand; small probe programs under `rig/probe/`; a branch
with the driver's two plugins behind a feature, not merged;
`docs/results/<date>-rig-probe.md`.

Answers every question of `design.md` section 8 (AC-25). Its pull request updates sections 6 to
9 of `design.md` where an answer changes them, says which fallbacks apply, and corrects the
runner minutes in `spec.md` section 9 with measured ones.

## Slice 6: the rig build (M)

**Files:** `app/src-tauri/Cargo.toml` (feature `rig`), `app/src-tauri/src/rig.rs`,
`app/src-tauri/src/runtime.rs` (the scenario branches in `data_dir` and `wire`, under
`cfg(feature = "rig")`), the focus log moved out of `gate391.rs` into a module both features
use, `app/src-tauri/tests/release_build.rs`, `scripts/test-rig-guards.sh`.

**Tests first:** a scenario is sealed, and a real folder is refused (AC-26); a scenario is
refused off a hosted runner (AC-27, which creates `test-rig-guards.sh`); the release build
holds no rig feature or symbol (AC-6).

Does not need slice 1: until the replay backend has merged, a scenario's microphone can only be
the system's.

The probe's branch `rig/756-wdio-plugins` registers the driver's plugins under `rig` with no
guard; when `rig` comes to `master` here, the AC-27 guard comes with it.

**The costly failure:** rig code that can run in a build the owner or a user installs, or a rig
build that opens a window on the owner's Mac, reads his keychain or writes into his folders.

## Slice 7: end to end (M)

**Files:** `app/e2e/` (WebdriverIO config and tests), `app/src-tauri/rig/` (the second Tauri
config and the capability file), `app/web/vite.config.ts` (the rig-only import),
`app/src-tauri/Cargo.toml` (the two plugins, optional, behind `rig`), `scripts/rig-e2e.sh`, a
CI job. `deny.toml` changes only with the owner's yes to a licence, and none is expected.

Built only if the probe says the driver builds on our toolchain, passes the licence check and
reaches Home. Covers what the probe found reachable. AC-28; `rig-e2e.sh`'s case in the guard
test, AC-27.

## Slice 8: the nightly live job (L)

**8a, focus and paste:** `rig/fixture/`, `scripts/gate-lib.sh` (and `gate-391.sh` sourcing
it), `scripts/rig-live.sh`, the gesture helper, `rig/live-checks.txt`, `rig/quarantine.txt`,
the workflow without a schedule (started by hand). AC-29, AC-30; the cases for `rig-live.sh`
and the gesture helper in the guard test, AC-27.

**8b, the native look, idle and the schedule:** window captures and their approved images, the
idle sample, the budget report on the job's own traces with `--require key-down`, the tracking
issue. AC-31, AC-32. The schedule line is added only after the owner's yes to Q-1 is written
into `spec.md` section 12; the guard test holds that (AC-33).

**The costly failure:** a job that posts keys or clicks to the wrong window, a script that can
do so on the owner's Mac, or a run that reports green when a check did not run.

## After the slices

- Fold `gate391` into `rig` once layer 6 has run the bubble's focus checks for two weeks.
- Rewrite the live-check files of specs 27, 151, 232, 235 and 271 as step blocks when one of
  them is next touched.
- Linux and Windows: layers 5 and 6 follow the ports.
