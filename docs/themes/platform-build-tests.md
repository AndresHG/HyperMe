# Platform, build and tests

## What it is

How HyperMe is built, checked, installed and released, and the rules for working on the one Mac
the owner also uses: the Rust workspace and Tauri shell, CI, the test copies, the install of his
copy, measuring the budgets, build output on disk, licences, and the test rig that lets a machine
run a check before he is asked. Also the shape of the work itself: one coordinator, short
threads, four gates ([how we build](../research/2026-12-08-how-we-build.md)).

Not here: the release notes and version contents ([RELEASES.md](../RELEASES.md)), and the steps
of a public release ([RELEASING.md](../RELEASING.md)); this file links to both.

## Decisions

- Rust core inside Tauri 2 with a thin web UI; SQLite; secrets in the keychain; platform code
  behind a trait or a `cfg(target_os)` module ([CLAUDE.md](../../CLAUDE.md)).
- Dependencies are MIT, Apache-2.0 or BSD, with the named exceptions in `deny.toml`; never
  GPL code (owner, 26 and 29 November 2026).
- macOS releases ship unsigned for now; no Apple Developer account (owner, 27 November 2026).
- No telemetry (PRD Q-18). Never merge while a check is red (owner, 28 November 2026).
- One coordinator, themes as files, four gates, one decision queue, versions of two weeks with
  the list frozen on day one. The owner, 8 December 2026: "the seven recommendations sound good
  to me" ([how we build](../research/2026-12-08-how-we-build.md), section 8.1).
- Money: free changes first, measured; a larger Mac runner and a nightly job's minutes are
  priced and brought to him before any is bought (same section).
