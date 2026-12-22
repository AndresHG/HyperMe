#!/bin/sh
# T-9 AC-3 (docs/plans/2026-12-10-test-system.md): idle CPU and memory of two dev-app builds,
# measured in turns, and a verdict.
#
#   scripts/idle-compare.sh [--seconds N] [--rounds R] [--settle S] [--stacks DIR] [--out FILE]
#                           [--record COMMIT] [--runner] [--whole] [--home]
#                           [--after-env NAME=VALUE [--env NAME=VALUE]] BEFORE.app AFTER.app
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
# --after-env HYPERME_STAGE=worst (spec 1192, slice 0b (a)) compares one rig build with itself: the
# after copies ("worst") get the variable, which gives the pill panel's web view the worst-case
# stage, and the before copies ("unset") do not. --env HYPERME_PILL_DEMO=working goes to both
# sides, for the working pill; without it the state is at rest. No other variable or value is
# taken. The rounds are the ones above; the verdict is the spec's own and replaces the one above:
#   - memory: the helpers' footprint (WebContent, GPU, Networking) with the variable, minus the
#     footprint without it, times 4 (scale 2 against the runner's 1), is under 10 MB; and that
#     added to the owner's Mac total (79.4 MB, docs/results/2026-12-04-hyper-gate-2.md) is under
#     100 MB;
#   - CPU of every process, at rest only: under 0.5%, and no more than without the variable plus
#     that side's spread. The working pill's is reported.
# Exit 0 is PASS, 1 FAIL, 2 inconclusive. A round counts only when the copy itself said, at both
# ends of its window (GET /rig/stage), that the web view had the stage on the one side and its
# window's size on the other (the window keeps the pill's size on both, so its bounds would
# not tell), that the panel could be seen and that it showed that state; when every kind of helper
# was found, as many as in the first round; when no process was replaced during it; when no
# footprint and no CPU sum read 0; and when the display's scale was 1. The unmeasured first round is
# checked the same way, so a bad setup ends the run there. A run that would pass is inconclusive
# when the app's own process, which the spec does not judge, grew by 10 MB or more times 4. Each copy
# runs a scenario of its own (HYPERME_RIG), so this is only for a GitHub-hosted macOS runner. It
# takes at least 3 rounds of 180 s. The scenarios' folders are kept in --stacks DIR/rig.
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
stage=0
after_env=""
shared=0
shared_env=""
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
    --after-env) stage=1; after_env="$2"; shift 2 ;;
    --env) shared=1; shared_env="$2"; shift 2 ;;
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

if [ "$shared" = 1 ]; then
  [ "$stage" = 1 ] || refuse "--env goes with --after-env"
  [ "$shared_env" = HYPERME_PILL_DEMO=working ] || refuse "--env takes HYPERME_PILL_DEMO=working only, not '$shared_env'"
fi
view=none
stage_state="at rest"
if [ "$stage" = 1 ]; then
  [ "$after_env" = HYPERME_STAGE=worst ] || refuse "--after-env takes HYPERME_STAGE=worst only, not '$after_env'"
  [ "$home" = 0 ] && [ -z "$record" ] || refuse "--after-env takes neither --home nor --record"
  [ "$seconds" -ge 180 ] && [ "$rounds" -ge 3 ] ||
    refuse "--after-env needs at least --seconds 180 and --rounds 3 (spec 1192, slice 0b), not $seconds s and $rounds"
  [ "$(cd "$before" 2>/dev/null && pwd -P)" = "$(cd "$after" 2>/dev/null && pwd -P)" ] ||
    refuse "--after-env compares one bundle with itself, not $before with $after"
  if [ -z "${HM_IDLE_SAMPLER:-}" ]; then
    rig_hosted_check "$(id -un)" || refuse "--after-env starts a rig scenario: it runs only on a GitHub-hosted macOS runner"
  fi
  whole=1
  [ "$shared" = 0 ] || { view=working; stage_state=working; }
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
  gesture close "$1" >/dev/null 2>&1 || true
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

