#!/bin/bash
# #1493, a throwaway probe: rig/probe/Hotkey.swift against the live fixture, on a GitHub-hosted Mac.
#
#   rig/probe/run-hotkey.sh OUT
#
# Each line of OUT/table.tsv is one press: who held ⌥Space, the press, and what each side saw. It
# judges nothing; it is red when a control did not behave (without a hotkey the space must reach the
# fixture) or a reading is missing.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh"
rig_hosted_guard run-hotkey.sh
out="${1:?usage: run-hotkey.sh OUT}"
mkdir -p "$out/logs"
out="$(cd "$out" && pwd)"
bin="$(mktemp -d)"
sw_vers | tee "$out/runner.txt"
swiftc -O "$here/Hotkey.swift" -o "$bin/hotkey" || exit 1
swiftc -O "$here/../fixture/Fixture.swift" -o "$bin/fixture" || exit 1
swiftc -O "$here/../fixture/Gesture.swift" -o "$bin/gesture" || exit 1

flog="$out/logs/fixture.log"; ctl="$out/logs/fixture.ctl"; table="$out/table.tsv"; bad=0
"$bin/fixture" "$flog" "$ctl" &
fixture=$!
pids=""
trap 'kill $fixture $pids 2> /dev/null' EXIT
for _ in $(seq 50); do grep -q '^ready ' "$flog" 2> /dev/null && break; sleep 0.2; done
grep '^ready ' "$flog" || { echo "the fixture did not start"; exit 1; }
fx() { echo "$*" >> "$ctl"; sleep 0.3; }
centre() { sed -n "s/^ready .* $1=\\([0-9-]*\\),\\([0-9-]*\\),\\([0-9]*\\),\\([0-9]*\\).*/\\1 \\2 \\3 \\4/p" "$flog" | awk '{ print int($1 + $3 / 2), int($2 + $4 / 2) }'; }

# holder <name> <how> [tap]: starts one and waits for it.
holder() {
  "$bin/hotkey" hold "$2" "$out/logs/$1.log" ${3:-} &
  pids="$pids $!"
  for _ in $(seq 50); do grep -q ' ready$' "$out/logs/$1.log" 2> /dev/null && return; sleep 0.1; done
  echo "$1 did not start"; bad=1
}
stop_holders() { for p in $pids; do kill "$p" 2> /dev/null; wait "$p" 2> /dev/null; done; pids=""; sleep 0.5; }
lines() { wc -l < "$1" | tr -d ' '; }
new() { tail -n +$(($2 + 1)) "$1" | grep -c "$3"; }

printf 'case\tpress\tfield\tround\tfixture_downs\tlength_before\tlength_after\tours_pressed\tours_released\ttap_downs\ttap_repeats\tother_pressed\n' > "$table"
# press <case> <variant> <text|secure> <rounds>: `ours` is HyperMe's stand-in, `other` another app.
press() {
  local n f o t before after tag ours="$out/logs/$1-ours.log" other="$out/logs/$1-other.log"
  touch "$other"
  for ((n = 1; n <= $4; n++)); do
    # shellcheck disable=SC2046 # two numbers
    "$bin/gesture" click $(centre "$([ "$3" = secure ] && echo secure || echo field)")
    fx "focus $3"
    if [ "$3" = text ]; then fx clear; "$bin/gesture" type aaa hid; fi
    tag="$1-$2-$3-$n"
    fx "state $tag-before"; f=$(lines "$flog"); o=$(lines "$ours"); t=$(lines "$other")
    if [ "$2" = gesture ]; then "$bin/gesture" key option_space hid; else "$bin/hotkey" post "$2"; fi
    sleep 0.7
    fx "state $tag-after"
    before=$(sed -n "s/^state $tag-before .* $3=\\([0-9]*\\).*/\\1/p" "$flog" | head -1)
    after=$(sed -n "s/^state $tag-after .* $3=\\([0-9]*\\).*/\\1/p" "$flog" | head -1)
    if ! grep -q "^state $tag-after active=1 key=1 .* responder=$3 " "$flog"; then echo "$tag: the fixture was not key with the $3 field"; bad=1; fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$n" "$(new "$flog" "$f" '^keydown code=49$')" "${before:-?}" "${after:-?}" \
      "$(new "$ours" "$o" ' pressed$')" "$(new "$ours" "$o" ' released$')" "$(new "$ours" "$o" ' tap-down ')" "$(new "$ours" "$o" ' tap-down repeat=1')" "$(new "$other" "$t" ' pressed$')" >> "$table"
  done
}

# The control: no hotkey, as HyperMe is today.
holder today-ours none tap
for v in gesture option repeat fn plain; do press today "$v" text 3; done
press today option secure 3
stop_holders
# The design: a shared registration beside the listener.
holder shared-ours shared tap
for v in gesture option; do press shared "$v" text 10; done
for v in repeat early fn caps shift plain; do press shared "$v" text 5; done
for v in gesture option plain; do press shared "$v" secure 5; done
stop_holders
# Another app with the same chord, shared; then exclusive, started before ours and after it.
holder two-other shared; holder two-ours shared tap
press two option text 5; stop_holders
holder before-other exclusive; holder before-ours shared tap
press before option text 5; stop_holders
holder after-ours shared tap; holder after-other exclusive
press after option text 5; stop_holders
# Ended, the key is the app's again.
holder ended-ours none tap
press ended option text 3; stop_holders

grep -h 'registered\|tap made\|tap-disabled' "$out"/logs/*.log | sort | uniq -c > "$out/registrations.txt"
for l in "$out"/logs/*-ours.log "$out"/logs/*-other.log; do sed -n "s/^[0-9]* \\(registered.*\\|tap made.*\\)/$(basename "$l" .log): \\1/p" "$l"; done | tee -a "$out/registrations.txt"
awk -F '\t' 'NR > 1 && $1 == "today" && $3 == "text" && $5 < 1 { print "control: " $2 " round " $4 " did not reach the fixture"; n++ }
  NR > 1 && ($6 == "?" || $7 == "?") { print "not read: " $0; n++ } END { exit n > 0 }' "$table" || bad=1
column -t -s "$(printf '\t')" "$table"
{ echo '```'; cat "$out/registrations.txt"; column -t -s "$(printf '\t')" "$table"; echo '```'; } >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
exit "$bad"
