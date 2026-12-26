#!/bin/bash
# Issue 848 (spec 671, layer 2, first piece): starts the built dev app on a hosted macOS runner
# that has never seen HyperMe, and checks it from outside. Run by .github/workflows/app-start.yml.
#
#   bash scripts/rig-app-start.sh "<folder>/HyperMe Dev.app" <evidence folder>
#
# The app is started with `open`, so launchd is its parent and it is responsible for itself: it
# inherits none of the shell's permission grants (docs/results/2026-12-09-rig-probe.md, "Bundle").
# HYPERME_WALKTHROUGH=1 makes this test copy open the walkthrough, as a new user's first start
# does on its own. Every check below writes one line to checks.tsv; the run is green only when
# each check of CHECKS wrote exactly one "pass" line. A check that did not run is red.
#
# It starts an app, sends it a quit request, reads the window server and runs tcpdump with sudo,
# so it refuses to run anywhere but a GitHub-hosted macOS runner (rig/probe/guard.sh).
set -euo pipefail
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"
rig_hosted_guard scripts/rig-app-start.sh
# The checks shared with the release rehearsal (alive, quit, helpers-gone, reports-work, no-crash).
# shellcheck source=rig/probe/start-lib.sh
. "$root/rig/probe/start-lib.sh"

app=${1:?the app bundle}
ev=${2:?the evidence folder}
# How long the app must stay alive after its start (AC-1), and the waits of AC-6.
ALIVE_SECONDS=${RIG_ALIVE_SECONDS:-30}
QUIT_SECONDS=15
HELPERS_SECONDS=15
# ReportCrash symbolicates before it writes: about 30 s for the app on a runner (#848).
REPORT_SECONDS=60
# The walkthrough's page below its title bar: 867 colours drawn, 25 blank (runs in the pull
# request for #848).
PAGE_COLOURS=200

CHECKS="first-start alive walkthrough-window bubble-window page-drawn no-prompt quit helpers-gone reports-work no-crash own-folder meetings-idle installed-names capture-works no-packets"

mkdir -p "$ev"
results="$ev/checks.tsv"
: > "$results"
exe="$app/Contents/MacOS/hyperme"
identifier=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
support="$HOME/Library/Application Support"
windows() { swift "$root/scripts/rig-windows.swift" list; }

pass() { printf 'pass\t%s\t%s\n' "$1" "$2" >> "$results"; echo "PASS $1: $2"; }
fail() { printf 'fail\t%s\t%s\n' "$1" "$2" >> "$results"; echo "FAIL $1: $2" >&2; }

tcpdump_pid=""
capture_job=""
app_pid=""
# Stops the capture and waits at most 10 s for it to end.
stop_capture() {
  [ -n "$tcpdump_pid" ] || return 0
  sudo kill -INT "$tcpdump_pid" 2>/dev/null || true
  for _ in $(seq 1 20); do
    kill -0 "$capture_job" 2>/dev/null || break
    sleep 0.5
  done
  if kill -0 "$capture_job" 2>/dev/null; then
    sudo kill -KILL "$tcpdump_pid" 2>/dev/null || true
    echo "tcpdump did not stop on SIGINT; killed" >&2
  fi
  tcpdump_pid=""
}
# The verdict, whatever stopped the script: each check of CHECKS passed exactly once
# (rig/probe/verdict.sh, tested by rig/probe/test-verdict.sh). RIG_APP_START_TAP, when set, is
# where the verdict's report for the test rig's ledger goes (issue 764).
finish() {
  status=$?
  stop_capture
  if [ -n "$app_pid" ] && kill -0 "$app_pid" 2>/dev/null; then
    kill -KILL "$app_pid" 2>/dev/null || true
  fi
  # The dev app's own log folder (#843); the installed app's is never read.
  cp -R "$HOME/Library/Logs/HyperMe Dev" "$ev/logs" 2>/dev/null || true
  if rig_verdict "$CHECKS" "$results" "$status" "${RIG_APP_START_TAP:-}"; then
    exit 0
  fi
  exit 1
}
trap finish EXIT

# --- Before the start -------------------------------------------------------------------------

[ -x "$exe" ] || { echo "no app at $exe" >&2; exit 1; }
codesign -dv "$app" 2>&1 | grep -E '^(Identifier|Signature|TeamIdentifier)=' | tee "$ev/signature.txt"

# AC-2: a first start, on a Mac with no HyperMe data at all.
if [ -e "$support/HyperMe Dev" ] || [ -e "$support/HyperMe" ]; then
  fail first-start "a HyperMe data folder exists before the start: not a clean Mac"
  exit 1
fi
pass first-start "no HyperMe or HyperMe Dev data folder before the start"

start_crash_control || exit 1
windows > "$ev/windows-before.tsv"

