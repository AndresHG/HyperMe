#!/bin/bash
# The one command for the paid run, in the owner's own terminal. A session never runs it.
# As it stands it refuses to start: its list has Claude, OpenAI's and Gemini, which never go through OpenRouter (owner, 24 December 2026).
# The program asks for the OpenRouter key and keeps it in memory only: it is in no argument, variable, environment or file.
# Nothing here reads the keychain. An earlier version read HyperMe's entry with macOS's key tool, and its prompt puts "Always Allow",
# which lets every program of this user read all of HyperMe's keys, beside "Allow". It was clicked by accident twice.
set +x +a -u
case "${1-}" in "") what=compare.py ;; second) what=second.py ;; *) echo "run.sh, or run.sh second"; exit 2 ;; esac
unset CDPATH
cd "$(dirname "$0")" || exit 1
python3 "$what" ready || exit 1   # an old python3, a changed text or a changed price shows here, before the key is touched
caffeinate -i -w $$ &   # keeps the Mac from sleeping until this ends
exec python3 "$what" run
