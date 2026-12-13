# Candidate records

One file per release candidate, named by its full commit: `<commit>.md` (test-system plan,
section 1, "The candidate record"). Each result that lands after the candidate's commit is one
line, numbers and names only:

    <kind> <passed|failed|not run> <evidence>

| Kind | Written by | Evidence of a `passed` line (R-6 checks it by kind, #973) | Read by |
| --- | --- | --- | --- |
| `hands-on` | `scripts/hands-on.sh report` (T-4) | the table, `docs/results/<date>-hands-on-<version>.md` | R-1, R-6 |
| `provider-check` | `scripts/provider-check.sh --run` (T-3) | `docs/results/*-provider-check.md` whose `Commit:` is the candidate | kept; R-4 reads the provider checks' own results files |
| `update-test` | the update test (T-8) | the link of a green hand-started rehearsal run of the candidate (`candidate-record.sh check`) | R-5 |
| `idle-compare` | a hand-started `idle-check.yml` run of the candidate against the previous release, or the comparison on the owner's Mac (T-9 AC-5, `scripts/idle-compare.sh --record`) | the run's link (`candidate-record.sh check-idle`: success, After the candidate, Before the previous release, GREEN), or the comparison's report, After the candidate and GREEN | R-5 |
| `rehearsal` | the release rehearsal (T-10), brought in by `scripts/candidate-record.sh fetch <run>` with the run's `update-test` line | the run's link (`candidate-record.sh check`) | R-5 |

A later line of a kind replaces an earlier one. `scripts/version-gate.sh` reads the file for the
candidate's commit and is red (R-6) for a line of another shape or kind, and for a `passed` line
whose evidence is not of its kind.

## The owner's exceptions

A red answer the owner accepted for this candidate is one line (#973):

    exception R-<n> <YYYY-MM-DD> "<his words or the button text, exactly>" <an optional note>

The gate then prints that question `red, excepted`, with the date and the words, and it does not
fail the gate. Only his own words go between the quotes, never a summary of them; the note after
the closing quote may say what the exception covers and its follow-up issue. R-6 is never
excepted, and a malformed exception is no exception (R-6 red). Nothing excepts the release
check of `--release-head`: the released commit differs from the candidate only under
`docs/results/`.

A line starting with `#` is a comment.
