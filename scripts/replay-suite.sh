#!/bin/sh
# Spec 671 AC-5 (issue 702): the replay suite runs in under 10 s. The suite is the replay
# microphone's own tests (`hyperme-platform`'s `microphone::replay` and `microphone::clips`) and
# the engine-level replay tests of `hyperme-quality` (`tests/replay.rs`, module `mic`). They run
# on a made-up clock, so a slow suite means a real wait or a real thread crept in.
#
# Each half must find tests, so a renamed module cannot drop it silently. Tests on the quarantine
# list (.config/quarantine.txt, issue 679) are left out, as in the blocking test step. The time is
# taken after the build, around one nextest run, so it also counts nextest listing the
# workspace's tests: stricter than the tests alone.
#
#   sh scripts/replay-suite.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
budget_ms=10000
platform='package(hyperme-platform) & test(/^microphone::(replay|clips)::/)'
engine='binary_id(hyperme-quality::replay) & test(/^mic::/)'
case "$(uname -s)" in Darwin) os=macos ;; *) os=linux ;; esac
exclude=$(sh "$root/scripts/ci-quarantine.sh" exclude "$os")
filter="($platform) | ($engine)"
[ -n "$exclude" ] && filter="($filter) & not ($exclude)"

now_ms() {
  perl -MTime::HiRes=time -e 'printf "%d\n", time * 1000'
}

# Built already by the job's test step; this only makes sure nothing is left to build.
cargo nextest run --locked --no-run

for half in "$platform" "$engine"; do
  list=$(cargo nextest list --locked --message-format oneline -E "$half")
  n=$(printf '%s\n' "$list" | grep -c . || true)
  [ "$n" -gt 0 ] || { echo "No replay test matches: $half" >&2; exit 1; }
done

start=$(now_ms)
cargo nextest run --locked --no-tests=warn -E "$filter"
elapsed=$(($(now_ms) - start))

if [ "$elapsed" -ge "$budget_ms" ]; then
  echo "The replay suite took $elapsed ms; the budget is $budget_ms ms (spec 671, AC-5)." >&2
  exit 1
fi
echo "The replay suite ran in $elapsed ms (budget $budget_ms ms)."
