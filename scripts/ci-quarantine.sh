#!/bin/sh
# The quarantine for unreliable tests (issue 679). The list is .config/quarantine.txt: one test a
# line, left out of the blocking test run and run in a step of its own that reports and never
# fails a check. Every entry has an owner, an issue and an expiry date at most 14 days ahead; an
# entry past its date fails the blocking checks until the test is fixed or the entry is renewed.
#
#   sh scripts/ci-quarantine.sh check            # is the list well formed and in date?
#   sh scripts/ci-quarantine.sh entries linux    # one nextest filter a line, for linux or macos
#   sh scripts/ci-quarantine.sh exclude linux    # one filter for all of them, or nothing
#   sh scripts/ci-quarantine.sh report linux     # run each one; warn on a failure, never fail
#   sh scripts/ci-quarantine.sh run macos        # the blocking test run: all tests but those
#   sh scripts/ci-quarantine.sh live             # the live job's quarantined checks, one a line
#
# `report` warns when a quarantined test fails and writes a line in the run's summary. It fails
# when an entry matches no test (renamed, deleted or misspelt) or the test could not be run.
#
# Page and Swift entries (pages, swift) are checked like the others but never reach the filters
# below: until issue 784 nothing leaves them out of their job or runs them apart (issue 734).
#
# QUARANTINE_FILE names another list and QUARANTINE_TODAY (YYYY-MM-DD) another today, for the
# tests in scripts/test-ci-quarantine.sh; QUARANTINE_NEXTEST names a stand-in for `cargo nextest`.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
list=${QUARANTINE_FILE:-$root/.config/quarantine.txt}
max_days=14

today=${QUARANTINE_TODAY:-$(date -u +%Y-%m-%d)}

# days_after <YYYY-MM-DD> <days>: the date that many days later. GNU date, then BSD date.
days_after() {
  date -u -d "$1 +$2 days" +%Y-%m-%d 2> /dev/null || date -u -j -v "+$2d" -f %Y-%m-%d "$1" +%Y-%m-%d
}

# real_date <YYYY-MM-DD>: true when it is a day of the calendar.
real_date() {
  [ "$(days_after "$1" 0 2> /dev/null)" = "$1" ]
}

# day_number <YYYY-MM-DD>: the date as one number, so two dates compare as numbers.
day_number() {
  echo "$1" | tr -d '-'
}

# Prints the entries without comment lines (a # at the start) and blank lines, each as `line-number fields...`.
entries() {
  awk '/^[ \t]*#/ { next } NF { print NR, $0 }' "$list"
}

