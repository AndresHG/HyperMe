#!/bin/bash
# T-8: the update test's own checks that need no hosted runner (scripts/update-test.sh refuses
# every other machine). Runs anywhere; starts, installs and changes nothing outside a temporary
# folder. Each case cites its criterion of docs/plans/2026-12-10-test-system.md.
#
#   bash rig/update/test-update-test.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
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

exit "$failed"
