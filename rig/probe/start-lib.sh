# shellcheck shell=bash
# shellcheck disable=SC2154 # root, ev, app_pid and the waits are the includer's (below)
# The checks of a started app that two scripts share: scripts/rig-app-start.sh (issue 848, the dev
# app) and scripts/release-rehearsal.sh (T-10, the release as installed). Moved here from
# rig-app-start.sh unchanged, so the release is held to the same alive, quit, helpers and crash
# rules as the dev app. Each script starts the app itself: what is started, and with what, stays
# in the script (app/src-tauri/src/launch_scripts_tests.rs reads the scripts' launch lines).
#
# Needs, set by the includer: `root`, `ev` (the evidence folder), `app_pid` once started,
# `pass <check> <words>` and `fail <check> <words>`, and the waits ALIVE_SECONDS, QUIT_SECONDS,
# HELPERS_SECONDS and REPORT_SECONDS. Sets `helpers_file`, `quit_asked` and `gone`.

reports="$HOME/Library/Logs/DiagnosticReports"
list_reports() { [ -d "$reports" ] && (cd "$reports" && find . -maxdepth 1 -type f | sed 's|^\./||' | sort) || true; }

# Before the start: the crash reports already there, and a control for no-crash, as capture-works
# is for no-packets: a tiny program that crashes. Its report must appear by the end, or this
# runner writes none and no-crash cannot vouch. Returns 1 when the control did not crash.
start_crash_control() {
  list_reports > "$ev/reports-before.txt"
  printf 'int main(void) { __builtin_trap(); }\n' > "$ev/rigcrashcontrol.c"
  # Called as `start_crash_control || exit 1`, where `set -e` does not reach inside: each step
  # that can fail returns on its own.
  cc -o "$ev/rigcrashcontrol" "$ev/rigcrashcontrol.c" || return 1
  if "$ev/rigcrashcontrol" 2> /dev/null; then
    echo "the crash control did not crash" >&2
    return 1
  fi
}

# The pid of the process running executable $1, waited for up to 20 s; nothing when none.
start_find_pid() {
  _pid=""
  for _ in $(seq 1 40); do
    _pid=$(ps -axo pid=,comm= | awk -v exe="$1" '{ pid = $1; $1 = ""; sub(/^ /, ""); if ($0 == exe) print pid }' | head -1)
    [ -n "$_pid" ] && break
    sleep 0.5
  done
  echo "$_pid"
}

# The pids the app is responsible for (its WebKit helpers), sampled while it runs.
helpers_file=""
sample_helpers() {
  helpers_file="$ev/helpers.txt"
  # shellcheck disable=SC2046 # one argument per pid
  if ! swift "$root/scripts/responsible-pid.swift" $(ps -axo pid=) > "$ev/responsible.txt" 2>> "$ev/responsible.err"; then
    echo "responsible-pid.swift failed; helpers-gone will be red if no helper is ever seen" >&2
  fi
  awk -v app="$app_pid" '$2 == app && $1 != app { print $1 }' "$ev/responsible.txt" >> "$helpers_file" || true
  sort -un "$helpers_file" -o "$helpers_file"
}

# alive: the app stays up ALIVE_SECONDS after $1, its start time, its helpers sampled meanwhile.
# Returns 1 when it died.
start_alive() {
  helpers_file="$ev/helpers.txt"
  : > "$helpers_file"
  _died=""
  while [ $(($(date +%s) - $1)) -lt "$ALIVE_SECONDS" ]; do
    if ! kill -0 "$app_pid" 2>/dev/null; then
      _died=$(($(date +%s) - $1))
      break
    fi
    sample_helpers
    sleep 1
  done
  # Once more after the loop: the app may have died during the last helper sample.
  if [ -z "$_died" ] && ! kill -0 "$app_pid" 2>/dev/null; then
    _died=$(($(date +%s) - $1))
  fi
  if [ -n "$_died" ]; then
    fail alive "the app exited or crashed ${_died} s after its start"
    return 1
  fi
  pass alive "alive ${ALIVE_SECONDS} s after its start"
}

