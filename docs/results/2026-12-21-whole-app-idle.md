# Whole-app idle memory on a hosted Mac, 21 December 2026

Issue [#1193](https://github.com/AndresHG/hyperme/issues/1193), feedback item 49 (owner,
21 December 2026): the idle check reads the whole app, WebKit helpers included. Every copy here
ran on a GitHub-hosted runner, never on the owner's Mac.

## How

- Machine: GitHub-hosted `macos-26` (VirtualMac2,1, macOS 26.7.3, image macos-26-arm64
  20261215.0569.1), one fresh runner. Network: GitHub's; no provider was called, no keys.
- Run: [50865685036](https://github.com/AndresHG/HyperMe/actions/runs/50865685036), attempt 2
  (attempt 1 found no runner in 53 minutes), `idle-check.yml` on pull request 1199: base 86651cab
  (master), point cdf5544b. Release builds with `custom-protocol` (base 613 s, point 2 s from the
  cache), each wrapped as a dev-app bundle; job 39 minutes.
- `scripts/idle-compare.sh --runner --whole --home`, three rounds a side in turns, 30 s to settle,
  a 180 s window. Each copy starts from the job's shell with `HYPERME_OPEN_HOME=home`; Home is
  closed with one click on its close button (`gesture close`) before the settle. The pill page is
  loaded (hidden) and the native bubble is on.
- At the end of each window: `footprint -f bytes -p` of the main process and of every WebKit
  helper macOS holds it responsible for, found again at that reading (`hm_responsible_pids`).
- Not counted: any other process HyperMe starts, such as a connector's MCP server. With no
  connector set up in this run there were none, but on a set-up Mac they would add to the total.
- The budget is "under 100 MB": exactly 100 MB counts as over (the coordinator, 22 December 2026).

## The whole app at the end of each round (MB)

| Build | Round | hyperme | WebContent | GPU | Networking | Total |
| --- | --- | --- | --- | --- | --- | --- |
| before | 1 | 25.6 | 16.3 | 7.5 | 5.2 | 54.6 |
| after | 1 | 24.4 | 16.5 | 7.5 | 5.2 | 53.5 |
| after | 2 | 25.5 | 16.3 | 7.6 | 5.2 | 54.5 |
| before | 2 | 25.6 | 16.5 | 7.6 | 5.2 | 54.9 |
| before | 3 | 25.6 | 16.4 | 7.5 | 5.2 | 54.7 |
| after | 3 | 25.5 | 16.5 | 7.5 | 5.2 | 54.7 |

- Before: mean 54.7 MB, largest 54.9 MB, range 0.3 MB. After: mean 54.3 MB, largest 54.7 MB,
  range 1.2 MB (the main process gave back 1.1 MB in round 1). Budget: under 100 MB.
- Four processes in every round: one WebContent (the pill's page). Home's page process was gone
  by the reading.

## The main process, same run

| Build | CPU (mean, range) | Footprint (mean, range) | Wake-ups/s (mean, range) |
| --- | --- | --- | --- |
| before | 0.020% (0.017) | 26.0 MB (0.0) | 0.41 (0.12) |
| after | 0.019% (0.017) | 25.3 MB (2.0) | 0.44 (0.32) |

Verdict green. The main process reads about 26 MB here against about 20 MB in the earlier checks
with no window ([2026-12-11](2026-12-11-idle-bisect-839.md)): Home was opened once.

## What it decided

- **The whole-app total is judged against the budget, not against the base.** The after build is
  red when any round of it is not under 100 MB (exactly 100 MB is over). At 54 to 55 MB with a
  spread of about 1 MB, the line is about 45 MB from anything this runner showed, so it does not
  flake. A difference from the base is reported only: one sitting cannot show how far a
  helper's footprint moves between sittings (the main process's own rules took several runs,
  2026-12-11).
- The main process's comparison and its rules are unchanged.
- What this runner does not show: Home left open, a signed-in account and its pages' data, the
  key listener (no Input Monitoring grant), and the owner's hardware. The 27 November readings on
  the owner's Mac (78 to 109 MB in all) had more open; they are not comparable with these.
