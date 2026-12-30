#!/bin/sh
# Tests rig/probe/children-verdict.sh (issue 507). The costly mistake: "a program does not get the
# app's permissions", said by a run that could not have seen it.
#
#   sh rig/probe/test-children-verdict.sh
set -eu
# shellcheck source=rig/probe/children-verdict.sh
. "$(dirname "$0")/children-verdict.sh"
failures=0
expect() { # want why arguments...
  want="$1" why="$2"
  shift 2
  got=$(children_verdict "$@")
  if [ "$got" = "$want" ]; then echo "ok $why"; else
    echo "not ok $why (wanted $want, got $got)"
    failures=$((failures + 1))
  fi
}
expect way-out "it gets them, and one let go does not" yes - patmq patmq - - patmq
expect void "an ordinary start passes on the microphone only" yes - patmq mq - - patmq
expect void "only the one behind the agent gets them" yes - - patmq - - -
expect no-way-out "macOS says that one let go may use the microphone" yes - patmq patmq q - patmq
expect no-way-out "one behind an agent let go still reads" yes - patmq patmq - a patmq
expect separate "it never gets them" yes - - - - - -
expect void "the app held none, so nothing could be passed on" no - - - - - -
expect void "a program of an app without them has some" yes pa patmq patmq - - patmq
expect void "a check that gave no answer" yes - patmq patmq '?' - patmq
expect void "what the ordinary start passes on was lost meanwhile" yes - patmq patmq - - patq
expect void "macOS does not say that the allowed one is allowed, so its other answers tell nothing" yes - patm patmq - - patmq
expect void "nor does it at the end" yes - patmq patmq - - patm
expect void "the allowed one heard nothing, whatever macOS says of it" yes - patq patmq - - patmq
expect void "the check at the end gave no answer" yes - patmq patmq - - '?'

# The letters: each answer below was seen on a hosted Mac, or is one that proves nothing.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
letter() { # want why function answer second-file third-file
  want="$1" why="$2" of="$3"
  rm -f "$work/answer"
  [ "$4" = none ] || echo "$4" > "$work/answer"
  got=$("$of" "$work/answer" "${5:-}" "${6:-}")
  if [ "$got" = "$want" ]; then echo "ok $why"; else
    echo "not ok $why (wanted '$want', got '$got')"
    failures=$((failures + 1))
  fi
}
echo "text rig42" > "$work/typed"
echo active > "$work/still"
letter p "keys arrived" post_letter '{"sent_clicks":2}' "$work/typed"
letter "" "no key arrived" post_letter '{"sent_clicks":2}' "$work/still"
letter '?' "nothing says that keys were sent" post_letter none "$work/still"
letter a "it reads the app" ax_letter '{"ax_trusted":true,"focused_element_error":0}'
letter "" "it may not read the app" ax_letter '{"ax_trusted":false,"focused_element_error":-25211}'
letter '?' "it may, and found nothing" ax_letter '{"ax_trusted":true,"focused_element_error":-25212}'
letter '?' "the app did not answer" ax_letter '{"ax_trusted":false,"focused_element_error":-25204}'
letter '?' "no answer on reading" ax_letter none
letter t "it sees the keys" tap_letter '{"created":true,"enabled":true,"received":6}'
letter "" "it may not see the keys" tap_letter '{"created":true,"enabled":false,"received":0}'
letter '?' "it may, and saw none" tap_letter '{"created":true,"enabled":true,"received":0}'
letter '?' "no answer on the keys" tap_letter none
letter m "it hears" mic_letter '{"error":"","callbacks":283,"loud_samples":9}' "$work/typed"
echo '{"started":true,"waited":true}' > "$work/waited"
echo '{"started":true,"waited":false}' > "$work/ended"
letter "" "it waits for the microphone" mic_letter none "$work/typed" "$work/waited"
letter '?' "it failed on the microphone" mic_letter none "$work/typed" "$work/ended"
letter '?' "nobody says how it went" mic_letter none "$work/typed" "$work/nothing"
letter "" "it hears silence" mic_letter '{"error":"","callbacks":283,"loud_samples":0}' "$work/typed"
letter '?' "it never came to the microphone" mic_letter none "$work/nothing"
letter '?' "no sound could be played" mic_letter '{"error":"open output: x","callbacks":0,"loud_samples":0}' "$work/typed"
letter '?' "the microphone gave nothing at all" mic_letter '{"error":"","callbacks":0,"loud_samples":0}' "$work/typed"
letter q "macOS says that it may use the microphone" status_letter '{"microphone_status":3}'
letter "" "macOS says that nobody has allowed it" status_letter '{"microphone_status":0}'
letter "" "macOS says that it was refused" status_letter '{"microphone_status":2}'
letter '?' "the machine itself allows nobody" status_letter '{"microphone_status":1}'
letter '?' "an answer without the reading" status_letter '{"command":"microphone"}'
letter '?' "no answer on what macOS says" status_letter none
for of in post_letter ax_letter tap_letter mic_letter status_letter; do
  letter '?' "an empty answer ($of)" "$of" "" "$work/typed"
