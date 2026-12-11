#!/bin/sh
# Spec 671 AC-7 (issue 702): key-down on the built-in microphone, before and after a change,
# taken in turns in one sitting. Each round starts one test copy of each build with
# `HYPERME_PERF_TAPS` (the app taps its own hotkey, each tap held 100 ms and cancelled, no audio
# sent) and `HYPERME_PERF_LOG`, then stops it by its own pid. The measure is `first sample` less
# `press` per tap; the report gives each round's median, each build's median over all its taps,
# the difference, whether it is within 5 ms, and the load average before each run. Numbers only.
# Rounds alternate which build goes first; a run with fewer or more taps than asked for makes the
# result "not measured".
#
#   scripts/keydown-turns.sh [--rounds 3] [--taps 20] [--out FILE] BEFORE_APP AFTER_APP
#   scripts/keydown-turns.sh [--taps N] --report DIR   # the report alone, from marks (tests)
#
# Local only, never in CI: macOS, a display, the Microphone permission for the app that runs it,
# and the built-in microphone as the input (no headset connected: a build before #645's fix
# would record from it). A copy run from a build folder is a test copy: it keeps "HyperMe Dev"
# and opens no window. The owner's installed HyperMe keeps running; it is never quit by name.
#
# What the path check guards against: an accident, such as a slipped or mistyped argument, a
# symlink, a `..` path or a stale variable, that makes this script start the owner's installed
# app. Every path is resolved fully and must be a well-formed program in a test place.
# What it does not guard against: a wrapper program someone builds on purpose to run the installed
# binary. No check here can tell that apart, and anyone who can build one can run the binary
# directly; only the app could refuse it (#788).
set -eu
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

