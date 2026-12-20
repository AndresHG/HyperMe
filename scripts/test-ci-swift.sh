#!/bin/sh
# Tests scripts/ci-swift.sh, which lets a pull request that cannot change the native bubble's
# Swift package skip its Mac job (issue 708), and the workflow wiring around it. The costly
# mistake is a change that does affect the Swift tests read as one that does not, so a break
# merges with them unrun: most cases here must print `true`.
#
#   sh scripts/test-ci-swift.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
classify="$root/scripts/ci-swift.sh"
workflow="$root/.github/workflows/ci.yml"
package=crates/hyperme-platform/swift/HyperMeBubble
failures=0

fail() {
  echo "FAIL: $1" >&2
  failures=$((failures + 1))
}

# expect <true|false> <name> <path>...
expect() {
  want=$1 name=$2
  shift 2
  got=$(printf '%s\n' "$@" | sh "$classify")
  [ "$got" = "$want" ] || fail "$name: expected $want, got $got"
}

# AC-1: the package itself.
expect true "a Swift source" "$package/Sources/HyperMeBubble/Bubble.swift"
expect true "a Swift test" "$package/Tests/HyperMeBubbleTests/BubbleTests.swift"
expect true "a reference image" "$package/Tests/HyperReferences/bubble-done-96-dark.png"
expect true "the manifest" "$package/Package.swift"
expect true "the package's .gitignore" "$package/.gitignore"
expect true "a new package beside it" crates/hyperme-platform/swift/Other/Package.swift
expect true "the package with another case (a Mac checkout ignores case)" crates/hyperme-platform/Swift/HyperMeBubble/Tests/HyperMeBubbleTests/X.swift
expect true "a workflow with another case" .GitHub/workflows/ci.yml
expect true "a deleted package file, beside Rust" crates/hyperme-core/src/lib.rs "$package/Sources/HyperMeBubble/Old.swift"
# AC-1: the workflow and the scripts the plan and the gate run.
expect true "the CI workflow" .github/workflows/ci.yml
expect true "another workflow" .github/workflows/security.yml
expect true "a composite action" .github/actions/setup/action.yml
expect true "the gate's script" scripts/ci-gate.sh
expect true "the documentation rule" scripts/ci-docs-only.sh
expect true "this rule" scripts/ci-swift.sh
expect true "this rule's test" scripts/test-ci-swift.sh
expect true "the quarantine script" scripts/ci-quarantine.sh
# AC-1: how files are checked out (line endings and LFS change the reference images).
expect true "attributes at the root" .gitattributes
expect true "attributes in a folder" crates/hyperme-platform/.gitattributes
expect true "submodules" .gitmodules
expect true "LFS settings" .lfsconfig
# AC-1: fails safe.
expect true "a path git quoted" '"crates/hyperme-platform/swift/HyperMeBubble/caf\303\251.swift"'
expect true "a quoted path elsewhere" '"docs/caf\303\251.md"'

# AC-1: nothing the package reads.
expect false "Rust in the same crate" crates/hyperme-platform/src/lib.rs
expect false "the crate's build script" crates/hyperme-platform/build.rs
expect false "the crate's manifest" crates/hyperme-platform/Cargo.toml
expect false "a folder named like the package's" crates/hyperme-platform/swiftish/x.swift
expect false "a Swift file outside the package" scripts/check-corners.swift
expect false "pages" app/web/src/home/Home.svelte
expect false "the lockfile" Cargo.lock
expect false "another script" scripts/bundle-macos.sh
expect false "a document" docs/PRD.md
expect false "several unrelated paths" crates/hyperme-core/src/lib.rs app/web/package.json README.md

# AC-1: nothing to read is not proof.
got=$(: | sh "$classify")
[ "$got" = true ] || fail "an empty list: expected true, got $got"
got=$(printf '\n\n' | sh "$classify")
[ "$got" = true ] || fail "blank lines only: expected true, got $got"
got=$(printf 'Cargo.lock\n%s/Package.swift' "$package" | sh "$classify")
[ "$got" = true ] || fail "no final newline: expected true, got $got"

