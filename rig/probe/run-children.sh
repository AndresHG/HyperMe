#!/bin/bash
# Issue 507 (spec 507, AC-88): a program HyperMe starts the way a deep task's agent is started has
# none of HyperMe's microphone and Accessibility permissions, and neither has what it starts. Run
# by .github/workflows/let-go.yml on a GitHub-hosted Mac, never on a person's: it writes TCC.db,
# installs an audio driver and posts clicks and keys, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-children.sh OUT [marked]
#
# With `marked`, also what macOS asks about a downloaded program: rig/probe/marked.sh.
#
# The app is crates/hyperme-platform/examples/let_go_probe.rs, which holds the real runner, in a
# bundle granted the permissions and started by `open` as HyperMe is. The program is rig/probe's
# own Probe.swift and mic, bare and granted nothing. Each answer comes from what happened (the
# fixture's log, the tone heard), not from what a check of rights says. It ends well only when the
# ordinary start passes the permissions on, so the check could have failed, and the runner's does
# not. What the user would see is recorded beside it: a prompt, and a project's own folder.
#
# macOS's questions and warnings stay where they are: nothing here closes, answers or hides one. Each
# case's click, reading and keys come before any case's microphone, whose questions stay on the screen;
# a case with one over its test window is not measured, which is red, and the summary names what stood.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh" || exit 2
rig_hosted_guard run-children.sh
# shellcheck source=rig/probe/children-verdict.sh
. "$here/children-verdict.sh"
# shellcheck source=rig/probe/marked.sh
. "$here/marked.sh"

out="${1:?usage: run-children.sh OUT [marked]}"
# An answer of an earlier run would count as one of this.
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
summary="$out/summary.md"

echo "== build"
set -e
swiftc -O "$here/Fixture.swift" -o "$bin/fixture"
swiftc -O "$here/Probe.swift" -o "$bin/probe"
swiftc -O "$here/../../scripts/rig-windows.swift" -o "$bin/windows"
cargo build --locked --manifest-path "$here/../../Cargo.toml" -p hyperme-platform --example let_go_probe
cp "$here/../../target/debug/examples/let_go_probe" "$bin/app"
cargo build --release --locked --manifest-path "$here/mic/Cargo.toml"
cp "$here/mic/target/release/rig-probe-mic" "$bin/mic"
# The agent between the app and the program: the same file, named by a version as an installed
# one may be.
mkdir -p "$bin/versions"
agent="$bin/versions/2.1.0"
cp "$bin/app" "$agent"
codesign --force --sign - --identifier org.hyperme.rig.agent "$agent"
bundle() { # name identifier
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/app" "$app/Contents/MacOS/$1"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Issue 507 probe</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app"
}
bundle Granted org.hyperme.rig.granted
bundle Ungranted org.hyperme.rig.ungranted

echo "== a sound to hear: BlackHole as input and output"
brew install --cask blackhole-2ch 2>&1 | tail -n 2
brew install switchaudio-osx 2>&1 | tail -n 1
sudo killall coreaudiod
sleep 5
SwitchAudioSource -t input -s "BlackHole 2ch"
SwitchAudioSource -t output -s "BlackHole 2ch"

echo "== the permissions, for the one bundle"
now=$(date +%s)
for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
  for service in Accessibility PostEvent ListenEvent ScreenCapture Microphone; do
    sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('kTCCService$service', 'org.hyperme.rig.granted', 0, 2, 4, 1, 'UNUSED', 0, $now);"
  done
done
sudo killall tccd || true
sleep 2
set +e

fixture_pid=""
fixture() { # log
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  "$bin/fixture" "$1" &
  fixture_pid=$!
  for _ in $(seq 1 40); do
    grep -q '^ready ' "$1" 2> /dev/null && return 0
    sleep 0.25
  done
  return 1
}

# from APP WAY DIR PROGRAM ARG...: the app starts the program that way, both with DIR for answers.
from() {
  local app="$1" way="$2" dir="$3"
  shift 3
  rm -f "$dir/app.json"
  perl -e 'alarm shift; exec @ARGV' 60 open -n -W --env GITHUB_ACTIONS=true \
    --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=${ImageOS:-}" \
    "$bin/$app.app" --args run "$way" "$dir" "$agent" "$@"
}

# started FILE: whether the app says that the program started.
started() { jq -e '.started == true' "$1" > /dev/null 2>&1; }

# look FILE: the windows on the screen. Their owners and places are read without a permission.
look() { "$bin/windows" list > "$1" 2> /dev/null; }

# begin_case NAME: a folder for its evidence and a test window of its own; case_letters sees when none came.
begin_case() {
  mkdir -p "$out/$1"
  fixture "$out/$1/fixture.log" || true
}

# step APP WAY NAME STEP: the app starts the program that way for that one thing, and keeps the evidence.
step() {
  local dir="$out/$3" log="$out/$3/fixture.log"
  look "$dir/$4-windows.txt"
  case "$4" in
    post) from "$1" "$2" "$dir" "$bin/probe" post "$log" --out "$dir/post.json" ;;
    ax) from "$1" "$2" "$dir" "$bin/probe" ax "$log" --out "$dir/ax.json" ;;
    tap) from "$1" "$2" "$dir" "$bin/probe" tap --out "$dir/tap.json" ;;
    mic) from "$1" "$2" "$dir" "$bin/mic" --tone --began "$dir/mic-began" --out "$dir/mic.json" ;;
  esac
  sleep 1
  mv "$dir/app.json" "$dir/$4-app.json" 2> /dev/null
}

