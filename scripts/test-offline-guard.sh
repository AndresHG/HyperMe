#!/bin/bash
# The offline tests touch nothing of the Mac they run on (scripts/offline-guard.sh):
#   - every test that sources a rig library, builds a helper that posts input or opens a window, or
#     runs a script that names one of those programs, sources the guard before anything else;
#   - under it no real program can be reached, by name or by path, nor a process the test did not
#     start, and by name a stand-in answers and notes the call;
#   - no rig library calls one of those programs by its path, where a stand-in would not be asked.
#
#   bash scripts/test-offline-guard.sh
set -u

root=$(cd "$(dirname "$0")/.." && pwd -P)
total=0
pass() { echo "ok $1"; }
fail() {
  echo "not ok $1"
  total=$((total + 1))
}
check() { # <case> <what is wrong, empty when nothing>
  if [ -z "$2" ]; then pass "$1"; else fail "$1 ($(echo "$2" | tr '\n' ' ' | head -c 300))"; fi
}

# The first command of a test that needs the guard is the guard, after `set`.
unguarded() {
  local f first of
  for f in "$root"/scripts/test-*.sh "$root"/rig/*/test-*.sh; do
    # The script it tests: test-<name>.sh beside <name>.sh, or the update test's own.
    of="$root/scripts/$(basename "$f" | sed 's/^test-//')"
    [ -f "$of" ] || of=/dev/null
    # test-reader.sh is for a hosted Mac alone: it needs the real window, and refuses elsewhere.
    # This one starts nothing but tests of its own under the guard.
    case $(basename "$f") in test-reader.sh | test-offline-guard.sh) continue ;; esac
    grep -qE '^[^#]*(\. "[^"]*/(rig-e2e-lib|rig-live-lib|rig-live-meetings)\.sh"|swiftc .*(rig/fixture|spikes)/)' "$f" \
      || grep -qE '^[^#]*(osascript|screencapture|pbcopy|pbpaste|/usr/bin/open|(^|[^a-z_-])open -[a-z]+ |HM_GESTURE)' "$of" \
      || grep -qE '^[^#]*(/Applications/HyperMe\.app|\. ".*/rig/update/lib\.sh")' "$f" || continue
    first=$(grep -vE '^ *(#|$)|^set ' "$f" | head -1)
    # shellcheck disable=SC2016 # the line as it is written
    case $first in '. "$(dirname "$0")/offline-guard.sh"' | '. "$(dirname "$0")/../../scripts/offline-guard.sh"') ;; *) echo "${f#"$root"/}" ;; esac
  done
}
check "every test that runs the rig's functions or helpers starts with the offline guard" "$(unguarded)"

# The two that quote a path to look for the app's own process, or the app's own script, call nothing.
by_path() {
  # shellcheck disable=SC2016 # the line as it is written
  grep -nE '(/usr/s?bin|/bin)/(open|osascript|pbcopy|pbpaste|screencapture|say|afplay|shortcuts|automator|launchctl|tccutil|security|pmset|killall|pkill)' \
    "$root"/scripts/rig-e2e-lib.sh "$root"/scripts/rig-live*.sh "$root"/scripts/sample-lib.sh "$root"/scripts/rig-capture.sh \
    | grep -vE ':[0-9]+: *#|pgrep -P "\$pid" -f '
}
check "no rig library calls such a program by its path" "$(by_path)"

if [ ! -f "$root/scripts/offline-guard.sh" ]; then
  fail "the offline guard is there"
  exit 1
fi

scratch=$(mktemp -d)
sleep 60 &
outsider=$!
trap 'kill "$outsider"; wait "$outsider" 2> /dev/null; rm -rf "$scratch"' EXIT
mkdir "$scratch/scripts"
cp "$root/scripts/offline-guard.sh" "$scratch/scripts/"
# A small test under the guard. What it tries of the real programs does nothing if it gets through:
# open and screencapture with no argument print their usage, and the clipboard is read into nothing.
cat > "$scratch/scripts/test-small.sh" <<'S'
#!/bin/bash
. "$(dirname "$0")/offline-guard.sh"
trap 'rm -rf "$offline_dir"' EXIT
for p in $OFFLINE_PROGRAMS; do
  [ "$(command -v "$p")" = "$offline_dir/bin/$p" ] || echo "$p is not a stand-in"
