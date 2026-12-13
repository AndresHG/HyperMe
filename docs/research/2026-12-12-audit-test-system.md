# Audit of the development and test system (12 to 13 December 2026)

An independent, read-only audit of HyperMe's development and test system, asked by the owner
before he hands over his feedback list. The auditor built none of it. Everything below was read
from the repository at `master` = `ce1982d`, from `gh` (pull requests, issues, workflow runs and
their logs and artifacts) and from CI run data of 11 to 13 December 2026. No product code, test,
workflow, issue or setting was changed; no workflow was started; nothing was built or run on the
owner's Mac.

This is not the seeded-fault audit of the test-system plan's section 7 (R-7, AC-A1 to AC-A5).
That one plants 21 faults on a scratch branch and starts workflows; this audit was told to do
neither. R-7 is still open.

## Executive summary

**Verdict: not yet. The machinery is real and much of it is good, but "what reaches the owner
was run by a machine first" is true today for a small part of what he is asked to try. Fix the
first three items below (two S, one M) before the feedback work starts; the other two can run
beside the first feedback threads.**

What is solid. Every pull request runs Rust tests on Linux and macOS, page tests, a real start of
the built app on a clean hosted Mac (`app-start`), and, for app changes, a rig build driven end to
end through its pages (`e2e.yml`). A nightly job on a hosted Mac presses the dictation key, plays
sound into a virtual microphone, pastes into a fixture app, checks focus, the secure field, the
native look, a 30-dictation soak, idle and key-down; its first scheduled night (13 December) was
9 of 9 green. Reviews and verifiers are recorded in every pull request sampled, and they catch a
great deal: 172 faults before the owner in 0.3.1, against 0 found by him so far. The scripts are
built to refuse a false green ("a check that ran nothing is not passed") and most of them do.

What is not yet true:

1. **Most of a version's hands-on steps still go to the owner, and some of them did not have to.**
   In 0.3.1, 38 of 45 steps were marked "needs a person"; only 7 were run by a machine, and none
   was tied to an automated check (`[run]`). Twelve of the 38 run on the test copy with the test
   accounts and were marked P4 ("his own accounts") although the reason was a limit of the
   desktop tools (a dropdown, a timed switch) or a sign-in the rig could stand in for. The steps
   file says each reason openly, and the owner agreed to take seven of them into his own pass
   ("Sí a las dos", `docs/results/0-3-1-hands-on-steps.md`, lines 98 to 100); the fault is the
   code, not a hidden reason. The version gate counts the label, not whether it fits spec 671's
   list, so R-1 read green, and the gate cannot tell a person's step from a tool's limit.
