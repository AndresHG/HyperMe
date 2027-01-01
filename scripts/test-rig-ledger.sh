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
{"config": {"metadata": {"commit": "$C", "snapshots": "compared"}},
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
{"config": {"metadata": {"commit": "$D", "snapshots": "compared"}},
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
{"config": {"metadata": {"commit": "", "snapshots": "compared"}},
 "suites": [{"title": "n.spec.mjs", "specs": [
  {"title": "no commit of its own", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
# A page report written while images were being updated (`npm run update`).
cat > "$R/linux/updated.playwright.json" << EOF
{"config": {"metadata": {"commit": "$C", "snapshots": "compared"}, "updateSnapshots": "all"},
 "suites": [{"title": "u.spec.mjs", "specs": [
  {"title": "looks right", "tests": [
    {"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
# Two page tests of one name in one report (two files, same title).
cat > "$R/linux/twice.playwright.json" << EOF
{"config": {"metadata": {"commit": "$C", "snapshots": "compared"}},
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
  "run view") echo '{"jobs": [{"name": "Rust (linux)", "steps": [{"name": "replay suite under 10 s", "conclusion": "success"}, {"name": "release tree", "conclusion": "failure"}, {"name": "never ran", "conclusion": "skipped"}]}, {"name": "CI gate", "conclusion": "skipped", "steps": []}]}' ;;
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
# A draft's grey gate is a skipped job, which GitHub lists with no steps.
# shellcheck disable=SC2016 # the backquotes are Markdown, written as they are
echo '- **AC-1** `[job: CI gate]`' > "$work/repo/specs/3-job/spec.md"
RIG_LEDGER_GH="$work/gh" sh "$ledger" --root "$work/repo" --reports "$R" --commit "$C" "$work/repo/specs/3-job" > "$work/job3.out" 2>&1 || true
expect "a grey CI gate (skipped, as a draft's) is not run, never passed" "$work/job3.out" AC-1 "not run"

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
  printf '{"config": {"metadata": {"commit": "%s", "snapshots": "compared"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$C"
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
  printf '{"config": {"metadata": {"commit": "%s", "snapshots": "compared"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$C"
  pw_test "split across runners" unexpected passed failed '[{"title": "STEP OF A SPLIT TEST"}]' '[]'
  printf ']}]}\n'
} > "$P/macos/pages.playwright.json"
{
  printf '{"config": {"metadata": {"commit": "%s", "snapshots": "compared"}}, "suites": [{"title": "pages.spec.mjs", "specs": [' "$D"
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

# ------------------------------------------------------------------ T-2: CI's reports (issue 764)
# Plan docs/plans/2026-12-10-test-system.md, item T-2, AC-1 to AC-6. The costly mistake is the
# same: a "passed" for a check that did not run.

M=3333333ccccccccccccccccccccccccccccccccc   # a pull request's merge commit, the one CI tests
H=4444444ddddddddddddddddddddddddddddddddd   # the pull request's head it was made from

# T-2 AC-1: the folder a CI job writes (--ci-folder), then its reports, read for the head.
CI="$work/ci-set"
status=0
GITHUB_SHA=$M RIG_HEAD=$H GITHUB_RUN_ID=777 GITHUB_RUN_ATTEMPT=2 \
  sh "$ledger" --ci-folder macos --reports "$CI" > "$work/ci-folder.out" 2>&1 || status=$?
if [ "$status" -eq 0 ] && [ "$(cat "$CI/macos/commit")" = "$(printf '%s\n%s' "$M" "$H")" ]; then
  ok "T-2 AC-1 a CI folder names the merge commit, then the head"
else
  not_ok "T-2 AC-1 a CI folder names the merge commit, then the head"; sed 's/^/#   /' "$work/ci-folder.out" "$CI/macos/commit"
fi
has "T-2 AC-1 a CI folder names its run and attempt" "$CI/macos/run" "run 777 attempt 2"
GITHUB_SHA=$M RIG_HEAD=$M sh "$ledger" --ci-folder linux --reports "$CI" > /dev/null 2>&1 || true
if [ "$(cat "$CI/linux/commit")" = "$M" ]; then ok "T-2 AC-1 a push names its one commit once"; else not_ok "T-2 AC-1 a push names its one commit once"; fi
status=0
GITHUB_SHA="" RIG_HEAD=$H sh "$ledger" --ci-folder bad --reports "$CI" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 2 ] && [ ! -e "$CI/bad" ]; then ok "T-2 AC-1 no folder without the commit it tests"; else not_ok "T-2 AC-1 no folder without the commit it tests"; fi
status=0
GITHUB_SHA=$M sh "$ledger" --ci-folder ../up --reports "$CI" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 2 ]; then ok "T-2 AC-1 a runner name is a plain name"; else not_ok "T-2 AC-1 a runner name is a plain name"; fi

# The shapes CI uploads, as downloaded: JUnit and Swift on macos, a page report naming the merge
# commit, a shell script's record.
cat > "$CI/macos/tests.junit.xml" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run"><testsuite name="hyperme-ci" tests="1" failures="0">
  <testcase name="seam::tests::from_ci" classname="hyperme-ci" time="0.01"/>
</testsuite></testsuites>
EOF
cat > "$CI/macos/bubble.swift.txt" << 'EOF'
Test Suite 'All tests' started at 2026-12-10 10:00:00.000.
Test Suite 'HyperMeBubblePackageTests.xctest' started at 2026-12-10 10:00:00.000.
Test Case '-[HyperMeBubbleTests.CiTests testFromCi]' passed (0.010 seconds).
Test Suite 'HyperMeBubblePackageTests.xctest' passed at 2026-12-10 10:00:00.100.
Test Suite 'All tests' passed at 2026-12-10 10:00:00.100.
EOF
mkdir -p "$CI/pages"
printf '%s\n%s\n' "$M" "$H" > "$CI/pages/commit"
cat > "$CI/pages/pages.playwright.json" << EOF
{"config": {"metadata": {"commit": "$M", "snapshots": "compared"}},
 "suites": [{"title": "pages.spec.mjs", "specs": [
  {"title": "ci page", "tests": [{"projectName": "light", "status": "expected", "expectedStatus": "passed", "results": [{"status": "passed", "steps": []}]}]}]}]}
EOF
printf '# scripts/test-ci-demo.sh\nok from ci\n# exit 0\n' > "$CI/linux/scripts__test-ci-demo.sh.tap"
printf '%s\n%s\n' "$M" "$H" > "$CI/linux/commit"
mkdir -p "$work/repo/specs/2-ci"
cat > "$work/repo/specs/2-ci/spec.md" << 'EOF'
- **AC-1** JUnit from CI. `[check: seam::from_ci]`
- **AC-2** Swift from CI. `[check: CiTests::testFromCi]`
- **AC-3** A page from CI, run on the merge commit. `[check: pages::ci page]`
- **AC-4** A shell script from CI. `[check: scripts/test-ci-demo.sh]`
EOF
for want in "$H" "$M"; do
  status=0
  sh "$ledger" --root "$work/repo" --reports "$CI" --commit "$want" --no-github "$work/repo/specs/2-ci" > "$work/ci.out" 2>&1 || status=$?
  if [ "$status" -eq 0 ] && [ "$(grep -c ' passed ' "$work/ci.out")" -eq 4 ]; then
    ok "T-2 AC-1 a downloaded set is read for $(printf '%.7s' "$want")"
  else
    not_ok "T-2 AC-1 a downloaded set is read for $(printf '%.7s' "$want")"; sed 's/^/#   /' "$work/ci.out"
  fi
done
sh "$ledger" --root "$work/repo" --reports "$CI" --commit "$H" --no-github "$work/repo/specs/2-ci" > "$work/ci.out" 2>&1 || true
has "T-2 AC-1 a result read for the head says it ran on the merge commit" "$work/ci.out" "macos, run 777 attempt 2, 3333333, the merge commit of 4444444"
status=0
sh "$ledger" --root "$work/repo" --reports "$CI" --commit "$D" --no-github "$work/repo/specs/2-ci" > "$work/ci-other.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && [ "$(grep -c ' not run ' "$work/ci-other.out")" -eq 4 ]; then ok "T-2 AC-1 a downloaded set is not read for another commit"; else not_ok "T-2 AC-1 a downloaded set is not read for another commit"; sed 's/^/#   /' "$work/ci-other.out"; fi
# A page report of the merge commit in a folder that does not say it was made from the head.
mkdir -p "$work/ci-loose/pages"
echo "$M" > "$work/ci-loose/pages/commit"
cp "$CI/pages/pages.playwright.json" "$work/ci-loose/pages/"
sh "$ledger" --root "$work/repo" --reports "$work/ci-loose" --commit "$H" --no-github "$work/repo/specs/2-ci" > "$work/ci-loose.out" 2>&1 || true
expect "T-2 AC-1 a merge commit's page report needs its folder to name the head" "$work/ci-loose.out" AC-3 "not run"

# T-2 AC-2: --from-ci, with a stand-in for gh and the set above as the run's artifacts.
cp -R "$CI" "$work/artifacts"
# It answers only the exact calls the ledger should make, with the repository named in each; any
# other call fails and is logged (the verifier of PR 875: a stand-in that ignored its arguments
# let a call without the workflow pass).
cat > "$work/gh-ci" << EOF
#!/bin/sh
echo "\$*" >> "$work/gh-ci.log"
runs="repos/owner/name/actions/workflows/ci.yml/runs?head_sha=$H&per_page=100"
case "\$*" in
  "repo view --json nameWithOwner -q .nameWithOwner") echo owner/name ;;
  "api \$runs") cat << 'JSON'
{"workflow_runs": [
 {"id": 900, "status": "completed", "conclusion": "failure", "created_at": "2026-12-10T09:00:00Z", "event": "pull_request", "run_attempt": 1, "path": ".github/workflows/ci.yml", "head_repository": {"full_name": "owner/name"}},
 {"id": 901, "status": "completed", "conclusion": "success", "created_at": "2026-12-10T10:00:00Z", "event": "pull_request", "run_attempt": 2, "path": ".github/workflows/ci.yml", "head_repository": {"full_name": "Owner/Name"}},
 {"id": 902, "status": "in_progress", "conclusion": null, "created_at": "2026-12-10T11:00:00Z", "event": "pull_request", "run_attempt": 1, "path": ".github/workflows/ci.yml", "head_repository": {"full_name": "owner/name"}},
 {"id": 903, "status": "completed", "conclusion": "success", "created_at": "2026-12-10T12:00:00Z", "event": "pull_request", "run_attempt": 1, "path": ".github/workflows/ci.yml", "head_repository": {"full_name": "someone/fork"}},
 {"id": 904, "status": "completed", "conclusion": "success", "created_at": "2026-12-10T13:00:00Z", "event": "pull_request", "run_attempt": 1, "path": ".github/workflows/other.yml", "head_repository": {"full_name": "owner/name"}}]}
JSON
  ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?head_sha="*"&per_page=100") echo '{"workflow_runs": []}' ;;
  "api --paginate repos/owner/name/actions/runs/901/artifacts --jq .artifacts[] | {name, expired}")
    printf '%s\n' '{"name":"rig-reports-macos","expired":false}' '{"name":"rig-reports-linux","expired":false}' '{"name":"rig-reports-pages","expired":false}' '{"name":"rig-reports-swift-macos","expired":true}' '{"name":"tested-tree-abc","expired":false}' '{"name":"rig-reports-../x","expired":false}' ;;
  "run download 901 --repo owner/name --name "*" --dir "*)
    name=\$7; dir=\$9
    mkdir -p "\$dir" && cp -R "$work/artifacts/\${name#rig-reports-}/." "\$dir/" ;;
  *) echo "UNEXPECTED \$*" >> "$work/gh-ci.log"; exit 1 ;;
esac
EOF
chmod +x "$work/gh-ci"
mkdir -p "$work/repo/target/rig-reports-ci/$H/stale"
echo "$H" > "$work/repo/target/rig-reports-ci/$H/stale/commit"
printf '# scripts/test-left-over.sh\nok left over\n# exit 0\n' > "$work/repo/target/rig-reports-ci/$H/stale/x.tap"
cat >> "$work/repo/specs/2-ci/spec.md" << 'EOF'
- **AC-5** Only in a folder left from an earlier download. `[check: scripts/test-left-over.sh]`
EOF
status=0
RIG_LEDGER_GH="$work/gh-ci" sh "$ledger" --root "$work/repo" --from-ci "$H" --no-github "$work/repo/specs/2-ci" > "$work/from-ci.out" 2>&1 || status=$?
expect "T-2 AC-2 JUnit fetched from CI" "$work/from-ci.out" AC-1 "passed"
expect "T-2 AC-2 Swift fetched from CI" "$work/from-ci.out" AC-2 "passed"
expect "T-2 AC-2 a page fetched from CI" "$work/from-ci.out" AC-3 "passed"
expect "T-2 AC-2 a shell record fetched from CI" "$work/from-ci.out" AC-4 "passed"
expect "T-2 AC-2 a folder left from an earlier download is not read" "$work/from-ci.out" AC-5 "not run"
has "T-2 AC-2 the newest finished run is read" "$work/from-ci.out" "CI run 901 (pull_request, attempt 2, success)"
has "T-2 AC-2 a newer run not finished is noted" "$work/from-ci.out" "a newer CI run of this commit has not finished"
has "T-2 AC-2 an expired artifact is named" "$work/from-ci.out" "artifact 'rig-reports-swift-macos' has expired"
has "T-2 AC-2 a runner name that climbs is refused" "$work/from-ci.out" "artifact 'rig-reports-../x' not read"
lacks "T-2 AC-2 an older run is never downloaded" "$work/gh-ci.log" "run download 900"
lacks "T-2 AC-2 a fork's run of the same commit is never read" "$work/gh-ci.log" "runs/903"
lacks "T-2 AC-2 another workflow's run is never read" "$work/gh-ci.log" "runs/904"
lacks "T-2 AC-2 every call to GitHub is one the ledger means to make" "$work/gh-ci.log" "UNEXPECTED"
has "T-2 AC-2 a merge commit that cannot be fetched is said so" "$work/from-ci.out" "the merge commit $(printf '%.7s' "$M") could not be fetched"
lacks "T-2 AC-2 another kind of artifact is never downloaded" "$work/gh-ci.log" "tested-tree"
if [ "$status" -eq 1 ]; then ok "T-2 AC-2 exits 1 when a line is not passed"; else not_ok "T-2 AC-2 exits 1 when a line is not passed"; echo "#   exit $status"; fi
status=0
RIG_LEDGER_GH="$work/gh-ci" sh "$ledger" --root "$work/repo" --from-ci "$D" --no-github "$work/repo/specs/2-ci" > "$work/from-ci-none.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -q "no finished CI run" "$work/from-ci-none.out"; then ok "T-2 AC-2 a commit with no finished run is said so"; else not_ok "T-2 AC-2 a commit with no finished run is said so"; sed 's/^/#   /' "$work/from-ci-none.out"; fi
status=0
RIG_LEDGER_GH=false sh "$ledger" --root "$work/repo" --from-ci "$H" "$work/repo/specs/2-ci" > "$work/from-ci-down.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -q "could not ask GitHub" "$work/from-ci-down.out"; then ok "T-2 AC-2 GitHub out of reach is said so"; else not_ok "T-2 AC-2 GitHub out of reach is said so"; sed 's/^/#   /' "$work/from-ci-down.out"; fi
# GitHub naming no plain owner/name for the checkout: nothing is asked with it (the verifier of
# PR 876, L6).
cat > "$work/gh-bad" << EOF
#!/bin/sh
echo "\$*" >> "$work/gh-bad.log"
[ "\$1 \$2" = "repo view" ] && echo "not a/repo name" && exit 0
exit 1
EOF
chmod +x "$work/gh-bad"
status=0
RIG_LEDGER_GH="$work/gh-bad" sh "$ledger" --root "$work/repo" --from-ci "$H" --no-github "$work/repo/specs/2-ci" > "$work/from-ci-bad.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -q "GitHub named no repository" "$work/from-ci-bad.out"; then ok "T-2 AC-2 a repository name that is not owner/name is refused"; else not_ok "T-2 AC-2 a repository name that is not owner/name is refused"; sed 's/^/#   /' "$work/from-ci-bad.out"; fi
lacks "T-2 AC-2 nothing is asked with a malformed repository name" "$work/gh-bad.log" "api"
status=0
sh "$ledger" --root "$work/repo" --from-ci "$H" --reports "$CI" "$work/repo/specs/2-ci" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 2 ]; then ok "T-2 AC-2 --from-ci takes no other reports folder"; else not_ok "T-2 AC-2 --from-ci takes no other reports folder"; fi

# T-2 AC-2: the merge commit a pull request's jobs ran on is fetched from origin (the verifier of
# PR 875: skipping the fetch failed no case). The origin has a commit the clone lacks.
O="$work/origin"
mkdir -p "$O/specs/5-fetch"
cat > "$O/specs/5-fetch/spec.md" << 'EOF'
- **AC-1** `[check: scripts/test-fetched.sh]`
EOF
printf '/target/\n' > "$O/.gitignore"
git -C "$O" init -q && git -C "$O" add -A && git -C "$O" -c user.name=t -c user.email=t@example.invalid commit -qm base
git -C "$O" config uploadpack.allowAnySHA1InWant true
FH=$(git -C "$O" rev-parse HEAD)
git clone -q "$O" "$work/clone"
git -C "$O" checkout -q -b merged && git -C "$O" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m "the merge commit"
FM=$(git -C "$O" rev-parse HEAD)
mkdir -p "$work/fetch-art/linux"
printf '%s\n%s\n' "$FM" "$FH" > "$work/fetch-art/linux/commit"
printf '# scripts/test-fetched.sh\nok fetched\n# exit 0\n' > "$work/fetch-art/linux/scripts__test-fetched.sh.tap"
cat > "$work/gh-fetch" << EOF
#!/bin/sh
case "\$*" in
  "repo view --json nameWithOwner -q .nameWithOwner") echo owner/name ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?head_sha=$FH&per_page=100")
    echo '{"workflow_runs": [{"id": 7, "status": "completed", "conclusion": "success", "created_at": "2026-12-10T09:00:00Z", "event": "pull_request", "run_attempt": 1, "path": ".github/workflows/ci.yml", "head_repository": {"full_name": "owner/name"}}]}' ;;
  "api --paginate repos/owner/name/actions/runs/7/artifacts --jq .artifacts[] | {name, expired}") echo '{"name":"rig-reports-linux","expired":false}' ;;
  "run download 7 --repo owner/name --name rig-reports-linux --dir "*) mkdir -p "\$9" && cp -R "$work/fetch-art/linux/." "\$9/" ;;
  *) exit 1 ;;
esac
EOF
chmod +x "$work/gh-fetch"
if git -C "$work/clone" cat-file -e "$FM^{commit}" 2> /dev/null; then not_ok "T-2 AC-2 the clone lacks the merge commit before"; else ok "T-2 AC-2 the clone lacks the merge commit before"; fi
RIG_LEDGER_GH="$work/gh-fetch" sh "$ledger" --root "$work/clone" --from-ci "$FH" --no-github "$work/clone/specs/5-fetch" > "$work/fetch.out" 2>&1 || true
if git -C "$work/clone" cat-file -e "$FM^{commit}" 2> /dev/null; then ok "T-2 AC-2 the merge commit is fetched"; else not_ok "T-2 AC-2 the merge commit is fetched"; sed 's/^/#   /' "$work/fetch.out"; fi
lacks "T-2 AC-2 a fetched merge commit is not called missing" "$work/fetch.out" "could not be fetched"
expect "T-2 AC-2 a record of the merge commit counts for the head" "$work/fetch.out" AC-1 "passed"

# T-2 AC-3: a page report run with --ignore-snapshots. The page tests' file is read at the
# report's commit, from a repository made here.
G="$work/git"
mkdir -p "$G/app/ui-tests" "$G/specs/3-look"
cat > "$G/app/ui-tests/look.mjs" << 'EOF'
import { expect } from '@playwright/test';
export async function look(page, name) { await expect(page).toHaveScreenshot(name); }
EOF
cat > "$G/app/ui-tests/pages.spec.mjs" << 'EOF'
import { expect, test } from '@playwright/test';
import { look } from './look.mjs';

async function shoot(page) {
  await expect(page).toHaveScreenshot('x.png');
}
async function twice(page) {
  await shoot(page);
}

test('behaviour only', async ({ page }) => {
  await expect(page.getByText('Hi')).toBeVisible();
});

test('compares directly', async ({ page }) => {
  await expect(page).toHaveScreenshot('a.png');
});

test('through a helper', async ({ page }) => {
  await twice(page);
});

test('through an import', async ({ page }) => {
  await look(page, 'b.png');
});

for (const name of ['one', 'two']) {
  test(`loop ${name}`, async ({ page }) => {
    await expect(page).toHaveScreenshot(`${name}.png`);
  });
}

test('broken image test', async ({ page }) => {
  await expect(page).toHaveScreenshot('c.png');
});

test('a local first', async ({ page }) => {
  const row = page.getByRole('row');
  await expect(row).toBeVisible();
  await expect(page).toHaveScreenshot('d.png');
});

test.describe('group', () => {
  const peek = async (page) => {
    await expect(page).toHaveScreenshot('e.png');
  };
  test('nested helper', async ({ page }) => {
    await peek(page);
  });
});
EOF
# A file of the same name at the repository's root, with no image in it: never read for the page tests.
printf "import { test } from '@playwright/test';\n" > "$G/pages.spec.mjs"
git -C "$G" init -q && git -C "$G" add -A && git -C "$G" -c user.name=t -c user.email=t@example.invalid commit -qm look
L=$(git -C "$G" rev-parse HEAD)
spec_line() { grep -n "test(.$1" "$G/app/ui-tests/pages.spec.mjs" | head -1 | cut -d: -f1; }
look_report() { # <commit> <snapshots or "">
  meta="\"commit\": \"$1\""
  [ -n "$2" ] && meta="$meta, \"snapshots\": \"$2\""
  printf '{"config": {"rootDir": "/__w/hyperme/hyperme/app/ui-tests", "metadata": {%s}}, "suites": [{"title": "pages.spec.mjs", "file": "pages.spec.mjs", "specs": [' "$meta"
  sep=""
  for t in "behaviour only" "compares directly" "through a helper" "through an import" "loop one" "loop two" "broken image test" "a local first" "nested helper"; do
    case "$t" in loop*) l=$(spec_line 'loop') ;; *) l=$(spec_line "$t") ;; esac
    st=expected; rs=passed
    [ "$t" = "broken image test" ] && st=unexpected && rs=failed
    printf '%s{"title": "%s", "file": "pages.spec.mjs", "line": %s, "tests": [{"projectName": "light", "status": "%s", "expectedStatus": "passed", "results": [{"status": "%s", "steps": []}]}]}' "$sep" "$t" "$l" "$st" "$rs"
    sep=", "
  done
  printf ']}]}\n'
}
cat > "$G/specs/3-look/spec.md" << 'EOF'
- **AC-1** `[check: pages::behaviour only]`
- **AC-2** `[check: pages::compares directly]`
- **AC-3** `[check: pages::through a helper]`
- **AC-4** `[check: pages::through an import]`
- **AC-5** `[check: pages::loop two]`
- **AC-6** `[check: pages::broken image test]`
- **AC-7** `[check: pages::a local first]`
- **AC-8** `[check: pages::nested helper]`
EOF
for mode in ignored compared none unread; do
  mkdir -p "$work/look-$mode/linux"
  echo "$L" > "$work/look-$mode/linux/commit"
  case "$mode" in
    none) look_report "$L" "" ;;
    unread) look_report "$L" "ignored" | sed "s|/__w/hyperme/hyperme/app/ui-tests|/nowhere|; s|pages.spec.mjs\"|gone.spec.mjs\"|g" ;;
    *) look_report "$L" "$mode" ;;
  esac > "$work/look-$mode/linux/pages.playwright.json"
  sh "$ledger" --root "$G" --reports "$work/look-$mode" --commit "$L" --no-github "$G/specs/3-look" > "$work/look-$mode.out" 2>&1 || true
