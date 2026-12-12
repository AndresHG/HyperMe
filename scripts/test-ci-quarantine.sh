#!/bin/sh
# Tests scripts/ci-quarantine.sh (issue 679). The costly mistakes: an entry that quarantines more
# than the one test it names, and an entry that stays for ever.
#
#   sh scripts/test-ci-quarantine.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
failures=0
today=2026-12-08

run() {
  QUARANTINE_FILE="$work/list" QUARANTINE_TODAY="$today" sh "$root/scripts/ci-quarantine.sh" "$@"
}

# accepts <name> <line>: the list holding only this line passes the check.
accepts() {
  printf '%s\n' "$2" > "$work/list"
  if ! run check > /dev/null 2>&1; then
    echo "FAIL: $1: expected the check to pass" >&2
    failures=$((failures + 1))
  fi
}

# refuses <name> <words expected in the message> <line>
refuses() {
  printf '%s\n' "$3" > "$work/list"
  if out=$(run check 2>&1); then
    echo "FAIL: $1: expected the check to fail" >&2
    failures=$((failures + 1))
  elif ! printf '%s' "$out" | grep -q "$2"; then
    echo "FAIL: $1: expected a message with '$2', got: $out" >&2
    failures=$((failures + 1))
  fi
}

good="macos hyperme-core::trace_store tests::newest_first @someone #656"

# AC-1, AC-3: a whole entry, in date.
accepts "an entry that expires today" "$good 2026-12-08"
accepts "an entry that expires in 14 days" "$good 2026-12-22"
accepts "platform linux" "linux hyperme-core a::b @someone #1 2026-12-10"
accepts "platform all" "all hyperme-core a::b @someone #1 2026-12-10"

# AC-3: no owner, no issue, no date, a date that passed, a date too far ahead.
refuses "expired yesterday" "expired on 2026-12-07" "$good 2026-12-07"
refuses "15 days ahead" "more than 14 days ahead" "$good 2026-12-23"
refuses "next year" "more than 14 days ahead" "$good 2027-12-08"
refuses "no date" "six fields" "$good"
refuses "no owner" "six fields" "macos hyperme-core a::b #656 2026-12-10"
refuses "an owner without @" "owner must be" "macos hyperme-core a::b someone #656 2026-12-10"
refuses "an owner that is only @" "owner must be" "macos hyperme-core a::b @ #656 2026-12-10"
refuses "an issue without #" "issue must be" "macos hyperme-core a::b @someone 656 2026-12-10"
refuses "an issue that is not a number" "issue must be" "macos hyperme-core a::b @someone #soon 2026-12-10"
refuses "an issue that is only #" "issue must be" "macos hyperme-core a::b @someone # 2026-12-10"
refuses "a date in another form" "YYYY-MM-DD" "macos hyperme-core a::b @someone #1 10/12/2026"
refuses "a day that does not exist" "not a date" "macos hyperme-core a::b @someone #1 2026-12-32"
refuses "a seventh field" "six fields" "$good 2026-12-10 please"
refuses "an unknown platform" "platform must be" "windows hyperme-core a::b @someone #1 2026-12-10"

# The costly mistake: only an exact name, never a pattern or a piece of filter.
refuses "a pattern for the test" "not a test's full path" "all hyperme-core * @someone #1 2026-12-10"
refuses "a regular expression" "not a test's full path" "all hyperme-core /store.*/ @someone #1 2026-12-10"
refuses "a filter inside the test" "not a test's full path" "all hyperme-core a)|all( @someone #1 2026-12-10"
refuses "a pattern for the binary" "not a test program's name" "all hyperme-* a::b @someone #1 2026-12-10"
refuses "a filter inside the binary" "not a test program's name" "all x)|all( a::b @someone #1 2026-12-10"
accepts "a crate's unit tests" "all hyperme-core a::b @someone #1 2026-12-10"
accepts "a program of the crate" "all hyperme-app::bin/hyperme a::b @someone #1 2026-12-10"

