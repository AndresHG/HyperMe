#!/bin/sh
# Sampling of HyperMe's processes, shared by scripts/measure-idle.sh, scripts/budget-nightly.sh
# (spec 671, design 4.5) and scripts/idle-compare.sh (T-9), and the finding of the report tool for scripts/measure-commands.sh and
# scripts/measure-questions.sh. Source it; it defines functions only and runs nothing. Each
# function reads process information and sends the processes nothing. macOS only.
#
#   hm_quality_tool             the path of hyperme-quality: $HYPERME_QUALITY, else the nightly's
#                               copy, else a build in this checkout; fails if there is none
#   hm_webkit_pids              every WebKit process now, one pid per line, sorted
#   hm_footprint_kib PID        the physical footprint of one process in KiB (what Activity
#                               Monitor shows as Memory); empty if it cannot be read. footprint
#                               rounds to the MB above about 10 MB
#   hm_footprint_exact_kib PID  the same, from footprint's bytes (scripts/rig-live.sh's soak, whose
#                               limit is 5 MB)
#   hm_footprint_parse          reads footprint's output on stdin, prints KiB
#   hm_cpu_seconds PID...       the processor time the processes have used so far, in seconds;
#                               nothing when ps read none of them (a failed reading is never 0)
#   hm_idle_wakeups PID         the idle wake-ups of one process since it started
#   hm_responsible_pids PID     the WebKit helpers macOS holds responsible with PID, one per line
#                               (an app's web view runs in XPC helpers launchd starts, so they are
#                               not its children; scripts/responsible-pid.swift asks macOS, or the
#                               compiled copy $HM_RESPONSIBLE_PID names)
#   hm_helpers_of PID           reads "pid responsible-pid" lines on stdin and prints the helpers
#                               of PID: held against PID itself (an app opened from the Finder) or
#                               against the same process as PID (one started from a shell, which
#                               macOS holds against the shell's app: the live job's runner)

hm_webkit_pids() { pgrep -f 'com.apple.WebKit' | sort; }

hm_footprint_parse() {
  awk '/Footprint:/ {
    v=$0; sub(/.*Footprint: /, "", v); split(v, a, " ");
    n=a[1]; u=a[2]; if (u=="MB") n*=1024; else if (u=="GB") n*=1048576; else if (u=="B") n/=1024;
    printf "%d", n; exit }'
}

hm_footprint_kib() { footprint -p "$1" 2>/dev/null | hm_footprint_parse; }

hm_footprint_exact_kib() { footprint -f bytes -p "$1" 2>/dev/null | hm_footprint_parse; }

# ps prints cumulative time as [[dd-]hh:]mm:ss.ss.
hm_cpu_seconds() {
  [ $# -gt 0 ] || { echo 0; return; }
  ps -o time= -p "$(echo "$@" | tr ' ' ',')" 2>/dev/null | awk '
    { t = $1; d = 0
      if (index(t, "-")) { split(t, p, "-"); d = p[1]; t = p[2] }
      n = split(t, f, ":"); s = 0
      for (i = 1; i <= n; i++) s = s * 60 + f[i]
      total += s + d * 86400 }
    END { if (NR) printf "%.2f", total + 0 }'
}

hm_helpers_of() {
  awk -v app="$1" '
    { r[$1] = $2; order[++n] = $1 }
    END {
      own = (app in r) ? r[app] : app
      for (i = 1; i <= n; i++) { p = order[i]; if (p != app && (r[p] == app || r[p] == own)) print p }
    }'
}

hm_responsible_pids() {
  helpers=$(hm_webkit_pids | tr '\n' ' ')
  [ -n "$helpers" ] || return 0
  # The app's own line too: the helpers held against the same process as the app are its own.
  if [ -n "${HM_RESPONSIBLE_PID:-}" ]; then
    # shellcheck disable=SC2086 # one argument per pid
    "$HM_RESPONSIBLE_PID" "$1" $helpers 2>/dev/null | hm_helpers_of "$1"
  else
    # shellcheck disable=SC2086 # one argument per pid
    swift "$(dirname "$0")/responsible-pid.swift" "$1" $helpers 2>/dev/null | hm_helpers_of "$1"
  fi
}

hm_quality_tool() {
  if [ -n "${HYPERME_QUALITY:-}" ]; then
    [ -x "$HYPERME_QUALITY" ] && { echo "$HYPERME_QUALITY"; return 0; }
    return 1
  fi
  for t in "$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality" \
           target/release/hyperme-quality target/debug/hyperme-quality; do
    [ -x "$t" ] && { echo "$t"; return 0; }
  done
  return 1
}

# hm_idle_wakeups PID: the idle wake-ups of one process since it started (top's IDLEW column, a
# running count); empty if it cannot be read. Two reads give the wake-ups of a window: a timer
# that wakes an idle app shows here before it shows as CPU.
hm_idle_wakeups() {
  top -l 1 -pid "$1" -stats pid,idlew 2>/dev/null | awk -v p="$1" '$1 == p { print $2; exit }'
}
