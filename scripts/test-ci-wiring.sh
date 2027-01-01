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
  cp -R "$repo/.github/actions" "$work/root/.github/actions"
  cp "$repo"/scripts/test-*.sh "$repo/scripts/ci-runs-lib.sh" "$repo/scripts/nightly-jobs.txt" "$repo/scripts/rig-e2e-lib.sh" "$work/root/scripts/"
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
edit rerun-cancelled.yml 's/, Rig build,/,/'
fails "AC-4 a master Mac workflow left out of rerun-cancelled.yml" "rig-build.yml ('Rig build') has a macOS job but rerun-cancelled.yml does not follow it"

fresh
sed 's/^RERUN_WORKFLOWS=.*/RERUN_WORKFLOWS="ci.yml e2e.yml rig-build.yml"/' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
fails "AC-4 a master Mac workflow left out of RERUN_WORKFLOWS" "pages-look.yml has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it"

# A scheduled run is a run of master too (GitHub runs it on the default branch): the nightly App
# start was cancelled with no runner on 14 December 2026 and nothing re-ran it.
fresh
# A Mac workflow only pull requests start: run 51057248426 lost its runner and was not re-run.
fresh
edit rerun-cancelled.yml 's/, Update test//'
fails "a pull request's Mac workflow left out of rerun-cancelled.yml" "update-test.yml ('Update test') has a macOS job but rerun-cancelled.yml does not follow it"
fresh
sed 's/^\(RERUN_WORKFLOWS=.*\) update-test.yml/\1/' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
fails "a pull request's Mac workflow left out of RERUN_WORKFLOWS" "update-test.yml has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it"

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

# Issue 1240: a pull request in draft starts no Mac job, and marking it ready starts them.
passes() {
  if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "$1"; else not_ok "$1: $out"; fi
}
draft_if='github.event.pull_request.draft != true'
types='types: [opened, synchronize, reopened, ready_for_review]'
# AC-1 and AC-3: each of the seven workflows as committed, with one part taken out.
for f in ci e2e pages-look rig-build release-rehearsal update-test upgrade-fixtures; do
  fresh
  edit $f.yml '/^    types: \[opened, /d'
  fails "1240 AC-3 $f.yml without ready_for_review" "$f.yml starts a Mac for a pull request but does not run on 'ready_for_review'"
done
for f in e2e:e2e pages-look:pages-look pages-look:bubble-references rig-build:rig release-rehearsal:rehearse update-test:update upgrade-fixtures:make; do
  fresh
  awk -v job="  ${f#*:}:" -v c="$draft_if" '$0 == job { j = 1; print; next } /^  [a-z]/ { j = 0 }
    j && /^    if:/ && index($0, c) { next } { print }' "$W/${f%:*}.yml" > "$work/w" && mv "$work/w" "$W/${f%:*}.yml"
  fails "1240 AC-1 ${f%:*}.yml: the job ${f#*:} without the draft condition" "${f%:*}.yml: a draft would start the Mac job '${f#*:}'"
done
# `!cancelled()` runs a job although the one it needs was skipped, so needing `rehearse` is not enough.
fresh
edit release-rehearsal.yml 's/!cancelled() && github.event.pull_request.draft != true/!cancelled()/'
fails "1240 AC-1 release-rehearsal.yml: the job update on !cancelled() alone" "release-rehearsal.yml: a draft would start the Mac job 'update'"
for j in rust-macos swift-macos app-start; do
  fresh
  awk -v job="  $j:" '$0 == job { j = 1; print; next } /^  [a-z]/ { j = 0 }
    j && /^    if:/ { sub(/ && needs.plan.outputs.mac == .true./, "") } { print }' "$W/ci.yml" > "$work/w" && mv "$work/w" "$W/ci.yml"
  fails "1240 AC-1 ci.yml: the job $j without the plan's Mac answer" "ci.yml: a draft would start the Mac job '$j'"
done
# AC-6: moving back to draft is no trigger: a run it started would cancel the one under way.
fresh
edit e2e.yml 's/ready_for_review\]/ready_for_review, converted_to_draft]/'
fails "1240 AC-6 converted_to_draft as a trigger" "e2e.yml runs on 'converted_to_draft'"