# quit: a quit request to bundle identifier $1, as the menu's Quit or a logout sends it; the app
# must exit within QUIT_SECONDS, with no panic in its output ($ev/app-stdout.txt, app-stderr.txt).
start_quit() {
  sample_helpers
  cp "$helpers_file" "$ev/helpers-at-quit.txt"
  osascript -e "tell application id \"$1\" to quit" > "$ev/quit.txt" 2>&1 &
  _osa=$!
  ( sleep 20; kill "$_osa" 2>/dev/null ) 2>/dev/null &
  _watchdog=$!
  quit_asked=$(date +%s)
  gone=""
  while [ $(($(date +%s) - quit_asked)) -le "$QUIT_SECONDS" ]; do
    if ! kill -0 "$app_pid" 2>/dev/null; then
      gone=$(($(date +%s) - quit_asked))
      break
    fi
    sleep 0.5
  done
  wait "$_osa" 2>/dev/null || true
  # Its sleep first: a sleep left behind would hold the step's pipe open for up to 20 s.
  { pkill -P "$_watchdog"; kill "$_watchdog"; wait "$_watchdog"; } 2>/dev/null || true
  # A Rust panic exits without a crash report, and launchd, not this script, gets the exit status.
  _panics=$(cat "$ev/app-stderr.txt" "$ev/app-stdout.txt" 2>/dev/null | grep -c 'panicked at' || true)
  if [ -n "$gone" ] && [ "$_panics" != 0 ]; then
    fail quit "exited ${gone} s after the quit request, but the app panicked: $(grep -h -m1 'panicked at' "$ev/app-stderr.txt" "$ev/app-stdout.txt" 2>/dev/null)"
  elif [ -n "$gone" ]; then
    pass quit "exited ${gone} s after the quit request, no panic in its output"
  else
    fail quit "still running ${QUIT_SECONDS} s after the quit request: $(tr '\n' ' ' < "$ev/quit.txt")"
    kill -KILL "$app_pid" 2>/dev/null || true
  fi
}

# helpers-gone: no helper seen at the quit is left HELPERS_SECONDS after it.
start_helpers_gone() {
  _left=""
  for _ in $(seq 1 "$HELPERS_SECONDS"); do
    _left=""
    while read -r _hpid; do
      [ -n "$_hpid" ] && kill -0 "$_hpid" 2>/dev/null && _left="$_left $_hpid"
    done < "$ev/helpers-at-quit.txt"
    [ -z "$_left" ] && break
    sleep 1
  done
  # A drawn web page always has WebKit helpers: none seen means the sampling saw nothing, and then
  # neither this check nor the packet count of the helpers can vouch for anything.
  _seen=$(grep -c . "$ev/helpers-at-quit.txt" || true)
  if [ "$_seen" = 0 ]; then
    fail helpers-gone "no helper process of the app was ever seen: the sampling did not work"
  elif [ -z "$_left" ]; then
    pass helpers-gone "$(grep -c . "$ev/helpers-at-quit.txt" || true) helper processes, none left"
  else
    fail helpers-gone "still running ${HELPERS_SECONDS} s after the app:$_left ($(ps -o comm= -p "${_left# }" 2>/dev/null || true))"
  fi
}

# reports-work and no-crash: the control's report was written during this run, and none for the
# app. ReportCrash writes the app's report about 30 s after a crash, so it is waited for until
# REPORT_SECONDS after the quit.
start_crash_verdict() {
  while :; do
    list_reports > "$ev/reports-after.txt"
    comm -13 "$ev/reports-before.txt" "$ev/reports-after.txt" | grep -i '^hyperme' > "$ev/reports-new.txt" || true
    [ -s "$ev/reports-new.txt" ] && break
    [ $(($(date +%s) - quit_asked)) -ge "$REPORT_SECONDS" ] && break
    sleep 2
  done
  # Only a report written during this run counts: one left by an earlier run proves nothing (#867).
  comm -13 "$ev/reports-before.txt" "$ev/reports-after.txt" > "$ev/reports-written.txt" || true
  if grep -q '^rigcrashcontrol' "$ev/reports-written.txt"; then
    pass reports-work "the crash control's report was written: this runner writes crash reports"
  else
    fail reports-work "no report for the crash control: no-crash cannot vouch for the app"
  fi
  if [ -s "$ev/reports-new.txt" ]; then
    while read -r _report; do cp "$reports/$_report" "$ev/" || true; done < "$ev/reports-new.txt"
    fail no-crash "crash reports: $(tr '\n' ' ' < "$ev/reports-new.txt")"
  else
    pass no-crash "no crash report for the app"
  fi
}
