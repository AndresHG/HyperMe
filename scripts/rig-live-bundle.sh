#!/bin/bash
# shellcheck disable=SC2154 # the caller sets the run's variables (root, work, binary, port, live_dir)
# Issue 1630: HyperMe in a bundle of its own, for the meetings with macOS's own streams and for nothing else
# (scripts/rig-live-meetings.sh). A program of the job's shell gets no system sound: macOS asks for the
# runner's own agent, and nobody answers. A bundle started with `open` answers for itself, and inherits none
# of what the image allows the shell.
#
# live_allow writes macOS's permission records, for the two identifiers below and no other. Only on a
# GitHub-hosted Mac, which is asked right before each write; NEVER on a person's Mac. What passes with it says
# nothing of macOS's questions.
#
# Each program has an identifier of its own: macOS writes on a record the signature of the first program that
# uses it, and asks for any other that comes with the same identifier (run 52289144631). live_apart refuses that.
#
# Its decisions are proven offline by scripts/test-rig-live.sh, with a made-up path and no real program.
export HYPERME_REQUIRE_TEST_COPY=1
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
# shellcheck source=rig/probe/start-lib.sh
. "$root/rig/probe/start-lib.sh"

LIVE_BUNDLE_ID=org.hyperme.rig.meetings
# The program that listens first.
LIVE_EAR_ID=org.hyperme.rig.ear
# live_services <identifier>: what it may have; nothing for any other program.
live_services() {
  case "$1" in
    # Both sides; the paste (AC-14, AC-15); and the keys, or macOS puts a window of its own over the run (#855).
    "$LIVE_BUNDLE_ID") echo kTCCServiceMicrophone kTCCServiceAudioCapture kTCCServiceAccessibility kTCCServicePostEvent kTCCServiceListenEvent ;;
    "$LIVE_EAR_ID") echo kTCCServiceMicrophone kTCCServiceAudioCapture ;;
    *) echo "REFUSED: '$1' gets no permission"; return 2 ;;
  esac
}
# The bundle that start_app opens, instead of the program itself; empty for every other run.
live_app=""
# Where the app writes the call's raw sound (meeting_capture/raw.rs); empty for every run but the sitting.
live_raw=""
# Why live_launch failed; empty when it did not.
live_why=""

# live_hosted: whether this is a GitHub-hosted Mac, by the variables, the user and the machine itself.
live_hosted() {
  rig_hosted_check "$(id -un)" || return 1
  case "$(sysctl -n hw.model 2> /dev/null)" in VirtualMac*) return 0 ;; *) return 1 ;; esac
}

