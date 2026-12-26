#!/bin/bash
# #1493, a throwaway probe: rig/probe/Hotkey.swift against the live fixture, on a GitHub-hosted Mac.
#
#   rig/probe/run-hotkey.sh OUT
#
# Each line of OUT/table.tsv is one press: who held ⌥Space, the press, and what each side saw. It
# is red when a control did not behave (without a hotkey the space must reach the fixture), a reading is
# missing, one press would act twice or not at all in HyperMe, or the space reached the fixture while
# HyperMe held the key; the rest is for a person to read.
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
# As live.yml: a click on the wallpaper must not push every window away.
defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false
killall WindowManager 2> /dev/null || true
sleep 2
"$bin/fixture" "$flog" "$ctl" &
fixture=$!
pids=""
trap 'kill $fixture $pids 2> /dev/null' EXIT
for _ in $(seq 100); do grep -q '^ready ' "$flog" 2> /dev/null && break; sleep 0.2; done
grep '^ready ' "$flog" || { echo "the fixture did not start"; exit 1; }
fx() { echo "$*" >> "$ctl"; sleep 0.3; }
centre() { sed -n "s/^ready .* $1=\\([0-9-]*\\),\\([0-9-]*\\),\\([0-9]*\\),\\([0-9]*\\).*/\\1 \\2 \\3 \\4/p" "$flog" | awk '{ print int($1 + $3 / 2), int($2 + $4 / 2) }'; }

# holder <name> <how> [tap|slow]: starts one and waits for it.
holder() {
  "$bin/hotkey" hold "$2" "$out/logs/$1.log" ${3:-} &
  pids="$pids $!"
  for _ in $(seq 200); do grep -q ' ready$' "$out/logs/$1.log" 2> /dev/null && return; sleep 0.1; done
  echo "$1 did not start"; bad=1
}
stop_holders() { for p in $pids; do kill "$p" 2> /dev/null; wait "$p" 2> /dev/null; done; pids=""; sleep 0.5; }
lines() { wc -l < "$1" | tr -d ' '; }
# apart <log> <from line>: the most microseconds between the two times of one press, the nth `pressed`
# against the nth first press the tap saw; `-` where only one of them saw it.
apart() {
  tail -n +$(($2 + 1)) "$1" | awk '{ s = $0; sub(/.*stamp=/, "", s); sub(/ .*/, "", s) }
    / pressed / { p[++np] = s } / tap-down repeat=0 chord=1/ { t[++nt] = s }
    END { n = np < nt ? np : nt; if (!n) { print "-"; exit }
      for (i = 1; i <= n; i++) { d = p[i] - t[i]; if (d < 0) d = -d; if (d > m) m = d }; print m + 0 }'
}
new() { tail -n +$(($2 + 1)) "$1" | grep -c "$3"; }

printf 'case\tpress\tfield\tround\tfixture_downs\tlength_before\tlength_after\tours_pressed\tours_released\ttap_downs\ttap_repeats\tother_pressed\tpressed_secure\ttap_ups\tus_apart\ttap_chord\n' > "$table"
# press <case> <variant> <text|secure> <rounds>: `ours` is HyperMe's stand-in, `other` another app.
press() {
  local n f o t before after tag ours="$out/logs/$1-ours.log" other="$out/logs/$1-other.log"
  touch "$other"
  for ((n = 1; n <= $4; n++)); do
    fx raise
    # shellcheck disable=SC2046 # two numbers
    "$bin/gesture" click $(centre "$([ "$3" = secure ] && echo secure || echo field)")
    fx "focus $3"
    if [ "$3" = text ]; then fx clear; fi
    "$bin/gesture" type aaa hid # in the secure field it replaces the text and leaves the caret at its end
    tag="$1-$2-$3-$n"
    fx "state $tag-before"; f=$(lines "$flog"); o=$(lines "$ours"); t=$(lines "$other")
    if [ "$2" = gesture ]; then "$bin/gesture" key option_space hid; else "$bin/hotkey" post "$2"; fi
    sleep 0.7
    fx "state $tag-after"
    before=$(sed -n "s/^state $tag-before .* $3=\\([0-9]*\\).*/\\1/p" "$flog" | head -1)
    after=$(sed -n "s/^state $tag-after .* $3=\\([0-9]*\\).*/\\1/p" "$flog" | head -1)
    if ! grep -q "^state $tag-after active=1 key=1 .* responder=$3 " "$flog"; then echo "$tag: the fixture was not key with the $3 field"; bad=1; fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$n" "$(new "$flog" "$f" '^keydown code=49$')" "${before:-?}" "${after:-?}" \
      "$(new "$ours" "$o" ' pressed ')" "$(new "$ours" "$o" ' released ')" "$(new "$ours" "$o" ' tap-down ')" "$(new "$ours" "$o" ' tap-down repeat=1')" "$(new "$other" "$t" ' pressed ')" "$(new "$ours" "$o" ' pressed secure=1 ')" "$(new "$ours" "$o" ' tap-up ')" "$(apart "$ours" "$o")" "$(new "$ours" "$o" ' tap-down repeat=0 chord=1 ')" >> "$table"
  done
}

