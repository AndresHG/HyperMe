#!/bin/sh
# T-9 AC-3 (docs/plans/2026-12-10-test-system.md): idle CPU and memory of two dev-app builds,
# measured in turns, and a verdict.
#
#   scripts/idle-compare.sh [--seconds N] [--rounds R] [--settle S] [--stacks DIR] [--out FILE]
#                           [--record COMMIT] [--runner] BEFORE.app AFTER.app
#
# Before the rounds each bundle is started once and stopped, and one full round of the before
# build is run, both unmeasured: the first start of a fresh build and the first round of a
# sitting idle apart from the rest (docs/results/2026-12-11-idle-bisect-839.md). Each round starts
# one bundle's binary from this shell with no window (no walkthrough), waits
# --settle seconds (default 30), then reads the main process's processor time, footprint and idle
# wake-ups, waits --seconds (default 600), reads them again and stops the process it started, by
# its pid. Rounds alternate before, after, after, before, ... so a drift of the machine falls on
# both sides; --rounds (default 3) is the count per side. CPU is the processor time used in the
# window over the window's length, not ps's decaying average. Only the main process is read: a
# copy with no window has no web helpers (as in #839).
#
# The verdict is red (exit 1) when the after build's mean CPU or end footprint is above the
# before build's by more than the before build's measured spread (its largest round minus its
# smallest), with a floor of 0.01 percentage point of CPU and 1 MB of footprint; or when the after
# build's footprint grows inside one round by more than that, beyond the before build's own
# largest growth in a round (memory given back is not drift); or when its idle wake-ups per second are above the before build's by more than
# the before build's range, with a floor of 1 a second (a timer that wakes the app every 100 ms
# costs little CPU but ten wake-ups a second). The after build's noise never widens what is
# allowed. Exit 0 is green;
# exit 2 is a refusal or a round that measured nothing (a copy that exited early), never green.
#
# What it refuses (exit 2), before starting anything:
#   - a bundle whose identifier is not org.hyperme.HyperMe.dev (bundle-macos.sh --dev): never the
#     installed app, never a published build;
#   - a build without T-1 (its binary does not know HYPERME_REQUIRE_TEST_COPY): older builds write
#     the installed app's log folder and listen to the dictation key (#843, #845). --runner waives
#     this on a GitHub-hosted macOS runner only (rig/probe/guard.sh), where the bisect of #839
#     runs builds from before T-1 (AC-1);
#   - a bundle that is already running;
#   - --rounds or --seconds that is not a whole number of at least 1, or --settle that is not a
#     whole number (a run of no rounds would measure nothing and print a verdict).
#
# --stacks DIR keeps a 10 s `sample` of each round's process, taken after the window, to name what
# wakes it. --out FILE also writes the report there. --record COMMIT (with --out, a path inside
# this repository) appends the candidate record's line for COMMIT, `idle-compare passed|failed
# <the --out path>`, to docs/results/candidates/COMMIT.md (T-9 AC-5, read by version-gate.sh R-5);
# it refuses a run shorter than AC-3's (600 s, three rounds) and an after bundle built from
# another commit or with uncommitted changes. A refusal or an unmeasured round writes no line,
# so the gate finds none. Numbers only. macOS
# only.
set -eu
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1
here=$(dirname "$0")
# shellcheck source=scripts/sample-lib.sh
. "$here/sample-lib.sh"
# shellcheck source=rig/probe/guard.sh
. "$here/../rig/probe/guard.sh"

seconds=600
rounds=3
settle=30
stacks=""
out=""
record=""
runner=0
while [ $# -gt 0 ]; do
  case "$1" in
    --seconds) seconds="$2"; shift 2 ;;
    --rounds) rounds="$2"; shift 2 ;;
    --settle) settle="$2"; shift 2 ;;
    --stacks) stacks="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --record) record="$2"; shift 2 ;;
    --runner) runner=1; shift ;;
    -*) echo "unknown option: $1" >&2; exit 2 ;;
    *) break ;;
  esac
done
[ $# -eq 2 ] || { echo "usage: idle-compare.sh [options] BEFORE.app AFTER.app" >&2; exit 2; }
before="$1"; after="$2"

refuse() { echo "REFUSED: $*" >&2; exit 2; }
whole() { case "$1" in "" | *[!0-9]*) return 1 ;; esac; }
whole "$rounds" && [ "$rounds" -ge 1 ] || refuse "--rounds takes a whole number of at least 1, not '$rounds'"
whole "$seconds" && [ "$seconds" -ge 1 ] || refuse "--seconds takes a whole number of at least 1, not '$seconds'"
whole "$settle" || refuse "--settle takes a whole number, not '$settle'"

