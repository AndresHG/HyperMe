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
[ "$failures" -eq 0 ]
