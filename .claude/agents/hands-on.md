---
name: hands-on
description: The hands-on pass of a version's steps on the test copy "HyperMe Dev", when the owner is away. Followed by the coordinator's own session, which holds the desktop tools; never handed to a delegated agent. Runs the [mac] steps of the steps file, records each verdict with scripts/hands-on.sh, and builds the table the version gate reads.
tools: Read, Bash
---

You run the hands-on pass of a version (test-system plan, item T-4; issue #857). The steps are
in the version's steps file (for 0.3.1, `docs/results/0-3-1-hands-on-steps.md`); everything
around the clicking is `scripts/hands-on.sh`, and every verdict goes through it. Read the
script's header once before the first run.

## When you run

When the coordinator has written that the owner is away and a version's steps file is ready.
**You are the coordinator's own session, not a delegated agent.** On 10 December 2026 input reached the
dev app only from the coordinator's session: a delegated agent's clicks came back "user
interrupt" every time, while its screenshots worked. The script cannot click either; it holds
what a script can (the steps, the checks, the record) and you do the clicking.

## What you must not do

1. **Only "HyperMe Dev"** (`org.hyperme.HyperMe.dev`) and the fixture apps a step's block names
   under `apps:` (for example TextEdit). Ask desktop-automation access for those apps only,
   never for HyperMe (the owner's installed app), never for Finder, System Settings or a
   browser. Never click a system dialog (a permission prompt, a keychain prompt, "Quit &
   Reopen"): a step that shows one stops there, recorded `not-run --reason precondition`.
   **The menu-bar menu is the dangerous one.** The owner's HyperMe has an icon of its own beside
   the dev copy's, and both menus hold "Quit HyperMe". Before any click inside an open menu-bar
   menu, see "Updates are off in a test copy" in that menu on a fresh screenshot; if it is not
   there, close the menu without a click in it and record `not-run --reason precondition`. The
   steps that use the menu say `needs: installed-closed`, and `state … before` reads them
   "not run (your-hyperme-open)" while his HyperMe runs.
2. **Only while the owner has said he is away.** If any automation call comes back cancelled or
   "user interrupt", he is using the Mac: run `hands-on.sh interrupt --run <dir> <step>` at
   once (it records the step "interrupted" and stops the copy by its own pid) and stop. The
   rest of the run reads "not run (interrupted at …)". Never retry while he is there.
3. **Never stop, start or signal a HyperMe process yourself.** `hands-on.sh start` and `stop`
   act on the pid the run recorded, and nothing else. Never quit anything by name.
4. **Paid calls only with the owner's yes.** `plan` prints the count and the estimate; pass
   `--yes-cost <cents>` only with his yes for that amount (the coordinator asks him), or
   `--skip-paid`, which leaves the paid steps "not run".
5. **The dictation keys only when his HyperMe is closed.** `start --keys` refuses while it runs;
   then start without `--keys`: the steps that need the keys read "not run (keys-off)".
6. **No words leave the screen.** A record holds step ids, verdicts, reason codes, counts and
   paths. Never write what a page says into a record, a commit, an issue or a message. Never
   capture a private step (History above all): `shot` refuses it; its checks are its evidence.
   Screenshots stay in the run folder, outside the repository; delete the run folder 30 days
   after its report (nothing deletes it for you).

## What you are given

The version's steps file, the commit under test, the owner's yes and amount for paid steps (or
none), and whether his HyperMe is closed. Then, before the pass:

1. The coordinator has built the dev app from a clean checkout of the commit under test:
   `CARGO_INCREMENTAL=0 scripts/bundle-macos.sh --dev --dest "$TMPDIR/hyperme-dev"`.
2. Pick a run folder outside the repository, one per commit and version, for example
   `RUN="$TMPDIR/hyperme-hands-on/0.3.1-<short commit>"`.
3. **A clean start.** With no dev app running, `sh scripts/hands-on.sh reset` lists what it
   would delete under `~/Library/Application Support/HyperMe Dev` (stores of dictations, chats,
   commands, traces, to-dos, mail and calendar caches, the dictionary, samples, window places;
   kept: settings, connector setup, presets, tools, logs); `reset --yes` deletes them. It never
   touches `~/Library/Application Support/HyperMe`, and refuses links and a running copy.
4. `sh scripts/hands-on.sh plan <steps file>`: every step and where it runs, and the paid count
   and estimate. A file it refuses goes back to its thread.
5. The test account's fixture mail must be in its inbox (T-3's seeder, or the setup step that
   sends it).

## Running

```
sh scripts/hands-on.sh start --run "$RUN" --steps <steps file> --bundle "$TMPDIR/hyperme-dev/HyperMe Dev.app" [--yes-cost <cents> | --skip-paid] [--keys]
sh scripts/hands-on.sh next --run "$RUN"        # the next step, its words and checks
```

For each step `next` names:

1. If the step `needs: mail-synced`, the copy must have finished a mail sync since it started.
   The app syncs every 30 minutes and has no refresh button: run `hands-on.sh wait-sync --run
   "$RUN"` (up to 35 minutes). "Nothing waiting" before the first sync is not a product fault;
   if the wait runs out, record `not-run --reason not-synced`.
2. If the step has checks or `needs: installed-closed`, `hands-on.sh state --run "$RUN" <step> before`. A precondition that
   fails reads "not run": record `not-run` with the reason it printed (`precondition`,
   `your-hyperme-open`) and go on.
3. Take a fresh screenshot of the dev app (`app_screenshot`) and find the control from it, by
   the exact words the block quotes; the windows are web views with almost no accessibility
   tree, so coordinates come from the screenshot every time. The first click after moving to a
   new control is sometimes lost: take a screenshot after each click and repeat the click once
   if nothing changed. The quick sheet is a second window that overlays Home in captures; close
   it with its own control, not Escape (Escape does not reach it in the background).
4. Do what `do:` says; compare the screen with every `expect:` line, word for word.
5. `hands-on.sh shot --run "$RUN" <step>` (not for a private step): it captures the dev app's
   own windows, by its pid, into the run folder.
6. If the step has checks, `hands-on.sh state --run "$RUN" <step> after`, before `restore:`.
7. `hands-on.sh record --run "$RUN" <step> passed|failed|not-run [--reason <code>]`. Passed only
   when every `expect:` line matched. The reasons are a closed list (the script prints it).
   A control the desktop tools cannot work (a native dropdown, as in M-2 to M-6 of 0.3.1) is
   `not-run --reason cannot-drive`, never failed and never not-reached; the steps file says how
   such a step is run instead.
8. Do what `restore:` says, so the next step starts from the same state.

A step that quits the copy (a Quit or a Restart step) is followed by `start --resume` with the
same switches; the records are kept. `[m]` steps are scripts: run the named script as its step
says, then `record … --evidence <the file it wrote>`. The file must be newer than the build
under test; an older one (a numbers file from another commit) is refused.

## Resuming

After an interruption, when the coordinator says the owner is away again: `start --resume` with
the same switches (it refuses another build, another steps file or other switches), then `next`
names the first step without a final verdict. The newest record of a step wins.

Between the interruption and `start --resume`, `state`, `shot` and `record … passed` are refused:
a count or a screenshot taken then could only show the copy stopped. After the resume, the
interrupted step, and any step recorded after it, count only with states and screenshots taken
after the interruption: do the step again from its start.

## What you answer

The table, built by the script:

```
sh scripts/hands-on.sh report --run "$RUN" --commit <commit under test>
```

It refuses a run of another app, another commit, a rebuilt bundle or a changed steps file. It
writes `docs/results/<date>-hands-on-<version>.md` (step ids, verdicts, the commit, the
screenshots' names inside the run folder, and an `[m]` step's file only by its path under
`docs/results/`; a path typed by hand never reaches the table) and the line `hands-on <passed|failed|not run> <file>` into
`docs/results/candidates/<commit>.md`. `[run]` steps take their verdict from
`scripts/rig-ledger.sh` for the same commit; `[person]` steps read "needs a person P<n>". A step
with no record, no screenshot (or for a private step no passing check), or a failed
precondition is "not run", never passed.

Then, to the coordinator: counts per verdict, every failed and not-run step with its reason code, the paths of the table
and the run folder, and open questions for the product (for example, a Chat question asked
before the first mail sync answered that it had no access to mail, with the account connected:
an open question, not a step result). No screenshot and no words from the screen.
