#!/bin/sh
# Tests scripts/ci-wiring.sh (issue 977 AC-4) on throwaway copies of the workflows and scripts:
# the files as committed pass, and each way of leaving something out fails with its own line.
# The costly failure is a guard that passes while a master workflow's red run, or a test
# script, reaches nobody.
#
#   sh scripts/test-ci-wiring.sh
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

fresh() {
  rm -rf "${work:?}/root"
  mkdir -p "$work/root/.github" "$work/root/scripts"
  cp -R "$repo/.github/workflows" "$work/root/.github/workflows"
  cp "$repo"/scripts/test-*.sh "$repo/scripts/ci-runs-lib.sh" "$repo/scripts/nightly-jobs.txt" "$work/root/scripts/"
}
# fails <case> <line it must print>
fails() {
  if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then
    not_ok "$1 (passed)"
  elif printf '%s\n' "$out" | grep -qF -- "$2"; then
    ok "$1"
  else
    not_ok "$1 (no line '$2' in: $out)"
  fi
}
W="$work/root/.github/workflows"
edit() { sed "$2" "$W/$1" > "$W/$1.new" && mv "$W/$1.new" "$W/$1"; }

fresh
if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "AC-4 the files as committed pass"; else not_ok "AC-4 the files as committed pass: $out"; fi

fresh
edit master-report.yml 's/workflows: \[CI, End to end, Gates, Look, Rig build, Security\]/workflows: [CI, End to end, Gates, Rig build, Security]/'
fails "AC-4 a master workflow left out of master-report.yml" "pages-look.yml ('Look') runs on push to master but master-report.yml does not follow it"

fresh
cat > "$W/new-check.yml" <<'EOF'
name: New check
on:
  pull_request:
  push:
    branches: [master]
jobs:
  a:
    runs-on: ubuntu-latest
    steps:
      - run: true
EOF
fails "AC-4 a new workflow on push to master is caught" "new-check.yml ('New check') runs on push to master but master-report.yml does not follow it"

fresh
cat > "$W/branch-only.yml" <<'EOF'
name: Branch only
on:
  push:
    branches: ["idle-bisect/**"]
jobs:
  a:
    runs-on: macos-26
    steps:
      - run: true
EOF
if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "AC-4 a push to other branches is not master's"; else not_ok "AC-4 a push to other branches is not master's: $out"; fi

# Every way a workflow can say it runs on push to master is read; one it cannot read counts as
# master's (review of PR 981, finding 3).
n=0
for on in '  push:\n    branches:\n      - master' "  push:\n    branches: ['master']" '  push:\n    branches: ["master", "release/**"]' \
  '  push:' '  push:\n    branches-ignore: [wip]' '  push:\n    branches: ["**"]' 'ON-INLINE'; do
  n=$((n + 1))
  fresh
  if [ "$on" = ON-INLINE ]; then
    printf 'name: Shape %s\non: [push, pull_request]\njobs:\n  a:\n    runs-on: ubuntu-latest\n' "$n" > "$W/shape.yml"
  else
    printf 'name: Shape %s\non:\n%b\njobs:\n  a:\n    runs-on: ubuntu-latest\n' "$n" "$on" > "$W/shape.yml"
  fi
  fails "AC-4 a push to master written as shape $n is read" "shape.yml ('Shape $n') runs on push to master but master-report.yml does not follow it"
done
fresh
printf 'name: Tags\non:\n  push:\n    tags: ["v*"]\njobs:\n  a:\n    runs-on: macos-26\n' > "$W/tags.yml"
if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "AC-4 a push of tags only is not master's"; else not_ok "AC-4 a push of tags only is not master's: $out"; fi

# A macOS job is found however runs-on names it (review of PR 981, finding 6).
fresh
cat > "$W/matrix.yml" <<'EOF'
name: Matrix
on:
  push:
    branches: [master]
jobs:
  a:
    strategy:
      matrix:
        os: [ubuntu-latest, macos-26]
    runs-on: ${{ matrix.os }}
    steps:
      - run: true
EOF
edit master-report.yml 's/workflows: \[CI, /workflows: [CI, Matrix, /'
fails "AC-4 a macOS job in a matrix is found" "matrix.yml ('Matrix') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
edit rerun-cancelled.yml 's/, Rig build\]/]/'
fails "AC-4 a master Mac workflow left out of rerun-cancelled.yml" "rig-build.yml ('Rig build') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
sed 's/^RERUN_WORKFLOWS=.*/RERUN_WORKFLOWS="ci.yml e2e.yml rig-build.yml"/' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
fails "AC-4 a master Mac workflow left out of RERUN_WORKFLOWS" "pages-look.yml has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it"

# A scheduled run is a run of master too (GitHub runs it on the default branch): the nightly App
# start was cancelled with no runner on 14 December 2026 and nothing re-ran it.
fresh
sed 's/^RERUN_WORKFLOWS=.*/RERUN_WORKFLOWS="ci.yml e2e.yml live.yml pages-look.yml rig-build.yml"/' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
fails "a nightly Mac workflow left out of RERUN_WORKFLOWS" "app-start.yml has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it"

fresh
edit rerun-cancelled.yml 's/App start, //'
fails "a nightly Mac workflow left out of rerun-cancelled.yml" "app-start.yml ('App start') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
printf 'name: Night\non:\n  schedule:\n    - cron: "0 4 * * *"\njobs:\n  a:\n    runs-on: ubuntu-latest\n' > "$W/night.yml"
fails "a scheduled workflow no report follows" "night.yml ('Night') runs on a schedule on master but neither master-report.yml nor scripts/nightly-jobs.txt follows it"

fresh
printf 'name: Night\non: schedule\njobs:\n  a:\n    runs-on: ubuntu-latest\n' > "$W/night.yml"
fails "a schedule written inline is read" "night.yml ('Night') runs on a schedule on master but neither master-report.yml nor scripts/nightly-jobs.txt follows it"

fresh
printf 'name: Night\non:\n  schedule:\n    - cron: "0 4 * * *"\njobs:\n  a:\n    runs-on: macos-26\n' > "$W/night.yml"
printf 'night.yml Night is red\n' >> "$work/root/scripts/nightly-jobs.txt"
fails "a nightly in nightly-jobs.txt with a Mac job still needs the re-run" "night.yml ('Night') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
edit master-report.yml 's/workflows: \[CI, /workflows: [CI, Gone, /'
fails "AC-4 master-report.yml following a workflow that does not exist" "master-report.yml follows 'Gone', which no workflow is named"

fresh
printf '#!/bin/sh\necho ok\n' > "$work/root/scripts/test-new-thing.sh"
fails "AC-4 a test script run by no workflow" "scripts/test-new-thing.sh is run by no workflow"

# A test script named only in a comment is not run (review of PR 981, finding 5).
fresh
printf '#!/bin/sh\necho ok\n' > "$work/root/scripts/test-new-thing.sh"
printf '      # TODO: sh scripts/test-new-thing.sh\n' >> "$W/ci.yml"
fails "AC-4 a test script named only in a comment is not run" "scripts/test-new-thing.sh is run by no workflow"

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
