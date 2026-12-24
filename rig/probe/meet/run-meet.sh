#!/bin/bash
# Spec 1293, slice 0, tasks 0.1 to 0.3: system sound, two devices, the witness and Apple's
# recognizer on a GitHub-hosted Mac runner. Started by .github/workflows/rig-probe.yml. Never on a
# person's Mac: it installs sound drivers, restarts the sound daemon and writes TCC.db
# (rig/probe/guard.sh).
#
#   rig/probe/meet/run-meet.sh OUT
#
# Every part runs even when one before it fails. OUT gets each program's own lines (*.jsonl), the
# screen at the moments a question could be open (*.png), the recordings (tones only) and summary.md.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh"
rig_hosted_guard run-meet.sh

out="${1:?usage: run-meet.sh OUT}"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"

{ sw_vers; uname -m; csrutil status; echo "image=${ImageOS:-} ${ImageVersion:-}"; xcodebuild -version; } 2>&1 | tee "$out/runner.txt"

echo "== build"
swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$here/Meet.swift" -o "$bin/meet" || exit 1

# One app bundle for each state of the permission, so that no answer leaks from one to another.
bundle() { # name
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/meet" "$app/Contents/MacOS/$1"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.hyperme.rig.$1</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Spec 1293 probe</string>
<key>NSAudioCaptureUsageDescription</key><string>Spec 1293 probe</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app"
}
for b in witness allowed refused unanswered; do bundle "$b"; done

# Starts a bundle outside this shell's process tree, so that macOS asks for the bundle and not
# for the runner's shell, which the image has already allowed.
start() { # bundle log args...
  local name="$1" log="$2"
  shift 2
  open -n -W --env GITHUB_ACTIONS=true --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=$ImageOS" \
    "$bin/$name.app" --args "$@" --log "$out/$log.jsonl" &
}
grant() { # service bundle answer(0 refused, 2 allowed)
  local db
  for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
    sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('$1', 'org.hyperme.rig.$2', 0, $3, 4, 1, 'UNUSED', 0, $(date +%s));" 2>&1
  done
}
screen() { screencapture -x "$out/$1.png" 2>&1; }

echo "== Apple's recognizer"
"$bin/meet" assets --secs 1 | tee "$out/assets-before.jsonl"
"$bin/meet" assets --install --secs 480 | tee "$out/assets-after.jsonl"

echo "== two virtual devices: BlackHole 2ch is what the Mac plays, BlackHole 16ch is its microphone"
brew install --cask blackhole-2ch blackhole-16ch 2>&1 | tail -n 3
sudo killall coreaudiod
sleep 5
"$bin/meet" default out "BlackHole 2ch"
"$bin/meet" default in "BlackHole 16ch"
"$bin/meet" devices | tee "$out/devices.jsonl"

echo "== permissions"
for b in allowed refused unanswered; do grant kTCCServiceMicrophone "$b" 2; done
grant kTCCServiceAudioCapture allowed 2
grant kTCCServiceAudioCapture refused 0
sudo killall tccd 2> /dev/null
sleep 2
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value from access where client like 'org.hyperme.rig.%';" | tee "$out/tcc.txt"

echo "== the witness, a program with no permission at all, watches the rest"
start witness witness witness --secs 300
sleep 5
screen witness

# "Them": 440 Hz to what the Mac plays. "Me": 880 Hz into the microphone's device. The recorder
# leaves the second one out, as a person's voice is not something the Mac plays.
"$bin/meet" call --tone 440 --secs 270 > "$out/them.jsonl" &
"$bin/meet" call --tone 880 --device "BlackHole 16ch" --secs 270 > "$out/me.jsonl" &
me=$!
sleep 3
for b in allowed refused; do
  echo "== system sound: $b"
  mkdir -p "$out/$b"
  start "$b" "$b" record --mic --tap --secs 20 --out "$out/$b" --skip "$me"
  sleep 12
  screen "$b"
  sleep 14
done
echo "== system sound: no answer for 100 s"
mkdir -p "$out/unanswered"
start unanswered unanswered record --mic --tap --secs 100 --out "$out/unanswered" --skip "$me"
sleep 15
screen unanswered
sleep 92
echo "== a stand-in for a call lets the microphone go for 5 s and takes it again"
"$bin/meet" call --mic --tone 330 --secs 20 --mute-at 7 --mute-for 5 > "$out/call.jsonl"
sleep 3

echo "== answers"
python3 -I "$here/summary.py" "$out" | tee "$out/summary.md"