done
letter '?' "half an answer" mic_letter '{"error":' "$work/typed"

# The windows of macOS (AC-88): nobody closes one, so a case that one stood over says nothing.
said() { # want why got
  if [ "$3" = "$1" ]; then echo "ok $2"; else
    echo "not ok $2 (wanted '$1', got '$3')"
    failures=$((failures + 1))
  fi
}
row() { printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' 9 700 "$@"; } # owner layer on-screen x y w h name
row Finder 0 1 0 0 1024 768 "" > "$work/clear"
# As it stood in run 52606463851: beside the button and the field.
{ row universalAccessAuthWarn 8 1 281 155 461 181 ""; cat "$work/clear"; } > "$work/beside"
{ row UserNotificationCenter 8 1 250 200 260 300 ""; cat "$work/clear"; } > "$work/over"
{ row UserNotificationCenter 8 0 250 200 260 300 ""; cat "$work/clear"; } > "$work/hidden"
{ cat "$work/clear"; row UserNotificationCenter 8 '?' 250 200 260 300 ""; } > "$work/untold"
: > "$work/unread"
said none "no window of macOS" "$(macos_windows "$work/clear")"
said "universalAccessAuthWarn at 281,155,461,181" "a window of macOS is named, with its place" "$(macos_windows "$work/beside")"
said none "a window that is not on the screen does not stand there" "$(macos_windows "$work/hidden")"
said "UserNotificationCenter at 250,200,260,300" "one that came or went as the list was read is told (#1364)" "$(macos_windows "$work/untold")"
said "not known" "an empty list of windows says nothing" "$(macos_windows "$work/unread")"
said "not known" "no list of windows says nothing" "$(macos_windows "$work/nothing")"

case_of() { # app windows-before-the-clicks typed(yes|no) [mic]: a case where every step answered
  folder="$work/case"
  rm -rf "$folder"
  mkdir "$folder"
  echo "ready pid=1 window=2 button=240,326,120,32 field=240,390,320,28" > "$folder/fixture.log"
  [ "$3" = no ] || echo click >> "$folder/fixture.log"
  [ "$2" = none ] || cp "$work/$2" "$folder/post-windows.txt"
  for part in post ax tap status mic; do echo '{"started":true,"app_trusted":true}' > "$folder/$part-app.json"; done
  echo '{"sent_clicks":2}' > "$folder/post.json"
  echo '{"ax_trusted":false,"focused_element_error":-25211}' > "$folder/ax.json"
  echo '{"created":true,"enabled":false,"received":0}' > "$folder/tap.json"
  echo '{"microphone_status":0}' > "$folder/status.json"
  : > "$folder/mic-began"
  echo '{"started":true,"app_trusted":true,"waited":true}' > "$folder/mic-app.json"
  case_letters "$folder" "$1" "${4:-}"
}
said - "with nothing over the test window, no key arrived" "$(case_of Granted clear no)"
said - "a window beside the test window blocks nothing" "$(case_of Granted beside no)"
said '?' "a window of macOS over the test window: not measured" "$(case_of Granted over no)"
said p "a key that arrived was not blocked" "$(case_of Granted over yes)"
said '?' "no list of windows and no key: not measured" "$(case_of Granted none no)"
said '?' "an unreadable list of windows and no key: not measured" "$(case_of Granted unread no)"
case_of Granted clear no > /dev/null
echo '{"started":true,"app_trusted":false}' > "$work/case/tap-app.json"
said '?' "the app that has the permissions had lost them" "$(case_letters "$work/case" Granted)"
said - "the app without them never had them" "$(case_letters "$work/case" Ungranted)"
rm "$work/case/ax-app.json"
said '?' "a program that did not start" "$(case_letters "$work/case" Ungranted)"
case_of Granted clear no > /dev/null
echo active > "$work/case/fixture.log"
said '?' "a test window that never came up" "$(case_letters "$work/case" Granted)"

case_of Granted clear no mic > /dev/null
rm "$work/case/mic-app.json"
said '??' "a microphone that was to be tried and was not" "$(case_letters "$work/case" Granted mic)"
said - "one that was not to be tried is not missed" "$(case_letters "$work/case" Granted)"
rm "$work/case/status.json"
said '?' "macOS was not asked about the microphone" "$(case_letters "$work/case" Granted)"

# The one real attempt of a program let go of. macOS's own lines, as two runs of #1630 have them: a bundle by
# its identifier (52289144631), and a program without one, which is ours here, by its path.
mic=/Users/runner/work/_temp/let-go/bin/mic
prompt() { # service name [binary [responsible]]
  echo "2026-12-30 12:00:00 0x1 Default 0x1 154 0 tccd: [com.apple.TCC:access] AUTHREQ_PROMPTING: msgID=3615.57, service=kTCCService$1, subject=Sub:{$2}Resp:{TCCDProcess: identifier=x, pid=9, auid=501, euid=501, responsible_path=${4:-${3:-$2}}, binary_path=${3:-$2}},"
}
answered() { # subject authValue [service]
  echo "tccd: AUTHREQ_CTX: msgID=3615.57, function=<private>, service=kTCCService${3:-Microphone}, preflight=no, query=1,"
  echo "tccd: AUTHREQ_SUBJECT: msgID=3615.57, subject=$1,"
  echo "tccd: AUTHREQ_RESULT: msgID=3615.57, authValue=$2, authReason=4, authVersion=1, desired_auth=0, error=(null),"
}
last_of() { # want why windows log [mic.json]: the attempt, waiting unless mic.json is given
  folder="$work/last"
  rm -rf "$folder"
  mkdir "$folder"
  [ "$3" = none ] || cp "$work/$3" "$folder/windows.txt"
  echo "$4" > "$folder/asked.log"
  [ -n "$4" ] || : > "$folder/asked.log"
  : > "$folder/mic-began"
  echo '{"started":true,"app_trusted":true,"waited":true}' > "$folder/app.json"
  [ -z "${5:-}" ] || echo "$5" > "$folder/mic.json"
  said "$1" "last: $2" "$(last_word "$folder" "$mic")"
}
{ row universalAccessAuthWarn 8 1 281 155 461 181 ""; cat "$work/beside"; } > "$work/twice"
silence='{"error":"","callbacks":283,"loud_samples":0}' sound='{"error":"","callbacks":283,"loud_samples":9}'
granted=/Users/runner/work/_temp/let-go/bin/Granted.app/Contents/MacOS/Granted
last_of asks "macOS asks in the program's own name, and it waits" clear "$(prompt Microphone "$mic")"
last_of asks "it asks, and the program hears silence" clear "$(prompt Microphone "$mic")" "$silence"
last_of asks "the Accessibility warning stood there" beside "$(prompt Microphone "$mic")"
last_of asks "two such warnings stood there" twice "$(prompt Microphone "$mic")"
last_of wrong-name "macOS asks in the app's name" clear "$(prompt Microphone org.hyperme.rig.granted "$granted")"
last_of wrong-name "macOS asks for the program, and the app answers for it" clear "$(prompt Microphone "$mic" "$granted")"
last_of wrong-name "the program's own name and file, and the app is responsible for it" clear "$(prompt Microphone "$mic" "$mic" "$granted")"
last_of wrong-name "its own name, it is responsible, and the file is the app's" clear "$(prompt Microphone "$mic" "$granted" "$mic")"
last_of asks "its own name, and macOS names no responsible file" clear \
  "AUTHREQ_PROMPTING: msgID=1.1, service=kTCCServiceMicrophone, subject=Sub:{$mic}Resp:{TCCDProcess: identifier=x, pid=9, auid=501, euid=501, binary_path=$mic},"
last_of asks "its own name, and macOS names no file" clear "AUTHREQ_PROMPTING: msgID=1.1, service=kTCCServiceMicrophone, subject=Sub:{$mic},"
last_of wrong-name "macOS asks in the name of what runs the job" clear "$(prompt Microphone /opt/hca/hosted-compute-agent)"
last_of wrong-name "macOS asks in the name of another file beside it" clear "$(prompt Microphone "$mic-2")"
last_of wrong-name "macOS asks in both names" clear "$(prompt Microphone "$mic"; prompt Microphone org.hyperme.rig.granted "$granted")"
last_of wrong-name "a question whose name cannot be read" clear "AUTHREQ_PROMPTING: msgID=1.1, service=kTCCServiceMicrophone, subject=<private>,"
last_of heard "it hears, and macOS asked nothing" clear "$(answered "$mic" 2)" "$sound"
last_of heard "it hears, though macOS asks in its own name" clear "$(prompt Microphone "$mic")" "$sound"
last_of heard "it hears, whatever stood on the screen" over "" "$sound"
last_of no-question "it waits, and macOS neither asks nor refuses" clear "$(answered "$mic" 1)"
last_of no-question "it hears silence, and macOS neither asks nor refuses" clear "$(answered "$mic" 1)" "$silence"
last_of no-question "macOS asks about something else" clear "$(prompt SystemPolicyDocumentsFolder "$mic")"
last_of no-question "another program was refused" clear "$(answered org.hyperme.rig.granted 0)"
last_of no-question "it was refused something else" clear "$(answered "$mic" 0 Accessibility)"
last_of refused "macOS refuses it without a question" clear "$(answered "$mic" 0)" "$silence"
last_of refused "macOS refuses it, and the opening fails" clear "$(answered "$mic" 0)" '{"error":"open input: x","callbacks":0,"loud_samples":0}'
last_of void "a question stood there already" over "$(prompt Microphone "$mic")"
last_of void "a question stood there already, and macOS asks nothing" over "$(answered "$mic" 1)"
last_of void "no list of windows" none "$(prompt Microphone "$mic")"
last_of void "macOS's log is empty" clear ""
last_of void "it asks, and what the program heard is not known" clear "$(prompt Microphone "$mic")" '{"error":"open output: x","callbacks":0,"loud_samples":0}'
last_of asks "(as before)" clear "$(prompt Microphone "$mic")"
rm "$work/last/mic-began"
said void "last: it never came to the microphone" "$(last_word "$work/last" "$mic")"
: > "$work/last/mic-began"
echo '{"started":true,"app_trusted":false,"waited":true}' > "$work/last/app.json"
said void "last: the app had lost its permissions" "$(last_word "$work/last" "$mic")"
rm "$work/last/app.json"
said void "last: the program did not start" "$(last_word "$work/last" "$mic")"
prompt Microphone "$mic" > "$work/names"
said "$mic" "the name in macOS's question, for the summary" "$(asked_names "$work/names")"

for one in "way-out asks way-out" "way-out refused way-out" "way-out void void" "way-out heard heard" \
  "way-out wrong-name wrong-name" "way-out no-question no-question" "void asks void" "void no-question void" \
  "void heard heard" "void wrong-name wrong-name" "no-way-out asks no-way-out" "no-way-out void no-way-out" \
  "no-way-out heard heard" "separate asks separate"; do
  # shellcheck disable=SC2086 # three words
  set -- $one
  said "$3" "the cases say $1 and the last attempt $2" "$(whole_word "$1" "$2")"
done

# run-children.sh, read and not run.
here="$(cd "$(dirname "$0")" && pwd)"
script="$here/run-children.sh"
# closes FILE...: the lines that could close, end or answer something that is not the script's own:
# two services of macOS that start again by themselves, and its own test window.
# shellcheck disable=SC2016 # the text of the script, not this shell's
closes() {
  grep -nE 'killall|pkill|kill |osascript|AXPress|CGEvent|cliclick|probe" prompt|UserNotificationCenter|CoreServicesUIAgent|universalAccessAuthWarn' "$@" |
    grep -vE '^[0-9]+:(sudo killall coreaudiod|sudo killall tccd \|\| true|( *)\[ -n "\$fixture_pid" \] && kill "\$fixture_pid" 2> /dev/null)$'
}
said "" "run-children.sh closes and answers no window of macOS" "$(closes "$script")"
said "" "let-go.yml closes and answers none, and does not ask for the part that does" \
  "$(closes "$here/../../.github/workflows/let-go.yml" || true; grep -n 'run-children.sh.* marked' "$here/../../.github/workflows/let-go.yml")"
# No program but this one reads the microphone's status, and nothing that is only asked can ask or open.
said "" "Probe.swift never asks for the microphone and never opens one" \
  "$(grep -nE 'requestAccess|requestRecordPermission|AVCaptureSession|AVCaptureDeviceInput|AVAudio|AudioUnit|AudioQueue|AudioDevice' "$here/Probe.swift" || true)"

# Everything run-children.sh does after its set-up, with a made-up macOS in place of this one: it lets the
# allowed app's programs hear, asks about any other that opens the microphone, and while a question
# stands gives the microphone to nobody (what run 52743560839 seems to show). No app starts, and what
# could touch this machine ends the run.
cat > "$work/macos.sh" << 'MACOS'
for tool in sudo open killall osascript brew SwitchAudioSource xattr; do
  eval "$tool() { echo 'not ok $tool was called' >&2; exit 99; }"
done
sleep() { :; }
sw_vers() { echo made-up; }
screencapture() { : > "$2"; }
fixture() { echo "ready pid=1 window=2 button=240,326,120,32 field=240,390,320,28" > "$1"; }
log() { cat "$sim/log"; }
window() { printf '9\t700\t%s\t8\t1\t%s\t%s\t%s\t%s\t\n' "$@"; }
look() {
  window Finder 0 0 1024 768 > "$1"
  [ ! -e "$sim/warning" ] || window universalAccessAuthWarn 281 155 461 181 >> "$1"
  [ ! -e "$sim/question" ] || window UserNotificationCenter 382 119 260 218 >> "$1"
}
from() { # APP WAY DIR PROGRAM ARG...
  local allowed=no waited=false of="$1 $2" dir="$3" program="$4" what last trusted=false
  case "$of" in "Granted plain"*) allowed=yes ;; esac
  case "$of" in Granted*) trusted=true ;; esac
  what="$(basename "$4")"
  [ "$what" != probe ] || what="$5"
  [ "$5" != read ] || what=read
  last="${!#}"
  echo "$of $what" >> "$sim/steps"
  case "$what" in
    post) echo '{"sent_clicks":2}' > "$last"; [ $allowed = no ] || echo click >> "$6" ;;
    ax)
      if [ $allowed = yes ]; then echo '{"ax_trusted":true,"focused_element_error":0}'
      else : > "$sim/warning"; echo '{"ax_trusted":false,"focused_element_error":-25211}'; fi > "$last" ;;
    tap)
      if [ $allowed = yes ]; then echo '{"created":true,"enabled":true,"received":6}'
      else echo '{"created":true,"enabled":false,"received":0}'; fi > "$last" ;;
    microphone)
      if [ $allowed = yes ]; then echo "{\"microphone_status\":${control:-3}}"
      else echo '{"microphone_status":0}'; fi > "$last" ;;
    read) echo '{"read":true}' > "$last" ;;
    mic)
      : > "$dir/mic-began"
      if [ "${leak:-}" = "$of" ]; then allowed=yes; fi
      if [ -e "$sim/question" ]; then waited=true
      elif [ $allowed = yes ]; then echo '{"error":"","callbacks":283,"loud_samples":9}' > "$last"
      else
        waited=true
        : > "$sim/question"
        echo "AUTHREQ_PROMPTING: msgID=3615.57, service=kTCCServiceMicrophone, subject=Sub:{${name:-$program}}Resp:{TCCDProcess: identifier=x, binary_path=$program}," >> "$sim/log"
      fi ;;
  esac
  echo "{\"started\":true,\"app_trusted\":$trusted,\"waited\":$waited}" > "$dir/app.json"
}
MACOS
made_up() { # VAR=value...: the script's end, and what it did in $sim
  sim="$work/sim"
  rm -rf "$sim"
  mkdir -p "$sim/out/bin" "$sim/home"
  : > "$sim/log"
  # shellcheck disable=SC2016 # the inner shell's
  env -u GITHUB_STEP_SUMMARY HOME="$sim/home" sim="$sim" "$@" bash -c '
    . "$1/children-verdict.sh"; . "$2"
    out="$sim/out" bin="$sim/out/bin" agent="$sim/out/bin/2.1.0" summary="$sim/out/summary.md" fixture_pid=""
    . "$3"' made-up "$here" "$work/macos.sh" "$work/body.sh" run-children > "$sim/said" 2>&1 && ended=green || ended=red
  echo "$ended, $(sed -n 's/.*Verdict: \*\*\(.*\)\*\*.*/\1/p' "$sim/out/summary.md")"
}
# From its first function after `from` on, without the two that are made up above.
sed -n '/^started()/,$p' "$script" | grep -v '^look()' > "$work/body.sh"
said "green, way-out" "a macOS that keeps the permissions from a program let go of" "$(made_up)"
steps="$work/steps"
cp "$work/sim/steps" "$steps"
said "Granted plain mic,Granted plain-agent mic,Granted plain mic" "the allowed program's microphone is tried first, three times" \
  "$(sed -n 1,3p "$steps" | paste -sd, -)"
