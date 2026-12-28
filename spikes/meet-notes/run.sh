#!/bin/bash
# The one command for the paid part of the notes study (spec 1293, 7.1), in the owner's own terminal. A session never runs the real one.
#   run.sh        the real one: shows what it sends and costs, waits for "yes", then asks for the three keys
#   run.sh dry    the same against a stand-in on this Mac: no key, no money
#   run.sh report the numbers of what there is
# The keys are typed into the program and stay in its memory: in no argument, variable, file or keychain.
set +x +a -u
unset CDPATH PYTHONPATH PYTHONHOME PYTHONSTARTUP SSLKEYLOGFILE
cd "$(dirname "$0")" || exit 1
what=${1-run}
[ "$what" = run ] && caffeinate -i -w $$ &   # keeps the Mac from sleeping until this ends
exec python3 -B paid.py "$what"
