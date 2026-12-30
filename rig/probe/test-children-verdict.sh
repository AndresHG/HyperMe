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
expect way-out "it gets them, and one let go does not" yes - patm patm - - patm
expect void "an ordinary start passes on the microphone only" yes - patm m - - patm
expect void "only the one behind the agent gets them" yes - - patm - - -
expect no-way-out "one let go still hears" yes - patm patm m - patm
expect no-way-out "one behind an agent let go still reads" yes - patm patm - a patm
expect separate "it never gets them" yes - - - - - -
expect void "the app held none, so nothing could be passed on" no - - - - - -
expect void "a program of an app without them has some" yes pa patm patm - - patm
expect void "a check that gave no answer" yes - patm patm '?' - patm
expect void "what the ordinary start passes on was lost meanwhile" yes - patm patm - - pat
expect void "the check at the end gave no answer" yes - patm patm - - '?'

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
for of in post_letter ax_letter tap_letter mic_letter; do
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
: > "$work/unread"
said none "no window of macOS" "$(macos_windows "$work/clear")"
said "universalAccessAuthWarn at 281,155,461,181" "a window of macOS is named, with its place" "$(macos_windows "$work/beside")"
said none "a window that is not on the screen does not stand there" "$(macos_windows "$work/hidden")"
said "not known" "an empty list of windows says nothing" "$(macos_windows "$work/unread")"
said "not known" "no list of windows says nothing" "$(macos_windows "$work/nothing")"

case_of() { # app windows-before-the-clicks typed(yes|no): a case where every step answered
  folder="$work/case"
  rm -rf "$folder"
  mkdir "$folder"
  echo "ready pid=1 window=2 button=240,326,120,32 field=240,390,320,28" > "$folder/fixture.log"
  [ "$3" = no ] || echo click >> "$folder/fixture.log"
  [ "$2" = none ] || cp "$work/$2" "$folder/post-windows.txt"
  for part in post ax tap mic; do echo '{"started":true,"app_trusted":true}' > "$folder/$part-app.json"; done
  echo '{"sent_clicks":2}' > "$folder/post.json"
  echo '{"ax_trusted":false,"focused_element_error":-25211}' > "$folder/ax.json"
  echo '{"created":true,"enabled":false,"received":0}' > "$folder/tap.json"
  : > "$folder/mic-began"
  echo '{"started":true,"app_trusted":true,"waited":true}' > "$folder/mic-app.json"
  case_letters "$folder" "$1"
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
# The microphone's questions stay on the screen, so no click of any case comes after the first.
order=$(
  eval "$(sed -n '/^every_case()/,/^}/p' "$script")"
  # shellcheck disable=SC2329 # every_case calls them
  begin_case() { printf 'begin '; }
  # shellcheck disable=SC2329
  step() { printf '%s ' "$4"; }
  every_case "Granted plain" "Granted plain again" 2>&1
)
said "begin post ax tap begin post ax tap mic mic " "the microphone comes after every click and key" "$order"
[ "$failures" -eq 0 ]