2. **Several checks can be red, or not run, and nobody is told.** The Look check (page images on
   a Mac) is red on `master`'s head today; 3 of its last 10 master runs failed a page test
   (`settings-language` twice, `calendar-week-fetch-on-stop` once) and 6 had a cancelled job; it
   is outside the CI gate (#940) and outside the morning report. The hands-on
   runner's own test suite, `scripts/test-hands-on.sh`, is run by no workflow at all.
3. **The version gate is advice, not a gate.** Nothing in the release script runs it; on the 0.3.1
   candidate three of its six answers were red and were accepted as exceptions; one of its
   answers (R-3) cannot be green by design until #936 is resolved; and R-6 accepts any file as
   evidence (#920).

**Fix first, in this order:**

| # | Fix | Size | Tracked by |
| --- | --- | --- | --- |
| 1 | Make "needs a person" honest. A step on the test copy or a test account may not carry a P-code; it is "not automated yet" with an issue, counted apart, and R-1 is red while any such step remains for a version's own new work. The critic gate reads every P-code against spec 671 section 6. Re-tag 0.3.1's twelve | M | no issue (#953 covers part of the automation) |
| 2 | Every Mac workflow that runs on `master` (Look, End to end, Rig build, Update test, Release rehearsal) reported in one place: under the CI gate or in the morning report, with cancelled re-run as CI's are; fix the red Look test `settings-language` now, and `calendar-week-fetch-on-stop` | S | #940, #941, #964; the two failing tests: no issue |
| 3 | Run `scripts/test-hands-on.sh` (and `scripts/test-check-structure.sh`) in a workflow on every change to the scripts they test | S | no issue |
| 4 | The release script refuses to publish while `version-gate.sh` is red, unless the candidate record holds an exception line the owner approved; R-5 also reads the runner idle check; R-6 checks evidence by kind | M | #958, #920; the refusal: no issue |
| 5 | For each feedback item that changes what the user sees, the rig gets at least one end-to-end or live check, and the rig's scenario gets a stand-in mail connector so mail and command steps can run there | L | #953 |

Items 1 to 3 are what decide whether the owner gets untested steps next week. Items 4 and 5 make
it hold at the next release and as the feedback list grows.

## How to read this

- "Runner" is a GitHub-hosted Mac (`macos-26` or `macos-latest`) or Linux machine; "his Mac" is
  the owner's own Mac.
- "Green means did not run" names a place where a check can show success, or show nothing
  red, without having exercised what it is for.
- Evidence is a file and line at `ce1982d`, a workflow run id, a pull request or an issue.

## 1. Layer by layer

| Layer | What it proves today | Where, how often | What it does not catch | Where green can mean "did not run" |
| --- | --- | --- | --- | --- |
| Unit, engine, command tests | Logic of core, providers, platform and app code, against fakes and made-up clocks | Linux and macOS runners, every pull request with code (`ci.yml`) | Anything only a running app reaches: `runtime.rs` call sites still held "by reading only" (#957); fakes that drift from the real service (the PR 739 class), except Google's four recorded shapes | A documentation-only change skips every Rust job by design (`ci-docs-only.sh`, guarded by `ci-build-reads.sh`, #711, #816). On `master` the Mac Rust job is skipped when the merged pull request passed on the same tree (`ci-master-mac.sh`, #721): sound, but it means `master`'s own Mac run is not a fresh run |
| Page tests (Playwright, WebKit) | Page behaviour against a mocked Tauri API | Linux, every pull request (`ci.yml` `pages`) | Real commands behind the pages; the mock's own drift from the Rust types (#946 cost two wrong approved images) | Image comparisons are skipped on Linux (`--ignore-snapshots`); T-2 makes the ledger read them "not run", correct |
| Page images and the bubble's look (T-5) | Page screenshots on a Mac at 0 pixels (`ssim-cie94`), bubble renders | `pages-look.yml`, only on pull requests touching `app/web/**`, `app/ui-tests/**` or the Swift bubble, and on `master` | A change outside those paths that alters a page (for example a Rust command that changes what a page shows) | **Red on `master` now**: run 49006822493 at `ce1982d`, `settings-language` (dark) failed; run 48890521887 at `20230ba`, the same test (light). Of the last 10 master runs: 2 green, 3 failed a page test (`settings-language` twice, `calendar-week-fetch-on-stop` once in 48825852611 at `b20e520`), 6 had a cancelled job (that one included). It is not under the CI gate (#940), the morning report does not read it, and cancelled runs are not re-run (#964) |
| Native look of the real windows | Window captures of bubble, pill and card against `rig/look/` | Nightly live job | Anything not in those three captures | Checked once a night only |
| App start (#848) | The built dev app starts on a clean Mac, draws its pages, writes no crash file, opens its own folders, sends no packets (14 checks, `scripts/rig-app-start.sh:41`) | Every pull request with code, and nightly (`app-start.yml`, cron `17 3 * * *`) | Behaviour after start; anything needing grants | A check that did not report is red (`rig/probe/verdict.sh`), correct |
| Rig build and its guards (T-6 slice 6) | The rig build refuses to run off a hosted runner; release builds hold no rig code | Pull requests touching the app or crates, and `master` | — | Cancelled on `master` and not re-run (#964) |
| End to end (T-6 slice 7) | Five tests through the embedded WebDriver: a dictation reaches History, Home opens once, a setting reaches the config (it sets a `<select>`), a typed question reaches Chat, a restart | `e2e.yml`, pull requests touching the app or crates, and `master`; about 4 Mac minutes | Everything else the app does: mail, calendar, commands, cards, tool switches, Drafts. No connector stand-in in the scenario (#953) | A listed test that did not report once is red (`rig-e2e.sh` header), correct. Cancelled on `master` and not re-run (#964) |
| Hands-on runner (T-4) | A pass of a version's `[mac]` steps on the test copy, recorded per step with screenshots and store checks; `[run]` steps read from the ledger | His Mac, by the coordinator's own session through desktop control, only when he says he is away | Whether the verdict is right: the session that clicks also judges "every `expect:` line matched" (`.claude/agents/hands-on.md`, Running step 7). No second pass checks it | Its own test suite `scripts/test-hands-on.sh` is run by **no workflow** (`gates.yml` triggers on `scripts/hands-on.sh` but runs only the version gate's and morning report's tests). The P-code of a `[person]` step is accepted as written (section 6 below) |
| Update test (T-8) | The previous release's bundle, filled with invented data, replaced by the candidate, keeps data, settings and saved jobs; fixtures per version opened by today's storage code | Fixtures on every pull request (`upgrade_fixtures`); the update itself on pull requests touching storage, config or the updater, and inside the release rehearsal | The real updater's download and signature; keychain grants after a signer change | Not run on a release unless the rehearsal is run; one rehearsal run on `master` so far (76c44b2, 11 December) and one under way on `ce1982d` |
| Release rehearsal (T-10) | 17 checks on the release assets built by the real script with throw-away keys: sums, manifest, updater signature, no rig symbol, local signing, DMG; then the update test | Started by hand for a candidate | The real signing identity, the real updater key, GitHub's upload, first-launch prompts (all on the owner's release day, `docs/RELEASING.md`). No draft release is made (PR 952's stated deviation from T-10 AC-2) | It runs only if someone starts it; nothing requires it before `release-macos.sh --publish` |
| Idle and budgets | Runner: two builds compared in turns (`idle-check.yml`, about 39 Mac minutes). His Mac: `idle-compare.sh` on dev-app builds (T-9 AC-5). Nightly: idle after the soak under wide limits (130 MB, 2% CPU; measured 60,806 KiB and 0.25% on 13 December) | Runner check on a label or by hand; his Mac per candidate; the nightly | The runner's limits are far above the budgets (100 MB, near 0%), so the nightly only catches a gross regression. The key listener on was measured once on his Mac (12 December: 0.025% CPU, 24 MB, #955), not per candidate | The runner check can be skipped at a release and R-5 never reads it (#958) |
| Nightly live job (T-7) | Nine checks: virtual input, secure field silent, paste lands once, 20+ dictations traced, focus stays, native look, soak, idle, key-down budget | Scheduled `0 3 * * *`; first scheduled night 13 December, 9 of 9 green | Real hardware (a Bluetooth headset, his microphone), real providers (stand-ins on loopback), real apps other than the fixture | A check red at the first try and green on the retry reads as an "unreliable" **green** night (`live.yml` header). The soak is never retried and its margin is narrow: 3,344 KiB of growth on 13 December and 4,496 KiB on 12 December against a limit of 5,120 KiB (#966) |
| Connector checks with the test account (T-3) | A real draft and event made, read back and deleted through the app's own tools; answers' shapes recorded | **By hand only**; the nightly waits for the owner's answer (#881). Shapes recorded once, 11 December (`9f05a25`) | A Google, GitHub or Linear change between hand runs. GitHub and Linear entries are "not set up" | `fake_shapes_match_live` holds the fake to the recorded shapes on every pull request, which is good, but the recorded shapes only move when someone runs the check |
| Provider checks (T-3 PR 3) | One real call per speech and cleanup provider on a short clip, in the owner's terminal | On change and before a release, with his yes and a cost bound | A provider whose key is missing | All-or-nothing: 5 of 7 answered on the 0.3.1 candidate and the result reads "not run" (#949) |
| Mutation testing (T-12) | Surviving mutants in a pull request's diff | `mutants.yml`, by hand; 4 runs, the last on 11 December | macOS-only code: on PR 954, 62 of 71 mutants were "missed" because the app's modules do not compile on Linux (#956). Shell scripts (cargo-mutants mutates Rust only); verifiers mutate those by hand, which the sampled pull requests show they do | A "missed" on app code means "not compiled", not "not tested" |
| Version gate R-1 to R-6 (T-12) | One line per question for a candidate commit | By hand, by the coordinator | See section 1.1 | See section 1.1 |
| Morning report | R-3 with detail: each nightly job's newest scheduled run on `master`, its age, the budget nightly, open tracking issues | By hand, at the coordinator's rounds | Any workflow not in `scripts/nightly-jobs.txt`: CI, Look, End to end, Rig build on `master` | A cancelled CI run on `master` after its one re-run "stays red for the morning report" (`scripts/ci-rerun-cancelled.sh` header), but the morning report never reads CI |

### 1.1 The version gate, rule by rule

| Rule | What it reads | Judgement |
| --- | --- | --- |
| R-1 steps | The steps file through `hands-on.sh plan`; a `[mac]` or `[m]` step needs a green result on the commit, a `[person]` step needs a code P1 to P7 | Sound mechanics, but a P-code is taken on trust. 0.3.1: green with 38 of 45 steps "needs a person" (`docs/results/2026-12-11-hands-on-0.3.1.md`) |
| R-2 ledger | "Found by the owner" rows: each named test exists and passed on the commit | Sound. All six test names of the two 0.3.0 rows exist (`crates/hyperme-core/tests/tasks_older_arrivals.rs`, `crates/hyperme-core/tests/mail.rs`, `crates/hyperme-core/tests/scheduler.rs`, `crates/hyperme-platform/tests/task_store.rs`) |
| R-3 nightly | Newest **scheduled** run per job on `master` (`EVENTS = {"schedule"}`, `scripts/version-gate.sh:72`); 36 h late, 60 h red; then `budget-nightly.sh --check` on his Mac | Two problems. The budget nightly reads a tool and data on his Mac that he decided will not be installed (#936), so R-3 cannot be green by design until #936 moves it to a runner. GitHub starts the scheduled runs 13 to 16 hours late (cron 03:00 and 03:17 UTC; runs created 17:16, 17:51, 18:20, 19:40 UTC on 11 to 13 December), which the 36/60-hour rule absorbs but which means "last night" is usually the previous afternoon. A cancelled scheduled night has no test case (#967) |
| R-4 providers | Provider files changed since the last tag, each with a passed provider check after its change | Sound idea, all-or-nothing in practice (#949). Connector files are excluded (`scripts/provider-files.txt`) and no other rule covers them: a change to `mcp.rs` or `oauth*` needs no live connector check before a release |
| R-5 release | `update-test`, `idle-compare`, `rehearsal` lines of the candidate record | Does not read the runner idle check (#958). The idle comparison on his Mac runs without the key listener |
| R-6 reports | Nothing counted a check that ran nothing | Accepts any existing file as evidence for most kinds (#920) |

On the 0.3.1 candidate (`docs/results/2026-12-11-version-gate-0.3.1.md`): R-1 green, R-2 green,
R-3 red, R-4 red, R-5 red, R-6 green. The reds were recorded as exceptions or "not built yet".
That was honest for a version that predates the test system, but it also shows the gate has no
teeth: `scripts/release-macos.sh` never calls it (#958).

## 2. Every known bug, and what catches it now

"Proven" means a test that failed first or a mutation that a test kills, recorded in the pull
request. I did not re-run any of them (see "What I did not check").

### Found by the owner

| Bug | What catches it now | Proven how |
| --- | --- | --- |
| #737, Today hid open undated to-dos from earlier days (0.3.0) | Unit tests in `tasks_older_arrivals.rs` and `task_store.rs` (four plus one, named in the ledger) | Tests written for the bug; R-2 checks they exist and pass. Audit fault 1 of the plan would prove it by seeding; not run |
| PR 739, archived mail never left: a saved job kept an old tool list (0.3.0) | `the_fake_applies_the_jobs_allowlist`, `an_archived_todo_closes_under_a_job_saved_before_the_recheck`, `seed_refreshes_built_in_tools_and_keeps_state`; the update test's fill now holds a stale built-in job (PR 931) | PR 931 records a `seed` mutation caught. The **class** (a fake that differs from the real service) is held only for Google's four recorded shapes, and only as fresh as the last hand run of the connector check |
| #645 (0.2), Bluetooth microphones cut first words | The replay suite models a late start (spec 671 slice 1, `replay-suite.sh` on every Mac CI run); the nightly measures key-down on the runner's virtual input | A real headset: nothing. The budget nightly that read his real traces is not installed (#936). This stays P1 by nature, but its watch is gone |

### Caught by a machine before him in 0.3.1, still open

| Bug | State | What catches it now |
| --- | --- | --- |
| #870 items 1, 2, 5, 6 (web view menu on a to-do row; a synced account listed as not synced; Escape does not close the quick sheet; an unrelated question added to the open thread) | **Open** | Nothing automated; found by the coordinator's pass on the test copy. If any of them is in the owner's feedback list, it will be built without a regression check unless the thread adds one |
| #868, #869, #902 (typed commands and the day question) | Fixed by PRs 872, 913, 919 | Rust tests through the command and `sheet_ask` paths; PR 872's verifier named four mutations at the 868 call sites; PR 919 drives `sheet_ask`'s own wiring. The end-to-end run has "a typed question reaches Chat" |

### The 0.3.1 list

Each item of `docs/plans/2026-12-09-v0-3-1.md` has its tests cited by issue number in the tree
(count of files citing it: #745 15, #749 9, #748 4, #703 6, #639 13, #704 4, #740 3, #692 14,
#723 11, #641 11, #722 8, #707 3, #634 4, #400 6, #374 5, #587 1). Two items deserve a note:

- **#465** (sheet opening downward from a top-edge bubble): no file in the tree cites it; its
  criterion was a page screenshot. I did not find which reference image holds it.
- **Items whose criterion is "needs a person"** (#704 AC-6, #577 AC-19, #119 AC-1 and AC-2, #692
  AC-4, #723 AC-8, #641 AC-33): no machine check, by design. #692 AC-4 (the permission message
  after a signer change) is partly reached by the release rehearsal's start on a clean runner
  (T-10 AC-3); the others wait for the owner.

**Summary:** the two bugs the owner found in 0.3.0 now have tests that R-2 checks every release.
The classes behind them are held less firmly: fake drift only through a hand-run check, real
hardware only through the owner. Four machine-found bugs (#870) are still open.

## 3. The known gaps, judged

| Gap | Judgement |
| --- | --- |
| Hands-on machine steps run by desktop control on his Mac, not on a runner (#953) | **Blocks the feedback work, partly.** Desktop control on his Mac needs him away, is stopped by his use, can only be done by the coordinator's own session (`.claude/agents/hands-on.md`: a delegated agent's clicks came back "user interrupt"), and is judged by the same session that clicks. The end-to-end rig already sets `<select>` values (`scripts/rig-e2e-lib.sh:185`, `:227`), so the "native dropdown" steps M-2, M-4, M-5, M-6, M-11 are reachable on a runner once the scenario has a stand-in connector. #953 names that stand-in for M-3; the dropdown steps would need it too, which #953 does not list. Until then, every feedback item about mail, commands or connectors will land on his Mac or on him |
| Mutation testing on Linux misses macOS-only code (#956) | **Fix soon.** For the app crate a "missed" means "not compiled"; verifiers have been mutating by hand instead (PRs 895, 954, 931, 934 record it), which works but depends on the verifier's diligence. A macOS job costs Mac minutes; leaving the macOS-only files out of the Linux run with that said in the summary is the cheap half |
| Untested runtime lines (#957) | **Fix soon** for the five on the live dictation path (lines 465, 1098, 1101, 1130 of `runtime.rs`, and the stale arm at 2673): a fault there reaches dictation and no check sees it. The trait forwards can wait: only a running app reaches them, and `app-start` and the nightly do |
| Idle check can be skipped at release (#958) | **Fix soon** (fix item 4) |
| Idle with the key listener on (#955, #839) | **Can wait.** Measured once on his Mac on 12 December (CPU 0.025%, 24 MB, 0 wake-ups) and both issues are closed. The gap is that no per-candidate check has the listener on; worth a line in the release checklist rather than new machinery. One process note: the first try on 12 December ran a test copy with keys on while the Mac woke and was in use (#955 comment of 12 December), because the keep-awake did not hold; a script run has no "owner returned" stop as the desktop-control pass has |
| Provider check all-or-nothing (#949), harness cannot read the test copy's keys (#950) | **Fix soon.** Not a safety gap: both make R-4 red for reasons unrelated to risk, which teaches everyone to accept red |
| Cancelled Mac runs of three workflows never re-run (#964) | **Blocks the feedback work** as part of fix item 2: with 6 of 10 Look runs on `master` cancelled, a regression on `master` can sit unseen |
| Hosted Mac capacity | **Fix soon.** On 11 December the project used about 4,200 Mac minutes (my count of job run time; about 650 of them the idle bisect); job queue time had a median of 0.4 minutes but a 90th percentile of 27 minutes and a maximum of 69. A code pull request costs about 30 to 45 Mac minutes per push (CI's Mac jobs about 20, Rig build 7, End to end 4, Look 14 when pages change); a night costs about 45 (live job with soak about 40, app start 6). Three to five feedback threads pushing several times a day will reproduce 11 December's queues. Nothing breaks silently when the queue is long, except cancellations, which are fix item 2 |
| Soak memory growth with a narrow margin (#966) | **Fix soon.** 3,344 and 4,496 KiB against 5,120 on two nights. Either a slow leak in the page process (about 108 KiB a dictation on 12 December) or noise; one longer soak tells which. A red soak night from noise will cost a morning |
| Nightly follow-ups (#967) | **Can wait**, except the cancelled-night case for R-3, which is a test of a rule already right |
| #920 (R-6 accepts any file) | **Fix soon** (fix item 4) |
| App-start nightly had no scheduled run on record for R-3 | **Resolved since.** Scheduled runs exist on 11, 12 and 13 December (49143030468, 49009263764, 48860770998), all green |
| Dependabot alert on `glib` (Linux, through Tauri; medium, open since 26 November) | **Can wait.** Linux is not shipped. No issue tracks it; it should have one so it is not forgotten when Linux starts |
| No live check with the test Google account on a runner (#881, owner said later) | **Fix soon, his decision.** Without it, a Google change is found only when someone hand-runs the check; the PR 739 class is exactly this. A middle way the owner could weigh: the coordinator runs the hand check at each candidate, recorded in the candidate record, and R-4 covers connector files too |
| Nothing installed or left running on his Mac (#936) | **Fix soon.** The rule is right and is held in the scripts I read (`hands-on.sh` stops only its own pid; `idle-compare.sh` refuses any bundle but the dev app). Its consequence is that R-3 is red by design and the real-hardware watch is gone; #936 moves the budget nightly to a runner, which can watch key-down on the virtual input but not his hardware |

## 4. The process

### 4.1 Twelve merged pull requests, sampled

| PR | Size stated | Review recorded | Verifier | Notes |
| --- | --- | --- | --- | --- |
| 962 (T-7 slice 8b) | L | Two reviews; FIX FIRST then MERGE | The verifier's items of #959 answered | Head `a105201` named in the body |
| 954 (T-11 runtime glue) | M | FIX FIRST, answered; two reviews (live path) | By mutation; survivors filed as #957 | Head named |
| 948 (T-9 idle) | M | Critic FIX FIRST, four findings taken | **NOT VERIFIED at `d0dcaaa`, "answered"** in later commits; no re-verification on the head `ac19c54` is recorded | Merged on the author's answer to a NOT VERIFIED |
| 934 (T-6 slice 7) | **not stated** | Two reviews FIX FIRST on `cb3ec7a`, answered | Verifier's mutants recorded | Head `323cf60` not named |
| 931 (T-8) | M | FIX FIRST then MERGE on `42847f8` | The coordinator's verification, four mutants killed | Head `5ae1d74` named; its Mac run was cancelled once for lack of a runner |
| 913 (#902 fix) | M | MERGE, FIX FIRST fixed in `4c5a930` | Verifier | Head named |
| 910 (T-12) | M | FIX FIRST then MERGE | The coordinator's; survivors fixed in PR 918 | — |
| 895 (T-1 part 1) | M | Two reviews; FIX FIRST then MERGE | **Three rounds, each NOT VERIFIED** (`0eb5b25`, `2a78d1e`, `7acb1f5`); the last survivor answered; no pass recorded on the head `8a11922` | Two reviews as required for input code |
| 872 (#868, #869) | M | FIX FIRST and the design pass | NOT VERIFIED on `e85dcc3`, four survivors answered | — |
| 905 (provider check notice) | S | **No review recorded** | "Removing the notice fails the test" | An S change to a script that reads keys |
| 952 (T-10) | **not stated** | Critic FIX FIRST on `8ae38ba`, fixed | Mutants of the delta recorded as killed; no pass named as the verifier | States its own deviation (no draft release) |
| 909 (T-5) | M | FIX FIRST on two points | Verifier's findings filed as #937 to #941 | Merged with #940 (red Look blocks nothing) known |

Every sampled pull request had all checks green on its head (`gh pr checks`), a `## Lessons`
section, and reviews written in the body, not as GitHub reviews. The gates are run by a general
agent told to read the project's gate file, which the bodies say each time, as CLAUDE.md allows.

What the sample shows:

- **The gates are used, and they work.** Most pull requests had at least one FIX FIRST and at
  least one verifier finding that tests had passed; the ledger's 172 is real.
- **The weak joint is the last step.** In 948 and 895 the last verifier word on record is NOT
  VERIFIED on an earlier commit, followed by the author's answer and a merge. The build path says
  "merge only after the fixes are pushed and every check is green", not "after the verifier says
  passed on the head", so this is within the rules as written, but it means the verifier's verdict
  is not always on the head that merged. In 931 and 962 it is.
- **Two of twelve did not state a size** (934, 952); one S change had no review on record (905).
  Small, but the build path says a step is never skipped without saying so.
- **Nothing in the sample was ceremony that caught nothing.** The architect pass appears only
  where the path asks for it. If anything is light, it is the design pass on screenshots: the
  feedback list is mostly about what the user sees, and that pass exists only where a thread
  remembers to take screenshots.

### 4.2 What is missing from the build path

1. **A rule that ties a user-visible criterion to a machine check of the running app.** The path
   asks for tests per `AC-n` and a verifier; it does not ask that a behaviour the owner will try
   gets an end-to-end or live check. Today the end-to-end run has five tests.
2. **A reviewer for the P-code.** Step 8 lets the verifier answer "needs a person"; nothing
   checks that the reason is one of spec 671 section 6's, as opposed to a tool limit.
3. **One owner of `master`'s health.** Red or cancelled Mac runs on `master` outside CI are
   nobody's job (Look red since 11 December, unfiled).

## 5. Flakiness and cost

| Check | Noise seen | Effect |
| --- | --- | --- |
| Look, page images | `settings-language` failed twice on `master` (light on `20230ba`, dark on `ce1982d`) with no change under `app/web` or `app/ui-tests` between; `calendar-week-fetch-on-stop` failed once (`b20e520`); 0-pixel comparisons, no retries by design (#941) | Red `master`, unreported |
| Live job, soak | Margin of 600 to 1,800 KiB on two nights; never retried (#966) | Likely red nights from noise |
| Live job, other checks | One retry; red then green reads "unreliable", which is a green run | A real intermittent fault can stay green for many nights, listed only in the tracking issue |
| Mac runner allocation | 9 Mac jobs cancelled with no run time on 11 December; queue up to 69 minutes | CI re-runs once; other workflows not (#964) |
| `speechmatics_quota` test | Quarantined until 24 December 2026 (`.config/quarantine.txt`, #810) | Expires inside the feedback work; R-4 makes its fix expensive |

**Mac minutes:** about 45 a night, about 30 to 45 per push of an app pull request, about 60 to 70
per release candidate (rehearsal 19, idle check 39, update test 13), plus one-off bisects
(130 per job). A busy day of four writing threads was about 4,200. Minutes cost nothing while
the repository is public; the cost is the queue.

**When the queue is long:** pull requests wait up to an hour for Mac checks; Mac jobs can be
cancelled without ever starting; CI re-runs its own once, the other workflows stay cancelled
(#964); a cancelled run reads as neither red nor green on `master`, and the morning report does
not show it. A hand start of the live job queued at the schedule's hour can replace the
scheduled night, which then reads "left no verdict" (#967).

## 6. The one question: a feedback item built next week

The path today, for an item that changes what the user sees:

1. The thread builds it under the build path: tests per `AC-n`, a clean-context review, the
   design pass if the user sees it, the verifier against each `AC-n` with mutations on M and L.
2. CI, app start, Rig build and End to end run on the pull request; Look if pages changed.
3. The thread or the verifier writes the item's hands-on steps into the version's steps file,
   each tagged `[run]`, `[mac]`, `[m]` or `[person: P<n>]`.
4. At the candidate, the coordinator runs the `[mac]` steps on the test copy on his Mac while he
   is away (`hands-on.sh`), the rehearsal and update test on a runner, the idle comparison on his
   Mac, the provider check if provider files changed.
5. `version-gate.sh` answers R-1 to R-6; the owner gets the `[person]` steps.

**Where it can still be bypassed, most likely first:**

1. **A step tagged `[person: P4]` (or any P-code) that a machine could run.** R-1 accepts it. In
   0.3.1, 12 steps on the test copy took this route. This is the main way an untested step
   reaches him. (Fix item 1.)
2. **A step whose only machine run is the coordinator's own desktop-control pass.** It is run and
   judged by one session, on his Mac, only while he is away; if he never leaves the Mac long
   enough, steps read "not run" and the choice becomes ship or ask him. (Fix item 5, #953.)
3. **A red or cancelled Mac check outside CI** (Look, End to end, Rig build, Update test) at
   merge time or on `master`: nothing blocks the merge (#940) and nothing reports it. (Fix item 2.)
4. **A change to the hands-on runner itself** merges without its test suite running. (Fix item 3.)
5. **The release itself**: the gate is not called by the release script; its reds can be waved
   through as exceptions; R-6 takes any file as evidence. (Fix item 4.)
6. **A behaviour with no end-to-end or live check.** The verifier may pass every `AC-n` on unit
   and page tests with mocks, while the real wiring (the `runtime.rs` lines of #957 are the
   example) is held by nothing.
7. **Between versions:** nothing stops an item from being shown to the owner before a candidate
   exists (a test copy installed for a quick look). The rule "what reaches the owner is already
   tested" lives in CLAUDE.md and the verifier's file, not in a script.

## Every gap, with severity

| Gap | Severity | Tracked by |
| --- | --- | --- |
| P-codes taken on trust; machine-runnable steps on the test copy go to the owner (12 in 0.3.1) | Blocks the feedback work | no issue |
| Look red on `master` (`settings-language`; also `calendar-week-fetch-on-stop` once), outside the CI gate and the morning report | Blocks the feedback work | #940, #941; the two failing tests: no issue |
| Cancelled Mac runs of End to end, Look, Rig build never re-run | Blocks the feedback work | #964 |
| `scripts/test-hands-on.sh` and `scripts/test-check-structure.sh` run by no workflow | Blocks the feedback work | no issue |
| Morning report reads only `nightly-jobs.txt`, not `master`'s other workflows, although `ci-rerun-cancelled.sh` relies on it | Blocks the feedback work (part of fix item 2) | no issue |
| Mail, commands and connectors not reachable by the end-to-end rig (no stand-in connector) | Fix soon (blocks only items in those areas) | #953 |
| No rule that a user-visible criterion gets an end-to-end or live check | Fix soon | no issue |
| Version gate not called by the release script; reds accepted as exceptions | Fix soon | #958 (part); no issue for the refusal |
| R-5 does not read the runner idle check | Fix soon | #958 |
| R-6 accepts any file as evidence | Fix soon | #920 |
| R-3 cannot be green while the budget nightly lives on his Mac | Fix soon | #936 |
| R-4 all-or-nothing; harness cannot read the test copy's keys | Fix soon | #949, #950 |
| Connector files covered by no release rule; connector check hand-run only | Fix soon, the owner decides the nightly | #881; the release rule: no issue |
| Mutation run cannot compile macOS-only app code | Fix soon | #956 |
| Runtime lines on the live dictation path held by no test | Fix soon | #957 |
| Soak margin narrow, cause of growth unknown | Fix soon | #966 |
| Verifier's verdict not always on the merged head (PRs 895, 948) | Fix soon (a line in the build path) | no issue |
| Hosted Mac queue at 4,000+ Mac minutes a day | Fix soon (limit concurrent writing threads, or skip Look and End to end on pull requests that cannot affect them) | no issue |
| Four machine-found bugs of #870 still open | Can wait (product), but each needs a check when fixed | #870 |
| Scheduled runs start 13 to 16 hours late | Can wait | no issue |
| "Unreliable" nights read green | Can wait | no issue |
| Cancelled scheduled night untested in R-3; other #967 items | Can wait | #967 |
| `glib` Dependabot alert | Can wait | no issue |
| Idle with the key listener on, per candidate | Can wait | #955 (closed), #839 (closed) |
| #465 has no citing test | Can wait | #465 |
| Seeded-fault audit (R-7, plan section 7) not done | Blocks calling the system proven, not the first feedback threads | no issue |

## What I did not check

- I ran no test, build or self-test script. In particular I did not run `scripts/test-hands-on.sh`
  to see whether it passes on `master` today, and I did not seed any fault (R-7 is open).
- I did not read every script line by line: I read the gate, the workflows, the hands-on agent
  and runner header, the live job, the rerun script's header and the end-to-end library's test
  list. The refusals I credit in the scripts are as their headers and tests describe them.
- I did not check the owner's Mac, his installed app, the test copy, the test accounts, or any
  run folder of the hands-on pass (its screenshots stay on his Mac).
- Mac minutes are my sum of job run times from the Actions API for 11 to 13 December, not a bill;
  queue time is job start minus job creation.
- I sampled 12 merged pull requests, not all of T-1 to T-13; branch protection settings and
  repository secrets were not read.
- I did not confirm which reference image holds #465's criterion, nor whether the two
  `settings-language` failures are flakiness or a real difference (the logs show the comparison
  failing with no page change between the runs).
