#!/bin/bash
# Tests senders-lib.sh and run-senders.sh (issue 507). The costly mistakes: a service turned off on a person's Mac,
# and a record that anyone can read. Nothing of macOS is asked or changed here: what would is a function below.
#
#   bash rig/probe/test-senders.sh
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/claude-code-verdict.sh
. "$here/claude-code-verdict.sh"
# shellcheck source=rig/probe/record-lib.sh
. "$here/record-lib.sh"
# shellcheck source=rig/probe/senders-lib.sh
. "$here/senders-lib.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
expect() { # want why command...
  local want="$1" why="$2" got
  shift 2
  got="$("$@" 2>&1)"
  if [ "$got" = "$want" ]; then echo "ok $why"; else echo "not ok $why (wanted $want, got $got)"; failures=$((failures + 1)); fi
}

# With GitHub's variables and another user, as on a person's Mac, it stops before it makes its folder.
refuses() {
  env -i GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26 PATH="$PATH" bash "$here/run-senders.sh" "$work/none" > "$work/said" 2>&1
  echo "$? $(cut -c1-8 "$work/said") $(ls "$work/none" 2> /dev/null)"
}
if [ "$(id -un)" = runner ]; then echo "ok (not asked as the user runner)"; else expect "2 REFUSED: " "it refuses another machine" refuses; fi
expect "" "it has no Claude Code and no key" grep -niE 'claude\.ai|api_key|/claude"|secrets\.|security ' "$here/run-senders.sh" "$here/senders-lib.sh"

# The whole of it with stand-ins that say what they were asked. A service is there until it is turned off.
out="$work/out"
asked="$work/asked"
off="$work/off"
stays=""
# shellcheck disable=SC2329,SC2032 # senders-lib.sh calls them, with sudo too, which is one of them
{
  sudo() { case "$1" in sh | kill) command true ;; *) "$@" ;; esac; }
  launchctl() {
    case "$1" in
      print) printf 'a = b\n\tstate = running\n\tstate = other\n'; [ "$2" = "$stays" ] || ! grep -qxF "$2" "$off" ;;
      bootout) echo "launchctl says something"; echo "$2" >> "$off"; echo "$*" >> "$asked" ;;
      *) echo "launchctl says something"; echo "$*" >> "$asked" ;;
    esac
  }
  killall() { echo "killall $*" >> "$asked"; }
  notifyutil() { echo "notifyutil $*" >> "$asked"; }
  sleep() { SECONDS=$((SECONDS + $1)); }
  ps() { echo "  7     1     7 Thu Jan  1 12:00:00 2026     /t/one of two"; echo "  8     1     8 Thu Jan  1 12:00:00 2026     (gone)"; }
  dwarfdump() { echo "UUID: 0-0 (arm64e) $2"; }
  looks_start() { echo "looks start" >> "$asked"; echo '12:00:00 7 1 7 Thu-Jan-1-12:00:00-2026 /t/one of two
12:00:00 8 1 8 Thu-Jan-1-12:00:00-2026 (gone)
12:00:01 9 1 9 Thu-Jan-1-12:00:00-2026 /t/one of two' > "$out/programs.txt"; looks=""; }
  looks_end() { echo "looks end" >> "$asked"; }
  record_starts() { echo "record $*" >> "$asked"; echo packets > "$out/$1.txt"; echo lost > "$out/$1-errors.txt"; }
  watch_ends() { echo "record ends" >> "$asked"; echo "$SECONDS" >> "$work/seconds"; }
  encrypted() { cp "$1" "$2"; } # its own test is with the certificate
}
# shellcheck disable=SC2329
long() { sed -n 1,2p "$work/seconds" | xargs | awk 'NF == 2 && $1 >= 185 && $1 <= 187 && $2 >= 185 && $2 <= 187 { print "yes" }'; } # the clock goes on too
all() { rm -rf "$out" "$asked" "$off"; mkdir "$out"; : > "$asked"; : > "$off"; senders > "$work/said" 2>&1; echo "$?"; }
expect 0 "it ends well" all
me="gui/$(id -u)"
asked_in() { # the half
  echo "record $1  INPSDFU"
  echo "killall -HUP mDNSResponder"
  for service in "${all_of_them[@]}"; do printf '%s\n' "killall -HUP mDNSResponder" "kickstart -k $service"; done
  printf '%s\n' "killall -HUP mDNSResponder" "notifyutil -p com.apple.dataaccess.checkHolidayCalendarAccount" "killall -HUP mDNSResponder" "record ends"
}
all_of_them=("$me/com.apple.dataaccess.dataaccessd" "$me/com.apple.icdd" "$me/com.apple.rapportd" system/com.apple.rapportd "$me/com.apple.AirPortBaseStationAgent")
order="$(echo "looks start"; asked_in on
  for service in "${all_of_them[@]}"; do
    echo "disable $service"; echo "bootout $service"
  done
  asked_in off; echo "looks end")"
expect "$order" "the same is asked with the services on and off, and only those are turned off" cat "$asked"
# shellcheck disable=SC2329
states() { cut -d" " -f3- "$1" | sort | uniq -c | xargs; }
expect "40 running" "in the first half each service is seen running, before and after each step" states "$out/on-services.txt"
expect "40 off" "in the second each is off all the time" states "$out/off-services.txt"
expect yes "both halves are equally long" long
expect "UUID: 0-0 (arm64e) /t/one of two" "each program's file is asked once for its identifier" cat "$out/identifiers.txt"
expect "" "nothing of it is said in the log" grep -vx 'recorded' "$work/said"
expect records.enc "one file goes up" ls "$out/public"
expect "$(cd "$out" && ls ./*.txt)" "and all of it is in there" tar -tzf "$out/public/records.enc"
# A service that stays there, or comes back, is in the records, and the rest goes on.
stays="$me/com.apple.icdd"
expect 0 "one that stays does not stop it" all
expect "32 off 8 running" "and is seen in the second half" states "$out/off-services.txt"
# shellcheck disable=SC2329
ended() { ( sleep() { [ "$1" != 5 ] || [ ! -e "$out/turned-off.txt" ] || exit 9; }; all ); tar -tzf "$out/public/records.enc" | grep -cE '/(on|on-services|on-asked)\.txt$'; }
expect 3 "when the second half never comes, the first is there to read" ended
encrypted() { return 1; }
expect 1 "records that cannot be encrypted make it red" all
expect no "and then nothing goes up" bash -c 'if [ -e "$1" ]; then echo yes; else echo no; fi' _ "$out/public"
# The recorder is asked for identifiers here only; for everybody else as before.
# shellcheck source=rig/probe/record-lib.sh
. "$here/record-lib.sh"
flags() {
  # shellcheck disable=SC2329
  sudo() { echo "$3" | sed -n 's/.*\(-k.*-n\) .*/\1/p'; echo "[${7:-}]"; }
  # shellcheck disable=SC2329
  ifconfig() { echo "lo0 en0"; }
  record_starts one "$@"
  wait "$watch"
  xargs < "$out/one.txt"
}
# shellcheck disable=SC2016
expect '-k $3 -n []' "no identifiers unless asked for" flags
# shellcheck disable=SC2016
expect '-k $3 -n [INPSDFU]' "identifiers when asked for" flags "" INPSDFU
[ "$failures" = 0 ]
