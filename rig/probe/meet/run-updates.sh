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
. "$here/../guard.sh" || exit 2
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
rows() { sudo sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value, length(csreq) from access where client = 'org.hyperme.rig.updated';"; }

clear_questions
# The output device here has a microphone too, so macOS would also ask for that one. Not the question.
grant kTCCServiceMicrophone updated 2
sudo killall tccd 2> /dev/null
sleep 2
"$bin/meet" call --tone 440 --secs 150 > /dev/null &
{
  printf '\n## An update: does macOS ask again\n\n| Build | Signature | The question on screen | What the tool got |\n| --- | --- | --- | --- |\n'
  n=0
  for step in "1.0:HyperMe Local Signing" "1.1:HyperMe Local Signing" "1.2:-"; do
    n=$((n + 1))
    build "${step%%:*}" "${step#*:}" >&2
    start updated "update-$n" record --tap --secs 15
    sleep 10
    screen "update-$n"
    asked="$(questions)"
    # Only the first build is allowed. If a later one asks, that is the answer, and nobody presses.
    if [ "$n" = 1 ]; then
      press Allow >&2
      sleep 2
      screen "update-$n-allowed"
    fi
    sleep 14
    got="$(jq -rs '[.[] | select(.ev == "level" and .side == "system") | .db] | if length == 0 then "nothing" else "\(length) s, loudest \(max) dB" end' "$out/update-$n.jsonl")"
    echo "| ${step%%:*} | ${step#*:} | ${asked:-none} | $got; record: $(rows | tr '|\n' ', ') |"
    pkill -f "updated.app/Contents/MacOS/updated"
    sleep 1
    clear_questions >&2
  done
} | tee -a "$out/summary.md"

# A program asks for the microphone and nobody answers: can another one, already allowed, still open it?
bundle asker
start asker asker record --mic --secs 40
sleep 6
start allowed beside-a-question record --mic --secs 15
sleep 25
screen beside-a-question
asked="$(questions)"
clear_questions
sleep 10
{
  printf '\n## A question for the microphone that nobody answers\n\n- On screen: %s\n' "$asked"
  jq -rs 'map(select(.ev == "begin" or .ev == "mic_started" or .ev == "side")) | "- Another program, already allowed: " + (map("\(.ev) at \(.t)" + (if .frames then ", \(.frames) frames" else "" end)) | join("; "))' "$out/beside-a-question.jsonl"
} | tee -a "$out/summary.md"
