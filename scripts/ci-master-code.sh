#!/bin/sh
# Decides, for a push to `master`, whether the code jobs of .github/workflows/ci.yml must run
# (issue 1422). Prints `false` only when every path that changed since the newest `master` commit
# whose push run of that workflow passed is documentation (scripts/ci-docs-only.sh), `true`
# otherwise.
#
# It compares with that green commit and never with the previous push: a waiting run is replaced
# by the next push, and a run can lose its Mac, so the previous push may hold code no run checked.
# Such code is still in the difference here, and runs everything. The compared commit's files are
# what counts, not its place in the history. It fails safe: a missing input, an API error,
# unexpected JSON, a commit that cannot be fetched and an empty difference all print `true`.
#
#   REPO=owner/name sh scripts/ci-master-code.sh        # in a checkout of the pushed commit
#
# GH names the `gh` command (tests give a fake). Needs jq, a checkout that can fetch from `origin`,
# and a token that can read the repository's actions (GH_TOKEN).
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
GH=${GH:-gh}
repo=${REPO:-}

run_all() {
  echo "ci-master-code: $1; every job runs." >&2
  echo true
  exit 0
}

[ -n "$repo" ] || run_all "no repository"
list=$("$GH" api "repos/$repo/actions/workflows/ci.yml/runs?branch=master&event=push&status=success&per_page=20" 2> /dev/null) \
  || run_all "the list of runs cannot be read"
green=$(printf '%s' "$list" | jq -r --arg repo "$repo" '[.workflow_runs[]
    | select(.event == "push" and .head_branch == "master" and .conclusion == "success"
        and .path == ".github/workflows/ci.yml" and .head_repository.full_name == $repo)]
    | max_by(.id) | .head_sha // empty' 2> /dev/null) || run_all "the list of runs is not what was expected"
case "$green" in "" | *[!0-9a-f]*) run_all "no green run on master, or its head is not a hash ('$green')" ;; esac
# CI's checkout is two commits deep; only the green commit's files are needed. A whole repository is
# fetched without a depth: a depth would cut its history, and that of every worktree that shares it.
depth=--depth=1
[ "$(git rev-parse --is-shallow-repository)" = true ] || depth=
git fetch --quiet --no-tags ${depth:+"$depth"} origin "$green" 2> /dev/null || run_all "$green cannot be fetched"
changed=$(git diff --name-only --no-renames "$green" HEAD) || run_all "the difference with $green cannot be read"
code=$(printf '%s\n' "$changed" | sh "$here/ci-docs-only.sh") || run_all "scripts/ci-docs-only.sh failed"
{
  echo "ci-master-code: changed since $green, the newest green push run on master:"
  printf '%s\n' "$changed"
} >&2
echo "$code"