# AC-5: every packet on every interface, with the process that sent or received it.
# The capture's text is the job user's file; only tcpdump needs root. tcpdump writes its own pid
# first: sudo does not pass on a signal sent from the script's own process group, so it is
# stopped by that pid, never through sudo's.
# shellcheck disable=SC2024,SC2016
sudo sh -c 'echo $$ > "$1"; exec tcpdump -i pktap,all -k -n -l -U' capture "$ev/tcpdump.pid" \
  > "$ev/packets.txt" 2> "$ev/tcpdump.err" &
capture_job=$!
sleep 3
tcpdump_pid=$(cat "$ev/tcpdump.pid" 2>/dev/null || true)
if [ -z "$tcpdump_pid" ] || ! kill -0 "$capture_job" 2>/dev/null; then
  echo "tcpdump did not start" >&2
  cat "$ev/tcpdump.err" >&2
  exit 1
fi

# --- The start --------------------------------------------------------------------------------

started=$(date +%s)
open -n --env HYPERME_WALKTHROUGH=1 --env HYPERME_REQUIRE_TEST_COPY=1 --stdout "$ev/app-stdout.txt" --stderr "$ev/app-stderr.txt" "$app"
app_pid=$(start_find_pid "$exe")
if [ -z "$app_pid" ]; then
  fail alive "the app's process never appeared in 20 s"
  exit 1
fi
echo "app pid $app_pid"

# AC-1: alive for ALIVE_SECONDS, its WebKit helpers sampled meanwhile.
start_alive "$started" || exit 1

# --- Windows (AC-3, AC-4) ---------------------------------------------------------------------

windows > "$ev/windows.tsv"
awk -F'\t' -v pid="$app_pid" '$2 == pid' "$ev/windows.tsv" > "$ev/windows-app.tsv"
echo "The app's windows (number, pid, owner, layer, on screen, x, y, width, height, name):"
cat "$ev/windows-app.tsv"
screencapture -x "$ev/screen.png" || true

# The walkthrough: one window, on screen, 640 by 620 points, titled with the dev app's own name
# (walkthrough.rs, #849).
walks=$(awk -F'\t' '$10 == "Welcome to HyperMe Dev"' "$ev/windows-app.tsv" | grep -c . || true)
walk=$(awk -F'\t' '$5 == 1 && $10 == "Welcome to HyperMe Dev" && $8 >= 600 && $8 <= 680 && $9 >= 580 && $9 <= 680 { print $1 }' "$ev/windows-app.tsv" | head -1)
if [ -n "$walk" ] && [ "$walks" = 1 ]; then
  pass walkthrough-window "window $walk, \"Welcome to HyperMe Dev\", on screen, the only one"
else
  fail walkthrough-window "wanted one on-screen window \"Welcome to HyperMe Dev\" of about 640 by 620 points; found $walks such windows, none or more than one on screen at that size"
  walk=""
fi

# The bubble: the native panel, on screen, square (96 points on the runner), above normal windows.
bubble=$(awk -F'\t' '$5 == 1 && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { print $1 }' "$ev/windows-app.tsv" | head -1)
if [ -n "$bubble" ]; then
  pass bubble-window "window $bubble, on screen above normal windows"
else
  fail bubble-window "no small on-screen window above normal windows (the bubble)"
fi

if [ -n "$walk" ] && screencapture -x -o -l "$walk" "$ev/walkthrough.png"; then
  # Below the title bar only: the traffic lights are drawn over the page and have colours of
  # their own (382 in the top 80 points).
  colours=$(swift "$root/scripts/rig-windows.swift" colours "$ev/walkthrough.png" 80) || colours=0
  if [ "$colours" -ge "$PAGE_COLOURS" ]; then
    pass page-drawn "the walkthrough's page, below its title bar, has $colours colours (at least $PAGE_COLOURS)"
  else
    fail page-drawn "the walkthrough's page, below its title bar, has $colours colours (under $PAGE_COLOURS): it did not draw"
  fi
else
  fail page-drawn "no walkthrough window to capture"
fi

# No window of another process appeared during the start (a system permission prompt above all).
sample_helpers
cut -f1 "$ev/windows-before.tsv" | sort > "$ev/before-numbers.txt"
{ echo "$app_pid"; cat "$helpers_file"; } > "$ev/own-pids.txt"
awk -F'\t' 'FILENAME == ARGV[1] { own[$1] = 1; next } FILENAME == ARGV[2] { seen[$1] = 1; next }
  !($1 in seen) && !($2 in own) && $5 == 1 && $8 > 1 && $9 > 1' \
  "$ev/own-pids.txt" "$ev/before-numbers.txt" "$ev/windows.tsv" > "$ev/windows-foreign.tsv"
# On macOS 26 Control Center draws every menu-bar icon, the app's own included ("Item-0").
awk -F'\t' '!($3 == "Control Center" && $10 ~ /^Item-[0-9]+$/)' "$ev/windows-foreign.tsv" > "$ev/windows-new.tsv"
# Known faults, each pinned to its issue: owner and window name, then the issue. A pinned window
# is reported, not failed; any other window of another process is red.
printf '%s\t%s\t%s\n' \
  universalAccessAuthWarn "Accessibility Access (Events)" "#855" \
  universalAccessAuthWarn "Keystroke Receiving" "#855" > "$ev/known-windows.tsv"
