#!/bin/sh
# T-9 AC-3 (docs/plans/2026-12-10-test-system.md): idle CPU and memory of two dev-app builds,
# measured in turns, and a verdict.
#
#   scripts/idle-compare.sh [--seconds N] [--rounds R] [--settle S] [--stacks DIR] [--out FILE]
#                           [--record COMMIT] [--runner] [--whole] [--home] [--stores DIR]
#                           BEFORE.app AFTER.app
#
# Before the rounds each bundle is started once and stopped, and one full round of the before
# build is run, both unmeasured: the first start of a fresh build and the first round of a
# sitting idle apart from the rest (docs/results/2026-12-11-idle-bisect-839.md). Each round starts
# one bundle's binary from this shell with no window (no walkthrough), waits
# --settle seconds (default 30), then reads the main process's processor time, footprint and idle
# wake-ups, waits --seconds (default 600), reads them again and stops the process it started, by
# its pid. Rounds alternate before, after, after, before, ... so a drift of the machine falls on
# both sides; --rounds (default 3) is the count per side. CPU is the processor time used in the
# window over the window's length, not ps's decaying average. The verdict reads the main process;
# the copy's WebKit helpers (the hidden pill's page, GPU, Networking) are read with --whole.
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
#
# --whole (#1193) also reads, at the end of each round's window, the physical footprint of the
# copy's main process and of every WebKit helper macOS holds it responsible for (the GPU, the
# Networking and one WebContent per page), found again at that moment as scripts/measure-idle.sh
# does (hm_responsible_pids), and reports each process and their total against the 100 MB budget.
# The after build is also red (exit 1) when its whole app is over the budget in any round; the
# difference from the before build is reported, not judged (the runner's numbers that decided it
# are in docs/results/2026-12-21-whole-app-idle.md). The main process's rules are unchanged. A
# round whose helpers could not all be read, or that found none, is not measured (exit 2).
# --home (#1193) starts each copy with Home open (HYPERME_OPEN_HOME=home), as a person who looked
# at it once, and closes it with one click on its close button (rig/fixture/Gesture.swift, `close`)
# before the settle; a round whose Home did not open or did not close is not measured. It opens a
# window and clicks, so it runs only on a GitHub-hosted macOS runner. HM_GESTURE names a compiled
# gesture helper (else `swift rig/fixture/Gesture.swift`), HM_RESPONSIBLE_PID a compiled
# scripts/responsible-pid.swift.
#
# --stores DIR (spec 1291, AC-34) gives each build a data folder of its own, DIR/before and
# DIR/after, each made by that build and holding the same count of open to-dos: a build refuses a
# to-do file that a newer one has opened, so with one shared folder only the newer holds them. A
# fresh copy of its folder is put in place before every start. A round counts only if at its end the
# app had the file open, with every to-do in it and its schema unchanged, and had not logged that
# daily tasks are off; else it is not measured (exit 2). It replaces the test copy's data folder,
# so it runs only on a GitHub-hosted macOS runner.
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
whole=0
home=0
stores=""
while [ $# -gt 0 ]; do
  case "$1" in
    --seconds) seconds="$2"; shift 2 ;;
    --rounds) rounds="$2"; shift 2 ;;
    --settle) settle="$2"; shift 2 ;;
    --stacks) stacks="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --record) record="$2"; shift 2 ;;
    --runner) runner=1; shift ;;
    --whole) whole=1; shift ;;
    --home) home=1; shift ;;
    --stores) stores="$2"; shift 2 ;;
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
# With stand-in rounds (HM_IDLE_SAMPLER, the script's test) nothing is started and nothing clicked.
if [ "$home" = 1 ] && [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  rig_hosted_check "$(id -un)" || refuse "--home opens Home and clicks it: it runs only on a GitHub-hosted macOS runner"
fi
if [ -n "$stores" ] && [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  rig_hosted_check "$(id -un)" || refuse "--stores replaces the test copy's data folder: it runs only on a GitHub-hosted macOS runner"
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

gesture() {
  if [ -n "${HM_GESTURE:-}" ]; then "$HM_GESTURE" "$@"; else swift "$root/rig/fixture/Gesture.swift" "$@"; fi
}

# Home opened at the start, then closed with a click on its close button: prints "home closed",
# "home not-opened" or "home not-closed". Home is the app's one window with a minimise button
# (`gesture frame` finds it through accessibility; the bubble and the pill have none).
home_once() {
  n=0
  until gesture frame "$1" >/dev/null 2>&1; do
    n=$((n + 1)); [ $n -lt 40 ] || { echo "home not-opened"; return 0; }
    sleep 0.5
  done
  # The page loads before the click, as when a person looks at it.
  sleep 5
  gesture close "$1" >/dev/null || true
  n=0
  while gesture frame "$1" >/dev/null 2>&1; do
    n=$((n + 1)); [ $n -lt 20 ] || { echo "home not-closed"; return 0; }
    sleep 0.5
  done
  echo "home closed"
}

# The whole app now: "whole TOTAL_KIB name:kib ..." for the main process and each helper macOS
# holds it responsible for, found now; "whole unreadable" when one could not be read, "whole
# no-helper" when none was found (a WebKit app always has one).
whole_reading() {
  helpers=$(hm_responsible_pids "$1" | tr '\n' ' ')
  [ -n "${helpers# }" ] || { echo "whole no-helper"; return 0; }
  total=0; parts=""
  for p in "$1" $helpers; do
    k=$(hm_footprint_exact_kib "$p")
    name=$(ps -o comm= -p "$p" 2>/dev/null | sed 's#.*/##' | tr ' ' '_')
    case "$k" in "" | *[!0-9]*) echo "whole unreadable"; return 0 ;; esac
    total=$((total + k)); parts="$parts ${name:-unknown}:$k"
  done
  echo "whole $total$parts"
}

# The test copy's data folder and log, and what its to-do file holds: "OPEN_TODOS SCHEMA".
data="$HOME/Library/Application Support/HyperMe Dev"
warnings="$HOME/Library/Logs/HyperMe Dev/warnings.log"
store_reading() { # FOLDER
  [ -f "$1/hyperme.sqlite3" ] || return 1
  sqlite3 -cmd ".timeout 5000" -separator ' ' "$1/hyperme.sqlite3" \
    "SELECT (SELECT count(*) FROM task WHERE status = 'open'), user_version FROM pragma_user_version;" 2>/dev/null
}

# A fresh copy of SIDE's folder as the test copy's data folder.
put_store() { rm -rf "$data" && cp -R "$stores/$1" "$data"; }

warning_lines() { if [ -f "$warnings" ]; then wc -l < "$warnings" | tr -d ' '; else echo 0; fi; }

# After SIDE's round, its copy still running as PID: "store held N", or why it does not count.
# LINES is the log's length before the start. A refused file is closed again, so lsof tells.
store_line() { # SIDE PID LINES
  want=$(store_reading "$stores/$1") || want=""
  now=$(store_reading "$data") || now=""
  if [ -z "$want" ] || [ -z "$now" ]; then echo "store unreadable"
  elif [ "$now" != "$want" ]; then echo "store changed (to-dos and schema: $want, now $now)"
  elif ! lsof -a -p "$2" -Fn 2>/dev/null | grep -q '/hyperme\.sqlite3$'; then echo "store not-open"
  elif [ -f "$warnings" ] && tail -n "+$(($3 + 1))" "$warnings" | grep -q 'daily tasks are off'; then echo "store off"
  else echo "store held ${want%% *}"; fi
}

if [ -n "$stores" ] && [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  b=$(store_reading "$stores/before") || refuse "--stores: no to-do file to read in $stores/before"
  a=$(store_reading "$stores/after") || refuse "--stores: no to-do file to read in $stores/after"
  [ "${b%% *}" = "${a%% *}" ] && [ "${b%% *}" -ge 1 ] ||
    refuse "--stores: before holds ${b%% *} open to-dos and after ${a%% *}, not the same count of at least 1"
fi

# One round of BUNDLE: prints "cpu_seconds footprint_start_kib footprint_end_kib wakeups", then,
# with --home, the line of home_once, with --whole, the line of whole_reading and, with --stores,
# the line of store_line.
# HM_IDLE_SAMPLER replaces it in scripts/test-idle-compare.sh with stand-in samples.
real_round() {
  exe="$1/Contents/MacOS/hyperme"
  if [ -n "$stores" ]; then put_store "$2" || { echo "no data folder"; return 0; }; fi
  logged=$(warning_lines)
  if [ "$home" = 1 ]; then
    HYPERME_OPEN_HOME=home HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
  else
    HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
  fi
  pid=$!
  home_line=""
  [ "$home" = 0 ] || home_line=$(home_once "$pid")
  sleep "$settle"
  kill -0 "$pid" 2>/dev/null || { echo "exited"; return 0; }
  c0=$(hm_cpu_seconds "$pid"); f0=$(hm_footprint_exact_kib "$pid"); w0=$(hm_idle_wakeups "$pid")
  # Throwaway measure of spec 922: the processor time of WebKit's helpers, where the pages run.
  helpers=""; h0=""
  [ "$whole" = 0 ] || { helpers=$(hm_responsible_pids "$pid" | tr '\n' ' '); h0=$(hm_cpu_seconds $helpers); }
  sleep "$seconds"
  if ! kill -0 "$pid" 2>/dev/null; then echo "exited"; return 0; fi
  c1=$(hm_cpu_seconds "$pid"); f1=$(hm_footprint_exact_kib "$pid"); w1=$(hm_idle_wakeups "$pid")
  if [ "$whole" = 1 ]; then
    h1=$(hm_cpu_seconds $helpers)
    now=$(hm_responsible_pids "$pid" | tr '\n' ' ')
    if [ -z "$helpers" ] || [ "$now" != "$helpers" ] || [ -z "$h0" ] || [ -z "$h1" ]; then echo "Helpers, $2, round $3: not read (then: $helpers; now: $now)" >&2
    else echo "Helpers, $2, round $3: $(echo "$h0 $h1 $seconds" | awk '{ printf "%.3f", ($2 - $1) / $3 * 100 }')% of a core" >&2; fi
  fi
  whole_line=""
  [ "$whole" = 0 ] || whole_line=$(whole_reading "$pid")
  held_line=""
  [ -z "$stores" ] || held_line=$(store_line "$2" "$pid" "$logged")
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
  [ -z "$home_line" ] || echo "$home_line"
  [ -z "$whole_line" ] || echo "$whole_line"
  [ -z "$held_line" ] || echo "$held_line"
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
wholes=$(mktemp)
trap 'code=$?; if [ "$code" = 2 ]; then echo "Rounds read before it stopped (side, round, CPU s, KiB at start, KiB at end, wake-ups):"; cat "$results"; echo "Whole app (side, round, KiB, each):"; cat "$wholes"; fi >&2; rm -f "$results" "$wholes"; exit "$code"' EXIT
if [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  for side in before after; do
    if [ "$side" = before ]; then b="$before"; else b="$after"; fi
    if [ -n "$stores" ]; then put_store "$side"; fi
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
    out_lines=$(round "$side" "$b" "$i")
    line=$(echo "$out_lines" | sed -n 1p)
    [ "$line" != exited ] || { echo "NOT MEASURED: round $i of $side: the app EXITED by itself" >&2; exit 2; }
    if [ "$home" = 1 ]; then
      h=$(echo "$out_lines" | sed -n 's/^home //p')
      [ "$h" = closed ] || { echo "NOT MEASURED: round $i of $side: Home ${h:-gave no state} (--home)" >&2; exit 2; }
    fi
    if [ "$whole" = 1 ]; then
      wl=$(echo "$out_lines" | sed -n 's/^whole //p')
      case "$wl" in
        [0-9]*) echo "$side $i $wl" >> "$wholes" ;;
        *) echo "NOT MEASURED: round $i of $side: the whole app was not read (${wl:-no reading})" >&2; exit 2 ;;
      esac
    fi
    if [ -n "$stores" ]; then
      held=$(echo "$out_lines" | sed -n 's/^store //p')
      case "$held" in
        "held "[1-9]*) todos="${held#held }" ;;
        *) echo "NOT MEASURED: round $i of $side: its to-dos: ${held:-no reading} (--stores)" >&2; exit 2 ;;
      esac
    fi
    if ! echo "$line" | awk 'NF == 4 { for (i = 1; i <= 4; i++) if ($i !~ /^-?[0-9.]+$/) exit 1; exit 0 } { exit 1 }'; then
      echo "NOT MEASURED: round $i of $side exited or gave no reading ($line)" >&2; exit 2
    fi
    echo "$side $i $line" >> "$results"
  done
  i=$((i + 1))