done
expect "T-2 AC-3 ignored: a test that compares no image keeps its pass" "$work/look-ignored.out" AC-1 "passed"
expect "T-2 AC-3 ignored: a direct image comparison is not run" "$work/look-ignored.out" AC-2 "not run"
has "T-2 AC-3 ignored: the reason is given" "$work/look-ignored.out" "its image comparison did not run (snapshots ignored)"
expect "T-2 AC-3 ignored: a comparison two helpers down is not run" "$work/look-ignored.out" AC-3 "not run"
expect "T-2 AC-3 ignored: a comparison in an imported helper is not run" "$work/look-ignored.out" AC-4 "not run"
expect "T-2 AC-3 ignored: a test made in a loop is not run" "$work/look-ignored.out" AC-5 "not run"
expect "T-2 AC-3 ignored: a failed test stays failed" "$work/look-ignored.out" AC-6 "failed"
expect "T-2 AC-3 ignored: a comparison after a local const is not run" "$work/look-ignored.out" AC-7 "not run"
expect "T-2 AC-3 ignored: a comparison in a helper inside a group is not run" "$work/look-ignored.out" AC-8 "not run"
expect "T-2 AC-3 compared: an image comparison passes" "$work/look-compared.out" AC-2 "passed"
expect "T-2 AC-3 compared: through an import passes" "$work/look-compared.out" AC-4 "passed"
expect "T-2 AC-3 a report that does not say it compared: not run" "$work/look-none.out" AC-2 "not run"
expect "T-2 AC-3 a report that does not say it compared: behaviour passes" "$work/look-none.out" AC-1 "passed"
expect "T-2 AC-3 ignored and its file unreadable: even behaviour is not run" "$work/look-unread.out" AC-1 "not run"
has "T-2 AC-3 ignored and its file unreadable: said so" "$work/look-unread.out" "its test files cannot be read at"