# AC-1: the package must read nothing outside its folder, or the rule above is wrong. The Swift
# job enforces it by testing a copy of the folder (AC-6); these catch the plain cases sooner.
# The manifest names no path, no local package and no flags that point elsewhere.
if grep -nE 'path:|\.package\(|unsafeFlags|\.\./' "$root/$package/Package.swift"; then
  fail "Package.swift names a path, a package or flags; scripts/ci-swift.sh must then list what it reads"
fi
# No Swift file climbs past the package folder from #filePath, or uses a `..` path. A file
# `depth` folders below the package may drop `depth + 1` components: its name, then its folders.
# swift_climbs: reads Swift file names relative to the package (NUL-ended) and prints a line for
# each file that climbs too far or uses `..`.
swift_climbs() {
  # shellcheck disable=SC2016  # the dollar signs are Perl's
  xargs -0 perl -0777 -ne '
    my $depth = ($ARGV =~ tr{/}{});
    while (/#file(?:Path)?\b\s*\)?((?:\s*\.deletingLastPathComponent\(\))*)/g) {
      my $n = () = $1 =~ /deletingLastPathComponent/g;
      print "$ARGV climbs $n folders from #filePath (at most ", $depth + 1, ")\n" if $n > $depth + 1;
    }
    print "$ARGV uses a .. path\n" if m{"(?:[^"\n]*/)?\.\.(?:/|")};
  '
}
[ "$(cd "$root/$package" && git ls-files '*.swift' | wc -l)" -gt 1 ] \
  || fail "found no Swift files in the package; the climb check would check nothing"
climbs=$(cd "$root/$package" && git ls-files -z '*.swift' | swift_climbs)
[ -z "$climbs" ] || fail "a Swift file reaches outside the package: $climbs"
# The check itself, on files written for it.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
mkdir -p "$work/Tests/T"
check_climb() {
  printf '%s\n' "$3" > "$work/Tests/T/case.swift"
  got=$(cd "$work" && printf 'Tests/T/case.swift\0' | swift_climbs)
  if [ "$2" = pass ]; then
    [ -z "$got" ] || fail "climb check, $1: expected a pass, got: $got"
  else
    [ -n "$got" ] || fail "climb check, $1: expected a problem, got a pass"
  fi
}
check_climb "to the package root" pass 'let u = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()'
check_climb "one folder past the root" fail 'let u = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent()'
check_climb "a .. path" fail 'let u = URL(fileURLWithPath: #filePath).appendingPathComponent("../../../../scripts/x.sh")'
check_climb "a bare .. component" fail 'let u = base.appendingPathComponent("..")'