done

# The whole app's budget (--whole): the after build is red when its largest total in a round is
# not under it ("under 100 MB", CLAUDE.md: exactly 100 MB counts as over). Only the budget is judged, not a difference from the before build (#1193: on the
# runner the whole app read 54 to 55 MB with a spread of about 1 MB, so 100 MB is far from noise,
# but one sitting cannot show how far a total moves between sittings).
budget_kib=102400
over=0
if [ "$whole" = 1 ]; then
  over=$(awk -v b="$budget_kib" '$1 == "after" && $3 >= b { o = 1 } END { print o + 0 }' "$wholes")
fi
report=$(awk -v secs="$seconds" -v over="$over" '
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
    if (over) { red = 1; why = why " whole app over the 100 MB budget" }
    printf "before: CPU %.3f%% (range %.3f), footprint %.1f MB (range %.1f MB), wake-ups %.2f/s (range %.2f)\n", mc["before"], rc["before"], mf["before"]/1024, rf["before"]/1024, mw["before"], rw["before"]
    printf "after:  CPU %.3f%% (range %.3f), footprint %.1f MB (range %.1f MB), wake-ups %.2f/s (range %.2f)\n", mc["after"], rc["after"], mf["after"]/1024, rf["after"]/1024, mw["after"], rw["after"]
    printf "allowed: CPU +%.3f, footprint +%.1f MB, wake-ups +%.2f/s\n", tc, tf/1024, tw
    if (red) printf "verdict: RED (worse:%s)\n", why; else print "verdict: GREEN"
  }' "$results" 2>"$results.rows")