# Issue 734, AC-2: page and Swift entries, checked by the same rules. Until issue 784 they are not left
# out of a job or run apart, and they never reach the Rust filters.
accepts "734: a page test" "pages pages.spec.mjs home-today-and-hints @someone #1 2026-12-10"
accepts "734: a Swift test" "swift HyperMeBubbleTests BubbleTests/testDragMovesThePanel @someone #1 2026-12-10"
refuses "734: an expired page entry" "expired on 2026-12-07" "pages pages.spec.mjs home-today-and-hints @someone #1 2026-12-07"
refuses "734: a Swift entry too far ahead" "more than 14 days ahead" "swift HyperMeBubbleTests BubbleTests/testA @someone #1 2026-12-23"
refuses "734: a page entry without an owner" "owner must be" "pages pages.spec.mjs home-today-and-hints someone #1 2026-12-10"
refuses "734: a page file that does not exist" "no page test file" "pages nosuch.spec.mjs home @someone #1 2026-12-10"
refuses "734: a page file outside the page tests" "no page test file" "pages ../web/x.spec.mjs home @someone #1 2026-12-10"
refuses "734: a page file that is not a spec" "no page test file" "pages playwright.config.mjs home @someone #1 2026-12-10"
refuses "734: a page title with a pattern" "not a page test's exact title" "pages pages.spec.mjs home.* @someone #1 2026-12-10"
refuses "734: a page title with a regular expression" "not a page test's exact title" "pages pages.spec.mjs ^home\$ @someone #1 2026-12-10"
refuses "734: a Swift target that does not exist" "no Swift test target" "swift NoSuchTests BubbleTests/testA @someone #1 2026-12-10"
refuses "734: a folder of the package that holds no Swift tests" "no Swift test target" "swift HyperReferences BubbleTests/testA @someone #1 2026-12-10"
refuses "734: a Swift class without a test" "not a Swift test's exact name" "swift HyperMeBubbleTests BubbleTests @someone #1 2026-12-10"
refuses "734: a Swift name with a pattern" "not a Swift test's exact name" "swift HyperMeBubbleTests BubbleTests/test.* @someone #1 2026-12-10"
refuses "734: a Swift Testing name" "not a Swift test's exact name" "swift HyperMeBubbleTests Suite/check() @someone #1 2026-12-10"
refuses "734: a Rust name for a page" "not a page test's exact title" "pages pages.spec.mjs a::b @someone #1 2026-12-10"
refuses "734: a page file under linux" "not a test program's name" "linux pages.spec.mjs home @someone #1 2026-12-10"
accepts "spec 671 R-10: a live check" "live live focus_stays @someone #1 2026-12-10"
refuses "spec 671 R-10: a live check not in the list" "no check 'nosuch'" "live live nosuch @someone #1 2026-12-10"
refuses "spec 671 R-10: a live entry with another binary" "must be 'live'" "live hyperme-core focus_stays @someone #1 2026-12-10"
refuses "spec 671 R-10: an expired live entry" "expired on 2026-12-07" "live live focus_stays @someone #1 2026-12-07"
printf '%s\n' "live live focus_stays @someone #1 2026-12-10" "all hyperme-core a::b @someone #1 2026-12-10" > "$work/list"
[ "$(run live)" = focus_stays ] || { echo "FAIL: spec 671 R-10: live lists its checks only: $(run live)" >&2; failures=$((failures + 1)); }
for platform in linux macos; do
  [ "$(run entries $platform)" = "binary_id(=hyperme-core) & test(=a::b)" ] \
    || { echo "FAIL: spec 671 R-10: a live entry reached the $platform filters" >&2; failures=$((failures + 1)); }
done
cat > "$work/list" <<LIST
pages pages.spec.mjs home-today-and-hints @someone #1 2026-12-10
swift HyperMeBubbleTests BubbleTests/testA @someone #1 2026-12-10
all hyperme-core a::b @someone #1 2026-12-10
LIST
for platform in linux macos; do
  [ "$(run entries $platform)" = "binary_id(=hyperme-core) & test(=a::b)" ] \
    || { echo "FAIL: 734: a page or Swift entry reached the $platform filters: $(run entries $platform)" >&2; failures=$((failures + 1)); }
done
printf '%s\n' "pages pages.spec.mjs home-today-and-hints @someone #1 2026-12-10" "pages pages.spec.mjs home-today-and-hints @other #2 2026-12-11" > "$work/list"
if out=$(run check 2>&1) || ! printf '%s' "$out" | grep -q 'listed twice'; then
  echo "FAIL: 734: the same page test twice: expected the check to fail and say so: $out" >&2
  failures=$((failures + 1))
