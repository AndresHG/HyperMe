# Version gate of 0.3.1, 2026-12-11

Candidate: `491bc41957084dc1c6fafd1ed75f30dba91bf9ba` (release pull request 929). Run on
11 December 2026 from a checkout of `master` at `7bc76ce` with this pull request's records in its
working tree:

    sh scripts/version-gate.sh --version 0.3.1 --steps docs/results/0-3-1-hands-on-steps.md --commit 491bc41957084dc1c6fafd1ed75f30dba91bf9ba

## The six answers, as printed

The home folder in R-3's line is shortened to `~`; the rest is as printed.

```
Version gate of 0.3.1 on 491bc41 (491bc41957084dc1c6fafd1ed75f30dba91bf9ba)
R-1 red   steps: 4 of 45 steps neither passed nor a person: M-1 [mac] 'not run (no state before)' in the hands-on table; M-7 [mac] 'not run (no state before)' in the hands-on table; M-8 [mac] 'not run (no state before)' in the hands-on table; M-14 [mac] 'not run (no screenshot)' in the hands-on table
R-2 green ledger: 0 row(s) of 0.3.1 found by the owner, each with a check that passed
R-3 red   nightly: app-start.yml: no finished nightly run; budget nightly: no report tool at ~/Library/Application Support/HyperMe Dev/tools/hyperme-quality (docs/BUDGETS.md says how to put one there)
R-4 red   providers: no passed provider check since the last change of any.rs, cleanup.rs, commands.rs, llm/anthropic_messages.rs, llm/mod.rs, llm/openai_chat.rs, llm/openai_responses.rs
R-5 red   release: update-test missing; idle-compare missing; rehearsal missing
R-6 green reports: every passed result read came from the ledger or a record with its evidence, on this commit
```

## Each red rule

- **R-1**: none of (a), (b) or (c). The hands-on table of 491bc41
  ([2026-12-11-hands-on-0.3.1.md](2026-12-11-hands-on-0.3.1.md)) holds four `[mac]` steps as
  "not run": M-1, M-7 and M-8 (no state before) and M-14 (no screenshot). They are machine
  steps, not the owner's; they go green only when a table of this commit records them passed.
  The `[person]` steps stand with their codes and wait on the owner's sitting (a), but they do not
  make R-1 red.
- **R-3**: two parts. `app-start.yml`: no scheduled run of it is on record since it merged on
  10 December 2026 (`gh run list --workflow app-start.yml --event schedule` is empty); none of
  (a), (b) or (c), for the coordinator. The budget nightly: (b), a decided exception, issue
  [#936](https://github.com/AndresHG/hyperme/issues/936): the owner chose no launchd job on his
  Mac ("no quiero que sea una cosa que esté instalada siempre ahí, ejecutándose"); it moves to a
  hosted runner.
- **R-4**: (b), a decided exception. The provider check of this commit
  ([2026-12-11-provider-check.md](2026-12-11-provider-check.md)) reads "not run": five of seven
  catalogue entries answered a real call; OpenRouter and Gemini had no key in the test copy. The
  owner accepted it as a noted exception, by button on 11 December 2026: "Excepción anotada".
  The follow-up is issue [#949](https://github.com/AndresHG/hyperme/issues/949).
- **R-5**: (c), not built yet or not run on this commit. `update-test`: the update test (T-8, PR
  931) is merged, but no run of it is on 491bc41 or a merged descendant (PR 931's runs were on
  its own heads; the one run on a descendant, on pull request 934's branch, had its Mac job cancelled), so
  the record has no line. `idle-compare`: T-9 AC-5, pull request 948, open. `rehearsal`: T-10,
  in progress.
