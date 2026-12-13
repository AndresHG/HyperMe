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
  cp "$repo"/scripts/test-*.sh "$repo/scripts/ci-runs-lib.sh" "$work/root/scripts/"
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

fresh
edit rerun-cancelled.yml 's/workflows: \[CI, End to end, Look, Rig build\]/workflows: [CI, End to end, Look]/'
fails "AC-4 a master Mac workflow left out of rerun-cancelled.yml" "rig-build.yml ('Rig build') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
sed 's/^RERUN_WORKFLOWS=.*/RERUN_WORKFLOWS="ci.yml e2e.yml rig-build.yml"/' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
fails "AC-4 a master Mac workflow left out of RERUN_WORKFLOWS" "pages-look.yml has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it"

fresh
edit master-report.yml 's/workflows: \[CI, /workflows: [CI, Gone, /'
fails "AC-4 master-report.yml following a workflow that does not exist" "master-report.yml follows 'Gone', which no workflow is named"

fresh
printf '#!/bin/sh\necho ok\n' > "$work/root/scripts/test-new-thing.sh"
fails "AC-4 a test script run by no workflow" "scripts/test-new-thing.sh is run by no workflow"

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
