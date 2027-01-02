# shellcheck shell=bash
# shellcheck disable=SC2154 # `out`, the folder for the records, is set by the script that reads this
# Issue 507: what run-senders.sh does, in functions, so that test-senders.sh can try it with stand-ins. Sourced
# after guard.sh has been asked, and after claude-code-verdict.sh and record-lib.sh.

# The services of macOS that are turned off for the second half, for as long as that Mac lives.
mine="gui/$(id -u)"
services="$mine/com.apple.dataaccess.dataaccessd $mine/com.apple.icdd $mine/com.apple.rapportd
  system/com.apple.rapportd $mine/com.apple.AirPortBaseStationAgent"

# there: of each service, with the time, whether launchd has it and what it says of it.
there() {
  local service said
  for service in $services; do
    if said="$(launchctl print "$service" 2> /dev/null)"; then
      echo "$(date +%T) $service $(echo "$said" | sed -n 's/^[[:space:]]*state = //p' | sed -n 1p | grep . || echo there)"
    else
      echo "$(date +%T) $service off"
    fi
  done
}

# at SECOND: waits until that second of the half, so that both are equally long.
at() {
  local left=$(($1 - SECONDS))
  if [ "$left" -gt 0 ]; then sleep "$left"; fi
}
# forgets: the system's name service asks again, for a name that it still knows would be answered without a packet.
forgets() { sudo killall -HUP mDNSResponder 2>> "$out/forgets.txt"; }

# half NAME: one recording. First what comes by itself, then each service is started anew, one at a time and with
# its time. What can't be done is in the records too, and the rest goes on.
half() {
  local service second=45
  there > "$out/$1-services.txt"
  record_starts "$1" "" INPSDFU
  SECONDS=0
  at 5
  forgets
  for service in $services notice; do
    at "$second"
    forgets
    at $((second + 3))
    echo "$(date +%T) $service"
    case "$service" in
      notice) notifyutil -p com.apple.dataaccess.checkHolidayCalendarAccount ;;
      *) sudo launchctl kickstart -k "$service" ;;
    esac
    second=$((second + 20))
    at "$second"
    there >> "$out/$1-services.txt"
  done > "$out/$1-asked.txt" 2>&1
  forgets
  at $((second + 20))
  there >> "$out/$1-services.txt"
  watch_ends
  LC_ALL=C ps -axwwo pid=,ppid=,pgid=,lstart=,comm= > "$out/$1-programs.txt"
}

# identifiers: of each program's file.
identifiers() {
  awk '{ path = $0; sub(/^([^ ]+ +){5}/, "", path) } path ~ /^\// && !seen[path]++ { print path }' "$out/programs.txt" |
    while IFS= read -r path; do dwarfdump --uuid "$path"; done
}

# sealed: every record in one encrypted file in OUT/public, which is all that is uploaded.
sealed() {
  (cd "$out" && tar -czf records.tgz ./*.txt) 2> /dev/null && mkdir -p "$out/public" &&
    encrypted "$out/records.tgz" "$out/public/records.enc" 2> /dev/null && return
  rm -rf "$out/public"
  return 1
}

senders() {
  local service
  looks_start
  half on
  # Should the rest not end, the first half goes up all the same.
  sealed
  for service in $services; do
    sudo launchctl disable "$service"
    sudo launchctl bootout "$service"
  done > "$out/turned-off.txt" 2>&1
  sleep 5
  half off
  looks_end
  if [ -n "$looks" ]; then wait "$looks"; fi
  identifiers > "$out/identifiers.txt" 2> /dev/null
  # The log is public: it says that there is a record, never what is in it.
  sealed && [ -s "$out/on.txt" ] && [ -s "$out/off.txt" ] && echo recorded
}
