# specs/: what an L-sized change must do, agreed before it is built

A spec lives next to the code so that the pull request shows it, a coding agent reads it without
any tool, and tests can cite its acceptance criteria. Local agent state (`.omc/`) is deleted with
its worktree, so a spec is never left there.

## When a spec lives here

Only for L-sized changes (see `CONTRIBUTING.md`): a new part, a new provider or connector, a
change to what leaves the machine, or work that needs more than one pull request. M-sized changes
keep their acceptance criteria in the issue; S-sized changes need a repro and the expected
behaviour.

## Layout

```
specs/<issue>-<slug>/
  spec.md     status, problem, requirements, acceptance criteria (AC-n), prior art and
              reuse, non-goals, pre-mortem, decisions
  design.md   optional: architecture fit, failure modes, budgets, test plan
  tasks.md    optional: pull-request-sized slices, each mapped to its AC ids
```

`research-focus/` predates this layout and is kept as the record of the first interview.

## spec.md

- **Status:** `draft`, then `approved` (before any production code), then
  `implemented (PR #n)`.
- **Requirements** in EARS form: "When <trigger>, HyperMe shall <response>." or "While <state>,
  HyperMe shall ...". One behaviour per line.
- **Acceptance criteria** `AC-1`, `AC-2`, ...: each one observable, with numbers where a budget
  applies ("key release to cleaned text under 800 ms at the median").
- **Tags.** Every criterion ends with the checks that prove it, as tags a machine can look up
  (below). A spec added from now on fails CI when a criterion has none.
- **Prior art and reuse:** what already exists in this repository that does the job or comes
  close, which libraries were looked at, and what was chosen and why. A middle or full choice
  (`docs/HOW_WE_DECIDE.md`) names its candidates and baseline here, or links the research note.
- **Non-goals:** what this change will not do.
- **Pre-mortem:** "It is three months later and this failed. Why?" Each answer becomes a
  requirement, a test or a non-goal.
- **Decisions:** what was chosen, what was rejected and why, and who decided.

## Tags on acceptance criteria

Spec 671 (the test rig) added them. Each `AC-n` ends with one or more tags; all must pass:

| Tag | Passed when |
| --- | --- |
| `[check: a::b, c::*]` | each named test passed, on every runner where it ran. A name matches a test's full name or its end from a `::`, and must match exactly one test; `c::*` is every test under `c`, at least one; a shell test script's path is every case it prints |
| `[check: a::b, pins #645]` | the same, and the line reads "pins #645": the test holds a known fault until the fix |
| `[job: <step>]` | a CI step of exactly that name succeeded for the commit |
| `[record: docs/results/<date>-x.md]` | a results file matching the path exists; for evidence taken once |
| `[needs a person: P<n>, ...]` | never by a machine; the code is on the closed list of spec 671, section 6 |
| `[needs his Mac: M, ...]` | never by a machine: an unattended run on the maintainer's Mac |

A tag is a name, never a phrase. `sh scripts/rig-ledger.sh specs/<n>-<slug>` prints the ledger:
one line per criterion, passed, failed, not run, pins, needs a person or needs his Mac, from the
test reports in `target/rig-reports/<runner>/` of the current commit. A skipped, ignored,
quarantined or retried test, and any report from another commit or from a checkout with changes
not committed, is never "passed". The report kinds and the folder layout are in the script's
header. `sh scripts/rig-ledger.sh --check-tags` is the CI step `spec tags`; the specs that
existed before it are listed in `tags-not-checked.txt`, which never grows.

## live-check.md: hands-on steps from tests

A spec whose criteria need a person keeps one block per hands-on step in `live-check.md`, with no
step text of its own:

```
### AC-18
reason: P3
machine: pages::the draft opens beside Hyper
differs: on your own mail account, with a real thread
minutes: 2
```

`machine` names the test that is the step's machine half. That test names each action with
`step(testInfo, title, body)` and checks what should be seen with `see(page, testInfo, text)`
(`app/ui-tests/see.mjs`); each records itself only after it ran and passed. `sh
scripts/rig-ledger.sh --steps specs/<n>-<slug> --build <commit>` prints the maintainer's list
from those actions and texts only, for tests that passed on that commit; `differs` is printed
once, marked as the one line a person wrote, and `minutes` defaults to one. Every other block is
listed as "not ready", with the reason: its test failed, did not run on that commit, shares its
name with another, records no action or no text, or has a step that recorded an error; a
heading that is not one criterion's id is listed too. Use `step`, not a bare `test.step`, whose
skips Playwright's report does not show, and do not catch an error inside a step: the report
cannot tell a caught failure from a success. A page test that only compares images proves
nothing in CI's Linux run, which passes `--ignore-snapshots` (#764), and a report written while
updating images (`npm run update`) is not read.

## Steps files of a hands-on pass

A version's hands-on steps (for 0.3.1, `docs/results/0-3-1-hands-on-steps.md`) are tables whose
header starts with `| # |`; every row is a step, its first cell its id (`M-1`), and it holds
exactly one tag: `[run: <test name>]` (a test, e2e or live check proves it; the ledger's verdict
for the same commit; `[run: job <step>]` for a CI job step), `[mac: <id>]` (run on the dev app
by the session that drives the desktop tools), `[m: <script>]` (a script run unattended on the
maintainer's Mac, spec 671's M) or `[person: P<n>]` (spec 671 section 6's closed list; M is never
a reason). Under `## Runner blocks`, each `[mac]` step has a block, `### <id>` and `key: value`
lines: the exact words to `expect:`, what to `do:`, `needs:`, `paid:`, `private:` and `check:`
lines that count rows in the dev app's own stores, read-only. `sh scripts/hands-on.sh plan
<file>` refuses a file that breaks any of this; the script's header and
`.claude/agents/hands-on.md` give the rest. Only `[person]` steps may stand without a green
result.

## Rules

- Before a spec is marked `approved`, its design gets an architect pass and a critic pass, each
  in a clean context (`CLAUDE.md`, "The build path"). Their findings are answered in the spec's
  Decisions.
- Tests cite the `AC-n` they prove, so a spec's coverage is a grep.
- Do not edit an implemented spec to follow later changes. Write a new spec.
- Never reference `.omc/` or any other untracked path from a committed file.
- No personal data, transcripts or employer details in a spec. Quote a user only with their
  agreement, and say so.