# live_signed <bundle>: its identifier and its signature's hash, as macOS has them.
live_signed() {
  codesign -dvvv "$1" 2>&1 | awk -F= '$1 == "Identifier" { i = $2 } $1 == "CDHash" { h = $2 } END { if (i == "" || h == "") exit 1; print i, h }'
}
# live_apart <folder>: no two bundles in it share an identifier with different signatures.
live_apart() {
  local app said seen=" "
  for app in "$1"/*.app; do
    said=$(live_signed "$app") || { echo "REFUSED: no signature could be read of $app"; return 2; }
    case "$seen" in
      *" $said "*) ;;
      *" ${said% *} "*) echo "REFUSED: two programs with different signatures are both '${said% *}'"; return 2 ;;
    esac
    seen="$seen$said "
  done
}
# live_allow <bundle> <database…>: what live_services gives its identifier, in each; 5 s for one that macOS holds.
live_allow() {
  local db service services id app=$1
  shift
  live_hosted || { echo "REFUSED: permissions are written only on a GitHub-hosted Mac"; return 2; }
  live_apart "${app%/*}" || return 2
  id=$(live_signed "$app") || { echo "REFUSED: no signature could be read of $app"; return 2; }
  id=${id% *}
  services=$(live_services "$id") || { echo "$services"; return 2; }
  for db in "$@"; do
    for service in $services; do
      live_hosted || { echo "REFUSED: permissions are written only on a GitHub-hosted Mac"; return 2; }
      sudo sqlite3 -cmd ".timeout 5000" "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('$service', '$id', 0, 2, 4, 1, 'UNUSED', 0, strftime('%s', 'now'));" 2>&1 || return 1
    done
  done
}
# live_allowed <identifier> <database…>: each of them is there, as macOS will read it.
live_allowed() {
  local db service services id=$1
  shift
  live_hosted || { echo "REFUSED: permissions are read only on a GitHub-hosted Mac"; return 2; }
  services=$(live_services "$id") || { echo "$services"; return 2; }
  for db in "$@"; do
    for service in $services; do
      [ "$(sudo sqlite3 -readonly -cmd ".timeout 5000" "$db" "select auth_value from access where service = '$service' and client = '$id' and client_type = 0;" 2>&1)" = 2 ] \
        || { echo "$service of $id is not in $db"; return 1; }
    done
  done
}

# live_bundle <folder> <name> <program> <identifier>: <folder>/<name>.app with that program.
live_bundle() {
  local app="$1/$2.app" name
  name=$(basename "$3")
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" && cp "$3" "$app/Contents/MacOS/$name" || return 1
  cat > "$app/Contents/Info.plist" << PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$4</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleName</key><string>$2</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>HyperMe's test rig</string>
<key>NSAudioCaptureUsageDescription</key><string>HyperMe's test rig</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app" 2>&1
}

# live_pids <program>: the processes that run it, by its full path.
live_pids() { ps -axo pid=,comm= | awk -v exe="$1" '{ p = $1; $1 = ""; sub(/^ /, ""); if ($0 == exe) print p }'; }
live_gone() { [ -z "$(live_pids "$1")" ]; }
# live_exe: the program that live_launch starts.
live_exe() { echo "$live_app/Contents/MacOS/$(basename "$binary")"; }
# live_launch <name>: starts live_app outside the shell's process tree, as start_app starts the program; `pid`
# is the app's own. `open` hands over none of the shell's variables: without the three of GitHub's the app
# opens no stream. The app before it must have ended, since it is found by its path.
live_launch() {
  local exe
  exe=$(live_exe)
  pid="" live_why=""
  until_n 10 live_gone "$exe" || { live_why="the app before it had not ended after 10 s"; return 1; }
  open -g -n --stdout "$work/app-$1.out" --stderr "$work/app-$1-err.out" --env HYPERME_REQUIRE_TEST_COPY=1 --env HYPERME_NO_WALKTHROUGH=1 --env "HYPERME_RIG=$work/$1.toml" --env "TAURI_WEBDRIVER_PORT=$port" --env "GITHUB_ACTIONS=$GITHUB_ACTIONS" --env "RUNNER_ENVIRONMENT=$RUNNER_ENVIRONMENT" --env "ImageOS=$ImageOS" ${live_raw:+--env "HYPERME_RIG_RAW_CALL=$live_raw"} "$live_app" || { live_why="macOS did not open the bundle"; return 1; }
  pid=$(start_find_pid "$exe")
  [ -n "$pid" ] || { live_why="no process of the bundle 20 s after it was opened"; return 1; }
}
# live_not_started: what start_app failed at.
live_not_started() { echo "${live_why:-the driver of the rig build did not answer in 60 s}"; }
# live_end_app: ends an app of the bundle that came up too late to be found, by its full path.
live_end_app() {
  local exe left
  [ -n "$live_app" ] || return 0
  exe=$(live_exe)
  left=$(live_pids "$exe")
  [ -n "$left" ] || return 0
  # shellcheck disable=SC2086 # one argument per pid
  kill $left 2> /dev/null
  until_n 10 live_gone "$exe" && return 0
  # shellcheck disable=SC2046 # one argument per pid
  kill -9 $(live_pids "$exe") 2> /dev/null
}

# live_ear <arguments>: the program that listens, in its own bundle.
live_ear() {
  open -g -n --env HYPERME_REQUIRE_TEST_COPY=1 --env "GITHUB_ACTIONS=$GITHUB_ACTIONS" --env "RUNNER_ENVIRONMENT=$RUNNER_ENVIRONMENT" --env "ImageOS=$ImageOS" "$work/bundle/HyperMe Rig Ear.app" --args "$@"
}
# live_beside <seconds>: it takes the Mac's sound beside HyperMe, with HyperMe's own left out as HyperMe does,
# into heard/system.wav, and tells every break of it. Whatever only one of the two files has is that program's.
# No microphone. A verdict reads it only for whose fault it is that the call's sound was lost. It ends by itself.
live_beside() {
  mkdir -p "$live_dir/heard"
  live_ear record --secs "$1" --tap --skip "$pid" --out "$live_dir/heard" --listen "$LIVE_ME,$LIVE_THEM" --log "$live_dir/heard.jsonl" 2>> "$live_dir/tools.txt" || true
}
# live_hold <seconds>: it records what the Mac really plays, and the Mac's sound twice as HyperMe does, until
# live_held or for that long, into held/ (rig/live/whose.py). Fails, and says why, when it did not open all three.
live_hold() {
  mkdir -p "$live_dir/held"
  live_ear hold --secs "$1" --skip "$pid" --out "$live_dir/held" --log "$live_dir/held.jsonl" 2>> "$live_dir/tools.txt"
  until_n 30 grep -qs '"ev":"holding"' "$live_dir/held.jsonl" && return 0
  say "#   the program that listens did not open its recordings: $(tail -1 "$live_dir/held.jsonl" 2> /dev/null)"
  return 1
}
live_held() {
  local left
  left=$(live_pids "$work/bundle/HyperMe Rig Ear.app/Contents/MacOS/meet")
  # shellcheck disable=SC2086 # one argument per pid
  [ -z "$left" ] || kill $left
  until_n 60 grep -qs '"ev":"end"' "$live_dir/held.jsonl" || say "#   the program that listens did not end"
}

# live_heard <log of `meet record`>: whether that program heard the call's tone in the Mac's sound and the
# user's in the microphone, 3 seconds of each at least, at -50 dB as tones.py has it.
live_heard() {
  local side hz n
  while read -r side hz; do
    n=$(jq -s --arg s "$side" --arg hz "$hz" '[.[] | select(.ev == "tones" and .side == $s and ((.db[$hz] // -160) > -50))] | length' "$1" 2> /dev/null)
    [ "${n:-0}" -ge 3 ] 2> /dev/null || { echo "$hz Hz was heard on the side '$side' in ${n:-no known number of} seconds, not 3"; return 1; }
  done << SIDES
system $LIVE_THEM
mic $LIVE_ME
SIDES
}

# live_look <moment> [file]: one line in looks.txt or that file, `<moment> none` when macOS asks for no permission
# on the screen.
# A question stays there until somebody answers it, also when its program has ended.
live_look() {
  local asked shown
  asked=$(osascript -e 'tell application "System Events"' -e 'if not (exists process "UserNotificationCenter") then return 0' \
    -e 'return count of windows of process "UserNotificationCenter"' -e 'end tell' 2>&1 | tr '\n' ' ' | sed 's/ $//')
  shown=$(rw list 2> /dev/null | live_warnings)
  echo "$1 $(live_asking "$asked" "$shown")" >> "${2:-$live_dir/looks.txt}"
}
# live_warnings: of a window list, how many are macOS's own about a permission, one that came or went as
# the list was read (`?`) too; nothing without a list.
live_warnings() { awk -F'\t' '($3 == "UserNotificationCenter" || $3 == "universalAccessAuthWarn") && $5 ~ /^[1?]$/ && $8 > 1 && $9 > 1 { n++ } END { if (NR) print n + 0 }'; }
live_asking() { # <questions> <warnings>
  case "$1:$2" in
    0:0) echo none ;;
    *[!0-9:]* | :* | *:) echo "could not be read: '$1' and '$2'" ;;
    *) echo "macOS asks for a permission: $1 questions, $2 warnings" ;;
  esac
}

# live_ready: the two bundles, the permissions and a first listen. bundle.txt says yes, or why not.
live_ready() {
  if live_prepare > "$live_dir/prepare.txt" 2>&1; then echo yes > "$live_dir/bundle.txt"; else
    tail -1 "$live_dir/prepare.txt" > "$live_dir/bundle.txt"
    say "#   no meeting with real streams: $(cat "$live_dir/bundle.txt")"
    return 1
  fi
  say "#   $(tail -1 "$live_dir/prepare.txt")"
  live_app="$work/bundle/HyperMe Rig.app"
}
live_prepare() {
  local app id tcc="Library/Application Support/com.apple.TCC/TCC.db"
  live_hosted || { echo "REFUSED: not a GitHub-hosted Mac"; return 1; }
  live_bundle "$work/bundle" "HyperMe Rig" "$binary" "$LIVE_BUNDLE_ID" || { echo "no bundle of HyperMe"; return 1; }
  # It shows that the devices and the tones work; that HyperMe hears is read from its own files.
  live_bundle "$work/bundle" "HyperMe Rig Ear" "$live_dir/meet" "$LIVE_EAR_ID" || { echo "no bundle to listen with"; return 1; }
  for app in "$work/bundle/HyperMe Rig.app" "$work/bundle/HyperMe Rig Ear.app"; do
    live_allow "$app" "/$tcc" "$HOME/$tcc" || { echo "the permissions were not written"; return 1; }
  done
  for id in "$LIVE_BUNDLE_ID" "$LIVE_EAR_ID"; do live_allowed "$id" "/$tcc" "$HOME/$tcc" || return 1; done
  live_listen_best
}
# live_quiet <log of `meet record`>: whether the user's tone is not in the Mac's sound in any second but the
# first, of 4 at least. -56 dB: below the -50 of tones.py, since the voice starts again for the meeting.
live_quiet() {
  jq -se --arg hz "$LIVE_ME" '[.[] | select(.ev == "tones" and .side == "system") | .db[$hz]][1:] | length >= 4 and all(.[]; . != null and . <= -56)' "$1" > /dev/null 2>&1
}
# live_listen_best: whether the voice's opposite takes it out of the Mac's sound, by what the program that listens
# hears, before HyperMe starts. A tap takes the mean of a device's channels, so on 2 of them the opposite is
# 2/16 as loud as the voice on one of 16. Run 52396705483: at -75 dB or less in every try, also for a minute and
# when the voice starts again; as loud as the voice, or by two players apart, it was heard. Without it the
# voice stays in the Mac's sound: the check of each side's own file is red then, and the others are measured.
live_listen_best() {
  local try heard n=0
  for try in 0.125 ""; do
    n=$((n + 1))
    # shellcheck disable=SC2034 # live_speak reads it
    live_mirror=$try
    heard=yes
    live_listen || heard=no
    if grep -qv ' none$' "$live_dir/looks.txt"; then
      echo "nothing is started again: $(grep -v ' none$' "$live_dir/looks.txt" | tail -1)"
      return 1
    fi
    if [ -z "$try" ]; then
      [ "$heard" = yes ] || return 1
      echo "THE VOICE IS IN THE MAC'S SOUND TOO: nothing took it out"
      return 0
    fi
    if [ "$heard" = yes ] && live_quiet "$live_dir/ear.jsonl" && live_voice_shut "$live_dir/voice.jsonl"; then
      echo "the voice is only in the microphone, with its opposite at $try"
      return 0
    fi
    mv "$live_dir/ear.jsonl" "$live_dir/ear-$n.jsonl" 2> /dev/null
  done
}
# live_voice_shut <the voice's log>: whether macOS says that the voice has no microphone open. The device it plays
# on has inputs too, and with them open HyperMe and the witness would take it for a call.
live_voice_shut() {
  local last
  last=$(grep '"ev":"voice_input"' "$1" 2> /dev/null | tail -1)
  case "$last" in *'"mic":"no"'*) return 0 ;; esac
  echo "the voice may be a program with the microphone open: '${last:-it did not say}'"
  return 1
}
live_listen() {
  local left ear="$work/bundle/HyperMe Rig Ear.app"
  live_speak "$LIVE_ME"
  live_call_on
  sleep 1
  live_ear record --secs 6 --mic --tap --listen "$LIVE_ME,$LIVE_THEM" --log "$live_dir/ear.jsonl"
  until_n 30 grep -qs '"ev":"end"' "$live_dir/ear.jsonl"
  live_look ready
  # With a question on the screen it never ends by itself.
  left=$(live_pids "$ear/Contents/MacOS/meet")
  # shellcheck disable=SC2086 # one argument per pid
  [ -z "$left" ] || kill $left
  live_call_off
  live_speak
  live_heard "$live_dir/ear.jsonl"
}

# live_permitted <folder>: whether the run had its permissions from its start to its end; not measured if not.
live_permitted() {
  local why
  if [ "$(cat "$1/bundle.txt" 2> /dev/null)" != yes ]; then
    echo "not measured: the program that listens first did not hear both sides: '$(head -c 300 "$1/bundle.txt" 2> /dev/null)'"
    return 3
  fi
  why=$(grep -v ' none$' "$1/looks.txt" 2> /dev/null | head -1)
  if [ -n "$why" ]; then echo "not measured: $why"; return 3; fi
  if ! grep -qx 'end none' "$1/looks.txt" 2> /dev/null; then
    echo "not measured: nobody looked at the end for a question of macOS on the screen"
    return 3
  fi
}
