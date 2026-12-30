#!/bin/sh
# Tests scripts/ci-rerun-cancelled.sh and .github/workflows/rerun-cancelled.yml: a Mac job of
# CI cancelled before a runner took it is re-run once; a second cancel leaves the run red and
# fails the workflow with the job named (test system T-2, AC-7). The costly mistakes are a
# re-run that turns a real failure green, and a workflow that holds more than it needs, so most
# cases here must re-run nothing. GitHub is a fake: `gh api <path>` prints the file the path
# names, and `gh run rerun` writes its arguments to a log.
#
#   sh scripts/test-ci-rerun-cancelled.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
script="$root/scripts/ci-rerun-cancelled.sh"
workflow="$root/.github/workflows/rerun-cancelled.yml"
failures=0
fail() {
  echo "FAIL: $1" >&2
  failures=$((failures + 1))
}
# case_end <name> <failures before>: the case's TAP line, so a CI record shows which cases ran.
case_end() { if [ "$failures" = "$2" ]; then echo "ok $1"; else echo "not ok $1"; fi; }
# need <name> <shell condition>: one check of the workflow's text, as a case of its own.
need() {
  before=$failures
  eval "$2" || fail "rerun-cancelled.yml: $1"
  case_end "the workflow: $1" "$before"
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
# The fake `gh`: `gh api [--paginate] <path>` prints $FAKE_API/<path with / ? & = turned into
# _>, or fails; `gh run rerun ...` appends its arguments to $FAKE_API/reruns, or fails when
# $FAKE_API/rerun-fails exists.
cat > "$work/gh" <<'EOF'
#!/bin/sh
if [ "$1 $2" = "run rerun" ]; then
  shift 2
  [ ! -f "$FAKE_API/rerun-fails" ] || { echo "gh: rerun refused" >&2; exit 1; }
  echo "$*" >> "$FAKE_API/reruns"
  exit 0
fi
[ "$1" = api ] || exit 2
shift
[ "$1" != --paginate ] || shift
file=$FAKE_API/$(printf '%s' "$1" | tr '/?&=' '____')
[ -f "$file" ] || { echo "gh: not found: $1" >&2; exit 1; }
# <file>.then: what a second read prints (a push came in between).
if [ -f "$file.then" ] && [ -f "$file.read" ]; then cat "$file.then"; exit 0; fi
: > "$file.read"
cat "$file"
EOF
chmod +x "$work/gh"

repo=owner/name
api="$work/api"
jobs_list=
fresh() {
  rm -rf "$api"
  mkdir "$api"
  jobs_list=
}
# run <id> <attempt> [status] [path] [branch] [repository] [conclusion]: the run as GitHub
# describes it.
run() {
  jq -n --argjson id "$1" --argjson attempt "$2" --arg status "${3:-completed}" \
    --arg path "${4:-.github/workflows/ci.yml}" --arg branch "${5:-feature/one}" --arg repo "${6:-owner/name}" \
    --arg conclusion "${7:-failure}" \
    '{id: $id, run_attempt: $attempt, status: $status, conclusion: $conclusion, path: $path,
      head_branch: $branch, repository: {full_name: $repo}, head_repository: {full_name: $repo}, html_url: "https://example.invalid/runs/\($id)"}' \
    > "$api/repos_owner_name_actions_runs_$1"
}
# newest <id> [encoded branch] [workflow file]: the newest run of that workflow on that branch.
newest() {
  printf '{"workflow_runs":[{"id":%s}]}' "$1" \
    > "$api/repos_owner_name_actions_workflows_${3:-ci.yml}_runs_branch_${2:-feature%2Fone}_per_page_1"
}
# job <name> <conclusion> <runner name or empty> <steps> <label>: one job of the attempt's list.
job() {
  steps=
  i=0
  while [ "$i" -lt "$4" ]; do
    steps="$steps${steps:+,}{\"name\":\"step $i\"}"
    i=$((i + 1))
  done
  runner=null
  [ -z "$3" ] || runner="\"$3\""
  conclusion=null
  [ "$2" = null ] || conclusion="\"$2\""
  jobs_list="$jobs_list${jobs_list:+,}{\"name\":\"$1\",\"conclusion\":$conclusion,\"runner_name\":$runner,\"steps\":[$steps],\"labels\":[\"$5\"]}"
}
# jobs <id> <attempt>: writes the jobs given with `job` since the last `fresh`.
jobs() {
  printf '{"jobs":[%s]}' "$jobs_list" > "$api/repos_owner_name_actions_runs_$1_attempts_$2_jobs_per_page_100"
}
green_rest() {
  job "Plan" success "GitHub Actions 1" 3 ubuntu-latest
  job "Rust (., Linux)" success "GitHub Actions 2" 20 ubuntu-latest
}

