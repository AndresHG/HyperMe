# The test system: the frozen list

The version after 0.3.1 and before the owner's feedback list. Its goal is the owner's, from
10 December 2026, in substance: the development and test system covered end to end, every check
really running, new tests generated where code is untested, and the coordinator able to test the
real app without him, robust and modular. The decision to do this before the feedback list is
his own answer of 9 December 2026 ("Sí, antes del feedback", recorded in
[the platform theme](../themes/platform-build-tests.md)); the layers come from
[how we test](../research/2026-12-10-how-we-test.md), adopted with his decisions 1 to 5 of
10 December 2026.

The list is frozen when the coordinator starts it: nothing joins unless it unblocks an item on
it; what is not done is cut or moved. No dates on the version or its items (owner, 9 December
2026). Every item follows the build path in [CLAUDE.md](../../CLAUDE.md); no paid API or key in a
test. The milestone is named by the coordinator (default "0.3.2: test system").

## 1. The goal, and what "robust" means

1. Every step the owner was asked to do in 0.2, 0.3 and 0.3.1 is now run by a machine, or listed
   with the reason no machine can run it.
2. The real app is driven on a clean Mac (hosted runner) every night, and on his Mac only when he
   is away, never against his data, his accounts or his installed copy.
3. Connectors are checked against the real services with the project's test accounts; providers
   on change and before a release only.
4. A release candidate is updated from the previous release, measured at idle and rehearsed
   before it reaches him.
5. Before the feedback list starts, an independent audit seeds known faults and counts how many
   the system catches.

"Robust" is the set of questions below, each answered by a machine. **R-1 to R-6** are answered
by `scripts/version-gate.sh` (item T-12), on the release candidate's commit; R-7 by the audit.

| # | Question | Answered by | Red when |
| --- | --- | --- | --- |
| R-1 | Is every "needs a person" step of this version either run green by a machine on the release candidate, or listed with its reason? | `version-gate.sh steps` over the version's steps file, T-4's results and the ledger's reports | a step with neither a green machine result on that commit nor a reason code P1 to P7 from spec 671 section 6 (the ledger's closed list in `scripts/rig-ledger.sh`); an M step (a machine on his Mac) or a `[mac]` step counts only with a green result on that commit |
| R-2 | Does every bug the owner found in this version have a check, inside the same version? | `version-gate.sh ledger` over `docs/results/sittings-ledger.md`, whose "check added" column holds exact test names after T-12 AC-2 | a "Found by the owner" row of this version whose test names are absent from the tree or did not run green on that commit |
| R-3 | Did every nightly run, and is each green or reported? | `version-gate.sh nightly` (also the coordinator's morning report) | a nightly job whose newest run is older than 60 hours (two missed nights; one missed night, 36 hours, is shown "late", not red), or a red newest run with no open tracking issue |
| R-4 | Has every provider whose code changed since the last release had a real-provider check on a commit at or after that change? | `version-gate.sh providers` over the candidate record (below) and `scripts/provider-files.txt`, which names the provider files (`speechmatics.rs`, `openai_rt.rs`, `llm/`, `cleanup.rs`, `chat.rs`, `commands.rs`, `any.rs` and the like) apart from the connector files (`mcp.rs`, `oauth*`, `actions.rs`, `setup.rs`) | a listed provider file changed after the newest recorded check, or a file under `crates/hyperme-providers/src/` that the list does not classify |
| R-5 | Did the release candidate pass the update test, the idle comparison and the release rehearsal? | `version-gate.sh release` over the candidate record | any of the three missing or red for that commit |
| R-6 | Did any check that ran nothing read as passed? | `rig-ledger.sh`'s own rules (spec 671 AC-19, AC-20), called by the gate for every report; the gate has no parser of its own | a skipped, quarantined, repeated or other-commit report counted as passed |
| R-7 | Does the system catch faults it was not told about? | the audit (section 7) | fewer caught than section 7 requires |

A red nightly reaches the coordinator's round (R-3): each nightly job opens or updates one
tracking issue with check names and numbers only (spec 671 AC-32's rule, applied to every
nightly), and the morning report lists every open one.

**The candidate record.** Results that land after the candidate's commit (the hands-on table,
the idle comparison, the provider check, the update test and the rehearsal) are each written as
one fixed line in `docs/results/candidates/<commit>.md`: `<kind> <passed|failed|not run>
<evidence path or run link>`, numbers and names only. `version-gate.sh` reads that file for the
candidate's commit. The order for a candidate: the draft release, then the update test, the
rehearsal, the idle comparison, the hands-on pass and any provider check, then the gate.

## 2. What exists today (checked on `master` at 2d58c35)

