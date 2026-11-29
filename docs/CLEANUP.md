# Cleaning old build output

Every worktree builds its own `target/`, and each one grows to 5 to 20 GB. On 29 November 2026
the owner's Mac held 338 GB of them across 57 folders. `scripts/clean-builds.sh` removes the ones
that are no longer needed. Everything it removes is rebuilt by the next `cargo build`.

## The rules

1. **Merged worktrees.** A worktree whose branch is merged into `origin/master` (or whose detached
   HEAD is already in it) loses its `target/`. The whole worktree is removed when it is also clean
   (no uncommitted or untracked files), not locked, not managed by the desktop app
   (`.claude/worktrees/`), and has had no checkout or commit for a day.
2. **Idle worktrees.** Any other worktree keeps its source, and loses its `target/` after 3 days
   without a build (`HYPERME_STALE_DAYS`).
3. **The main checkout.** It keeps its `target/`, drops the incremental caches, and is cleaned whole
   when it passes 30 GB (`HYPERME_MAIN_CAP_GB`).
4. **Test copies.** A `target/` or `HyperMe.app` in one of this project's session scratchpads
   (`/private/tmp/claude-<uid>/…hyperme…`) goes after 2 days (`HYPERME_SCRATCH_DAYS`), unless a
   process is running from it.

A `target/` written in the last two hours is always skipped, because a build may be running. The
script never touches source in the main checkout, `~/Applications/HyperMe.app`, or app data in
`~/Library/Application Support/HyperMe` and `HyperMe Dev`.

## Running it

```bash
scripts/clean-builds.sh            # dry run: lists what it would remove
scripts/clean-builds.sh --apply    # removes it and prints the space freed
```

A daily job runs `--apply` at 12:00 from the main checkout, at low priority, and logs to
`~/Library/Logs/hyperme-clean-builds.log`:

```bash
scripts/clean-builds.sh --install-schedule
scripts/clean-builds.sh --remove-schedule
```

`scripts/test-clean-builds.sh` checks each rule on a throwaway repository; CI runs it on every
pull request.