# Issue 1496, AC-4: e2e.yml has one Mac job for each half scripts/rig-e2e-lib.sh lists.
fresh
edit e2e.yml 's/half: \[1, 2, 3, 4, 5\]/half: [1, 2, 3, 4]/'
fails "1496 AC-4 a half that no job runs" "e2e.yml runs the halves '1 2 3 4', not '1 2 3 4 5' (halves in scripts/rig-e2e-lib.sh)"
fresh
sed 's/^halves="1 2 3 4 5"/halves="1 2 3 4 5 6"/' "$work/root/scripts/rig-e2e-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/rig-e2e-lib.sh"
fails "1496 AC-4 a sixth half without its job" "e2e.yml runs the halves '1 2 3 4 5', not '1 2 3 4 5 6' (halves in scripts/rig-e2e-lib.sh)"
fresh
rm "$work/root/scripts/rig-e2e-lib.sh"
fails "1496 AC-4 halves that cannot be read" "e2e.yml runs the halves '1 2 3 4 5', not ''"

# shape <types line or empty> <job text>: a new workflow for pull requests.
shape() {
  fresh
  { printf 'name: Shape\non:\n  pull_request:\n'; [ -z "$1" ] || printf '    %s\n' "$1"; printf 'jobs:\n'; printf '%b' "$2"; } > "$W/shape.yml"
  # Followed by the re-run, so that a guarded Mac job leaves no other gap.
  edit rerun-cancelled.yml 's/workflows: \[/workflows: [Shape, /'
  sed 's/^RERUN_WORKFLOWS="/&shape.yml /' "$work/root/scripts/ci-runs-lib.sh" > "$work/lib" && mv "$work/lib" "$work/root/scripts/ci-runs-lib.sh"
}
mac='    runs-on: macos-26\n    steps:\n      - run: true\n'
would="shape.yml: a draft would start the Mac job 'a'"
shape "" "  a:\n$mac"
fails "1240 AC-7 a new Mac workflow with the default types" "shape.yml starts a Mac for a pull request but does not run on 'ready_for_review'"
shape "types: [ready_for_review]" "  a:\n    if: $draft_if\n$mac"
fails "1240 AC-7 ready_for_review alone drops the pushes" "shape.yml starts a Mac for a pull request but does not run on 'synchronize'"
shape "$types" "  a:\n$mac"
fails "1240 AC-7 a new Mac job without the condition" "$would"
shape "$types" "  a:\n    if: $draft_if || github.event.action == 'opened'\n$mac"
fails "1240 AC-7 a condition an 'or' gets round" "$would"
shape "$types" "  a:\n    # if: $draft_if\n$mac"
fails "1240 AC-7 the condition only in a comment" "$would"
shape "$types" "  a:\n    runs-on: ubuntu-latest\n    steps:\n      - if: $draft_if\n        run: true\n  b:\n    needs: a\n$mac"
fails "1240 AC-7 a condition on a step is not the job's" "shape.yml: a draft would start the Mac job 'b'"
shape "$types" "  a:\n    strategy:\n      matrix:\n        os: [ubuntu-latest, macos-26]\n    runs-on: \${{ matrix.os }}\n"
fails "1240 AC-7 a Mac named in a matrix" "$would"
shape "$types" "  a:\n    runs-on: [self-hosted, hyperme-mac]\n"
fails "1240 AC-7 the owner's Mac" "$would"
shape "$types" "  a:\n    uses: ./.github/workflows/app-start.yml\n"
fails "1240 AC-7 a called workflow with a Mac job" "$would"
shape "$types" "  a:\n    if: $draft_if\n$mac  b:\n    needs: a\n    if: \${{ !cancelled() }}\n$mac"
fails "1240 AC-7 a job that runs after a skipped one" "shape.yml: a draft would start the Mac job 'b'"
shape "$types" "  a:\n    if: $draft_if\n$mac  b:\n    needs: [a]\n    if: needs.a.outputs.x == 'true'\n$mac"
passes "1240 AC-7 a job that needs a guarded one is skipped with it"
shape "$types" "  a:\n    if: >-\n      $draft_if &&\n      github.actor != 'x'\n$mac"
passes "1240 AC-7 the condition over several lines"
shape "$types" "  a:\n    if: \${{ $draft_if }}\n$mac"
passes "1240 AC-7 the condition in an expression"
shape "" "  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo macos-26\n"
passes "1240 AC-7 a Linux job that prints a Mac's name"
# Review of #1240: what it cannot read as Linux is a Mac job, and a trigger it cannot read is a gap.
# job_is_mac <name> <the job's lines>
job_is_mac() {
  shape "$types" "  a:\n$2"
  fails "1240 AC-7 $1" "$would"
}
# shellcheck disable=SC2016 # the workflow's own text
job_is_mac "a Mac version from a matrix" '    strategy:\n      matrix:\n        v: [15, 26]\n    runs-on: macos-${{ matrix.v }}\n'
job_is_mac "a quoted call" '    uses: "./.github/workflows/app-start.yml"\n'
# shellcheck disable=SC2016 # the workflow's own text
job_is_mac "a runner another job picks" '    runs-on: ${{ fromJSON(needs.p.outputs.r) }}\n'
job_is_mac "a YAML alias" '    env: {R: &mac macos-26}\n    runs-on: *mac\n'
job_is_mac "a runner group" '    runs-on:\n      group: macs\n'
fresh
printf 'name: Middle\non:\n  workflow_call:\njobs:\n  m:\n    uses: ./.github/workflows/app-start.yml\n' > "$W/middle.yml"
{ printf 'name: Shape\non:\n  pull_request:\n    %s\njobs:\n  a:\n    uses: ./.github/workflows/middle.yml\n' "$types"; } > "$W/shape.yml"
fails "1240 AC-7 a call through a middle workflow" "$would"
# trigger <name> <on block> <line it must print>
trigger() {
  fresh
  printf 'name: Shape\n%b\njobs:\n  a:\n    runs-on: macos-26\n' "$2" > "$W/shape.yml"
  fails "1240 AC-7 $1" "$3"
}
unready="shape.yml starts a Mac for a pull request but does not run on 'ready_for_review'"
unread="shape.yml: cannot read"
trigger "triggers in an indented list" 'on:\n  - push\n  - pull_request' "$unready"
trigger "triggers in a list that is not indented" 'on:\n- pull_request' "$unready"
trigger "a quoted on" '"on":\n  pull_request:' "$unready"
trigger "Windows line ends" 'on:\r\n  pull_request:\r' "$unready"
trigger "a pull_request key at another depth" 'on:\n    pull_request:' "$unready"
trigger "pull_request_target" 'on:\n  pull_request_target:' "$unread"
fresh
printf 'name: Shape\non:\n  pull_request:\njobs:\n    a:\n        runs-on: macos-26\n' > "$W/shape.yml"
fails "1240 AC-7 jobs at another depth" "$would"
fresh
printf 'name: Shape\non:\n  pull_request:\n' > "$W/shape.yaml"
fails "1240 AC-7 a .yaml file, which no check here reads" "shape.yaml: name it .yml"
# Second review of #1240: layouts a formatter or a person writes, which patterns let through.
trigger "a trigger list over several lines" 'on: [\n  workflow_dispatch,\n  pull_request,\n]' "$unready"
trigger "a trigger list that starts on the key's line" 'on: [workflow_dispatch,\n  pull_request]' "$unready"
trigger "a trigger list under its key" 'on:\n  [workflow_dispatch, pull_request]' "$unready"
trigger "a trigger map under its key" 'on:\n  {workflow_dispatch: , pull_request: }' "$unready"
trigger "a trigger map over several lines" 'on: {\n  pull_request: {}\n}' "$unready"
trigger "a trigger map with an anchor" 'on: &t\n  pull_request:' "$unready"
trigger "types over several lines" 'on:\n  pull_request:\n    types: [labeled,\n      opened, synchronize]' "$unready"
trigger "types from an alias" 'on:\n  workflow_dispatch:\n    inputs: {a: {type: choice, options: &x [opened, synchronize]}}\n  pull_request:\n    types: *x' "$unready"
# shellcheck disable=SC2016 # the workflow's own text
trigger "types from an expression" 'on:\n  pull_request:\n    types: ["${{ vars.T }}"]' "$unread"
trigger "a file that is not YAML" 'on: [pull_request' "$unread"
# A status function removes the skip that comes with a needed job; names are read in any case.
# shellcheck disable=SC2016 # the workflow's own text
for c in "success() || github.event_name == 'pull_request'" 'Always()' '${{ !Cancelled() }}' 'always ()'; do
  shape "$types" "  a:\n    if: $draft_if\n$mac  b:\n    needs: a\n    if: $c\n$mac"
  fails "1240 AC-7 a job that needs a guarded one, on $c" "shape.yml: a draft would start the Mac job 'b'"
