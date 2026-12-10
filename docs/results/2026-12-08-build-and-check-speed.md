# Build and check speed, 2026-12-08

Numbers before and after each change that makes the checks and builds faster
(`docs/research/2026-12-08-how-we-build.md`, section 5). Numbers only.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-08 |
| Local machine | MacBookPro18,3, Apple M1 Pro, 10 cores, 16 GB, macOS 26.6.2 |
| Toolchain | rustc 1.100.0, cargo 1.100.0 |
| CI runners | GitHub-hosted standard: `ubuntu-latest`, `ubuntu-24.04`, `macos-latest` (M1, 3 cores, 7 GB) |
| Baseline period | 28 November to 8 December 2026, workflow CI on pull requests, 815 runs |

Baseline for the whole workflow, from the 588 runs that ended in success or failure: median
9.6 minutes, 14.7 at the 75th percentile, 19.3 at the 90th. The macOS Rust job was the slowest
job in 32 of 40 sampled runs.

## 1. Documentation-only pull requests (issue 672)

Time from the push until every check on the pull request is green, CI and Security together.

| | Runs | Time to green |
| --- | --- | --- |
| Before: pull requests 660, 657 and 647 | 3 | 14 min, 21 min (one rerun), 46 min |
| After: probe pull request 674, three pushes | 3 | 40 s, 44 s, 43 s |

After, by check (first probe run): Plan 6 s, Lint workflow YAML 10 s, CI gate 2 s, Secret scan
(full history) 9 s, Licences and advisories 36 s and 26 s. The Rust, page and script jobs were
skipped. The CI workflow alone took 20 s, 20 s and 26 s.

A code pull request runs the same jobs as before. The Rust, page and script jobs now start
after Plan (6 s measured) and the gate adds 2 s at the end: about 10 s in all, an estimate from
those two job times, not a measured difference.

## 2. Less debug information in development and test builds (issue 677)

A clean build of everything the test step builds: `cargo test --workspace --no-run --locked`
with `CARGO_INCREMENTAL=0`, a new target folder for each build, crates already downloaded and the
pages already built, on the local machine. Before is Cargo's default (`debug = true`); after is
`debug = "line-tables-only"` for the workspace's crates and `debug = false` for dependencies.
Two passes, the second in the opposite order. Other sessions were building on the same machine
(load average 18 to 48 on 10 cores), so wall time is noisy; processor time is the steadier
number.

| Build | Wall time | Processor time (user + system) | Target folder |
| --- | --- | --- | --- |
| Before, pass 1 (run first) | 299 s | 859 s | 7.40 GB |
| After, pass 1 (run second) | 114 s | 608 s | 5.40 GB |
| After, pass 2 (run first) | 165 s | 648 s | 5.42 GB |
| Before, pass 2 (run second) | 202 s | 759 s | 7.36 GB |
| Before, mean | 250 s | 809 s | 7.38 GB |
| After, mean | 139 s | 628 s | 5.41 GB |
| Change | not reliable under this load | 22% less | 27% less |

Not measured: the effect on CI runners, where the cache action restores most of the build.

## 3. nextest and the Mac job split (issue 678)

Job and step times from the job logs, GitHub-hosted standard runners. "Empty cache" runs had no
build cache to restore (the profile change of section 2 and the new job names each emptied it
once); "warm cache" runs restored one. Before is the single `Rust (., macos-latest)` job with the
Swift tests inside it; after is `Rust (macOS)` and `Native bubble (Swift, macOS)` side by side.

| Job | Before, empty cache | After, empty cache | Before, warm cache | After, warm cache |
| --- | --- | --- | --- | --- |
| Rust on macOS | 1125 s | 624 s | 920 s | 323 s |
| Swift tests on macOS | inside the job above | 241 s | inside the job above | 413 s |
| Rust on Linux, workspace | 419 s | 380 s | 299 s | 217 s |
| Rust on Linux, `spikes/flowbench` | 120 s | 95 s | 87 s | 74 s |
| Rust on macOS, `spikes/flowbench` | 184 s | not run | 39 s | not run |
| Slowest job of the run | 18.8 min | 10.4 min | 15.3 min | 6.9 min |
| Mac minutes used by the run | 21.8 | 14.4 | 16.0 | 12.3 |

