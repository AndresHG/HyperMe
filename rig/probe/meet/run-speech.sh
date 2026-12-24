#!/bin/bash
# Spec 1293, slice 0, tasks 0.6 and 0.7, from files (speech.py says how). Runs after run-meet.sh,
# which installs Apple's two models. Only on a GitHub-hosted Mac runner (rig/probe/guard.sh).
#
#   rig/probe/meet/run-speech.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh"
rig_hosted_guard run-speech.sh
out="$(cd "${1:?usage: run-speech.sh OUT}" && pwd)"
bin="$out/bin"
swiftc -O -swift-version 5 -parse-as-library -target arm64-apple-macosx26.0 \
  "$here/../../../spikes/localmeet/apple/live.swift" -o "$bin/applelive" || exit 1
{ echo; python3 "$here/speech.py" "$bin/meet" "$bin/applelive" "$out"; } | tee -a "$out/summary.md"
