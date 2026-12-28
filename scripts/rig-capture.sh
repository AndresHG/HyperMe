# shellcheck shell=bash
# Sourced by scripts/rig-e2e-lib.sh and scripts/rig-app-start.sh: every packet of a hosted Mac, with the
# process that sent or received it (spec 975 AC-32; issue 1600). Those scripts refuse any other Mac.
#
# macOS sends bursts of its own, up to 29,000 packets in one second, and tcpdump could not write a line of
# text for each: it lost some, and a lost one could have been the app's. So the packets go to a file as they
# are, only the head of each, through a large buffer, and become text once the capture has ended.
# Nothing is left out at capture time, by address or by process: what is left out could be the app's.

rig_capture_pid=""
rig_capture_job=""
rig_capture_dir=""
# rig_capture_start <folder> <interfaces, with commas, or all>: 1 when it does not run, and why in
# <folder>/tcpdump.err. tcpdump writes its own pid first, since sudo does not pass on a signal from the
# script's process group.
rig_capture_start() {
  rig_capture_dir=$1
  # The most a buffer may hold is half a MB until it is raised. The Mac is thrown away after the job.
  # shellcheck disable=SC2024 # the file is the job user's
  sudo -n /usr/sbin/sysctl -w debug.bpf_maxbufsize=16777216 > "$1/bpf.txt" 2>&1 || true
  # shellcheck disable=SC2024,SC2016
  sudo -n sh -c 'echo $$ > "$1/tcpdump.pid"; exec tcpdump -i "pktap,$2" -n -s 512 -B 16384 -P -w -' capture "$1" "$2" \
    > "$1/packets.pcapng" 2> "$1/tcpdump.err" &
  rig_capture_job=$!
  sleep 3
  rig_capture_pid=$(cat "$1/tcpdump.pid" 2> /dev/null || true)
  if [ -z "$rig_capture_pid" ] || ! kill -0 "$rig_capture_job" 2> /dev/null; then
    rig_capture_pid=""
    return 1
  fi
}
# rig_capture_stop: ends it, waits at most 20 s, and writes <folder>/packets.txt, one line a packet. What
# reading the file says goes after tcpdump's own last words, so that a file cut short is seen too.
rig_capture_stop() {
  [ -n "$rig_capture_pid" ] || return 0
  sudo -n kill -INT "$rig_capture_pid" 2> /dev/null || true
  for _ in $(seq 1 200); do
    kill -0 "$rig_capture_job" 2> /dev/null || break
    sleep 0.1
  done
  if kill -0 "$rig_capture_job" 2> /dev/null; then
    sudo -n kill -KILL "$rig_capture_pid" 2> /dev/null || true
    echo "it did not end in 20 s and was killed" >> "$rig_capture_dir/tcpdump.err"
  fi
  rig_capture_pid=""
  tcpdump -k -n -r "$rig_capture_dir/packets.pcapng" > "$rig_capture_dir/packets.txt" 2> "$rig_capture_dir/read.err" \
    || echo "error: the packets could not all be read" >> "$rig_capture_dir/read.err"
  grep -v '^reading from ' "$rig_capture_dir/read.err" >> "$rig_capture_dir/tcpdump.err" || true
  # The text is the evidence that goes up; the packets themselves never do.
  rm -f "$rig_capture_dir/packets.pcapng"
}
# rig_capture_lost <folder>: nothing when the capture kept every packet, else why it cannot vouch for the app.
rig_capture_lost() {
  local said lost
  said=$(cat "$1/tcpdump.err" 2> /dev/null || true)
  lost=$(sed -nE 's/^([0-9]+) packets? dropped by kernel$/\1/p' <<< "$said")
  case "$lost" in
    0) ;;
    "" | *[!0-9]*) echo "the capture did not say how many packets it lost: $(tail -3 <<< "$said" | tr '\n' ' ')"; return ;;
    *) echo "the capture lost $lost packets, and any of them could be the app's"; return ;;
  esac
  if grep -qE 'truncated|killed|error' <<< "$said"; then
    echo "the capture was cut short: $(grep -E 'truncated|killed|error' <<< "$said" | head -1)"
  fi
}