check() {
  bad=0
  cr=$(printf '\r')
  latest=$(days_after "$today" "$max_days")
  seen=""
  while read -r line platform binary test owner issue expires extra; do
    [ -n "$line" ] || continue
    where="$list:$line"
    problem() {
      echo "$where: $1" >&2
      bad=$((bad + 1))
    }
    case "$line$platform$binary$test$owner$issue$expires$extra" in
      *"$cr"*)
        problem "the line ends in a carriage return (Windows line endings): save the list with LF endings"
        continue
        ;;
    esac
    case "$extra" in
      \#*)
        problem "a comment goes on a line of its own, not after an entry"
        continue
        ;;
    esac
    if [ -z "$expires" ] || [ -n "$extra" ]; then
      problem "an entry is six fields: platform binary test owner issue expires"
      continue
    fi
    # Exact names only: no pattern can quarantine more than the one test named.
    case "$platform" in
      linux | macos | all)
        # The binary is part of the name because two test programs of one crate can each hold a
        # test of the same name (tests/github_mirrors.rs and tests/linear_mirrors.rs do).
        case "$binary" in
          "" | *[!A-Za-z0-9_:/-]*) problem "binary '$binary' is not a test program's name, such as hyperme-core::hints" ;;
        esac
        case "$test" in
          "" | *[!A-Za-z0-9_:]*) problem "test '$test' is not a test's full path, such as store::tests::keeps_order" ;;
        esac
        ;;
      pages)
        # A spec file of app/ui-tests and one top-level test title (issue 734).
        case "$binary" in
          "" | *[!A-Za-z0-9_.-]* | .*) problem "no page test file '$binary' in app/ui-tests, such as pages.spec.mjs" ;;
          *.spec.mjs) [ -f "$root/app/ui-tests/$binary" ] || problem "no page test file '$binary' in app/ui-tests, such as pages.spec.mjs" ;;
          *) problem "no page test file '$binary' in app/ui-tests, such as pages.spec.mjs" ;;
        esac
        case "$test" in
          "" | *[!A-Za-z0-9_.-]*) problem "test '$test' is not a page test's exact title, such as home-today-and-hints" ;;
        esac
        ;;
      swift)
        # A test target of the native bubble's package and one XCTest method (issue 734); Swift
        # Testing names are not taken until someone needs them.
        case "$binary" in
          "" | *[!A-Za-z0-9_]*) problem "no Swift test target '$binary', such as HyperMeBubbleTests" ;;
          *) ls "$root/crates/hyperme-platform/swift/HyperMeBubble/Tests/$binary/"*.swift > /dev/null 2>&1 \
            || problem "no Swift test target '$binary', such as HyperMeBubbleTests" ;;
        esac
        case "$test" in
          [A-Za-z_]*/test*)
            case "${test%%/*}${test#*/}" in
              *[!A-Za-z0-9_]*) problem "test '$test' is not a Swift test's exact name, such as BubbleTests/testDrag" ;;
            esac
            ;;
          *) problem "test '$test' is not a Swift test's exact name, such as BubbleTests/testDrag" ;;
        esac
        ;;
      live)
        # A check of the nightly live job (spec 671 R-10): `live`, then a name of rig/live-checks.txt.
        # It still runs and is reported; scripts/rig-live-lib.sh's live_verdict reads it as not red.
        [ "$binary" = live ] || problem "binary of a live entry must be 'live', not '$binary'"
        grep -qx "live::$test" "$root/rig/live-checks.txt" 2> /dev/null \
          || problem "no check '$test' in rig/live-checks.txt"
        ;;
      *) problem "platform must be linux, macos, all, pages, swift or live, not '$platform'" ;;
    esac
    case "$owner" in
      @?*) ;;
      *) problem "owner must be a GitHub name starting with @, not '$owner'" ;;
    esac
    case "$issue" in
      \#*[!0-9]* | \#) problem "issue must be # and a number, not '$issue'" ;;
      \#*) ;;
      *) problem "issue must be # and a number, not '$issue'" ;;
    esac
    case "$expires" in
      [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9])
        if ! real_date "$expires"; then
          problem "expires '$expires' is not a date"
        elif [ "$(day_number "$expires")" -lt "$(day_number "$today")" ]; then
          problem "expired on $expires: fix the test and remove the entry, or renew it on purpose"
        elif [ "$(day_number "$expires")" -gt "$(day_number "$latest")" ]; then
          problem "expires $expires is more than $max_days days ahead (latest $latest)"
        fi
        ;;
      *) problem "expires must be YYYY-MM-DD, not '$expires'" ;;
    esac
    case " $seen " in
      *" $binary|$test "*) problem "$binary $test is listed twice" ;;
    esac
    seen="$seen $binary|$test"
  done <<LIST
$(entries)
LIST
  if [ "$bad" -gt 0 ]; then
    echo "$bad problem(s) in the quarantine list" >&2
    exit 1
  fi
}

# One nextest filter a line for the entries that apply to a platform.
filters() {
  wanted=$1
  case "$wanted" in
    linux | macos) ;;
    *) echo "usage: ci-quarantine.sh entries|exclude|report|run linux|macos" >&2; exit 2 ;;
  esac
  while read -r line platform binary test rest; do
    [ -n "$line" ] || continue
    if [ "$platform" = all ] || [ "$platform" = "$wanted" ]; then
      echo "binary_id(=$binary) & test(=$test)"
    fi
  done <<LIST
$(entries)
LIST
}

# The features CI's "Developer trace exports" step tests hyperme-devtrace with, on Linux only
# (issue 731). scripts/test-ci-quarantine.sh holds the two to the same list.
devtrace_features=otel,trace-chrome

# run_one <filter> [nextest arguments...]: runs one quarantined test; sets status to nextest's
# exit code.
run_one() {
  filter=$1
  shift
  status=0
  # shellcheck disable=SC2086  # the stand-in may be a command with arguments
  ${QUARANTINE_NEXTEST:-cargo nextest} run --profile quarantine --locked --no-fail-fast --no-tests=fail "$@" -E "$filter" < /dev/null || status=$?
}