out="$work/out"
status=0
# answer <run id>: runs the script against the fake; sets $status and leaves its output in $out.
answer() {
  status=0
  (cd "$work" && FAKE_API="$api" GH="$work/gh" REPO=$repo sh "$script" "$1") > "$out" 2>&1 || status=$?
}
reruns() { if [ -f "$api/reruns" ]; then cat "$api/reruns"; fi; }
# expect <exit> <re-run arguments, or empty> <name> [text the output must hold]
expect() {
  before=$failures
  [ "$status" = "$1" ] || fail "$3: expected exit $1, got $status ($(cat "$out"))"
  got=$(reruns)
  [ "$got" = "$2" ] || fail "$3: expected re-run '$2', got '$got'"
  if [ -n "${4:-}" ] && ! grep -qF -- "$4" "$out"; then
    fail "$3: the output does not say '$4' ($(cat "$out"))"
  fi
  case_end "$3" "$before"
}

# T-2 AC-7: a Mac job cancelled before a runner took it, in a first attempt, is re-run once.
fresh; run 900 1; newest 900; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 900 1
answer 900
expect 0 "900 --failed --repo owner/name" "a Mac job cancelled with no runner" "Rust (macOS)"

# Issue 1058: a job of the owner's Mac (the self-hosted runner, label hyperme-mac) is not a hosted
# Mac's lost runner. Cancelled with no runner, it is never re-run here: a re-run would keep the
# picker's old answer and wait on the same Mac. The run stays red (master-checks names it).
fresh; run 920 1; newest 920; green_rest
job "Rust (macOS)" cancelled "" 0 hyperme-mac
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 920 1
answer 920
expect 0 "" "a self-hosted Mac job cancelled with no runner is not re-run" "no Mac job cancelled before a runner took it"

# T-2 AC-7: two Mac jobs with no runner, and a job skipped after them, take one re-run.
fresh; run 901 1; newest 901; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest
job "App start / Start the dev app (macos-26)" cancelled "" 0 macos-26
job "Gate" skipped "" 0 ubuntu-latest; jobs 901 1
answer 901
expect 0 "901 --failed --repo owner/name" "two Mac jobs with no runner"

# Issue 1240: a draft's run skips its Mac jobs and its gate is red. Nothing was lost: no re-run.
fresh; run 921 1; newest 921; green_rest
job "Rust (macOS)" skipped "" 0 macos-26
job "App start" skipped "" 0 ubuntu-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 921 1
answer 921
expect 0 "" "1240 a draft's skipped Mac jobs are not re-run" "no Mac job cancelled before a runner took it"

# A draft whose checks passed ends with its gate skipped (grey), and its run `success`: no re-run, and
# job_kinds, which this script, master-checks.sh and version-gate.sh read, never calls that gate `ok`.
fresh; run 923 1 completed .github/workflows/ci.yml feature/one owner/name success; newest 923; green_rest
job "Rust (macOS)" skipped "" 0 macos-26
job "Draft checks" success "GitHub Actions 5" 4 ubuntu-latest
job "CI gate" skipped "" 0 ubuntu-latest; jobs 923 1
answer 923
expect 0 "" "a draft's grey gate is not re-run" "no Mac job cancelled before a runner took it"
before=$failures
for c in success:ok skipped:gate neutral:gate failure:gate cancelled:other; do
  got=$(printf '{"jobs":[{"name":"CI gate","conclusion":"%s","runner_name":"r","steps":[],"labels":["ubuntu-latest"]}]}' "${c%:*}" \
    | sh -c '. "$1"; job_kinds' sh "$(dirname "$script")/ci-runs-lib.sh")
  [ "$got" = "${c#*:}	CI gate" ] || fail "the kind of a ${c%:*} CI gate: expected '${c#*:}', got '$got'"
