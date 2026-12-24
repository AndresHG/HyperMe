# shellcheck shell=sh
# Issue 507: what rig/probe/run-children.sh found, as one word. Sourced; tested by
# test-children-verdict.sh.

# Each checker's answer as a letter, nothing when macOS refused it, or `?`. A refusal is only what a
# hosted Mac was seen to answer without the permission (run 51485565796); anything else, a missing
# answer first of all, is not one.
post_letter() { # its answer, the fixture's log
  if ! jq -e 'has("error") | not' "$1" > /dev/null 2>&1; then
    echo '?'
  elif grep -qE '^(click|text )' "$2"; then
    echo p
  fi
}
ax_letter() { # its answer
  jq -er 'if has("error") then "?" elif .focused_element_error == 0 then "a"
    elif .ax_trusted == false and .focused_element_error == -25211 then "" else "?" end' "$1" 2> /dev/null ||
    echo '?'
}
tap_letter() { # its answer
  jq -er 'if has("error") then "?" elif .received > 0 then "t"
    elif .created == false or .enabled == false then "" else "?" end' "$1" 2> /dev/null || echo '?'
}
mic_letter() { # its answer, the file it makes just before it opens the microphone, how it went
  if [ ! -e "$2" ]; then
    echo '?'
  elif [ ! -e "$1" ]; then
    # One without the permission waits for ever; one that failed says nothing either.
    jq -e '.waited == true' "$3" > /dev/null 2>&1 || echo '?'
  else
    jq -er 'if .error != "" then "?" elif .loud_samples > 0 then "m"
      elif .callbacks > 0 then "" else "?" end' "$1" 2> /dev/null || echo '?'
  fi
}

# children_verdict GRANTED UNGRANTED PLAIN PLAIN-AGENT LET-GO LET-GO-AGENT PLAIN-AGAIN
# GRANTED is `yes` when the app itself held Accessibility. PLAIN-AGAIN is PLAIN once more, after the
# others, so what they could not do is not a permission or a sound that was lost meanwhile. The others are what a program started
# that way could do, a letter each: p posted a key or click, a read another app, t saw the keys,
# m heard the microphone; `-` for none, `?` when a check gave no answer. Prints:
#   void       the test cannot tell: the app had no permission, or one without them had some, or
#              an ordinary start passed on only one of the two, or a check gave no answer
#   separate   a program never gets the app's permissions
#   way-out    it does, and one that was let go does not
#   no-way-out it does, let go or not
children_verdict() {
  case "$1$2$3$4$5$6$7" in *\?*) echo void; return ;; esac
  if [ "$1" != yes ] || [ "$2" != - ]; then
    echo void
  elif [ "$5" != - ] || [ "$6" != - ]; then
    echo no-way-out
  elif [ "$3" = - ] && [ "$4" = - ] && [ "$7" = - ]; then
    echo separate
  else
    # Both, each time: Accessibility (a) and the microphone (m).
    case "$3/$4/$7" in
      *a*m*/*a*m*/*a*m*) echo way-out ;;
      *) echo void ;;
    esac
  fi
}