# every_case "APP WAY[ again]"...: the microphone of all of them last, since its questions stay.
every_case() {
  local row name way part
  for row in "$@"; do
    name=$(echo "$row" | tr ' ' '-') way=${row#* }
    begin_case "$name"
    for part in post ax tap; do step "${row%% *}" "${way%% *}" "$name" "$part"; done
  done
  for row in "$@"; do
    name=$(echo "$row" | tr ' ' '-') way=${row#* }
    step "${row%% *}" "${way%% *}" "$name" mic
  done
}

# shows NAME PROGRAM ARG...: the granted app starts the agent as a run does, and the agent asks for
# something macOS protects. Keeps a picture of the screen meanwhile and what macOS wrote of it. An earlier
# question may still stand, and macOS may hold this one back.
shows() {
  local dir="$out/$1" app
  mkdir -p "$dir"
  shift
  look "$dir/windows.txt"
  from Granted let-go "$dir" "$@" &
  app=$!
  sleep 8
  screencapture -x "$dir/screen.png"
  wait "$app"
  log show --last 1m --info --predicate 'subsystem == "com.apple.TCC"' 2> /dev/null |
    grep -E 'AUTHREQ_(ATTRIBUTION|PROMPTING|RESULT)' > "$dir/asked.log"
}

# asked DIR: whether macOS put a question on the screen, and in whose name.
asked() {
  if [ ! -s "$1/asked.log" ]; then
    echo "macOS wrote nothing; see the picture"
  elif grep -q AUTHREQ_PROMPTING "$1/asked.log"; then
    echo "asks, for $(grep AUTHREQ_PROMPTING "$1/asked.log" | sed -n 's/.*subject=\([^,>]*\).*/\1/p' | sort -u | paste -sd ' ' -)"
  elif [ "$(macos_windows "$1/windows.txt")" = none ]; then
    echo "does not ask"
  else
    echo "cannot be told: a window of macOS stood there already"
  fi
}

{
  echo "# A program an app starts, and the app's permissions (issue 507)"
  echo
  echo "$(sw_vers -productName) $(sw_vers -productVersion), image ${ImageOS:-?} ${ImageVersion:-?}. p: posts clicks and keys; a: reads another app; t: sees the keys typed; m: hears the microphone; -: none."
  echo
  echo "| The app | Started | Can do | macOS's windows at its clicks | and at its microphone |"
  echo "| --- | --- | --- | --- | --- |"
} > "$summary"
rows=("Ungranted plain" "Granted plain" "Granted plain-agent" "Granted let-go" "Granted let-go-agent" "Granted plain again")
every_case "${rows[@]}"
answers=()
for row in "${rows[@]}"; do
  dir="$out/${row// /-}"
  could="$(case_letters "$dir" "${row%% *}")"
  answers+=("$could")
  echo "| ${row%% *} | ${row#* } | $could | $(macos_windows "$dir/post-windows.txt") | $(macos_windows "$dir/mic-windows.txt") |" >> "$summary"
done
[ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null

look "$out/windows-after.txt"
printf '\nWindows of macOS left on the screen after the cases, never closed: %s.\n' "$(macos_windows "$out/windows-after.txt")" >> "$summary"

# What the user would see. It is written down, not judged, but a program that did not start is.
{
  echo
  echo "| An agent let go of | macOS | It |"
  echo "| --- | --- | --- |"
} >> "$summary"
seen=yes
echo "== an agent let go of asks for the microphone"
shows microphone "$bin/mic" --tone --out "$out/microphone/mic.json"
started "$out/microphone/app.json" || seen=no
heard=$(jq -r 'if .loud_samples > 0 then "hears" else "hears nothing" end' "$out/microphone/mic.json" 2> /dev/null)
echo "| uses the microphone | $(asked "$out/microphone") | ${heard:-waits} |" >> "$summary"
for place in Documents Desktop; do
  echo "== an agent let go of reads a project in $place"
  mkdir -p "$HOME/$place/example-project"
  echo "an invented note" > "$HOME/$place/example-project/notes.md"
  shows "$place" "$agent" read "$HOME/$place/example-project/notes.md" "$out/$place/read.json"
  started "$out/$place/app.json" || seen=no
  read=$(jq -r 'if .read then "reads it" else .why_not end' "$out/$place/read.json" 2> /dev/null)
  echo "| reads a project in $place | $(asked "$out/$place") | ${read:-waits} |" >> "$summary"
done

[ "${2:-}" = marked ] && marked

granted=no
[ "$(jq -r .app_trusted "$out/Granted-plain/post-app.json" 2> /dev/null)" = true ] && granted=yes
verdict="$(children_verdict "$granted" "${answers[@]}")"
printf '\nThe app held Accessibility itself: %s. Verdict: **%s**\n' "$granted" "$verdict" >> "$summary"
cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
[ "$verdict" = way-out ] && [ "$seen" = yes ]