fi

# Clear messages for two easy mistakes (the verifier of #779): Windows line endings, and a
# comment after an entry. Both were refused before, with a message that did not say why.
printf '%s\r\n' "$good 2026-12-10" > "$work/list"
if out=$(run check 2>&1) || ! printf '%s' "$out" | grep -q 'Windows line endings'; then
  echo "FAIL: CRLF: expected the check to fail and name the line endings: $out" >&2
  failures=$((failures + 1))
fi
refuses "a comment after an entry" "a comment goes on a line of its own" "$good 2026-12-10 # flaky since Monday"

# The same test twice.
printf '%s\n%s\n' "$good 2026-12-10" "$good 2026-12-11" > "$work/list"
if out=$(run check 2>&1) || ! printf '%s' "$out" | grep -q 'listed twice'; then
  echo "FAIL: the same test twice: expected the check to fail and say so: $out" >&2
  failures=$((failures + 1))
fi
# The same test name in two programs of one crate is two tests, and each entry names one.
printf '%s\n%s\n' "all hyperme-core::github_mirrors a_partial_answer_closes_nothing @someone #1 2026-12-10" \
  "all hyperme-core::linear_mirrors a_partial_answer_closes_nothing @someone #1 2026-12-10" > "$work/list"
run check > /dev/null 2>&1 || { echo "FAIL: one name in two programs: expected the check to pass" >&2; failures=$((failures + 1)); }
[ "$(run entries linux | head -1)" = "binary_id(=hyperme-core::github_mirrors) & test(=a_partial_answer_closes_nothing)" ] \
  || { echo "FAIL: the filter does not name the program: $(run entries linux)" >&2; failures=$((failures + 1)); }

# AC-5: an empty list, and one with only comments and blank lines, passes and excludes nothing.
: > "$work/list"
[ -z "$(run exclude linux)" ] || { echo "FAIL: an empty list excludes something" >&2; failures=$((failures + 1)); }
printf '# a comment\n\n   # another\n' > "$work/list"
run check > /dev/null 2>&1 || { echo "FAIL: comments only: expected the check to pass" >&2; failures=$((failures + 1)); }
[ -z "$(run exclude macos)" ] || { echo "FAIL: comments only excludes something" >&2; failures=$((failures + 1)); }
[ -z "$(run entries macos)" ] || { echo "FAIL: comments only lists an entry" >&2; failures=$((failures + 1)); }

# AC-2: the filters, by platform. Each names one test program and one exact test.
cat > "$work/list" <<LIST
# two entries
macos hyperme-core::trace_store newest_first @someone #656 2026-12-10
all hyperme-app pill::tests::opens @other #700 2026-12-12
linux hyperme-providers oauth::tests::port @other #701 2026-12-12
LIST
want_macos="binary_id(=hyperme-core::trace_store) & test(=newest_first)
binary_id(=hyperme-app) & test(=pill::tests::opens)"
[ "$(run entries macos)" = "$want_macos" ] || { echo "FAIL: entries macos: $(run entries macos)" >&2; failures=$((failures + 1)); }
want_linux="binary_id(=hyperme-app) & test(=pill::tests::opens)
binary_id(=hyperme-providers) & test(=oauth::tests::port)"
[ "$(run entries linux)" = "$want_linux" ] || { echo "FAIL: entries linux: $(run entries linux)" >&2; failures=$((failures + 1)); }
want_exclude="(binary_id(=hyperme-app) & test(=pill::tests::opens)) | (binary_id(=hyperme-providers) & test(=oauth::tests::port))"
[ "$(run exclude linux)" = "$want_exclude" ] || { echo "FAIL: exclude linux: $(run exclude linux)" >&2; failures=$((failures + 1)); }

# AC-3: a list that is out of date gives no filters at all, so the test step cannot run on it.
printf '%s\n' "$good 2026-12-01" > "$work/list"
if run exclude macos > /dev/null 2>&1 || run entries macos > /dev/null 2>&1; then
  echo "FAIL: an expired list still gave filters" >&2
  failures=$((failures + 1))
fi

