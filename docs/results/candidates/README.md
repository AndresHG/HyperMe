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

One cause of a red answer the owner accepted for this candidate is one line (#973):

    exception R-<n>:<cause> <YYYY-MM-DD> "<his words or the button text, exactly>" <an optional note>

A red answer prints its causes (`to except: R-5:idle-compare`): a step id or `not-automated`
(R-1), an owner row's check (R-2), a nightly workflow such as `live.yml` (R-3), `provider-check`
(R-4), a release kind (R-5). When every cause of that answer is excepted, the gate prints the
question `red, excepted`, with the dates and the words, and it does not fail the gate. An
exception never lifts a cause it does not name: an `R-5:idle-compare` exception leaves a failed
rehearsal red. A red with no cause to name (a refused steps file, no record, GitHub unreachable)
is never excepted. Only his own words go between the quotes, never a summary of them; the note after
the closing quote may say what the exception covers and its follow-up issue. R-6 is never
excepted, and a malformed exception is no exception (R-6 red). Nothing excepts the release
check of `--release-head`: the released commit differs from the candidate only in what does
not ship ([RELEASING.md](../../RELEASING.md), `scripts/release-may-differ.txt`).

A line starting with `#` is a comment.