# T-2 AC-4: Swift judged per test bundle. One bundle finished; the next crashed after a pass.
SW="$work/swift"
mkdir -p "$SW/macos"
echo "$C" > "$SW/macos/commit"
cat > "$SW/macos/two.swift.txt" << 'EOF'
Test Suite 'All tests' started at 2026-12-10 10:00:00.000.
Test Suite 'FirstPackageTests.xctest' started at 2026-12-10 10:00:00.000.
Test Suite 'KeptTests' started at 2026-12-10 10:00:00.000.
Test Case '-[FirstTests.KeptTests testKept]' passed (0.010 seconds).
Test Suite 'KeptTests' passed at 2026-12-10 10:00:00.100.
Test Suite 'FirstPackageTests.xctest' passed at 2026-12-10 10:00:00.100.
Test Suite 'SecondPackageTests.xctest' started at 2026-12-10 10:00:00.200.
Test Suite 'CrashTests' started at 2026-12-10 10:00:00.200.
Test Case '-[SecondTests.CrashTests testBeforeCrash]' passed (0.010 seconds).
Test Suite 'CrashTests' passed at 2026-12-10 10:00:00.300.
Test Case '-[SecondTests.CrashTests testCrashes]' started.
Fatal error: Unexpectedly found nil
EOF
cat > "$work/repo/specs/2-ci/spec.md" << 'EOF'
- **AC-1** `[check: KeptTests::testKept]`
- **AC-2** `[check: CrashTests::testBeforeCrash]`
EOF
sh "$ledger" --root "$work/repo" --reports "$SW" --commit "$C" --no-github "$work/repo/specs/2-ci" > "$work/swift.out" 2>&1 || true
expect "T-2 AC-4 a case of a bundle that finished passes" "$work/swift.out" AC-1 "passed"
expect "T-2 AC-4 a passed case of a bundle that crashed is failed" "$work/swift.out" AC-2 "failed"
has "T-2 AC-4 the bundle that did not finish is named" "$work/swift.out" "the test bundle SecondPackageTests.xctest did not finish"

