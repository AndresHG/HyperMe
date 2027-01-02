# shellcheck shell=bash
# shellcheck disable=SC2154 # `out`, the folder for the records, is set by the script that reads this
# Issue 507: tcpdump's recordings and the made-up burst that shows it loses nothing, for run-claude-code.sh
# and for run-burst.sh, so that both record in the same way. Sourced after guard.sh has been asked and after
# claude-code-verdict.sh; tested by test-claude-code-verdict.sh. Who reads it says `trap watch_ends EXIT`,
# with `looks_end` before it where the looks are begun.

# The watch, as capture_start in scripts/rig-e2e-lib.sh does it: every packet with the program that
# sent it, on every interface but this Mac's own, whose traffic made it lose some there. Only
# tcpdump is root. It writes its own number, since sudo passes on no signal from this script. Its buffer
# (-B, in KiB) holds a whole burst of verdict.sh's, should tcpdump be late: without it macOS gives 512.
watch=""
recorded=""
record_starts() { # the files' name [the interfaces] [what tcpdump says of each packet]
  local nets
  recorded="$1"
  nets="$(ifconfig -lu | tr ' ' '\n' | grep -v '^lo0$' | paste -sd, -)"
  case "$nets" in "" | *,*,*,*,*,*,*,*,*) nets=all ;; esac
  nets="${2:-$nets}"
  # shellcheck disable=SC2024 # the files are the runner's own
  sudo sh -c 'echo $$ > "$1"; exec tcpdump -i "pktap,$2" -k $3 -n -l -U -s 1024 -B 16384' watch "$out/tcpdump.pid" "$nets" "${3:-}" \
    > "$out/$recorded.txt" 2> "$out/$recorded-errors.txt" &
  watch=$!
}
watch_ends() {
  local number before=0 now
  number="$(cat "$out/tcpdump.pid" 2> /dev/null)" || number=""
  [ -n "$watch" ] && [ -n "$number" ] || return 0
  # What waits in the buffer is written first: until fewer than 50 lines come in a second.
  for _ in $(seq 1 30); do
    now="$(wc -l < "$out/$recorded.txt")"
    [ $((now - before)) -lt 50 ] && break
    before="$now"
    sleep 1
  done
  sudo kill -TERM "$number" 2> /dev/null
  # Its last words are what it lost. Whether it still runs cannot be asked: it is root's.
  for _ in $(seq 1 40); do
    grep -q 'dropped by kernel' "$out/$recorded-errors.txt" && break
    sleep 0.5
  done
  sudo kill -KILL "$number" 2> /dev/null
  watch=""
}

# The looks: every program there is, five times a second, with what started it, so that a sender can be told
# whose it was. Begun once, before all else, and never again: the first look must be one before Claude Code's
# first start. The end of a recording does not end them.
looks=""
looks_start() {
  touch "$out/looking"
  while [ -e "$out/looking" ]; do
    date "+at %T"
    LC_ALL=C ps -axwwo pid=,ppid=,pgid=,lstart=,comm=
    sleep 0.2
  done | sed -lE 's/^( *[0-9]+ +[0-9]+ +[0-9]+ +)([A-Z][a-z]+) +([A-Z][a-z]+) +([0-9]+) +([0-9:]+) +([0-9]+) */\1\2-\3-\4-\5-\6 /' |
    awk '$1 == "at" { at = $2; next } !seen[$0]++ { print at " " $0; fflush() }' > "$out/programs.txt" &
  # shellcheck disable=SC2034 # the test waits for it
  looks=$!
}
looks_end() { rm -f "$out/looking"; }

# whole_burst: three tries, one a port, in a recording of their own. True when the recording holds one.
# `burst_found` has its numbers, and says of which try not all was sent.
whole_burst() {
  local port sent short=""
  echo "== a burst, of which tcpdump must lose nothing"
  record_starts burst
  sleep 3
  for port in 9001 9002 9003; do
    sent="$(burst "$burst_to" "$port" "$burst_packets")" ||
      short="$short; not all were sent to port $port: ${sent:-0} of $burst_packets"
    sleep 2
  done
  watch_ends
  # shellcheck disable=SC2034 # for whoever reads this file
  burst_found="$(burst_says "$out/burst.txt" "$out/burst-errors.txt")$short"
  [ "$(burst_word "$out/burst.txt" "$out/burst-errors.txt")" = holds ]
}