# Whether the app at this path counts itself a test copy, by the same places as the app's own
# `install::is_test_copy` (app/src-tauri/src/install.rs): a Cargo `target` folder, `/tmp`, or
# the per-user temporary folder `/var/folders/<x>/<y>/T/<child>` unless `<child>` is
# `AppTranslocation` (an installed app Gatekeeper moved). A shell script cannot call the Rust
# function, so the rule is written here again, stricter in one way: a bare binary elsewhere,
# which the app also counts, is refused. scripts/test-copy-paths.txt holds the table both are
# tested on (app/src-tauri/src/test_copy_rule_tests.rs), so the two stay in step.
test_copy() {
  case "$1" in
    */target/* | target/* | /tmp/* | /private/tmp/*) return 0 ;;
  esac
  rest=${1#/private}
  case "$rest" in
    /var/folders/*) rest=${rest#/var/folders/} ;;
    *) return 1 ;;
  esac
  saved=$IFS
  IFS=/
  set -f
  # shellcheck disable=SC2086
  set -- $rest
  set +f
  IFS=$saved
  [ $# -ge 4 ] && [ "$3" = T ] && [ "$4" != AppTranslocation ]
}
# The fully resolved path of a test copy (symlinks and `..` followed, so no way round leads to
# the installed binary), or a failure: not resolvable, not there, or not a test copy. The run
# launches the resolved path, so the app judges itself by the path judged here.
# A path with a newline is refused, in the argument or anywhere it resolves to: command
# substitution drops trailing newlines, so the path judged could be a different file from the one
# resolved. realpath's output is kept whole with a sentinel, and the result must be a regular
# file that is not a symlink and resolves to itself, with no `=` (which `env` would read as a
# setting). Known and accepted: a hard link to the installed binary placed in a test place, and a
# swap between this check and the launch; either way the app judges itself a test copy by the path
# it was launched by.
admit() {
  nl='
'
  case "$1" in *"$nl"*) return 1 ;; esac
  command -v realpath >/dev/null 2>&1 || return 1
  resolved=$(realpath -- "$1" 2>/dev/null && printf x) || return 1
  resolved=${resolved%x}
  resolved=${resolved%"$nl"}
  case "$resolved" in *"$nl"* | *=* | "") return 1 ;; esac
  [ -f "$resolved" ] && [ ! -L "$resolved" ] || return 1
  again=$(realpath -- "$resolved" 2>/dev/null && printf x) || return 1
  [ "${again%x}" = "$resolved$nl" ] || return 1
  # A well-formed program of this system (`file` reads the whole header), not a script: a script
  # in a test place could exec the installed binary by its own path, which then judges itself
  # installed; and one behind a program's first bytes still runs, as exec gives ENOEXEC and env
  # hands it to /bin/sh. A compiled launcher that execs the installed binary cannot be told apart
  # by any check here: only the app can refuse it (#820).
  command -v file >/dev/null 2>&1 || return 1
  kind=$(file -b -- "$resolved" 2>/dev/null) || return 1
  case "$(uname -s):$kind" in
    "Darwin:Mach-O 64-bit executable "* | "Darwin:Mach-O universal binary "*) ;;
    "Linux:ELF "*" executable"* | "Linux:ELF "*" shared object"*) ;;
    *) return 1 ;;
  esac
  test_copy "$resolved" || return 1
  printf '%s\n' "$resolved"
}

rounds=3
taps=20
taps_given=""
out=""
report_only=""
# Two modes that launch nothing, for tests: the path rule alone, and the whole admission.
case "${1:-}" in
  --judge | --admit)
    [ $# -eq 2 ] || { echo "$1 takes one path." >&2; exit 2; }
    if [ "$1" = --judge ]; then
      if test_copy "$2"; then echo test-copy; else echo installed; fi
    else
      admit "$2" || echo refused
    fi
    exit 0
    ;;
esac
while [ $# -gt 0 ]; do
  case "$1" in
    --rounds | --taps | --out | --report)
      [ $# -ge 2 ] || { echo "$1 needs a value." >&2; exit 2; } ;;
  esac
  case "$1" in
    --rounds) rounds="$2"; shift 2 ;;
    --taps) taps="$2"; taps_given=1; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --report) report_only="$2"; shift 2 ;;
    *) break ;;
  esac
done
case "$rounds$taps" in
  *[!0-9]* | "") echo "--rounds and --taps take whole numbers." >&2; exit 2 ;;
esac
[ "$rounds" -ge 1 ] && [ "$taps" -ge 1 ] || { echo "--rounds and --taps must be 1 or more." >&2; exit 2; }

# `first sample` less `press`, in ms, one line per tap, from one marks file.
taps_ms() {
  sort -t "$(printf '\t')" -k2,2n "$1" | awk -F '\t' '
    $1=="press" { press=$2; open=1; next }
    $1=="first sample" && open { printf "%.1f\n", ($2-press)/1e6; open=0 }'
}

# The median of the numbers on stdin, or "-" for none.
median() {
  sort -n | awk '{ a[NR]=$1 } END {
    if (NR==0) { print "-"; exit }
    if (NR%2) printf "%.1f\n", a[(NR+1)/2]; else printf "%.1f\n", (a[NR/2]+a[NR/2+1])/2 }'
}

# The report from DIR, which holds <side>-<round>.marks and <side>-<round>.load. With `--taps`,
# every run must hold that many taps.
report() {
  dir=$1
  short=""
  echo "| Round | Before: median, taps | After: median, taps | Load before (before / after) |"
  echo "| --- | --- | --- | --- |"
  r=1
  while [ -f "$dir/before-$r.marks" ] || [ -f "$dir/after-$r.marks" ]; do
    row="| $r"
    for side in before after; do
      f="$dir/$side-$r.marks"
      if [ -f "$f" ]; then
        n=$(taps_ms "$f" | wc -l | tr -d ' ')
        row="$row | $(taps_ms "$f" | median) ms, $n"
        [ -n "$taps_given" ] && [ "$n" -ne "$taps" ] && short="$short $side-$r ($n of $taps)"
      else
        row="$row | -"
      fi
    done
    echo "$row | $(cat "$dir/before-$r.load" 2>/dev/null || echo -) / $(cat "$dir/after-$r.load" 2>/dev/null || echo -) |"
    r=$((r + 1))
  done
  b=$(for f in "$dir"/before-*.marks; do [ -f "$f" ] && taps_ms "$f"; done | median)
  a=$(for f in "$dir"/after-*.marks; do [ -f "$f" ] && taps_ms "$f"; done | median)
  echo
  echo "Before: $b ms. After: $a ms."
  if [ "$b" = "-" ] || [ "$a" = "-" ]; then
    echo "AC-7: not measured (no tap with a first sample on one side)."
    return 1
  fi
  if [ -n "$short" ]; then
    echo "AC-7: not measured (runs with a different number of taps:$short)."
    return 1
  fi
  awk -v b="$b" -v a="$a" 'BEGIN { d=a-b; s=(d<0)?-d:d
    printf "Difference: %+.1f ms. AC-7 (within 5 ms): %s\n", d, (s<=5)?"passed":"failed"
    exit (s<=5)?0:1 }'
}

if [ -n "$report_only" ]; then
  report "$report_only"
  exit $?
fi

[ $# -eq 2 ] || { echo "usage: scripts/keydown-turns.sh [--rounds N] [--taps N] [--out FILE] BEFORE_APP AFTER_APP" >&2; exit 2; }
before=$1
after=$2
# Never the installed app, which would run on the owner's own data beside his running copy.
refuse() {
  echo "$1 does not resolve to a test copy: give a build under target/ or a temporary folder." >&2
  exit 2
}
# The given path is kept for the refusal; the assignment would empty it first.
resolved_before=$(admit "$before") || refuse "$before"
resolved_after=$(admit "$after") || refuse "$after"
before=$resolved_before
after=$resolved_after
for app in "$before" "$after"; do
  [ -x "$app" ] || { echo "No app at $app: build it with 'cargo build --release -p hyperme-app --features custom-protocol'." >&2; exit 1; }
done

work=$(mktemp -d)
app_pid=""
# The copy runs in the background, where Ctrl-C does not reach it: stop it on any way out.
sleeper=""
trap '[ -n "$app_pid" ] && kill -9 "$app_pid" 2>/dev/null; [ -n "$sleeper" ] && kill "$sleeper" 2>/dev/null; rm -rf "$work"' EXIT
trap 'exit 130' INT TERM HUP
taps_given=1

# The taps start 10 s after launch and come every 1.6 s; then a few seconds for the last stop.
hold=$((10 + (taps * 16 + 9) / 10 + 5))

# A wait that a TERM or HUP ends at once (a plain `sleep` holds the trap until it ends).
pause() {
  sleep "$1" &
  sleeper=$!
  wait "$sleeper" || true
  sleeper=""
}

# One run of one build: writes $work/<side>-<round>.marks and .load.
run() {
  side=$1 round=$2 app=$3
  sysctl -n vm.loadavg | awk '{ print $2 }' > "$work/$side-$round.load"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/$side-$round.marks" \
    HYPERME_PERF_TAPS="$taps" "$app" >/dev/null 2>&1 &
  app_pid=$!
  echo "round $round, $side: pid $app_pid, $hold s" >&2
  pause 5
  kill -0 "$app_pid" 2>/dev/null || { echo "$side: the copy stopped at launch." >&2; app_pid=""; exit 1; }
  pause $((hold - 5))
  kill "$app_pid" 2>/dev/null || true
  # Up to 10 s to quit, then it is stopped hard; only this pid, never by name.
  n=0
  while kill -0 "$app_pid" 2>/dev/null && [ "$n" -lt 10 ]; do sleep 1; n=$((n + 1)); done
  kill -9 "$app_pid" 2>/dev/null || true
  wait "$app_pid" 2>/dev/null || true
  app_pid=""
  sleep 2
}

r=1
while [ "$r" -le "$rounds" ]; do
  if [ $((r % 2)) -eq 1 ]; then
    run before "$r" "$before"
    run after "$r" "$after"
  else
    run after "$r" "$after"
    run before "$r" "$before"
  fi
  r=$((r + 1))
done

{
  echo "Key-down on the built-in microphone, \`first sample\` less \`press\`, $taps taps per run, $rounds rounds in turns (odd rounds before first, even rounds after first)."
  echo "Machine: $(sysctl -n hw.model), macOS $(sw_vers -productVersion). Load: the one-minute average."
  echo
  report "$work" || true
} | tee "$work/report.md"
[ -n "$out" ] && cp "$work/report.md" "$out"
grep -q "AC-7 (within 5 ms): passed" "$work/report.md"