# T-2 AC-5: a -dirty build, an empty commit, and prose steps (#764's comments).
DT="$work/t2-dirty"
mkdir -p "$DT/local" "$DT/blank"
echo "$C-dirty" > "$DT/local/commit"
cp "$R/linux/core.cargo.txt" "$DT/local/"
: > "$DT/blank/commit"
cp "$R/linux/core.cargo.txt" "$DT/blank/"
cat > "$work/repo/specs/2-ci/spec.md" << 'EOF'
- **AC-1** `[check: store::keeps_order]`
EOF
sh "$ledger" --root "$work/repo" --reports "$DT" --commit "$C" --no-github "$work/repo/specs/2-ci" > "$work/dirty.out" 2>&1 || true
has "T-2 AC-5 a -dirty report says it ran on a dirty build" "$work/dirty.out" "local/core.cargo.txt: not read, it ran on 1111111-dirty, not 1111111"
expect "T-2 AC-5 a -dirty report is not read" "$work/dirty.out" AC-1 "not run"
printf '### AC-1\nreason: P4\nmachine: store::keeps_order\n' > "$work/repo/specs/2-ci/live-check.md"
sh "$ledger" --root "$work/repo" --reports "$DT" --steps "$work/repo/specs/2-ci" --build "$C" > "$work/dirty-steps.out" 2>&1 || true
has "T-2 AC-5 steps name a dirty build and a report with no commit" "$work/dirty-steps.out" "(reports exist for 1111111-dirty, reports of no known commit)"
lacks "T-2 AC-5 no empty commit in the list" "$work/dirty-steps.out" "exist for ,"
printf '# Live check\n\n1. Open Home and press the key.\n2. You should see it.\n' > "$work/repo/specs/2-ci/live-check.md"
status=0
sh "$ledger" --root "$work/repo" --reports "$DT" --steps "$work/repo/specs/2-ci" --build "$C" > "$work/prose.out" 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -q "holds no '### AC-n' block: its steps, if any, cannot be read" "$work/prose.out"; then
  ok "T-2 AC-5 prose steps the ledger cannot read are not ready"