# AC-2 and AC-3: the plan answers `swift` from the classifier on a pull request's merge commit,
# `true` on manual runs, and on a push to master what scripts/ci-master-mac.sh says (issue 721,
# tested in scripts/test-ci-master-mac.sh); the Swift job runs only on `true`.
plan=$(awk '/^  plan:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow")
swift_job=$(awk '/^  swift-macos:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow")
# shellcheck disable=SC2016  # the workflow's own text, not shell
printf '%s\n' "$plan" | grep -qxF '      swift: ${{ steps.code.outputs.swift }}' \
  || fail "the plan does not output swift from its code step"
code_step=$(printf '%s\n' "$plan" | awk '/^      - / { show = /id: code/ } show')
# Before the pull request check, swift starts true; only the classifier sets it otherwise.
printf '%s\n' "$code_step" | awk '
  /^ *swift=true$/ && !pr { start = 1 }
  /pull_request/ { pr = 1 }
  /swift=\$\(sh scripts\/ci-swift.sh < "\$RUNNER_TEMP\/changed"\)/ && pr { set = 1 }
  /^ *swift=/ && !/^ *swift=true$/ && !/ci-swift.sh/ { other = 1 }
  END { exit !(start && set && !other) }' \
  || fail "the code step does not start swift at true and set it only from scripts/ci-swift.sh on a pull request"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -q 'echo "swift=$swift" | tee -a "$GITHUB_OUTPUT"' \
  || fail "the code step does not write swift to its outputs"
[ "$(printf '%s\n' "$plan" | grep -c 'swift=.*GITHUB_OUTPUT')" = 1 ] \
  || fail "the plan writes swift to its outputs more than once"
# The list must name both sides of a rename: with rename detection a file moved out of the
# package is listed only at its new path.
printf '%s\n' "$code_step" | grep -qxF "            git diff --name-only --no-renames 'HEAD^1' HEAD > \"\$RUNNER_TEMP/changed\"" \
  || fail "the code step does not list changes with git diff --name-only --no-renames against the first parent"
# shellcheck disable=SC2016
printf '%s\n' "$code_step" | grep -q 'case "$swift" in' \
  || fail "the code step does not refuse an answer other than true or false"
printf '%s\n' "$swift_job" | grep -qxF "    if: needs.plan.outputs.code == 'true' && needs.plan.outputs.mac == 'true' && needs.plan.outputs.swift == 'true'" \
  || fail "the Swift job's condition is not code, mac and swift"
if printf '%s\n' "$plan$swift_job" | grep -q 'continue-on-error'; then
  fail "the plan or the Swift job lets a failed step pass (continue-on-error)"
fi

# AC-6: every `swift test` runs in a copy of the package outside the checkout, and the checkout
# is emptied first, so neither a relative nor an absolute path reaches the repository. The steps
# live once, in .github/actions/swift-bubble (issue 1111), and must be exactly these, comments and
# blank lines aside (HYPER_SKIP, spec 1049 R-25, leaves the quick panel's text-heavy renders to
# pages-look's hosted job on the owner's Mac, whose fonts differ from the references' macos-26): a `|| true`, a step-level `if:` or a `continue-on-error` would let a red
# test look green. The tests' output is kept for the ledger (issue 764) through `tee`, which
# `shell: bash` (`-eo pipefail`) cannot hide a failure behind; the folder it goes to is written
# before the checkout is emptied, outside it.
action="$root/.github/actions/swift-bubble/action.yml"
steps=$(awk '/^  steps:/ { on = 1 } on' "$action" | grep -v '^ *#' | sed '/^ *$/d')
# shellcheck disable=SC2016  # the action's own text, not shell
want_steps='  steps:
    - name: Report folder for the ledger
      shell: bash
      run: sh scripts/rig-ledger.sh --ci-folder swift-macos --reports "$RUNNER_TEMP/rig-reports"
    - name: Copy the package out of the checkout, then empty the checkout
      shell: bash
      run: |
        cp -R crates/hyperme-platform/swift/HyperMeBubble "$RUNNER_TEMP/HyperMeBubble"
        find "$GITHUB_WORKSPACE" -mindepth 1 -delete
    - name: Native bubble (spec 391, AC-20)
      shell: bash
      working-directory: ${{ runner.temp }}/HyperMeBubble
      env:
        HYPER_SKIP: ${{ runner.environment != '"'"'github-hosted'"'"' && '"'"'--skip QuickPanelRenderTests'"'"' || '"'"''"'"' }}
      run: swift test $HYPER_SKIP 2>&1 | tee "$RUNNER_TEMP/rig-reports/swift-macos/bubble.swift.txt"
    - name: Native bubble, measuring build (spec 391, AC-23)
      shell: bash
      working-directory: ${{ runner.temp }}/HyperMeBubble
      env:
        HYPERME_SWIFT_HYPER_SPIKE: "1"
        HYPER_SKIP: ${{ runner.environment != '"'"'github-hosted'"'"' && '"'"'--skip QuickPanelRenderTests'"'"' || '"'"''"'"' }}
      run: swift test $HYPER_SKIP 2>&1 | tee "$RUNNER_TEMP/rig-reports/swift-macos/bubble-spike.swift.txt"
    - name: Keep the reports for the ledger
      if: always()
      uses: actions/upload-artifact@v4
      with:
        name: rig-reports-swift-macos
        path: ${{ runner.temp }}/rig-reports/swift-macos
        retention-days: 14
        if-no-files-found: error
        overwrite: true'
if [ "$steps" != "$want_steps" ]; then
  fail "the Swift action's steps are not exactly the copy, the emptied checkout and two swift test runs in the copy:"
  printf '%s\n' "$steps" >&2
fi

# Issue 1111: the Swift job checks out, asks whether a display is awake (on the owner's Mac only),
# and runs the action unless it handed the tests over. Its only step-level `if:` is that one.
steps=$(printf '%s\n' "$swift_job" | awk '/^    steps:/ { on = 1 } on' | grep -v '^ *#' | sed '/^ *$/d')
# shellcheck disable=SC2016  # the workflow's own text, not shell
want_steps='    steps:
      - uses: actions/checkout@v4
      - name: Is a display awake (owner'"'"'s Mac)
        id: display
        if: runner.environment != '"'"'github-hosted'"'"'
        run: sh scripts/ci-display.sh >> "$GITHUB_OUTPUT"
      - name: Native bubble'"'"'s Swift tests
        if: steps.display.outputs.handoff != '"'"'true'"'"'
        uses: ./.github/actions/swift-bubble'
if [ "$steps" != "$want_steps" ]; then
  fail "the Swift job's steps are not exactly the checkout, the display check and the action:"
  printf '%s\n' "$steps" >&2
fi
# Nothing at the job's level may change where or whether the steps run (the Mac it runs on is the
# picker's, issue 1058).
head=$(printf '%s\n' "$swift_job" | awk '/^    steps:/ { exit } 1' | grep -v '^ *#' | sed '/^ *$/d')
want_head="    name: Native bubble (Swift, macOS)
    needs: [plan, mac-runner]
    if: needs.plan.outputs.code == 'true' && needs.plan.outputs.mac == 'true' && needs.plan.outputs.swift == 'true'
    runs-on: \${{ (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository) && fromJSON(needs.mac-runner.outputs.swift) || 'macos-26' }}
    timeout-minutes: 30
    outputs:
      handoff: \${{ steps.display.outputs.handoff }}"
[ "$head" = "$want_head" ] || fail "the Swift job's settings are not exactly '$want_head': $head"

# Issue 1111: the hosted twin runs on a hosted Mac only after a handoff, and runs the same action.
hosted_job=$(awk '/^  swift-macos-hosted:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow" | grep -v '^ *#' | sed '/^ *$/d')
want_hosted="    name: Native bubble (Swift, hosted Mac)
    needs: [swift-macos]
    if: needs.swift-macos.outputs.handoff == 'true'
    runs-on: macos-26
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4
      - name: Native bubble's Swift tests
        uses: ./.github/actions/swift-bubble"
[ "$hosted_job" = "$want_hosted" ] || fail "the hosted Swift job is not exactly '$want_hosted': $hosted_job"

# Spec 1049 R-25: the quick panel's renders run on a hosted Mac whenever the Swift job ran on the
# owner's Mac, which leaves them out; nothing may let a failed render pass.
renders_job=$(awk '/^  swift-renders-hosted:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$workflow" | grep -v '^ *#' | sed '/^ *$/d')
want_renders="    name: Quick panel renders (Swift, hosted Mac)
    needs: [swift-macos]
    if: needs.swift-macos.outputs.handoff == 'false'
    runs-on: macos-26
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4
      - name: The quick panel's renders against their references
        shell: bash
        working-directory: crates/hyperme-platform/swift/HyperMeBubble
        run: |
          swift test --filter QuickPanelRenderTests 2>&1 | tee \"\$RUNNER_TEMP/renders.txt\"
          grep -q 'Executed [1-9][0-9]* tests\\?, with 0 failures' \"\$RUNNER_TEMP/renders.txt\""
[ "$renders_job" = "$want_renders" ] || fail "the hosted render job is not exactly '$want_renders': $renders_job"

# Issue 1111: the display check hands over when no display is awake and when it cannot tell, and
# keeps the tests on the Mac only when a display is awake. A stand-in answers for the probe.
probe=$(mktemp)
for case in "0 false awake" "10 true asleep" "1 true compile-error" "11 true cannot-tell" "127 true missing-probe"; do
  # shellcheck disable=SC2086  # the case is split into its three words on purpose
  set -- $case
  printf '#!/bin/sh\nexit %s\n' "$1" > "$probe"
  got=$(PROBE="sh $probe" sh "$root/scripts/ci-display.sh" 2> /dev/null)
  [ "$got" = "handoff=$2" ] || fail "ci-display.sh with the probe exiting $1 ($3) printed '$got', not 'handoff=$2'"
done
rm -f "$probe"

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-swift: all passed"