done
# called <name> <the called workflow's job>: an unguarded call to a workflow whose Mac is written so.
called() {
  shape "$types" "  a:\n    uses: ./.github/workflows/called.yml\n"
  printf 'name: Called\non:\n  workflow_call:\njobs:\n%b' "$2" > "$W/called.yml"
  fails "1240 AC-7 a call to $1" "$would"
}
called "a quoted runs-on" '  m:\n    "runs-on": macos-26\n'
called "a job in one line" '  m: {runs-on: macos-26, steps: [{run: "true"}]}\n'
called "a space before the colon" '  m:\n    runs-on : macos-26\n'
called "one Mac job beside a Linux one" '  l:\n    runs-on: ubuntu-latest\n  m:\n    runs-on: macos-26\n'
shape "$types" "  a:\n    uses: ./.github/workflows/called.yml\n"
printf 'name: Called\non:\n  workflow_call:\njobs:\n  l:\n    runs-on: ubuntu-latest\n' > "$W/called.yml"
passes "1240 AC-7 a call to a workflow on Linux only"
# An 'or' between texts that hold parentheses is still an 'or'.
shape "$types" "  a:\n    if: startsWith(github.head_ref, '(') || contains(github.head_ref, ')') && $draft_if\n$mac"
fails "1240 AC-7 an 'or' behind parentheses in texts" "$would"
# shellcheck disable=SC2016 # the workflow's own text
shape "$types" "  a:\n    if: \${{ $draft_if }} x\n$mac"
fails "1240 AC-7 text outside the expression" "$would"
# Without Ruby or jq the check stops; it does not pass.
for tool in ruby jq; do
  fresh
  mkdir -p "$work/no-$tool"
  printf '#!/bin/sh\nexit 127\n' > "$work/no-$tool/$tool"
  chmod +x "$work/no-$tool/$tool"
  PATH="$work/no-$tool:$PATH"; export PATH
  fails "1240 AC-7 $tool failing is not a pass" "the workflows could not be read"
  PATH=${PATH#*:}
done
# AC-4: a label starts a Mac on a draft, as today.
shape "types: [labeled]" "  a:\n    if: github.event.label.name == 'x'\n$mac"
passes "1240 AC-4 a workflow started by a label only"
if grep -q "$draft_if" "$repo/.github/workflows/approve-images.yml" "$repo/.github/workflows/idle-check.yml" "$repo/.github/workflows/idle-compare.yml" \
  "$repo/.github/workflows/live.yml" "$repo/.github/workflows/mutants.yml"; then
  not_ok "1240 AC-4 the workflows started by a label or by hand do not read the draft state"
else
  ok "1240 AC-4 the workflows started by a label or by hand do not read the draft state"
fi

# AC-1 and AC-5: CI's plan answers `mac` for every Mac job of ci.yml. Its own step is run here.
awk '/^      - id: mac$/ { s = 1; next } s && /^      - |^  [a-z]/ { exit }
  s && /^        run: \|/ { r = 1; next } s && r { sub(/^          /, ""); print }' "$repo/.github/workflows/ci.yml" > "$work/mac.sh"
# plan_mac <name> <want> <event> <draft> <private>
plan_mac() {
  : > "$work/out"
  EVENT=$3 DRAFT=$4 PRIVATE=$5 GITHUB_OUTPUT="$work/out" bash -e "$work/mac.sh" > /dev/null
  if [ "$(cat "$work/out")" = "mac=$2" ]; then ok "1240 $1"; else not_ok "1240 $1 (got '$(cat "$work/out")', not 'mac=$2')"; fi
}
plan_mac "AC-1 the plan: a draft starts no Mac job" false pull_request true false
plan_mac "AC-5 the plan: a ready pull request starts them" true pull_request false false
plan_mac "AC-5 the plan: a push to master starts them" true push "" false
plan_mac "AC-5 the plan: a run by hand starts them" true workflow_dispatch "" false
plan_mac "AC-5 the plan: a private repository's pull request, as before" false pull_request false true
# shellcheck disable=SC2016 # the workflow's own text
if awk '/^      - id: mac$/ { s = 1; next } s && /^      - |^  [a-z]/ { exit } s' "$repo/.github/workflows/ci.yml" \
  | grep -qxF '          DRAFT: ${{ github.event.pull_request.draft }}'; then
  ok "1240 AC-1 the plan reads the draft state from the event"
else
  not_ok "1240 AC-1 the plan reads the draft state from the event"
fi

# Issue 1336 AC-1: every workflow installs the one Rust version scripts/ci-wiring.sh names. The
# costly failure is a job on another version, or on the newest one, that nothing points at.
rust=$(sed -n 's/^rust=//p' "$repo/scripts/ci-wiring.sh")
if printf '%s\n' "$rust" | grep -qxE '[0-9]+\.[0-9]+\.[0-9]+'; then
  ok "1336 AC-1 the version is one exact number"
else
  not_ok "1336 AC-1 the version is one exact number (got '$rust')"
fi
raise="raise it in a pull request of its own"
for ref in stable nightly 1.0.0 "${rust%.*}" master; do
  fresh
  edit mutants.yml "s|dtolnay/rust-toolchain@.*|dtolnay/rust-toolchain@$ref|"
  fails "1336 AC-1 a workflow on '$ref'" "mutants.yml installs Rust with 'dtolnay/rust-toolchain@$ref', not dtolnay/rust-toolchain@$rust"
done
fails "1336 AC-2 the failure says how the version is raised" "$raise"
# rust_step <case> <the step's YAML, \n between lines> <words of the gap>
rust_step() {
  fresh
  printf 'name: New rust\non: workflow_dispatch\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n%b' "$2" > "$W/new-rust.yml"
  if [ -n "$3" ]; then fails "1336 AC-1 $1" "new-rust.yml $3"
  elif out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "1336 AC-1 $1"
  else not_ok "1336 AC-1 $1: $out"; fi
}
rust_step "a new workflow on stable" "      - uses: dtolnay/rust-toolchain@stable\n" "installs Rust with 'dtolnay/rust-toolchain@stable'"
rust_step "the same in quotes, under a step's name" "      - name: Rust\n        uses: 'dtolnay/rust-toolchain@stable'\n" "installs Rust with 'dtolnay/rust-toolchain@stable'"
rust_step "another action that installs Rust" "      - uses: actions-rust-lang/setup-rust-toolchain@v1\n" "installs Rust with 'actions-rust-lang/setup-rust-toolchain@v1'"
rust_step "the version, with a toolchain input beside it" "      - uses: dtolnay/rust-toolchain@$rust\n        with:\n          toolchain: stable\n" "gives dtolnay/rust-toolchain a toolchain of its own"
rust_step "rustup in a command" "      - run: |\n          true\n          rustup toolchain install nightly\n" "chooses a Rust of its own: rustup toolchain install nightly"
rust_step "rustup update" "      - run: rustup update\n" "chooses a Rust of its own: rustup update"
rust_step "cargo +nightly" "      - run: cargo +nightly test\n" "chooses a Rust of its own: cargo +nightly test"
rust_step "RUSTUP_TOOLCHAIN in env" "      - run: cargo test\n        env:\n          RUSTUP_TOOLCHAIN: beta\n" "chooses a Rust of its own: RUSTUP_TOOLCHAIN"
rust_step "the version, a component, a comment and the build cache pass" "      - uses: dtolnay/rust-toolchain@$rust\n        with:\n          components: clippy\n      - uses: Swatinem/rust-cache@v2\n      - run: |\n          # not rustup update\n          rustup component add llvm-tools\n" ""
fresh
printf '    - uses: dtolnay/rust-toolchain@stable\n' >> "$work/root/.github/actions/swift-bubble/action.yml"
fails "1336 AC-1 an action of this repository on stable" "swift-bubble/action.yml installs Rust with 'dtolnay/rust-toolchain@stable'"
for file in rust-toolchain.toml rust-toolchain spikes/one/rust-toolchain.toml app/src-tauri/rust-toolchain.toml rig/probe/mic/rust-toolchain; do
  fresh
  mkdir -p "$work/root/$(dirname "$file")"
  : > "$work/root/$file"
  fails "1336 AC-1 a $file, which cargo would follow instead" "$file would choose the Rust version instead of the workflows"
done
fresh
for dir in target/package/one app/web/node_modules/one .claude/worktrees/one; do
  mkdir -p "$work/root/$dir"
  : > "$work/root/$dir/rust-toolchain.toml"
done
if out=$(sh "$repo/scripts/ci-wiring.sh" --root "$work/root" 2>&1); then ok "1336 AC-1 build output, packages and other worktrees are not read"; else not_ok "1336 AC-1 build output, packages and other worktrees are not read: $out"; fi
if awk '/package-ecosystem: github-actions/ { on = 1 } on' "$repo/.github/dependabot.yml" | grep -qF 'dependency-name: dtolnay/rust-toolchain'; then
  ok "1336 AC-2 Dependabot does not raise the version"
else
  not_ok "1336 AC-2 Dependabot does not raise the version"
fi

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