else
  not_ok "T-2 AC-5 prose steps the ledger cannot read are not ready"; sed 's/^/#   /' "$work/prose.out"
fi

# T-2 AC-6: a P1 or P2 script prints its own steps with --steps, and the ledger uses them. A
# repository made here holds a stand-in script; its record is made at the commit checked out.
S="$work/stand"
mkdir -p "$S/scripts" "$S/specs/4-head"
cat > "$S/scripts/test-headset.sh" << 'EOF'
#!/bin/bash
# Run by bash, never by sh (which is bash in POSIX mode on a Mac).
{ [ -n "${BASH_VERSION:-}" ] && ! shopt -qo posix; } || { echo "not ok run by bash"; exit 1; }
if [[ "${1:-}" == --steps ]]; then
  echo "step: Put the headset on and connect it"
  echo "step: Hold the key and say the test sentence"
  echo "see: The pill shows Recording"
  exit 0
fi
echo "ok measured the start"
EOF
cat > "$S/scripts/test-junk.sh" << 'EOF'
#!/bin/sh
[ "${1:-}" = --steps ] && { echo "Do this, then that."; exit 0; }
echo "ok fine"
EOF
cat > "$S/specs/4-head/live-check.md" << 'EOF'
### AC-1
reason: P1
machine: scripts/test-headset.sh
differs: with your own headset

