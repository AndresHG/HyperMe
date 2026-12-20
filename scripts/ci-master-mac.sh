#!/bin/sh
# Decides, for a push to `master`, whether each Mac job of .github/workflows/ci.yml must run
# again (issue 721, card 800). Prints two words, `<rust_mac> <swift>`: `false` only when a
# pull request run of this workflow already passed that same job on exactly the same content,
# `true` otherwise.
#
# Each pull request run records the tree of the commit it tests in an artifact named
# `tested-tree-<tree>`. A match counts only when the artifact has not expired, its run is a
# `pull_request` run of .github/workflows/ci.yml, and the run's head is the merged commit's
# second parent, so another pull request's run cannot vouch for this one. It fails safe: a
# missing input, an API error, unexpected JSON or a job not (yet) passed all print `true`.
#
#   REPO=owner/name TREE=$(git rev-parse 'HEAD^{tree}') HEAD2=$(git rev-parse 'HEAD^2') sh scripts/ci-master-mac.sh
#
# GH names the `gh` command (tests give a fake). Needs jq, and a token that can read the
# repository's actions (GH_TOKEN).
set -u

GH=${GH:-gh}
repo=${REPO:-}
tree=${TREE:-}
head=${HEAD2:-}

run_all() {
  echo "ci-master-mac: $1; every Mac job runs." >&2
  echo "true true"
  exit 0
}

[ -n "$repo" ] || run_all "no repository"
case "$tree" in "" | *[!0-9a-f]*) run_all "no tree, or not a hash ('$tree')" ;; esac
case "$head" in "" | *[!0-9a-f]*) run_all "no second parent, or not a hash ('$head')" ;; esac

list=$("$GH" api "repos/$repo/actions/artifacts?name=tested-tree-$tree&per_page=100" 2>/dev/null) \
  || run_all "the artifact list cannot be read"
ids=$(printf '%s' "$list" | jq -r --arg name "tested-tree-$tree" --arg head "$head" \
  '.artifacts[] | select(.name == $name and .expired == false and .workflow_run.head_sha == $head) | .workflow_run.id | numbers' 2>/dev/null) \
  || run_all "the artifact list is not what was expected"

# passed <jobs JSON> <job name>: exactly one job of that name, and it passed.
passed() {
  printf '%s' "$1" | jq -e --arg name "$2" \
    '[.jobs[] | select(.name == $name)] | length == 1 and .[0].conclusion == "success"' > /dev/null 2>&1
}

rust=true
swift=true
# One run id per line; a line that is not a number is skipped.
nl='
'
IFS=$nl
for id in $ids; do
  case "$id" in *[!0-9]*) continue ;; esac
  run=$("$GH" api "repos/$repo/actions/runs/$id" 2>/dev/null) || continue
  printf '%s' "$run" | jq -e --arg head "$head" \
    '.event == "pull_request" and .path == ".github/workflows/ci.yml" and .head_sha == $head' > /dev/null 2>&1 \
    || continue
  jobs=$("$GH" api "repos/$repo/actions/runs/$id/jobs?per_page=100" 2>/dev/null) || continue
  if passed "$jobs" "Rust (macOS)"; then
    rust=false
    echo "ci-master-mac: Rust (macOS) passed on this tree in run $id; skipped here." >&2
  fi
  # Issue 1111: the Swift job also passes when it handed its tests to its hosted twin and ran
  # none, so it counts only when that twin passed or did not run (skipped, or absent from a run
  # made before the twin existed). Spec 1049 R-25: likewise the hosted job that runs the quick
# panel's renders the Swift job leaves out on the owner's Mac.
  if passed "$jobs" "Native bubble (Swift, macOS)" \
    && printf '%s' "$jobs" | jq -e '[.jobs[] | select(.name == "Native bubble (Swift, hosted Mac)"
        or .name == "Quick panel renders (Swift, hosted Mac)")]
      | all(.conclusion == "success" or .conclusion == "skipped")' > /dev/null 2>&1; then
    swift=false
    echo "ci-master-mac: Native bubble (Swift, macOS) passed on this tree in run $id; skipped here." >&2
  fi
done
echo "$rust $swift"
