# Slices: the test rig

Each slice ends in one pull request into `master`, with its `## Lessons` filled and every check
green. Sizes are S, M or L as in `CONTRIBUTING.md`. No slice starts before the spec is approved.
Slices 1 to 4 need nothing from the owner. Slice 8's last step needs his yes (Q-1).

Order follows the owner's answer of 8 December 2026: the rig is built beside his feedback list,
starting with the late microphone start (#645).

| # | Slice | Size | Needs | Criteria | Reviews |
| --- | --- | --- | --- | --- | --- |
| 1 | The replay microphone: the backend seam, the replay backend, clips, the pinned fault | M | nothing | AC-1 to AC-7 | two (live dictation path) |
| 1b | The replay device in the quality harness (`--input-delay-ms`) | S | 1 | AC-8 | one |
| 2 | The budget report and the nightly on the owner's Mac | M | nothing | AC-9 to AC-13 | one |
| 2b | `input_kind` on the dictation trace, and the report's split by kind | S | 1, and #645's fix merged | part of AC-10 | two (dictation path) |
| 3 | The ledger, the tags and the owner's steps | M | nothing | AC-14 to AC-16 | one |
| 4 | The look on the runner: page images compared on a Mac, the "approve images" job, the bubble's missing renders and the count | M | nothing | AC-17 to AC-19 | one, and the design gate on the new images |
| 5 | The probe of a hosted Mac runner | S | nothing | AC-20 | one |
| 6 | The rig build: scenario, sealed data folder, scripted providers and keys | M | 1, 5 | AC-5 (again), AC-21 | two (it touches `runtime::wire`) |
| 7 | End to end with the embedded driver | M | 5, 6 | AC-22, AC-28 | one |
| 8 | The nightly live job: fixture app, scripted gestures, focus, paste, native look, idle | L, in two pull requests | 5, 6, the owner's yes for the schedule | AC-23 to AC-26, AC-28 | two (it posts input to other apps) |

Slices 1, 2, 3, 4 and 5 touch different files and can run at the same time, within the limit of
three to five writing threads. Slice 1 and #645 share one writer.

## Slice 1: the replay microphone (M)

**Who:** the thread that fixes #645, as its first pull request. One writer holds
`crates/hyperme-platform/src/microphone*` until the fix has merged.

**Files:** `crates/hyperme-platform/src/microphone.rs` becomes `microphone/{mod,backend,cpal,
replay,clips}.rs`; `crates/hyperme-platform/Cargo.toml` (feature `replay`);
`crates/hyperme-quality/src/replay.rs` and `tests/replay.rs` (a device source for the
engine-level test); `app/src-tauri/tests/release_build.rs`.

**Steps, tests first:**
1. Write the replay backend, the clips and the detector with their own tests (the detector
   finds the words of a generated clip; a replay run is identical twice). AC-4.
2. Write the policy-level tests against the seam as it will be: AC-1, AC-2, AC-3, and the four
   risks of `design.md` 2.4. They do not compile yet.
3. Split `microphone.rs` along the seam until they compile and pass, with the existing tests
   unchanged. AC-7.
4. Engine-level test through the quality harness: what the speech stand-in received, and the
   `mic_start` span. AC-1, AC-2.
5. The release guard. AC-5.
6. AC-6, in the coordinator's slot: `HYPERME_PERF_TAPS=20` on the commit before and on this
   one, numbers to `docs/results/`. This run is also #645's "before".

**Not in this slice:** any change of behaviour with a real device; any change to the engine,
the `Microphone` trait or `app/src-tauri/src`.

**The costly failure, for the reviewers:** a dictation that does not start, or starts later, on
a real device after a refactor that was meant to change nothing.

**Done when:** AC-1 to AC-5 and AC-7 pass in CI on Linux and macOS; AC-6's numbers are in
`docs/results/`; #645's thread has what `design.md` 3.5 lists.

## Slice 1b: the replay device in the quality harness (S)

**Files:** `crates/hyperme-quality/src/{main,replay}.rs`, `tests/replay.rs`.

`run --input-delay-ms N` sends each sample through a replay device that starts N ms late. With
stand-in providers in the test (AC-8); with live speech recognition only when the owner starts
it (P5: his key, a few cents, his yes with the count).

## Slice 2: the budget report (M)

**Files:** `crates/hyperme-quality/src/{main,budgets}.rs`, `tests/budgets.rs`;
`crates/hyperme-platform/src/trace_store.rs` (the two queries that move out of the shell
scripts, read-only); `scripts/measure-commands.sh`, `scripts/measure-questions.sh` (become
callers); `scripts/budget-nightly.sh`, `scripts/test-budget-nightly.sh`; `docs/CLEANUP.md` or a
short `docs/BUDGETS.md` for how the nightly is installed.

**Steps, tests first:** the fixtures and AC-9 to AC-12; the command; the nightly script with a
stand-in store (AC-13); then the coordinator installs the nightly on the owner's Mac after his
answers to Q-2 and Q-3, and the first week of nights is the live half of AC-13.

**The costly failure:** the report writes to, locks or slows the owner's store, or prints
anything that is not a number.

## Slice 2b: input kind on the trace (S)

After #645's fix has merged. One declared field, five fixed words, set where the policy knows
the device it started. The report gains a table per kind. Two reviews.

## Slice 3: the ledger and the steps (M)

**Files:** `scripts/rig-ledger.sh`, `scripts/test-rig-ledger.sh`; the `scripts` job in CI (one
line, agreed with the build-speed thread); `specs/README.md` (the tag and the step format);
`CONTRIBUTING.md` (one paragraph). The verifier's agent file belongs to #670 and is changed
there.

**Steps:** made-up spec and reports first (AC-14, AC-15); the script; the check that new specs
are tagged (AC-16); then this spec's own criteria are the first real ledger.

## Slice 4: the look on the runner (M)

**Files:** `.github/workflows/` (the `pages-look` job and the "approve images" workflow, agreed
with the build-speed thread); `app/ui-tests/` (nothing in the tests; `approved/` made again on
the runner); `crates/hyperme-platform/swift/HyperMeBubble/Tests/` (new cases, the count,
references made on the runner); a small script that builds the side-by-side sheet.

**Steps:** the "approve images" job first, run once, its images committed (AC-18); the
comparison job (AC-17); the bubble's new cases and the count (AC-19). The design gate reads the
first sheet: the re-made images must show no change a person can see.

**Open point settled here:** whether the runner's WebKit draws the pages closely enough to the
owner's Mac that the re-made images are the same to the eye. If not, the sheet goes to the owner
once (P3).

## Slice 5: the probe (S)

**Files:** one workflow, started by hand; small probe programs under `rig/probe/`;
`docs/results/<date>-rig-probe.md`.

Answers every question of `design.md` section 8. Its pull request updates sections 7 to 9 of
`design.md` where an answer changes them, and says which fallbacks apply.

## Slice 6: the rig build (M)

**Files:** `app/src-tauri/Cargo.toml` (feature `rig`), `app/src-tauri/src/rig.rs`,
`app/src-tauri/src/runtime.rs` (`data_dir`, `wire`: the scenario branches, under
`cfg(feature = "rig")`), `app/src-tauri/tests/release_build.rs`.

**Tests first:** a scenario is sealed (AC-21); a scenario pointing at a real data folder is
refused; with the feature off the app's code is byte-for-byte what it was (the release guard).

**The costly failure:** rig code that can run in a build the owner or a user installs.

## Slice 7: end to end (M)

**Files:** `app/e2e/` (WebdriverIO config and tests), a second Tauri config for rig builds,
`app/web/vite.config.ts` (the rig-only import), `app/src-tauri/Cargo.toml` (the two plugins,
optional, behind `rig`), `deny.toml` if a new licence appears (none is expected),
`scripts/rig-e2e.sh`, `scripts/test-rig-guards.sh`, a CI job.

Built only if the probe says the driver builds on our toolchain and reaches Home. Covers what
the probe found reachable.

## Slice 8: the nightly live job (L)

**8a, focus and paste:** `rig/fixture/`, `scripts/gate-391.sh` (`--gestures scripted`),
`scripts/rig-live.sh`, `rig/live-checks.txt`, the workflow without a schedule (started by
hand). AC-23, AC-24.

**8b, the native look, idle and the schedule:** window captures and their approved images, the
idle sample, the budget report on the job's own traces, the tracking issue. AC-25. The schedule
line is added only after the owner's yes is written into `spec.md` section 12 (AC-26).

**The costly failure:** a job that posts keys or clicks to the wrong window, or that reports
green when a check did not run.

## After the slices

- Fold `gate391` into `rig` once layer 6 has run the bubble gate for two weeks.
- Re-tag the live-check files of specs 27, 151, 232, 235 and 271 in the step format when one of
  them is next touched.
- Linux and Windows: layers 5 and 6 follow the ports.
