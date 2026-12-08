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
