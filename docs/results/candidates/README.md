# Candidate records

One file per release candidate, named by its full commit: `<commit>.md` (test-system plan,
section 1, "The candidate record"). Each result that lands after the candidate's commit is one
line, numbers and names only:

    <kind> <passed|failed|not run> <evidence>

| Kind | Written by | Read by |
| --- | --- | --- |
| `hands-on` | `scripts/hands-on.sh report` (T-4); the evidence is the table in `docs/results/` | R-1, R-6 |
| `provider-check` | `scripts/provider-check.sh --run` (T-3) | kept; R-4 reads the provider checks' own results files |
| `update-test` | the update test (T-8) | R-5 |
| `idle-compare` | the idle comparison of the candidate (T-9 AC-5) | R-5 |
| `rehearsal` | the release rehearsal (T-10), brought in by `scripts/candidate-record.sh fetch <run>` with the run's `update-test` line | R-5 |

The evidence is a path under the repository or an `https://` link. A later line of a kind
replaces an earlier one. `scripts/version-gate.sh` reads the file for the candidate's commit and
is red (R-6) for a line of another shape or kind, and for a `passed` line whose evidence is
missing.