root=$(cd "$here/.." && pwd)
if [ -n "$record" ]; then
  [ -n "$out" ] || refuse "--record needs --out, the evidence its line names"
  case "$record" in *[!0-9a-f]*|"") refuse "--record takes a full commit, not '$record'" ;; esac
  [ ${#record} = 40 ] || refuse "--record takes a full commit (40 characters), not '$record'"
  case "$out" in /*) out_abs="$out" ;; *) out_abs="$PWD/$out" ;; esac
  case "$out_abs" in "$root"/*) evidence="${out_abs#"$root"/}" ;;
    *) refuse "--record needs --out inside this repository, so the line's evidence is a repository path" ;; esac
  # The record stands for AC-3's comparison of that very build: 600 s, three rounds a side.
  [ "$seconds" -ge 600 ] && [ "$rounds" -ge 3 ] ||
    refuse "--record needs at least --seconds 600 and --rounds 3 (AC-3), not $seconds s and $rounds"
fi
if [ "$runner" = 1 ]; then
  rig_hosted_check "$(id -un)" || refuse "--runner runs only on a GitHub-hosted macOS runner"
fi

plist_value() { # FILE KEY: the string after KEY in a plist written by bundle-macos.sh
  sed -n "s:.*<key>$2</key><string>\(.*\)</string>.*:\1:p" "$1" | head -1
}

check_bundle() {
  b="$1"
  [ -f "$b/Contents/Info.plist" ] || refuse "$b is not an app bundle (no Contents/Info.plist)"
  id=$(plist_value "$b/Contents/Info.plist" CFBundleIdentifier)
  [ "$id" = "org.hyperme.HyperMe.dev" ] || refuse "$b has identifier '$id', not the dev app's org.hyperme.HyperMe.dev"
  [ -x "$b/Contents/MacOS/hyperme" ] || refuse "$b has no Contents/MacOS/hyperme"
  if [ "$runner" = 0 ] && ! grep -q HYPERME_REQUIRE_TEST_COPY "$b/Contents/MacOS/hyperme"; then
    refuse "$b is a build without T-1 (#843, #845): it may write the installed app's logs and hear its keys"
  fi
  if pgrep -f "$b/Contents/MacOS/hyperme" >/dev/null 2>&1; then
    refuse "$b is already running"
  fi
}
check_bundle "$before"
check_bundle "$after"
if [ -n "$record" ]; then
  built=$(plist_value "$after/Contents/Info.plist" HyperMeGitCommit)
  case "$built" in
    *-dirty|"") refuse "--record: the after build ($built) is not a clean commit" ;;
  esac
  case "$record" in
    "$built"*) ;;
    *) refuse "--record $record: the after build is $built, another commit" ;;
  esac
fi
[ -z "$stacks" ] || mkdir -p "$stacks"

# One round of BUNDLE: prints "cpu_seconds footprint_start_kib footprint_end_kib wakeups".
# HM_IDLE_SAMPLER replaces it in scripts/test-idle-compare.sh with stand-in samples.
real_round() {
  exe="$1/Contents/MacOS/hyperme"
  HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
  pid=$!
  sleep "$settle"
  kill -0 "$pid" 2>/dev/null || { echo "exited"; return 0; }
  c0=$(hm_cpu_seconds "$pid"); f0=$(hm_footprint_kib "$pid"); w0=$(hm_idle_wakeups "$pid")
  sleep "$seconds"
  if ! kill -0 "$pid" 2>/dev/null; then echo "exited"; return 0; fi
  c1=$(hm_cpu_seconds "$pid"); f1=$(hm_footprint_kib "$pid"); w1=$(hm_idle_wakeups "$pid")
  if [ -n "$stacks" ]; then
    sample "$pid" 10 -file "$stacks/$2-$3.txt" >/dev/null 2>&1 || true
  fi
  stop "$pid"
  # A reading that could not be taken is never read as 0: the round is not measured.
  for v in "$c0" "$c1" "$f0" "$f1" "$w0" "$w1"; do
    [ -n "$v" ] || { echo "unreadable"; return 0; }
  done
  echo "$c0 $c1 $f0 $f1 $w0 $w1" |
    awk '{ printf "%.2f %d %d %d\n", $2 - $1, $3, $4, $6 - $5 }'
}

# Stops the process this script started, by its pid, and waits until it is gone.
stop() {
  kill "$1" 2>/dev/null || true
  n=0
  while kill -0 "$1" 2>/dev/null && [ $n -lt 20 ]; do sleep 0.5; n=$((n + 1)); done
  kill -9 "$1" 2>/dev/null || true
  wait "$1" 2>/dev/null || true
}

round() { # SIDE BUNDLE N
  if [ -n "${HM_IDLE_SAMPLER:-}" ]; then
    $HM_IDLE_SAMPLER "$1" "$2" "$3"
  else
    real_round "$2" "$1" "$3"
  fi
}

results=$(mktemp)
trap 'rm -f "$results"' EXIT
if [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  for b in "$before" "$after"; do
    echo "Warm-up start of $b, not measured…" >&2
    exe="$b/Contents/MacOS/hyperme"
    HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
    warm=$!
    sleep "$settle"
    stop "$warm"
  done
fi
# The first round of a sitting reads apart from the rest (the runner's before round 1, in CPU
# and in wake-ups, docs/results/2026-12-11-idle-bisect-839.md), and it would always be the before
# side's: one full round of the before build is run first and thrown away.
echo "Round 0, before: idle for $seconds s, not counted…" >&2
round before "$before" 0 >/dev/null
i=1
while [ $i -le "$rounds" ]; do
  if [ $((i % 2)) = 1 ]; then order="before after"; else order="after before"; fi
  for side in $order; do
    if [ "$side" = before ]; then b="$before"; else b="$after"; fi
    echo "Round $i, $side: idle for $seconds s…" >&2
    line=$(round "$side" "$b" "$i")
    if ! echo "$line" | awk 'NF == 4 { for (i = 1; i <= 4; i++) if ($i !~ /^-?[0-9.]+$/) exit 1; exit 0 } { exit 1 }'; then
      echo "NOT MEASURED: round $i of $side exited or gave no reading ($line)" >&2; exit 2
    fi
    echo "$side $i $line" >> "$results"
  done
  i=$((i + 1))
done

report=$(awk -v secs="$seconds" '
  { side=$1; cpu=$3 / secs * 100; fp=$5; wk=$6 / secs
    printf "| %s | %d | %.3f%% | %.1f MB | %.1f MB | %.2f |\n", side, $2, cpu, $4/1024, fp/1024, wk > "/dev/stderr"
    n[side]++; sc[side]+=cpu; sf[side]+=fp; sw[side]+=wk
    if (!(side in mxw) || wk > mxw[side]) mxw[side]=wk
    if (!(side in mnw) || wk < mnw[side]) mnw[side]=wk
    if (!(side in mxc) || cpu > mxc[side]) mxc[side]=cpu
    if (!(side in mnc) || cpu < mnc[side]) mnc[side]=cpu
    if (!(side in mxf) || fp > mxf[side]) mxf[side]=fp
    if (!(side in mnf) || fp < mnf[side]) mnf[side]=fp
    g = $5 - $4; if (!(side in mxg) || g > mxg[side]) mxg[side]=g }
  END {
    for (s in n) { mc[s]=sc[s]/n[s]; mf[s]=sf[s]/n[s]; mw[s]=sw[s]/n[s]; rc[s]=mxc[s]-mnc[s]; rf[s]=mxf[s]-mnf[s]; rw[s]=mxw[s]-mnw[s] }
    tc = rc["before"]; if (tc < 0.01) tc = 0.01
    tf = rf["before"]; if (tf < 1024) tf = 1024
    tw = rw["before"]; if (tw < 1) tw = 1
    red = 0
    if (mc["after"] - mc["before"] > tc) { red = 1; why = why " CPU" }
    if (mf["after"] - mf["before"] > tf) { red = 1; why = why " footprint" }
    else if (mxg["after"] - (mxg["before"] > 0 ? mxg["before"] : 0) > tf) { red = 1; why = why " footprint drift" }
    if (mw["after"] - mw["before"] > tw) { red = 1; why = why " wake-ups" }
    printf "before: CPU %.3f%% (range %.3f), footprint %.1f MB (range %.1f MB), wake-ups %.2f/s (range %.2f)\n", mc["before"], rc["before"], mf["before"]/1024, rf["before"]/1024, mw["before"], rw["before"]
    printf "after:  CPU %.3f%% (range %.3f), footprint %.1f MB (range %.1f MB), wake-ups %.2f/s (range %.2f)\n", mc["after"], rc["after"], mf["after"]/1024, rf["after"]/1024, mw["after"], rw["after"]
    printf "allowed: CPU +%.3f, footprint +%.1f MB, wake-ups +%.2f/s\n", tc, tf/1024, tw
    if (red) printf "verdict: RED (worse:%s)\n", why; else print "verdict: GREEN"
  }' "$results" 2>"$results.rows")
rows=$(cat "$results.rows"); rm -f "$results.rows"

full="# Idle comparison (T-9), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model 2>/dev/null || uname -m), macOS $(sw_vers -productVersion 2>/dev/null || uname -r)
- Before: $(plist_value "$before/Contents/Info.plist" HyperMeGitCommit) ($before)
- After: $(plist_value "$after/Contents/Info.plist" HyperMeGitCommit) ($after)
- Rounds: $rounds a side, $seconds s each after $settle s to settle; main process only
- Tools: processor time from \`ps -o time\`, \`footprint -p\` at both ends, idle wake-ups from \`top\`

| Build | Round | CPU | Footprint at start | Footprint at end | Idle wake-ups per s |
| --- | --- | --- | --- | --- | --- |
$rows

$report
"
printf '%s' "$full"
if [ -n "$out" ]; then mkdir -p "$(dirname "$out")"; printf '%s' "$full" > "$out"; fi
verdict=passed
case "$report" in *"verdict: RED"*) verdict=failed ;; esac
if [ -n "$record" ]; then
  mkdir -p "$root/docs/results/candidates"
  echo "idle-compare $verdict $evidence" >> "$root/docs/results/candidates/$record.md"
fi
[ "$verdict" = passed ]