# AC-2, AC-4: the report. A stand-in for `cargo nextest` exits as nextest would: 0 for a pass,
# 100 for a failed test, 4 when the filter matches no test.
cat > "$work/nextest" <<'STUB'
#!/bin/sh
for arg in "$@"; do last=$arg; done
echo "$last" >> "$STUB_LOG"
echo "$*" >> "$STUB_LOG.args"
cat > /dev/null  # a program that reads its input must not swallow the rest of the list
case "$*" in
  *--features*) features=yes ;;
  *) features=no ;;
esac
case "$features:$last" in
  no:*only_with_features*) exit 4 ;;
  yes:*only_with_features* | yes:*fails_with_features*) exit 100 ;;
  no:*broken_with_features*) exit 4 ;;
  yes:*broken_with_features*) exit 101 ;;
  no:*fails_with_features*) exit 0 ;;
esac
case "$last" in
  *passes*) exit 0 ;;
  *fails*) exit 100 ;;
  *does_not_build*) exit 101 ;;
  *) exit 4 ;;
esac
STUB
chmod +x "$work/nextest"
report() {
  : > "$work/log"
  : > "$work/log.args"
  STUB_LOG="$work/log" QUARANTINE_NEXTEST="$work/nextest" GITHUB_STEP_SUMMARY="$work/summary" run report "$1"
}
cat > "$work/list" <<LIST
all hyperme-core a::fails @someone #2 2026-12-10
all hyperme-core a::passes @someone #1 2026-12-10
macos hyperme-core a::fails_on_the_mac @someone #3 2026-12-10
LIST
: > "$work/summary"
if ! out=$(report linux 2>&1); then
  echo "FAIL: a failing quarantined test failed the report: $out" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q '::warning::Quarantined test failed (it does not block): binary_id(=hyperme-core) & test(=a::fails)' \
  || { echo "FAIL: no warning for the failed test: $out" >&2; failures=$((failures + 1)); }
[ "$(wc -l < "$work/log" | tr -d ' ')" = 2 ] || { echo "FAIL: linux ran $(cat "$work/log")" >&2; failures=$((failures + 1)); }
{ grep -q 'failed.*a::fails' "$work/summary" && grep -q 'passed this time.*a::passes' "$work/summary"; } \
  || { echo "FAIL: the summary: $(cat "$work/summary")" >&2; failures=$((failures + 1)); }
# Each test is run on its own, by its exact name.
grep -qx 'binary_id(=hyperme-core) & test(=a::passes)' "$work/log" \
  || { echo "FAIL: the filter passed to nextest: $(cat "$work/log")" >&2; failures=$((failures + 1)); }
# An entry that matches no test fails the report.
printf '%s\n' "all hyperme-core a::renamed_away @someone #1 2026-12-10" > "$work/list"
if out=$(report linux 2>&1); then
  echo "FAIL: an entry that matches no test passed the report" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q '::error::Quarantine entry matches no test' \
  || { echo "FAIL: no error for the dead entry: $out" >&2; failures=$((failures + 1)); }
# A test that could not be run at all (the build failed, say) fails the report: only a failed
# test is a warning.
printf '%s\n' "all hyperme-core a::does_not_build @someone #1 2026-12-10" > "$work/list"
if out=$(report linux 2>&1); then
  echo "FAIL: a test that could not be run passed the report" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q '::error::Could not run the quarantined test (nextest exit code 101)' \
  || { echo "FAIL: no error for the test that could not run: $out" >&2; failures=$((failures + 1)); }
# An expired list is not run at all.
printf '%s\n' "all hyperme-core a::passes @someone #1 2026-12-01" > "$work/list"
if report linux > /dev/null 2>&1 || [ -s "$work/log" ]; then
  echo "FAIL: an expired list was run" >&2
  failures=$((failures + 1))
fi

# Issue 731, AC-1: a quarantined hyperme-devtrace test is also run with the developer trace
# features on Linux, where CI tests them, and that result is reported. A test that exists only
# with the features is run there and is not "matches no test".
devtrace_features=$(sed -n 's/^devtrace_features=//p' "$root/scripts/ci-quarantine.sh")
cat > "$work/list" <<LIST
all hyperme-devtrace export::tests::fails_with_features @someone #1 2026-12-10
linux hyperme-devtrace::otlp only_with_features @someone #1 2026-12-10
LIST
: > "$work/summary"
if ! out=$(report linux 2>&1); then
  echo "FAIL: 731: a quarantined devtrace test failed the report: $out" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q "::warning::Quarantined test failed (it does not block): binary_id(=hyperme-devtrace) & test(=export::tests::fails_with_features) with --features $devtrace_features" \
  || { echo "FAIL: 731: no warning for the with-features failure: $out" >&2; failures=$((failures + 1)); }