unknown=$(awk -F'\t' 'FILENAME == ARGV[1] { pin[$1 "\t" $2] = $3; next }
  { key = $3 "\t" $10; if (key in pin) print "known " pin[key] ": " $3 ", \"" $10 "\"" > "/dev/stderr"; else print $3 ": " $10 }' \
  "$ev/known-windows.tsv" "$ev/windows-new.tsv")
if [ -n "$unknown" ]; then
  fail no-prompt "windows of other processes appeared: $(echo "$unknown" | tr '\n' ';')"
else
  pass no-prompt "no window of another process appeared, but for known faults (above, if any)"
fi

# --- Quit (AC-4, AC-6) ------------------------------------------------------------------------

start_quit "$identifier"
start_helpers_gone

# --- After the exit ---------------------------------------------------------------------------

# AC-1, AC-6: no crash report for the app, and the control's report written.
start_crash_verdict

# AC-2: its own data folder, and nothing under the installed app's names.
if [ -d "$support/HyperMe Dev" ]; then
  pass own-folder "created $support/HyperMe Dev"
else
  fail own-folder "no $support/HyperMe Dev after the run"
fi
# Spec 1293 (R-1): Meetings is on with nothing set, so its folder is there; nobody said yes, so no
# sound is in it.
if [ ! -d "$support/HyperMe Dev/meetings" ]; then
  fail meetings-idle "no meetings folder: Meetings did not start"
elif [ -n "$(find "$support/HyperMe Dev/meetings" -type f)" ]; then
  fail meetings-idle "files with no yes: $(find "$support/HyperMe Dev/meetings" -type f | tr '\n' ' ')"
else
  pass meetings-idle "Meetings is on, and left no sound"
fi
find "$HOME/Library/Application Support" "$HOME/Library/Caches" "$HOME/Library/WebKit" \
  "$HOME/Library/HTTPStorages" "$HOME/Library/Preferences" "$HOME/Library/Saved Application State" \
  -maxdepth 1 \( -name HyperMe -o -name org.hyperme.HyperMe -o -name 'org.hyperme.HyperMe.plist' \
  -o -name 'org.hyperme.HyperMe.savedState' -o -name 'org.hyperme.HyperMe.binarycookies' \) \
  2>/dev/null > "$ev/installed-names.txt" || true
if [ -s "$ev/installed-names.txt" ]; then
  fail installed-names "the installed app's names exist: $(tr '\n' ' ' < "$ev/installed-names.txt")"
else
  pass installed-names "nothing named HyperMe or org.hyperme.HyperMe under ~/Library"
fi
find "$HOME/Library" -maxdepth 2 -iname '*hyperme*' 2>/dev/null | sort > "$ev/library-hyperme.txt" || true
echo "Everything named HyperMe under ~/Library after the run:"
cat "$ev/library-hyperme.txt"
[ -d "$HOME/Library/Logs/HyperMe" ] && echo "Fault #843 again: ~/Library/Logs/HyperMe exists; the dev app logs to ~/Library/Logs/HyperMe Dev."

# AC-5: stop the capture, prove it saw traffic, then count the app's packets.
curl -s -o /dev/null --max-time 10 https://github.com || true
sleep 2
stop_capture
echo "tcpdump: $(tail -3 "$ev/tcpdump.err" | tr '\n' ' ')"
if grep -q 'proc curl:' "$ev/packets.txt"; then
  pass capture-works "the capture saw this script's own request, by process ($(grep -c . "$ev/packets.txt") packets in all)"
else
  fail capture-works "the capture did not see this script's own request: it cannot vouch for the app's"
fi
{
  echo "$app_pid"
  cat "$helpers_file"
} | sort -un > "$ev/app-pids.txt"
# A packet line names its process, and the process it acts for: "(en0, proc mDNSResponder:179,
# eproc curl:15922, ...)". Any line where the app or one of its helpers is either is counted: a
# DNS lookup made for the app included. The app by name as well, for a helper that started and
# ended between two samples (WebKit's sockets act for the app). WebKit by name alone is not
# counted: another app's WebKit (Safari runs on the image) is not ours.
pattern="proc [^,:]*:($(paste -sd'|' "$ev/app-pids.txt"))[,:)]"
grep -E "$pattern" "$ev/packets.txt" > "$ev/packets-app.txt" || true
grep -E 'proc hyperme:' "$ev/packets.txt" >> "$ev/packets-app.txt" || true
sort -u "$ev/packets-app.txt" -o "$ev/packets-app.txt"
if [ -s "$ev/packets-app.txt" ]; then
  fail no-packets "$(grep -c . "$ev/packets-app.txt") packets of the app or its helpers, first: $(head -1 "$ev/packets-app.txt")"
else
  pass no-packets "no packet of the app or its helpers on any interface"
fi
