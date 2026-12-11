# shellcheck shell=sh
# The verdict of scripts/rig-app-start.sh (issue 848), apart from the script so that it can be
# tested on any machine (issue 867): rig/probe/test-verdict.sh. The script itself refuses to run
# anywhere but a hosted runner.
#
# rig_verdict CHECKS RESULTS STATUS [TAP] [NAME]
#   CHECKS   the check names, separated by spaces
#   RESULTS  the results file: one line per result, `pass|fail <TAB> check <TAB> words`
#   STATUS   the script's own exit status when it stopped
#   TAP      optional: a report for the test rig's ledger (scripts/rig-ledger.sh, issue 764)
#   NAME     optional: the script the report is of (default scripts/rig-app-start.sh; T-8's
#            scripts/update-test.sh shares this verdict)
#
# Green, and 0, only when every check passed exactly once, none failed, no result names a check
# that is not in CHECKS, and STATUS is 0. Anything else is red, and 1: a check that did not run,
# or ran twice, is never counted as passed.
rig_verdict() {
  _checks=$1 _results=$2 _status=$3 _tap=${4:-} _name=${5:-scripts/rig-app-start.sh}
  _bad=0
  _lines=""
  echo
  # app-start.yml's summary looks for this heading.
  if [ "$_name" = scripts/rig-app-start.sh ]; then echo "Checks (issue 848):"; else echo "Checks ($_name):"; fi
  for _check in $_checks; do
    _passed=$(awk -F'\t' -v c="$_check" '$1 == "pass" && $2 == c' "$_results" 2>/dev/null | wc -l | tr -d ' ')
    _failed=$(awk -F'\t' -v c="$_check" '$1 == "fail" && $2 == c' "$_results" 2>/dev/null | wc -l | tr -d ' ')
    if [ "$_failed" != 0 ]; then
      echo "  failed   $_check"
      _lines="${_lines}not ok $_check
"
      _bad=1
    elif [ "$_passed" = 1 ]; then
      echo "  passed   $_check"
      _lines="${_lines}ok $_check
"
    else
      echo "  not run  $_check${_passed:+ ($_passed passes)}"
      _lines="${_lines}not ok $_check
"
      _bad=1
    fi
  done
  # A result for a name that is not a check: a misspelt check, which then never ran under its name.
  _unknown=$(awk -F'\t' -v list=" $_checks " 'index(list, " " $2 " ") == 0 { print $2 }' "$_results" 2>/dev/null | sort -u)
  for _stray in $_unknown; do
    echo "  unknown  $_stray (a result for no check of the list)"
    _bad=1
  done
  _ran=$(grep -c . "$_results" 2>/dev/null || true)
  echo "${_ran:-0} results for $(echo "$_checks" | wc -w | tr -d ' ') checks."
  _code=1
  [ "$_bad" = 0 ] && [ "$_status" = 0 ] && _code=0
  if [ -n "$_tap" ]; then
    mkdir -p "$(dirname "$_tap")"
    printf '# %s\n%s# exit %s\n' "$_name" "$_lines" "$_code" > "$_tap"
  fi
  if [ "$_code" = 0 ]; then
    echo "Green: every check ran and passed."
    return 0
  fi
  echo "Red: a check failed or did not run (script status $_status)." >&2
  return 1
}