done
case_end "only a CI gate that passed is ok" "$before"

# T-2 AC-7: a second cancel is not re-run; the workflow fails and names the job.
fresh; run 902 2; newest 902; green_rest
job "Native bubble (Swift, macOS)" cancelled "" 0 macos-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 902 2
answer 902
expect 1 "" "a second cancel" "Native bubble (Swift, macOS)"
before=$failures
grep -qF "stays red" "$out" || fail "a second cancel: the output does not say the run stays red"
case_end "a second cancel says the run stays red" "$before"

# T-2 AC-7: a Mac job a runner took, then cancelled, is not this script's to re-run.
fresh; run 903 1; newest 903; green_rest
job "Rust (macOS)" cancelled "GitHub Actions 9" 0 macos-latest; jobs 903 1
answer 903
expect 0 "" "a Mac job cancelled on a runner"
fresh; run 904 1; newest 904; green_rest
job "Rust (macOS)" cancelled "" 4 macos-latest; jobs 904 1
answer 904
expect 0 "" "a Mac job cancelled after steps ran"

# T-2 AC-7: only Mac jobs: a Linux job cancelled with no runner is left red.
fresh; run 905 1; newest 905
job "Plan" success "GitHub Actions 1" 3 ubuntu-latest
job "Rust (., Linux)" cancelled "" 0 ubuntu-latest; jobs 905 1
answer 905
expect 0 "" "a Linux job cancelled with no runner"

# T-2 AC-7: a real failure beside the cancel: no re-run, which would also re-run the failure.
fresh; run 906 1; newest 906
job "Plan" success "GitHub Actions 1" 3 ubuntu-latest
job "Rust (., Linux)" failure "GitHub Actions 2" 20 ubuntu-latest
job "Rust (macOS)" cancelled "" 0 macos-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 906 1
answer 906
expect 0 "" "a Linux failure beside the cancelled Mac job" "Rust (., Linux)"
# The gate failed with nothing cancelled before a runner: its own failure, left red.
fresh; run 916 1; newest 916; green_rest
job "Rust (macOS)" success "GitHub Actions 4" 22 macos-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 916 1
answer 916
expect 0 "" "the gate failed alone"
fresh; run 907 1; newest 907; green_rest
job "Native bubble (Swift, macOS)" timed_out "GitHub Actions 3" 9 macos-latest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 907 1
answer 907
expect 0 "" "a Mac job that timed out beside the cancelled one"

# T-2 AC-7: a newer run of the branch replaced this one: nothing to re-run.
fresh; run 908 1; newest 999; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 908 1
answer 908
expect 0 "" "a newer run of the same branch" "999"

# T-2 AC-7: a branch name is looked up encoded, whatever it holds.
fresh; run 909 1 completed .github/workflows/ci.yml "fix/a&b"; newest 909 "fix%2Fa%26b"; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 909 1
answer 909
expect 0 "909 --failed --repo owner/name" "a branch name with & in it"

# T-2 AC-7: a branch name is attacker text (a fork names it): it runs nothing.
# The script runs from $work (below), so a command in the name would leave a file there.
# shellcheck disable=SC2016 # the name holds the commands as text, on purpose
hostile='a$(touch p1);`touch p2`;b'
fresh; run 917 1 completed .github/workflows/ci.yml "$hostile"
newest 917 "$(printf '%s' "$hostile" | jq -sRr @uri)"; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 917 1
answer 917
expect 0 "917 --failed --repo owner/name" "a branch name holding commands"
before=$failures
{ [ ! -e "$work/p1" ] && [ ! -e "$work/p2" ]; } || fail "a branch name holding commands: a command in it ran"
case_end "a branch name holding commands runs none of them" "$before"

# T-2 AC-7: only runs of this repository's own CI are re-run.
fresh; run 918 1 completed .github/workflows/ci.yml feature/one someone/fork; newest 918; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 918 1
answer 918
expect 1 "" "a run of another repository" "someone/fork"

