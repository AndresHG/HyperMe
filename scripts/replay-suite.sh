#!/bin/sh
# Spec 671 AC-5 (issue 702): the replay suite runs in under 10 s. The suite is the replay
# microphone's own tests (`hyperme-platform`'s `microphone::replay` and `microphone::clips`) and
# the engine-level replay tests of `hyperme-quality` (`tests/replay.rs`, module `mic`). They run
# on a made-up clock, so a slow suite means a real wait or a real thread crept in.
#
# The time is taken after the build, around one nextest run, so it also counts nextest listing
# the workspace's tests: stricter than the tests alone. A filter that finds no test fails.
#
#   sh scripts/replay-suite.sh
set -eu

budget_ms=10000
filter='(package(hyperme-platform) & test(/^microphone::(replay|clips)::/))'
filter="$filter"' | (binary_id(hyperme-quality::replay) & test(/^mic::/))'

now_ms() {
  perl -MTime::HiRes=time -e 'printf "%d\n", time * 1000'
}

# Built already by the job's test step; this only makes sure nothing is left to build.
cargo nextest run --locked --no-run

start=$(now_ms)
cargo nextest run --locked --no-tests=fail -E "$filter"
elapsed=$(($(now_ms) - start))

if [ "$elapsed" -ge "$budget_ms" ]; then
  echo "The replay suite took $elapsed ms; the budget is $budget_ms ms (spec 671, AC-5)." >&2
  exit 1
fi
echo "The replay suite ran in $elapsed ms (budget $budget_ms ms)."