### AC-2
reason: P2
machine: scripts/test-junk.sh

### AC-3
reason: P2
machine: scripts/test-never-ran.sh
EOF
printf '/target/\n' > "$S/.gitignore"
git -C "$S" init -q && git -C "$S" add -A && git -C "$S" -c user.name=t -c user.email=t@example.invalid commit -qm stand
B=$(git -C "$S" rev-parse HEAD)
status=0
sh "$ledger" --root "$S" --runner local --record-shell "$S/scripts/test-headset.sh" > "$work/rec.out" 2>&1 || status=$?
if [ "$status" -eq 0 ] && grep -qx "ok measured the start" "$S/target/rig-reports/local/scripts__test-headset.sh.tap"; then
  ok "T-2 AC-6 a bash script is recorded with bash"
else
  not_ok "T-2 AC-6 a bash script is recorded with bash"; sed 's/^/#   /' "$work/rec.out"
fi
sh "$ledger" --root "$S" --runner local --record-shell "$S/scripts/test-junk.sh" > /dev/null 2>&1 || true
sh "$ledger" --root "$S" --steps "$S/specs/4-head" --build "$B" > "$work/script-steps.out" 2>&1 || true
has "T-2 AC-6 the script's own steps, in its order" "$work/script-steps.out" "   - Put the headset on and connect it"
has "T-2 AC-6 the script's second step" "$work/script-steps.out" "   - Hold the key and say the test sentence"
has "T-2 AC-6 what to see comes from the script" "$work/script-steps.out" 'You should see: "The pill shows Recording"'
has "T-2 AC-6 the machine half is the script" "$work/script-steps.out" "Machine half: scripts/test-headset.sh, passed on"
has "T-2 AC-6 a script whose --steps prints anything else is not ready" "$work/script-steps.out" "- AC-2: 'scripts/test-junk.sh --steps' printed a line that is neither"
has "T-2 AC-6 a script that never ran is not ready" "$work/script-steps.out" "- AC-3: its script 'scripts/test-never-ran.sh' not run"
# The same record, but the script ended with exit 1 after its cases: the crashed-script rule.
sed -i.bak 's/^# exit 0$/# exit 1/' "$S/target/rig-reports/local/scripts__test-headset.sh.tap"
sh "$ledger" --root "$S" --steps "$S/specs/4-head" --build "$B" > "$work/script-crashed.out" 2>&1 || true
has "T-2 AC-6 a script that failed after its cases is not ready" "$work/script-crashed.out" "- AC-1: its script 'scripts/test-headset.sh' failed"
lacks "T-2 AC-6 nothing from a script that failed" "$work/script-crashed.out" "Put the headset on"
mv "$S/target/rig-reports/local/scripts__test-headset.sh.tap.bak" "$S/target/rig-reports/local/scripts__test-headset.sh.tap"
# The checkout moved on: the script's words may no longer be the ones that ran.
echo more >> "$S/specs/4-head/live-check.md"
sh "$ledger" --root "$S" --steps "$S/specs/4-head" --build "$B" > "$work/script-moved.out" 2>&1 || true
has "T-2 AC-6 steps are read only from the build's own checkout" "$work/script-moved.out" "the steps of 'scripts/test-headset.sh' are read from the checkout, which is at $(printf '%.7s' "$B")-dirty"
lacks "T-2 AC-6 nothing from another checkout" "$work/script-moved.out" "Put the headset on"
git -C "$S" checkout -q -- specs
# A script's record that came through a merge commit: its steps are read from the build only
# when the script there is the same as in the merge commit that ran (the review of PR 875).
base=$(git -C "$S" symbolic-ref --short HEAD)
git -C "$S" checkout -q -b later
sed -i.bak 's/Put the headset on and connect it/Words that changed on master/' "$S/scripts/test-headset.sh" && rm "$S/scripts/test-headset.sh.bak"
git -C "$S" -c user.name=t -c user.email=t@example.invalid commit -qam "script changed"
MC=$(git -C "$S" rev-parse HEAD)
git -C "$S" checkout -q -b other "$B"
echo note > "$S/other.txt" && git -C "$S" add other.txt
git -C "$S" -c user.name=t -c user.email=t@example.invalid commit -qm "another file"
MS=$(git -C "$S" rev-parse HEAD)
git -C "$S" checkout -q "$base"
for m in changed same unknown; do
  mkdir -p "$work/via-$m/linux"
  case "$m" in changed) mc=$MC ;; same) mc=$MS ;; unknown) mc=eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ;; esac
  printf '%s\n%s\n' "$mc" "$B" > "$work/via-$m/linux/commit"
  cp "$S/target/rig-reports/local/scripts__test-headset.sh.tap" "$work/via-$m/linux/"
  sh "$ledger" --root "$S" --reports "$work/via-$m" --steps "$S/specs/4-head" --build "$B" > "$work/via-$m.out" 2>&1 || true
