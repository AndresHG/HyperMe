#!/bin/sh
# Spec 671 AC-26, a real run (slice 6): starts a rig build with a scenario on a GitHub-hosted
# macOS runner, lets its scripted key press dictate once through the loopback stand-ins, stops it
# by its pid, and checks from outside:
#   - the dictation reached History, in the scenario's data folder, with the cleaned text;
#   - the installed app's and the dev app's data and log folders are as they were before;
#   - the scenario's folders hold the config and the logs;
#   - the process called the real Keychain not once (the rig's count, read from its stand-in).
# Prints one TAP line per check (`ok` or `not ok`) and exits non-zero when any is not ok.
#
#   sh scripts/rig-sealed.sh <rig build> <work folder>
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (AC-27, rig/probe/guard.sh), and the
# rig build itself refuses too.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-sealed.sh

if [ $# -ne 2 ]; then
  echo "usage: sh scripts/rig-sealed.sh <rig build> <work folder>" >&2
  exit 2
fi
binary=$1
work=$2
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

cleaned="Add a task to call the bank."
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# Every file under the real folders, with its size and time; an absent one says so. Besides the
# installed and dev apps' data and log folders, what macOS and WebKit keep per app, under each
# app's bundle identifier: the page's storage (WebKit), caches, HTTP storage and preferences
# (verifier of PR 932).
snapshot() {
  for folder in "$HOME/Library/Application Support/HyperMe" "$HOME/Library/Application Support/HyperMe Dev" \
    "$HOME/Library/Logs/HyperMe" "$HOME/Library/Logs/HyperMe Dev" \
    "$HOME/Library/WebKit/org.hyperme.HyperMe" "$HOME/Library/WebKit/org.hyperme.HyperMe.dev" \
    "$HOME/Library/Caches/org.hyperme.HyperMe" "$HOME/Library/Caches/org.hyperme.HyperMe.dev" \
    "$HOME/Library/HTTPStorages/org.hyperme.HyperMe" "$HOME/Library/HTTPStorages/org.hyperme.HyperMe.dev" \
    "$HOME/Library/Preferences/org.hyperme.HyperMe.plist" "$HOME/Library/Preferences/org.hyperme.HyperMe.dev.plist"; do
    if [ -e "$folder" ]; then
      find "$folder" -exec stat -f '%N %z %m' {} + | sort
    else
      echo "absent $folder"
    fi
  done
}

mkdir -p "$work"
snapshot > "$work/before.txt"
cat > "$work/scenario.toml" << EOF
data_dir = "$work/data"
logs_dir = "$work/logs"
[speech]
transcript = "add a task to call the bank"
delay_ms = 120
[cleanup]
text = "$cleaned"
[[keys]]
at_ms = 8000
hold_ms = 1600
EOF

HYPERME_RIG="$work/scenario.toml" "$binary" > "$work/app.out" 2>&1 &
pid=$!

history="$work/data/history/history.sqlite3"
done_rows=0
alive=yes
waited=0
while [ "$waited" -lt 120 ]; do
  if ! kill -0 "$pid" 2> /dev/null; then
    alive=no
    break
  fi
  if [ -f "$history" ]; then
    done_rows=$(sqlite3 "file:$history?mode=ro" \
      "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'" 2> /dev/null || echo 0)
    [ "$done_rows" -ge 1 ] && break
  fi
  sleep 1
  waited=$((waited + 1))
done

port=$(sed -n 's|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' "$work/data/config.toml" 2> /dev/null || true)
calls=$(curl -s --max-time 5 "http://127.0.0.1:${port:-1}/rig/keychain-calls" || echo none)

if kill -0 "$pid" 2> /dev/null; then
  kill "$pid"
  i=0
  while kill -0 "$pid" 2> /dev/null && [ "$i" -lt 100 ]; do
    sleep 0.1
    i=$((i + 1))
  done
  kill -9 "$pid" 2> /dev/null || true
fi
wait "$pid" 2> /dev/null || true

if [ "$alive" = yes ]; then ok "the rig build ran until it was stopped"; else not_ok "the rig build ran until it was stopped (it exited by itself)"; fi
if [ "$done_rows" -ge 1 ]; then
  ok "the scripted dictation reached History with the cleaned text"
else
  not_ok "the scripted dictation reached History with the cleaned text (after ${waited} s)"
fi
snapshot > "$work/after.txt"
if cmp -s "$work/before.txt" "$work/after.txt"; then
  ok "the real HyperMe folders and per-app files are unchanged"
else
  not_ok "the real HyperMe folders and per-app files are unchanged: $(diff "$work/before.txt" "$work/after.txt" | head -5 | tr '\n' ' ')"
fi
if [ -f "$work/data/config.toml" ] && [ -d "$work/logs" ]; then
  ok "the config and the logs are in the scenario's folders"
else
  not_ok "the config and the logs are in the scenario's folders"
fi
if [ "$calls" = 0 ]; then
  ok "the real Keychain was called not once"
else
  not_ok "the real Keychain was called not once (the rig counted: $calls)"
fi

if [ "$failures" -ne 0 ]; then
  echo "--- the app's output (last 40 lines) ---" >&2
  tail -40 "$work/app.out" >&2
fi
[ "$failures" -eq 0 ]
