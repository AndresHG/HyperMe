#!/bin/bash
# Spec 1293, slice 0, task 0.4: after an update, does macOS ask for system sound again? The permission
# is given by pressing macOS's own question, never written, since a written record carries no signature.
# Then the same app comes back changed, first with the same signature, then with another one. Runs
# after run-meet.sh. Only on a GitHub-hosted Mac runner (rig/probe/guard.sh).
#
#   rig/probe/meet/run-updates.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh"
rig_hosted_guard run-updates.sh
out="$(cd "${1:?usage: run-updates.sh OUT}" && pwd)"
bin="$out/bin"
# shellcheck source=rig/probe/meet/lib.sh
. "$here/lib.sh"

keychain="$(mktemp -d)/rig.keychain-db"
security create-keychain -p rig "$keychain"
security unlock-keychain -p rig "$keychain"
security list-keychains -d user -s "$keychain" login.keychain-db
HYPERME_SIGNING_KEYCHAIN="$keychain" HYPERME_SIGNING_TRUST=admin sh "$here/../../../scripts/create-signing-identity.sh"
security set-key-partition-list -S apple-tool:,apple: -s -k rig "$keychain" > /dev/null

build() { # version signature
  bundle updated
  plutil -insert CFBundleShortVersionString -string "$1" "$bin/updated.app/Contents/Info.plist"
  codesign --force --sign "$2" "$bin/updated.app"
  codesign -d -r- "$bin/updated.app" 2>&1 | tail -n 1
}
questions() { # the windows of the program that shows macOS's questions, and their buttons
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to get {name of every button, value of every static text} of every window' 2>&1
}
rows() { sudo sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value, length(csreq) from access where client = 'org.hyperme.rig.updated';"; }

"$bin/meet" call --tone 440 --secs 130 > /dev/null &
{
  printf '\n## An update: does macOS ask again\n\n| Build | Signature | The question on screen | What the tool got |\n| --- | --- | --- | --- |\n'
  n=0
  for step in "1.0:HyperMe Local Signing" "1.1:HyperMe Local Signing" "1.2:-"; do
    n=$((n + 1))
    build "${step%%:*}" "${step#*:}" >&2
    start updated "update-$n" record --tap --secs 15
    sleep 10
    screen "update-$n"
    asked="$(questions | tr '\n|' '  ')"
    # Only the first build is allowed. If a later one asks, that is the answer, and nobody presses.
    if [ "$n" = 1 ]; then
      osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to click button "Allow" of window 1' >&2
      sleep 2
      screen "update-$n-allowed"
    fi
    sleep 14
    got="$(jq -rs '[.[] | select(.ev == "level" and .side == "system") | .db] | if length == 0 then "nothing" else "\(length) s, loudest \(max) dB" end' "$out/update-$n.jsonl")"
    echo "| ${step%%:*} | ${step#*:} | ${asked:-none} | $got; record: $(rows | tr '|\n' ', ') |"
    pkill -f "updated.app/Contents/MacOS/updated"
    sleep 1
  done
} | tee -a "$out/summary.md"
