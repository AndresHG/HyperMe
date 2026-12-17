#!/bin/sh
# Tests scripts/ci-mac-runner.sh and the workflow lines around it (issue 1058, AC-7 and AC-8).
# The costly failures: a fork's pull request running on the owner's Mac, a Mac job other than
# the Rust and Swift ones landing there, and a picker that fails the run instead of falling back
# to a hosted Mac.
#
#   sh scripts/test-ci-mac-runner.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
wf="$root/.github/workflows"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

m='["self-hosted","hyperme-mac"]'
h='"macos-26"'
mine="rust=$m
swift=$m"
hosted="rust=$h
swift=$h"

# A stand-in for curl: prints $work/answer and exits with $work/status; keeps its arguments and
# its standard input, so a case can check where the token went.
cat > "$work/curl" << EOF
#!/bin/sh
printf '%s\n' "\$@" > "$work/args"
cat > "$work/stdin"
cat "$work/answer"
exit "\$(cat "$work/status")"
EOF
chmod +x "$work/curl"

# pick <answer> <curl exit> <env assignments...>: the script's stdout, run with only those variables.
pick() {
  printf '%s' "$1" > "$work/answer"
  printf '%s' "$2" > "$work/status"
  rm -f "$work/args" "$work/stdin"
  shift 2
  env -i PATH="$PATH" CURL="$work/curl" "$@" sh "$root/scripts/ci-mac-runner.sh" 2> "$work/err"
}

# expect <AC> <name> <want> <answer> <curl exit> <env...>
expect() {
  ac=$1 name=$2 want=$3
  shift 3
  got=$(pick "$@") || { not_ok "$ac $name: the picker exited non-zero"; return; }
  if [ "$got" = "$want" ]; then ok "$ac $name"; else not_ok "$ac $name: want $want, got '$got' ($(cat "$work/err"))"; fi
}

online='{"total_count":1,"runners":[{"name":"mac","status":"online","busy":true,"labels":[{"name":"self-hosted"},{"name":"macOS"},{"name":"hyperme-mac"}]}]}'
offline='{"total_count":1,"runners":[{"name":"mac","status":"offline","busy":false,"labels":[{"name":"self-hosted"},{"name":"hyperme-mac"}]}]}'
other='{"total_count":1,"runners":[{"name":"x","status":"online","busy":false,"labels":[{"name":"self-hosted"},{"name":"other"}]}]}'

# The Mac when everything holds; busy does not matter (a job waits for it).
expect AC-7 "push, runner online and busy: the owner's Mac" "$mine" "$online" 0 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "manual run: the owner's Mac" "$mine" "$online" 0 EVENT=workflow_dispatch REPO=o/r TOKEN=t
expect AC-7 "own pull request: the owner's Mac" "$mine" "$online" 0 EVENT=pull_request HEAD_REPO=o/r REPO=o/r TOKEN=t

# A fork's pull request, and every other event, never go to the Mac, even with a token.
expect AC-7 "fork's pull request: hosted" "$hosted" "$online" 0 EVENT=pull_request HEAD_REPO=someone/r REPO=o/r TOKEN=t
expect AC-7 "pull request with no head repository: hosted" "$hosted" "$online" 0 EVENT=pull_request REPO=o/r TOKEN=t
expect AC-7 "pull request with a look-alike head (o/r2): hosted" "$hosted" "$online" 0 EVENT=pull_request HEAD_REPO=o/r2 REPO=o/r TOKEN=t
expect AC-7 "pull_request_target: hosted" "$hosted" "$online" 0 EVENT=pull_request_target HEAD_REPO=o/r REPO=o/r TOKEN=t
expect AC-7 "schedule: hosted" "$hosted" "$online" 0 EVENT=schedule REPO=o/r TOKEN=t
expect AC-7 "no event: hosted" "$hosted" "$online" 0 REPO=o/r TOKEN=t

# MAC_RUNNER_JOBS sends one job, or both, back to a hosted Mac.
expect AC-7 "MAC_RUNNER_JOBS=rust: Swift hosted" "rust=$m
swift=$h" "$online" 0 EVENT=push JOBS=rust REPO=o/r TOKEN=t
expect AC-7 "MAC_RUNNER_JOBS=swift: Rust hosted" "rust=$h
swift=$m" "$online" 0 EVENT=push JOBS=swift REPO=o/r TOKEN=t
expect AC-7 "MAC_RUNNER_JOBS=none: both hosted" "$hosted" "$online" 0 EVENT=push JOBS=none REPO=o/r TOKEN=t
expect AC-7 "MAC_RUNNER_JOBS='swift rust': both on the Mac" "$mine" "$online" 0 EVENT=push "JOBS=swift rust" REPO=o/r TOKEN=t
expect AC-7 "MAC_RUNNER_JOBS for a fork: still hosted" "$hosted" "$online" 0 EVENT=pull_request HEAD_REPO=x/r JOBS=rust REPO=o/r TOKEN=t

