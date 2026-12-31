#!/bin/sh
# Shared by scripts/ci-rerun-cancelled.sh and scripts/master-checks.sh (issue 977): which
# workflows have their Mac jobs re-run once when no runner took them, and how a run's jobs are
# read. Sourced, never run.

# The workflow files whose Mac jobs .github/workflows/rerun-cancelled.yml re-runs (T-2 AC-7,
# issue 964). scripts/ci-wiring.sh holds this list against every workflow that has a macOS job and
# runs on push to master, on a schedule (a nightly runs on master too; issue 1008) or when a pull
# request is marked ready (issue 1240).
# shellcheck disable=SC2034 # read by the scripts that source this file
RERUN_WORKFLOWS="app-start.yml ci.yml e2e.yml let-go.yml live.yml pages-look.yml release-rehearsal.yml rig-build.yml update-test.yml upgrade-fixtures.yml"

# job_kinds: reads a run attempt's jobs as GitHub lists them (pages as separate objects) on
# stdin and prints one line per job: its kind, a tab, its name. Kinds: `unrun` (a Mac job, a
# `macos` label, cancelled with no runner and no step), `ok` (passed, skipped or neutral), `gate`
# (the CI gate failed, or was skipped under its own name; it judges the jobs it needs. A draft's
# grey gate has another name, and is `ok` like any skipped job) or `other`. Any tab or line break in a name
# is made a space, so that no name can pass for a line of its own.
job_kinds() {
  jq -r -s '.[].jobs[]
    | (if (.name == "CI gate" and any(.conclusion; . == "failure" or . == "skipped" or . == "neutral")) then "gate"
       elif (.conclusion == "success" or .conclusion == "skipped" or .conclusion == "neutral") then "ok"
       elif (.conclusion == "cancelled" and ((.runner_name // "") == "") and ((.steps // []) | length) == 0
             and any(.labels[]?; test("macos"))) then "unrun"
       else "other" end) + "\t" + (.name | gsub("[\t\n\r]"; " "))'
}

# kind_names <kind>: from job_kinds' lines in $kinds, the names of that kind joined by "; " (a
# job's name may hold commas).
# shellcheck disable=SC2154 # $kinds is set by the script that sources this file
kind_names() { printf '%s\n' "$kinds" | awk -F '\t' -v k="$1" '$1 == k { printf "%s%s", sep, $2; sep = "; " }'; }
