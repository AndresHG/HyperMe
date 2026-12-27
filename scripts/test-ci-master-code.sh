#!/bin/sh
# Tests scripts/ci-master-code.sh, which lets a push to `master` skip the code jobs when only
# documentation changed since master last passed CI (issue 1422). The costly mistake is code on
# master that no run ever checked, so most cases here must print `true`. Git is real (a repository
# made here and its shallow clone, as CI's checkout is); GitHub's API is a fake.
#
#   sh scripts/test-ci-master-code.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
script="$root/scripts/ci-master-code.sh"
workflow="$root/.github/workflows/ci.yml"
failures=0
fail() {
  echo "FAIL: $1" >&2
  failures=$((failures + 1))
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
# Neither the user's nor the machine's git settings (hooks, signing) reach the made-up repository.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

# The fake `gh`: answers only the one list the script may ask for.
cat > "$work/gh" <<'EOS'
#!/bin/sh
[ "$*" = "api repos/owner/name/actions/workflows/ci.yml/runs?branch=master&event=push&status=success&per_page=20" ] \
  || { echo "gh: unexpected call: $*" >&2; exit 1; }
cat "$FAKE_RUNS"
EOS
chmod +x "$work/gh"

origin="$work/origin"
git init -q -b master "$origin"
git -C "$origin" config uploadpack.allowAnySHA1InWant true
# commit <file> <text>: one commit on master; prints its hash.
commit() {
  mkdir -p "$origin/$(dirname "$1")"
  printf '%s\n' "$2" > "$origin/$1"
  git -C "$origin" add -A
  git -C "$origin" commit -q -m "$1"
  git -C "$origin" rev-parse HEAD
}
# run <id> <head sha> [<event> <branch> <path> <conclusion> <repository>]: one run of the list.
run() {
  printf '{"id":%s,"head_sha":"%s","event":"%s","head_branch":"%s","path":"%s","conclusion":"%s","head_repository":{"full_name":"%s"}}' \
    "$1" "$2" "${3:-push}" "${4:-master}" "${5:-.github/workflows/ci.yml}" "${6:-success}" "${7:-owner/name}"
}
runs() { printf '{"workflow_runs":[%s]}' "$1" > "$work/runs"; }

# expect <true|false> <name> [<repo>]: the answer in a fresh two-deep clone of origin's master.
expect() {
  rm -rf "$work/clone"
  git clone -q --depth 2 --branch master "file://$origin" "$work/clone"
  got=$(cd "$work/clone" && FAKE_RUNS="$work/runs" GH="$work/gh" REPO="${3-owner/name}" sh "$script" 2> /dev/null) \
    || got="exit $?"
  [ "$got" = "$1" ] || fail "$2: expected '$1', got '$got'"
}

commit crates/a.rs one > /dev/null
green=$(commit app/b.rs one)
runs "$(run 10 "$green")"
expect true "AC-2 the green commit itself, run again: nothing changed is no proof"
commit docs/a.md one > /dev/null
expect false "AC-1 one document since the green run"
commit specs/1/spec.md one > /dev/null
commit CLAUDE.md one > /dev/null
expect false "AC-1 three documents since the green run, deeper than the checkout"

# Run by hand in a worktree of a whole repository, it leaves the shared history whole (on
# 25 December 2026 its fetch cut the history of every worktree on a Mac).
git clone -q --branch master "file://$origin" "$work/whole"
git -C "$work/whole" worktree add -q --detach "$work/tree"
got=$(cd "$work/tree" && FAKE_RUNS="$work/runs" GH="$work/gh" REPO=owner/name sh "$script" 2> /dev/null) || got="exit $?"
[ "$got" = false ] || fail "a worktree of a whole repository: expected 'false', got '$got'"
[ "$(git -C "$work/whole" rev-parse --is-shallow-repository)" = false ] || fail "the fetch cut the history of a whole repository"

# AC-2: a code push whose own run was replaced, failed or lost its Mac is still in the diff, though
# the newest push is a document.
code=$(commit crates/a.rs two)
last=$(commit docs/a.md two)
expect true "AC-2 code since the green run, under a newer document"
runs "$(run 11 "$code"),$(run 10 "$green")"
expect false "AC-1 that code passed since"
runs "$(run 10 "$green"),$(run 11 "$code")"
expect false "AC-1 the newest green run counts, whatever the list's order"
git -C "$origin" rm -q app/b.rs
git -C "$origin" commit -q -m "remove"
expect true "AC-2 a code file removed"
git -C "$origin" revert --no-edit HEAD > /dev/null
expect false "AC-1 and put back: the code is what passed"
git -C "$origin" mv app/b.rs docs/b.md
git -C "$origin" commit -q -m "move"
expect true "AC-2 a code file moved into docs/"
git -C "$origin" revert --no-edit HEAD > /dev/null
commit CHANGELOG.md one > /dev/null
expect true "AC-2 a document the build reads"
git -C "$origin" revert --no-edit HEAD > /dev/null
expect false "AC-1 back to documents only"

# AC-3: anything unsure runs everything. One document after `last`, so each run below would answer
# `false` if it counted, as the first line shows.
commit docs/a.md three > /dev/null
runs "$(run 12 "$last")"
expect false "AC-1 one document since the run the next cases spoil"
for odd in "pull_request" "push other" "push master .github/workflows/other.yml" \
  "push master .github/workflows/ci.yml failure" "push master .github/workflows/ci.yml success fork/name"; do
  # shellcheck disable=SC2086 # the words are the run's fields
  runs "$(run 12 "$last" $odd)"
  expect true "AC-3 a run that does not count ($odd)"
done
runs ""
expect true "AC-3 no green run"
runs "$(run 12 0000000000000000000000000000000000000000)"
expect true "AC-3 a commit origin does not have"
runs "$(run 12 "--upload-pack=touch $work/ran;")"
expect true "AC-3 a head that is not a hash"
[ ! -e "$work/ran" ] || fail "AC-3 a head that is not a hash reached git as an option"
printf 'not json' > "$work/runs"
expect true "AC-3 a list that is not JSON"
rm "$work/runs"
expect true "AC-3 the list cannot be read"
runs "$(run 11 "$code")"
expect true "AC-3 no repository" ""

# The workflow's wiring: the script answers `code` for pushes to master only, and the plan's own
# check refuses any other word. A run by hand takes neither branch and keeps `code=true`.
code_step=$(awk '/^  plan:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow" \
  | awk '/^      - / { show = /id: code/ } show')
printf '%s\n' "$code_step" | awk '
  /^ *code=true$/ && !branch { start = 1 }
  /^          if \[ "\$EVENT" = "pull_request" \]/ { branch = "pr" }
  /^          elif \[ "\$EVENT" = push \] && \[ "\$REF" = refs\/heads\/master \]; then$/ { branch = "master" }
  /^          fi$/ { branch = "after" }
  /^ *code=\$\(sh scripts\/ci-master-code.sh\)$/ { if (branch == "master") set++; else other = 1; next }
  /^ *code=\$\(sh scripts\/ci-docs-only.sh < "\$RUNNER_TEMP\/changed"\)$/ && branch == "pr" { next }
  /^ *code=/ && !/^ *code=true$/ { other = 1 }
  END { exit !(start && set == 1 && !other) }' \
  || fail "AC-1: the plan does not take code from scripts/ci-master-code.sh on pushes to master only"

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-master-code: all passed"