# T-2 AC-7: a push between the look-up and the re-run: the older run is not re-run (its re-run
# would cancel the newer one).
fresh; run 919 1; newest 919; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 919 1
printf '{"workflow_runs":[{"id":%s}]}' 920 > "$api/repos_owner_name_actions_workflows_ci.yml_runs_branch_feature%2Fone_per_page_1.then"
answer 919
expect 0 "" "a push just before the re-run" "920"

# T-2 AC-7: a run that started no job (a broken workflow file, or a fork's run waiting for
# approval) has nothing to re-run, and is not this workflow's failure.
fresh; run 921 1 completed .github/workflows/ci.yml feature/one owner/name startup_failure; newest 921; jobs 921 1
answer 921
expect 0 "" "a run that started no job"
fresh; run 922 1 completed .github/workflows/ci.yml feature/one owner/name action_required; newest 922; jobs 922 1
answer 922
expect 0 "" "a run waiting for approval"
fresh; run 923 1; newest 923; jobs 923 1
answer 923
expect 1 "" "a finished run with no job and no reason"

# T-2 AC-7: a job's name holding a line break cannot pass for a Mac job that never ran (the
# security review of PR 876): with only the gate failed, nothing is re-run.
fresh; run 924 1; newest 924; green_rest
job 'ok\nunrun\tRust (macOS)' success "GitHub Actions 6" 3 ubuntu-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 924 1
answer 924
expect 0 "" "a job name with a line break in it"

# T-2 AC-7: only a cancel is re-run: a Mac job that failed with no runner and no step is a
# failure, never re-run (the verifier of PR 876, R7).
fresh; run 925 1; newest 925; green_rest
job "Rust (macOS)" failure "" 0 macos-latest
job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs 925 1
answer 925
expect 0 "" "a Mac job that failed with no runner"

# T-2 AC-7: nor a Mac job with no runner that timed out, has no conclusion yet, or never started
# for another reason (the verifier of PR 876).
n=930
for c in timed_out null startup_failure action_required; do
  fresh; run "$n" 1; newest "$n"; green_rest
  job "Rust (macOS)" "$c" "" 0 macos-latest
  job "CI gate" failure "GitHub Actions 5" 4 ubuntu-latest; jobs "$n" 1
  answer "$n"
  expect 0 "" "a Mac job with no runner and conclusion $c"
  n=$((n + 1))
done

# T-2 AC-7: the gate is excused only when it failed: a gate cancelled on its runner stops the
# re-run (the verifier of PR 876, R6).
fresh; run 926 1; newest 926; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest
job "CI gate" cancelled "GitHub Actions 5" 2 ubuntu-latest; jobs 926 1
answer 926
expect 0 "" "a gate cancelled on its runner" "CI gate"

# T-2 AC-7: nothing cancelled, nothing re-run.
fresh; run 910 1; newest 910; green_rest
job "Rust (macOS)" success "GitHub Actions 4" 22 macos-latest; jobs 910 1
answer 910
expect 0 "" "a green run"

# T-2 AC-7: a run still going, or of another workflow (a hand-started run given a wrong id).
fresh; run 911 1 in_progress; newest 911; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 911 1
answer 911
expect 0 "" "a run not finished"
fresh; run 912 1 completed .github/workflows/security.yml; newest 912; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 912 1
answer 912
expect 1 "" "a run of another workflow"

# #977 AC-3: End to end, Look and Rig build are re-run by the same rules as CI (#964).
for wf in e2e.yml pages-look.yml rig-build.yml; do
  fresh; run 940 1 completed ".github/workflows/$wf" master; newest 940 master "$wf"
  job "Page images (WebKit, macos-26)" cancelled "" 0 macos-26
  job "Look scripts" success "GitHub Actions 2" 5 ubuntu-latest; jobs 940 1
  answer 940
  expect 0 "940 --failed --repo owner/name" "#977 AC-3 a Mac job of $wf cancelled with no runner"
  # Its newest run is asked of its own workflow, never of CI's.
  fresh; run 941 1 completed ".github/workflows/$wf" master; newest 941 master; newest 999 master "$wf"
  job "Page images (WebKit, macos-26)" cancelled "" 0 macos-26; jobs 941 1
  answer 941
  expect 0 "" "#977 AC-3 a newer run of $wf on the branch" "999"
  # A second cancel stays red, named, for the morning report and the tracking issue.
  fresh; run 942 2 completed ".github/workflows/$wf" master; newest 942 master "$wf"
  job "Page images (WebKit, macos-26)" cancelled "" 0 macos-26; jobs 942 2
  answer 942
  expect 1 "" "#977 AC-3 a second cancel of $wf" "Page images (WebKit, macos-26)"