# Starts EXE for ROUND of SIDE with a scenario and folders of its own under $rigs, and sets pid and
# rig_dir. Each side gets the shared variable; only the after side gets --after-env's, whatever this
# script's own environment has.
stage_launch() { # SIDE ROUND EXE
  rig_dir="$rigs/$1-$2"
  mkdir -p "$rig_dir"
  # Speech and cleanup are required and never reached.
  cat > "$rig_dir/scenario.toml" <<TOML
data_dir = "$rig_dir/data"
logs_dir = "$rig_dir/logs"
[speech]
transcript = "unused"
[cleanup]
text = "Unused."
TOML
  side_env=""
  [ "$1" != after ] || side_env="$after_env"
  # shellcheck disable=SC2086 # NAME=VALUE or nothing, from the allowed list
  env -u HYPERME_STAGE -u HYPERME_PILL_DEMO HYPERME_NO_WALKTHROUGH=1 \
    HYPERME_RIG="$rig_dir/scenario.toml" $shared_env $side_env "$3" > "$rig_dir/app.out" 2>&1 &
  pid=$!
}

# What the copy of RIG_DIR says its pill panel is now (app/src-tauri/src/rig.rs, `StageSeen`):
# "<web view> <window> <scale> <seen|occluded|ordered-out> <moving|still> <view>", or "no-answer".
stage_reading() { # RIG_DIR
  port=$(sed -n 's|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' "$1/data/config.toml" 2>/dev/null | head -1)
  curl -sf --max-time 10 "http://127.0.0.1:${port:-1}/rig/stage" 2>/dev/null || echo no-answer
}

# Why READING is not the panel this side and state should have; nothing when it is.
stage_wrong() { # SIDE READING
  echo "$2" | awk -v side="$1" -v view="$view" '
    { n = NF; split($1, w, "x"); split($2, p, "x") }
    END {
      number = "^[0-9]+([.][0-9]+)?$"
      if (NR != 1 || n != 6 || w[1] !~ number || w[2] !~ number || p[1] !~ number || p[2] !~ number) print "the stage was not read (" $0 ")"
      else if (side == "after" && $1 != "3008x1692") print "the web view is " $1 ", not the stage"
      else if (side == "before" && (w[1] > p[1] + 1 || w[2] > p[2] + 1)) print "the web view is " $1 ", larger than its window " $2 ", without the variable"
      else if (w[1] == 0 || w[2] == 0 || p[1] >= 3008 || p[2] >= 1692) print "the panel is " $2 " with a web view of " $1 ", not a pill panel"
      else if ($3 != 1) print "the display\047s scale is " $3 ", not 1"
      else if ($4 != "seen") print "the panel is " $4
      else if ($6 != view) print "the panel shows " $6 ", not " view
      else if (view == "working" && $5 != "moving") print "the working pill stands still"
    }'
}

# The processor time so far of the copy and every WebKit helper, found now: "pid,pid,... SECONDS".
# "no-helper" or "unreadable" when that is not every process.
app_cpu() { # PID
  helpers=$(hm_responsible_pids "$1" | tr '\n' ' ')
  [ -n "${helpers# }" ] || { echo no-helper; return 0; }
  ids=""; used=0
  for p in "$1" $helpers; do
    s=$(hm_cpu_seconds "$p")
    [ -n "$s" ] || { echo unreadable; return 0; }
    ids="$ids$p,"; used=$(echo "$used $s" | awk '{ printf "%.2f", $1 + $2 }')
  done
  echo "$ids $used"
}

# The seconds between two app_cpu readings of the same processes; "changed" when a process came
# or went (its time would be missed), else the reading that failed.
cpu_between() { # START END
  for v in "$1" "$2"; do case "$v" in *,\ *) ;; *) echo "$v"; return 0 ;; esac; done
  [ "${1%% *}" = "${2%% *}" ] || { echo changed; return 0; }
  echo "${1#* } ${2#* }" | awk '{ printf "%.2f\n", $2 - $1 }'
}

