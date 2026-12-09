#!/bin/sh
# Tests scripts/rig-ledger.sh (spec 671, slice 3, AC-19 to AC-21). The costly mistakes: a line
# that says "passed" for a check that did not run, and a step for the owner that no machine ran.
# So most cases here are the ways a check can look as if it ran: a missing report, a report from
# another commit, a skipped test, a quarantined test, a run that did not finish.
#
# Prints `ok <case>` or `not ok <case>` per case, and exits non-zero when any case failed.
#
#   sh scripts/test-rig-ledger.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
ledger="$root/scripts/rig-ledger.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
failures=0

C=1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa   # the commit under test
D=2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb   # another commit

ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# line <output file> <AC id>: the ledger's line for one criterion.
line() {
  grep "^$2 " "$1" || true
}

# expect <case> <output file> <AC id> <status words that must start the line after the id>
expect() {
  got=$(line "$2" "$3")
  case "$got" in
    "$3 "*)
      rest=$(printf '%s' "${got#"$3"}" | sed 's/^ *//' | tr -s ' ')
      case "$rest" in
        "$4"*) ok "$1" ;;
        *) not_ok "$1"; echo "#   expected '$3 $4', got: $got" ;;
      esac
      ;;
    *) not_ok "$1"; echo "#   no line for $3" ;;
  esac
}

# has <case> <file> <text>; lacks <case> <file> <text>
has() {
  if grep -qF -- "$3" "$2"; then ok "$1"; else not_ok "$1"; echo "#   '$3' not in output"; fi
}
lacks() {
  if grep -qF -- "$3" "$2"; then not_ok "$1"; echo "#   '$3' is in output"; else ok "$1"; fi
}

# ------------------------------------------------------------------ made-up reports, two runners

R="$work/reports"
mkdir -p "$R/linux" "$R/macos" "$R/old" "$R/nocommit"
echo "$C" > "$R/linux/commit"
echo "run 101" > "$R/linux/run"
echo "$C" > "$R/macos/commit"
echo "run 102" > "$R/macos/run"
echo "$D" > "$R/old/commit"

# cargo test, linux.
cat > "$R/linux/core.cargo.txt" << 'EOF'
     Running unittests src/lib.rs (target/debug/deps/hyperme_demo-0123abcd)

running 7 tests
test store::tests::keeps_order ... ok
test store::tests::breaks_on_mac ... ok
test replay::tests::late_start ... ok
test store::tests::sometimes_ignored ... ignored
test grab::tests::under_path_a ... ok
test grab::tests::under_path_b ... ignored
test quar::tests::shaky ... ok
test result: ok. 5 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/budgets.rs (target/debug/build/hyperme-demo/0123abcd/out/budgets-0123abcd)

running 1 test
test numbers_match_the_table ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/same.rs (target/debug/deps/same-89abcdef)

running 1 test
test same_name ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/hyperme_other-0123abcd)

running 2 tests
test same_name ... ok
test mac_only::tests::shaky_on_mac ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/hyperme_crash-0123abcd)

running 2 tests
test crash::tests::before_the_crash ... ok
error: test failed, to rerun pass `-p hyperme-crash --lib`

Caused by:
  process didn't exit successfully: (signal: 11, SIGSEGV: invalid memory reference)
EOF

# nextest JUnit, macos.
cat > "$R/macos/core.junit.xml" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="6" failures="1" errors="0">
  <testsuite name="hyperme-demo" tests="6" disabled="1" errors="0" failures="1">
    <testcase name="store::tests::keeps_order" classname="hyperme-demo" time="0.01"/>
    <testcase name="store::tests::breaks_on_mac" classname="hyperme-demo" time="0.01">
      <failure type="test failure">assertion failed</failure>
    </testcase>
    <testcase name="replay::tests::late_start" classname="hyperme-demo" time="0.01"/>
    <testcase name="store::tests::sometimes_ignored" classname="hyperme-demo" time="0"><skipped/></testcase>
    <testcase name="quar::tests::shaky" classname="hyperme-demo" time="0.01"/>
    <testcase name="flaky::tests::passed_on_retry" classname="hyperme-demo" time="0.01">
      <flakyFailure type="test failure">first try failed</flakyFailure>
    </testcase>
  </testsuite>
  <testsuite name="hyperme-other" tests="1" failures="1">
    <testcase name="mac_only::tests::shaky_on_mac" classname="hyperme-other" time="0.01">
      <failure type="test failure">failed in the quarantine run</failure>
    </testcase>
  </testsuite>
</testsuites>
EOF

# swift test, macos (XCTest as macOS prints it).
cat > "$R/macos/bubble.swift.txt" << 'EOF'
Test Suite 'All tests' started at 2026-12-09 10:00:00.000.
Test Suite 'BubbleRenderTests' started at 2026-12-09 10:00:00.000.
Test Case '-[HyperMeBubbleTests.BubbleRenderTests testRest]' started.
Test Case '-[HyperMeBubbleTests.BubbleRenderTests testRest]' passed (0.010 seconds).
Test Case '-[HyperMeBubbleTests.BubbleRenderTests testListening]' started.
Test Case '-[HyperMeBubbleTests.BubbleRenderTests testListening]' passed (0.010 seconds).
Test Suite 'BubbleRenderTests' passed at 2026-12-09 10:00:00.100.
Test Suite 'All tests' passed at 2026-12-09 10:00:00.100.
EOF
# swift test that stopped before its end, macos.
cat > "$R/macos/cut.swift.txt" << 'EOF'
Test Suite 'All tests' started at 2026-12-09 10:00:00.000.
Test Case '-[HyperMeBubbleTests.CutTests testFirst]' passed (0.010 seconds).
EOF