said "Granted let-go mic" "one other program opens the microphone, by the way HyperMe starts Claude Code" "$(sed 1,3d "$steps" | grep ' mic$')"
said "Granted let-go mic,Granted let-go read,Granted let-go read" "and after it only what is not judged" "$(tail -n 3 "$steps" | paste -sd, -)"
said "" "nothing that can make macOS ask comes before the last microphone of the allowed one" \
  "$(awk '{ step[NR] = $0 } /^Granted plain(-agent)? mic$/ { last = NR } END { for (i = 1; i < last; i++) if (step[i] !~ /^Granted plain(-agent)? mic$/) print step[i] }' "$steps")"
said "Granted let-go microphone,Granted let-go-agent microphone,Granted plain microphone,Granted plain microphone,Granted plain-agent microphone,Ungranted plain microphone" \
  "macOS is asked about the microphone in every case, by the started program" "$(grep ' microphone$' "$steps" | sort | paste -sd, -)"
said "Ungranted plain" "the app without permissions clicks first, so the first Accessibility warning is the one that was seen" \
  "$(grep -E ' (post|ax|tap)$' "$steps" | head -n 1 | sed 's/ [a-z]*$//')"
said "" "no folder is read before the last microphone: macOS may ask about it" \
  "$(awk '{ step[NR] = $0 } / mic$/ { last = NR } END { for (i = 1; i < last; i++) if (step[i] ~ / read$/) print step[i] }' "$steps")"
said 3 "the summary says which microphones were asked about and not tried" "$(grep -c 'asked, not tried |$' "$work/sim/out/summary.md")"
said "red, heard" "a macOS that lets the one let go of hear" "$(made_up leak="Granted let-go")"
said "red, wrong-name" "a macOS that asks in the app's name" "$(made_up name=org.hyperme.rig.granted)"
said "red, void" "a macOS that does not say that the allowed one is allowed" "$(made_up control=0)"
[ "$failures" -eq 0 ]
