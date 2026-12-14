#!/bin/bash
# Spec 671 AC-28 (slice 7): drives a rig build end to end on a GitHub-hosted macOS runner, through
# the embedded WebDriver server of its two driver plugins (tauri-plugin-wdio-webdriver), with curl
# over the W3C endpoints as the probe did (rig/probe/run-driver.sh); no Node.
#
#   bash scripts/rig-e2e.sh <rig build with the driver> <work folder>
#
# The build is `cargo build -p hyperme-app --features rig,custom-protocol` with
# TAURI_CONFIG="$(cat app/src-tauri/rig/tauri.rig.json)". It starts with a scenario (rig.rs): its
# own folders, speech and cleanup on loopback stand-ins, the Keychain in memory, one scripted key
# press, and the stand-in Google connector with one account signed in (spec 975); the driver is
# registered only under that scenario. A packet capture runs for the whole run (AC-32). Writes <work folder>/e2e.tap for
# scripts/rig-ledger.sh (`# e2e`, one line per test, `# exit N` last), so its tests are named
# `e2e::<test>`, and prints the same lines. Exits non-zero when any test is not ok, or when a test
# listed in scripts/rig-e2e-lib.sh did not report exactly once. The tests themselves are in that
# file, which scripts/test-rig-e2e.sh checks offline.
#
# What it drives: the pages, as the app's own code does (Tauri commands invoked from the pill's
# page, `window.openSettings`, a `change` event on a select, a button's `click()`). That click is
# one synthetic event: no pointer, no native menu, no key the app sees from the system; those are
# layer 6's (slice 8).
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (AC-27, rig/probe/guard.sh), and the
# rig build itself refuses too.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-e2e.sh

if [ $# -ne 2 ]; then
  echo "usage: bash scripts/rig-e2e.sh <rig build with the driver> <work folder>" >&2
  exit 2
fi
# Absolute, as a restart would start it (current_exe), so the Restart test can look for it.
binary="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
mkdir -p "$2"
work=$(cd "$2" && pwd -P)
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

# A port of this run's own, so another server on a fixed port cannot answer for the driver.
port=$((20000 + RANDOM % 20000))
base="http://127.0.0.1:$port"
cleaned="Remind me to water the plants on Friday."
question="Hyper, what is a leap year?"
tap="$work/e2e.tap"
pid=""
session=""
baseline=0
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
echo "# e2e" > "$tap"

trap 'stop; capture_stop' EXIT
finish() {
  stop
  capture_stop
  tally
  say "# exit $failures"
  if [ "$failures" -ne 0 ]; then
    echo "--- the app's output (last 40 lines) ---" >&2
    tail -40 "$work/app.out" >&2
    exit 1
  fi
  exit 0
}

# The press comes 20 s after the start, before any window is opened, so nothing of the app's own
# is in front when its words are pasted.
cat > "$work/scenario.toml" << SCENARIO
data_dir = "$work/data"
logs_dir = "$work/logs"
[speech]
transcript = "remind me to water the plants on friday"
delay_ms = 120
[cleanup]
text = "$cleaned"
[[keys]]
at_ms = 20000
hold_ms = 1600
[google]
seed = "$root/rig/google/two-threads.toml"
[[google.accounts]]
label = "rig"
features = ["gmail", "gmail.drafts", "calendar"]
SCENARIO

# AC-32 (spec 975): every packet of the run, from before the app starts.
capture_start

HYPERME_RIG="$work/scenario.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app.out" 2>&1 &
pid=$!
# shellcheck disable=SC2329 # called through until_n
ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
if ! until_n 60 ready; then
  for t in $tests; do not_ok "$t" "not run: the driver's server did not answer in 60 s"; done
  finish
fi
session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
# shellcheck disable=SC2329 # called through until_n
pill_up() { [ "$(js pill "return document.readyState")" = '"complete"' ]; }
until_n 30 pill_up || say "#   the pill's page did not say complete in 30 s"
baseline=$(windows)
say "#   windows before Home: $baseline"

for t in $tests; do "$t"; done

finish