printf '%s' "$out" | grep -q "passed this time: binary_id(=hyperme-devtrace) & test(=export::tests::fails_with_features)\$" \
  || { echo "FAIL: 731: the run without features is not reported: $out" >&2; failures=$((failures + 1)); }
printf '%s' "$out" | grep -q "::warning::Quarantined test failed (it does not block): binary_id(=hyperme-devtrace::otlp) & test(=only_with_features) with --features" \
  || { echo "FAIL: 731: a test that exists only with the features was not reported: $out" >&2; failures=$((failures + 1)); }
printf '%s' "$out" | grep -q "Exists only with the developer trace features, so not run without them: binary_id(=hyperme-devtrace::otlp) & test(=only_with_features)" \
  || { echo "FAIL: 731: no word on the run without features of a feature-only test: $out" >&2; failures=$((failures + 1)); }
grep -q "^run .*-p hyperme-devtrace --features $devtrace_features .*-E binary_id(=hyperme-devtrace) & test(=export::tests::fails_with_features)\$" "$work/log.args" \
  || { echo "FAIL: 731: the with-features run: $(cat "$work/log.args")" >&2; failures=$((failures + 1)); }
grep -q "with --features.*fails_with_features\|fails_with_features.*with --features" "$work/summary" \
  || { echo "FAIL: 731: the summary lacks the with-features line: $(cat "$work/summary")" >&2; failures=$((failures + 1)); }
# On the Mac the features are not tested, so a devtrace test runs once, without them; the
# feature-only test is linux and is not run there.
if ! out=$(report macos 2>&1); then
  echo "FAIL: 731: the macOS report failed: $out" >&2
  failures=$((failures + 1))
fi
if grep -q -- '--features' "$work/log.args" || grep -q only_with_features "$work/log"; then
  echo "FAIL: 731: the macOS report ran the features: $(cat "$work/log.args")" >&2
  failures=$((failures + 1))
fi
# A feature-only test whose build with the features fails is an error, not a pass.
printf '%s\n' "linux hyperme-devtrace a::broken_with_features @someone #1 2026-12-10" > "$work/list"
if out=$(report linux 2>&1); then
  echo "FAIL: 731: a with-features build that fails passed the report" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q "::error::Could not run the quarantined test (nextest exit code 101): binary_id(=hyperme-devtrace) & test(=a::broken_with_features) with --features" \
  || { echo "FAIL: 731: no error for the with-features build that fails: $out" >&2; failures=$((failures + 1)); }
if printf '%s' "$out" | grep -q "Exists only with"; then
  echo "FAIL: 731: a test whose build fails is said to exist with the features: $out" >&2
  failures=$((failures + 1))
fi
# A devtrace entry that matches no test in either run is still an error, said once.
printf '%s\n' "all hyperme-devtrace a::renamed_away @someone #1 2026-12-10" > "$work/list"
if out=$(report linux 2>&1); then
  echo "FAIL: 731: a devtrace entry matching no test passed the report" >&2
  failures=$((failures + 1))
fi
[ "$(printf '%s\n' "$out" | grep -c '::error::Quarantine entry matches no test')" = 1 ] \
  || { echo "FAIL: 731: expected one 'matches no test' error: $out" >&2; failures=$((failures + 1)); }
# The features the report uses are the ones CI's developer trace step tests.
grep -q "cargo nextest run -p hyperme-devtrace --features $devtrace_features " "$root/.github/workflows/ci.yml" \
  || { echo "FAIL: 731: ci.yml's devtrace step does not use the report's features '$devtrace_features'" >&2; failures=$((failures + 1)); }
# A quarantined test that is not of hyperme-devtrace runs once, without features.
printf '%s\n' "all hyperme-devtrace-extra a::passes @someone #1 2026-12-10" > "$work/list"
report linux > /dev/null 2>&1 || true
if grep -q -- '--features' "$work/log.args"; then
  echo "FAIL: 731: another crate's test ran with the features: $(cat "$work/log.args")" >&2
  failures=$((failures + 1))
fi