# Why WHOLE (whole_reading's "TOTAL name:kib ...") does not hold every helper and a footprint of
# each process; nothing when it does.
helpers_wrong() { # WHOLE
  for kind in WebContent GPU Networking; do
    case "$1" in *".WebKit.$kind:"*) ;; *) echo "no $kind helper"; return 0 ;; esac
  done
  # A live process never has a footprint of 0: it is a reading that failed.
  echo "$1" | awk '{ for (i = 2; i <= NF; i++) { k = $i; sub(/.*:/, "", k); if (k + 0 <= 0) { sub(/:[^:]*$/, "", $i); print $i " reads 0"; exit } } }'
}

# The spec's verdict on FILE's rounds ("side round helpers helpers_kib main_kib cpu_seconds web
# window scale"). The memory rule adds before it divides, so 10 MB exactly is never rounded under it.
stage_verdict() { # FILE ROUNDS SECONDS STATE
  awk -v rounds="$2" -v secs="$3" -v state="$4" '
    { n[$1]++; seen[$1, $2]++; if (seen[$1, $2] > 1) twice = 1
      h[$1] += $4; m[$1] += $5; c = $6 / secs * 100; cpu[$1] += c
      if (!($1 in mxc) || c > mxc[$1]) mxc[$1] = c
      if (!($1 in mnc) || c < mnc[$1]) mnc[$1] = c
      if (!($1 in mxh) || $4 > mxh[$1]) mxh[$1] = $4
      if (!($1 in mnh) || $4 < mnh[$1]) mnh[$1] = $4 }
    END {
      if (n["before"] != rounds || n["after"] != rounds || twice) {
        printf "verdict: INCONCLUSIVE (%d unset and %d worst rounds measured, %d a side planned)\n", n["before"], n["after"], rounds
        exit
      }
      b = cpu["before"] / rounds; a = cpu["after"] / rounds; spread = mxc["before"] - mnc["before"]
      more = (h["after"] - h["before"]) * 4
      printf "helpers: unset %.2f MB (range %.2f), worst %.2f MB (range %.2f)\n", h["before"] / rounds / 1024, (mxh["before"] - mnh["before"]) / 1024, h["after"] / rounds / 1024, (mxh["after"] - mnh["after"]) / 1024
      printf "memory: the difference times 4 is %.2f MB (under 10 MB)\n", more / rounds / 1024
      grew = (m["after"] - m["before"]) * 4
      printf "app\047s own process: unset %.2f MB, worst %.2f MB; the difference times 4 is %.2f MB (no rule of the spec; 10 MB or more is inconclusive)\n", m["before"] / rounds / 1024, m["after"] / rounds / 1024, grew / rounds / 1024
      printf "owner Mac total: 79.4 MB and that is %.1f MB (under 100 MB; the sum mixes two machines)\n", 79.4 + more / rounds / 1024
      printf "CPU, every process: unset %.3f%% (range %.3f), worst %.3f%% (range %.3f)", b, spread, a, mxc["after"] - mnc["after"]
      if (state == "at rest") printf " (under 0.5%%, and at most %.3f%%)\n", b + spread
      else print " (reported, not judged: the CPU rules are for rest)"
      if (more >= 10240 * rounds) why = why ", memory"
      if (79.4 * 1024 * rounds + more >= 102400 * rounds) why = why ", over 100 MB on the owner Mac"
      if (state == "at rest" && a >= 0.5 - 1e-9) why = why ", CPU at rest not under 0.5%"
      if (state == "at rest" && a > b + spread + 1e-9) why = why ", CPU at rest over the unset side plus its spread"
      if (why) printf "verdict: FAIL (%s)\n", substr(why, 3)
      else if (grew >= 10240 * rounds) print "verdict: INCONCLUSIVE (the app\047s own process grew)"
      else print "verdict: PASS"
    }' "$1"
}