# The control: no hotkey, as HyperMe is today.
holder today-ours none tap
for v in gesture flag option repeat early fn caps shift plain; do press today "$v" text 3; done
press today option secure 3
stop_holders
# The design: a shared registration beside the listener.
holder shared-ours shared tap
for v in gesture flag option; do press shared "$v" text 10; done
for v in repeat early fn caps shift; do press shared "$v" text 5; done
for v in gesture option plain; do press shared "$v" secure 5; done
press shared plain text 5 # the tap still hears after the password field
stop_holders
# The same with the main thread late: the two times of a press must still be the same (HyperMe counts
# two reports within 200 ms as one press).
holder late-ours shared slow
press late option text 10; press late gesture text 5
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

for l in "$out"/logs/*-ours.log "$out"/logs/*-other.log; do
  sed -nE "s/^[0-9]+ (registered.*|tap made.*|tap-disabled.*)/$(basename "$l" .log): \\1/p" "$l"
done | tee "$out/registrations.txt"
for c in shared late two after; do
  grep -q 'registered how=shared status=0 handler=0$' "$out/logs/$c-ours.log" || { echo "$c-ours: not registered"; bad=1; }
done
grep -q 'how=shared status=0 handler=0$' "$out/logs/two-other.log" || { echo "two-other: not registered"; bad=1; }
grep -q 'how=exclusive status=0 handler=0$' "$out/logs/before-other.log" || { echo "before-other: not registered"; bad=1; }
# The status of before-ours and after-other is a result, not a fault. With after-other refused, the
# `after` rows are the shared case again.
for l in "$out"/logs/*-ours.log; do grep -q ' tap made=1$' "$l" || { echo "$l: no tap"; bad=1; }; done
awk -F '\t' 'NR == 1 { next }
  { want = $2 == "early" ? 26 : ($2 == "repeat" ? 21 : 1) }
  $6 == "?" || $7 == "?" { print "not read: " $0; n++; next }
  $6 < 3 { print "the field was not prepared: " $0; n++ }
  $2 == "fn" && $1 == "today" && ($5 < want || $7 <= $6) { print "to read, fn alone types nothing here: " $0; next }
  ($1 == "today" || $1 == "ended") && ($5 < want || $7 <= $6) { print "control, fixture: " $0; n++ }
  ($1 == "today" || $1 == "ended") && $3 == "text" && $10 < want { print "control, tap: " $0; n++ }
  $1 == "shared" && $2 == "plain" && $3 == "text" && ($10 < 1 || $5 < 1) { print "control, after the password field: " $0; n++ }
  # All but `today` and `ended` are HyperMe as designed, alone or with another app on the chord. A press is told
  # of once by the hotkey at most, by one of the two at least, and by both at the same time (HyperMe allows
  # 200 ms; from 100 it is only said). ⇧⌥Space and a plain space are not the chord.
  $1 != "today" && $1 != "ended" {
    own = $2 == "gesture" || $2 == "flag" || $2 == "option" || $2 == "repeat" || $2 == "early" || $2 == "caps"
    if (($2 == "shift" || $2 == "plain") && $8 + $16 > 0) { print "another key was taken for the chord: " $0; n++ }
    # Where our registration is alone, macOS keeps the space from the app in front.
    if (own && ($1 == "shared" || $1 == "late") && ($5 > 0 || $7 != $6)) { print "the space reached the fixture: " $0; n++ }
    if ($8 > 1) { print "the hotkey told of one press more than once: " $0; n++ }
    if (own && $8 + $16 < 1) { print "nobody heard the press: " $0; n++ }
    if ($15 != "-" && $15 >= 200000) { print "the two times of one press differ: " $0; n++ }
    else if ($15 != "-" && $15 > 100000) print "to read, over 100 ms apart: " $0
  }
  END { exit (n > 0) }' "$table" || bad=1
column -t -s "$(printf '\t')" "$table"
{ echo '```'; cat "$out/registrations.txt"; column -t -s "$(printf '\t')" "$table"; echo '```'; } >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
exit "$bad"