done
has "T-2 AC-6 a script changed in the merge commit that ran is not ready" "$work/via-changed.out" "differs from the one that ran in the merge commit"
lacks "T-2 AC-6 no words from a script that did not run" "$work/via-changed.out" "Put the headset on"
has "T-2 AC-6 the same script in the merge commit gives its steps" "$work/via-same.out" "   - Put the headset on and connect it"
has "T-2 AC-6 a merge commit this checkout lacks is not ready" "$work/via-unknown.out" "which this checkout does not have"
lacks "T-2 AC-6 no words without the merge commit" "$work/via-unknown.out" "Put the headset on"
# Recording into a CI folder keeps its two lines (merge commit, then head) and checks the first.
mkdir -p "$work/stand-ci/linux"
printf '%s\n%s\n' "$B" "$H" > "$work/stand-ci/linux/commit"
sh "$ledger" --root "$S" --reports "$work/stand-ci" --runner linux --record-shell "$S/scripts/test-junk.sh" > /dev/null 2>&1 || true
if [ "$(cat "$work/stand-ci/linux/commit")" = "$(printf '%s\n%s' "$B" "$H")" ] && [ -s "$work/stand-ci/linux/scripts__test-junk.sh.tap" ]; then ok "T-2 AC-1 a record keeps the CI folder's two commits"; else not_ok "T-2 AC-1 a record keeps the CI folder's two commits"; fi
printf '%s\n%s\n' "$D" "$B" > "$work/stand-ci/linux/commit"
status=0
sh "$ledger" --root "$S" --reports "$work/stand-ci" --runner linux --record-shell "$S/scripts/test-junk.sh" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 2 ]; then ok "T-2 AC-1 a record refuses a folder whose tested commit is another"; else not_ok "T-2 AC-1 a record refuses a folder whose tested commit is another"; fi