| Piece | Where | State |
| --- | --- | --- |
| Unit, engine, command and page tests; bubble renders | `.github/workflows/ci.yml` | every pull request; page images not compared in CI (`--ignore-snapshots`) |
| The verifier gate | `.claude/agents/verifier.md` | in use since 0.3.1; it caught more than a dozen faults reviews had passed ([sittings ledger](../results/sittings-ledger.md)) |
| Rig slice 0 (headset tool), slice 1 and 1b (replay microphone) | PRs 695, 700, 801 | merged |
| Rig slice 2: budget report and nightly script | PRs 837, 840; [BUDGETS.md](../BUDGETS.md) | merged; its step 3 (read the owner's 30 days) and step 5 (install the nightly) are the coordinator's and not done |
| Rig slice 3: the ledger | PR 761, `scripts/rig-ledger.sh` | merged; CI does not upload reports to it ([#764](https://github.com/AndresHG/hyperme/issues/764)) |
| Rig slice 5: the probe of a hosted Mac | PR for #756, [results](../results/2026-12-09-rig-probe.md) | merged |
| The test copy as its own app, "HyperMe Dev" | PR 844 (#841) | merged; a desktop-automation agent can click in it; its first run failed in three ways (a thread is fixing it) |
| A test Google account connected in the dev app | the coordinator, 10 December 2026 | exists; no check uses it yet |
| A read-only live check of Gmail | `crates/hyperme-providers/examples/google_live_check.rs`, `linear_live_check.rs` | run by hand |
| A paid check of the cleanup provider | [#641](https://github.com/AndresHG/hyperme/issues/641), Run A | run once by hand, 10 December 2026 |
| The hands-on steps of 0.3.1 | `docs/results/0-3-1-hands-on-steps.md` | being collected by a thread; not on `master` |

What 10 December taught, and where this plan answers it:

| Lesson | Answered by |
| --- | --- |
| (a) Background clicking in the dev app stops whenever the owner uses the Mac | Section 4: hosted runners first; his Mac only when he is away; a second user and a VM weighed |
| (b) A version's hands-on steps were scattered and partly unwritten | T-4 (the steps file is the input; R-1 holds it) |
| (c) The dev app's first run failed three ways | an outside dependency of T-4 (the thread fixing it); T-1 holds the isolation |
| (d) Idle CPU and memory regressed unnoticed (#839) | T-9 |
| (e) Hosted Mac runners were unavailable twice for one pull request | T-2 (a cancelled Mac job is re-run once), R-3 (one missed night is tolerated, two are red) |
| (f) Test copies write the installed app's log folder (#843) | T-1 |

## 3. The closed list

Thirteen threads, T-1 to T-13, about nineteen pull requests (T-3 three; T-1, T-2, T-6 and T-7 two each; T-9 one or two), at the top of "about a dozen threads"; if it runs long, T-12's mutation run (AC-4, AC-5, with audit fault 19) and T-9 AC-4 are cut first. Each owns its area of code alone while it runs. A thread with two
or more pull requests opens them in order. Sizes as in `CONTRIBUTING.md`. "Runner" means a free
standard hosted runner; the repository is public, so their minutes cost 0 USD
([spec 671 section 9](../../specs/671-test-rig/spec.md)). Queue time is extra and not bounded.

**No test touches the owner's real data, account or installed app.** Every item below holds
this: runner jobs run on throwaway machines; on his Mac only the dev app runs, with its own data
folder (`HyperMe Dev`), its own keychain service, its own log folder (after T-1), no global keys
unless started with `HYPERME_DEV_KEYS=1` (#842), and the project's test accounts. The rig
scripts refuse to run off a hosted runner (spec 671 AC-27), and nothing in this plan relaxes that
guard. No build older than T-1 runs on his Mac (T-9's bisect runs on a runner). No check reads
the installed app's keychain service `ai.hyperme.connector`.

**`ci.yml` has one writer in this version: T-2.** Every new job of T-5, T-6, T-7, T-8, T-9, T-10
and T-12 goes in a workflow file of its own (new files, agreed with the build-speed thread).

### T-1: Test copies kept apart from the owner's app, M

Issues [#843](https://github.com/AndresHG/hyperme/issues/843),
[#847](https://github.com/AndresHG/hyperme/issues/847),
[#845](https://github.com/AndresHG/hyperme/issues/845),
[#820](https://github.com/AndresHG/hyperme/issues/820),
[#835](https://github.com/AndresHG/hyperme/issues/835),
[#846](https://github.com/AndresHG/hyperme/issues/846). Two pull requests: the app (1 to 7),
then the bundle script (8 to 10).

**Area:** `app/src-tauri/src/install.rs` and the test-copy call sites (`main.rs`, `runtime.rs`
log paths, `walkthrough.rs`, `home.rs`, `permission_notice.rs`, `connectors` link handling),
`crates/hyperme-platform/src/crash.rs`, `crates/hyperme-platform/src/card_keys/macos.rs`, and
for AC-4 the scripts that launch a copy (`measure-idle.sh`, `gate-391.sh`, `budget-nightly.sh`,
`replay-suite.sh`, `keydown-turns.sh` and any other that starts one); then
`scripts/bundle-macos.sh`, `app/src-tauri/src/dev_bundle_tests.rs`.

**Costly failure:** a test copy writes into, reads or acts for the owner's installed app.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | A test copy, the dev app included, writes warnings, crash files, the permissions log and `timing.tsv` under `~/Library/Logs/HyperMe Dev`; the installed app keeps `~/Library/Logs/HyperMe` (#843) | Rust test per call site with `forced::kind(Kind::DevApp)` and `forced::test_copy(true)`, over a temporary home |
| 2 | The four sites of #847 each have a test run with `forced::kind(Kind::DevApp)`; narrowing a site to `Kind::TestCopy` fails that test | the tests; the verifier applies the four mutations by hand or with T-12's mutation run |
| 3 | The dev app installs no card-key tap unless it was started with `HYPERME_DEV_KEYS=1` (#845; default and veto in section 6) | Rust test of the gate with `forced::kind(Kind::DevApp)`: with the switch off, the tap's installer is never called |
| 4 | An installed copy started with `HYPERME_REQUIRE_TEST_COPY=1` exits at once, before any data folder, keychain or log is opened; every test script sets it (#820) | Rust test of the start-up order with a forced installed verdict; a script test that each script under `scripts/` that launches a copy exports it |
| 5 | A `hyperme://` link that reaches a test copy is not acted on (#835, line 2) | Rust test of `RunEvent::Opened` and `connectors::open_link` with a forced test-copy verdict |
| 6 | No new log or data path is opened before the verdict is known | the AC-1 tests start from a home with no folders and list what was created |
| 7 | `docs/themes/platform-build-tests.md` says where a test copy's logs go | the reviewer reads it |
| 8 | Every script that copies a release bundle for a test strips `CFBundleURLTypes` before the first launch and signs again (#835, line 1) | script test: the copy's Info.plist has no URL types |
| 9 | `bundle-macos.sh --dev --dest <folder it cannot open>/sub` exits 2 with a message and never loops (#846) | `dev_bundle_tests.rs` case with a mode-000 folder and a timeout |
| 10 | The walk over parent folders stops on `.` and on an empty path | the same test file |

**Needs a person:** none. Whether two running copies' taps ever fight is not tested with his
copy: with AC-3 the dev app has no tap beside his. **Cost:** CI only. **Depends on:** nothing.
Two reviews (it takes keyboard input from other apps).

### T-2: CI reports reach the ledger; Mac capacity and case gaps, M

Issues [#764](https://github.com/AndresHG/hyperme/issues/764),
[#816](https://github.com/AndresHG/hyperme/issues/816), and lesson (e). Two pull requests:
reports (1 to 6), then CI health (7 to 9). [#815](https://github.com/AndresHG/hyperme/issues/815)
is a measurement the coordinator runs (no code; numbers next to
`docs/results/2026-12-10-ci-mac-times.md`); a card follows only if the numbers say so.

**Area:** `.github/workflows/ci.yml` (this version's only writer of it, agreed with the
build-speed thread), a new
`.github/workflows/rerun-cancelled.yml`, `.config/nextest.toml`, `scripts/rig-ledger.sh`,
`scripts/ci-build-reads.sh` and their tests.

**Costly failure:** the ledger says "passed" for a check that did not run, or a cancelled Mac job
reads as green.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | CI uploads, per runner, nextest JUnit, the Playwright JSON, `swift test` output and the shell scripts' records, each folder with a `commit` file naming both the merge commit and the head | one CI run's artifacts listed by `gh run view`; `test-rig-ledger.sh` case over a downloaded set |
| 2 | `rig-ledger.sh --from-ci <commit>` fetches those artifacts and judges them with the same rules as local reports | `test-rig-ledger.sh` with a recorded artifact set and a stubbed `gh` |
| 3 | A page report run with `--ignore-snapshots` marks its image comparisons "not run", never passed | `test-rig-ledger.sh` case |
| 4 | Swift runs are judged finished per test bundle | `test-rig-ledger.sh` case with one bundle that crashed |
| 5 | A `-dirty` build and an empty commit print a correct message (#764 comments) | `test-rig-ledger.sh` cases |
| 6 | A P1 or P2 script prints its own steps with `--steps`, and the ledger uses them (spec 671 design 10.3; this is not the steps-file format, which T-4 owns) | `test-rig-ledger.sh` case with a stand-in script |
| 7 | A Mac job cancelled before it acquired a runner is re-run once by `rerun-cancelled.yml`; a second cancel leaves the run red and named in the morning report | a hand-started run of the workflow against a recorded cancelled run id (`gh run rerun` stubbed in its script test) |
| 8 | A documentation path in any letter case fails the build-reads check on the Mac too (#816) | `test-ci-build-reads.sh` case with `DOCS/real.md` (Mac job) |
| 9 | No step of CI is skipped or allowed to fail to make these pass | the reviewer reads the diff |

**Needs a person:** none. **Cost:** a few seconds per run for uploads; artifacts kept 14 days.
**Depends on:** nothing.

### T-3: Live checks: test-account fixtures, connectors, providers, L (three pull requests)

The research's layers 3a and 3b, and the seeding the hands-on runner needs. Missing pieces no
issue covers today: the thread opens one issue per pull request.

**Area:** a new example `crates/hyperme-providers/examples/test_account.rs` (the seeder and the
connector check, test tooling only, never in the app binary; an example of an existing crate, so
fmt, clippy and `deny.toml` cover it), built on the crate's own `oauth` (`OAuthClient`,
`SystemBrowser`), `hyperme_core::secrets::SecretStore` and `tests/fake_oauth`, with no OAuth or
keychain code of its own; `crates/hyperme-providers/tests/fixtures/live-shapes/` and a test
beside `tests/fake_mcp*`; new workflows `live-connectors.yml` and `live-providers.yml`;
`scripts/provider-check.sh`, `scripts/provider-files.txt`. `google_live_check.rs`, which can
read the installed app's grant for hand-run checks with the owner's yes, is not used or changed
by this plan.

**Costly failure:** a check writes into, reads or revokes the owner's own Google account; a paid
call runs without his yes; mail is sent as anyone.

**PR 1, test-account fixtures (Google).** Test mail and events get into the test account
without sending mail as anyone: the seeder adds messages straight into the test mailbox with
Gmail's `users.messages.insert`, which places a message in a mailbox with labels and does not
send it ([Google's reference](https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/insert),
not yet run here), and adds events to the test account's own calendar with `events.insert` and no
attendees, `sendUpdates=none`
([reference](https://developers.google.com/workspace/calendar/api/v3/reference/events/insert)).

The app's Google grant cannot do this: its preset holds `gmail.readonly`, `gmail.compose` and
calendar scopes, and forbids `gmail.modify` and `gmail.send`
(`crates/hyperme-core/presets/google.toml`, held by `crates/hyperme-core/tests/registry.rs`). So
the seeder has **its own grant**, on the separate Google Cloud project of decision 2, for the
test account only, with the scopes `gmail.modify` (insert, label, move to trash) and
`calendar.events`, stored under its own keychain service `ai.hyperme.test-seeder`, the way
`linear_live_check.rs` keeps its own. It never goes through the app's preset or its scope check
and never reads `ai.hyperme.connector` or `ai.hyperme.connector.dev`. Calling Google's API
directly from test tooling is consistent with "connectors go through MCP": that rule is about the
app, whose path stays MCP (the architect pass's answer, recorded here).

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | The seeder takes invented mail and events from fixture files in the repository (senders under `example.com`, no real names), and marks each item it creates (a label `hyperme-test` on mail, a private extended property on events) | Rust test of the fixture parser and of the requests it builds, against the fake OAuth server |
| 2 | It runs only when the signed-in address equals `HYPERME_TEST_ACCOUNT` and is not in `HYPERME_OWNER_ACCOUNTS`; it refuses when either is unset or empty | Rust tests: another address, an unset deny list, an empty deny list, each refused before any mailbox call |
| 3 | `clean` moves only marked items to the test account's trash (Gmail empties it after 30 days) and deletes only marked events; it never revokes a grant ([mail theme](../themes/mail-calendar-connectors.md): a live check never revokes) | Rust test with a fake mailbox holding marked and unmarked items |
| 4 | Its output is counts, yes or no, and the key names and types where `check` finds another shape, never an id, subject or sender | Rust test on the output over planted words |
| 5 | The seeder's token is its own grant under `ai.hyperme.test-seeder`, on his Mac, or a GitHub secret on a scheduled or hand-started job on `master`, never on a pull request (decision 3); the `seed` and `clean` subcommands refuse the services `ai.hyperme.connector` and `ai.hyperme.connector.dev`; the `check` subcommand (PR 2) reads only `ai.hyperme.connector.dev`, never `ai.hyperme.connector`, and never writes a refreshed token back into that item | one Rust test per subcommand on the service it may open; workflow guard test: no `pull_request` trigger and a check of `github.ref` |
| 6 | The app's preset never gains `gmail.modify`, `gmail.send` or full mail scope | `registry.rs` (exists); the reviewer confirms no preset change |

**PR 2, connector checks (Google now).** A real draft and a real event are created, read back
and deleted through the same MCP tools and grant the app uses, in the test account: the dev app's
grant (`ai.hyperme.connector.dev`) on his Mac, or the same grant as a secret on `master` jobs.

| AC | Criterion | Check |
| --- | --- | --- |
| 7 | The check creates a draft with `create_draft`, finds it by its exact title with the seeder's grant (amended 1 January 2027: not by the mail search, since [Google's page](https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads) says that drafts are always excluded from it; that search must still answer in its usual form), deletes it; creates an event, lists it, deletes it; lists threads with the arguments the app's presets send, and runs a sync job with a restricted tool list the way the app builds it | the check's own exit code in `live-connectors.yml`; the job's summary lists each step |
| 8 | Each real answer's shape (key names and types, no values) is compared with the committed shapes in `tests/fixtures/live-shapes/`; a difference is red, and new shapes reach the tree only by a pull request | the nightly's own result; `test_account` unit test of the comparison |
| 9 | The fake MCP server's answer for each recorded tool has the committed shape | `fake_shapes_match_live` (offline, every pull request) |
| 10 | Nightly on a runner; a red run opens or updates one tracking issue, a green run closes it | one red and one green run linked in `docs/results/<date>-live-connectors.md` |
| 11 | GitHub and Linear are entries of the same check list, switched off until their test accounts exist | test that an entry without a configured account is reported "not set up", never passed |

**PR 3, provider checks on change and before a release (no periodic paid calls).**

| AC | Criterion | Check |
| --- | --- | --- |
| 12 | `scripts/provider-check.sh --plan` prints, without any network call, the providers, the calls and the estimated cost in US cents, from the configured prices | script test with a stand-in price table |
| 13 | `--run` refuses without `--yes-cost <cents>` at or above the most the run can cost (every cleanup answer at the check's output cap, which each call sends; amended after #903: the estimate alone bounded nothing), makes the planned calls on a generated short clip and the repository's invented text sets, and writes its line into the candidate record (or `docs/results/<date>-provider-check.md` outside a candidate) with the commit, each provider's pass or fail and the timings | script test with stand-in providers |
| 14 | It reads keys only from the place the owner chose (section 6, default: his Mac's keychain, in his terminal or the coordinator's slot); no provider key in GitHub | script test that it refuses keys from a CI job's environment |
| 15 | The check covers the stream ending (`[DONE]` or a `finish_reason`) for each chat-completions preset (#641's open point) | stand-in stream tests; the real run records it per provider |
| 16 | `scripts/provider-files.txt` classifies every file under `crates/hyperme-providers/src/` as provider or connector | script test that fails on an unlisted file |

**Needs a person:** the owner's yes and cost for each paid run (decision 4); signing the
seeder's grant in once, and the dev app's grant again if it expires (section 6).
**Cost:** PR 1 and 2: 0 USD, about 5 runner minutes a night. PR 3: an estimate of under 5 US
cents a run, unmeasured (Run A of #641 was 24 calls, under 1 US cent), only on change and before
release. **Depends on:** the separate Google Cloud project of decision 2; the test account in the
dev app (exists); T-1 before any run on his Mac.

### T-4: The hands-on runner, M

The scripted pass of a version's steps file. Missing piece no issue covers: the thread opens it.

**It is not the rig.** Spec 671 keeps its rig on hosted runners (D-7, AC-27); the hands-on
runner is the coordinator's answer to the owner's decision 5 (his Mac may be used while he is
away), with the dev app, not a rig build. It does not use or change the rig's gesture helper or
`test-rig-guards.sh`, and AC-27's guard stays as it is.

**Area:** a new agent file `.claude/agents/hands-on.md`; `scripts/hands-on.sh` (plan, start and
report) and its test; the steps-file tag format, which this thread owns, in `specs/README.md`
(one paragraph).

**What it does.** It reads the version's steps file (for 0.3.1,
`docs/results/0-3-1-hands-on-steps.md`, being written by its own thread). Each step carries one
tag: `[run: <check>]` (a test, e2e or live check that already proves it; the ledger reads its
result), `[mac: <step>]` (run by the agent on the dev app on his Mac), `[m: <script>]` (a
script run unattended on his Mac, spec 671's M), or `[person: <code>]` with a code P1 to P7 from
spec 671 section 6, the closed list the ledger already uses. Only `[person]` steps may stand
without a green result.
`hands-on.sh plan` prints which steps run where and, for steps that dictate, the count of
dictations and their estimated cost; `hands-on.sh start` starts the dev app and records the pid
it started; the agent runs the `[mac]` steps on the dev app with the test account and the seeded
fixtures, takes a screenshot of the dev app's own windows for each, and writes a verdict per
step; `hands-on.sh report` builds the pass and fail table.

**The owner's copy and paid calls.** A `[mac]` step that uses the dictation key, the command key
or the quick-sheet shortcut needs the dev app started with `HYPERME_DEV_KEYS=1`, and two copies
would hear the same key (research, decision 5). So `start` refuses to pass that switch while a
process of the installed bundle (`org.hyperme.HyperMe`) runs, and those steps are marked "not
run: your HyperMe was open". A step that dictates calls the dev app's speech and cleanup
providers, which are paid: those steps run only on the owner's yes with the count and the cost
(decision 4), recorded in the plan's output.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | `plan` refuses a steps file with a step that has no tag, or a `[person]` code outside P1 to P7 (M is a `[m]` step, never a reason) | `test-hands-on.sh` over a made-up steps file |
| 2 | `report` writes a table per step: verdict, where it ran, the commit, the evidence path; a step with no screenshot or no verdict is "not run", never passed | `test-hands-on.sh` with a made-up evidence folder |
| 3 | `[run]` steps take their verdict from the ledger (T-2) for the same commit, not from the agent | `test-hands-on.sh` with a stubbed ledger |
| 4 | `start` refuses `HYPERME_DEV_KEYS=1` while a process with the installed bundle's identifier runs, refuses any bundle whose identifier is not `org.hyperme.HyperMe.dev`, and stops only the pid it recorded | `test-hands-on.sh` with stubbed process listings and a stand-in bundle |
| 5 | `plan` prints the dictation count and estimated cost; `start` with dictating steps refuses without `--yes-cost <cents>` at or above it | `test-hands-on.sh` case |
| 6 | The agent file grants desktop automation only to "HyperMe Dev" and the fixture apps a step names (for example TextEdit), never to HyperMe; no system dialog is clicked; when an automation call is cancelled (the owner touched the Mac) it stops the copy through `hands-on.sh stop` and marks the rest "interrupted" | the agent file's text, read by the critic; AC-4's refusals hold the parts a script can |
| 7 | Screenshots stay outside the repository (the coordinator's scratch folder on his Mac, or the job's artifacts), kept 30 days; the table with numbers and step names only goes to `docs/results/<date>-hands-on-<version>.md` and its line to the candidate record | `test-hands-on.sh`: `report` refuses an evidence path inside the repository |
| 8 | The first real run is 0.3.1's steps, on the dev app with the test account | the results file of that run |

**Needs a person:** the `[person]` steps, listed with their codes (R-1); his yes and cost for
dictating steps. **Cost:** a few US cents of speech and cleanup per pass with dictating steps
(estimate, shown by `plan` before each run); his Mac's time while he is away. **Depends on:**
T-1, the dev app's first-run fix and the steps file (outside threads), T-3 PR 1 for mail and
calendar steps, T-2 for `[run]` verdicts from CI.

### T-5: The look on the runner (spec 671 slice 4), M

As written in [the slice](../../specs/671-test-rig/tasks.md): AC-22 to AC-24 of spec 671, with
their checks there (`pages-look` job, "approve images" job, `BubbleRenderTests`).

**Area:** new workflow files `pages-look.yml` and `approve-images.yml` (not `ci.yml`), the
bubble's Swift tests and references, the sheet script. **Needs a person:** P3, once, only if the
images made on his Mac fail to compare on the runner. **Cost:** 6 to 10 runner minutes per pull
request that touches pages or the bubble. **Depends on:** nothing in this plan; it starts in wave
2 for the count of writers.

### T-6: The rig build and end to end (spec 671 slices 6 and 7), M + M

As written: slice 6, AC-26, AC-27, AC-6 again; slice 7, AC-28 and AC-27 for its script. Two
pull requests, 6 before 7.

**Area:** slice 6's `app/src-tauri/src/rig.rs`, `runtime.rs` (scenario branches under
`cfg(feature = "rig")`), `release_build.rs`, `scripts/test-rig-guards.sh`; slice 7's `app/e2e/`,
`app/src-tauri/rig/`, `app/web/vite.config.ts`, `scripts/rig-e2e.sh`, a workflow file of its
own `e2e.yml`.
**Needs a person:** none. **Cost:** about 10 runner minutes cold, 5 warm, per pull request that
touches the app or pages (measured by the probe). **Depends on:** T-1 (both edit `runtime.rs`;
T-1 merges first). Two reviews for slice 6 (it touches `runtime::wire`).

### T-7: The nightly live job (spec 671 slice 8), L in two pull requests

As written: 8a, AC-29, AC-30; 8b, AC-31 to AC-33. One addition, from the research (layer 2), as
**AC-8b-1**, written into spec 671 by this thread before code: the live job ends with a soak of
30 scripted dictations over 30 minutes; memory growth over 5 MB between the 5th and the 30th, or
any crash file, is red (`live::soak`). The owner's yes to Q-1 is already recorded in spec 671
section 12 (8 December 2026), so AC-33's guard lets the schedule in once the job exists.

**Area:** `rig/fixture/`, `scripts/gate-lib.sh`, `scripts/rig-live.sh`, the gesture helper,
`rig/live-checks.txt`, the live workflow. **Needs a person:** none on the runner. **Cost:** 25 to
35 runner minutes a night, plus 30 for the soak. **Depends on:** T-6. Two reviews (it posts input
to other apps).

### T-8: The update test, M

The research's layer 4. Missing piece: the thread opens the issue.

**Area:** `crates/hyperme-core/tests/` (a new `upgrade_fixtures.rs`), fixture data folders under
`crates/hyperme-core/tests/fixtures/data-<version>/`, `scripts/update-test.sh` and its test, a
new workflow `update-test.yml`.

**Costly failure:** an update loses the owner's dictations, to-dos, settings or connector
entries, or keeps a saved job from the old version that the new code no longer builds (the PR 739
fault).

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | For each published version (0.1.0, 0.2.0, 0.3.0, then each release), a data folder with invented content is kept in the repository, made **on a hosted runner** (never on his Mac, whose published builds would open his folders and keychain): the job starts that release once so it creates its own stores, stops it, fills them with invented rows through SQL in that version's schema, and uploads the folder for a pull request | the fixture folders exist; a test lists them against the published tags; the job refuses off a hosted runner |
| 2 | On every pull request, the current storage code opens each fixture folder and keeps every row and setting, and the connector configuration in the data folder; connector tokens live in the keychain, not the folder, so a test holds that the keychain service and account names each version used are still read or migrated; saved jobs are rebuilt from code (PR 739's rule) | `upgrade_fixtures::each_version_opens` and `upgrade_fixtures::keychain_names_are_kept`, on Linux and macOS |
| 3 | Before a release and on pull requests that touch storage, config or the updater, a runner installs the previous release's bundle, fills it from its fixture, replaces the bundle with the candidate as the updater does, starts it, and finds the data, the saved jobs and the settings unchanged | `update-test.yml`, its summary per check; the script refuses off a hosted runner (spec 671 AC-27's rule) |
| 4 | After the swap, a missing permission shows #692's message, not a silent key | the same job, reading the app's own state file |
| 5 | A run that started nothing (no previous release found, no fixture) is red | `test-update-test.sh` case |

**Needs a person:** the real updater's download and signature check (it needs the release key):
covered by T-10's rehearsal and the owner's fifteen minutes. **Cost:** about 15 runner minutes
per run. **Depends on:** nothing; T-10 uses it.

### T-9: Idle: the cause of #839, and an idle check on each change and candidate, M

Issue [#839](https://github.com/AndresHG/hyperme/issues/839), and the missing piece "idle on each
release candidate".

**Area:** `scripts/measure-idle.sh`, `scripts/sample-lib.sh`, a new `scripts/idle-compare.sh`
and its test, a hand-started workflow `idle-bisect.yml`; the fix's own files, named in the issue
after the bisect and before code. If the fix touches `runtime.rs` it waits for T-6's slice 6 to
merge. `idle-compare.sh` runs dev-app builds on his Mac and is not one of AC-27's rig scripts.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | The change that raised idle CPU is named: bisect between 763f3cc and `master` **on a hosted runner** (a hand-started workflow, three rounds a side, release builds started from the job's shell), numbers to `docs/results/`. No build older than T-1 runs on his Mac: those builds write his log folder (#843) and may hear his keys. If the runner's spread hides a difference of the size #839 shows (0.01% against 0.2 to 0.3%), the bisect runs on his Mac only on builds with T-1's log and key fixes applied to each point | the results file with the run links |
| 2 | After the fix, idle CPU is under 0.05% and the footprint moves under 1 MB between two runs of the same build | `idle-compare.sh` on his Mac, three rounds a side |
| 3 | `idle-compare.sh <before> <after>` runs two dev-app builds in turns, 600 s each, and is red when CPU or footprint is worse beyond the measured spread; it refuses any bundle whose identifier is not `org.hyperme.HyperMe.dev`, and any build without T-1 | `test-idle-compare.sh` with stand-in samples and a stand-in bundle of each kind |
| 4 | On a runner, three runs of the same rig build give a spread that is written down; if the spread is under 0.1% CPU, a runner job compares each pull request that touches `app/src-tauri/src` or `crates/hyperme-platform` with `master`; if not, the runner check is cut and the candidate check (AC-5) carries it alone | the results file of the three runs; the job, or a line in this plan saying it was cut |
| 5 | Each release candidate is compared on his Mac, when he is away and before it reaches him, with a baseline that is a dev-app bundle (`bundle-macos.sh --dev`): the previous release's commit rebuilt with T-1's fixes applied, or, until a release contains T-1, `master` at T-1's merge. A published build never runs on his Mac | `version-gate.sh release` reads the result for that commit (R-5) |

**Amended on 13 December 2026, to what exists** (the verifier on PR 948 answered NOT VERIFIED
against the criteria as written above, with no fault in the code; #973):

- **AC-1 is closed without naming the change.** The bisect never named the change behind #839.
  It is closed by the measurement on issue 955 instead: 0.025% CPU and 24 MB at idle, inside the
  budgets of `CLAUDE.md` (near 0% CPU, under 100 MB). No bisect is owed.
- **AC-4 runs on a label or by hand, not on every pull request.** `idle-check.yml` compares a
  pull request with its base when the label `idle-check` is put on it, and a candidate with the
  previous release when started by hand before a release (`docs/RELEASING.md`). It does not run on
  each change to `app/src-tauri/src` or `crates/hyperme-platform`. Cost: about 50 minutes of one
  of the five shared Mac runners per comparison (two release builds, then rounds of 180 s).
- **AC-5 is met on a hosted runner** as well as on his Mac. R-5 takes the hand-started
  `idle-check.yml` run of the candidate against the previous release as `idle-compare` evidence,
  checked by `candidate-record.sh check-idle` (#958, #973).
- **The verifier's two small findings are tested.** `--seconds 0` is refused. A round whose CPU
  time `ps` cannot read is "not measured", never 0.00 s: `hm_cpu_seconds` in
  `scripts/sample-lib.sh` now prints nothing when `ps` read nothing
  (`scripts/test-idle-compare.sh`).

**Needs a person:** none; his Mac's time while he is away. **Cost:** about 40 minutes of his Mac
per comparison; about 50 minutes of a shared Mac runner per comparison started by label or by
hand (AC-4, amended). **Depends on:** T-1 (dev-app logs apart).

### T-10: The release rehearsal, M

Issue [#789](https://github.com/AndresHG/hyperme/issues/789), and the missing piece "release
rehearsal on a clean machine".

**Area:** `scripts/release-macos.sh`, `docs/RELEASING.md`, a new workflow
`release-rehearsal.yml` and its script.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | `release-macos.sh` runs `release-symbols.sh` on the release binary after the build and before signing and publishing, and stops on failure (#789) | `test-release-symbols.sh` case driving the release script's step with a binary that holds a replay symbol |
| 2 | On a draft release, a clean runner downloads its assets, checks the signature and the updater signature with the public key, installs into a temporary Applications folder and starts the bundle with `open` | `release-rehearsal.yml` summary |
| 3 | With no grants (a clean runner), the app starts, stays up 60 s, writes no crash file, and shows the permission message (#692); quitting leaves no process | the same job |
| 4 | It runs T-8's update test and T-9's runner check (if kept) on the same assets, and writes each result's line to the candidate record | the same job's summary |
| 5 | A rehearsal that found no draft release is red | its script test |

**Needs a person:** first-launch permission prompts clicked as a user would, and the real
self-update from the previous release (system dialogs and the release key): the owner's fifteen
minutes, or a VM if he says yes later (section 4). **Cost:** about 20 runner minutes per
candidate. **Depends on:** T-8.

### T-11: Runtime glue held by tests, M

Issues [#838](https://github.com/AndresHG/hyperme/issues/838),
[#836](https://github.com/AndresHG/hyperme/issues/836) items 1 and 3,
[#814](https://github.com/AndresHG/hyperme/issues/814) items 7 and 8: code held "by reading
only".

**Area:** `app/src-tauri/src/runtime.rs` and a new module for the part of `Shared` the status
loop touches.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | A test drives the status loop's handling of one status; passing `&mut None` for `card_message`, or dropping the returned line, fails it (#838) | the test; the two mutations applied by the verifier |
| 2 | The app's closures `voice_commands::still_asks`, `mail_draft::may_draft_now` and `still_saving` run in a test against a settings file (#836 item 1) | Rust tests |
| 3 | The stale-result drop in `arm_command_card` and the `end_drafts_of` call in `connectors_disconnect` are each held by a test through a seam (#836 item 3) | Rust tests; removing each line fails one |
| 4 | The hide's paint gate and the pass-through panel code are held (#814 items 7 and 8) | Rust tests; the verifier's mutation (a fresh mutex for `PAINTED`) fails one |

**Needs a person:** none. **Cost:** CI only. **Depends on:** T-6's slice 6 (both edit
`runtime.rs`). Two reviews (card keys and the dictation status path).

### T-12: Gates a machine answers: the version gate, the morning report, mutations in the diff, M

Missing pieces: R-1 to R-6, the coordinator's morning report, and `cargo-mutants --in-diff`.

`cargo-mutants` is MIT (its `Cargo.toml` and `LICENSE`), release 27.1.0 of 2 June 2026, about
1,400 stars, described by its author as maintained in spare time with releases every few months
([repository](https://github.com/sourcefrog/cargo-mutants), read 10 December 2026). It is a tool
installed in a job, not a dependency of the workspace, so `deny.toml` does not apply; MIT would
pass it anyway. `--in-diff <file>` mutates only lines a diff changed
([docs](https://mutants.rs/pr-diff.html)).

**Area:** `scripts/version-gate.sh`, `scripts/morning-report.sh` and their tests, the format of
`docs/results/candidates/` and of the "check added" column of `docs/results/sittings-ledger.md`
(its rows rewritten to exact test names), a new workflow `mutants.yml` (started by hand with a
pull request number), one paragraph in `.claude/agents/verifier.md`. The gate calls
`rig-ledger.sh` for every report and `budget-nightly.sh --check` for the nightly on his Mac; it
parses no test report itself. (Amended by #973, 13 December 2026, after the audit of PR 972: R-3
reads the hosted nights only, since the budget nightly is not installed on his Mac (#936); a step
a machine could run is `[not automated: #n]` and keeps R-1 red; the owner's exceptions are lines
of the candidate record; R-5 reads the runner's idle check; R-6 checks evidence by kind; and
`release-macos.sh --publish` runs the gate.)

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | `version-gate.sh` answers R-1 to R-6 for a commit, one line each, and exits 1 on any red | `test-version-gate.sh` with a made-up steps file, ledger, nightly list and candidate record, one red case per question, and for R-1 a red case of an `[m]` or `[mac]` step with no green result |
| 2 | The sittings ledger's "check added" column holds one or more exact test names in code spans; the existing rows are rewritten so; R-2 fails a row of the version whose test is absent from the tree or did not run green on the commit | the same test, with a row naming a test that does not exist and a row in prose |
| 3 | `morning-report.sh` prints every nightly job's last run and age, the budget nightly's `--check`, and every open tracking issue; older than 36 hours is "late", older than 60 hours is red (R-3) | `test-morning-report.sh` with stubbed `gh` answers |
| 4 | `mutants.yml` runs `cargo mutants --in-diff` for a pull request's diff on Linux and uploads the surviving mutants; it is not a merge check | one run on a past pull request linked in its own pull request |
| 5 | The verifier's file says: run `mutants.yml` on L changes and on M changes to engine, providers or storage; each surviving mutant is either killed by a new test or answered in the pull request | the critic reads the paragraph |

**Needs a person:** none. **Cost:** `mutants.yml` 20 to 90 runner minutes per run on Linux
(estimate; the first run measures it). **Depends on:** T-2 (ledger from CI), T-3, T-4, T-8,
T-9, T-10 for the inputs it reads; it can be written early against made-up inputs.

### T-13: The quality harness's untested glue, M

Issues [#808](https://github.com/AndresHG/hyperme/issues/808) and
[#817](https://github.com/AndresHG/hyperme/issues/817). (#810 was here and is cut: section 5.)

**Area:** `crates/hyperme-quality/src/{main,replay}.rs` and `tests/`.

| AC | Criterion | Check |
| --- | --- | --- |
| 1 | A sample that follows one that gave up fails with "still working"; the earlier result and its late raw transcript are never credited to it (#808, with its comments) | `replay::` test with a stand-in provider whose first session hangs 90 s on the paused clock |
| 2 | A stand-in speech provider selectable from config drives `run()` on a fixture set; the results file's Speech line, `raw-<date>.json` and `gold-draft.json` match fixtures byte for byte, and a late run keeps no transcripts and says so (#817) | the new test |

**Needs a person:** none. **Cost:** CI only. **Depends on:** nothing.

## 4. Where each thing runs, and why

| Where | What runs there | Why |
| --- | --- | --- |
| Hosted runner, every pull request | unit, engine, page, render, the look (T-5), end to end (T-6), the fake's shapes against the recorded live ones (T-3 AC-9), upgrade fixtures (T-8 AC-2) | free, clean, no owner data; the probe showed a binary started from the job's shell inherits the runner's grants ([results](../results/2026-12-09-rig-probe.md)) |
| Hosted runner, nightly on `master` | the live job and soak (T-7), connector checks with the test account (T-3) | free; secrets only for scheduled or hand-started jobs on `master` (decision 3) |
| Hosted runner, before a release and on matching changes | update test (T-8), release rehearsal (T-10), `mutants.yml` (T-12), the upgrade fixtures' making (T-8 AC-1) and the idle bisect (T-9 AC-1) | needs release assets, long runs, or builds that must never run on his Mac; free |
| The owner's Mac, when he is away | the hands-on runner on the dev app (T-4), idle comparisons of builds that contain T-1 (T-9), the budget nightly (slice 2, already approved; installed after T-1 merges) | his Mac is the only one with his hardware and the dev app's own grants; synthetic input lands wherever the focus is and stops when he uses the Mac (lesson a), so only when the coordinator has written that he is away; steps that use the dictation key only while his HyperMe is closed (T-4 AC-4) |
| The owner's Mac, in his terminal | provider checks (T-3 PR 3) on his yes and cost | his keys stay in his keychain (default in section 6) |
| A second macOS user on his Mac | nothing, by default | see below |
| A virtual Mac | nothing, by default (decision 5: decided later) | see below |

**A second macOS user.** What it gives: its own login keychain
([Apple](https://support.apple.com/guide/keychain-access/glos72713c11/mac)); some privacy
permissions are per user, so grants are asked again there (an Apple engineer on the
[developer forums](https://developer.apple.com/forums/thread/853725); Apple documents no full
list, and whether Accessibility is per user is unverified); with Fast User Switching its apps
keep running when it is switched out
([Apple](https://support.apple.com/guide/mac-help/mchlp2439/mac),
[archived guide](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPMultipleUsers/Concepts/FastUserSwitching.html));
Remote Desktop can sign in as another user on a virtual display while the first user carries on
([Apple](https://support.apple.com/guide/remote-desktop/apd4f46319e/mac)). What it lacks: a
switched-out session gets no keyboard or mouse input (the archived guide); whether posted input,
screen capture or the microphone work in a background session is unverified, and the evidence
found points to no. So it does not let tests run while he works, unless that session is in front
on a virtual display, which is unverified for posted input and the microphone. Spec 671 D-7
rejects it for the rig. **Default: not used.** It becomes worth a probe if the runs on his Mac
while he is away are too rare to finish a candidate's `[mac]` steps.

**A virtual Mac.** What it gives that nothing else does: a real first launch with fresh
permission prompts and keychain, and the real self-update with the release key, without his
grants ([research](../research/2026-12-10-how-we-test.md), layer 5; Tart is FSL-1.1, free for
this use). Cost: about 50 GB of disk and 8 GB of memory while it runs (estimate). **Default: not
used**; the owner's fifteen minutes per version cover first launch and the update. It becomes
needed if a first-run or update fault reaches him after this version, or if a release changes the
signer or the updater.

## 5. What is cut, and why

| Cut | Why | Where it goes |
| --- | --- | --- |
| [#784](https://github.com/AndresHG/hyperme/issues/784), page and Swift quarantine run apart (L) | It makes red runs rarer; it does not make a fault visible, and nothing reads falsely as passed without it (the ledger already treats quarantined cases as not passed). Too large for the dozen threads | after the feedback list |
| [#810](https://github.com/AndresHG/hyperme/issues/810), the unreliable speech quota test (root fix in `speechmatics.rs`, two reviews) | a flaky test, not a gap in the system; it has not failed in the last 40 failed CI runs (the issue); its fix changes provider code, which under R-4 would need a paid speech check before the candidate | after the feedback list, with the next provider change |
| Rig slice 2b, key-down per kind of input (S, two reviews) | The nightly already reports key-down and its share over 150 ms; 2b refines the reason, not the detection. Whether that share is a red rule is set by slice 2 step 3 | after the feedback list, by the one writer of the audio code |
| [#812](https://github.com/AndresHG/hyperme/issues/812), calendar and tracker items from a sync that is off | product behaviour, and its words are the owner's choice | the next product patch |
| [#814](https://github.com/AndresHG/hyperme/issues/814) items 1 to 6 | product bugs (item 1 can lose what the user typed); only the untested glue, items 7 and 8, is here (T-11) | the next product patch, item 1 first |
| [#827](https://github.com/AndresHG/hyperme/issues/827), [#834](https://github.com/AndresHG/hyperme/issues/834) | product bugs | the next product patch |
| [#833](https://github.com/AndresHG/hyperme/issues/833), closing a mirrored task skips the gate | a product safety bug (an outside write without the re-check), not a test gap | the next product patch, first |
| [#828](https://github.com/AndresHG/hyperme/issues/828) | microphone policy decisions that need hardware measurements | the audio writer's next pass |
| [#836](https://github.com/AndresHG/hyperme/issues/836) item 2 | product wording and a Retry | the next product patch |
| [#842](https://github.com/AndresHG/hyperme/issues/842) | a decision card, already built as its default; no thread | section 6, veto |
| [#815](https://github.com/AndresHG/hyperme/issues/815) | a measurement, no code | the coordinator runs it (T-2 notes it) |
| GitHub and Linear test accounts in the connector checks | the accounts do not exist yet; T-3 AC-11 leaves their entries ready | when the owner creates them (section 6) |
| A real headset in any automated run | no runner has one; emulating Bluetooth is "not worth it" in the research | the owner's fifteen minutes (P1, P6) |
| XCUITest for the whole app, an AI judge of screenshots as a gate, self-hosted Mac runners, paid VM services | "not worth it for one person" ([research](../research/2026-12-10-how-we-test.md)) | not planned |
| Periodic paid provider calls | the owner's decision 4 | never, until he says otherwise |

## 6. For the owner

Each with a default that holds if he does not answer.

1. **Running tests on your Mac while you are away.** The coordinator runs the test copy ("HyperMe
   Dev") with the test Google account, never your HyperMe or your accounts, only after you say
   you are away, and stops when you touch the Mac. Steps that use the dictation key run only if
   your HyperMe is closed, so the two never both hear it. **Default: yes, only when you say "I'm
   away"; if your HyperMe is open, the key steps are skipped and listed.**
2. **Paid calls: your keys stay on your Mac.** Real speech and model checks, and test steps that
   dictate, use your providers and cost a few US cents a run. They run from your Mac, on your yes
   with the count and the cost shown first, never from GitHub. **Default: yes; each run asked, as
   you decided.** Alternative: a standing yes for runs under 10 US cents, reported after.
3. **The test Google sign-in.** If the separate Google project still expires the test sign-in
   every 7 days, the nightly mail check goes red weekly until someone signs the test account in
   again in HyperMe Dev (about one minute, with the test account's password). **Default: you do
   that minute when the morning report says so, until the project keeps the sign-in.** The
   helper that puts test mail into the test account needs permission there to add, label and
   bin mail, which your own HyperMe never asks of your account; it bins test mail rather than
   deleting it for good. **Default: yes, for the test account only.**
4. **Two small changes to the app, invisible to you.** Your HyperMe quits at once if a test
   script starts it by mistake (#820); HyperMe Dev's Enter and Esc for cards work only when the
   coordinator started it for a test run (#845). **Default: both yes (default and veto).**
5. **A second user account on your Mac, or a virtual Mac.** Neither is needed now; the virtual
   Mac would become useful if a first-launch or update problem reaches you. **Default: no, and
   asked again only then.**
6. **GitHub test repository and Linear test workspace.** **Default: you create them after this
   version, when the coordinator gives the steps; until then those checks say "not set up".**

## 7. How we know it works: the audit

Before the feedback list starts, an independent pass: a fresh session the coordinator starts,
which wrote none of T-1 to T-13, with the general-agent brief to read `.claude/agents/verifier.md`
and this section.

**What it does.** On a scratch branch that is never merged (a draft pull request labelled
`audit`), it seeds twenty-one known faults, one at a time, each in its own commit, and records which
check turned red, at which layer, and how long it took. The faults, at least one per layer:

| # | Seeded fault | Layer that must catch it |
| --- | --- | --- |
| 1 | Today hides open to-dos from earlier days (#737's shape) | unit |
| 2 | A sync job is built with a stale tool list (PR 739's shape) | the unit tests PR 739 added, with the fake applying the job's tool list |
| 3 | A saved job outlives the code that builds it | T-8 AC-2 |
| 4 | A migration drops a column of the to-do table | T-8 AC-2 |
| 5 | A page button stops calling its command | T-6 slice 7 |
| 6 | The pill takes focus when shown | T-7 AC-30 |
| 7 | Paste goes to the clipboard only | T-7 AC-30 |
| 8 | A card's corner radius changes by 2 points | T-5 AC-22 |
| 9 | A timer wakes the idle app every 100 ms | T-9 AC-5 on his Mac while he is away (M: the runner check may be cut and the soak watches memory, not CPU) |
| 10 | Key-down to recording is 200 ms later in the replay | replay suite, budget report |
| 11 | A test copy writes into `~/Library/Logs/HyperMe` | T-1 AC-1 |
| 12 | The release binary holds a replay symbol | T-10 AC-1 |
| 13 | A test that runs nothing reports green (an empty report) | the ledger, R-6 |
| 14 | A steps-file step with no tag | T-4 AC-1, R-1 |
| 15 | An owner-found row names a test that does not exist | R-2 |
| 16 | A nightly stops opening its tracking issue | R-3, morning report |
| 17 | A provider's request field renamed in code with no provider check recorded | R-4 |
| 18 | An update loses one setting | T-8 AC-3 |
| 19 | An untested branch added in engine code | `mutants.yml` (a surviving mutant) |
| 20 | The hosted-runner guard removed from `scripts/rig-e2e.sh` | `scripts/test-rig-guards.sh` (spec 671 AC-27) |
| 21 | The fake Gmail server answers with a key the live server no longer sends | T-3 AC-9 (`fake_shapes_match_live`, offline) |

Faults that need the nightly or release jobs are run with those workflows started by hand on the
audit branch, without secrets; fault 21's drift is caught offline by the recorded shapes, so no
secret is needed. Fault 9 is run on his Mac, while he is away, on dev-app builds only.

**Criteria.**

- **AC-A1** Faults 2, 3, 4, 7, 11, 13, 16 and 20 (the owner's data, outside writes, isolation and
  false greens) are each caught: 8 of 8.
- **AC-A2** All but at most two of the faults kept are caught (19 of 21; 18 of 20 if the mutation run and fault 19 are cut), each by the layer the table names or a lower one.
- **AC-A3** No seeded fault leaves any check green that should have read it (a false pass), and no
  check goes red on the clean commit before the seeding.
- **AC-A4** Every miss gets an issue and a check in this version, and the audit runs that fault
  again until it is caught.
- **AC-A5** The audit's table, numbers and fault names only, is in
  `docs/results/<date>-test-system-audit.md`, and the coordinator shows it to the owner before
  the feedback list starts.

## 8. The order of work

At most four threads write at once, and no two in one area. A wave starts as threads of the one
before it end; a thread that waits on another starts when that one merges.

| Wave | Threads | Why this wave |
| --- | --- | --- |
| 1 | T-1 isolation; T-2 CI reports to the ledger; T-3 PR 1 test-account fixtures; T-4 the hands-on runner | what unblocks testing 0.3.1 itself: the dev app kept apart, CI's results readable by the verifier, test mail and events, and the runner for 0.3.1's steps |
| 2 | T-6 slices 6 then 7 (after T-1); T-5 the look; T-9 idle and #839 (its fix waits for slice 6 if it touches `runtime.rs`); T-3 PRs 2 and 3 (same thread) | driving the real app, the look, the idle regression, the live checks |
| 3 | T-7 the live job (after T-6); T-8 the update test; T-11 runtime glue (after T-6 slice 6); T-13 the quality harness | the nightly and soak, updates, untested glue |
| 4 | T-10 the release rehearsal (after T-8); T-12 the gates (after the rest feed it) | the release candidate path and R-1 to R-6 |
| then | the audit (section 7); then the version's own release candidate through `version-gate.sh` | proof before the feedback list |

Outside threads this plan waits on: the dev app's first-run fix and the 0.3.1 steps file (both
under way), slice 2's steps 3 and 5 (the coordinator; step 5, the nightly on his Mac, after T-1
merges), and the separate Google Cloud project of decision 2.

T-4 is in wave 1 so it is written beside the pieces it uses; it merges after T-1, T-2 and T-3
PR 1, so wave 1 has three writers on code and one on its own new files. T-9's fix and T-11 both
may touch `runtime.rs`: T-9's fix goes first if both are ready, and T-11 rebases on it.

## Findings and answers

The architect pass (CHANGE FIRST, 13 findings) and the critic pass (FIX FIRST, 12 findings and
5 follow-ups) read the draft at 43e9b5e, each in a fresh context. Every finding was taken; the
answers are in the sections above. A = architect, C = critic.

| Finding | Answer |
| --- | --- |
| A1, C1: the seeder cannot use the dev app's grant (`gmail.compose` only; the preset forbids `gmail.modify`) | T-3 PR 1: the seeder has its own grant on the separate project, scopes `gmail.modify` and `calendar.events`, keychain service `ai.hyperme.test-seeder`, never the app's preset; AC-6 holds the preset; the MCP reading recorded; trash, not permanent delete; the owner's permission asked in section 6, item 3 |
| A2: `google_live_check.rs` reads the installed app's keychain service | T-3 does not use or change it; the new example refuses `ai.hyperme.connector` and `.dev` (AC-5); connector checks use the dev app's grant |
| C2: the deny list fails open when unset | T-3 AC-2 refuses an unset or empty deny list, with tests |
| A3: T-1 AC-3's person step drove the owner's installed app | dropped: AC-3 holds that the dev app installs no card-key tap without the switch; no step runs beside his copy |
| C3: a `[mac]` dictation would also record in his copy; AC-4 was a person in disguise | T-4: `start` refuses the keys switch while the installed bundle runs and refuses any other bundle (AC-4); automation granted only to HyperMe Dev and named fixture apps (AC-6); dictating steps are paid, so count, cost and his yes (AC-5) |
| A4, C4: the bisect and the fixtures would run old builds on his Mac | T-9 AC-1 bisects on a hosted runner (his Mac only with T-1's fixes on each point); T-8 AC-1 makes fixtures on a runner; connector tokens are keychain, so T-8 AC-2 holds the keychain names instead |
| A5: T-4 against spec 671 D-7 and AC-27 | T-4 says it is not the rig, uses no gesture helper, and leaves AC-27 as is; `idle-compare.sh` is outside AC-27 |
| A6, C5: R-2 has no input in today's ledger | T-12 AC-2 rewrites the "check added" column to exact test names |
| A7: R-1 and R-5 results have no keyed record | the candidate record (section 1) and the order draft, jobs, gate |
| A8: R-6 must not be a second parser | the gate calls `rig-ledger.sh` and `budget-nightly.sh --check` (T-12 area) |
| A9, C10: several writers of `ci.yml`; `runtime.rs` in wave 2; T-1's scripts; the step-tag format | T-2 is the only writer of `ci.yml`, every other job a file of its own; T-9's fix waits for slice 6 if it touches `runtime.rs`; T-1's area lists the launching scripts; T-4 owns the steps-file format, T-2 AC-6 is the scripts' `--steps` only |
| A10: drifting live shapes would only re-record | T-3 AC-8: the nightly is red on a shape difference; shapes change only by pull request |
| A11: #810's fix trips R-4 | #810 cut (section 5), with that reason |
| A12, C follow-up: size | #810 cut; the count and the first cuts named under section 3's opening |
| A13: `rig/live/` would grow its own OAuth and keychain code | T-3 is an example of `hyperme-providers` on its `oauth`, `SecretStore` and `fake_oauth` |
| C6: R-4's path takes in connector code | `scripts/provider-files.txt` classifies every file (R-4, T-3 AC-16) |
| C7: R-3 had two rules | one rule: late after 36 hours, red after 60 (R-3, T-12 AC-3) |
| C8: audit fault 2 could not be seen by shapes | fault 2 is now the stale tool list, caught by PR 739's tests; fault 21 is the fake's drift, caught by the shapes |
| C9: "section 5 of T-4" did not exist; two reason lists | R-1 and T-4 use spec 671 section 6's codes P1 to P7 and M |
| C11: Q-1 is already in spec 671 section 12 | T-7 says so; no step to record it |
| C12: fault 20 was a run condition | fault 20 is the guard removed from `rig-e2e.sh`, caught by `test-rig-guards.sh` |
| C follow-ups: fault 9's layer; T-3 crate coverage; T-3 cost unmeasured | fault 9 runs on his Mac (M); T-3 is an example of an existing crate; the cost is marked an unmeasured estimate |

Questions the architect named for the owner are in section 6, item 3.

**The clean-context review** (FIX FIRST, 4 findings and 5 follow-ups, on cc1e0d6), R = review:

| Finding | Answer |
| --- | --- |
| R1: the idle baseline "the previous release" is a published build, older than T-1, on his Mac | T-9 AC-5: the baseline is a dev-app bundle of the previous release's commit with T-1's fixes, or `master` at T-1's merge; AC-3 refuses any other bundle and any build without T-1 |
| R2: T-3 AC-5 refused `.dev` while PR 2's check uses it | AC-5 split by subcommand: `seed` and `clean` refuse both app services; `check` reads only `.dev` and never writes a token back; one test each |
| R3: an M step passed R-1 as a "reason" | R-1 accepts only P1 to P7; M steps are `[m]` steps and need a green result, like `[mac]`; T-4 AC-1 and T-12 AC-1 hold it |
| R4: two wrong references | T-3 AC-11 in section 5; `app/src-tauri/src/dev_bundle_tests.rs` in T-1 |
| R follow-ups: the pull-request count; AC-A2 if the mutation run is cut; the budget nightly before T-1; T-9's fix and T-11 on `runtime.rs`; T-4 in wave 1 | about nineteen; AC-A2 restated; the nightly installed after T-1; T-9's fix first, T-11 rebases; one line in section 8 |