# One round of BUNDLE: prints "cpu_seconds footprint_start_kib footprint_end_kib wakeups", then,
# with --home, the line of home_once and, with --whole, the line of whole_reading; with --after-env,
# "cpu SECONDS" of every process and stage_reading at both ends of the window.
# HM_IDLE_SAMPLER replaces it in scripts/test-idle-compare.sh with stand-in samples.
real_round() {
  exe="$1/Contents/MacOS/hyperme"
  if [ "$stage" = 1 ]; then
    stage_launch "$2" "$3" "$exe"
  else
    if [ "$home" = 1 ]; then
      HYPERME_OPEN_HOME=home HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
    else
      HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
    fi
    pid=$!
  fi
  home_line=""
  [ "$home" = 0 ] || home_line=$(home_once "$pid")
  sleep "$settle"
  kill -0 "$pid" 2>/dev/null || { echo "exited"; return 0; }
  if [ "$stage" = 1 ]; then stage_start=$(stage_reading "$rig_dir"); app_start=$(app_cpu "$pid"); fi
  c0=$(hm_cpu_seconds "$pid"); f0=$(hm_footprint_kib "$pid"); w0=$(hm_idle_wakeups "$pid")
  sleep "$seconds"
  if ! kill -0 "$pid" 2>/dev/null; then echo "exited"; return 0; fi
  c1=$(hm_cpu_seconds "$pid"); f1=$(hm_footprint_kib "$pid"); w1=$(hm_idle_wakeups "$pid")
  [ "$stage" = 0 ] || app_end=$(app_cpu "$pid")
  whole_line=""
  [ "$whole" = 0 ] || whole_line=$(whole_reading "$pid")
  [ "$stage" = 0 ] || stage_end=$(stage_reading "$rig_dir")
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
  if [ "$stage" = 1 ]; then
    echo "cpu $(cpu_between "$app_start" "$app_end")"
    echo "stage start $stage_start"
    echo "stage end $stage_end"
  fi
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

# Ends the run at a round that measured nothing. With --after-env the rounds before it are still
# reported, not judged.
unmeasured() { # ": why"
  echo "NOT MEASURED: round $i of $side$1" >&2
  [ "$stage" = 0 ] || stage_report "Not judged: the run stopped at round $i of $side$1. The rounds above were measured before it."
  exit 2
}

# Checks the stage round in $out_lines and sets found, total_kib, main_kib, cpu and panel; ends the
# run when it is not a measured round of SIDE.
stage_check() { # SIDE
  wl=$(echo "$out_lines" | sed -n 's/^whole //p')
  case "$wl" in [0-9]*) ;; *) unmeasured ": the whole app was not read (${wl:-no reading})" ;; esac
  missed=$(helpers_wrong "$wl"); [ -z "$missed" ] || unmeasured ": $missed"
  first=$(awk 'NR == 1 { print $3 }' "$stages")
  # shellcheck disable=SC2086 # the total, the main process, then one word per helper
  set -- "$1" $wl
  total_kib=$2; main_kib=${3##*:}; found=$(($# - 3))
  [ "$found" = "${first:-$found}" ] || unmeasured ": $found helpers, $first in the first round"
  cpu=$(echo "$out_lines" | sed -n 's/^cpu //p')
  echo "$cpu" | grep -qxE '[0-9]+(\.[0-9]+)?' || unmeasured ": the CPU of every process was not read (${cpu:-no reading})"
  # Every process of a running app idle for the whole window to 0.01 s is a reading that failed.
  echo "$cpu" | grep -q '[1-9]' || unmeasured ": the CPU of every process reads 0"
  for at in start end; do
    panel=$(echo "$out_lines" | sed -n "s/^stage $at //p")
    why=$(stage_wrong "$1" "$panel"); [ -z "$why" ] || unmeasured ": $why, at the $at"
  done
}

# Prints the report of the rounds in $stages, then TEXT (the verdict, or why there is none), and
# writes it to --out.
stage_report() { # TEXT
  rows=$(awk -v secs="$seconds" -v state="$stage_state" '{ printf "| %s | %s | %d | %d | %.1f | %.1f | %.3f | %s | %s | %s |\n",
    state, ($1 == "after" ? "worst" : "unset"), $2, $3, $4 / 1024, $5 / 1024, $6 / secs * 100, $7, $8, $9 }' "$stages")
  full="# Worst-case stage (spec 1192, slice 0b (a)), $stage_state, $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model 2>/dev/null || uname -m), macOS $(sw_vers -productVersion 2>/dev/null || uname -r)
- Build, both sides: $(plist_value "$after/Contents/Info.plist" HyperMeGitCommit) ($after); worst: with $after_env${shared_env:+; both: with $shared_env}
- Rounds: $rounds a side, $seconds s each after $settle s to settle, one unmeasured round first
- Web view, window and scale: the copy's own answer at both ends of every round (GET /rig/stage)

| State | Side | Round | Helpers found | Helpers' footprint (MB) | App footprint (MB) | CPU, every process (%) | Web view (pt) | Window (pt) | Scale |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
$rows

$1
"
  printf '%s' "$full"
  if [ -n "$out" ]; then mkdir -p "$(dirname "$out")"; printf '%s' "$full" > "$out"; fi
}