# outcome <status> <what>: reports one run. Only a failed test (nextest's exit code 100, which a
# test stopped by the quarantine profile's time limit also gives) is a warning. No such test (4)
# and anything else (a build that fails, a filter nextest cannot read) fail the step.
outcome() {
  case "$1" in
    0)
      echo "Quarantined test passed this time: $2"
      echo "- passed this time: \`$2\`" >> "$summary"
      ;;
    100)
      echo "::warning::Quarantined test failed (it does not block): $2"
      echo "- **failed** (does not block): \`$2\`" >> "$summary"
      ;;
    4)
      echo "::error::Quarantine entry matches no test: $2. Fix the name or remove the entry (.config/quarantine.txt)."
      echo "- **matches no test**: \`$2\`" >> "$summary"
      broken=$((broken + 1))
      ;;
    *)
      echo "::error::Could not run the quarantined test (nextest exit code $1): $2"
      echo "- **could not run** (exit code $1): \`$2\`" >> "$summary"
      broken=$((broken + 1))
      ;;
  esac
}

# Runs each quarantined test of a platform on its own and reports. On Linux a test of
# hyperme-devtrace is run a second time with the developer trace features, as CI's blocking step
# would have run it (issue 731); a test that exists only with the features matches no test
# without them, and only an entry that matches no test in either run is an error.
report() {
  broken=0
  summary=${GITHUB_STEP_SUMMARY:-/dev/null}
  while IFS= read -r filter; do
    [ -n "$filter" ] || continue
    run_one "$filter"
    plain=$status
    case "$1:$filter" in
      "linux:binary_id(=hyperme-devtrace) "* | "linux:binary_id(=hyperme-devtrace::"*)
        run_one "$filter" -p hyperme-devtrace --features "$devtrace_features"
        featured=$status
        if [ "$plain" != 4 ] || [ "$featured" = 4 ]; then
          outcome "$plain" "$filter"
        elif [ "$featured" = 0 ] || [ "$featured" = 100 ]; then
          echo "Exists only with the developer trace features, so not run without them: $filter"
        fi
        [ "$featured" = 4 ] || outcome "$featured" "$filter with --features $devtrace_features"
        ;;
      *)
        outcome "$plain" "$filter"
        ;;
    esac
  done <<LIST
$(filters "$1")
LIST
  [ "$broken" -eq 0 ]
}

# One filter for all the entries of a platform, or nothing.
exclusion() {
  filters "$1" | awk '{ printf "%s(%s)", (NR > 1 ? " | " : ""), $0 } END { if (NR) print "" }'
}

# The blocking test run, the one command CI's test steps and scripts/release-macos.sh run (issue
# 733): every test but the quarantined ones of a platform. It ends with nextest's own exit code,
# so a failed test fails it.
blocking() {
  exclude=$(exclusion "$1")
  if [ -n "$exclude" ]; then
    # shellcheck disable=SC2086  # the stand-in may be a command with arguments
    exec ${QUARANTINE_NEXTEST:-cargo nextest} run --locked --no-fail-fast -E "not ($exclude)"
  fi
  # shellcheck disable=SC2086
  exec ${QUARANTINE_NEXTEST:-cargo nextest} run --locked --no-fail-fast
}

# A missing list is an error, not an empty quarantine.
[ -f "$list" ] || { echo "No quarantine list at $list" >&2; exit 1; }

# The platform is checked here: inside filters() the error would be lost in a substitution.
case "${1:-}" in
  entries | exclude | report | run)
    case "${2:-}" in
      linux | macos) ;;
      *) echo "usage: ci-quarantine.sh ${1} linux|macos" >&2; exit 2 ;;
    esac
    ;;
esac

case "${1:-}" in
  check)
    check
    ;;
  entries)
    check
    filters "${2:-}"
    ;;
  exclude)
    check
    exclusion "${2:-}"
    ;;
  report)
    check
    report "${2:-}"
    ;;
  run)
    check
    blocking "${2:-}"
    ;;
  live)
    check
    entries | awk '$2 == "live" { print $4 }'
    ;;
  *)
    echo "usage: ci-quarantine.sh check | live | entries|exclude|report|run <linux|macos>" >&2
    exit 2
    ;;
esac
