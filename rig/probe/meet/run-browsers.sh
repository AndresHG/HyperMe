#!/bin/bash
# Spec 1293, slice 0, task 0.2: what Safari, Chrome and Firefox do with the microphone and the
# speakers in a call, seen by the witness. Runs after run-meet.sh, which builds the tool and makes
# the two virtual devices. Only on a GitHub-hosted Mac runner (rig/probe/guard.sh).
#
#   rig/probe/meet/run-browsers.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh" || exit 2
rig_hosted_guard run-browsers.sh
out="$(cd "${1:?usage: run-browsers.sh OUT}" && pwd)"
bin="$out/bin"
# shellcheck source=rig/probe/meet/lib.sh
. "$here/lib.sh"

clear_questions
for id in com.apple.Safari com.google.Chrome org.mozilla.firefox; do grant_id kTCCServiceMicrophone "$id" 2; done
sudo killall tccd 2> /dev/null
sleep 2
python3 -I "$here/serve.py" 8293 "$out/pages.jsonl" &
server=$!
url="http://localhost:8293"
"$bin/meet" witness --secs 270 > "$out/browsers.jsonl" &

# Each browser: the call alone for 40 s, then a second tab with music, which goes on after the call.
one() { # name command...
  local name="$1"
  shift
  "$@" "$url/call?who=$name" > /dev/null 2>&1 &
  sleep 12
  screen "browser-$name-asking"
  # What macOS asks for this browser is written down and allowed.
  echo "$name, macOS asks: $(questions)" | tee -a "$out/browser-questions.txt"
  case "$(questions)" in *Allow*) press Allow; sleep 2 ;; esac
  # Safari has no switch for its own question, in the middle of its window.
  if [ "$name" = safari ]; then
    # A click made by a program does nothing on it, so its button is looked for by name; then the keyboard.
    osascript > "$out/safari-allow.txt" 2>&1 <<'AS'
tell application "Safari" to activate
tell application "System Events" to tell process "Safari"
  set said to ""
  repeat with w in windows
    repeat with e in (entire contents of w)
      try
        if role of e is "AXButton" then
          set said to said & (name of e) & "; "
          if name of e is "Allow" then
            perform action "AXPress" of e
            return "pressed. " & said
          end if
        end if
      end try
    end repeat
  end repeat
  return "not found. " & said
end tell
AS
    cat "$out/safari-allow.txt"
    sleep 2
    grep -q '"safari".*"microphone"' "$out/pages.jsonl" || osascript -e 'tell application "System Events" to keystroke tab' -e 'delay 0.3' -e 'tell application "System Events" to key code 49' 2>&1
    sleep 2
    screen "browser-safari-answered"
  fi
  sleep 28
  "$@" "$url/music?who=$name" > /dev/null 2>&1 &
  sleep 28
}
profile="$(mktemp -d)"
mkdir -p "$profile/firefox"
cat > "$profile/firefox/user.js" <<'JS'
user_pref("media.navigator.permission.disabled", true);
user_pref("media.autoplay.default", 0);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
JS
one chrome "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --user-data-dir="$profile/chrome" \
  --no-first-run --no-default-browser-check --use-fake-ui-for-media-stream --autoplay-policy=no-user-gesture-required
pkill -x "Google Chrome"
one firefox /Applications/Firefox.app/Contents/MacOS/firefox --profile "$profile/firefox" --new-tab
pkill -x firefox
one safari open -a Safari
pkill -x Safari
sleep 5
kill "$server"

{ echo; python3 -I "$here/browsers.py" "$out"; } | tee -a "$out/summary.md"
