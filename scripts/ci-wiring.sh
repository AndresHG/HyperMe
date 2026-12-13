#!/bin/sh
# Holds the CI wiring together (issue 977 AC-4). Fails, with one line per gap, when:
#   - a workflow that runs on push to master is missing from master-report.yml's list (its red
#     runs would reach no tracking issue), or that list names a workflow that does not exist;
#   - such a workflow has a macOS job and is missing from rerun-cancelled.yml's list or from
#     RERUN_WORKFLOWS in scripts/ci-runs-lib.sh (a lost Mac runner would leave it cancelled);
#   - a scripts/test-*.sh is run by no workflow (its script would be tested by nobody).
#
#   sh scripts/ci-wiring.sh [--root <dir>]
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
if [ "${1:-}" = --root ]; then root=$2; fi
wf="$root/.github/workflows"
gaps=0
gap() {
  echo "ci-wiring: $1"
  gaps=$((gaps + 1))
}

# listed <workflow file>: the names in its `workflows: [...]` line, one per line.
listed() { sed -n 's/^ *workflows: *\[\(.*\)\] *$/\1/p' "$wf/$1" | tr ',' '\n' | sed 's/^ *//; s/ *$//'; }
# on_master_push <file>: true when its `on:` has a `push:` whose branches name master.
on_master_push() {
  awk '/^on:/ { on = 1; next } on && /^[^ #]/ { on = 0 }
       on && /^  push:/ { push = 1; next } on && /^  [a-z_]+:/ { push = 0 }
       on && push && /branches:.*(\[|, *|- *)master([],]| *$)/ { found = 1 }
       END { exit found ? 0 : 1 }' "$1"
}

# shellcheck source=scripts/ci-runs-lib.sh
. "$root/scripts/ci-runs-lib.sh"
report=$(listed master-report.yml 2> /dev/null || true)
rerun=$(listed rerun-cancelled.yml 2> /dev/null || true)
names=""
for f in "$wf"/*.yml; do
  name=$(sed -n 's/^name: *//p' "$f" | head -1)
  file=$(basename "$f")
  names="$names$name
"
  on_master_push "$f" || continue
  printf '%s\n' "$report" | grep -qxF -- "$name" \
    || gap "$file ('$name') runs on push to master but master-report.yml does not follow it"
  if grep -qE '^ *runs-on: *macos' "$f"; then
    printf '%s\n' "$rerun" | grep -qxF -- "$name" \
      || gap "$file ('$name') has a macOS job but rerun-cancelled.yml does not follow it"
    case " $RERUN_WORKFLOWS " in
      *" $file "*) ;;
      *) gap "$file has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it" ;;
    esac
  fi
done
printf '%s\n' "$report" | while IFS= read -r n; do
  [ -z "$n" ] || printf '%s' "$names" | grep -qxF -- "$n" || echo "ci-wiring: master-report.yml follows '$n', which no workflow is named"
done | grep . && gaps=$((gaps + 1))

for t in "$root"/scripts/test-*.sh; do
  b=$(basename "$t")
  grep -qF -- "scripts/$b" "$wf"/*.yml || gap "scripts/$b is run by no workflow"
done

if [ "$gaps" -gt 0 ]; then exit 1; fi
echo "ci-wiring: every master workflow is followed, and every test script is run"
