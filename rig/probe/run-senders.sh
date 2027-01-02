#!/bin/bash
# Issue 507: what GitHub's Mac sends by itself, with nothing of HyperMe's and no agent on it: recorded once with
# macOS's own services as they are, and once with a few of them turned off (senders-lib.sh). It runs tcpdump as
# root and turns services off, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-senders.sh OUT
#
# It judges nothing. Its records are encrypted for the certificate in RECORDS_FOR, in OUT/public.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh" || exit 2
rig_hosted_guard run-senders.sh
# shellcheck source=rig/probe/claude-code-verdict.sh
. "$here/claude-code-verdict.sh"
# shellcheck source=rig/probe/record-lib.sh
. "$here/record-lib.sh"
# shellcheck source=rig/probe/senders-lib.sh
. "$here/senders-lib.sh"

out="${1:?usage: run-senders.sh OUT}"
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out"
trap 'looks_end; watch_ends' EXIT
sw_vers > "$out/mac.txt"
echo "image ${ImageOS:-?} ${ImageVersion:-?}" >> "$out/mac.txt"
senders
