#!/usr/bin/env bash
# Offline checks of scripts/pill-spike.sh and the gate under it (spec 1364, slice 0): a stand-in
# named hyperme that only waits, in a home folder of its own. No app, no window, no build.
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
t=$(cd "$(mktemp -d)" && pwd -P)
export HOME="$t/home"
dev="$HOME/Library/Application Support/HyperMe Dev"
mkdir -p "$dev" "$t/bin" "$t/other"
printf '[dictation]\nsounds = true\n' > "$dev/config.toml"
cp "$dev/config.toml" "$t/before"
# The stand-in is the system's caffeinate by another name: with no arguments it only waits.
ln -s /usr/bin/caffeinate "$t/bin/hyperme"
# Nothing here may sign, or ask the keychain.
mkdir "$t/stub"
for tool in codesign security; do printf '#!/bin/sh\nexit 1\n' > "$t/stub/$tool"; chmod +x "$t/stub/$tool"; done
export PATH="$t/stub:$PATH"
ln -s /usr/bin/caffeinate "$t/other/hyperme"
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok $1"; else echo "not ok $1: want '$2', got '$3'"; fail=1; fi; }
copies() { ps -Ao pid=,comm= | awk -v a="$t/bin/hyperme" '$2 == a { print $1 }'; }
# until <what must become empty>
gone() { for _ in $(seq 80); do [ -z "$(copies)" ] && cmp -s "$dev/config.toml" "$t/before" && { echo yes; return; }; sleep 0.1; done; echo no; }
up() { for _ in $(seq 80); do [ -n "$(copies)" ] && { echo yes; return; }; sleep 0.1; done; echo no; }
gate() { sh "$root/scripts/gate-391.sh" --only taps --pill child --raw "$t/raw" "$t/bin/hyperme" >"$t/out" 2>&1 9>&- & pid=$!; }

"$t/other/hyperme" & other=$!
gate; wait "$pid"; check "refuses beside another test copy" 1 $?
check "and says so" 1 "$(grep -c "Another test copy runs (pid $other" "$t/out")"
kill "$other"; wait "$other" 2>/dev/null

tail -f "$dev/config.toml" >/dev/null & other=$!
gate; wait "$pid"; check "refuses when the folder is in use" 1 $?
check "and says so too" 1 "$(grep -c "is in use (pid $other" "$t/out")"
kill "$other"; wait "$other" 2>/dev/null
check "nothing was started" "" "$(copies)"

for how in TERM KILL; do
  gate; check "$how: the copy runs" yes "$(up)"
  check "$how: its config is the run's" 1 "$(grep -c 'sounds = false' "$dev/config.toml")"
  kill -"$how" "$pid"; wait "$pid" 2>/dev/null
  check "$how of the gate: no copy left, config back" yes "$(gone)"
done

# The whole run, killed with -9. The screen check is answered yes: nothing is drawn here.
sed 's/^lit() {$/lit() { return 0; }\nreally_lit() {/' "$root/scripts/pill-spike.sh" > "$t/pill-spike.sh"
sed -i.bak "s|^here=.*|here='$root/scripts'|" "$t/pill-spike.sh"
sh "$t/pill-spike.sh" --out "$t/numbers" --part time "$t/bin/hyperme" >/dev/null 2>&1 & pid=$!
check "the run starts its copy" yes "$(up)"
kill -KILL "$pid"; wait "$pid" 2>/dev/null
check "KILL of the run: no copy left, config back" yes "$(gone)"
sleep 1.5
check "and no next one" "" "$(copies)"
rm -rf "$t"
exit "$fail"
