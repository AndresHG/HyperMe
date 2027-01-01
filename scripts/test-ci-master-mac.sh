#!/bin/sh
# Tests scripts/ci-master-mac.sh, which lets the run on `master` skip a Mac job that a pull
# request's own run already passed on exactly the same content (issue 721, card 800). The costly
# mistake is a skip for content that was never checked on a Mac, so most cases here must print
# `true` for the job. GitHub's API is a fake: `gh api <path>` prints the file the path names.
#
#   sh scripts/test-ci-master-mac.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
script="$root/scripts/ci-master-mac.sh"
workflow="$root/.github/workflows/ci.yml"
failures=0
fail() {
  echo "FAIL: $1" >&2
  failures=$((failures + 1))
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
# The fake `gh`: `gh api <path>` prints $FAKE_API/<path with / ? & = turned into _>, or fails.
cat > "$work/gh" <<'EOF'
#!/bin/sh
[ "$1" = api ] || exit 2
file=$FAKE_API/$(printf '%s' "$2" | tr '/?&=' '____')
[ -f "$file" ] || { echo "gh: not found: $2" >&2; exit 1; }
cat "$file"
EOF
chmod +x "$work/gh"

repo=owner/name
tree=1111111111111111111111111111111111111111
head=2222222222222222222222222222222222222222
other=3333333333333333333333333333333333333333
artifacts="repos_owner_name_actions_artifacts_name_tested-tree-${tree}_per_page_100"

# artifact <run id> <head sha> [expired]: one artifact of the list.
artifact() {
  printf '{"name":"tested-tree-%s","expired":%s,"workflow_run":{"id":%s,"head_sha":"%s"}}' \
    "$tree" "${3:-false}" "$1" "$2"
}
# run <id> <event> <path> <head sha>
run() {
  printf '{"id":%s,"event":"%s","path":"%s","head_sha":"%s"}' "$1" "$2" "$3" "$4" \
    > "$work/api/repos_owner_name_actions_runs_$1"
}
json() { if [ "$1" = null ]; then echo null; else printf '"%s"' "$1"; fi; }
# jobs <id> <Rust (macOS) conclusion> <Swift conclusion> [<Swift hosted twin conclusion>]; "none"
# leaves a job out, and the twin is left out unless given (issue 1111).
jobs() {
  {
    printf '{"jobs":[{"name":"Plan","conclusion":"success"}'
    [ "$2" = none ] || printf ',{"name":"Rust (macOS)","conclusion":%s}' "$(json "$2")"
    [ "$3" = none ] || printf ',{"name":"Native bubble (Swift, macOS)","conclusion":%s}' "$(json "$3")"
    [ "${4:-none}" = none ] || printf ',{"name":"Native bubble (Swift, hosted Mac)","conclusion":%s}' "$(json "$4")"
    [ "${5:-none}" = none ] || printf ',{"name":"Quick panel renders (Swift, hosted Mac)","conclusion":%s}' "$(json "$5")"
    printf ']}'
  } > "$work/api/repos_owner_name_actions_runs_$1_jobs_per_page_100"
}
fresh() { rm -rf "$work/api"; mkdir "$work/api"; }
good_run() {
  printf '{"artifacts":[%s]}' "$(artifact 7 $head)" > "$work/api/$artifacts"
  run 7 pull_request .github/workflows/ci.yml $head
}

# answer <repo> <tree> <head2> [gh]: what the script prints against the fake API.
answer() {
  FAKE_API="$work/api" GH="${4:-$work/gh}" REPO=$1 TREE=$2 HEAD2=$3 sh "$script" 2>/dev/null || echo "exit $?"
}
# expect <"rust swift"> <name>
expect() {
  got=$(answer $repo $tree $head)
  [ "$got" = "$1" ] || fail "$2: expected '$1', got '$got'"
}

# AC-2: a green pull request run on the same tree, with the merged head, lets that job skip.
fresh; good_run; jobs 7 success success
expect "false false" "both Mac jobs passed on the same tree"
fresh; good_run; jobs 7 skipped skipped
expect "true true" "1240 a draft's run skipped both Mac jobs: master runs both"
fresh; good_run; jobs 7 success skipped
expect "false true" "Rust passed, the Swift job was skipped there"
fresh; good_run; jobs 7 skipped success
expect "true false" "the Swift job passed, Rust was skipped there"

# AC-2: anything else runs the job.
fresh; good_run; jobs 7 failure success
expect "true false" "Rust failed there"
fresh; good_run; jobs 7 cancelled cancelled
expect "true true" "both cancelled there"
# Issue 1111: a Swift job that handed its tests over passed without running them; only its
# hosted twin's pass vouches for the tree.
fresh; good_run; jobs 7 success success failure
expect "false true" "1111 the Swift job handed over and its hosted twin failed"
fresh; good_run; jobs 7 success success cancelled
expect "false true" "1111 the Swift job handed over and its hosted twin was cancelled"
fresh; good_run; jobs 7 success success null
expect "false true" "1111 the hosted twin still running"
fresh; good_run; jobs 7 success success success
expect "false false" "1111 the hosted twin passed"
fresh; good_run; jobs 7 success success skipped
expect "false false" "1111 no handoff, the hosted twin skipped"
# Spec 1049 R-25: the Swift job ran on the owner's Mac and left the quick panel's renders to their
# hosted job; only that job's pass vouches for them.
fresh; good_run; jobs 7 success success skipped failure
expect "false true" "1049 the hosted render job failed"
fresh; good_run; jobs 7 success success skipped cancelled
expect "false true" "1049 the hosted render job was cancelled"
fresh; good_run; jobs 7 success success skipped null
expect "false true" "1049 the hosted render job still running"
fresh; good_run; jobs 7 success success skipped success
expect "false false" "1049 the hosted render job passed"
fresh; good_run; jobs 7 null null
expect "true true" "both still running there"
fresh; good_run; jobs 7 none none
expect "true true" "neither job in that run"
fresh; good_run
expect "true true" "the jobs cannot be read"
fresh; good_run
printf 'not json' > "$work/api/repos_owner_name_actions_runs_7_jobs_per_page_100"
expect "true true" "the jobs are not JSON"
fresh; good_run
printf '{"jobs":[{"name":"Rust (macOS)","conclusion":"success"},{"name":"Rust (macOS)","conclusion":"failure"},{"name":"Native bubble (Swift, macOS)","conclusion":"success"}]}' \
  > "$work/api/repos_owner_name_actions_runs_7_jobs_per_page_100"
expect "true false" "two jobs with the Rust name, one failed"
fresh; printf '{"artifacts":[]}' > "$work/api/$artifacts"
expect "true true" "no artifact for this tree"
fresh
expect "true true" "the artifact list cannot be read"
fresh; printf 'not json' > "$work/api/$artifacts"
expect "true true" "the artifact list is not JSON"
fresh; printf '{"artifacts":[%s]}' "$(artifact 7 $head true)" > "$work/api/$artifacts"
run 7 pull_request .github/workflows/ci.yml $head; jobs 7 success success
expect "true true" "the artifact expired"
fresh; printf '{"artifacts":[%s]}' "$(artifact 7 $other)" > "$work/api/$artifacts"
run 7 pull_request .github/workflows/ci.yml $other; jobs 7 success success
expect "true true" "another pull request's head tested this tree"
fresh; printf '{"artifacts":[%s]}' "$(artifact 7 $head)" > "$work/api/$artifacts"
run 7 pull_request .github/workflows/ci.yml $other; jobs 7 success success
expect "true true" "the run's own head differs from the artifact's"
fresh; printf '{"artifacts":[%s]}' "$(artifact 7 $other)" > "$work/api/$artifacts"
run 7 pull_request .github/workflows/ci.yml $head; jobs 7 success success
expect "true true" "the artifact's head differs from the run's"
fresh; good_run; run 7 push .github/workflows/ci.yml $head; jobs 7 success success
expect "true true" "a push run, not a pull request run"
fresh; good_run; run 7 pull_request .github/workflows/other.yml $head; jobs 7 success success
expect "true true" "another workflow"
fresh; good_run
printf '{"id":7,"event":"pull_request","head_sha":"%s"}' "$head" > "$work/api/repos_owner_name_actions_runs_7"
jobs 7 success success
expect "true true" "a run that names no workflow"
fresh; good_run; jobs 7 success success
printf '{"artifacts":[{"name":"tested-tree-0000","expired":false,"workflow_run":{"id":7,"head_sha":"%s"}}]}' "$head" > "$work/api/$artifacts"
expect "true true" "an artifact named for another tree"
fresh; good_run; jobs 7 success success
printf '{"artifacts":[{"name":"tested-tree-%s","expired":false,"workflow_run":{"id":"7 8","head_sha":"%s"}}]}' "$tree" "$head" > "$work/api/$artifacts"
expect "true true" "a run id that is not a number"
# Two runs on the same tree and head: each job may be vouched for by either.
fresh; printf '{"artifacts":[%s,%s]}' "$(artifact 7 $head)" "$(artifact 8 $head)" > "$work/api/$artifacts"
run 7 pull_request .github/workflows/ci.yml $head; jobs 7 success failure
run 8 pull_request .github/workflows/ci.yml $head; jobs 8 failure success
expect "false false" "two runs, each passed one job"

# AC-2: missing or odd inputs run everything.
fresh; good_run; jobs 7 success success
got=$(answer $repo $tree "")
[ "$got" = "true true" ] || fail "no second parent: expected 'true true', got '$got'"
got=$(answer $repo 'x y' $head)
[ "$got" = "true true" ] || fail "a tree that is not a hash: expected 'true true', got '$got'"
got=$(answer $repo "$tree&name=x" $head)
[ "$got" = "true true" ] || fail "a tree with query text: expected 'true true', got '$got'"
got=$(answer "" $tree $head)
[ "$got" = "true true" ] || fail "no repository: expected 'true true', got '$got'"
got=$(answer $repo $tree $head /nonexistent/gh)
[ "$got" = "true true" ] || fail "no gh: expected 'true true', got '$got'"

# The job names the script looks for are the workflow's.
for name in "Rust (macOS)" "Native bubble (Swift, macOS)"; do
  grep -qxF "    name: $name" "$workflow" || fail "the workflow has no job named '$name'"
  grep -qF "\"$name\"" "$script" || fail "scripts/ci-master-mac.sh does not look for '$name'"
done

# The workflow's wiring.
job() { awk -v j="  $1:" '$0 == j { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow"; }
plan=$(job plan)
code_step=$(printf '%s\n' "$plan" | awk '/^      - / { show = /id: code/ } show')
# AC-1: a pull request run records the tree it tests, in an artifact named for it.
upload=$(printf '%s\n' "$plan" | awk '/^      - / { show = /name: Record the tree/ } show' | grep -v '^ *#' || true)
# shellcheck disable=SC2016  # the workflow's own text, not shell
want_upload="      - name: Record the tree this run tests (issue 721)
        if: github.event_name == 'pull_request'
        uses: actions/upload-artifact@v4
        with:
          name: tested-tree-\${{ steps.code.outputs.tree }}
          path: \${{ runner.temp }}/tested-tree
          retention-days: 2
          if-no-files-found: error
          overwrite: true"
[ "$upload" = "$want_upload" ] || fail "AC-1: the upload step is not exactly '$want_upload': $upload"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -qF 'echo "tree=$(git rev-parse '"'"'HEAD^{tree}'"'"')" | tee -a "$GITHUB_OUTPUT"' \
  || fail "AC-1: the code step does not output the tree of the commit it checked out"
# AC-2: only a push to master asks the script, with the pushed tree and the second parent.
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -qxF '          elif [ "$EVENT" = push ] && [ "$REF" = refs/heads/master ]; then' \
  || fail "AC-2: the script is not asked on pushes to master only"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -qxF '            read -r rust_mac swift <<EOF' \
  || fail "AC-2: the code step does not read rust_mac and swift from the script"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -qxF '          $(TREE=$(git rev-parse '"'"'HEAD^{tree}'"'"') HEAD2=$(git rev-parse --verify --quiet '"'"'HEAD^2'"'"' || true) sh scripts/ci-master-mac.sh)' \
  || fail "AC-2: the script is not given the pushed tree and the second parent"
printf '%s\n' "$plan" | grep -qxF '      actions: read' \
  || fail "AC-2: the plan job cannot read the repository's runs (actions: read)"
# shellcheck disable=SC2016
printf '%s\n' "$plan" | grep -qxF '      rust_mac: ${{ steps.code.outputs.rust_mac }}' \
  || fail "the plan does not output rust_mac"
[ "$(printf '%s\n' "$plan" | grep -c 'rust_mac=.*GITHUB_OUTPUT')" = 1 ] \
  || fail "the plan does not write rust_mac exactly once"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -q 'case "$rust_mac" in' \
  || fail "the code step does not refuse a rust_mac other than true or false"
# AC-3: before the event checks, rust_mac starts true; only the script changes it.
printf '%s\n' "$code_step" | awk '
  /^ *rust_mac=true$/ && !seen { start = 1 }
  /if \[ "\$EVENT"/ { seen = 1 }
  /^ *rust_mac=/ && !/^ *rust_mac=true$/ { other = 1 }
  END { exit !(start && !other) }' \
  || fail "AC-3: rust_mac does not start true, or is set other than by the script"
job rust-macos | grep -qxF "    if: needs.plan.outputs.code == 'true' && needs.plan.outputs.mac == 'true' && needs.plan.outputs.rust_mac == 'true'" \
  || fail "the Rust Mac job's condition is not code, mac and rust_mac"
# AC-5: the Linux jobs, the lint and the gate's condition do not read the Mac answers.
for j in rust-linux pages scripts lint-workflows; do
  if job "$j" | grep -v "^ *#" | grep -q "rust_mac\|outputs.swift"; then fail "AC-5: $j depends on a Mac answer"; fi
done
# Only a draft's grey answer skips the gate (scripts/test-ci-gate.sh); a push to master has none.
job gate | grep -qxF "    if: always() && needs.draft-gate.outputs.grey != 'true'" || fail "AC-5: the gate does not always run"
if printf '%s\n' "$plan" | grep -q 'continue-on-error'; then fail "the plan lets a failed step pass"; fi

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-master-mac: all passed"
