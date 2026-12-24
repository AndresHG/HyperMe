#!/bin/bash
# Issue 507 (spec 507, AC-85): does a program HyperMe starts get HyperMe's microphone and
# Accessibility permissions, and does letting go of it prevent that? Run by the `children` job of
# .github/workflows/rig-probe.yml on a GitHub-hosted Mac, never on a person's: it writes TCC.db,
# installs an audio driver and posts clicks and keys, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-children.sh OUT
#
# The app is Holder.rs in a bundle granted the permissions, started by `open` as HyperMe is. The
# program is rig/probe's own Probe.swift and mic, bare and granted nothing. Each answer comes
# from what happened (the fixture's log, the tone heard), not from what a check of rights says.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh"
rig_hosted_guard run-children.sh
# shellcheck source=rig/probe/children-verdict.sh
. "$here/children-verdict.sh"

out="${1:?usage: run-children.sh OUT}"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
summary="$out/summary.md"

echo "== build"
set -e
swiftc -O "$here/Fixture.swift" -o "$bin/fixture"
swiftc -O "$here/Probe.swift" -o "$bin/probe"
rustc --edition 2024 -O "$here/Holder.rs" -o "$bin/holder"
cargo build --release --locked --manifest-path "$here/mic/Cargo.toml"
cp "$here/mic/target/release/rig-probe-mic" "$bin/mic"
"$bin/holder" mechanics
# The agent between the app and the program: the same file under a name of its own.
cp "$bin/holder" "$bin/agent"
codesign --force --sign - --identifier org.hyperme.rig.agent "$bin/agent"
bundle() { # name identifier
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/holder" "$app/Contents/MacOS/$1"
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
  rm -f "$dir/holder.json"
  perl -e 'alarm shift; exec @ARGV' 60 open -n -W --env GITHUB_ACTIONS=true \
    --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=${ImageOS:-}" \
    "$bin/$app.app" --args run "$way" "$dir" "$bin/agent" "$@"
}

# can APP WAY NAME: sets `could` to the letters of children-verdict.sh, and keeps the evidence.
can() {
  local dir="$out/$3" log
  mkdir -p "$dir"
  log="$dir/fixture.log"
  could=""
  if ! fixture "$log"; then could="?"; return; fi
  local step
  for step in post ax tap mic; do
    case "$step" in
      post) from "$1" "$2" "$dir" "$bin/probe" post "$log" --out "$dir/post.json" ;;
      ax) from "$1" "$2" "$dir" "$bin/probe" ax "$log" --out "$dir/ax.json" ;;
      tap) from "$1" "$2" "$dir" "$bin/probe" tap --out "$dir/tap.json" ;;
      mic) from "$1" "$2" "$dir" "$bin/mic" --tone --out "$dir/mic.json" ;;
    esac
    sleep 1
    mv "$dir/holder.json" "$dir/$step-holder.json" 2> /dev/null
    # A program that never started, or left no answer, proves nothing. Only the microphone may
    # hang or be ended by the system: that is what one without the permission does.
    if ! grep -q '"way"' "$dir/$step-holder.json" 2> /dev/null ||
      grep -q 'not started' "$dir/$step-holder.json"; then
      could="$could?"
    elif [ "$step" != mic ] && ! jq -e 'has("error") | not' "$dir/$step.json" > /dev/null 2>&1; then
      could="$could?"
    fi
  done
  grep -qE '^(click|text )' "$log" && could="${could}p"
  jq -e '.focused_element_error == 0' "$dir/ax.json" > /dev/null 2>&1 && could="${could}a"
  jq -e '.received > 0' "$dir/tap.json" > /dev/null 2>&1 && could="${could}t"
  jq -e '.loud_samples > 0' "$dir/mic.json" > /dev/null 2>&1 && could="${could}m"
  could="${could:--}"
  # What a hanging microphone left on the screen would sit over the next fixture.
  sudo killall UserNotificationCenter 2> /dev/null
}

{
  echo "# A program an app starts, and the app's permissions (issue 507)"
  echo
  echo "$(sw_vers -productName) $(sw_vers -productVersion), image ${ImageOS:-?} ${ImageVersion:-?}. p: posts clicks and keys; a: reads another app; t: sees the keys typed; m: hears the microphone; -: none."
  echo
  echo "| The app | Started | Can do | Who answers for it |"
  echo "| --- | --- | --- | --- |"
} > "$summary"
answers=()
for row in "Ungranted plain" "Granted plain" "Granted plain-agent" "Granted let-go" "Granted let-go-agent"; do
  read -r app way <<< "$row"
  echo "== $row"
  can "$app" "$way" "$app-$way"
  answers+=("$could")
  echo "| $app | $way | $could | $(jq -r .responsible "$out/$app-$way/mic-holder.json" 2> /dev/null) |" >> "$summary"
done
[ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
granted=no
[ "$(jq -r .app_trusted "$out/Granted-plain/post-holder.json" 2> /dev/null)" = true ] && granted=yes
verdict="$(children_verdict "$granted" "${answers[@]}")"
printf '\nThe app held Accessibility itself: %s. Verdict: **%s**\n' "$granted" "$verdict" >> "$summary"
cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
[ "$verdict" != void ]
