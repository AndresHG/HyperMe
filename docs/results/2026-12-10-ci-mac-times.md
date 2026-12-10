# CI: Rust Mac job times before `master` skips its Mac jobs (10 December 2026)

Baseline for issue 721: `master` now skips a Mac job the merged pull request already passed on
the same content, so it saves the Mac caches less often, and pull requests restore those caches.
Measured on GitHub's hosted `macos` runners, from the 40 most recent green runs of `ci.yml`
before PR 806 merged; time from the job's first step to its end (queue time left out).

| Event | Green `Rust (macOS)` jobs | Median | 90th percentile |
| --- | --- | --- | --- |
| pull request | 29 | 9.6 min | 11.6 min |
| push to `master` | 7 | 9.2 min | 11.0 min |

To compare: the same query on the runs after the merge. A pull request median well above
9.6 min points at an older cache.