# No token, or no answer from GitHub, or nothing online: hosted.
expect AC-7 "no token (secret missing): hosted" "$hosted" "$online" 0 EVENT=push REPO=o/r
expect AC-7 "no repository: hosted" "$hosted" "$online" 0 EVENT=push TOKEN=t
expect AC-7 "GitHub refuses (expired token): hosted" "$hosted" "" 22 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "runner offline: hosted" "$hosted" "$offline" 0 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "only another label online: hosted" "$hosted" "$other" 0 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "no runners: hosted" "$hosted" '{"total_count":0,"runners":[]}' 0 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "not JSON: hosted" "$hosted" "<html>busy</html>" 0 EVENT=push REPO=o/r TOKEN=t
expect AC-7 "an error object: hosted" "$hosted" '{"message":"Bad credentials"}' 0 EVENT=push REPO=o/r TOKEN=t

# The token reaches curl on its standard input, never as an argument.
pick "$online" 0 EVENT=push REPO=o/r TOKEN=sekrit-123 > /dev/null
if grep -q sekrit-123 "$work/stdin" && ! grep -q sekrit-123 "$work/args"; then
  ok "AC-7 the token is passed on standard input, not on the command line"
else
  not_ok "AC-7 the token is passed on standard input, not on the command line"
fi
if grep -qx 'https://api.github.com/repos/o/r/actions/runners?per_page=100' "$work/args"; then
  ok "AC-7 it asks for this repository's runners"
else
  not_ok "AC-7 it asks for this repository's runners: $(cat "$work/args")"
fi

# AC-8: the workflows. Lines that are not comments.
code() { grep -v '^[[:space:]]*#' "$1"; }

if code "$wf"/*.yml | grep -q 'pull_request_target'; then
  not_ok "AC-8 no workflow uses pull_request_target"
else
  ok "AC-8 no workflow uses pull_request_target"
fi

# Only the two jobs read the picker's answer, each its own, and nothing else names the runner.
readers=$(awk '/^  [a-z0-9_-]+:$/ { job = $1; sub(/:$/, "", job) }
  /^[[:space:]]*#/ { next }
  { while (match($0, /needs\.mac-runner\.outputs\.[a-z_]+/)) { print job "=" substr($0, RSTART + 25, RLENGTH - 25); $0 = substr($0, RSTART + RLENGTH) } }' "$wf/ci.yml" | sort -u | tr '\n' ' ')
if [ "$readers" = "rust-macos=rust swift-macos=swift " ]; then
  ok "AC-8 only rust-macos and swift-macos read the picker's answer, each its own"
else
  not_ok "AC-8 only rust-macos and swift-macos read the picker's answer, each its own: '$readers'"
fi
named=$(for f in "$wf"/*.yml; do code "$f" | grep -qE 'self-hosted|hyperme-mac' && basename "$f"; done | tr '\n' ' ')
if [ "$named" = "ci.yml " ]; then
  ok "AC-8 no other workflow names the self-hosted runner"
else
  not_ok "AC-8 no other workflow names the self-hosted runner: '$named'"
fi
# In ci.yml the runner's label appears, outside comments, only in the picker job, which checks
# its own script's answer: no job names the owner's Mac in its runs-on.
outside=$(awk '/^  [a-z0-9_-]+:$/ { job = $1; sub(/:$/, "", job) }
  /^[[:space:]]*#/ { next }
  /self-hosted|hyperme-mac/ && job != "mac-runner" { print job }' "$wf/ci.yml" | sort -u | tr '\n' ' ')
if [ -z "$outside" ]; then
  ok "AC-8 ci.yml names the self-hosted runner only in the picker job"
else
  not_ok "AC-8 ci.yml names the self-hosted runner only in the picker job: '$outside'"
fi

# Both jobs' runs-on keeps the fork guard in the workflow itself, with the hosted fallback.
for job in rust-macos swift-macos; do
  guard="runs-on: \${{ (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository) && fromJSON(needs.mac-runner.outputs.${job%-macos}) || 'macos-26' }}"
  line=$(awk -v j="  $job:" '$0 == j { s = 1; next } s && /^  [a-z0-9_-]+:$/ { exit } s && /^    runs-on:/ { sub(/^ +/, ""); print }' "$wf/ci.yml")
  if [ "$line" = "$guard" ]; then
    ok "AC-8 $job keeps the fork guard and the hosted fallback in runs-on"
  else
    not_ok "AC-8 $job keeps the fork guard and the hosted fallback in runs-on: '$line'"
  fi
done

# The picker job reads only its own script, with no token left in the checkout.
pickjob=$(awk '$0 == "  mac-runner:" { s = 1; next } s && /^  [a-z0-9_-]+:$/ { exit } s' "$wf/ci.yml")
for want in 'sparse-checkout: scripts/ci-mac-runner.sh' 'persist-credentials: false' 'contents: read' 'MAC_RUNNER_TOKEN' 'vars.MAC_RUNNER_JOBS'; do
  if printf '%s\n' "$pickjob" | grep -qF -- "$want"; then
    ok "AC-7 the picker job has '$want'"
  else
    not_ok "AC-7 the picker job has '$want'"
  fi
done

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
