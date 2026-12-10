#!/bin/sh
# Spec 671 AC-5 (issue 702): the replay suite runs in under 10 s. The suite is the replay
# microphone's own tests (`hyperme-platform`'s `microphone::replay`) and the engine-level replay
# tests of `hyperme-quality` (`tests/replay.rs`, module `mic`), and the harness's own replay
# through a late input (`src/replay.rs`, `replay::tests`, spec 671 AC-10). They run on a made-up
# clock, so a
# slow suite means a real wait or a real thread crept in. The checks of the measure itself
# (`microphone::clips`, sweeps that spend real CPU) run in the blocking test step, not here.
#
# Each part must find tests after the quarantine list (.config/quarantine.txt, issue 679) is
# applied, as in the blocking test step, so a renamed or fully quarantined module fails the job. The time is
# taken after the build, around one nextest run, so it also counts nextest listing the
# workspace's tests: stricter than the tests alone.
#
#   sh scripts/replay-suite.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
budget_ms=10000
platform='package(hyperme-platform) & test(/^microphone::replay::/)'
engine='binary_id(hyperme-quality::replay) & test(/^mic::/)'
harness='binary_id(hyperme-quality) & test(/^replay::tests::/)'
case "$(uname -s)" in Darwin) os=macos ;; *) os=linux ;; esac
exclude=$(sh "$root/scripts/ci-quarantine.sh" exclude "$os")
kept() {
  if [ -n "$exclude" ]; then echo "($1) & not ($exclude)"; else echo "$1"; fi
}
filter=$(kept "($platform) | ($engine) | ($harness)")

now_ms() {
  perl -MTime::HiRes=time -e 'printf "%d\n", time * 1000'
}

# Built already by the job's test step; this only makes sure nothing is left to build.
cargo nextest run --locked --no-run

for half in "$platform" "$engine" "$harness"; do
  list=$(cargo nextest list --locked --message-format oneline -E "$(kept "$half")")
  n=$(printf '%s\n' "$list" | grep -c . || true)
  [ "$n" -gt 0 ] || { echo "No replay test matches: $half" >&2; exit 1; }
done

start=$(now_ms)
cargo nextest run --locked --no-tests=fail -E "$filter"
elapsed=$(($(now_ms) - start))

if [ "$elapsed" -ge "$budget_ms" ]; then
  echo "The replay suite took $elapsed ms; the budget is $budget_ms ms (spec 671, AC-5)." >&2
  exit 1
fi
echo "The replay suite ran in $elapsed ms (budget $budget_ms ms)."
