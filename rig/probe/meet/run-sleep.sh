#!/bin/bash
# Issue 1630: whether a GitHub-hosted Mac runner can really sleep and wake. Started by
# .github/workflows/rig-probe.yml, in a job of its own, since the sleep may cut the runner off: then
# that is the answer. Never on a person's Mac: it would put it to sleep (rig/probe/guard.sh).
#
#   rig/probe/meet/run-sleep.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh" || exit 2
rig_hosted_guard run-sleep.sh

out="${1:?usage: run-sleep.sh OUT}"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
{ sw_vers; sysctl -n hw.model; pmset -g cap; pmset -g; } 2>&1 | tee "$out/power.txt"
swiftc -O -swift-version 5 "$here/Leave.swift" -o "$out/bin/leave" || exit 1
"$out/bin/leave" 150 > "$out/leave.jsonl" 2>&1 &
leaving=$!
sleep 5
echo "== wakes by itself after 60 s, then sleeps now"
sudo pmset relative wake 60 2>&1 | tee "$out/wake.txt"
sudo pmset sleepnow 2>&1 | tee "$out/sleepnow.txt"
wait "$leaving"
pmset -g log | grep -E "Entering Sleep|Wake from|Sleep  |Wake  " | tail -n 20 | tee "$out/pmset-log.txt"
{
  echo "## A real sleep (issue 1630)"
  echo
  echo "- told to sleep: $(tr '\n' ' ' < "$out/sleepnow.txt")"
  echo "- will_sleep heard: $(grep -c '"ev":"will_sleep"' "$out/leave.jsonl"), did_wake heard: $(grep -c '"ev":"did_wake"' "$out/leave.jsonl")"
  echo "- slept for: $(jq -s -r '[.[] | select(.up) | .all - .up] | (max - min) * 10 | round / 10' "$out/leave.jsonl") s"
} | tee "$out/summary.md"
