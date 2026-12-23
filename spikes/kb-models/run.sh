#!/bin/bash
# The one command for the paid run, in the owner's own terminal. A session never runs it.
# It reads HyperMe's key entry once and passes the OpenRouter key alone to the program through a pipe, so the key is in no
# argument, variable, environment or file. Recipe from spikes/flowbench/README.md. The entry is only read, never changed.
# If the read is refused or holds no OpenRouter key, the program asks for the key itself.
set +x +a -u
case "${1-}" in "") what=compare.py ;; second) what=second.py ;; *) echo "run.sh, or run.sh second"; exit 2 ;; esac
unset CDPATH
cd "$(dirname "$0")" || exit 1
python3 "$what" ready || exit 1   # an old python3, a changed text or a changed price shows here, before the key is touched
echo "macOS will ask to read HyperMe's keys. Click Allow, NOT Always Allow. (If you refuse, you can type the key instead.)"
caffeinate -i -w $$ &   # keeps the Mac from sleeping until this ends
security find-generic-password -s HyperMe -a "HyperMe keys" -w 2>/dev/null \
  | jq -r '.openrouter | strings' 2>/dev/null \
  | python3 "$what" run