# The report runs nextest with the quarantine profile, and that profile stops a test that hangs
# (AC-2: a hanging quarantined test must not hold the job until it turns red).
grep -q -- '--profile quarantine' "$root/scripts/ci-quarantine.sh" \
  || { echo "FAIL: the report does not use the quarantine profile" >&2; failures=$((failures + 1)); }
sed -n '/^\[profile\.quarantine\]/,/^\[/p' "$root/.config/nextest.toml" | grep -q '^slow-timeout = .*terminate-after' \
  || { echo "FAIL: .config/nextest.toml has no time limit in [profile.quarantine]" >&2; failures=$((failures + 1)); }

# Issue 733: `run` is the blocking test command, shared by CI and scripts/release-macos.sh. It
# leaves the quarantined tests out and passes nextest's exit code on, so a red test stays red.
cat > "$work/blocking" <<'STUB'
#!/bin/sh
printf '%s\n' "$*" > "$STUB_LOG"
exit "${STUB_EXIT:-0}"
STUB
chmod +x "$work/blocking"
# blocking <platform> [stub exit code]. `env`, because `VAR=value function` keeps VAR set
# after the function in a POSIX shell.
blocking() {
  env STUB_LOG="$work/blocking.log" STUB_EXIT="${2:-0}" QUARANTINE_NEXTEST="$work/blocking" \
    QUARANTINE_FILE="$work/list" QUARANTINE_TODAY="$today" sh "$root/scripts/ci-quarantine.sh" run "$1"
}
printf '%s\n' "macos hyperme-core a::b @someone #1 2026-12-10" "linux hyperme-app c::d @someone #2 2026-12-10" > "$work/list"
blocking macos || { echo "FAIL: 733: run macos failed on a pass" >&2; failures=$((failures + 1)); }
[ "$(cat "$work/blocking.log")" = "run --locked --no-fail-fast -E not ((binary_id(=hyperme-core) & test(=a::b)))" ] \
  || { echo "FAIL: 733: run macos ran: $(cat "$work/blocking.log")" >&2; failures=$((failures + 1)); }
status=0
blocking linux 100 > /dev/null 2>&1 || status=$?
[ "$status" = 100 ] || { echo "FAIL: 733: a failed test gave exit code $status, not nextest's 100" >&2; failures=$((failures + 1)); }
: > "$work/list"
: > "$work/blocking.log"
blocking linux || { echo "FAIL: 733: run with an empty list failed" >&2; failures=$((failures + 1)); }
[ "$(cat "$work/blocking.log")" = "run --locked --no-fail-fast" ] \
  || { echo "FAIL: 733: an empty list ran: $(cat "$work/blocking.log")" >&2; failures=$((failures + 1)); }
status=0
blocking linux 100 > /dev/null 2>&1 || status=$?
[ "$status" = 100 ] || { echo "FAIL: 733: with an empty list a failed test gave exit code $status, not 100" >&2; failures=$((failures + 1)); }
printf '%s\n' "all hyperme-core a::b @someone #1 2026-12-01" > "$work/list"
: > "$work/blocking.log"
if blocking linux > /dev/null 2>&1 || [ -s "$work/blocking.log" ]; then
  echo "FAIL: 733: run went on with an expired list" >&2
  failures=$((failures + 1))
fi
# AC-1: CI's two test steps and the release run this one command.
for platform in linux macos; do
  grep -q "run: sh scripts/ci-quarantine.sh run $platform\$" "$root/.github/workflows/ci.yml" \
    || { echo "FAIL: 733: ci.yml's $platform test step does not run 'ci-quarantine.sh run $platform'" >&2; failures=$((failures + 1)); }
done
# AC-1, AC-2: the release's checks, in its --checks-only mode, with a stand-in cargo on the path.
mkdir -p "$work/bin"
cat > "$work/bin/cargo" <<'STUB'
#!/bin/sh
echo "cargo $*" >> "$CARGO_LOG"
case "$1 ${2:-}" in
  "nextest --version") [ -n "${HAS_NEXTEST:-}" ] || exit 101 ;;
  "nextest run") case "$*" in *--profile\ quarantine*) exit 100 ;; *) exit "${BLOCKING_EXIT:-0}" ;; esac ;;