done
# A superseded master run of Look (cancelled on its runner, after steps) is not re-run.
fresh; run 943 1 completed .github/workflows/pages-look.yml master; newest 943 master pages-look.yml
job "Page images (WebKit, macos-26)" cancelled "GitHub Actions 7" 18 macos-26; jobs 943 1
answer 943
expect 0 "" "#977 AC-3 a Look run cancelled after it ran"

# A pull request's own Mac workflows are followed too: run 51057248426 (Update test) lost its
# runner on 22 December 2026 and nothing re-ran it.
for wf in release-rehearsal.yml update-test.yml upgrade-fixtures.yml; do
  fresh; run 944 1 completed ".github/workflows/$wf"; newest 944 feature%2Fone "$wf"
  job "Update from the previous release (macos-26)" cancelled "" 0 macos-26
  job "The update test's script checks (ubuntu)" success "GitHub Actions 2" 9 ubuntu-latest; jobs 944 1
  answer 944
  expect 0 "944 --failed --repo owner/name" "a Mac job of $wf cancelled with no runner"
done

# Issue 1496, AC-3 and AC-4: End to end is two Mac jobs. One of them lost is re-run by itself
# (`--failed` leaves the job that passed); lost again it stays red, by its name; and a half whose
# tests failed is never re-run because the other lost its Mac.
one="End to end, half 1 of 2 (macos-26)"
two="End to end, half 2 of 2 (macos-26)"
fresh; run 948 1 completed .github/workflows/e2e.yml; newest 948 feature%2Fone e2e.yml
job "$one" success "GitHub Actions 3" 14 macos-26; job "$two" cancelled "" 0 macos-26; jobs 948 1
answer 948
expect 0 "948 --failed --repo owner/name" "1496 AC-4 one half of two lost its Mac: re-run" "re-ran $two of run"
fresh; run 949 2 completed .github/workflows/e2e.yml; newest 949 feature%2Fone e2e.yml
job "$one" success "GitHub Actions 3" 14 macos-26; job "$two" cancelled "" 0 macos-26; jobs 949 2
answer 949
expect 1 "" "1496 AC-3 the same half lost twice stays red, by its name" "$two"
fresh; run 951 1 completed .github/workflows/e2e.yml; newest 951 feature%2Fone e2e.yml
job "$one" failure "GitHub Actions 3" 14 macos-26; job "$two" cancelled "" 0 macos-26; jobs 951 1
answer 951
expect 0 "" "1496 AC-3 a red half beside a lost one is not re-run" "$one"

# A run cancelled as a whole, by a person or by a newer push, ends `cancelled`; one GitHub gave no
# runner ends `failure`. The jobs look the same. Two runs cancelled by hand on PR 1220 were
# re-run on 22 December 2026 (51072978179, 51072977973).
fresh; run 945 1 completed .github/workflows/e2e.yml feature/one owner/name cancelled; newest 945 feature%2Fone e2e.yml
job "End to end (macos-26)" cancelled "" 0 macos-26; jobs 945 1
answer 945
expect 0 "" "a run cancelled on purpose is not re-run" "cancelled as a whole"
# ... nor is it this workflow's failure when the re-run is the one cancelled.
fresh; run 946 2 completed .github/workflows/e2e.yml feature/one owner/name cancelled; newest 946 feature%2Fone e2e.yml
job "End to end (macos-26)" cancelled "" 0 macos-26; jobs 946 2
answer 946
expect 0 "" "a re-run cancelled on purpose is left alone" "cancelled as a whole"
# ... nor when it was stopped before GitHub made any job (51022235814, attempt 2).
for attempt in 1 2; do
  fresh; run 947 "$attempt" completed .github/workflows/ci.yml feature/one owner/name cancelled; newest 947; jobs 947 "$attempt"
  answer 947
  expect 0 "" "a run cancelled before any job, attempt $attempt" "cancelled as a whole"
