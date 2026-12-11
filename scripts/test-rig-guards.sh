#!/bin/sh
# Spec 671 AC-27: everything that starts a rig build or posts input stops with a message and
# starts nothing unless it runs on a GitHub-hosted macOS runner. Each slice that adds such an
# entry point adds its case here (slice 6: the rig build given a scenario, scripts/rig-sealed.sh;
# slice 7: scripts/rig-e2e.sh; slice 8: scripts/rig-live.sh and the gesture helper).
#
# Every case runs the entry point with a clean environment (`env -i`), as on a person's Mac: once
# with no runner variables, once with the two variables exported but no runner image. On a hosted
# runner the login user is `runner`, so these runs still differ from a real one by the
# environment alone, which is what the guards read first.
#
#   RIG_BINARY=target/debug/hyperme sh scripts/test-rig-guards.sh
#
# RIG_BINARY is a build with `--features rig`. Without it the binary's cases are "not ok": a
# check that was expected and did not run counts as failed (R-8).
set -u

root=$(cd "$(dirname "$0")/.." && pwd -P)
failures=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# run_bounded <out> <cmd...>: runs the command for at most 20 s; prints its exit status, or
# "started" when it was still running (it got past its guard) and had to be stopped.
run_bounded() {
  out=$1
  shift
  "$@" > "$out" 2>&1 &
  pid=$!
  waited=0
  while kill -0 "$pid" 2> /dev/null; do
    if [ "$waited" -ge 200 ]; then
      kill -9 "$pid" 2> /dev/null
      wait "$pid" 2> /dev/null
      echo started
      return
    fi
    sleep 0.1
    waited=$((waited + 1))
  done
  wait "$pid"
  echo $?
}

# expect_refused <case> <made> <cmd...>: the command exits 2, says REFUSED, and <made> (a folder
# the command would make if it started) does not exist.
expect_refused() {
  name=$1 made=$2
  shift 2
  for env_set in none variables; do
    case $env_set in
      none) set -- env -i HOME="$scratch/home" PATH="$PATH" "$@" ;;
      variables) set -- env -i HOME="$scratch/home" PATH="$PATH" GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted "$@" ;;
    esac
    status=$(run_bounded "$scratch/out" "$@")
    said=$(head -c 300 "$scratch/out" | tr "\n" " ")
    if [ "$status" = 2 ] && [ ! -e "$made" ] && grep -q '^REFUSED' "$scratch/out"; then
      ok "$name ($env_set)"
    else
      not_ok "$name ($env_set): exit $status, made: $([ -e "$made" ] && echo yes || echo no), said: $said"
    fi
    rm -rf "$made"
    # Drop the env prefix again for the next round.
    case $env_set in
      none) shift 4 ;;
      variables) shift 6 ;;
    esac
  done
}

mkdir -p "$scratch/home"
cat > "$scratch/scenario.toml" << EOF
data_dir = "$scratch/rig/data"
logs_dir = "$scratch/rig/logs"
[speech]
transcript = "a made-up dictation"
[cleanup]
text = "A made-up dictation."
[[keys]]
at_ms = 1000
hold_ms = 1000
EOF

# Slice 6: the rig build given a scenario (rig.rs, `rig::begin`).
if [ -n "${RIG_BINARY:-}" ] && [ -x "${RIG_BINARY:-}" ]; then
  expect_refused "a rig build given a scenario refuses off a hosted runner and starts nothing" \
    "$scratch/rig" HYPERME_REQUIRE_TEST_COPY=1 HYPERME_RIG="$scratch/scenario.toml" "$RIG_BINARY"
else
  not_ok "a rig build given a scenario refuses off a hosted runner (not run: RIG_BINARY is not an executable rig build)"
fi

# Slice 6: the sealed run (scripts/rig-sealed.sh), which starts a rig build.
expect_refused "scripts/rig-sealed.sh refuses off a hosted runner and starts nothing" \
  "$scratch/sealed" sh "$root/scripts/rig-sealed.sh" "${RIG_BINARY:-$scratch/none}" "$scratch/sealed"

# Slice 7: the end-to-end run (scripts/rig-e2e.sh), which starts a rig build with its driver.
expect_refused "scripts/rig-e2e.sh refuses off a hosted runner and starts nothing" \
  "$scratch/e2e" bash "$root/scripts/rig-e2e.sh" "${RIG_BINARY:-$scratch/none}" "$scratch/e2e"

[ "$failures" -eq 0 ]