done
open -a Finder || echo "the stand-in of open says no"
grep -qx 'open -a Finder' "$offline_calls" || echo "the call is not noted"
printf 'made up' | pbcopy
[ "$(pbpaste)" = 'made up' ] || echo "the clipboard does not give back what it was given"
screencapture -x /dev/null && echo "a picture was taken"
if [ "$(uname)" = Darwin ]; then
  for p in /usr/bin/open /usr/bin/pbpaste /usr/sbin/screencapture; do
    got=0; "$p" > /dev/null 2>&1 || got=$?
    [ "$got" = 126 ] || echo "$p runs (status $got)"
    got=0; env -i "$p" > /dev/null 2>&1 || got=$?
    [ "$got" = 126 ] || echo "$p runs from a clean environment (status $got)"
  done
  kill "$1" 2> /dev/null && echo "a process the test did not start was stopped"
  sleep 30 &
  kill $! || echo "a process of its own could not be stopped"
  wait $! 2> /dev/null
  [ -n "$(ps -o pid= -p $$)" ] || echo "ps does not run"
fi
S
check "under the guard only stand-ins answer, and nothing outside the test is reached" \
  "$(env -u OFFLINE_TRIED bash "$scratch/scripts/test-small.sh" "$outsider" 2>&1)"
# macOS's bash gives another status for a refused program under `set -e`; two of the tests have it.
# shellcheck disable=SC2016 # the small test's own
printf '#!/bin/sh\nset -eu\n. "$(dirname "$0")/offline-guard.sh"\nrm -rf "$offline_dir"\necho runs\n' > "$scratch/scripts/test-strict.sh"
got=$(env -u OFFLINE_TRIED sh "$scratch/scripts/test-strict.sh" 2>&1)
check "a test with set -e runs under the guard too" "$([ "$got" = runs ] || echo "it said: $got")"
check "the process the small test did not start is still there" "$(kill -0 "$outsider" 2>&1)"

# Two states in which a Mac could be taken for sealed, or for no Mac (review of 8b4ac18). The small
# test only prints a line: what pkill, which with no argument does nothing, answers where it runs.
if [ "$(uname)" = Darwin ]; then
  # shellcheck disable=SC2016 # the small test's own
  printf '#!/bin/bash\n. "$(dirname "$0")/offline-guard.sh"\nrm -rf "$offline_dir"\n/usr/bin/pkill > /dev/null 2>&1\necho "runs $?"\n' > "$scratch/scripts/test-line.sh"
  out=$(env -u OFFLINE_TRIED sandbox-exec -p '(version 1)(allow default)(deny process-exec (literal "/usr/bin/killall"))' \
    bash "$scratch/scripts/test-line.sh" 2>&1)
  check "inside another sandbox, which forbids less, no case runs" "$(! grep runs <<< "$out")"
  mkdir "$scratch/other"
  printf '#!/bin/sh\necho Linux\n' > "$scratch/other/uname"
  chmod +x "$scratch/other/uname"
  out=$(env -u OFFLINE_TRIED PATH="$scratch/other:$PATH" bash "$scratch/scripts/test-line.sh" 2>&1)
  check "a stand-in uname does not take the sandbox away" "$([ "$out" = "runs 126" ] || echo "it said: $out")"
fi

# With no sandbox to hold it the test ends red before its first case.
if [ "$(uname)" = Darwin ]; then
  out=$(OFFLINE_TRIED=1 bash "$scratch/scripts/test-small.sh" "$outsider" 2>&1)
  got=$?
  if [ "$got" = 1 ] && [ "$out" = "not ok the offline guard: this Mac's real programs can be reached" ]; then
    pass "a Mac where the sandbox does not hold is red, and no case runs"
  else
    fail "a Mac where the sandbox does not hold is red, and no case runs (status $got: $out)"
  fi
fi

[ "$total" = 0 ]
