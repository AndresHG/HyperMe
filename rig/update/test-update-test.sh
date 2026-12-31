#!/bin/bash
# T-8: the update test's own checks that need no hosted runner (scripts/update-test.sh refuses
# every other machine). Runs anywhere; starts, installs and changes nothing outside a temporary
# folder. Each case cites its criterion of docs/plans/2026-12-10-test-system.md.
#
#   bash rig/update/test-update-test.sh
set -euo pipefail
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/../../scripts/offline-guard.sh"

root=$(cd "$(dirname "$0")/../.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work" "$offline_dir"' EXIT
failed=0
ok() { echo "ok $1"; }
bad() { echo "not ok $1: $2"; failed=1; }

# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"
UPGRADE="$work/upgrade"
REPO=example/none
# shellcheck source=rig/update/lib.sh
. "$root/rig/update/lib.sh"
mkdir -p "$UPGRADE"
CHECKS="previous-found fixture-found previous-started refused-wrong-key refused-no-signature refused-other-version update-applied candidate-started data-kept permission-named"
results="$work/checks.tsv"
# shellcheck disable=SC2329 # called by name through update_sources
pass() { printf 'pass\t%s\t%s\n' "$1" "$2" >> "$results"; }
# shellcheck disable=SC2329 # called by name through update_sources
fail() { printf 'fail\t%s\t%s\n' "$1" "$2" >> "$results"; }
# A gh that finds no release, as for a version never published.
mkdir -p "$work/bin"
printf '#!/bin/sh\necho "release not found" >&2\nexit 1\n' > "$work/bin/gh"
chmod +x "$work/bin/gh"

# AC-1, AC-3: off a hosted runner the script refuses before anything, whatever it is asked
# (exit 2, the guard's), and writes no evidence folder.
for args in "fixture 0.3.0 $work/out" "run --from 0.3.0 --candidate x --driver x --checker x --signer x --evidence $work/ev"; do
  # shellcheck disable=SC2086 # one word per argument
  if env -u GITHUB_ACTIONS bash "$root/scripts/update-test.sh" $args > "$work/refused.txt" 2>&1; then
    bad "refuses off a hosted runner ($args)" "it ran"
  elif [ "$?" != 2 ] || ! grep -q REFUSED "$work/refused.txt"; then
    bad "refuses off a hosted runner ($args)" "$(cat "$work/refused.txt")"
  elif [ -e "$work/out" ] || [ -e "$work/ev" ]; then
    bad "refuses off a hosted runner ($args)" "it wrote a folder"
  else
    ok "AC-1, AC-3: refuses off a hosted runner ($(echo "$args" | cut -d' ' -f1))"
  fi
done

# AC-5: no previous release found: the run stops red, previous-found failed.
: > "$results"
if PATH="$work/bin:$PATH" update_sources 9.9.9 "" "$work/prev" pass fail > "$work/prev.txt" 2>/dev/null; then
  bad "AC-5: no previous release" "update_sources went on"
elif ! grep -q $'^fail\tprevious-found' "$results"; then
  bad "AC-5: no previous release" "no failed previous-found: $(cat "$results")"
elif rig_verdict "$CHECKS" "$results" 1 > /dev/null 2>&1; then
  bad "AC-5: no previous release" "the verdict read green"
else
  ok "AC-5: no previous release found is red"
fi

# AC-5: a previous release but no fixture of its version: red, fixture-found failed.
: > "$results"
touch "$work/HyperMe_0.0.1_aarch64.app.tar.gz"
if update_sources 0.0.1 "$work/HyperMe_0.0.1_aarch64.app.tar.gz" "$work/prev" pass fail > /dev/null 2>&1; then
  bad "AC-5: no fixture" "update_sources went on"
elif ! grep -q $'^fail\tfixture-found' "$results"; then
  bad "AC-5: no fixture" "no failed fixture-found: $(cat "$results")"
elif rig_verdict "$CHECKS" "$results" 1 > /dev/null 2>&1; then
  bad "AC-5: no fixture" "the verdict read green"
else
  ok "AC-5: no fixture for the previous version is red"
fi

# AC-5: both found, and the run stops there: the checks that never ran keep it red, even with a
# script status of 0.
: > "$results"
mkdir -p "$UPGRADE/data-0.0.1"
touch "$UPGRADE/data-0.0.1/config.toml"
got=$(update_sources 0.0.1 "$work/HyperMe_0.0.1_aarch64.app.tar.gz" "$work/prev" pass fail 2>/dev/null)
if [ "$got" != "$work/HyperMe_0.0.1_aarch64.app.tar.gz" ]; then
  bad "AC-5: a run that started nothing" "update_sources printed '$got'"
elif rig_verdict "$CHECKS" "$results" 0 > /dev/null 2>&1; then
  bad "AC-5: a run that started nothing" "two passes of ten read green"
else
  ok "AC-5: a run that found its sources but started nothing is red"
fi

# AC-1: the fill changes the settings it names, in their own section, appends the connector
# entries, and refuses a setting the version's config does not have (a fill written against the
# wrong version).
mkdir -p "$UPGRADE/fill/0.0.1" "$work/data"
printf -- '-- db: tasks.sqlite3\nCREATE TABLE t (a TEXT); INSERT INTO t VALUES (%s);\n' "'invented'" > "$UPGRADE/fill/0.0.1/tasks.sql"
printf 'dictation.min_hold_ms = 333\nhistory.retention_days = "unlimited"\n' > "$UPGRADE/fill/0.0.1/settings.txt"
printf '[[connectors.accounts]]\nconnector = "github"\nlabel = "work"\n' > "$UPGRADE/fill/0.0.1/append.toml"
printf '[dictation]\n# A comment.\nmin_hold_ms = 250\n[history]\nretention_days = 30\n[other]\nmin_hold_ms = 1\n' > "$work/data/config.toml"
: > "$work/data/tasks.sqlite3"
if ! (fill_folder 0.0.1 "$work/data") > "$work/fill.txt" 2>&1; then
  bad "AC-1: the fill" "$(cat "$work/fill.txt")"
elif ! grep -qx 'min_hold_ms = 333' "$work/data/config.toml" || ! grep -qx 'min_hold_ms = 1' "$work/data/config.toml" \
  || ! grep -qx 'retention_days = "unlimited"' "$work/data/config.toml" || ! grep -qx 'label = "work"' "$work/data/config.toml"; then
  bad "AC-1: the fill" "$(cat "$work/data/config.toml")"
elif [ "$(sqlite3 "$work/data/tasks.sqlite3" 'SELECT a FROM t')" != invented ]; then
  bad "AC-1: the fill" "the SQL did not run"
else
  ok "AC-1: the fill sets each named setting in its section, appends the entries and runs the SQL"
fi
printf 'dictation.no_such_key = 1\n' > "$UPGRADE/fill/0.0.1/settings.txt"
if (fill_folder 0.0.1 "$work/data") > /dev/null 2>&1; then
  bad "AC-1: a setting the version lacks" "the fill went on"
else
  ok "AC-1: a setting the version's config lacks stops the fill"
fi

# The candidate's version stamp (HYPERME_BUNDLE_VERSION) is the update test's only: a release
# refuses it before anything else, whatever it was asked to do.
if HYPERME_BUNDLE_VERSION=9.9.9-ci sh "$root/scripts/release-macos.sh" --no-such-option > "$work/release.txt" 2>&1; then
  bad "a release refuses the test's version stamp" "it went on"
elif ! grep -q 'HYPERME_BUNDLE_VERSION is set (9.9.9-ci)' "$work/release.txt"; then
  bad "a release refuses the test's version stamp" "$(cat "$work/release.txt")"
else
  ok "a release refuses the update test's version stamp"
fi

# The run's decisions (lib.sh), each held green for what a good run sees and red for each way it
# could read green when it should not. `decide <name> <want: pass|fail> <command...>` runs one
# decision on a fresh results file and checks its one line and its exit.
RUN_SECONDS=25
decide() {
  _what=$1 _want=$2; shift 2
  : > "$results"
  _rc=0
  "$@" > /dev/null 2>&1 || _rc=$?
  _got=$(cut -f1 "$results" | sort -u | tr '\n' ' ')
  if [ "$_got" != "$_want " ]; then
    bad "$_what" "wanted $_want, got '${_got}': $(cat "$results")"
  elif { [ "$_want" = pass ] && [ "$_rc" != 0 ]; } || { [ "$_want" = fail ] && [ "$_rc" = 0 ]; }; then
    bad "$_what" "$_want, but it returned $_rc"
  else
    ok "$_what"
  fi
}
# AC-3: a wrong signature counts as refused only when the driver confirmed it and the bundle is
# byte for byte the same.
decide "AC-3: a confirmed refusal with the bundle unchanged passes" pass judge_refused wrong-key 0 h1 h1 "refused: install: different key"
decide "AC-3: an update the driver saw accepted is red" fail judge_refused wrong-key 1 h1 h1 "ACCEPTED 0.3.1-ci"
decide "AC-3: a refusal that still changed the bundle is red" fail judge_refused no-signature 0 h1 h2 "refused"
decide "AC-3: a bundle with no hash is red" fail judge_refused other-version 0 "" "" "refused"
# AC-3: the right signature is applied only when the bundle now says the candidate's version.
decide "AC-3: an update to the candidate's version passes" pass judge_applied 0 0.3.1-ci 0.3.1-ci 0.3.0 "installed 0.3.1-ci"
decide "AC-3: an update the driver did not install is red" fail judge_applied 1 0.3.1-ci 0.3.1-ci 0.3.0 "failed"
decide "AC-3: a bundle still at the old version is red" fail judge_applied 0 0.3.0 0.3.1-ci 0.3.0 "installed 0.3.1-ci"
# AC-3: the candidate started only when it stayed up and the bundle that ran is the candidate's.
decide "AC-3: the candidate up on its own version passes" pass judge_started 0 0.3.1-ci 0.3.1-ci
decide "AC-3: a candidate that did not stay up is red" fail judge_started 1 0.3.1-ci 0.3.1-ci
decide "AC-3: the old version running after the update is red" fail judge_started 0 0.3.0 0.3.1-ci
# AC-3: the data is kept only on the checker's word.
decide "AC-3: the checker's kept passes" pass judge_kept 0 "kept 3 databases"
decide "AC-3: the checker's lost data is red" fail judge_kept 1 "lost data: task lost column(s)"
# AC-4: the candidate's launch line.
decide "AC-4: a missing permission shown by the walkthrough passes" pass judge_permission "launch missing=Accessibility shown=walkthrough"
decide "AC-4: a missing permission shown by the notice passes" pass judge_permission "launch missing=Input Monitoring shown=notice"
decide "AC-4: a missing permission shown by nothing is red" fail judge_permission "launch missing=Accessibility shown=none"
decide "AC-4: no missing permission on a runner is red" fail judge_permission "launch missing=none shown=none"
decide "AC-4: no launch line is red" fail judge_permission ""
# The record line: `passed` only for a green verdict, `failed` otherwise, appended.
rm -f "$work/record/c.md"
record_line 0 "$work/record/c.md" https://example.invalid/runs/1
record_line 1 "$work/record/c.md" https://example.invalid/runs/2
if [ "$(cat "$work/record/c.md")" = "update-test passed https://example.invalid/runs/1
update-test failed https://example.invalid/runs/2" ]; then
  ok "R-5: the record line says passed only for a green verdict"
else
  bad "R-5: the record line" "$(cat "$work/record/c.md")"
fi

# The script decides through these functions, and through nothing of its own: each check of
# the run is named only in lib.sh's judges, never passed or failed inline.
inline=$(grep -nE '\b(pass|fail) (refused-|update-applied|candidate-started|data-kept|permission-named|"refused-)' "$root/scripts/update-test.sh" || true)
if [ -n "$inline" ]; then
  bad "the script's run decides inline" "$inline"
else
  ok "the script's run decides only through lib.sh's judges"
fi
# And each judge gets the step's own exit status: a step whose failure is swallowed before its
# judge (`|| true` in place of `|| x=$?`) would read green.
missing=""
# shellcheck disable=SC2016 # the script's own text, not expanded here
for call in 'drive "$case" refused || driven=$?' 'drive right installed || driven=$?' \
  'run_installed "$ev/candidate" || ran=$?' \
  '"$checker" "$before" "$DATA" "$UPGRADE/fill/$from" > "$ev/data-kept.txt" 2>&1 || kept=$?' \
  'judge_refused "$case" "$driven"' 'judge_applied "$driven"' 'judge_started "$ran"' 'judge_kept "$kept"' \
  'record_line "$verdict"' '|| verdict=1'; do
  grep -qF -- "$call" "$root/scripts/update-test.sh" || missing="$missing [$call]"
done
if [ -n "$missing" ]; then
  bad "each judge gets its step's exit status" "not in the script:$missing"
else
  ok "each judge gets its step's own exit status"
fi

exit "$failed"