Runs: before, empty cache: 48062652828 (pull request 680); before, warm cache: 48055635799
(`master`, without section 2's profile); after: 48063736852, attempts 1 and 2 (pull request 681).

| Step | Before, empty | After, empty | Before, warm | After, warm |
| --- | --- | --- | --- | --- |
| Test, macOS (build and run) | 447 s | 297 s | 337 s | 192 s |
| Test, Linux (build and run) | 189 s | 144 s | 184 s | 106 s |
| Clippy, macOS | 187 s | 215 s | 98 s | 54 s |
| Clippy, Linux | 113 s | 108 s | 22 s | 28 s |
| Swift tests, plain build | 187 s | 136 s | 195 s | 251 s |
| Swift tests, measuring build | 137 s | 95 s | 135 s | 148 s |

nextest's own time for running the tests, once built: 23.6 s on Linux (1625 tests), 60.1 s on
macOS (1951 tests). `cargo test` reported 46.7 s and 73.2 s as the sum over its test programs
on `master`. The Swift tests' time varies from run to run (136 s to 251 s for the same tests).

Tests run, counted from the logs of runs 48062652828 (before) and 48063736852 (after):

| Tests | Before | After |
| --- | --- | --- |
| Linux, workspace: passed | 1628 | 1628 (1625 and 3 with the developer trace features) |
| Linux, workspace: ignored | 11 | 11 |
| macOS, workspace: passed | 1954 | 1951 |
| macOS, workspace: ignored | 16 | 16 |
| `spikes/flowbench` on Linux | 151 | 151 |
| `spikes/flowbench` on macOS | 151 | not run |
| Swift, plain build | 141 | 141 |
| Swift, measuring build | 145 | 145 |
| Doc tests | 0 | 0 |

The sorted names of the passed tests are identical on Linux (1628) and in `spikes/flowbench`
(151). On macOS the only names missing are the 3 developer trace tests, which still run on
Linux. The 151 `spikes/flowbench` names on macOS before were the same 151 as on Linux.

## 4. Quarantine for unreliable tests (issue 679)

The list starts empty, so the checks run the same commands as in section 3 and no time changes.
Checked live on probe pull request 688 (closed unmerged), on GitHub-hosted standard runners:

| Probe | Blocking checks | Report |
| --- | --- | --- |
| One quarantined test, made to fail on purpose | all green on Linux; on Linux the Test step ran 1628 tests and skipped 12 (the 11 ignored ones and the quarantined one) | the test ran alone, failed, 1 warning on the run |
| The same, plus an entry that names no test | `Rust (., Linux)` red at the report step | 1 error: the entry matches no test |

Before the quarantine, the two unreliable tests of 7 and 8 December (issues 648 and 656) each
turned an unrelated pull request red, at 20 to 40 minutes per rerun.

## 5. The Swift job only when a change can affect it (issue 708)

Counted on 10 December 2026 from GitHub's records of 9 December 2026 (UTC), a busy day: the CI
workflow's pull request runs in which a Mac job ran to the end (passed or failed), with the
time each Mac job took from start to end. The after column is not measured yet: it replays
`scripts/ci-swift.sh` on each pull request's list of changed files (its final list, which can
differ from the list of an earlier push).

| | Before | After (replayed) |
| --- | --- | --- |
| Pull request runs with a Mac job | 81, from 30 pull requests | 81 |
| Pull requests whose changes run the Swift job | 30 | 7 (all changed the workflow or a CI script; none changed the Swift package) |
| Mac jobs per code run | 2.00 | 1.44 |
| Mac minutes per code run | 9.6 | 7.6 |
| Mac minutes on the day | 775 | 616 (159 fewer) |

The Swift job took a median of 5.7 minutes on that day, the Rust Mac job 8.5. Most of the day's
pull requests were CI work (the quarantine chain, issues 731 to 734), which needs the Swift job,
so a day of product work saves more. To measure after the merge: the same count over one busy
day of pull requests.

## Research: one compile cache shared by worktrees (sccache), measured, not adopted

sccache 0.21.0, the official program for Apple silicon, checksum verified, run from a temporary
folder and removed afterwards. The same build as section 2 (`cargo test --workspace --no-run
--locked`, `CARGO_INCREMENTAL=0`, a new target folder each time, crates downloaded, pages built),
on `master` after the change of section 2, on the local machine, three builds in this order:

| Build | Wall time | Load average at start | Compiler calls served from the cache | Target folder |
| --- | --- | --- | --- | --- |
| No cache | 102 s | 6 | none | 5.40 GB |
| sccache, empty cache, same worktree | 129 s | 35 | 0 of 396 | 5.40 GB |
| sccache, filled cache, a second new worktree at another path | 119 s | 29 | 394 of 396 | 5.36 GB |

- Of 675 compiler calls, 396 can be cached and 273 cannot: 162 reported as "crate-type"
  with no further detail, 72 programs (which include every test program), 29 proc-macros, and
  10 others.
- The cache held 0.33 GB after the first build and 0.34 GB after the second.
- With base folders set to the two worktrees, the second worktree missed 2 of 396.
- Processor time is not comparable: with sccache the compiler runs under its server, outside
  what `time` counts for the build (410 s and 390 s reported, against 618 s without).
- Other sessions were building during the two sccache builds, so their wall times are high by
  an unknown amount. One pass only.

Not measured: a quiet machine; a build after a small change in one crate; tests run from a
cache filled by another worktree.
