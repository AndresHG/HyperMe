#!/bin/sh
# Spec 391, the Hyper spike: one short test copy with `HYPERME_HYPER_SPIKE`, which shows 90 s each of the empty bubble (Hyper hidden; the placeholder
# dot is gone since 4 December 2026), Hyper still, Hyper alive and Hyper listening (a voice level
# 30 times a second); see Hyper.swift, `HyperSpike`. Hyper is the bubble's 96 pt cell (D-15) unless
# HYPERME_HYPER_SIZE says otherwise; the report gives the size from the spike's log. The
# first phase measures Hyper built but hidden, not a bubble that never built Hyper.
# For each phase it measures, from 20 s to 80 s into it (60 s):
#   - the physical footprint (`footprint`) of the copy alone, and with the WebKit helpers new
#     since it started (as scripts/gate-391.sh);
#   - the CPU time (`ps`) of the copy alone, of the copy and its helpers, and of WindowServer,
#     where Core Animation draws (WindowServer also draws everything else on screen, so its
#     number is an upper bound that moves with whatever else is happening).
# The owner's installed HyperMe keeps running. The copy is stopped by its own pid.
#
#   CARGO_INCREMENTAL=0 cargo build --release -p hyperme-app --features custom-protocol,gate391
#   scripts/hyper-spike.sh [--out FILE] [path/to/hyperme]
#
# Local only, never in CI. It keeps a copy of the test copies' config ("HyperMe Dev") and puts
# it back at the end. Numbers only.
set -eu
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

out=""
app="target/release/hyperme"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2 ;;
    *) app="$1"; shift ;;
  esac
done
[ -x "$app" ] || { echo "No app at $app: build it with --features custom-protocol,gate391." >&2; exit 1; }
# The spike is compiled only into gate391 builds; a release build has no phases.
nm "$app" 2>/dev/null | grep -q HyperSpike ||
  { echo "$app has no Hyper spike: build it with --features custom-protocol,gate391." >&2; exit 1; }
# Signed with the local Team ID identity, so the copy reads the provider keys without a
# keychain dialog that would block its main thread (issue 522); otherwise one line says so.
# shellcheck source=scripts/signing.sh
. "$(dirname "$0")/signing.sh"
sign_test_binary "$app" || true
config="$HOME/Library/Application Support/HyperMe Dev/config.toml"

work=$(mktemp -d)
cp "$config" "$work/config.backup"
app_pid=""
# shellcheck disable=SC2329 # called by the trap below
cleanup() {
  [ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null
  cp "$work/config.backup" "$config"
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

webkit() { pgrep -f 'com.apple.WebKit' | sort; }
pids() { { echo "$app_pid"; pgrep -P "$app_pid" || true; webkit | comm -13 "$work/before" -; } | sort -u; }
kib() {
  footprint -p "$1" 2>/dev/null | awk '/Footprint:/ {
    v=$0; sub(/.*Footprint: /, "", v); split(v, a, " ");
    n=a[1]; u=a[2]; if (u=="MB") n*=1024; else if (u=="GB") n*=1048576; else if (u=="B") n/=1024;
    printf "%d", n; exit }'
}
mb() { echo "scale=1; $1 / 1024" | bc; }
mem_all() { t=0; for p in $(pids); do k=$(kib "$p"); t=$((t + ${k:-0})); done; mb "$t"; }
mem_app() { mb "$(kib "$app_pid")"; }
secs() { awk '{ n=split($1, a, ":"); s=0; for (i=1; i<=n; i++) s=s*60+a[i]; t+=s } END { printf "%.2f", t }'; }
cpu_all() { for p in $(pids); do ps -o time= -p "$p" 2>/dev/null; done | secs; }
cpu_app() { ps -o time= -p "$app_pid" | secs; }
ws=$(pgrep -x WindowServer | head -1)
cpu_ws() { ps -o time= -p "$ws" | secs; }
since() { echo $(( $(date +%s) - started )); }
until_s() { while [ "$(since)" -lt "$1" ]; do sleep 1; done; }

webkit > "$work/before"
env HYPERME_NO_WALKTHROUGH=1 HYPERME_HYPER_SPIKE="$work/spike.log" "$app" >/dev/null 2>&1 &
app_pid=$!
started=$(date +%s)
echo "spike: pid $app_pid" >&2
sleep 5
kill -0 "$app_pid" 2>/dev/null || { echo "spike: the copy stopped at launch." >&2; app_pid=""; exit 1; }

rows=""
k=0
for phase in "Empty bubble (Hyper hidden)" "Hyper, still" "Hyper, alive" "Hyper, listening (level 30 a second)"; do
  s=$((k * 90))
  until_s $((s + 20))
  a0=$(cpu_app); t0=$(cpu_all); w0=$(cpu_ws)
  until_s $((s + 80))
  a1=$(cpu_app); t1=$(cpu_all); w1=$(cpu_ws)
  share() { echo "scale=3; ($2 - $1) * 100 / 60" | bc; }
  rows="$rows| $phase | $(mem_app) MB | $(mem_all) MB | $(share "$a0" "$a1")% | $(share "$t0" "$t1")% | $(share "$w0" "$w1")% |
"
  echo "spike: $phase measured" >&2
  k=$((k + 1))
done
kill "$app_pid" 2>/dev/null || { echo "spike: the copy stopped before the end." >&2; app_pid=""; exit 1; }
wait "$app_pid" 2>/dev/null || true; app_pid=""

report="# Hyper spike (spec 391), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model), $(sysctl -n machdep.cpu.brand_string), macOS $(sw_vers -productVersion)
- Build: $(git rev-parse --short HEAD 2>/dev/null || echo unknown), release, \`HYPERME_HYPER_SPIKE\`
- Tool: \`scripts/hyper-spike.sh\` (\`footprint\`, \`ps\`); each phase measured from 20 s to 80 s into it
- Hyper's size: $(awk 'NR==1 && /^size-/ { sub(/^size-/, "", $1); print $1 " pt"; f=1 } END { if (!f) print "unknown" }' "$work/spike.log")
- Phases logged: $(tr '\n' ' ' < "$work/spike.log")

| Phase (60 s) | Footprint, app | Footprint, app and new WebKit helpers | CPU, app | CPU, app and helpers | CPU, WindowServer |
| --- | --- | --- | --- | --- | --- |
$rows
CPU is a share of one core over the 60 s. WindowServer draws the whole screen, so its share moves
with everything else on it and is an upper bound for what Hyper adds there.
"
printf '%s' "$report"
[ -n "$out" ] && printf '%s' "$report" > "$out"
exit 0