esac
exit 0
STUB
chmod +x "$work/bin/cargo"
# What comes after the checks (signing settings, the keychain, the build) must never run in a
# test: each of these records the call and fails.
for tool in security codesign hdiutil xcrun; do
  # shellcheck disable=SC2016  # $* and $CARGO_LOG are for the stand-in to expand
  printf '#!/bin/sh\necho "%s $*" >> "$CARGO_LOG"\nexit 1\n' "$tool" > "$work/bin/$tool"
  chmod +x "$work/bin/$tool"
done
mkdir -p "$work/repo/scripts" "$work/repo/.config"
cp "$root/scripts/release-macos.sh" "$root/scripts/ci-quarantine.sh" "$work/repo/scripts/"
printf '%s\n' "macos hyperme-core a::b @someone #1 $(date -u +%Y-%m-%d)" > "$work/repo/.config/quarantine.txt"
# release [HAS_NEXTEST=1]: the release's checks only, with none of the stand-ins above.
release() {
  : > "$work/cargo.log"
  env -u QUARANTINE_NEXTEST -u QUARANTINE_FILE -u QUARANTINE_TODAY -u STUB_EXIT "$@" CARGO_LOG="$work/cargo.log" \
    GITHUB_STEP_SUMMARY="$work/release-summary" \
    PATH="$work/bin:/usr/bin:/bin" sh "$work/repo/scripts/release-macos.sh" --checks-only
}
if out=$(release 2>&1); then
  echo "FAIL: 733: the release's checks ran without nextest" >&2
  failures=$((failures + 1))
fi
printf '%s' "$out" | grep -q 'cargo install cargo-nextest' \
  || { echo "FAIL: 733: no install hint without nextest: $out" >&2; failures=$((failures + 1)); }
if grep -q '^cargo fmt' "$work/cargo.log"; then
  echo "FAIL: 733: the checks started before nextest was found" >&2
  failures=$((failures + 1))
fi
if ! out=$(release HAS_NEXTEST=1 2>&1); then
  echo "FAIL: 733: the release's checks failed: $out" >&2
  failures=$((failures + 1))
fi
grep -qx 'cargo nextest run --locked --no-fail-fast -E not ((binary_id(=hyperme-core) & test(=a::b)))' "$work/cargo.log" \
  || { echo "FAIL: 733: the release's blocking run: $(cat "$work/cargo.log")" >&2; failures=$((failures + 1)); }
printf '%s' "$out" | grep -q '::warning::Quarantined test failed (it does not block): binary_id(=hyperme-core) & test(=a::b)' \
  || { echo "FAIL: 733: the release does not print the quarantined test that failed: $out" >&2; failures=$((failures + 1)); }
if grep -qx 'cargo test' "$work/cargo.log"; then
  echo "FAIL: 733: the release still runs plain cargo test" >&2
  failures=$((failures + 1))
fi
grep -qx 'cargo test --doc --locked' "$work/cargo.log" \
  || { echo "FAIL: 733: the release does not run the doc tests as CI does: $(cat "$work/cargo.log")" >&2; failures=$((failures + 1)); }
if grep -q '^\(security\|codesign\|hdiutil\|xcrun\) ' "$work/cargo.log"; then
  echo "FAIL: 733: --checks-only went past the checks: $(cat "$work/cargo.log")" >&2
  failures=$((failures + 1))
fi
# The costly case: a failed test stops the release, before the quarantined tests' report.
if out=$(release HAS_NEXTEST=1 BLOCKING_EXIT=100 2>&1); then
  echo "FAIL: 733: a failed test did not stop the release's checks: $out" >&2
  failures=$((failures + 1))
fi
if grep -q -- '--profile quarantine' "$work/cargo.log"; then
  echo "FAIL: 733: the release went on after a failed test: $(cat "$work/cargo.log")" >&2
  failures=$((failures + 1))
fi

# Without a platform nothing is listed, excluded or run, and that is an error.
printf '%s\n' "all hyperme-core a::passes @someone #1 2026-12-10" > "$work/list"
for command in entries exclude report; do
  if run "$command" > /dev/null 2>&1 || run "$command" windows > /dev/null 2>&1; then
    echo "FAIL: $command without linux or macos: expected an error" >&2
    failures=$((failures + 1))
  fi
done

# A missing list is an error, not an empty quarantine.
rm "$work/list"
if run check > /dev/null 2>&1; then
  echo "FAIL: a missing list: expected the check to fail" >&2
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-quarantine: all passed"
