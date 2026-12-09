#!/bin/bash
# Spec 671, slice 5: the driver and footprint questions of the probe (design.md section 8), run
# by .github/workflows/rig-probe.yml on a GitHub-hosted Mac runner against a test build of the
# app with the end-to-end driver's two plugins (the unmerged branch rig/756-wdio-plugins).
# Stops unless GITHUB_ACTIONS=true and RUNNER_ENVIRONMENT=github-hosted: it starts the app and
# opens its windows.
#
#   rig/probe/run-driver.sh APP_BINARY OUT
#
# Talks to the embedded WebDriver server (tauri-plugin-wdio-webdriver) with curl, as any W3C
# client would; no Node. Then starts the same binary twice, idle, and reads `footprint` after
# 60 s each time.
set -uo pipefail

if [ "${GITHUB_ACTIONS:-}" != "true" ] || [ "${RUNNER_ENVIRONMENT:-}" != "github-hosted" ]; then
  echo "run-driver.sh runs only on a GitHub-hosted runner" >&2
  exit 2
fi

app="${1:?usage: run-driver.sh APP_BINARY OUT}"
out="${2:?usage: run-driver.sh APP_BINARY OUT}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
summary="$out/summary.md"
port=4445
base="http://127.0.0.1:$port"
pid=""

answer() { printf '| %s | %s | %s |\n' "$1" "$2" "$3" >> "$summary"; }
wd() { # method path [json]
  curl -s --max-time 30 -X "$1" -H 'Content-Type: application/json' ${3:+-d "$3"} "$base$2"
}
stop() { [ -n "$pid" ] && kill "$pid" 2> /dev/null; sleep 2; pid=""; }
trap stop EXIT

if [ ! -x "$app" ]; then
  echo "no app binary at $app" >&2
  exit 1
fi

{
  echo "# Rig probe, driver and footprint"
  echo
  echo "| Question | Answer | Evidence |"
  echo "| --- | --- | --- |"
} > "$summary"

echo "== start the app with the driver's port, Home open"
HYPERME_OPEN_HOME=home TAURI_WEBDRIVER_PORT=$port "$app" > "$out/app-driver.log" 2>&1 &
pid=$!
up=no
for _ in $(seq 1 120); do
  if wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; then up=yes; break; fi
  sleep 0.5
done
wd GET /status > "$out/status.json"
answer "The embedded WebDriver server answers" "$up" "\`$(jq -c . "$out/status.json" 2> /dev/null)\`"

session="$(wd POST /session '{"capabilities":{}}' | tee "$out/session.json" | jq -r '.value.sessionId // empty')"
# Windows open as the page loads; give Home a moment.
sleep 5
wd GET "/session/$session/window/handles" > "$out/handles.json"
handles="$(jq -r '.value[]?' "$out/handles.json" | tr '\n' ' ')"
echo "handles: $handles"

page() { # label -> title, href, readyState of that window's page
  wd POST "/session/$session/window" "{\"handle\":\"$1\"}" > /dev/null
  wd POST "/session/$session/execute/sync" \
    '{"script":"return {title: document.title, href: location.href, ready: document.readyState}","args":[]}' \
    | jq -c '.value'
}

for label in $handles; do page "$label" > "$out/page-$label.json"; done

if [ -s "$out/page-home.json" ] && jq -e '.ready == "complete"' "$out/page-home.json" > /dev/null; then a=yes; else a=no; fi
answer "The driver reaches Home (window \`home\`)" "$a" "handles \`$handles\`; home \`$(cat "$out/page-home.json" 2> /dev/null)\`"

# Settings is a sheet inside Home: open it as the app does (settings::open), then find it.
settings=no
if [ -n "$session" ]; then
  wd POST "/session/$session/window" '{"handle":"home"}' > /dev/null
  wd POST "/session/$session/execute/sync" '{"script":"window.openSettings(\"general\"); return true","args":[]}' > "$out/open-settings.json"
  for _ in $(seq 1 20); do
    found="$(wd POST "/session/$session/elements" '{"using":"css selector","value":".settings"}' | jq '.value | length')"
    if [ "${found:-0}" -gt 0 ]; then settings=yes; break; fi
    sleep 0.5
  done
fi
answer "The driver opens and finds Settings (\`.settings\` in Home)" "$settings" "elements found: ${found:-0}"

if [ -s "$out/page-pill.json" ] && jq -e '.href | test("pill.html")' "$out/page-pill.json" > /dev/null; then a=yes; else a=no; fi
answer "The driver reaches the pill panel (window \`pill\`)" "$a" "pill \`$(cat "$out/page-pill.json" 2> /dev/null)\`"
wd DELETE "/session/$session" > /dev/null
stop

echo "== footprint of two identical idle runs"
for run in 1 2; do
  "$app" > "$out/app-idle-$run.log" 2>&1 &
  pid=$!
  sleep 60
  sudo footprint -f bytes "$pid" 2>&1 | tee "$out/footprint-$run.txt" > /dev/null
  stop
done
f1="$(grep -m1 -o 'Footprint: [0-9]* B' "$out/footprint-1.txt" | grep -o '[0-9]*')"
f2="$(grep -m1 -o 'Footprint: [0-9]* B' "$out/footprint-2.txt" | grep -o '[0-9]*')"
if [ -n "$f1" ] && [ -n "$f2" ]; then
  diff=$(( f1 > f2 ? f1 - f2 : f2 - f1 ))
  if [ "$diff" -le 1048576 ]; then a="under 1 MB"; else a="over 1 MB"; fi
  answer "Footprint of the main process, two identical idle runs, 60 s" "$a" "$f1 B and $f2 B, difference $diff B"
else
  answer "Footprint of the main process, two identical idle runs, 60 s" "not measured" "see footprint-1.txt, footprint-2.txt"
fi

# The app's own logs on the runner, permissions.log among them (walkthrough.rs).
cp -R "$HOME/Library/Logs/HyperMe" "$out/app-logs" 2> /dev/null

cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
exit 0