# Playwright JSON (the real report's shape), linux, on the commit under test.
cat > "$R/linux/pages.playwright.json" << EOF
{"config": {"metadata": {"commit": "$C"}},
 "suites": [{"title": "pages.spec.mjs", "file": "pages.spec.mjs", "specs": [
  {"title": "home opens once", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "annotations": [], "results": [{"status": "passed", "steps": [], "annotations": []}]},
    {"projectName": "dark", "status": "expected", "expectedStatus": "passed", "annotations": [], "results": [{"status": "passed", "steps": [], "annotations": []}]}]},
  {"title": "retried page", "tests": [
    {"projectName": "light", "status": "flaky", "expectedStatus": "passed", "annotations": [], "results": [{"status": "failed"}, {"status": "passed", "steps": []}]}]}
 ]}], "errors": [], "stats": {"expected": 2, "unexpected": 0, "flaky": 1, "skipped": 0}}
EOF
# Playwright JSON whose own commit is another one, in a folder that says the commit under test.
cat > "$R/linux/stale.playwright.json" << EOF
{"config": {"metadata": {"commit": "$D"}},
 "suites": [{"title": "stale.spec.mjs", "specs": [
  {"title": "from an old build", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF

# A shell test that passed; one whose cases all say ok but that exited 1; the live job.
cat > "$R/linux/scripts__test-demo.sh.tap" << 'EOF'
# scripts/test-demo.sh
ok first case
ok second case
# exit 0
EOF
cat > "$R/linux/scripts__test-broken.sh.tap" << 'EOF'
# scripts/test-broken.sh
ok looks fine
# exit 1
EOF
cat > "$R/macos/live.tap" << 'EOF'
# live
ok paste_in_textedit
ok focus_returns # skip no TextEdit on this runner
# exit 0
EOF

# TAP's own SKIP and TODO, in capitals, and a case printed with leading spaces.
cat > "$R/linux/scripts__test-tap.sh.tap" << 'EOF'
# scripts/test-tap.sh
ok   spaced case
ok other # SKIP not on linux
ok third # skipped: no tool here
ok fourth # Skipping on Linux
ok # SKIP
EOF
# Two runs written into one file; a script whose run printed no case and failed (on macos,
# while linux passed); a directive with no space before `#`.
cat > "$R/linux/scripts__test-tworuns.sh.tap" << 'EOF'
# scripts/test-tworuns.sh
# exit 1
ok b
# exit 0
EOF
cat > "$R/linux/scripts__test-silent.sh.tap" << 'EOF'
# scripts/test-silent.sh
ok a
# exit 0
EOF
cat > "$R/macos/scripts__test-silent.sh.tap" << 'EOF'
# scripts/test-silent.sh
# exit 1
EOF
cat > "$R/linux/scripts__test-nospace.sh.tap" << 'EOF'
# scripts/test-nospace.sh
ok a#SKIP
# exit 0
EOF
# A case of another script whose name poses as a case of a script that never ran.
cat > "$R/linux/scripts__test-other.sh.tap" << 'EOF'
# scripts/test-other.sh
ok x::scripts/test-never.sh::y
# exit 0
EOF
# The live job passed a check on macos and crashed on linux before printing it; a report whose
# header poses as a path below another script.
cat > "$R/linux/live.tap" << 'EOF'
# live
# exit 1
EOF
cat > "$R/linux/scripts__pose.tap" << 'EOF'
# scripts/test-posed.sh::d/z.sh
ok y
# exit 0
EOF
cat > "$R/linux/scripts__test-twice.sh.tap" << 'EOF'
# scripts/test-twice.sh
ok same case
ok same case # SKIP not here
# exit 0
EOF
cat > "$R/linux/scripts__test-todo.sh.tap" << 'EOF'
# scripts/test-todo.sh
ok unfinished # TODO not written yet
# exit 0
EOF
printf '# exit 0\n' >> "$R/linux/scripts__test-tap.sh.tap"
# A Playwright report with no commit of its own, in a folder whose commit is the one asked for.
cat > "$R/linux/nocommit.playwright.json" << 'EOF'
{"config": {"metadata": {"commit": ""}},
 "suites": [{"title": "n.spec.mjs", "specs": [
  {"title": "no commit of its own", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
# A page report written while images were being updated (`npm run update`).
cat > "$R/linux/updated.playwright.json" << EOF
{"config": {"metadata": {"commit": "$C"}, "updateSnapshots": "all"},
 "suites": [{"title": "u.spec.mjs", "specs": [
  {"title": "looks right", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
# Two page tests of one name in one report (two files, same title).
cat > "$R/linux/twice.playwright.json" << EOF
{"config": {"metadata": {"commit": "$C"}},
 "suites": [
  {"title": "a.spec.mjs", "specs": [{"title": "opens", "tests": [{"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]},
  {"title": "b.spec.mjs", "specs": [{"title": "opens", "tests": [{"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
# A binary target's unit tests: cargo prints the binary's name, nextest `crate::bin/name`.
cat > "$R/linux/bin.cargo.txt" << 'EOF'
     Running unittests src/bin/tool.rs (target/debug/deps/tool-0123abcd)

running 1 test
test cli::tests::parses ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
EOF

# Reports from another commit, and with no commit at all: nothing in them may count.
cat > "$R/old/core.cargo.txt" << 'EOF'
     Running unittests src/lib.rs (target/debug/deps/hyperme_demo-0123abcd)

running 1 test
test old::tests::only_on_the_old_commit ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
EOF
cp "$R/old/core.cargo.txt" "$R/nocommit/core.cargo.txt"

# The quarantine: one test everywhere, one on macos only.
cat > "$work/quarantine.txt" << 'EOF'
# platform binary test owner issue expires
all hyperme-demo quar::tests::shaky @someone #900 2026-12-20
macos hyperme-other mac_only::tests::shaky_on_mac @someone #901 2026-12-20
all hyperme-demo::bin/tool cli::tests::parses @someone #902 2026-12-20
EOF

# A stand-in for gh: one run of the commit, with two steps.
cat > "$work/gh" << EOF
#!/bin/sh
case "\$1 \$2" in
  "run list") echo '[{"databaseId": 555}]' ;;
  "run view") echo '{"jobs": [{"name": "Rust (linux)", "steps": [{"name": "replay suite under 10 s", "conclusion": "success"}, {"name": "release tree", "conclusion": "failure"}, {"name": "never ran", "conclusion": "skipped"}]}]}' ;;
  *) exit 1 ;;
esac
EOF
chmod +x "$work/gh"

mkdir -p "$work/repo/docs/results" "$work/repo/specs/1-demo"
echo "numbers" > "$work/repo/docs/results/2026-12-01-demo.md"

# ------------------------------------------------------------------ AC-19: the made-up spec

cat > "$work/repo/specs/1-demo/spec.md" << 'EOF'
# Demo

## Acceptance criteria

- **AC-1** Passed on both runners, read from cargo test and from JUnit. `[check: store::keeps_order]`
- **AC-2** Passed on linux, failed on macos. `[check: store::breaks_on_mac]`
- **AC-3** Names a test no report holds. `[check: store::was_renamed]`
- **AC-4** Pins a known fault. `[check: replay::late_start, pins #645]`
- **AC-5** Taste. `[needs a person: P3]`
- **AC-6** Idle on his Mac. `[needs his Mac: M]`
- **AC-7** A name two tests end with. `[check: same_name]`
- **AC-8** Ignored on linux, skipped on macos. `[check: store::sometimes_ignored]`
- **AC-9** Passed on both, but quarantined everywhere. `[check: quar::shaky]`
- **AC-10** Quarantined on macos only, where it failed; passed on linux. `[check: mac_only::shaky_on_mac]`
- **AC-11** Ran only on another commit, and in a folder with no commit. `[check: old::only_on_the_old_commit]`
- **AC-12** Swift renders. `[check: BubbleRenderTests::*]`
- **AC-13** A page test that passed in both projects. `[check: pages::home opens once]`
- **AC-14** A page test that passed only on a retry. `[check: pages::retried page]`
- **AC-15** A shell test script, every case. `[check: scripts/test-demo.sh]`
- **AC-16** A shell test script that exited 1. `[check: scripts/test-broken.sh]`
- **AC-17** The live job. `[check: live::paste_in_textedit]`
- **AC-18** Evidence taken once. `[record: docs/results/<date>-demo.md]`
- **AC-19** Evidence never taken. `[record: docs/results/<date>-never.md]`
- **AC-20** A CI step that succeeded. `[job: replay suite under 10 s]`
- **AC-21** A CI step that failed. `[job: release tree]`
- **AC-22** No tag at all.
- **AC-23** A code off the closed list. `[needs a person: P9]`
- **AC-24** A test program that crashed after printing one pass. `[check: crash::before_the_crash]`
- **AC-25** Every test under a path, one of them ignored. `[check: grab::*]`
- **AC-26** The machine half passed, the rest needs a person. `[check: store::keeps_order]` `[needs
  a person: P1, about 15 minutes with his headset]`
- **AC-27** A page test whose report says another commit. `[check: stale::from an old build]`
- **AC-28** A Swift run that stopped before its end. `[check: CutTests::testFirst]`
- **AC-29** A test that passed on JUnit only after a retry. `[check: flaky::passed_on_retry]`
- **AC-30** A live check skipped on the runner. `[check: live::focus_returns]`
- **AC-31** A CI step that was skipped. `[job: never ran]`
- **AC-3a** A lettered criterion. `[check: store::was_renamed]`
- **AC-33** A TAP case marked SKIP in capitals. `[check: scripts/test-tap.sh]`
- **AC-34** A TAP case marked TODO. `[check: scripts/test-todo.sh]`
- **AC-35** A page report with no commit of its own. `[check: nocommit::no commit of its own]`
- **AC-36** Two page tests of one name. `[check: twice::opens]`
- **AC-37** A quarantined test of a binary target, in cargo output. `[check: tool::cli::parses]`
- **AC-38** A record that climbs out of docs/results. `[record: docs/results/../../etc/<x>]`
- **AC-40** A TAP case printed twice, once skipped. `[check: scripts/test-twice.sh]`
- **AC-41** Two runs written into one TAP file. `[check: scripts/test-tworuns.sh]`
- **AC-42** A script that failed on one runner without printing a case. `[check: scripts/test-silent.sh]`
- **AC-43** A TAP directive with no space before it. `[check: scripts/test-nospace.sh]`
- **AC-44** A script that never ran, posed for by another's case. `[check: scripts/test-never.sh]`
- **AC-45** One case of it. `[check: scripts/test-never.sh::y]`
- **AC-47** A script whose name another report's header poses under. `[check: scripts/test-posed.sh]`
- **AC-46** A case that passed on linux, of a script that failed on macos before printing it. `[check: scripts/test-silent.sh::a]`
- **AC-39** A page report written with --update-snapshots. `[check: updated::looks right]`
- **AC-3.1** A sub-numbered bullet is not read as AC-3. `[needs a person: P3]`
- **AC-32** An integration test under build/<crate>/ (newer cargo). `[check: hyperme_demo::budgets::numbers_match_the_table]`
EOF

out="$work/ledger.out"
status=0
RIG_LEDGER_GH="$work/gh" RIG_LEDGER_QUARANTINE="$work/quarantine.txt" \
  sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" "$work/repo/specs/1-demo" > "$out" 2>&1 || status=$?

expect "AC-19 passed on two runners and two kinds of report" "$out" AC-1 "passed"
has "AC-19 a passed line names the full test and both runs" "$out" "hyperme_demo::store::keeps_order  linux, run 101, 1111111; macos, run 102, 1111111"
expect "AC-19 failed on one runner is failed" "$out" AC-2 "failed"
expect "AC-19 a name no report holds is not run" "$out" AC-3 "not run"
expect "AC-19 pins a known fault" "$out" AC-4 "pins #645"
expect "AC-19 needs a person" "$out" AC-5 "needs a person P3"
expect "AC-19 needs his Mac" "$out" AC-6 "needs his Mac M"
expect "AC-19 a name that matches two tests is failed" "$out" AC-7 "failed"
has "AC-19 the two names are shown" "$out" "same_name matches 2 tests: hyperme_other::same_name, same::same_name"
expect "AC-19 a skipped or ignored test is not run" "$out" AC-8 "not run"
expect "AC-19 a quarantined test is not run, not passed" "$out" AC-9 "not run"
has "AC-19 the quarantine is named" "$out" "quarantined on linux (#900)"
expect "AC-19 a quarantine on one platform leaves the other runner's result" "$out" AC-10 "passed"
expect "AC-19 a report from another commit is not read" "$out" AC-11 "not run"
has "AC-19 the other commit's report is noted" "$out" "old/core.cargo.txt: not read, it ran on 2222222, not 1111111"
has "AC-19 a folder with no commit is noted" "$out" "nocommit/core.cargo.txt: not read, it ran on no known commit"
expect "AC-19 Swift tests under a class" "$out" AC-12 "passed"
expect "AC-19 a Playwright test in two projects" "$out" AC-13 "passed"
expect "AC-19 a flaky Playwright test is failed" "$out" AC-14 "failed"
expect "AC-19 a shell test script's every case" "$out" AC-15 "passed"
expect "AC-19 a shell script that exited 1 is failed" "$out" AC-16 "failed"
expect "AC-19 a record that exists" "$out" AC-18 "passed"
expect "AC-19 a record that does not exist is not run" "$out" AC-19 "not run"
expect "AC-19 a CI step that succeeded" "$out" AC-20 "passed"
expect "AC-19 a CI step that failed" "$out" AC-21 "failed"
expect "AC-19 no tag is not run" "$out" AC-22 "not run"
expect "AC-19 a code off the closed list is failed" "$out" AC-23 "failed"
expect "AC-19 a test program that did not finish is failed" "$out" AC-24 "failed"
expect "AC-19 a path with one ignored test is not run" "$out" AC-25 "not run"
expect "AC-19 a criterion half machine, half person" "$out" AC-26 "needs a person P1"
expect "AC-19 a Playwright report of another commit is not read" "$out" AC-27 "not run"
expect "AC-19 a Swift run that did not finish is failed" "$out" AC-28 "failed"
expect "AC-19 a test that passed after a retry is failed" "$out" AC-29 "failed"
expect "AC-19 a skipped live check is not run" "$out" AC-30 "not run"
expect "AC-19 a skipped CI step is not run" "$out" AC-31 "not run"
expect "AC-19 an integration test's full name has its crate" "$out" AC-32 "passed"
expect "AC-19 a lettered criterion is read" "$out" AC-3a "not run"
expect "AC-19 a TAP case marked SKIP is not passed" "$out" AC-33 "not run"
has "AC-19 a TAP case printed with leading spaces keeps its name" "$out" "scripts/test-tap.sh::other"
has "AC-19 a TAP case marked skipped is not passed" "$out" "scripts/test-tap.sh::third: not run"
has "AC-19 a TAP case marked Skipping is not passed" "$out" "scripts/test-tap.sh::fourth: not run"
has "AC-19 a TAP case with only a directive is not passed" "$out" "scripts/test-tap.sh::(no name): not run"
expect "AC-19 a TAP case marked TODO is not passed" "$out" AC-34 "not run"
expect "AC-19 a page report with no commit of its own is not read" "$out" AC-35 "not run"
expect "AC-19 two page tests of one name are failed" "$out" AC-36 "failed"
expect "AC-19 a quarantined binary-target test in cargo output is not run" "$out" AC-37 "not run"
expect "AC-19 a record outside docs/results is failed" "$out" AC-38 "failed"
expect "AC-19 a page report written while updating images is not read" "$out" AC-39 "not run"
expect "AC-19 a TAP case printed twice is failed" "$out" AC-40 "failed"
expect "AC-19 two runs written into one TAP file are failed" "$out" AC-41 "failed"
expect "AC-19 a script that failed on one runner without a case is failed" "$out" AC-42 "failed"
expect "AC-19 a TAP directive with no space before it is not passed" "$out" AC-43 "not run"
expect "AC-19 another script's case never stands in for a script" "$out" AC-44 "not run"
expect "AC-19 another script's case never stands in for one case" "$out" AC-45 "not run"
expect "AC-19 a case of a script that failed on another runner is failed" "$out" AC-46 "failed"
expect "AC-19 a live check that passed on one runner, where the job crashed on another, is failed" "$out" AC-17 "failed"
expect "AC-19 a report header holding a double colon is not read" "$out" AC-47 "not run"
if [ "$(grep -c '^AC-3 ' "$out")" -eq 1 ]; then ok "AC-19 AC-3.1 is not read as AC-3"; else not_ok "AC-19 AC-3.1 is not read as AC-3"; fi
if [ "$status" -eq 1 ]; then ok "AC-19 exits 1 when a line is failed or not run"; else not_ok "AC-19 exits 1 when a line is failed or not run"; echo "#   exit $status"; fi

# Criteria written in the other forms specs use are read too.
mkdir -p "$work/repo/specs/5-forms"
cat > "$work/repo/specs/5-forms/spec.md" << 'EOF'
- AC-1. Plain. `[needs a person: P3]`
- AC-2 *(fake)*: With a note. `[needs his Mac: M]`
- **AC-3.** Bold with a full stop. `[check: store::was_renamed]`
EOF
sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" --no-github "$work/repo/specs/5-forms" > "$work/forms.out" 2>&1 || true
expect "AC-19 a criterion written '- AC-1.' is read" "$work/forms.out" AC-1 "needs a person P3"
expect "AC-19 a criterion written '- AC-2 *(fake)*:' is read" "$work/forms.out" AC-2 "needs his Mac M"
expect "AC-19 a criterion written '- **AC-3.**' is read" "$work/forms.out" AC-3 "not run"
# A spec in which no criterion is found proves nothing and exits 1.
mkdir -p "$work/repo/specs/6-none"
echo "AC-1 is mentioned, never listed." > "$work/repo/specs/6-none/spec.md"
status=0
sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" --no-github "$work/repo/specs/6-none" > "$work/nocrit.out" 2>&1 || status=$?
if [ "$status" -eq 1 ]; then ok "AC-19 a spec with no criterion found exits 1"; else not_ok "AC-19 a spec with no criterion found exits 1"; echo "#   exit $status"; fi

# A spec whose every line is good exits 0, so the exit code means something.
mkdir -p "$work/repo/specs/2-good"
cat > "$work/repo/specs/2-good/spec.md" << 'EOF'
- **AC-1** `[check: store::keeps_order]`
- **AC-2** `[check: replay::late_start, pins #645]`
- **AC-3** `[needs a person: P4]`
- **AC-4** `[needs his Mac: M, after his yes]`
EOF
status=0
RIG_LEDGER_QUARANTINE="$work/quarantine.txt" sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" \
  --no-github "$work/repo/specs/2-good" > "$work/good.out" 2>&1 || status=$?
if [ "$status" -eq 0 ]; then ok "AC-19 exits 0 when no line is failed or not run"; else not_ok "AC-19 exits 0 when no line is failed or not run"; sed 's/^/#   /' "$work/good.out"; fi

# Without GitHub, a job tag is not run, never passed.
mkdir -p "$work/repo/specs/3-job"
# shellcheck disable=SC2016 # the backquotes are Markdown, written as they are
echo '- **AC-1** `[job: replay suite under 10 s]`' > "$work/repo/specs/3-job/spec.md"
sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" --no-github "$work/repo/specs/3-job" > "$work/job.out" 2>&1 || true
expect "AC-19 a job tag GitHub was not asked about is not run" "$work/job.out" AC-1 "not run"
RIG_LEDGER_GH=false sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" "$work/repo/specs/3-job" > "$work/job2.out" 2>&1 || true
expect "AC-19 a job tag when GitHub cannot be asked is not run" "$work/job2.out" AC-1 "not run"

# With no reports at all, nothing passes.
sh "$ledger" --root "$work/repo" --reports "$work/none" --commit "$C" --no-github "$work/repo/specs/1-demo" > "$work/none.out" 2>&1 || true
if grep -E '^AC-[0-9]+ +(passed|pins)' "$work/none.out" | grep -v 'record' > /dev/null; then
  not_ok "AC-19 with no reports no check passes"
  grep -E '^AC-[0-9]+ +(passed|pins)' "$work/none.out" | sed 's/^/#   /'
else
  ok "AC-19 with no reports no check passes"
fi

# --record-shell keeps a shell test's report with its exit code, so a script that fails after
# printing only `ok` lines is failed in the ledger.
mkdir -p "$work/repo/scripts"
printf '#!/bin/sh\necho "ok all good"\nexit 3\n' > "$work/repo/scripts/test-exit.sh"
mkdir -p "$work/repo/specs/4-rec"
# shellcheck disable=SC2016 # the backquotes are Markdown, written as they are
echo '- **AC-1** `[check: scripts/test-exit.sh]`' > "$work/repo/specs/4-rec/spec.md"
git -C "$work/repo" init -q
git -C "$work/repo" add -A
git -C "$work/repo" -c user.name=t -c user.email=t@example.invalid commit -q -m init
head=$(git -C "$work/repo" rev-parse HEAD)
status=0
sh "$ledger" --root "$work/repo" --reports "$work/rec" --runner linux --record-shell "$work/repo/scripts/test-exit.sh" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 3 ]; then ok "AC-19 --record-shell passes the script's exit code on"; else not_ok "AC-19 --record-shell passes the script's exit code on"; echo "#   exit $status"; fi
sh "$ledger" --root "$work/repo" --reports "$work/rec" --commit "$head" --no-github "$work/repo/specs/4-rec" > "$work/rec.out" 2>&1 || true
expect "AC-19 a recorded script that exited 3 is failed" "$work/rec.out" AC-1 "failed"

# --record-shell never stamps a commit on reports already in a folder that had none.
mkdir -p "$work/adopt/linux"
cp "$R/old/core.cargo.txt" "$work/adopt/linux/old.cargo.txt"
status=0
sh "$ledger" --root "$work/repo" --reports "$work/adopt" --runner linux --record-shell "$work/repo/scripts/test-exit.sh" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 2 ] && [ ! -f "$work/adopt/linux/commit" ]; then ok "AC-19 --record-shell refuses reports of no known commit"; else not_ok "AC-19 --record-shell refuses reports of no known commit"; echo "#   exit $status"; fi

# A shell test run with changes that are not committed is not counted for the commit.
printf '#!/bin/sh\necho "ok all good"\n' > "$work/repo/scripts/test-exit.sh"
sh "$ledger" --root "$work/repo" --reports "$work/dirty" --runner linux --record-shell "$work/repo/scripts/test-exit.sh" > /dev/null 2>&1 || true
sh "$ledger" --root "$work/repo" --reports "$work/dirty" --commit "$head" --no-github "$work/repo/specs/4-rec" > "$work/dirty.out" 2>&1 || true
expect "AC-19 a run on a checkout with changes not committed is not run" "$work/dirty.out" AC-1 "not run"

# ------------------------------------------------------------------ AC-20: the owner's steps

P="$work/steps-reports"
mkdir -p "$P/linux" "$P/macos" "$P/old"
echo "$C" > "$P/linux/commit"
echo "$C" > "$P/macos/commit"
echo "$D" > "$P/old/commit"
# A test with steps and texts per test: passed; failed; skipped; passed with no step; passed
# with no text; passed on linux and failed on macos.
pw_test() { # <title> <status> <expectedStatus> <result status> <steps json> <texts json>
  printf '{"title": "%s", "tests": [{"projectName": "light", "status": "%s", "expectedStatus": "%s", "annotations": [], "results": [{"status": "%s", "steps": %s, "annotations": %s}]}]}' "$@"
}
# see_json <text>...: annotations as step() and see() record them; `step:<title>` is an action.
see_json() {
  sep=""
  printf '['
  for t in "$@"; do
    case "$t" in
      step:*) printf '%s{"type": "step", "description": "%s"}' "$sep" "${t#step:}" ;;
      *) printf '%s{"type": "see", "description": "%s"}' "$sep" "$t" ;;
    esac
    sep=", "
  done
  printf ']'
}
{
  printf '{"config": {"metadata": {"commit": "%s"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$C"
  pw_test "the draft opens beside Hyper" expected passed passed \
    '[{"title": "With a mail thread open in Waiting, click Draft", "steps": [{"title": "inner detail"}]}, {"title": "Press Enter"}]' \
    "$(see_json "step:With a mail thread open in Waiting, click Draft" "Reply to" "Save draft" "step:Press Enter")"
  printf ', '
  pw_test "a failing draft" unexpected passed failed '[{"title": "STEP OF A FAILED TEST"}]' "$(see_json "step:STEP OF A FAILED TEST" "TEXT OF A FAILED TEST")"
  printf ', '
  pw_test "a skipped draft" skipped skipped skipped '[]' '[]'
  printf ', '
  pw_test "no step named" expected passed passed '[]' "$(see_json "Something")"
  printf ', '
  pw_test "no text seen" expected passed passed '[{"title": "STEP WITHOUT A TEXT"}]' "$(see_json "step:STEP WITHOUT A TEXT")"
  printf ', '
  pw_test "split across runners" expected passed passed '[{"title": "STEP OF A SPLIT TEST"}]' "$(see_json "step:STEP OF A SPLIT TEST" "TEXT OF A SPLIT TEST")"
  printf ', '
  pw_test "an error caught inside" expected passed passed '[{"title": "STEP THAT ERRED", "steps": [{"title": "inner", "error": {"message": "x"}}]}]' "$(see_json "step:STEP THAT ERRED" "TEXT AFTER AN ERROR")"
  printf ', '
  pw_test "twice named" expected passed passed '[{"title": "STEP OF A TWIN"}]' "$(see_json "step:STEP OF A TWIN" "TEXT OF A TWIN")"
  printf ', '
  pw_test "twice named" expected passed passed '[{"title": "STEP OF THE OTHER TWIN"}]' "$(see_json "step:STEP OF THE OTHER TWIN" "TEXT OF THE OTHER TWIN")"
  printf ', '
  pw_test "a skipped step" expected passed passed '[{"title": "STEP THAT WAS SKIPPED"}]' "$(see_json "TEXT BESIDE A SKIPPED STEP")"
  printf ']}]}\n'
} > "$P/linux/pages.playwright.json"
{
  printf '{"config": {"metadata": {"commit": "%s"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$C"
  pw_test "split across runners" unexpected passed failed '[{"title": "STEP OF A SPLIT TEST"}]' '[]'
  printf ']}]}\n'
} > "$P/macos/pages.playwright.json"
{
  printf '{"config": {"metadata": {"commit": "%s"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$D"
  pw_test "only on the old build" expected passed passed '[{"title": "STEP FROM ANOTHER COMMIT"}]' "$(see_json "step:STEP FROM ANOTHER COMMIT" "TEXT FROM ANOTHER COMMIT")"
  printf ']}]}\n'
} > "$P/old/pages.playwright.json"

cat > "$work/repo/specs/1-demo/live-check.md" << 'EOF'
# Live check: demo

Words here are never printed for the owner: PROSE A PERSON WROTE.

### AC-1
reason: P4
machine: the draft opens beside Hyper
differs: on your own mail account, with a real thread
minutes: 2

### AC-2
reason: P4
machine: a failing draft

### AC-3
reason: P3
machine: a skipped draft

### AC-4
reason: P4
machine: renamed and gone

### AC-5
reason: P4
machine: only on the old build

### AC-6
reason: P3
machine: no step named

### AC-7
reason: P3
machine: no text seen

### AC-8
reason: P3
machine: split across runners

### AC-9
reason: P99
machine: the draft opens beside Hyper

### AC-10
reason: P3
machine: an error caught inside

### AC-11
reason: P3
machine: twice named

### AC-12
reason: P3
machine: a skipped step

### AC-13 (headset)
reason: P1
machine: the draft opens beside Hyper
EOF

sout="$work/steps.out"
status=0
RIG_LEDGER_QUARANTINE="$work/quarantine.txt" sh "$ledger" --root "$work/repo" --reports "$P" --steps "$work/repo/specs/1-demo" --build "$C" > "$sout" 2>&1 || status=$?

first=$(head -n 1 "$sout")
if [ "$first" = "Build $C: 1 step, about 2 minutes" ]; then ok "AC-20 the list starts with the build, the count and the minutes"; else not_ok "AC-20 the list starts with the build, the count and the minutes"; echo "#   got: $first"; fi
has "AC-20 what to do is the test's own step names" "$sout" "   - With a mail thread open in Waiting, click Draft"
has "AC-20 in the test's order" "$sout" "   - Press Enter"
lacks "AC-20 a nested step is not a separate action" "$sout" "inner detail"
has "AC-20 what to expect is the texts the test recorded" "$sout" 'You should see: "Reply to", "Save draft"'
has "AC-20 the one line a person wrote is marked" "$sout" "(the one line a person wrote): on your own mail account, with a real thread"
lacks "AC-20 no other prose from live-check.md" "$sout" "PROSE A PERSON WROTE"
lacks "AC-20 nothing from a failed test" "$sout" "OF A FAILED TEST"
lacks "AC-20 nothing from a test of another commit" "$sout" "FROM ANOTHER COMMIT"
lacks "AC-20 nothing from a test that failed on one runner" "$sout" "OF A SPLIT TEST"
lacks "AC-20 nothing from a test that recorded no text" "$sout" "STEP WITHOUT A TEXT"
has "AC-20 a failed test is not ready" "$sout" "- AC-2: its test 'pages::a failing draft' failed"
has "AC-20 a skipped test is not ready" "$sout" "- AC-3: its test 'pages::a skipped draft' not run"
has "AC-20 a test that did not run is not ready" "$sout" "- AC-4: its test 'renamed and gone' did not run on 1111111"
has "AC-20 a test that ran only on another commit is not ready" "$sout" "- AC-5: its test 'only on the old build' did not run on 1111111 (reports exist for 2222222)"
has "AC-20 a test with no step is not ready" "$sout" "- AC-6: its test 'pages::no step named' passed but records no step"
has "AC-20 a step in the report that step() did not record is not ready" "$sout" "- AC-12: its test 'pages::a skipped step' passed but records no step"
lacks "AC-20 nothing from a step that was skipped" "$sout" "STEP THAT WAS SKIPPED"
has "AC-20 a block whose heading is not an id is not ready, not dropped" "$sout" "- '### AC-13 (headset)': a block's heading must be one criterion's id"
has "AC-20 a test with no text is not ready" "$sout" "- AC-7: its test 'pages::no text seen' passed but records no text"
has "AC-20 a test failed on one runner is not ready" "$sout" "- AC-8: its test 'pages::split across runners' failed"
has "AC-20 a reason off the closed list is not ready" "$sout" "- AC-9: reason 'P99' is not a code"
has "AC-20 a test with a step that erred is not ready" "$sout" "- AC-10: its test 'pages::an error caught inside' passed but one of its steps recorded an error"
lacks "AC-20 nothing from a step that erred" "$sout" "STEP THAT ERRED"
has "AC-20 two tests of one name are not ready" "$sout" "- AC-11: its test 'pages::twice named' failed"
lacks "AC-20 nothing from either twin" "$sout" "TWIN"
has "AC-20 the not-ready count" "$sout" "Not ready, for the coordinator: 12"
if [ "$status" -eq 1 ]; then ok "AC-20 exits 1 when a step is not ready"; else not_ok "AC-20 exits 1 when a step is not ready"; echo "#   exit $status"; fi

# The same steps for the old build: only the step whose test ran on that build is printed.
RIG_LEDGER_QUARANTINE="$work/quarantine.txt" sh "$ledger" --root "$work/repo" --reports "$P" --steps "$work/repo/specs/1-demo" --build "$D" > "$work/steps-old.out" 2>&1 || true
has "AC-20 for another build, only its own test's step" "$work/steps-old.out" "Build $D: 1 step, about 1 minute"
has "AC-20 for another build, this build's tests are not ready" "$work/steps-old.out" "- AC-1: its test 'the draft opens beside Hyper' did not run on 2222222 (reports exist for 1111111)"
lacks "AC-20 for another build, no step of this one is printed" "$work/steps-old.out" "With a mail thread open"

# ------------------------------------------------------------------ AC-21: tags on new specs

T="$work/tags"
mkdir -p "$T/specs/10-old" "$T/specs/20-new" "$T/specs/30-new-bad" "$T/specs/31-new-unread"
cat > "$T/specs/tags-not-checked.txt" << 'EOF'
# Specs that existed before slice 3
10-old
EOF
printf -- '- **AC-1** An old criterion with no tag.\n' > "$T/specs/10-old/spec.md"
cat > "$T/specs/20-new/spec.md" << 'EOF'
- **AC-1** Tagged. `[check: a::b, c::d]`
- **AC-2** Tagged over two lines. `[needs a person: P2, about 5
  minutes]`
- **AC-3** `[job: spec tags]` `[record: docs/results/<date>-x.md]` `[needs his Mac: M]`
EOF
mv "$T/specs/30-new-bad" "$T/specs/30-hold"
status=0
sh "$ledger" --root "$T" --check-tags > "$work/tags-good.out" 2>&1 || status=$?
if [ "$status" -eq 0 ]; then ok "AC-21 an old untagged spec and a new tagged one pass"; else not_ok "AC-21 an old untagged spec and a new tagged one pass"; sed 's/^/#   /' "$work/tags-good.out"; fi

mv "$T/specs/30-hold" "$T/specs/30-new-bad"
cat > "$T/specs/30-new-bad/spec.md" << 'EOF'
- **AC-1** Tagged. `[check: a::b]`
- **AC-2** A new criterion with no tag.
- **AC-3** A tag of no known kind. `[checks: a::b]`
- **AC-4** A code off the list. `[needs a person: P8]`
- **AC-5** A record outside the results. `[record: notes/x.md]`
- **AC-6a** A lettered criterion with no tag.
- AC-7 a bullet read as a criterion: none is lost.
- **AC-x** A bullet that starts like a criterion and is not one.
EOF
mkdir -p "$T/specs/31-new-unread"
echo "AC-1 written in a form that is not a bullet. [check: a::b]" > "$T/specs/31-new-unread/spec.md"
status=0
sh "$ledger" --root "$T" --check-tags > "$work/tags-bad.out" 2>&1 || status=$?
if [ "$status" -eq 1 ]; then ok "AC-21 a new spec with an untagged criterion fails the check"; else not_ok "AC-21 a new spec with an untagged criterion fails the check"; echo "#   exit $status"; fi
has "AC-21 the untagged criterion is named" "$work/tags-bad.out" "specs/30-new-bad/spec.md: AC-2 has no tag"
has "AC-21 a tag of no known kind is named" "$work/tags-bad.out" "specs/30-new-bad/spec.md: AC-3 has a tag of no known kind '[checks: ...]'"
has "AC-21 a code off the list is named" "$work/tags-bad.out" "AC-4 needs a person with 'P8'"
has "AC-21 a record outside docs/results is named" "$work/tags-bad.out" "AC-5 records 'notes/x.md'"
has "AC-21 a lettered criterion with no tag is named" "$work/tags-bad.out" "specs/30-new-bad/spec.md: AC-6a has no tag"
has "AC-21 a bullet that looks like a criterion and is not read is named" "$work/tags-bad.out" "specs/30-new-bad/spec.md:8: a bullet that starts like a criterion"
has "AC-21 a new spec whose criteria cannot be read is named" "$work/tags-bad.out" "specs/31-new-unread/spec.md: names AC-n but holds no criterion"
lacks "AC-21 a spec added before is not checked" "$work/tags-bad.out" "10-old"
lacks "AC-21 a well-tagged criterion is not named" "$work/tags-bad.out" "AC-1 "

echo "10-old" > "$T/specs/tags-not-checked.txt"
echo "40-gone" >> "$T/specs/tags-not-checked.txt"
rm -rf "$T/specs/30-new-bad"
status=0
sh "$ledger" --root "$T" --check-tags > "$work/tags-gone.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -q "'40-gone' is no spec folder" "$work/tags-gone.out"; then ok "AC-21 the list of older specs names only specs that exist"; else not_ok "AC-21 the list of older specs names only specs that exist"; sed 's/^/#   /' "$work/tags-gone.out"; fi

# The list of specs that predate the tags is frozen: the 24 that were there when slice 3 merged.
frozen="151-voice-edits 166-gmail-approvals 182-trace-store 200-diagnostics 232-calendar 235-insights 25-dictation-core 257-ui-framework 267-ground-truth-samples 27-voice-commands 271-chat 381-mail-triage 382-linear 391-dot-quick-sheet 507-deep-runs-trial 560-provider-layer 567-choices 577-draft-in-sheet 92-daily-tasks 93-personal-dictionary 96-provider-settings 97-google-connectors 98-home-window research-focus"
listed=$(grep -v '^#' "$root/specs/tags-not-checked.txt" | grep . | sort | tr '\n' ' ' | sed 's/ $//')
# shellcheck disable=SC2086 # split on purpose: one name a word
want=$(printf '%s\n' $frozen | sort | tr '\n' ' ' | sed 's/ $//')
if [ "$listed" = "$want" ]; then ok "AC-21 the list of older specs never grows"; else not_ok "AC-21 the list of older specs never grows"; echo "#   specs/tags-not-checked.txt differs from the 24 frozen names"; fi

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed" >&2
  exit 1
fi
