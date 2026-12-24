# shellcheck shell=sh
# Issue 507: what rig/probe/run-children.sh found, as one word. Sourced; tested by
# test-children-verdict.sh.

# children_verdict GRANTED UNGRANTED PLAIN PLAIN-AGENT LET-GO LET-GO-AGENT
# GRANTED is `yes` when the app itself held Accessibility. The others are what a program started
# that way could do, a letter each: p posted a key or click, a read another app, t saw the keys,
# m heard the microphone; `-` for none, `?` when a check gave no answer. Prints:
#   void       the test cannot tell: the app had no permission, or one without them had some, or
#              an ordinary start passed on only one of the two, or a check gave no answer
#   separate   a program never gets the app's permissions
#   way-out    it does, and one that was let go does not
#   no-way-out it does, let go or not
children_verdict() {
  case "$1$2$3$4$5$6" in *\?*) echo void; return ;; esac
  if [ "$1" != yes ] || [ "$2" != - ]; then
    echo void
  elif [ "$5" != - ] || [ "$6" != - ]; then
    echo no-way-out
  elif [ "$3" = - ] && [ "$4" = - ]; then
    echo separate
  else
    # Both, both times: Accessibility (a) and the microphone (m).
    case "$3/$4" in
      *a*m*/*a*m*) echo way-out ;;
      *) echo void ;;
    esac
  fi
}