results=$(mktemp)
wholes=$(mktemp)
stages=$(mktemp)
rigs_temp=""
trap 'rm -f "$results" "$wholes" "$stages"; [ -z "$rigs_temp" ] || rm -rf "$rigs_temp"' EXIT
if [ "$stage" = 1 ]; then
  if [ -n "$stacks" ]; then rigs="$stacks/rig"; mkdir -p "$rigs"; else rigs_temp=$(mktemp -d); rigs="$rigs_temp"; fi
  rigs=$(cd "$rigs" && pwd -P)
fi
if [ -z "${HM_IDLE_SAMPLER:-}" ]; then
  for b in "$before" "$after"; do
    echo "Warm-up start of $b, not measured…" >&2
    exe="$b/Contents/MacOS/hyperme"
    if [ "$stage" = 1 ]; then
      stage_launch before warm "$exe"
      warm=$pid
    else
      HYPERME_NO_WALKTHROUGH=1 "$exe" >/dev/null 2>&1 &
      warm=$!
    fi
    sleep "$settle"
    stop "$warm"
  done
fi
# The first round of a sitting reads apart from the rest (the runner's before round 1, in CPU
# and in wake-ups, docs/results/2026-12-11-idle-bisect-839.md), and it would always be the before
# side's: one full round of the before build is run first and thrown away.
echo "Round 0, before: idle for $seconds s, not counted…" >&2
if [ "$stage" = 1 ]; then
  # Checked as the others are, so a bad setup ends here; its numbers are kept nowhere.
  i=0; side=before
  out_lines=$(round before "$before" 0)
  stage_check before
else
  round before "$before" 0 >/dev/null
fi
i=1
while [ $i -le "$rounds" ]; do
  if [ $((i % 2)) = 1 ]; then order="before after"; else order="after before"; fi
  for side in $order; do
    if [ "$side" = before ]; then b="$before"; else b="$after"; fi
    echo "Round $i, $side: idle for $seconds s…" >&2
    out_lines=$(round "$side" "$b" "$i")
    line=$(echo "$out_lines" | sed -n 1p)
    if [ "$home" = 1 ]; then
      h=$(echo "$out_lines" | sed -n 's/^home //p')
      [ "$h" = closed ] || { echo "NOT MEASURED: round $i of $side: Home ${h:-gave no state} (--home)" >&2; exit 2; }
    fi
    if [ "$whole" = 1 ]; then
      wl=$(echo "$out_lines" | sed -n 's/^whole //p')
      case "$wl" in
        [0-9]*) echo "$side $i $wl" >> "$wholes" ;;
        *) unmeasured ": the whole app was not read (${wl:-no reading})" ;;
      esac
    fi
    if [ "$stage" = 1 ]; then
      stage_check "$side"
      echo "$side $i $found $((total_kib - main_kib)) $main_kib $cpu ${panel%% seen *}" >> "$stages"
    fi
    if ! echo "$line" | awk 'NF == 4 { for (i = 1; i <= 4; i++) if ($i !~ /^-?[0-9.]+$/) exit 1; exit 0 } { exit 1 }'; then
      unmeasured " exited or gave no reading ($line)"
    fi
    echo "$side $i $line" >> "$results"
  done
  i=$((i + 1))
done

if [ "$stage" = 1 ]; then
  report=$(stage_verdict "$stages" "$rounds" "$seconds" "$stage_state")
  stage_report "$report"
  case "$report" in
    *"verdict: PASS"*) exit 0 ;;
    *"verdict: FAIL"*) exit 1 ;;
    *) exit 2 ;;
  esac
fi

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