- The test rig started with the late microphone start
  ([#645](https://github.com/AndresHG/hyperme/issues/645)). Four more slices are in 0.3.1
  (the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, by button: "Sí, las 4 piezas (Recomendado)"): 1b
  ([#753](https://github.com/AndresHG/hyperme/issues/753)), 2
  ([#754](https://github.com/AndresHG/hyperme/issues/754)), 3
  ([#755](https://github.com/AndresHG/hyperme/issues/755)) and 5
  ([#756](https://github.com/AndresHG/hyperme/issues/756)). He was told that driving the app
  end to end without him (slices 6 to 8) comes in the version after.
- The 0.3.1 list is frozen (the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, by button: "Aprobar la lista (Recomendado)"): 29 issues and
  the four rig slices, in [the 0.3.1 plan](../plans/2026-12-09-v0-3-1.md). Nothing joins unless
  it unblocks an item on the list; what is not done is cut or moved.
- No dates on a version or its items (the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, typed): "No te preocupes por las fechas. Lo
  importante es empezar a trabajar y empezar a sacar las cosas [...] generalmente las fechas
  las estimas mal. [...] no pongas que algo tiene que ser en tal día." The frozen list stays;
  the calendar goes. This amends "versions of two weeks" above.
- The gaps in the test system are closed after 0.3.1 and before the owner's feedback list (the
  owner's own answer, 9 December 2026, by button in the HyperMe Coordinator session: "Sí, antes
  del feedback"). His words the same evening: "antes de lanzarlo me gustaría tener claro que está
  robustecido el sistema de desarrollo y pruebas. Es decir, que no me vuelvan a llegar tantos:
  'Oye, tengo que probar esto' y que luego falle todo, que no se vean bien, que no conecte
  nada." The three gaps he was shown: driving the built app end to end (spec 671 slices 6 to
  8), the look of the native app (slice 4), and a read-only check of each connector and
  provider against the real service, since tests use fakes. Its list is frozen when it starts.
  The list is [the test-system plan](../plans/2026-12-10-test-system.md) (draft, 10 December
  2026): thirteen threads, "robust" as questions R-1 to R-7 a machine answers, where each
  thing runs (hosted runners first; his Mac only when he is away; no second user and no virtual
  Mac by default), what is cut, and the audit that seeds twenty-one faults.
  At the end of 0.3.1 he also gets an independent audit of how we build against his list:
  behaviour tests, the right APIs, good practice, well-kept libraries, modular code, reuse.
- What reaches the owner is already tested (owner, 9 December 2026: "estas cosas tienen que
  venir ya probadas"; "que pida todos los permisos que hagan falta"). Nothing is given to him to
  try unless a machine ran that same step first and it passed; a permission the testing needs
  is asked of him, once and plainly, instead of skipping the test. Each bug he finds in a
  sitting is counted in [the sittings ledger](../results/sittings-ledger.md) and gets a check.
- Spec 671, the test rig, approved in full by the owner on 8 December 2026, with Q-1 to Q-3 all
  "A": a nightly cloud check every night once built; a nightly job on his Mac reading the timing
  log, with both tables published; a red report opens a public issue with speeds and percentages only (his
  words in [section 12](../../specs/671-test-rig/spec.md)). Slices 0 and 1 are merged; 1b,
  2, 3 and 5 are in 0.3.1 (above); 2b, 4 and 6 to 8 were not in 0.3.1; of them, 2b's field is built (#1224) and its report per kind is
  left (#860).
- Spec 671's CI guards ([#702](https://github.com/AndresHG/hyperme/issues/702)): both Rust
  jobs time the replay suite after the build (`scripts/replay-suite.sh`, under 10 s, AC-5); the
  macOS job builds the app with the release's features and checks its symbols
  (`scripts/release-symbols.sh`, AC-6): a symbol of `hyperme_platform::microphone` must be found
  first, then none of the replay microphone's. The app is built with v0 symbol names, where a
  module may follow a back-reference, so the check looks for the replay modules after one too.
  Neither half sees a replay feature that is on but unused (the linker drops it); the feature
  tree test does.
- Slice 1b ([#753](https://github.com/AndresHG/hyperme/issues/753)): `hyperme-quality run
  --input-delay-ms N` plays each sample through the replay microphone (one input, the "silent"
  late start, at the samples' 24 kHz so no resampler). The harness turns `replay` on only through
  its own `input-delay` feature, off by default: a workspace-wide build unifies the features of
  every member, so a default there would put the replay microphone in the app. Held by
  `release_build::no_replay_in_a_workspace_build` (the feature tree of a workspace build without
  dev-dependencies). Without the feature `--input-delay-ms` is refused, never ignored. CI's
  Linux job lints and runs the harness with the feature on, so its code is compiled somewhere.
- Runtime glue (T-11): a call site in `runtime.rs` that only a running app reaches is held by a
  seam and a test, never by reading: the app's side behind a small trait, the logic over any
  implementation, and a test's fake (`ask_box::BoxApp`, `status_panel::StatusApp`,
  `tasks::LiveSettings`, `connectors::Disconnecting`, `runtime::CardPanel`). The verifier's named
  mutation of each line is applied by hand and turns a test red; `mutants.yml` runs on the diff.
  What stays untested is the app's own implementation of each trait, one call per method.
- An engine in a test binary that reads traces runs under a subscriber of its own
  ([#1279](https://github.com/AndresHG/hyperme/issues/1279)). `tracing` decides once per process
  whether a span is wanted, when a thread first reaches it; with one subscriber alive it asks only
  that thread's own. An engine without one, in a parallel test, switched the dictation's spans off
  for a replay beside it: the text was pasted and its timings were missing. The replay now holds a
  second subscriber for its whole run (`tests/replay_timing.rs` forces that order). The app has
  one subscriber for the whole process, and installing it switches the spans on again for every
  thread (`hyperme-core/tests/trace_install.rs`). `runtime::start` installs it before the engine
  starts (by reading, no test), so a dictation cannot meet this. A span first reached during the
  install itself still can ([#1281](https://github.com/AndresHG/hyperme/issues/1281)).
- The harness's glue (T-13, [#808](https://github.com/AndresHG/hyperme/issues/808),
  [#817](https://github.com/AndresHG/hyperme/issues/817)): both replay paths, frames and late
  input, start a sample through one step (`replay::start`): drain, key-down, wait for Recording.
  "Still working" fails the sample once the engine is free. A Failed before Recording sends an Esc.
  Whatever an earlier sample left (its late transcript included) is forgotten once Recording
  comes. Each case is tested on `start` itself, against a stand-in engine that answers the
  key-down with exactly that case's statuses. A first try repeated real engine runs, betting on
  the engine's random choice between two ready events. On CI and in a lone local run, it took
  only one order every time, so its reach depended on the machine. `run()` itself is
  driven end to end by `tests/run.rs`: the built binary, the `stand-in` speech provider chosen in
  the config, files compared byte for byte with `tests/fixtures/run/`. CI's input-delay step runs
  only `kind(bin)` and `replay::tests::`, so the late half of that test runs with the feature only
  where `binary(run)` is added to that filter.
- The budget report (spec 671, slice 2, [#754](https://github.com/AndresHG/hyperme/issues/754);
  [BUDGETS.md](../BUDGETS.md)): `hyperme-quality budgets` reads the trace store through
  `TraceReader::open_read_only`, which cannot write (read-only flags and `query_only`; no schema,
  writer or retention). With the app running it reads the WAL under the usual shared locks; with
  no `-wal` beside the store it opens `immutable=1`, because a plain read-only open leaves an empty
  `-wal` and a 32 KB `-shm` behind (seen on SQLite 3.54), and reads again if a `-wal` appears
  or the store's length or change time moves meanwhile. It never copies the store. A reader that
  finds the index's header mid-update takes the write slot for microseconds (SQLite's
  `walIndexReadHdr`: exclusive with a writable `-shm`, shared with a read-only one), so a test
  writer with no busy wait failed about 1 run in 20; the test's writer waits as the app's does
  (2 s). A renamed
  root span (20 traces of a root core does not declare) is red, not "no data", and a nightly
  whose report died writes "could not read" even if an old result was left behind. A reader that closes after the app has quit (it closes last) neither checkpoints nor deletes the
  `-wal`; with the read-only flag or `mode=ro` alone SQLite still opens it read-only, so only
  removing both makes a reader that writes. With the app running it also opens the `-shm`
  read-only (`readonly_shm=1`, coordinator's decision): no file beside the store changes; each
  read is one read transaction, and one that cannot get a read mark or cannot repair a header it
  caught mid-update is made again up to ten times and then is "could not read". The option is not in uri.html; a test with the writer in another
  process fails if SQLite ever ignores it (within one process SQLite shares one `-shm` mapping,
  so such a test must cross processes). Its output is numbers and fixed words only, built from a
  struct that holds nothing else. Red, too few, not measured (red) and no data (never green) are
  four states; the store's queries are now functions over a connection, shared by `TraceStore`
  and the reader. The thresholds are agreed from the coordinator's one read of the owner's 30
  days (step 3, 10 December 2026; [results](../results/2026-12-10-budgets-30-days.md), the rules
  and the red days in [BUDGETS.md](../BUDGETS.md)): spec 7.4's starting values, each kept, since
  a line is what the product should hold and the days that miss it stay red (8 of 10 counted
  days red on key-down, [#860](https://github.com/AndresHG/hyperme/issues/860); cards red,
  [#861](https://github.com/AndresHG/hyperme/issues/861), decision card
  [#862](https://github.com/AndresHG/hyperme/issues/862)). `budgets::recorded_days_keep_their_colours`
  rebuilds the table and holds each day's colour and reasons; `each_threshold_is_red_alone`
  holds every line of every rule at and one step over it. The nightly's install is the
  coordinator's (step 5). Q-2 and Q-3 were answered "A" (spec section 12), so no card was
  needed. `scripts/measure-commands.sh` and `measure-questions.sh` take their rows from the report
  (`--each`); `measure-voice-edits.sh` stays on the timing log, whose read path, first token and
  selection read the report does not hold. Voice edits are left out of release to text and
  measured as release to replaced.
- The ledger (spec 671, slice 3, [#755](https://github.com/AndresHG/hyperme/issues/755)):
  `scripts/rig-ledger.sh` prints, per criterion of a spec, what a machine proved on one commit,
  and writes the owner's hands-on steps only from page tests that passed on the build he will
  use (`--steps`). New specs tag every criterion; the CI step `spec tags` holds that. The specs
  that predate it are listed in `specs/tags-not-checked.txt`, a file and not a reading of git
  history, because CI checks out one commit.
- CI's reports reach the ledger (item T-2 of [the test-system plan](../plans/2026-12-10-test-system.md),
  [#764](https://github.com/AndresHG/hyperme/issues/764)). Each job keeps its reports as an
  artifact `rig-reports-<runner>`, 14 days, also on a red run: nextest's JUnit (`linux`,
  `macos`; nextest's `ci` profile), the page tests' JSON (`pages`), `swift test`'s output
  (`swift-macos`), every test script run through `rig-ledger.sh --record-shell` (`scripts-linux`,
  `lint`, `macos`) and the app start's verdict (`app-start`, one case per check). Each folder's
  `commit` file names the merge commit the job tested, then the pull request's head; a report is
  read for either, and a page report naming the merge commit only when its folder names the head.
  `sh scripts/rig-ledger.sh --from-ci <head> specs/<n>-<slug>` downloads the newest finished run of this repository's own
  CI (not a fork's run of the same commit, nor another workflow) and its reports of that commit into `target/rig-reports-ci/<sha>/` (emptied first) and judges
  them with the same rules; `--steps … --from-ci <build>` does the same for the owner's list.
  A page report counts an image comparison only when it says it compared images
  (`config.metadata.snapshots: compared`, written by the page config): the Linux job passes
  `--ignore-snapshots`, so a page test whose file shows a snapshot matcher, directly or through a
  helper of the file or of a local module, reads "not run" there; behaviour-only tests count. A
  Swift case counts only when its test bundle finished. A P1 or P2 step whose machine half is a
  script (`machine: scripts/x.sh`) takes its steps from `sh scripts/x.sh --steps` (`step: …` and
  `see: …` lines), only when the script passed on the build and the checkout is that build.
  A test script that prints no `ok <case>` line has nothing a tag can name: its record keeps its
  exit code only, and a tag on it reads "not run".
- The look on the runner (spec 671 slice 4, item T-5 of the test-system plan,
  [#908](https://github.com/AndresHG/hyperme/issues/908)): the "Look" workflow
  (`.github/workflows/pages-look.yml`, a file of its own beside `ci.yml`) compares every
  approved page image on `macos-26` and the bubble's offscreen renders, on each pull request that
  can change them and each push to master. The approved images and the bubble's references are
  made on that runner by "Approve images" (`approve-images.yml`, by hand or by the label
  "approve images"), never on a developer's Mac, and committed by the thread; it has read
  permission only. Its choice `motions` (#1243) makes no approved image: it records the native quick
  panel opening, hopping, switching tab and closing from the runner's own screen, the window's shadow
  included, for the design gate (`QuickPanelMotionFrames.swift`; artifact `quick-panel-motions`). Both keep a side-by-side sheet as an artifact (`app/ui-tests/sheet.mjs`, no
  package). The page comparison is Playwright's `ssim-cie94` at 0 differing pixels: pixelmatch
  at 0.2% let a 2-point change of a card's corner radius through on every image (it skips
  anti-aliased pixels), while one machine renders byte for byte the same run to run
  ([results](../results/2026-12-11-look-on-runner.md)); `scripts/look-shots.sh` fails when an
  approved page image was compared by no test. Each bubble render prints the reference
  it compared with, and `scripts/look-renders.sh` fails when a reference goes uncompared, when
  the renders differ from `Tests/HyperReferences/renders.txt`, or when recording is on. The
  ledger's `--from-ci` reads only `ci.yml`'s runs, so the Look reports (`rig-reports-pages-look`,
  `-bubble-references`, `-look-scripts`) do not reach it yet.
  Merged on 11 December 2026 (PR 909): each run compares all 150 approved page images and 130
  bubble renders against 114 reference files on `macos-26`, and `look-shots.sh` guards the
  comparison. Its first day found two wrong test fixtures, which had made wrong approved images
  ([#946](https://github.com/AndresHG/hyperme/issues/946)). Left open: [#937](https://github.com/AndresHG/hyperme/issues/937) to [#941](https://github.com/AndresHG/hyperme/issues/941) (the CI side) and
  [#943](https://github.com/AndresHG/hyperme/issues/943) to [#945](https://github.com/AndresHG/hyperme/issues/945) (what the images show; #944 and #945 are decision cards).
  Its first 11 push runs on master (11 and 12 December) were 3 green, 3 red on a page test with
  no page change and 5 cancelled ([results](../results/2026-12-13-look-on-master.md)); the two
  tests were fixed at their cause in [#977](https://github.com/AndresHG/hyperme/issues/977)
  (a page's clock in the test, not real time; the radios macOS draws hidden from the image, their state checked).
- Master's health in one place ([#977](https://github.com/AndresHG/hyperme/issues/977), 13 December 2026, from the audit of PR 972). The
  morning report, after the nightly jobs, lists every run on master's head started by push or
  schedule, red and cancelled ones by name (`scripts/master-checks.sh report`); cancelled is red.
  `master-report.yml` keeps one issue, "Master checks are red": a push run on master that
  failed, or was cancelled with nothing to re-run it, or cancelled again after its re-run, opens
  or adds to it; a green run closes it once every workflow's newest push run on master is green.
  `rerun-cancelled.yml` re-runs a Mac job no runner took for CI, End to end, Look and Rig build
  (#964), the nightly App start and Live rig (#1008: the nightly App start of 14 December
  2026 lost its runner and stayed red), and Release rehearsal, Update test and Upgrade fixtures (an
  Update test of 22 December 2026 lost its runner and nobody re-ran it); the list is `RERUN_WORKFLOWS` in `scripts/ci-runs-lib.sh`,
  which also holds the job rule both scripts read. `scripts/ci-wiring.sh`, in CI, fails when a
  Mac workflow on push to master, on a schedule (a nightly runs on master too) or on pull requests
  is left out of either list, or a master one is followed by no report, or a `scripts/test-*.sh` is run by no workflow.
  A Mac job "no runner took" is GitHub's arm64 capacity, not the repository (#1017): such jobs
  carry GitHub's annotation "The job was not acquired by Runner of type hosted even after
  multiple attempts" and are cancelled at exactly 15 minutes of queue time, whatever the job's
  `timeout-minutes`; `macos-latest` is the same `macos-26` arm64 pool, so no label change helps.
- The self-hosted runner on the owner's Mac takes only `rust-macos` and `swift-macos`
  (`docs/RUNNER.md`, #1058). A test that needs a window animation cannot pass there while every
  display sleeps (#1111). The Swift job checks for an awake display first and otherwise hands its
  tests to `swift-macos-hosted`, whose pass the gate then requires. A test is never skipped for
  it, and the owner's power settings are never changed for it.
  From 10 to 16 December 2026 nine such jobs (App start, Live rig, Look) were cancelled. R-3
  names such a night ("no hosted runner") and judges the night before, whose age still counts:
  late past 36 hours since a night that ran, red past 60; a real failure is red as before.
  `e2e.yml` checks every test `scripts/rig-e2e-lib.sh` lists for the job's half (`tests_of`, so a
  test added there is checked with no change to the workflow), runs on a change to `rig/google/**`, and keeps
  the Google stand-in's record and the packet capture (#999; `scripts/test-e2e-workflow.sh` runs the
  step itself against a stand-in).
- A pull request in draft starts no Mac job, hosted or on the owner's Mac (#1240, 22 December
  2026: hosted Macs were short, 19 jobs cancelled that day without one). Its Linux jobs and scans
  run, and no `CI gate` of its own is ever green: when all of them passed the gate is skipped, a grey
  line that reads `'Draft, not judged' && 'CI gate'` (GitHub works out a job's name only when it
  runs), and when one failed or was cancelled it is a red `CI gate`. No skipped check is ever called
  `CI gate`: a pull request just made ready shows none, or the red one its draft had, until its own run
  answers. Grey is not a pass, though GitHub and the exit code of `gh pr checks`
  count it as one: `gh pr checks <n> --json name,bucket --jq '.[] | select(.name == "CI gate").bucket'`
  must print `pass`. A red gate names a Mac job GitHub gave no machine as "not run: no Mac", apart
  from what failed. "Ready for review"
  starts the full set on that head; re-running the draft's run does not, because a re-run keeps
  the old event, and it would cancel the ready run of that workflow: only CI has a gate that shows
  it. Work that is still being pushed to stays in draft; a label or a run by hand
  starts its Mac on a draft as on any other. `scripts/ci-wiring.sh` holds a new workflow to it: a
  Mac job on pull requests needs `if: github.event.pull_request.draft != true` and the types
  `[opened, synchronize, reopened, ready_for_review]`, never `converted_to_draft`, whose run would
  cancel the one under way.
  The check reads the workflows with a YAML parser (Ruby's, then jq): two reviews found ordinary
  layouts that a reader made of patterns let through.
- CI installs one fixed Rust version (#1336), pinned in each workflow as
  `dtolnay/rust-toolchain@<version>` and held to `rust=` in `scripts/ci-wiring.sh`, which fails on
  any other, `stable` included. It is not a `rust-toolchain.toml`: that would also change, and
  download, the Rust of everyone who builds here, so a build on a Mac still uses its own. Who raises
  it and when: [CONTRIBUTING.md](../../CONTRIBUTING.md), "Pull requests".
- 0.3.0 was published on 9 December 2026 from 1ad7d11, after the owner's re-check of that build
  passed. What was left of the milestone moved to 0.3.1, among it the quarantine's gaps
  (#731 to #734).
- The owner's worry of 9 December 2026: too much is tested on him instead of automatically. The
  answers are the rule above ("already tested"), the four rig slices in 0.3.1 and the
  sittings ledger.
- The 0.2.1 list was closed on 8 December 2026 and its leftovers moved to the 0.3.1 milestone
  (owner: "we can move them to 0.3.1, right?").
- The 0.2.0 release page and its `latest.json` stay as published. Its keychain line understates
  the prompts, and the corrected wording goes into the 0.3.0 notes only (owner, 8 December 2026:
  "we can leave that line it is fine"; [#690](https://github.com/AndresHG/hyperme/issues/690), [#716](https://github.com/AndresHG/hyperme/issues/716)).
- Faster checks, free changes only, merged on 8 December 2026 ([results](../results/2026-12-08-build-and-check-speed.md)):
  documentation-only pull requests skip the Rust and page jobs behind one `CI gate` check
  (PR 673, with its guard fixed in PR 714); less debug information in development and test
  builds (PR 680); the page tests run in Playwright's own image (PR 718); `cargo nextest` runs
  the Rust tests and the Mac job is split into a Rust job and a Swift job (PR 681); unreliable
  Rust tests go to `.config/quarantine.txt` with an owner and an expiry date, still run and
  reported (PR 687). On Linux a quarantined `hyperme-devtrace` test is also run and reported
  with the developer trace features, which the blocking step leaves it out of
  ([#731](https://github.com/AndresHG/hyperme/issues/731)).
  A documentation-only pull request skips the Rust jobs, so the plan checks
  the quarantine list for it and an expired entry turns it red
  ([#732](https://github.com/AndresHG/hyperme/issues/732)).
  A release runs CI's test command, quarantine included, and prints a
  quarantined test that fails ([#733](https://github.com/AndresHG/hyperme/issues/733); the
  coordinator's default of 9 December 2026). The list and its check take page
  and Swift tests too, and `CONTRIBUTING.md` documents the quarantine
  ([#734](https://github.com/AndresHG/hyperme/issues/734), card
  [#774](https://github.com/AndresHG/hyperme/issues/774)); running them apart is
  [#784](https://github.com/AndresHG/hyperme/issues/784), after 0.3.1.
  The Swift job runs only when a change can affect the Swift package (`scripts/ci-swift.sh`:
  the package, `.github/`, the CI scripts, `.gitattributes`; always on manual runs, and on `master` unless its pull request already passed it on the same content),
  and it tests a copy of the package outside the checkout, so a read from elsewhere in the
  repository fails on the pull request that adds it; the gate expects the job from the plan's
  `swift` answer ([#708](https://github.com/AndresHG/hyperme/issues/708)).
  On `master`, each Mac job is skipped when the merged pull request's own run already passed
  that same job on exactly the same content: each pull request run records the tree it tests
  as an artifact, and `scripts/ci-master-mac.sh` looks it up; anything unsure runs the job. The
  Linux jobs still run on every merge with code, and the gate on every merge ([#721](https://github.com/AndresHG/hyperme/issues/721),
  card [#800](https://github.com/AndresHG/hyperme/issues/800), default and veto).
  A job the pull request skipped is never vouched for: when a pull request that did not need the
  Swift job merges, `master` runs it. That run is now the only place where a new macOS runner
  image (Xcode, the Swift toolchain) that breaks the Swift tests is seen, apart from the next pull
  request that touches the package; a pull request that skipped the job does not see it.
  A push to `master` skips the code jobs, the Mac ones included, when only documents changed since
  the newest `master` commit whose push run of `ci.yml` passed (`scripts/ci-master-code.sh`).
  It never compares with the previous push: a newer push replaces a waiting run, so code no run
  checked is still in the difference and runs everything. While `master`'s last code has not
  passed yet, a document merge therefore still takes Macs. Such a run keeps no test reports, so a
  candidate on that commit needs `ci.yml` started by hand
  ([#1422](https://github.com/AndresHG/hyperme/issues/1422)).
  Pull requests restore the Mac caches `master` saves, and `master` now runs its Mac jobs less
  often, so a pull request may start from an older Mac cache and build more. The Rust Mac job's
  time before the change is in `docs/results/2026-12-10-ci-mac-times.md`; compare against it
  after a few days of merges ([#815](https://github.com/AndresHG/hyperme/issues/815)).
  The documentation-only guard fails safe: every `include!`, `include_str`, `include_bytes`
  and `path` attribute must be one plain shape (a plain string, no escape, no line break) or the
  guard fails, and every `.rs` file is code wherever it sits
  ([#711](https://github.com/AndresHG/hyperme/issues/711)). It searches a copy with comments
  and literals blanked. Behind it, both Rust jobs read rustc's own list of the files each compile
  read (`scripts/ci-build-reads.sh`) and fail on any file the rule treats as documentation, so a
  macro, attribute or Cargo setting the text search misses is still caught when the code that
  adds it is built. It runs as each Rust job's last step, so every compile of the job is seen,
  and fails if it resolves nothing. The shape list is the fast path; the backstop maps each
  path read to the letter case git tracks before it looks, so on a Mac, whose file system ignores
  case, a wrongly cased path (`DOCS/x.md`) in code only the Mac compiles fails the build too; its
  cases run in the Mac job ([#816](https://github.com/AndresHG/hyperme/issues/816), T-2 AC-8). A file counts as documentation if it is, as written or where a link leads. Known
  limits: code no CI job compiles (another platform, a feature not built), doc tests (rustdoc
  writes no list), and what a build script, a proc macro or a test reads while it runs (a build
  script that reads a document without `rerun-if-changed` is seen nowhere); none of these reads
  a document today. And `continue-on-error` on a whole job would let any of its checks fail
  unseen; no job uses it.
- sccache (one compile cache shared by worktrees) was measured on 8 December 2026 and not
  adopted: 102 s with no cache, 129 s filling it, 119 s from a full cache in a second worktree;
  273 of 675 compiler calls cannot be cached ([results](../results/2026-12-08-build-and-check-speed.md), one pass
  on a busy machine). Nothing was bought; a larger Mac runner was priced and not bought.
- Issue 902's fix (PR 913) is held by a wiring test since 11 December 2026 (PR 919):
  `sheet_ask` hands its effects to `sheet_ask_in` through a small `BoxApp` trait, so a test
  drives the ask box's own wiring; three mutations of it had passed every test. It drives only
  the named day question, not the unnamed one ([#933](https://github.com/AndresHG/hyperme/issues/933)).
- What 11 December 2026 taught. Hosted macOS runners are the bottleneck: jobs waited 30 to 60
  minutes for one, and one update-test Mac job was cancelled with no runner ever assigned
  (PR 931). The hands-on pass of the candidate on the owner's Mac needed him about six times;
  T-6 slice 7 (end to end on a hosted Mac) is meant to remove that. And a session could not
  run step P-1: the quality harness reads a key only from `OPENAI_API_KEY` or the installed
  app's Keychain item, never the test copy's ([#950](https://github.com/AndresHG/hyperme/issues/950)).
- The two daily rounds of questions are at 9:00 and 19:00; anything that blocks a release
  still comes at once (owner, 8 December 2026, same section, answer 7).

## Rules

**Only the coordinator** asks the owner, installs, touches his running copy, and hands out the
screen. A thread that needs any of these asks the coordinator.

**Approved images come from the runner.** Page images and the bubble's references are made by
the "Approve images" workflow on `macos-26`, never by `npm run update` or `HYPER_RECORD=1` on a
Mac, and a pull request that changes the look commits that run's images and links its sheet for
the design gate (spec 671, R-25).

**Installing his copy** (`~/Applications/HyperMe.app`):

1. Only on his own words, typed in the coordinator's session ("Install it"). A relayed yes does
   not count. Stopping or reopening his copy without an install needs the same, each time.
2. Build the commit with `CARGO_INCREMENTAL=0` and the `custom-protocol` feature.
3. Keep a dated copy of his `config.toml` ([config-rollback.md](../config-rollback.md)).
4. Stop his copy by its pid, checked first, never by name. Then
   `sh scripts/bundle-macos.sh --no-build`.
5. Check the installed commit: `defaults read ~/Applications/HyperMe.app/Contents/Info
   HyperMeGitCommit`. Then `open ~/Applications/HyperMe.app`, with the display on.
6. After two minutes check: Hyper's window is there ([#602](https://github.com/AndresHG/hyperme/issues/602): with the display
   off at launch Hyper was never built), memory and CPU are at idle, and his config still
   holds his model choices. (The 0.3 preview switch, `[preview] v0_3`, is retired since PR 696.)
7. At most one install a day, of a build the verifier has checked
   ([how we build](../research/2026-12-08-how-we-build.md), section 6).

**Test copies.** Copy the binary to `$TMPDIR`, sign it with `sign_test_binary`
(`scripts/signing.sh`), start it, and stop it by its own pid. One at a time, only in the slot
the coordinator gives, and no window unless the check needs one. A test copy listened to the same
key as his app, so it recorded and pasted beside it ([0.2 plan](../plans/2026-11-29-v0-2.md)); on
10 December 2026 a build a measuring script started from `target/` recorded five of his
dictations while his app was closed. Since T-1 of the [test-system list](../plans/2026-12-10-test-system.md)
no test copy of either kind (a build by its place, or the dev app) starts a global key listener or
holds a card's Enter and Esc unless started with `HYPERME_DEV_KEYS=1`: `global_keys.rs` is the
only file that starts a listener or makes the card-key tap, and both need a `Permit` that a test
copy without the switch never gets; no launching script passes the switch (card [#842](https://github.com/AndresHG/hyperme/issues/842)'s default,
[#845](https://github.com/AndresHG/hyperme/issues/845)); measuring scripts tap the key inside the app
(`HYPERME_PERF_TAPS`), which no listener gates. So an idle measurement of a test copy
(`measure-idle.sh`, `gate-391.sh`'s idle windows, T-9) leaves out the three listen-only event taps
the installed app runs: compare only builds that both contain T-1, and read an absolute idle number
as slightly under the installed app's. Every script that launches a copy exports
`HYPERME_REQUIRE_TEST_COPY=1` (and passes it with `open --env`, as `open` hands over no shell
variable), and an installed copy started with it exits with status 3 before its crash hook, data
folder, keychain or log is touched ([#820](https://github.com/AndresHG/hyperme/issues/820);
`main`'s `head`; `launch_scripts_tests.rs` holds every launching script). A test copy's logs go to
`~/Library/Logs/HyperMe Dev`: `warnings.log`, `crashes/`, `permissions.log` and `timing.tsv`.
`main`'s `head` makes the one `install::LogFolder` once, and hands it to the crash hook and, as
managed state, to every log writer and reader (Diagnostics, Report a problem, Settings); no other
file names a log path. The installed app keeps `~/Library/Logs/HyperMe`
([#843](https://github.com/AndresHG/hyperme/issues/843)). Known and not changed by T-1: a copy by
its place reads the installed app's provider keys, read-only
([#898](https://github.com/AndresHG/hyperme/issues/898)); `measure-voice-edits.sh` and
`measure-commands.sh` read and write `~/Library/Logs/HyperMe`, since they measure the installed
app; and an installed app under a path containing `/target/` is judged a test copy, so it now also
listens to no key.
A copy of a release bundle (`ditto`, `cp -R`) keeps the release's `hyperme://` declaration, and
its first launch registers it with Launch Services, which may then send his links to the copy
([#835](https://github.com/AndresHG/hyperme/issues/835)). So a script that copies a bundle for a
test runs `strip_url_scheme` (`scripts/signing.sh`) on the copy before its first launch: it
removes `CFBundleURLTypes`, refuses a copy it cannot write, and signs the copy again ad hoc. It
changes only a test copy, by `sign_test_binary`'s rules for a place: under the repository's
`target/` or `$TMPDIR`, inside no other bundle, and never in an Applications folder (whatever the
identifier), so it cannot touch the installed app;
`launch_scripts_tests.rs` holds every script under `scripts/` and `rig/` to calling it before its
first launch and naming where the copy went, `release-macos.sh`'s copy into its disk image (the
release itself) the one exception. The rule is a second net: a copy whose source is a variable not
named `app`, `bundle`, `copy`, `release` or `src` is not seen.
A copy made by hand takes the same step before its first `open`:
`. scripts/signing.sh; strip_url_scheme <copy>`.
`bundle-macos.sh` refuses a `--dest` under a folder it cannot open with exit 2, and its walk over
parent folders stops on `.` and an empty path ([#846](https://github.com/AndresHG/hyperme/issues/846)).
The platform crate's `ListenPermit::check` and `HotkeyListener::start` stay public, as Rust has
no visibility for one other crate; a test holds the workspace so that only `global_keys.rs`, the
platform's hotkey module, its test and its hand-run probe call them.
A `hyperme://` link from outside (`RunEvent::Opened`) that reaches a test copy is dropped
(`connectors::PendingLinks`); the app's own links (a Setup row, an expired account's alert) still
open. A test copy of a fresh build reads his provider keys,
and macOS then shows a keychain password prompt (a new build's signature is new to the
keychain). So a fresh build is never started as a test copy unless he is at the Mac and has
been told first; he clicks Allow, not Always Allow, and no session clicks it (owner's 0.3.0
sitting, 8 December 2026). A test copy that updated itself and restarted closed his installed
copy, as both share one bundle id ([#750](https://github.com/AndresHG/hyperme/issues/750)). So a
test copy never registers the updater (`updater::menu_item`), its menu line says updates are off,
and its Restart (Settings, after an update) and the walkthrough's Relaunch only quit it: it hands
nothing to LaunchServices, and whoever started it starts it again. Each call site is held by a test
that forces the verdict both ways (the real menu item and plugin through Tauri's mock runtime; the
restart and relaunch through a fake that records quit, restart or relaunch). Two exposures stay
outside the code: any launch of a copy registers its bundle under `org.hyperme.HyperMe` with
LaunchServices, and a test copy made by `ditto` of a release bundle declares the `hyperme://`
scheme (`scripts/bundle-macos.sh` declares it only for `~/Applications` or `--register-scheme`), so
a `hyperme://` link can reach either copy. Test copies should not declare it; a test copy ignores
such links since T-1, and a copied bundle loses the declaration with `strip_url_scheme` (above,
[#835](https://github.com/AndresHG/hyperme/issues/835)). Whether a copy is a test copy is judged from its path
(`install::is_test_copy_launch`), once per process: on the path as launched and on where it really
is (links and `..` followed), and either one looking like a test place, or a path that cannot be
followed, makes it a test copy ([#788](https://github.com/AndresHG/hyperme/issues/788); the owner's
card [#819](https://github.com/AndresHG/hyperme/issues/819)). The installed app started the normal
way from an ordinary folder is at the path it was started by, so it stays installed. Known cases
where an installed app would count itself a test copy: its real path (as written or behind a link,
the home folder's included) has a folder named `target`, is under `/tmp`, or is under
`/var/folders/…/T/<name>` with `<name>` other than `AppTranslocation`; or the real path is not
valid UTF-8 or not inside an `.app`. None matches the owner's install. The
verdict is kept in one module static from the first ask, so a bundle moved while the app runs
cannot flip it (a test holds the static). Every place that takes the verdict
(data folder, the two keychains, the walkthrough, the permission notice) asks
`install::running_test_copy`, and a test forces the verdict each way to hold each place. A script
that starts copies resolves the path first and launches the resolved one, as
`scripts/keydown-turns.sh` does; `scripts/test-copy-paths.txt` holds the table both text rules are
tested on. A compiled launcher in a test place that execs the installed binary by its own path, and
a hard link to or a plain copy of a `target/` build placed in an `.app` outside the test places,
count as installed (the rule judges where a program is, never where it came from); since T-1 such a
start from a test script is refused by `HYPERME_REQUIRE_TEST_COPY` (#820). An installed version
older than T-1 does not know the variable and is not protected.

**The dev app** ([#841](https://github.com/AndresHG/hyperme/issues/841)) is the test copy as an
application of its own, so desktop tools can click in it and macOS keeps its grants apart:
`scripts/bundle-macos.sh --dev --dest <scratch folder>` builds `HyperMe Dev.app`, identifier
`org.hyperme.HyperMe.dev`, name "HyperMe Dev", no `hyperme://`, signed by the same local rules
under its own identifier. `--dev` refuses no `--dest`, a `--dest` at or under `~/Applications` or
`/Applications` (folders compared by device and inode, so `//`, the startup disk under `/Volumes`,
the `/System/Volumes/Data` firmlink, a link or another case are the same folder; `~/Applications`
by `$HOME` and by the user database), `--register-scheme` and `--identity`; `--binary` (the tests'
stand-in binary) never bundles into either folder. The app also
judges itself by the identifier in its Info.plist (`install::kind_of_launch`): any identifier but
`org.hyperme.HyperMe` is the dev app, a test copy wherever it runs, `~/Applications` included; an
Info.plist that is missing or unreadable changes nothing, so the installed app never flips. It
takes every test-copy rule above (data folder `HyperMe Dev`, no updater, no relaunch, connector
tokens under `ai.hyperme.connector.dev`), keeps provider keys of its own under keychain service
`HyperMe Dev` (writable; it never names the owner's `HyperMe` item, so it never reads, migrates or
rewrites his keys and causes no keychain prompt for them), and starts no global key listener
(dictation key, command key, quick-sheet shortcut), nor holds ⌥Space back (#1493), unless started with
`open --env HYPERME_DEV_KEYS=1` (default of card [#842](https://github.com/AndresHG/hyperme/issues/842)).
Its first run asks for its own Microphone, Accessibility and Input Monitoring once; the numbered steps are
in the pull request for #841. The normal bundle's Info.plist is held byte for byte to
`app/src-tauri/tests/fixtures/bundle-plist/` (master d88ec96); never regenerate those fixtures from
the script. Its logs go to `~/Library/Logs/HyperMe Dev` since T-1 (#843).

**A folder of its own** ([#1575](https://github.com/AndresHG/hyperme/issues/1575)). A test copy built from
a branch whose files are newer than master's is opened with `open --env HYPERME_DEV_DATA=<absolute path>`:
its data goes there and its logs and crash files in its `logs`, so the shared `HyperMe Dev` folder stays
readable by the other copies. A path that is, holds or is inside a folder of HyperMe or HyperMe Dev is
refused with exit status 3, and so is a folder with a link to one in it. The installed app ignores the
variable. What does not move: the keychain (the dev app reads its own entries, a test copy by its place
the installed app's, read only); what macOS and WebKit keep by the bundle's identifier; a file saved to
Downloads; the developer's log files that a variable names; and `hyperme-quality`, a separate tool, which
reads the installed app's folder unless told otherwise. New code finds the folder with `runtime::data_dir`.

**The dev app's first run** ([#849](https://github.com/AndresHG/hyperme/issues/849), after the
owner's run of 10 December 2026). Its name comes from one place, `install::app_name` ("HyperMe
Dev"; "HyperMe" for the installed app and a test copy by its place), and every text that tells the
person which app to find in System Settings (the walkthrough's permission and microphone steps,
Settings → Setup check), and the walkthrough and Home window titles, take it from there; the
installed app's texts are held unchanged by the page tests. Without `HYPERME_DEV_KEYS=1` its Try
it step says it does not listen to the dictation key and Done is ready (card
[#850](https://github.com/AndresHG/hyperme/issues/850)). It reads Input Monitoring from macOS's
own answer only (`CGPreflightListenEventAccess`), never from a tap that can be created: a tap can be
created with Accessibility alone and while no key arrives (#692), which showed "Allowed" with no
Input Monitoring row and hid the button that asks. Every "Open Settings"/"Open" for Accessibility or
Input Monitoring in the dev app first makes macOS's asking call, the one that adds its own row.
There is no "walkthrough done" mark: the walkthrough opens at launch when a permission or key is
missing or a resume file names a screen; a test copy, the dev app included, opens it at launch only
with `HYPERME_WALKTHROUGH`. `HYPERME_NO_WALKTHROUGH=1` writes and removes nothing; closing the
window removes the resume file (next time it starts at Welcome); ⌘Q keeps it. After an Input Monitoring grant
the dev app may need starting again; its Relaunch only quits (#750) and macOS's "Quit & Reopen"
starts it without the walkthrough, so start it again with `HYPERME_WALKTHROUGH=1` (it resumes on
Permissions); how the app itself should say so is
[#854](https://github.com/AndresHG/hyperme/issues/854). Apple identifies a
grant by bundle ID and code requirement (the privacy-preferences MDM payload), so the two apps are
two entries; what System Settings names a row, and what the TCC database held, nobody reads.

**The app start on a clean Mac** ([#848](https://github.com/AndresHG/hyperme/issues/848), the
first piece of layer 2 of [how we test](../research/2026-12-10-how-we-test.md)):
`.github/workflows/app-start.yml` builds the dev app on `macos-26`, starts it with `open` and
`HYPERME_WALKTHROUGH=1` (so it inherits no grant of the shell and opens the walkthrough as a new
user's first start does), and `scripts/rig-app-start.sh` checks it from outside: alive 30 s with
no crash report, `HyperMe Dev` created and nothing under the installed app's names in `~/Library`,
the walkthrough and the bubble on screen (window server list, read by the job's shell, which the
image allows to read window names), the walkthrough's capture not blank, no window of another
process (a permission prompt), no packet of the app or its WebKit helpers on any interface
(`tcpdump -i pktap,all -k`, which names each packet's process, with a positive control of the
script's own request), an exit within 15 s of a quit Apple Event with no helper left, and no crash
report (waited for 60 s: ReportCrash takes about 30 s to write the app's; a program that crashes on
purpose first proves the runner writes reports at all). Known fault #855 (the morning card's event
tap raises a system prompt at first start) is pinned by its two exact prompt names. Each
check writes one line; one that did not run is red. The verdict is `rig/probe/verdict.sh`,
tested on made-up results by `rig/probe/test-verdict.sh` ([#867](https://github.com/AndresHG/hyperme/issues/867)),
and only a crash report written during the run proves the runner writes them. It runs on every pull request with code (not
only app paths: the core and providers run at start too) as the `app-start` job of `ci.yml`,
under the CI gate, which reads a cancelled run (no runner acquired) as red; nightly on master;
and by hand. Not covered: a microphone, the dictation key, real permission dialogs, keys and
sign-ins, the installed app's updater, runs longer than 30 s. The evidence copies the dev app's
own `~/Library/Logs/HyperMe Dev`; a `~/Library/Logs/HyperMe` after the run is reported as #843
back.

**The rig build** (spec 671 slice 6, T-6): `cargo build -p hyperme-app --features rig` and
`HYPERME_RIG=<scenario.toml>` start a copy whose data and logs go only to the scenario's folders,
whose keys are in memory (`KeychainStore::in_memory`, a count of every real Keychain call), whose
speech and cleanup are the app's own clients talking to loopback stand-ins that answer the
scenario's words, and whose dictation key is pressed by the scenario. It refuses, with exit 2 and
`REFUSED`, unless it runs on a GitHub-hosted macOS runner (both variables, a macOS image, the
login user `runner`), and refuses a scenario folder that is, is inside or holds a real HyperMe's
(`rig::check_folders`). The workflow `rig-build.yml` lints the feature, runs all the app's tests
with it (a filter by name left two out, #1596), runs
`scripts/test-rig-guards.sh` against the build, and makes one sealed run
(`scripts/rig-sealed.sh`). Never in a release: `scripts/release-symbols.sh` fails on the rig's
symbols, and `release_build.rs` on the feature. What differs from the design is in
[design.md 6.1](../../specs/671-test-rig/design.md). Merged on 11 December 2026 (PR 932).

**A clock a test moves, and a task store that fails** (spec 1291, slice 1a): `POST /rig/clock/<ms>`
sets the clock of the daily tasks, the scheduler and the runtime ahead and posts a wake, so no test
waits for real minutes; `POST /rig/task-store-fault/<on|off>` makes every read and write of the task
store fail. Both are in `rig/clock.rs`, with `/rig/presence/<event>` (who is at the Mac),
`/rig/untouched/<s>` (a card left alone that much longer) and `/rig/card-return/<keep|send>` (↵ pressed
for a card that has changed since). `/rig/google/event/<id>/<s>` (an event of the stand-in's calendar moved
to that time, seen at the next sync) is in `rig.rs` and `rig/google.rs`. Who uses the microphone is
scripted too (`rig/call.rs`): nobody, until `/rig/call/start/<app>/<s>` says that an app has used it for
that many seconds, `/rig/call/end/<app>` that it let go, and `/rig/call/meeting/<s|off>` that HyperMe
records a meeting. A scripted meeting's own call (`/rig/meeting/call`) is on that same sensor, and its
recorder runs on that moved clock. In a release the app's clock (`tasks::AppClock`) is `MacClock`
itself. Everything else (voice commands, mail, Chat, Calendar, the event card, connector settings, the
pages) still reads the real clock, and a clock set back plans again what it already showed.

**End to end** (spec 671 slice 7, T-6): the workflow `e2e.yml` builds the rig build with the
end-to-end driver's two plugins (`tauri-plugin-wdio` and `-webdriver` 1.5.1, behind `rig`,
granted by `app/src-tauri/rig/tauri.rig.json` passed as `TAURI_CONFIG`) and runs
`scripts/rig-e2e.sh` on every pull request that touches the app: Home opens as one window and
closes, twice; a setting changed in the page reaches the scenario's `config.toml`; a question
typed after the name reaches Chat without it, read in the store and on the page; a scripted
dictation reaches History; Restart in Settings quits the test copy.

**Its five parts** ([#1496](https://github.com/AndresHG/HyperMe/issues/1496), 25 December 2026; the
third on 27 December 2026): the job took up to 34 of its 45 minutes, so it became two jobs, and with 0.4's
alerts (24 minutes by themselves) three, each on a Mac of its own, that build the same and run one part of
the tests each (the script calls a part a half); a red or lost part does not stop the others. The unit is a
start of the app, never cut: `half_of_start` in `scripts/rig-e2e-lib.sh` is the one place that says
which part a start is in. A test on an existing start needs nothing more; a new start needs its line
there, and without it `scripts/test-rig-e2e.sh` and `scripts/test-e2e-workflow.sh` are red on Linux.
`scripts/ci-wiring.sh` is red when the workflow's matrix and the script's halves differ. By hand,
`scripts/rig-e2e.sh` with no half runs everything.

Balanced by time, from the log of one green run of PR 1484 (25 December 2026, macos-26), before the third part:

| Part | Starts | Tests | Their time | The job, estimated |
| --- | --- | --- | --- | --- |
| 1 | `main` to `dayturn` | 66 | 14.0 min, and 1.1 for "HyperMe opens itself again" | 19 min |
| 2 | `tabturn` to `stall` | 45 | 15.3 min | 19 min |

The slowest starts are `dayturn` (3.9 min), `tabturn` (3.0) and `chat` (2.9); setting up and building
take about 4 minutes in each job. A new start goes in the half with less time.
Not in those times: `giveway` (spec 1291) and `deep` (spec 507) in part 1; `rebuild` (#1429), `deepred`
(spec 507), `meetings` (spec 1293), `pause` and `calendar` (spec 1291) in part 2. Part 3 holds `cards` (0.4's
alerts, 24 minutes) and `websheet`, whose Google account gives the end check a record. With 0.4's
three rows together (run 52053218171, 27 December 2026) the parts took 30, 41 and 30 minutes; `countdown` and
`stall`, 4 minutes, then moved from part 2 to part 1, which leaves about 28 minutes of tests in each and 5 to 7
to set up. Measured on the row with the live text (run 52177144222), the tests took 26, 28 and 25 minutes.
The checks of Claude Code (spec 507-check-it) add about 19 tests to `deep`, so `deep` is a fourth
part: about 20, 28 and 25 minutes of tests in the first three by that run, and 6 in the fourth before
those tests, whose time is not measured yet. `rebuildmorning` (#1429 with the morning card
up, about 3 minutes, not measured yet) went to part 1, the shortest of the first three.
`agent`, `agenttwo` and `agentslow` (0.5, spec 922; 45 tests) are a fifth part, not timed yet: in part 2, already the longest,
a slow one would take the other tests down with it. It starts one more hosted Mac in every round, of the five the
repository gets at once. Once timed, they can join part 4 if both fit in about 25 minutes.
On a green run of 29 December 2026 the four jobs took 28, 35, 30 and 14 minutes. So `meetdisk` (spec 1293,
AC-36: a lost side and a full disk, about 3 minutes, not measured yet) is in part 4 and not beside `meetings`. Its
sound goes to a disk image of 1.2 GB that `rig-e2e.sh` makes for that start and takes away at the next one and on every exit.
On a green run of 1 January 2027 (run 53058400777) the four jobs took 31, 34, 30 and 17 minutes, near the 35 at which a
part is balanced again. So `hidden` (4.7 min) and `chat` (3.0) moved from part 2 to part 4, and `knowledge` (spec 12, not
measured yet) is in part 4 and not in part 3.

What read the whole run is read in each part: its Google record, its Keychain count, its packets and
the tools the app started. The first part's check is `the_first_half_saw_nothing_forbidden`, the
third's `the_alerts_part_saw_nothing_forbidden`, the fourth's `the_deep_part_saw_nothing_forbidden`, the fifth's `the_agent_part_saw_nothing_forbidden`, the second's are the older `the_google_stand_in_saw_nothing_forbidden` and `the_apps_tools_are_the_systems`.
A lost part is re-run alone by `rerun-cancelled.yml`. The reports are `rig-reports-e2e-1of5` to
`rig-reports-e2e-5of5`: download each into a folder of its own under `<reports>` (as `gh run download`
does) for `rig-ledger.sh --reports <reports>`. Each report says its part in its second line
(`# part 1 of 5`), so whatever the folders are called, every end-to-end test fails when one part is
missing, or when a report and its folder name different parts.

Of the 11 December hands-on steps:
- M-14 is proven for the test copy;
- M-9 is proven with a stand-in model, but not through the real model stage;
- M-1 (native menu), M-3 (needs a mail connector in the scenario), and M-7, M-8 and M-10 (need a
  stand-in that answers with tool calls) still need the owner's Mac, until #953.

A stand-in Google connector for the rig is specified in
[spec 975](../../specs/975-rig-mail-standin/spec.md) (approved by the owner, 13 December 2026): a
loopback MCP server with Google's tools, its OAuth end points, invented seed data, scripts (slow,
failing, Gmail's approval card, a sign-in with Drafts unticked) and a record of every call. It
would move M-2 to M-6, M-11, M-12 and O-16 to O-19 onto the end-to-end run, give #968 and #970
their checks and the Save fault (#978) a check that may reproduce it. Linear (O-21, O-22) is #979. Its section 9 proposes the rule for the owner's feedback list (card #976): each item
that changes what the user sees brings a machine check of the running app, and a tool limit is
never a reason to hand a step to the owner. Slice 1 moved the connector tests' fake MCP server
into the crate `crates/hyperme-standin` (the tests and examples depend on it; it has no HTTP
client) and gave it Google mode: accounts by token, a seed, the forbidden tools refused and
marked, and the record at `/rig/calls`. Of the seven MACHINE steps of 0.3.1, slices 3 to 6 make
only M-3 unattended (spec section 7.7). Slice 2 moved the fake OAuth server in too (`hyperme_standin::oauth`),
which plays Google's sign-in for the stand-in with a `grant_only` script, and added per-tool
scripts: a delay, a failure (HTTP 503 or a tool error) and Gmail's approval form. Slice 3 connects
it to the rig: a scenario's `[google]` (a seed in `rig/google/`, accounts, scripts) starts it in
`rig::prepare` on fresh loopback ports and refuses the scenario if it cannot start; the accounts
go into the first config as the setup sheet adds them, an invented client and each account's
refresh token into the in-memory keychain; the seed's dates are moved by whole days so its newest
inbox message falls in the day before the run starts (`rig::google::dated_to`, #1072), so a fixed
seed never falls out of the 14-day mail cache; and `connectors::app_registry`, now the only place the
app builds its connector registry (a source test holds it to one), moves the Google preset's five
addresses to the stand-in and nothing else. The E2E run starts it with one account and drives
M-2 to M-6 through the account page's tool selects and Review, and ends with a check that the
record holds no forbidden call, the real Keychain was not called, and a packet capture (with the
same self-check as `rig-app-start.sh`, loopback left out) saw nothing of the app beyond loopback.
A release holds neither the stand-in nor rmcp's server half (`release_build.rs`,
`release-symbols.sh`). Slice 4 (#1007) adds the rig browser: under a scenario every sign-in,
Google's, Linear's and GitHub's, goes through `rig::browser::RigBrowser`. It fetches only the
stand-in's sign-in page and the app's own loopback redirect, and refuses the rest; GitHub's
device page is refused before GitHub is asked for a code. The slice also adds `/rig/marks`
(Hyper's mark and the parked Draft, read through an app handle `setup` keeps under a scenario
only), per-task model ids with `/rig/requests`, and `/rig/drafts`. The E2E run now starts the
app three times: `main`, then `slow` (a slow `get_thread`, and Gmail's approval on
`create_draft`), then `two` (two accounts). Each start has its own folders. Four of its tests run now: M-11's state, M-12, O-17 and
O-19. Three more are written and were seen red on #968 and #978 (O-16, O-18). PR 1003 lists
them, since it fixes both.

For Hyper as an agent (spec 922, slice 1c-3) the stand-ins answer in turn. A scenario's `[[commands]]` takes `after`, the tool
results since the question, so one request gets a call, then another, then the words, `text`, words in the same reply as the call, and `with`, more calls in that reply; `/rig/said` keeps what each request
held. The Google stand-in's `list_events` honours `startTime`, `endTime`, `fullText`, `orderBy`, `pageSize` and
`pageToken`; a seed's `events_a_page` makes pages of a small calendar. A test that acts in the middle of a
request holds it instead of guessing a delay: `POST /rig/hold/searches` keeps the calendar's searches (not the syncs) and `/rig/hold/answers` a
model's answers to what a tool found, until `/rig/hold/off`, 30 s at the most. The start `agent` gets a model that may run the agent from `agent_config`, which edits the run's own
config between two launches, as `automatic_config` does: the shipped catalogue marks none, and `scripts/test-rig-e2e.sh` checks that.
The live job's run 2l uses the same words, calendar and model (`live::agent_card_keeps_focus`, `live::agent_esc_cancels`, `live::agent_words_pasted`, `live::agent_words_placed`,
`live::agent_answer_after_typing`, `live::agent_card_after_typing`, `live::agent_event_takes_return`).

A run is red unless each test of its half reported exactly once (`scripts/test-rig-e2e.sh` proves that
offline). The driver is registered only under a scenario: curl over the W3C endpoints, no Node. Native menus, the pointer and real keys are out of the driver's reach (slice
8); the run reads and presses menus through `rig/probe/Reader.swift`. What differs from the design is in [design.md 7.1](../../specs/671-test-rig/design.md).

**The menu-bar menu** (#1261, 22 December 2026): `a_failed_dictation_offers_retry_in_the_menu` reads
"Retry last dictation" and the top line after a dictation whose speech failed, chooses Retry from
the menu, and reads both again. Tauri's tray attaches the menu to its icon only while a click has it
open, so a check of this menu clicks the icon first (`tray_open`) and closes the menu after, since an open
one holds the app's main thread. Closed again, macOS 26 still lists the menu and its items, at a size
of 0 (run 51188668284): only a menu with a size is open.

**The let-go check** (spec 507, AC-88, #507): `let-go.yml`, every night at 03:47 UTC on `macos-26`, and on a pull request that changes
how a deep task's agent starts. `rig/probe/run-children.sh` starts programs with the real runner from an app that holds the microphone
and Accessibility permissions, and is green only when they get neither and the ordinary start gives both. It closes and
answers no window of macOS, and one program's standing question about the microphone holds back every other program's microphone
(run 52743560839). So the order counts: the allowed program tries the microphone first and must hear; then every case clicks, reads
and sees keys, and macOS is only asked whether the ones without the permission may use the microphone ("asked, not tried"); last, one
program let go of as Claude Code is really tries it, and macOS must ask in that program's own name, or refuse it. The summary names each
window that stood, and a case with one over its test window is not measured, which is red. Its app is given four permissions, one for
each thing the cases try (sending keys, Accessibility, listening to keys, the microphone). By hand, "Rig probe" with
`part: let-go` also records what macOS asks about a downloaded program (`rig/probe/marked.sh`); that part judges nothing.

**The live job** (spec 671 slices 8a and 8b, T-7): the workflow `live.yml`, every night at 03:00 UTC
and by hand, builds e2e's rig build, the fixture app (`rig/fixture/Fixture.swift`)
and the gesture helper (`rig/fixture/Gesture.swift`), makes BlackHole the default input and
output, and runs `scripts/rig-live.sh`: 20 scripted dictations into the fixture's text field and
one into its secure field, a real click on the bubble that opens the quick sheet and Escape that
closes it, and, in a second run of the app, a spoken question whose answer card Escape dismisses.
The fixture's own log says whether it kept the front, its key window and its selection after
each of those moments (`live::focus_stays`); the field holds each dictation once and the
clipboard comes back (`live::paste_lands`); the secure field records nothing once the pill said
"Not available in password fields" (`live::secure_field_is_silent`); at least 20 dictations are
traced (`live::dictations_traced`). A run of its own (#1028) opens a correction in History with
the fixture in front (raised only once Home has come up and is at rest, #1244): a real click on the app's Dock tile, a real ⌘Tab and a real click on Home
each keep it, a real click on Home's
minimise button and another on the tile bring Home back with it, and with Home closed the event
the Dock sends (`scripts/rig-reopen.swift`) opens Home at its home page
(`live::dock_click_keeps_home`; the gesture helper finds the tile and the button through
accessibility). The checks are listed in `rig/live-checks.txt`; a run is red
when one did not report exactly once or the list is empty. Its decisions are in
`scripts/rig-live-lib.sh`, proven offline by `scripts/test-rig-live.sh` on Linux
(`live-tools.yml`, on pull requests that touch them), which also holds the workflow's rules: no
secret, no write permission, no pull-request trigger, no kept credentials, a timeout, its own
concurrency group `live-rig`. Cost cap 0 USD: no secret, key or provider; speech and cleanup are
the rig's stand-ins. The script, the fixture and the gesture helper each refuse off a hosted
runner (`scripts/test-rig-guards.sh`, run by `rig-build.yml`, calls each with arguments it would
refuse past a broken guard, so the test itself never posts an event where it runs). What differs
from the design is in [design.md 9.1](../../specs/671-test-rig/design.md).
Slice 8b adds a third run of the app: 30 dictations a minute apart (`live::soak`: over 5 MB of
growth from the 5th to the 30th, or a crash file, is red), then idle (`live::idle`, 130 MB and 2%
on a shared runner) and the budget report on the run's own traces, which must measure key-down
(`live::budgets`; the value is said, not red). The bubble, the pill and the answer card are
captured and compared with `rig/look/` (`live::native_look`). A red first try runs once more
without the soak; a check red then ok is "unreliable" (the run stays green and the check goes in
the tracking issue), red twice is a red night. On a run started by hand that check is red: no retry makes a red one pass.
Since 30 December 2026 the list is in two parts, each on a Mac of its own with its own retry (`desk`, and `long`: the soak, the
panel's opening times, the meetings with real streams and the lock, last); a last job makes one word and one report of both
([design.md 9.3](../../specs/671-test-rig/design.md)). A new check goes under its part's heading in `rig/live-checks.txt`. `live-report.yml`, the only part that may write
(issues), opens, adds to or closes "Nightly rig is red" for scheduled runs of `master`; R-3 and the
morning report read `live.yml` from `scripts/nightly-jobs.txt`, red until its first night. A
quarantined live check is a line `live live <check> …` in `.config/quarantine.txt`. It
can turn the job green, not the report the version gate reads: while that check is red or not
measured, the report ends with an exit other than 0 and every step tagged `live` fails. When it is
the only red one there is no second try either, and a step on the quarantined check itself is "not
run" even when it passes (tried on 23 December 2026). Cost cap 0
USD still. See [design.md 9.2](../../specs/671-test-rig/design.md), with the fixed waits.
**An active event tap is turned off first and removed later** (#1559): removed straight after it handled
a key, it takes with it the click or key that macOS had waiting behind that key, and the button or
key stays down for every app (run 51794621274: 42 of 80 releases behind Escape lost, 0 of 80 without
the tap or with it turned off at once and removed 300 ms later). A tap that only listens does not. The
live check `closing_keys_lose_no_click` drives HyperMe's own tap (`rig/fixture/KeyFilter.swift`).

**Who uses the microphone, on a real Mac** (spec 1291 AC-33): a rig build has a scripted sensor, so the
live job runs the app's own one by itself (`crates/hyperme-platform/examples/call_watch.rs`) while
`rig/fixture/CallApp.swift` takes the microphone, or starts and stops sound: `live::call_is_noticed` and
`live::call_sense_at_rest`, before the app starts, in about 2 minutes. `live::call_sense_delays_no_dictation`
runs by hand only (`sense_starts` in `live.yml`, about 20 minutes): it starts the rig build 16 times, by turns with
that sensor (`real_call_sense` in the scenario), and says at how many starts the sensor read.

**A dictation on a busy Mac** (#1293): `live::busy_mac_loses_no_dictation` runs by hand only (`busy_starts` in
`live.yml`, about 25 minutes, by estimate). It has the shape of the sensor's comparison, with and without three programs
that keep the processor busy, as live text does while it catches up. It says how late each recording begins and
whether it is whole: a steady tone plays into the virtual microphone, and `scripts/rig-tone.py` finds a piece
left out by the jump in the wave. The programs stand in for Apple's recognizer, which no hosted Mac has, and
touch no sound. The app's sounds and its muting are off in this run, since both would be in the tone. The start
counts the press's wait for the engine, but not a scripted press that is itself sent late, nor the real key listener.
Its first run (52171968583) had one hole on each side and could not say whose they were, so `call-app hear` now
records the same tone beside HyperMe. A hole that both have, alike in place, silence and jump, is the tone's and only counted; one
that only HyperMe has is red on either side; anything else is not known, and never green.

**A program that posts input must outlive it** (#1221): macOS refuses an event whose sender has
ended by the time it handles it, and in the first seconds of HyperMe's start it handled a release up
to 661 ms late (run 51431033257), so the left button stayed down. Which part of the start makes it
late is not known, and no real mouse was tested. The gesture helper now stays until the button reads
as posted (2 s at most, then status 3). Keys, moves and scrolls are not waited for: in
the first 20 s of a start, wait before posting one or check that it arrived; not every check does
yet. Run 2d clicks the fixture once at that moment: `live::click_at_start_lets_go` is
red when the button stays down or the system never took the click. Runs 2b to 2h still wait 20 s
before their first click of a check. A check that is not green after a click that left the button
down says `#1221`; the click is not sent again.
**The black dictation pill** (spec 1364) has a run of its own, 2i, in two starts, the second with
Reduce motion on: seven checks, `live::black_pill_*`, with real keys and clicks. The fixture's field
is put under the pill, and the fixture logs each press it gets, so a click that comes through shows.
Each verdict takes the look the app says at start; without that line it is not measured. The clicks
of `live::black_pill_second_click` must be at most 350 ms apart and Reduce motion must have taken, or
it is not measured. `live::black_pill_cut_short` presses Fn and Escape from one program (`gesture cut`), which writes when it
posted each on the sampler's clock. Two marks only the rig build has (`RIG_MARKS` in the Swift package) say when the pill
turned back and when its window went: cut short is a turn back under 163 ms after `recording`, the 180 of the opening less a
frame. How soon the app acts on Escape has no limit; the report prints it.
`live::bubble_countdown` reads whichever window draws the dictation.
A hand start without the soak (`--no-soak`) ends its report `# exit 0` when every check it ran
is ok: soak, idle and budgets stay `# SKIP` (not run, never passed) and do not turn the exit line
red, so the version gate's R-1 can read its live steps (issue 1156).
- **HyperMe starts the system's tools through `hyperme_core::tools` only** (#1301).
  `tool_starts_tests.rs` reads the sources and fails on a start made any other way, or when `main`
  does anything before `keep_to_system_tools`; that line and its own test hold it for libraries.
  `e2e::the_apps_tools_are_the_systems` checks HyperMe's own starts on the running
  app. A new tool is a new line in `Tool`. The test names one other place, the runner of a deep task (`hyperme-platform`'s
  `agent`): it starts the user's own agent, only by its whole path (#507).
- **What those tools are for is checked by its effect** (#1318): `e2e::a_link_opens_in_the_browser`
  (the link's address, on loopback, is asked for and the default browser is on screen),
  `e2e::show_in_finder_opens_the_folder` and `e2e::a_saved_report_is_where_the_panel_says` (a name
  typed in the save panel with real keys). A test copy never opens itself again (#750), so
  `scripts/update-test.sh reopen`, the end to end job's last step, installs the same build at
  /Applications on the runner and runs the command behind "Relaunch HyperMe", clicks a setting's
  "Restart HyperMe" and chooses the menu's Install; each must leave one HyperMe running, in a new
  process. The setting's restart must also run the old copy's `RunEvent::Exit` before the new one
  starts, read from `runs.txt` (`rig::note_run`), and keep a dictation in progress with its sound
  (#1465); for that the step gives the installed copy the microphone and listening to keys, nothing else (`rig/probe/grant.sh`, whose callers'
  lists `rig/probe/test-guard.sh` holds). The link, folder, report and relaunch checks call the command, not the button. Its update is signed with a key
  made in the run: a rig build asks a loopback address for updates (`tauri.rig.json`), never the
  release's, and the job puts that key's public half in place of the release's.
- **What is on top comes from the on-screen window list only** (#1244): macOS gives that one front
  to back; `.optionAll` has no order. `rig-windows list` prints the on-screen windows first, and
  `window_at` passes over the Dock's full-screen window and the pointer's. A gesture check must hold
  at any hour: on workdays the morning card rises from 06:00, and Calendar's window ends at 24:00 from 17:00.

**Checks added red** (spec 1049 slice 1, approved by the coordinator on 18 December 2026): a live
or end to end check may join before the code it checks, failing. It then also goes on
`rig/awaiting-checks.txt` with the spec and slice that will make it pass. While it is listed, its
own `not ok`, once, keeps the night and the end to end run green; its `ok`, a skip, a missing line
or a second line is red, and so is a name on the list that is not a check. The slice that makes
it pass takes it off the list in its own pull request. Unlike the quarantine, the list holds
checks that never passed, and has no end date. See spec 671, section 5, "Checks added red".

**System dialogs are never clicked**, not even Deny: a permission, the keychain, a password.
Stop your own copy by pid and report the dialog. Screenshots are of your own test windows only.

**A tool whose first real run needs the owner is run whole without him first**, from the same
release build, with every round and pause, and the evidence goes to the coordinator before
his time is booked. On 8 December 2026 the first run with a Bluetooth headset stopped in its first second on a
tool bug that no unit test had reached, and cost him a prepared sitting (PR 710).

**Closing keywords close issues.** GitHub closes an issue when a merged commit or pull request
body says "fix #n", "fixes #n", "close #n" or "resolves #n", anywhere in the text
([GitHub's docs](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue)). On 8 December
2026, "the thread that will … fix #645" in a spec commit closed #645 before its fix existed.
Write "for #n" or "issue n" anywhere except the pull request that really closes it.

**A cancelled check is not green.** Read every check on the head commit before a merge: a
"pending" left by a cancelled run can hide behind a green one. A check that never started is
not green either.

**Read the step that failed before calling a test flaky.** On 8 December 2026 four red "Page
behaviour tests (WebKit)" checks were the Ubuntu mirror hanging or slow while installing
WebKit's libraries; no test had run. The fix runs the page tests in Playwright's own image
(PR 718); PR 719 (short limit and three tries), the fallback, was closed unused
([#712](https://github.com/AndresHG/hyperme/issues/712)).

**A timing test judges the behaviour, never how much fits in the time.** `budgets.rs`'s
`a_report_while_the_app_writes` asserted more than 10 writes during five report runs and failed
twice on the macOS runner with 10, with no write slow or failed. `taskpolicy -b` (efficiency
cores, coalesced timers) reproduces such a runner on a Mac: 20 of 20 red. It now waits for the
writer's first write, needs one write while the reports run, and judges failures and the slowest
write ([#897](https://github.com/AndresHG/hyperme/issues/897)).

**Bring a window forward only after the one before it has settled.** `live::dock_click_keeps_home`
raised the fixture while Home was still opening; Home came up over it and the first try of 22
December 2026 was red. The check waits until the app is in front and Home covers the point the
fixture will be clicked at, in two looks 0.5 s apart
([#1244](https://github.com/AndresHG/hyperme/issues/1244)).

**A test that reads a trace registers its spans first, under a subscriber.** `tracing` keeps one
answer per span for the whole process, asked first of the thread that registers it and again only
when a subscriber is created. A parallel test with no subscriber answered "never", and another test's trace lost its mute: 45 of 500 runs of
`microphones::` under `cargo test`. CI and the release script run each test in its own process
(cargo-nextest), so they never saw it. Registering with no subscriber does nothing, because the
level is off until one exists; that first fix still failed 387 of 3,000
([#1241](https://github.com/AndresHG/hyperme/issues/1241)).

**GitHub's Apple-silicon machines can run short.** On 8 December 2026, from 13:00 UTC, 31 of
186 Mac jobs waited 10 to 58 minutes and were cancelled with no step run ("The job was not
acquired by Runner of type hosted even after multiple attempts"), while GitHub's status page
showed no incident; it was their capacity, not our limit of five Mac jobs at once. On such a
day push once, one pull request at a time. `rerun-cancelled.yml` (T-2 AC-7) re-runs such a job
once by itself, when CI finishes: only a Mac job cancelled with no runner and no step, only in
the run's first attempt, only in the newest CI run of its branch, and never beside another
failure (the CI gate aside, which fails on it). A second cancel fails that workflow with the
job named, and the run stays red, in the morning report and on the tracking issue (#977). It
covers End to end, Look and Rig build too since #977. It holds `actions: write` and no secret, and runs only the
default branch's script. A run that ended `cancelled` is left alone: GitHub ends a run `failure` when it
gave a job no runner, and `cancelled` when a person or a newer push stopped it, although the jobs
look the same (two runs cancelled by hand on 22 December 2026 were re-run before this). GitHub does start it
again when the re-run it made finishes (run 51117907985), so a second loss is named. Try it on a recorded run with its script and a `gh` that only prints
`run rerun`: `GH=<that gh> REPO=AndresHG/HyperMe sh scripts/ci-rerun-cancelled.sh <run id>`. That `macos-latest`, `macos-26` and `macos-15` share that pool, and only the Intel
labels do not, is observed from the queued jobs on 8 December 2026, not checked against
GitHub's documentation; the Intel labels test another architecture than the one we ship.

**GitHub's API limit is shared by every session.** On 9 December 2026 the account's 5,000
requests an hour ran out with five threads each polling their checks, and `gh` failed for every
session for most of an hour. Wait on checks with `gh pr checks <n> --watch --interval 120`, never
a shorter interval and never a loop of `gh` calls; read the limit with `gh api rate_limit` when
a call fails with 403. The watch alone does not say a pull request may merge: just after "Ready for
review" only the draft's checks stand until the new run registers, so the watch can end early with exit
code 0. After it, run the `CI gate` bucket command (above, "A pull request in draft"): it must print
`pass`, for the pull request's present head.

**Merging a pull request that adds or changes a workflow file needs the `workflow` scope** on
the `gh` token. Without it the merge is refused, first as "the base branch policy prohibits
the merge" and then, plainly, as a missing `workflow` scope (PR 767, 9 December 2026). The
owner added the scope that day (`gh auth refresh -h github.com -s workflow`, his own step). A
refused merge is read, never forced: no `--admin`.

**Idle memory** is the footprint of every HyperMe process, the app and its WebKit helpers,
measured by `scripts/measure-idle.sh`. A number read from `footprint` or `top` on the main
pid leaves the helpers out; say so if you quote one.

**Two builds are compared at idle with `scripts/idle-compare.sh`** (T-9), never by two separate
runs of `measure-idle.sh`. It runs two dev-app bundles in turns in one sitting (before, after,
after, before, ...), three rounds a side by default, and reads processor time over the window
rather than `ps`'s decaying average. It is red when the after build's CPU, end footprint or idle
wake-ups are above the before build's by more than the before build's own range, with floors of
0.01 point, 1 MB and 1 wake-up a second; or when the after build's footprint grows inside one
round by more than that. It refuses any bundle that is not `org.hyperme.HyperMe.dev`, any
build without T-1 (except on a hosted runner, `--runner`), and a bundle already running. Old builds are
compared only on a hosted runner: `idle-bisect.yml`, started by hand, or a push to a scratch
branch `idle-bisect/...` before the file is on `master`. A pull request with the label
`idle-check` gets `idle-check.yml`, red on a worse head, and it is run by hand before a release
(`docs/RELEASING.md`); not on every push, as one comparison takes about 50 minutes of one of the
five shared Mac runners. It runs on a clean runner where the key listener never starts, so it
sees timers and work that run without it. An account and saved jobs are seen only by the
candidate comparison on the owner's Mac (T-9 AC-5). The key listener is seen by neither: the
test copy there starts none on purpose (since T-1, only with `HYPERME_DEV_KEYS=1`), so today no
machine measures idle with it running ([#955](https://github.com/AndresHG/hyperme/issues/955))
([results](../results/2026-12-11-idle-bisect-839.md)).
Since #1193 (feedback item 49, owner, 21 December 2026) the pull-request check also reads the
**whole app**: `--whole` gives, at the end of each round, the footprint of the main process and
of every WebKit helper macOS holds it responsible for (found again at that reading), each and in
total, against the 100 MB budget; `--home` starts each copy with Home open and closes it with one
click on its close button (`gesture close`) before the settle, so the reading is of a copy whose
Home was looked at once. A round whose helpers could not all be read, or whose Home did not open
or close, is not measured. The after build is red when its whole app is over 100 MB in any
round; a difference from the base is reported, not judged. On the runner the whole app read 54 to
55 MB (main 25.5, the pill's WebContent 16.5, GPU 7.5, Networking 5.2), spread about 1 MB
([results](../results/2026-12-21-whole-app-idle.md)).

**Paid calls** on the owner's key need his yes, with the count and the cost. **His databases**
are read for counts, classes and timings only, never text or mail content, only with his yes
each time, and opened read-only (`sqlite3 "file:…?mode=ro"`).

**A step for the owner is printed, not written.** `sh scripts/rig-ledger.sh --steps
specs/<n>-<slug> --build <commit>`, with the commit his copy reports (`HyperMeGitCommit`), gives
the only list he gets; a block it leaves out is "not ready" and goes back to its thread. A line
of the ledger that is not "passed" is never reported as passed: skipped, ignored, quarantined and
retried tests, and reports from another commit or from a checkout with changes not committed, do
not count.

**Test accounts.** Mail and calendar steps run on the project's test Google account with the
fixtures the seeder puts there (`examples/test_account.rs`, T-3 PR 1, #856; the rule is in the
[mail theme](mail-calendar-connectors.md)), not on mail anyone sent by hand. Its tests run against
`hyperme_standin::oauth` and `tests/fake_google`, which fails a test on any send, permanent delete or
unknown route. The hand-run tools in `examples/` share one Keychain helper,
`examples/support/keychain.rs`, each under a service of its own.
The connector check (`test_account -- check`, T-3 PR 2, #884) is hand-run for now: a nightly
that holds a test-account token in GitHub waits for the owner (#881), and its workflow belongs
to the workflow thread. `tests/fake_shapes.rs` holds the fake MCP answers of
`crates/hyperme-standin/src/google.rs` to the committed live shapes on every pull request, so a test cannot
lean on a key Google no longer sends.

**Provider checks** (T-3 PR 3, #900) run on change and before a release, never on a schedule:
`scripts/provider-check.sh --plan` shows the providers, calls, the estimated cost (about 1 US
cent for the built-in catalogue, unmeasured) and the most it can cost, with each cleanup answer
capped at 2000 tokens. `--run --yes-cost <cents>`, at or above that bound, makes one short real
call per speech and cleanup provider in the owner's terminal, with the dev copy's keys
(`HyperMe Dev`, read-only), never in CI. OpenRouter is checked with an open-weight model, never
the closed ones the catalogue lists there (`crates/hyperme-core/src/own_runs.rs`). Results go to `docs/results/<date>-provider-check.md`
and the candidate record. `scripts/provider-files.txt` says which files under
`crates/hyperme-providers/src/` are provider code for R-4; a new file there must be added to it
(a test fails otherwise). The logic is a Rust example so nextest runs its tests; shell tests run
only when `ci.yml` names them.

**A hands-on pass is recorded, not remembered** (test-system plan T-4, issue 857). The
version's steps file tags every step (`[run]`, `[mac]`, `[m]`, `[person: P<n>]`;
[specs/README.md](../../specs/README.md)); the coordinator's own session drives "HyperMe Dev"
and records every verdict with `scripts/hands-on.sh`, following `.claude/agents/hands-on.md`.
The script starts and stops only the pid it recorded, refuses any bundle but
`org.hyperme.HyperMe.dev` and any dirty build, refuses the dictation keys while the installed
app runs, and refuses paid steps without the owner's yes for the estimate. Its `report`
refuses a run of another app, commit, bundle or steps file, and a step with no record, no
screenshot (a private page: no passing check) or a failed precondition is "not run". Its
`reset` deletes a fixed list under `HyperMe Dev` only. Screenshots stay in the run folder on
the Mac; records hold ids, verdicts, reason codes, counts and paths only, and the table names
no path typed by hand. After an interrupt, nothing reads as evidence until `start --resume`,
and the interrupted step passes only on states and screenshots taken after it. Store reads
follow PR 840's rule (immutable with no `-wal`, the `-shm` read-only while the app runs, a
`-wal` without its `-shm` refused). A control the desktop tools cannot work (the native
dropdowns of a connector's tools, issue 870) is "not run (cannot-drive)", never failed.

**A release candidate goes through the version gate** (test-system plan T-12).
`scripts/version-gate.sh --version <v> --steps <steps file> --commit <sha>` answers R-1 to R-6
of the plan's section 1, one line each, and exits 1 on any red. It has no parser of test
reports: every test verdict is `scripts/rig-ledger.sh`'s for that commit (one call, through a
made-up spec of `[check]` tags, as `hands-on.sh` does), the steps file goes through
`hands-on.sh plan`, and every nightly is a hosted run read from GitHub: nothing on the owner's
Mac is read (#936; the budget nightly left R-3 with [#973](https://github.com/AndresHG/hyperme/issues/973)).
Only `[person: P1..P7]` steps stand without a green result; an
`[m]` or `[mac]` step needs "passed" in the hands-on table of that commit and steps file. A step
on the test copy or a test account that a machine could run but the tools cannot yet is
`[not automated: #<issue>]`, never a person's code: R-1 counts and names those apart and is red
while one remains (audit item 1, #973; 0.3.1's twelve wait on
[#974](https://github.com/AndresHG/hyperme/issues/974)). The
sittings ledger's "The check added" holds exact test names in code spans and nothing else (R-2
refuses prose). R-3's one rule: a nightly older than 36 hours is late, older than 60 hours red,
and a red newest run is red unless the open issue titled as in `scripts/nightly-jobs.txt` exists.
R-4 needs a passed provider check (`docs/results/*-provider-check.md`) at or after each
provider file's last change since the last `v*` tag, and every file classified in
`scripts/provider-files.txt`. Results that land after the commit go in
`docs/results/candidates/<commit>.md` ([its format](../results/candidates/README.md)).
`scripts/morning-report.sh` is the gate's R-3 with each job's run, age and word and the open
tracking issues, then master's head (every push and scheduled run, #977): the coordinator's
morning read.
**A `[mac]` step is not unattended by default** (#973, 13 December 2026). On a fresh bundle at
ce1982d the background desktop tools could not open the menu-bar menu (M-1) and took a click on
the bubble for a drag, so M-3 and M-7 to M-10 need full-screen control, which the owner approves
at his Mac. `hands-on.sh record` takes `--unattended` only when the background tools drove the
step; the table then says "unattended", and otherwise "the owner present". R-1 counts `[mac]`
passes apart from `[run]` and `[m]` passes, with how many needed the owner present, and never
calls them machine-run.
**The gate binds the release** (#973). The owner may accept one cause of a red answer for one
candidate: an `exception R-<n>:<cause> <date> "<his words or the button text>"` line in its record;
when every cause the answer prints is excepted, that line reads `red, excepted` and does not fail
the gate, and any other cause keeps it red; only his own words go there, never a relay's
paraphrase, and R-6 is never excepted. R-5 takes the runner's idle check (`idle-check.yml`, by
hand, the candidate against the previous release) as `idle-compare` evidence, checked by
`candidate-record.sh check-idle` from its report (#958); R-6 checks every passed line's evidence
by kind (#920). `release-macos.sh --publish --candidate <commit>` runs the gate with
`--release-head HEAD` before it builds and refuses on any exit but 0; the released commit may
differ from the rehearsed candidate only in what does not ship: documentation (`ci-docs-only.sh`)
and the test-system paths of `scripts/release-may-differ.txt`, never `app/`, `crates/`, Cargo files,
build settings, the release's own scripts, or the gate's own files and inputs: the gate runs from
the released tree, so a commit that changed it could judge itself, and the list is read as the
candidate has it ([RELEASING.md](../RELEASING.md)). A candidate older than the gate it is judged
by (0.3.1's ce1982d against this gate) is therefore rehearsed again.
PR 918 (11 December 2026) added a case for each of three gate lines whose mutation survived,
runs `gh` and the ledger in `--root`, and refuses a candidate record as its own evidence; that
R-6 accepts any other existing file as evidence is [#920](https://github.com/AndresHG/hyperme/issues/920). The first run on a candidate
(0.3.1 on 491bc41) is in [its record](../results/2026-12-11-version-gate-0.3.1.md).

**An update keeps the user's data** (test-system plan T-8, #930). Each published version has
a data folder in `crates/hyperme-platform/tests/fixtures/upgrade/data-<v>`, made once on a
hosted Mac by `upgrade-fixtures.yml` (`scripts/update-test.sh fixture`): the release starts
once on the runner, stops, and is filled with invented rows through SQL in that release's own
schema (`fill/<v>/*.sql`, first line `-- db: <path>`) and invented settings
(`fill/<v>/settings.txt`, `append.toml`); `made-<v>.txt` names the run. A new release gets its
folder the same way before the next one ships (`every_release_has_a_fixture` reads
`CHANGELOG.md`). The version is dated in `CHANGELOG.md` only after publishing, in the pull
request that adds its fixture, and `CHANGELOG.md` counts as code for the documentation-only rule:
PR 989 dated 0.3.1 with no fixture through a documentation-only pull request, which skipped the
test, and turned `upgrade_fixtures` red until PR 991 undid it ([#994](https://github.com/AndresHG/hyperme/issues/994)).
0.3.1's fill carries a task its source closed (`closed_by_source`, new in 0.3.1). After publishing, the
workspace version also moves past the published one (a working number, the next patch), or the
release rehearsal's `version-new` refuses every pull request that runs it
([#996](https://github.com/AndresHG/hyperme/issues/996); `docs/RELEASING.md`, step 6). On every pull request `upgrade_fixtures` (Linux and macOS) opens each folder
with today's stores and checks every row, setting and connector account is kept and the saved
jobs are rebuilt from code (PR 739); `the_check_sees_a_loss` proves the comparison fails on a
dropped column, a lost row or a changed setting. `keychain_names_are_kept` pins the keychain
service and account names of every release so far. `update-test.yml` (before a release, by
`workflow_dispatch` with the candidate's tag, and on pull requests touching storage, config,
the updater or the permission notice) installs the previous release at `/Applications` on a
hosted Mac, fills it from its fixture, serves the candidate from a local server signed with a
key made on the runner, and drives the real `tauri-plugin-updater` (`examples/update_swap.rs`):
a wrong key, an empty signature and a signature for another version are refused with the bundle
unchanged, the right one swaps the bundle, the candidate starts, and `upgrade_check` finds the
data kept. The app writes `launch missing=<…> shown=<…>` to its local `permissions.log` at each
launch (the names of missing permissions and how they were shown, nothing else; the log stays on
the Mac and no report bundle reads it);
a launch with a permission missing and nothing shown is red (#692). The script is the one
launch script allowed to start the installed kind, and only behind `rig_hosted_guard`
(`launch_scripts_tests`); it exits 2 anywhere but a hosted runner, and a run that found no
previous release or no fixture is red, never green. Its `--record` writes the `update-test`
line of `docs/results/candidates/<commit>.md`. `tests/update_signature.rs` (macOS) keeps the
signature rules on every pull request with fixed archives signed once with a throwaway key whose
private half was deleted. Merged on 11 December 2026 (PR 931); audio files, connector rows and
the history file's schema are not in the fixtures yet ([#942](https://github.com/AndresHG/hyperme/issues/942)).

**A release is rehearsed before it ships** (test-system plan T-10, #789).
`release-rehearsal.yml` (by hand on the candidate's commit, and on pull requests that change the
release path) runs the real `scripts/release-macos.sh` with `--rehearse` on a hosted Mac: every
step of an unsigned publish but the upload, with a "HyperMe Local Signing" and an updater key
made in the run (`scripts/release-rehearsal.sh identity`, `create-signing-identity.sh` with a
throwaway keychain and admin-domain trust, refused off a runner). `--rehearse` refuses
`--publish` and the real key's path, takes its key's password from the environment and never
the keychain, and calls no `gh`; the job's token reads only and names no secret.
`scripts/release-rehearsal.sh run` then checks the five files, `SHA256SUMS`, `latest.json`
field by field, a version above every published tag, the archive signed by the throwaway key and
not the real one (the minisign key ids), the release guard on the shipped binary, the local
identity's signature, the DMG holding the archive's very app, and Tauri's own updater installing
the archive with its own signature; installs the app from the DMG into a temporary Applications
folder and starts it with `open` (60 s alive, #692's launch line, quit, no helper left, no crash
report: the checks of `rig-app-start.sh`, moved to `rig/probe/start-lib.sh` and shared). T-8's
update test runs on the same archive (`update-test.yml` with `candidate_artifact`). Each part
writes its candidate line into its artifact; `scripts/candidate-record.sh fetch <run>` writes
them into `docs/results/candidates/<commit>.md` only from this workflow's hand-started, finished
run of that commit, and `passed` only from a run that concluded success; `check <commit> <link>`
answers the same for one link, and `scripts/version-gate.sh` asks it of every passed `rehearsal`
line and every passed `update-test` line with a link (R-5, R-6): a line copied by hand, of
another commit's run, or that gh cannot read is red (#920). `release-macos.sh` itself runs `release-symbols.sh` on the
bundle's binary before notarisation, the DMG, the updater signature and the upload (AC-1).
What the rehearsal cannot prove (the real identity's certificate, the real updater key, GitHub's
upload) is three release-day steps in [RELEASING.md](../RELEASING.md). Like `update-test.sh`,
`release-rehearsal.sh` starts the installed kind and is held by `launch_scripts_tests` to the
hosted-runner guard; its one bundle copy keeps the URL scheme, as the release has it.

**Mutations in the diff.** `.github/workflows/mutants.yml`, started by hand with a pull
request's number, runs cargo-mutants (MIT, 27.1.0, a tool the job installs) on that pull
request's own diff on Linux and keeps the missed mutants; it is not a merge check. The verifier
starts it on L changes and on M changes to the engine, providers or storage, and each survivor
is killed by a test or answered in the pull request (`.claude/agents/verifier.md`). Chosen over
writing our own: cargo-mutants is the maintained Rust tool (releases every few months, about
1,400 stars); `mutagen` has had no change since 2023 and needs attributes in the code.

**Disk.** Build with `CARGO_INCREMENTAL=0` and remove your worktree when your pull request
merges ([CLEANUP.md](../CLEANUP.md)).

**HyperMe's Keychain entries are never reached through macOS's `security` tool**, in a program or
a recipe: one "Always Allow" on its prompt lets every program of the user read the whole entry
(issue 1277). Ask for the one key without showing it, or use the app's `KeychainStore`.
`scripts/check-key-entry.sh` holds this in CI, with `.config/security-tool.txt`. The one exception
is `idle-compare.yml`, which writes invented keys on a GitHub-hosted runner.

## Open questions

- The time of the one daily sitting is not fixed
  ([how we build](../research/2026-12-08-how-we-build.md), section 8.1, answer 7).
- Whether a session offers the four gates by name is untried: the sessions that reviewed
  pull request 676 did not, and read the gate's file instead.
- Settled by the probe of a hosted Mac runner (spec 671 slice 5, [#756](https://github.com/AndresHG/hyperme/issues/756);
  [results](../results/2026-12-09-rig-probe.md)): a binary started from the job's shell, ad hoc
  or self-signed as a test build is, inherits the runner's grants (posted input, reading another
  app's field through Accessibility, the hotkey's tap, window capture, a virtual microphone); the
  probe ran small probe binaries for this, not the app itself. A bundle started with `open` gets
  none unless they are written into TCC's databases first. The end-to-end driver reaches Home,
  Settings and the pill panel of a test build, but exercised no permission. Idle on a
  runner is steady enough for a before-and-after check with dictation not started: six rounds of
  one release build ranged 0.023 to 0.053 point of CPU and 1 MB of footprint (T-9,
  [results](../results/2026-12-11-idle-bisect-839.md)). A build inside a bundle started from the
  shell never started dictation there (no grant of its own), so a wired app cannot be measured on
  a runner yet. Still open: whether the system-wide Accessibility element answers there (asking
  it for the focused app failed).
- #839 (idle up after the Draft panel): the runner bisect (T-9 AC-1) found no change between
  763f3cc and 1812482, but only for an app whose dictation never started, so no change is named
  and AC-1 stays open. The issue's numbers may fit its method's faults (a copy that heard the
  keys, dictations in the window, a busy Mac). That is tested by AC-2, master against itself on
  the owner's Mac while he is away; if it is not under 0.05% there, the bisect moves to his Mac
  on builds with T-1 applied to each point. AC-2 measures a copy with no key listener too, so
  closing #839 waits on how to measure idle with the listener on
  ([#955](https://github.com/AndresHG/hyperme/issues/955)). Clean copies idle at 0.02 to 0.04%
  CPU; with invented keys in the keychain every build idles at about 0.5% on a WebKit display
  link ([#947](https://github.com/AndresHG/hyperme/issues/947)).
- Most test scripts print no `ok <case>` line yet, so a tag can name none of their cases
  (decisions, "CI's reports reach the ledger"); scripts gain cases as specs tag them.
- Whether a command's card must still appear within 1.0 s at the median and 1.5 s for the
  slowest one in ten (spec 27 AC-15), now that the owner put accuracy before speed for commands
  on 5 December: decision card [#862](https://github.com/AndresHG/hyperme/issues/862), default
  the 1.0 s / 1.5 s line, red until met. Key-down per kind of input: the trace has the kind
  since #1224 (`mic_start.input`, spec 671 AC-18); the report per kind is left ([#860](https://github.com/AndresHG/hyperme/issues/860)).
- `scripts/test-hands-on.sh` is not yet run by CI: `ci.yml` has one writer in the test-system
  version (T-2), asked to add `shellcheck scripts/hands-on.sh scripts/test-hands-on.sh` and
  `sh scripts/test-hands-on.sh` beside the ledger's step. What only the real Mac shows (the
  `ps` listing, `open --env`, the window list by pid, `screencapture -l`) is unproved until
  the first pass (T-4 AC-8). A run folder is not deleted after 30 days by anything yet.
- A Chat question asked on the dev app before its first mail sync answered that it had no
  access to mail, with the account connected (first pass, 10 December 2026): a product
  question, not designed around.
- The version gate's inputs: the rehearsal's and the update test's lines come from
  `scripts/candidate-record.sh fetch`, and the idle line from a hand-started `idle-check.yml`
  run (its artifact is kept 14 days: a gate run after that reads R-5 red until the check runs
  again); the connector checks (T-3 PR 2) are not in `scripts/nightly-jobs.txt` yet;
  `app-start.yml` opens no tracking issue, so a red night of it (one that got a runner, #1017)
  is red in R-3 until it does. The
  budget nightly moves to a runner (#936) and is read by no gate until then. Its tests and the
  morning report's run on `gates.yml`, not `ci.yml`, whose one writer in this version is T-2.
- `rig-build.yml`'s and `e2e.yml`'s reports (`rig-reports-rig-build`, `rig-reports-e2e-1of5` to `-5of5`) are not read by `rig-ledger.sh --from-ci`,
  which reads `ci.yml`'s runs only: T-2 is asked to call the files from `ci.yml`
  (`workflow_call`, then its own `pull_request` trigger goes), as `app-start.yml` is called.
- Look is not under the CI gate ([#940](https://github.com/AndresHG/hyperme/issues/940)): the gate is a job of `ci.yml` and cannot wait on
  another workflow's run without holding a runner, and GitHub enforces no required check here
  (owner, 28 November 2026). Its red runs now reach the morning report and the tracking issue
  (#977). What would let it in: ten push runs on master in a row with no page test red, then
  `ci.yml` calls `pages-look.yml` (`workflow_call`) as it calls `app-start.yml`.
- Scheduled nights start 13 to 16 hours after their cron time ([#982](https://github.com/AndresHG/hyperme/issues/982)); connector
  files fall under no release rule ([#983](https://github.com/AndresHG/hyperme/issues/983)).
- Installing is still done by hand from the steps above; the note asks for one script
  ([#684](https://github.com/AndresHG/hyperme/issues/684)).
- Faster checks, in milestone 0.3.1 (set 9 December 2026): gaps in the
  documentation-only guard ([#711](https://github.com/AndresHG/hyperme/issues/711)); what runs on `master` after a merge, where most runs
  cancel each other ([#721](https://github.com/AndresHG/hyperme/issues/721)); the quarantine's gaps ([#731](https://github.com/AndresHG/hyperme/issues/731), [#732](https://github.com/AndresHG/hyperme/issues/732), [#733](https://github.com/AndresHG/hyperme/issues/733), [#734](https://github.com/AndresHG/hyperme/issues/734)).
- The rehearsal skips the release script's checks (fmt, clippy, tests: CI ran them on that
  commit) and its idle comparison: T-9's runner check takes dev-app bundles only, and a
  candidate's idle line is a hand-started `idle-check.yml` run, which the gate checks (#973); the
  rehearsal does not start it itself ([#958](https://github.com/AndresHG/hyperme/issues/958)'s
  first proposal, not built). A commit older than the rehearsal
  cannot be rehearsed (it runs the commit's own release script).
- The update test goes one step, from the newest release before the candidate; an update from
  an older release straight to the candidate is not tested. `rig/update/test-update-test.sh`
  runs in `update-test.yml`'s Linux job, not `ci.yml` (T-2's).
- After an update that changes the signer, say which permission is missing instead of a
  silent dictation key ([#692](https://github.com/AndresHG/hyperme/issues/692), 0.3.1; built, see [dictation-speech.md](dictation-speech.md)).
- Open: Dependabot advisories ([#489](https://github.com/AndresHG/hyperme/issues/489)), Unicode-3.0 crates ([#16](https://github.com/AndresHG/hyperme/issues/16)), older
  harness issues ([#9](https://github.com/AndresHG/hyperme/issues/9), [#11](https://github.com/AndresHG/hyperme/issues/11) to [#14](https://github.com/AndresHG/hyperme/issues/14)).
- More Mac capacity ([research](../research/2026-12-24-mac-capacity.md), 24 December 2026; nothing
  decided). macOS may not run on a computer that is not Apple's, and a Windows or Linux one takes
  nothing off the Mac queue. While Mac jobs waited, 22 to 24 December, GitHub ran five of ours at
  once 1% of the time and none 23%, which points to its supply and not to the limit of five.

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Idle memory | under 100 MB | `scripts/measure-idle.sh`; nightly, `scripts/budget-nightly.sh`; a change against its base, `idle-check.yml` and `scripts/idle-compare.sh` |
| Idle CPU | near 0% | `scripts/measure-idle.sh`; nightly, `scripts/budget-nightly.sh`; a change against its base, `idle-check.yml` and `scripts/idle-compare.sh` |
| The quick panel open, and after it closes (spec 1049, R-20, R-21) | grows the app by no more than the web panel and 12 MB at most; 2 MB at most left after 30 s; CPU within 0.02 points of Hyper alone | `panel-idle.yml` by hand, on a candidate: `scripts/panel-idle.sh` (#1458) |
| Key-down, release to text, card, first word, replaced | spec 671 section 7.4, agreed from the owner's 30 days on 10 December 2026 ([BUDGETS.md](../BUDGETS.md)) | `hyperme-quality budgets` ([BUDGETS.md](../BUDGETS.md)) |
| The budget report itself | under 10 s on 10,000 traces | `budgets::a_large_store_is_read_in_time` |

An idle reading that could not be taken is never 0: `idle-compare.sh`, `rig-live.sh` and the
nightly all count it as not measured, including a processor-time reading that falls during the
window ([#987](https://github.com/AndresHG/hyperme/issues/987)).
| One run of the checks | no target set yet. Before 8 December 2026: median 9.6 min, 90th percentile 19.3 min. After, slowest job with a warm cache: 6.9 min (was 15.3); a documentation-only pull request: about 40 s (was 14 to 46 min) | GitHub, [results](../results/2026-12-08-build-and-check-speed.md) |

## Links

- [CONTRIBUTING.md](../../CONTRIBUTING.md), [CLEANUP.md](../CLEANUP.md), [BUDGETS.md](../BUDGETS.md),
  [RELEASING.md](../RELEASING.md), [RELEASES.md](../RELEASES.md), `deny.toml`,
  `.github/workflows/`, `scripts/`.
- The gates: [`.claude/agents/`](../../.claude/agents). The decision queue:
  [DECISION_QUEUE.md](../DECISION_QUEUE.md).
- Specs: [182 trace store](../../specs/182-trace-store/spec.md),
  [257 UI framework](../../specs/257-ui-framework/spec.md) for the page tests.
- Results: `docs/results/`, numbers only, with date, machine and network.