# Issue 1496, AC-3: a report that comes in parts, one runner folder each (`e2e-1of2`, `e2e-2of2`). A
# part that was lost, or left no report, makes the run a failed one: `e2e::*` cannot pass on the
# part that is there, and a test of the lost part is not run.
P="$work/parts"
mkdir -p "$P/specs/5-parts"
# shellcheck disable=SC2016 # the backquotes are the spec's own
printf -- '- **AC-1** In the first half. `[check: e2e::in_one]`\n- **AC-2** In the second. `[check: e2e::in_two]`\n- **AC-3** All. `[check: e2e::*]`\n' > "$P/specs/5-parts/spec.md"
part() { # <folder> <commit> <test, or empty for a run lost before its report> [<the report's part line>]
  mkdir -p "$P/reports/$1"
  echo "$2" > "$P/reports/$1/commit"
  if [ -n "$3" ]; then printf '# e2e\n%sok %s\n# exit 0\n' "${4:+$4
}" "$3" > "$P/reports/$1/e2e.tap"; fi
}
judge_parts() { sh "$ledger" --root "$P" --reports "$P/reports" --no-github --commit "$C" "$P/specs/5-parts" > "$P/out" 2>&1 || true; }
part e2e-1of2 "$C" in_one
part e2e-2of2 "$C" in_two
judge_parts
expect "1496 AC-3 both halves there: the first's test passed" "$P/out" AC-1 passed
expect "1496 AC-3 both halves there: the second's test passed" "$P/out" AC-2 passed
expect "1496 AC-3 both halves there: all of them passed" "$P/out" AC-3 passed
for lost in gone unwritten stale; do
  rm -r "$P/reports/e2e-2of2"
  case "$lost" in unwritten) part e2e-2of2 "$C" "" ;; stale) part e2e-2of2 "$D" in_two ;; esac
  judge_parts
  expect "1496 AC-3 the second half's report $lost: its test is not run" "$P/out" AC-2 "not run"
  expect "1496 AC-3 the second half's report $lost: the run failed" "$P/out" AC-3 failed
  has "1496 AC-3 the second half's report $lost: the ledger says which half" "$P/out" "part 2 of 2 left no report"
  part e2e-2of2 "$C" ""
done
# The folder's name is not the only evidence: `gh run download` names it after the artifact, and a
# person may name it anything. The report says its own part (scripts/rig-e2e.sh writes the line).
# parts_are <case> <passed|failed> [<text the ledger must say>]: judges the folders made since the last.
parts_are() {
  judge_parts
  expect "1496 AC-3 $1" "$P/out" AC-3 "$2"
  if [ -n "${3:-}" ]; then has "1496 AC-3 $1: the ledger says why" "$P/out" "$3"; fi
  rm -r "$P/reports"
}
rm -r "$P/reports"
part rig-reports-e2e-1of2 "$C" in_one
parts_are "one half alone, in the artifact's own folder name" failed "part 2 of 2 left no report"
part e2e "$C" in_one "# part 1 of 2"
parts_are "one half alone, in a folder named e2e" failed "part 2 of 2 left no report"
part rig-reports-e2e-1of2 "$C" in_one "# part 1 of 2"
part rig-reports-e2e-2of2 "$C" in_two "# part 2 of 2"
parts_are "both halves, in the artifacts' own folder names" passed
part one "$C" in_one "# part 1 of 2"
part two "$C" in_two "# part 2 of 2"
parts_are "both halves, in folders of any name" passed
part e2e "$C" in_one "# part 1 of 2"
part e2e "$C" in_two "# part 2 of 2"
parts_are "the second half written over the first in one folder" failed "part 1 of 2 left no report"
part e2e-1of2 "$C" in_one "# part 2 of 2"
part e2e-2of2 "$C" in_two "# part 2 of 2"
parts_are "a report and its folder that name different parts" failed "the report says part 2 of 2, its folder e2e-1of2"
part local "$C" in_one
parts_are "a whole run by hand, which names no part" passed

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed" >&2
  exit 1
fi