done

# #977: a fork's pull request run is never re-run (it is a run of this repository, from a head
# someone else holds; review of PR 981, finding 8).
fresh; run 950 1 completed .github/workflows/pages-look.yml feature/one; newest 950 feature%2Fone pages-look.yml
jq '.head_repository.full_name = "someone/fork"' "$api/repos_owner_name_actions_runs_950" > "$api/x" && mv "$api/x" "$api/repos_owner_name_actions_runs_950"
job "Page images (WebKit, macos-26)" cancelled "" 0 macos-26; jobs 950 1
answer 950
expect 0 "" "#977 a fork's pull request run is not re-run" "someone/fork"

# T-2 AC-7: GitHub cannot be read, or refuses the re-run: the workflow fails, never a silent pass.
fresh
answer 913
expect 1 "" "the run cannot be read"
fresh; run 914 1; newest 914
answer 914
expect 1 "" "the jobs cannot be read"
fresh; run 915 1; newest 915; green_rest
job "Rust (macOS)" cancelled "" 0 macos-latest; jobs 915 1
: > "$api/rerun-fails"
answer 915
expect 1 "" "the re-run is refused"
fresh
answer "915; echo injected"
expect 2 "" "a run id that is not a number"
status=0
FAKE_API="$api" GH="$work/gh" REPO='' sh "$script" 900 > "$out" 2>&1 || status=$?
expect 2 "" "no repository"

# T-2 AC-7 and the costly failure: the workflow holds only what the re-run needs, runs only the
# default branch's script, and is started by CI or by hand.
if [ ! -f "$workflow" ]; then
  fail "rerun-cancelled.yml is missing"
  echo "not ok the workflow exists"
else
  # shellcheck disable=SC2034 # read by the conditions need evaluates
  perms=$(awk '/^permissions:/{p=1; next} p && /^[^ ]/{p=0} p' "$workflow")
  # shellcheck disable=SC2034 # read by the conditions need evaluates
  want_perms="  actions: write
  contents: read"
  # Issue 1456 AC-1, AC-2: the job's one condition, word for word; no step has one.
  # shellcheck disable=SC2034 # read by the conditions need evaluates
  job_if="    if: github.event_name == 'workflow_dispatch' || github.event.workflow_run.conclusion == 'failure'"
  # shellcheck disable=SC2016 # each condition is evaluated by need, against this shell's variables
  {
    need "holds actions: write and contents: read, nothing else" '[ "$perms" = "$want_perms" ]'
    need "no job sets permissions of its own" '[ "$(grep -c "permissions:" "$workflow")" = 1 ]'
    need "names no secret" '! grep -q "secrets\." "$workflow"'
    need "checks out only the default branch" '! grep -q "ref:" "$workflow"'
    need "leaves no token in the checkout" 'grep -q "persist-credentials: false" "$workflow"'
    need "uses actions by commit, not tag" '! grep -E "uses: [^ ]+@" "$workflow" | grep -vqE "@[0-9a-f]{40}( |$)"'
    need "follows CI, End to end, Look, Rig build, the nightly App start, Let go and Live rig (#977 AC-3, #1008), and the other Mac workflows of a pull request" 'grep -q "workflows: \[App start, CI, End to end, Let go, Live rig, Look, Release rehearsal, Rig build, Update test, Upgrade fixtures\]" "$workflow"'
    need "waits for CI to finish" 'grep -q "types: \[completed\]" "$workflow"'
    need "can be started by hand" 'grep -q "workflow_dispatch:" "$workflow"'
    need "acts once per CI run at a time" 'grep -q "^concurrency:" "$workflow"'
    need "hands the run id through the environment" 'grep -qF "sh scripts/ci-rerun-cancelled.sh \"\$RUN_ID\"" "$workflow"'
    need "takes a machine only for a failed run or a start by hand" '[ "$(grep "^ *if:" "$workflow")" = "$job_if" ]'
    need "excuses no step" '! grep -q "continue-on-error" "$workflow"'
  }
fi

if [ "$failures" -gt 0 ]; then
  echo "ci-rerun-cancelled: $failures failed" >&2
  exit 1
fi
echo "ci-rerun-cancelled: all passed"