rows=$(cat "$results.rows"); rm -f "$results.rows"

# The whole app at each round's end (--whole): each side against the budget; the after build's
# total is judged above (over), a difference from the before build is reported, not judged.
whole_section=""
if [ "$whole" = 1 ]; then
  whole_rows=$(awk '{ procs = ""
    for (i = 4; i <= NF; i++) { split($i, a, ":"); procs = procs (i > 4 ? ", " : "") sprintf("%s %.1f MB", a[1], a[2] / 1024) }
    printf "| %s | %d | %d | %s | %.1f MB |\n", $1, $2, NF - 3, procs, $3 / 1024 }' "$wholes")
  whole_summary=$(awk -v b="$budget_kib" '
    { n[$1]++; s[$1] += $3; if (!($1 in m) || $3 > m[$1]) m[$1] = $3 }
    END { for (side in n) printf "%s: whole app %.1f MB mean, %.1f MB largest: %s the %d MB budget\n", side, s[side] / n[side] / 1024, m[side] / 1024, (m[side] >= b ? "OVER" : "under"), b / 1024 }' "$wholes" | sort)
  whole_section="
## Whole app at the end of each round

The main process and every WebKit helper macOS holds it responsible for, found again at the
reading; \`footprint -f bytes -p\` of each. The after build is red when a round of it is over the
budget; a difference from the before build is reported, not judged.

| Build | Round | Processes | Each | Total |
| --- | --- | --- | --- | --- |
$whole_rows

$whole_summary
"
fi
state="main process only"
[ "$whole" = 0 ] || state="verdict on the main process; the whole app read at each round's end"
[ "$home" = 0 ] || state="$state; Home opened at the start and closed before the settle"
[ -z "$stores" ] || state="$state; each build on its own data folder, $todos open to-dos held in every round"

full="# Idle comparison (T-9), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model 2>/dev/null || uname -m), macOS $(sw_vers -productVersion 2>/dev/null || uname -r)
- Before: $(plist_value "$before/Contents/Info.plist" HyperMeGitCommit) ($before)
- After: $(plist_value "$after/Contents/Info.plist" HyperMeGitCommit) ($after)
- Rounds: $rounds a side, $seconds s each after $settle s to settle; $state
- Tools: processor time from \`ps -o time\`, \`footprint -p\` at both ends, idle wake-ups from \`top\`

| Build | Round | CPU | Footprint at start | Footprint at end | Idle wake-ups per s |
| --- | --- | --- | --- | --- | --- |
$rows

$report
$whole_section"
printf '%s' "$full"
if [ -n "$out" ]; then mkdir -p "$(dirname "$out")"; printf '%s' "$full" > "$out"; fi
verdict=passed
case "$report" in *"verdict: RED"*) verdict=failed ;; esac
if [ -n "$record" ]; then
  mkdir -p "$root/docs/results/candidates"
  echo "idle-compare $verdict $evidence" >> "$root/docs/results/candidates/$record.md"
fi
[ "$verdict" = passed ]
