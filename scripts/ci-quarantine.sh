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
#
# `report` fails in one case only: an entry that matches no test, which is a renamed or deleted
# test or a misspelt name. It writes a warning for the run and, in CI, a line in the run's summary.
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
  latest=$(days_after "$today" "$max_days")
  seen=""
  while read -r line platform package test owner issue expires extra; do
    [ -n "$line" ] || continue
    where="$list:$line"
    problem() {
      echo "$where: $1" >&2
      bad=$((bad + 1))
    }
    if [ -z "$expires" ] || [ -n "$extra" ]; then
      problem "an entry is six fields: platform package test owner issue expires"
      continue
    fi
    case "$platform" in
      linux | macos | all) ;;
      *) problem "platform must be linux, macos or all, not '$platform'" ;;
    esac
    # Exact names only: no pattern can quarantine more than the one test named.
    case "$package" in
      "" | *[!A-Za-z0-9_-]*) problem "package '$package' is not a crate name" ;;
    esac
    case "$test" in
      "" | *[!A-Za-z0-9_:]*) problem "test '$test' is not a test's full path, such as store::tests::keeps_order" ;;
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
      *" $package/$test "*) problem "$package $test is listed twice" ;;
    esac
    seen="$seen $package/$test"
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
    *) echo "usage: ci-quarantine.sh entries|exclude linux|macos" >&2; exit 2 ;;
  esac
  while read -r line platform package test rest; do
    [ -n "$line" ] || continue
    if [ "$platform" = all ] || [ "$platform" = "$wanted" ]; then
      echo "package(=$package) & test(=$test)"
    fi
  done <<LIST
$(entries)
LIST
}

# Runs each quarantined test of a platform on its own and reports.
report() {
  dead=0
  summary=${GITHUB_STEP_SUMMARY:-/dev/null}
  filters "$1" > "${TMPDIR:-/tmp}/quarantine-filters.$$"
  while IFS= read -r filter; do
    [ -n "$filter" ] || continue
    status=0
    # shellcheck disable=SC2086  # the stand-in may be a command with arguments
    ${QUARANTINE_NEXTEST:-cargo nextest} run --locked --no-fail-fast --no-tests=fail -E "$filter" || status=$?
    case "$status" in
      0)
        echo "Quarantined test passed this time: $filter"
        echo "- passed this time: \`$filter\`" >> "$summary"
        ;;
      4)
        # nextest's exit code for "no tests to run".
        echo "::error::Quarantine entry matches no test: $filter. Fix the name or remove the entry (.config/quarantine.txt)."
        echo "- **matches no test**: \`$filter\`" >> "$summary"
        dead=$((dead + 1))
        ;;
      *)
        echo "::warning::Quarantined test failed (it does not block): $filter"
        echo "- **failed** (does not block): \`$filter\`" >> "$summary"
        ;;
    esac
  done < "${TMPDIR:-/tmp}/quarantine-filters.$$"
  rm -f "${TMPDIR:-/tmp}/quarantine-filters.$$"
  [ "$dead" -eq 0 ]
}

# A missing list is an error, not an empty quarantine.
[ -f "$list" ] || { echo "No quarantine list at $list" >&2; exit 1; }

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
    filters "${2:-}" | awk '{ printf "%s(%s)", (NR > 1 ? " | " : ""), $0 } END { if (NR) print "" }'
    ;;
  report)
    check
    report "${2:-}"
    ;;
  *)
    echo "usage: ci-quarantine.sh check | entries|exclude|report <linux|macos>" >&2
    exit 2
    ;;
esac
