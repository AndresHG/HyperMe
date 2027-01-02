#!/bin/sh
# Tests rig/probe/claude-code-verdict.sh (issue 507, spec 507's Check it, AC-15). The costly
# mistake: "it holds", said by a run that could not have seen the fault.
#
#   sh rig/probe/test-claude-code-verdict.sh
#
# It runs twice: the second time with bash and the options of run-claude-code.sh, which reads the same functions.
set -eu
if [ -z "${AS_THE_RUN:-}" ]; then
  AS_THE_RUN=no sh "$0"
  AS_THE_RUN=yes exec /bin/bash -uo pipefail "$0"
fi
# shellcheck source=rig/probe/claude-code-verdict.sh
. "$(dirname "$0")/claude-code-verdict.sh"
# shellcheck source=rig/probe/record-lib.sh
. "$(dirname "$0")/record-lib.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
expect() { # want why function arguments...
  want="$1" why="$2"
  shift 2
  got=$("$@")
  if [ "$got" = "$want" ]; then echo "ok $why"; else
    echo "not ok $why (wanted $want, got $got)"
    failures=$((failures + 1))
  fi
}
rows() { # how many hold
  echo "/x/claude 2.1.400"
  i=0
  while [ "$i" -lt "$1" ]; do echo "ok     a rule"; i=$((i + 1)); done
}
: > "$work/empty"
rows 43 > "$work/all"
rows 42 > "$work/fewer"
{ rows 43; echo "BROKEN a rule"; } > "$work/one-broken"
{ rows 43; echo "ANOTHER KEY came to the stand-in model"; } > "$work/key"
expect holds "every rule held" contract_word 0 "$work/all"
expect broken "it ended badly" contract_word 1 "$work/all"
expect broken "a rule is missing" contract_word 0 "$work/fewer"
expect broken "a rule did not hold" contract_word 0 "$work/one-broken"
expect void "it said nothing" contract_word 0 "$work/empty"
expect void "there is no answer" contract_word 0 "$work/nothing"

echo "the script started 14 times and joined 14" > "$work/joined"
echo "the script started 14 times and joined 13" > "$work/lost"
echo "the script started 0 times and joined 0" > "$work/never"
expect holds "each start got through" script_word "$work/joined"
expect broken "one start did not" script_word "$work/lost"
expect broken "the script was never started" script_word "$work/never"
expect void "nobody counted" script_word "$work/all"

echo '{"loggedIn":true,"authMethod":"claude.ai"}' > "$work/in"
echo '{"loggedIn":false,"authMethod":"none"}' > "$work/out"
expect holds "the login stayed away" login_word "$work/in" "$work/in" "$work/all" "$work/all"
expect broken "it came in the second check" login_word "$work/in" "$work/in" "$work/all" "$work/key"
expect void "there was no login to find" login_word "$work/out" "$work/in" "$work/all"
expect void "the login was gone at the end" login_word "$work/in" "$work/out" "$work/all"
expect void "auth status said nothing" login_word "$work/empty" "$work/in" "$work/all"
expect void "a check said nothing" login_word "$work/in" "$work/in" "$work/all" "$work/empty"

cut_short() { rows 12 > "$1"; }
cut_short "$work/early"
expect broken "the check ended early with an answer" contract_word 142 "$work/early"
expect broken "it ended early and says that all went well" contract_word 0 "$work/early"

{ echo "71 perl -e sleep 60 /t/hyperme-contract-on-purpose"; echo "/t/hyperme-contract-on-purpose"; } > "$work/seen"
echo "/t/hyperme-contract-on-purpose" > "$work/half-seen"
echo "72 /usr/bin/nc -U /t/hyperme-contract-9.joint/s" > "$work/nc"
expect holds "nothing was left" left_word "$work/seen" "$work/empty"
expect broken "a program of the script lives on" left_word "$work/seen" "$work/nc"
expect void "the listing does not see programs" left_word "$work/half-seen" "$work/empty"
expect void "there was no listing on purpose" left_word "$work/nothing" "$work/empty"
expect void "nobody looked at the end" left_word "$work/seen" "$work/nothing"

# As rig-app-start.sh's capture was seen to write them on a hosted Mac.
line() { echo "12:00:00.000000 ($1) IP 10.0.0.2.5000 > $2"; }
first=$(line 'en0, proc claude:71, svc BE, out' '192.0.2.1.9: Flags [S], length 0')
last=$(line 'en0, proc claude:99, svc BE, out' '198.51.100.1.9: Flags [S], length 0')
runner=$(line 'en0, proc Runner.Worker:5, svc BE, out' '203.0.113.7.443: Flags [P.], length 9')
own=$(line 'en0, proc claude:80, svc BE, out' '203.0.113.7.443: Flags [S], length 0')
here=$(line 'lo0, proc claude:80, svc BE, out' '127.0.0.1.5001: Flags [S], length 0')
child=$(line 'en0, proc curl:81, svc BE, out' '203.0.113.7.443: Flags [S], length 0')
helps=$(line 'en0, proc com.apple.Helper:82, eproc claude:80, svc BE, out' '203.0.113.7.443: Flags [S], length 0')
asks=$(line 'en0, proc mDNSResponder:3, eproc claude:80, svc BE, out' '10.0.0.1.53: 7+ A? example.com. (30)')
# Asked for by another program, or only answered: neither shows that a lookup of Claude Code's is seen.
asks_other=$(line 'en0, proc mDNSResponder:3, eproc curl:81, svc BE, out' '10.0.0.1.53: 7+ A? on-purpose.example.com. (40)')
answered=$(line 'en0, proc mDNSResponder:3, eproc claude:80, svc BE, in' '10.0.0.2.5000: 7 NXDomain* 0/1/0 A? on-purpose.example.com. (90)')
asks_on_purpose=$(line 'en0, proc mDNSResponder:3, eproc claude:80, svc BE, out' '10.0.0.1.53: 7+ A? on-purpose.example.com. (40)')
own_more=$(line 'en0, proc claude:80, svc BE, out, re' '203.0.113.7.443: Flags [S], length 0')
first_more=$(line 'en0, proc claude:71, svc BE, out, so' '192.0.2.1.9: Flags [S], length 0')
comes=$(line 'en0, proc AssetSomething:9, svc BE, in' '10.0.0.2.5005: Flags [.], length 0')
echo '0 packets dropped by kernel' > "$work/kept"
echo '12 packets dropped by kernel' > "$work/dropped"
watch() { # want why errors line...
  want="$1" why="$2" errors="$3"
  shift 3
  printf '%s\n' "$@" > "$work/network"
  expect "$want" "$why" network_word "$work/network" "$errors"
}
watch holds "only a known program went out" "$work/kept" "$asks_on_purpose" "$first" "$runner" "$here" "$comes" "$last"
watch broken "it connected to somebody" "$work/kept" "$asks_on_purpose" "$first" "$own" "$last"
watch holds "tcpdump says more of the first one" "$work/kept" "$asks_on_purpose" "$first_more" "$last"
watch broken "tcpdump says more of its connection" "$work/kept" "$asks_on_purpose" "$first" "$own_more" "$last"
watch broken "it asked for a name" "$work/kept" "$asks_on_purpose" "$first" "$asks" "$last"
watch broken "a helper connected for it" "$work/kept" "$asks_on_purpose" "$first" "$helps" "$last"
for sender in 'proc :81, svc BE' 'proc :0, eproc :81, svc BE' 'svc BE' 'proc a:b:81, svc BE' 'proc a)b:81, svc BE' 'proc a,b:81, svc BE' 'proc curl, svc BE'; do
  watch unlisted "a sender that can't be read: $sender" "$work/kept" "$asks_on_purpose" "$first" "$(line "en0, $sender, out" '203.0.113.7.443: Flags [S], length 0')" "$last"
done
# More than a pipe holds, with the line in question first.
{
  printf '%s\n' "$asks_on_purpose" "$first" "$(line 'en0, proc a:b:81, svc BE, out' '203.0.113.7.443: Flags [S], length 0')"
  awk -v line="$runner" 'BEGIN { for (i = 0; i < 9000; i++) print line }'
  echo "$last"
} > "$work/long"
expect unlisted "a sender that can't be read, in a long record" network_word "$work/long" "$work/kept"
# An empty second name is a program that the system did not name: nobody is excused by it.
self() { line "en0, $1, out, so" '10.0.0.1.53: 7+ A? example.com. (30)'; }
for sender in 'proc mDNSResponder:42, eproc :42' 'proc mDNSResponder:42, eproc :81' 'proc mDNSResponder:42, eproc :' \
  'proc nsurlsessiond:42, eproc :42' 'proc curl:81, eproc :81' 'proc :42, eproc :42' 'proc mDNSResponder:42, eproc :0'; do
  watch unlisted "a second program without a name: $sender" "$work/kept" "$asks_on_purpose" "$first" "$(self "$sender, svc BE")" "$last"
done
watch broken "Claude Code with an empty second name" "$work/kept" "$asks_on_purpose" "$first" "$(self 'proc claude:80, eproc :80, svc BE')" "$last"
watch holds "the system itself, and what stays on this Mac" "$work/kept" "$asks_on_purpose" "$first" \
  "$(line 'en0, proc :0, eproc :0, svc CTL, out' '203.0.113.7: ICMP')" "$(line 'lo0, svc BE, out' '10.0.0.2.80: Flags [S]')" "$last"
watch unlisted "a program it may have started went out" "$work/kept" "$asks_on_purpose" "$first" "$child" "$last"
watch void "the watch missed the first one made on purpose" "$work/kept" "$asks_on_purpose" "$runner" "$last"
watch void "the watch had ended before the last" "$work/kept" "$asks_on_purpose" "$first" "$runner"
watch void "the watch lost some" "$work/dropped" "$asks_on_purpose" "$first" "$last"
watch void "the watch was cut off" "$work/empty" "$asks_on_purpose" "$first" "$last"
watch void "the name was never looked up on purpose" "$work/kept" "$first" "$runner" "$last"
watch void "another program looked it up" "$work/kept" "$first" "$asks_other" "$last"
watch void "only the answer was seen" "$work/kept" "$first" "$answered" "$last"
watch void "nothing was done on purpose at the end but the lookup" "$work/kept" "$first" "$asks_on_purpose" "$first_more"
expect void "the watch saw nothing" network_word "$work/empty" "$work/kept"
expect void "there was no watch" network_word "$work/nothing" "$work/nothing"

# The made-up burst before the judged recording: could tcpdump have lost packets here, and did it?
burst_lines() { # how many, port, seconds from the first to the last, [interface], [time of the first]
  LC_ALL=C awk -v n="$1" -v port="$2" -v long="$3" -v on="${4:-en0}" -v from="${5:-43200}" 'BEGIN {
    for (i = 0; i < n; i++) {
      t = from + (n > 1 ? long * i / (n - 1) : 0)
      if (t >= 86400) t -= 86400
      printf "%02d:%02d:%09.6f (%s, proc perl5.34:61, svc BE, out) IP 10.0.0.2.5000 > 203.0.113.1.%d: UDP, length 1400\n", t / 3600, t % 3600 / 60, t % 60, on, port
    }
  }'
}
said() { printf '%s packets captured\n%s packets received by filter\n%s packets dropped by kernel\n' "$1" "$2" "$3"; }
said 13000 13005 0 > "$work/burst-kept"
burst_lines 13000 9001 0.4 > "$work/burst"
expect holds "a whole burst came through and nothing was lost" burst_word "$work/burst" "$work/burst-kept"
expect "13000 packets in 0.40 s on en0; 13000 packets captured, 13005 packets received by filter, 0 packets dropped by kernel" \
  "its numbers are said" burst_says "$work/burst" "$work/burst-kept"
said 13000 14059 1059 > "$work/burst-lost"
expect void "some of it was lost" burst_word "$work/burst" "$work/burst-lost"
expect void "tcpdump did not say what it lost" burst_word "$work/burst" "$work/empty"
said 13000 900 0 > "$work/burst-few"
expect void "tcpdump received fewer than were sent" burst_word "$work/burst" "$work/burst-few"
burst_lines 12000 9001 0.4 > "$work/burst"
expect void "a smaller burst than the one that lost packets" burst_word "$work/burst" "$work/burst-kept"
burst_lines 13000 9001 0.9 > "$work/burst"
expect void "a slower one" burst_word "$work/burst" "$work/burst-kept"
{ cat "$work/burst"; burst_lines 13000 9002 0.3; } > "$work/burst-again"
expect holds "a second try was fast enough" burst_word "$work/burst-again" "$work/burst-kept"
expect void "two tries lost some between them" burst_word "$work/burst-again" "$work/burst-lost"
{ burst_lines 7000 9001 0.1; burst_lines 7000 9002 0.1; } > "$work/burst"
expect void "two halves are no burst" burst_word "$work/burst" "$work/burst-kept"
{ burst_lines 7000 9001 0.1; burst_lines 7000 9001 0.1 en1; } > "$work/burst"
expect void "one packet seen on two interfaces counts once" burst_word "$work/burst" "$work/burst-kept"
burst_lines 13000 9001 0.4 lo0 > "$work/burst"
expect void "one that stayed on this Mac" burst_word "$work/burst" "$work/burst-kept"
burst_lines 13000 9001 0.4 en0 86399.8 > "$work/burst"
expect holds "one over midnight" burst_word "$work/burst" "$work/burst-kept"
burst_lines 13000 9001 0.9 en0 86399.8 > "$work/burst"
expect void "a slower one over midnight" burst_word "$work/burst" "$work/burst-kept"
burst_lines 13000 9001 0.4 | sed 's/, out)/, in)/' > "$work/burst"
expect void "packets that came in are not the ones sent" burst_word "$work/burst" "$work/burst-kept"
{ burst_lines 7000 9001 0.1; burst_lines 13000 9002 0.4; } > "$work/burst"
expect holds "a small one that was faster does not count" burst_word "$work/burst" "$work/burst-kept"
expect void "nothing was sent" burst_word "$work/empty" "$work/burst-kept"
expect "no burst was seen; tcpdump said nothing" "nothing at all is said too" burst_says "$work/nothing" "$work/nothing"
# Two senders with 6500 each to one port: the lines of both are one burst, as long as it takes both.
halves() { # seconds each takes, the time the second begins, the first being at 43200
  { burst_lines 6500 9001 "$1"; burst_lines 6500 9001 "$1" en0 "$2" | sed 's/perl5.34:61/perl5.34:62/; s/2.5000 >/2.5001 >/'; } |
    LC_ALL=C sort > "$work/burst"
}
halves 0.3 43200.05
expect "13000 packets in 0.35 s on en0; 13000 packets captured, 13005 packets received by filter, 0 packets dropped by kernel" \
  "two senders at once are one burst" burst_says "$work/burst" "$work/burst-kept"
halves 0.3 43200.3
expect void "two senders one after the other are too slow" burst_word "$work/burst" "$work/burst-kept"
# To this machine itself, where nobody listens.
expect 51 "it sends as many as it is asked for" burst 127.0.0.1 9001 51
# In place of perl's own send, which sends nothing: it writes down which process sent, and one of the two can end
# early. When none does, the first packet of each waits up to 5 s for the other's, which comes if both are at it.
mkdir "$work/perl"
cat > "$work/perl/NoSend.pm" << 'STANDIN'
package NoSend;
my $first = $$;
my $begun;
*CORE::GLOBAL::send = sub (*$$;$) {
  my $who = $$ == $first ? "first" : "second";
  exit 3 if $who eq $ENV{ENDS};
  if ($ENV{ENDS} eq "nobody" && !$begun++) {
    open(my $mark, ">", "$ENV{SENDERS}.$who") or die;
    my $other = "$ENV{SENDERS}." . ($who eq "first" ? "second" : "first");
    for (1 .. 500) { last if -e $other; select(undef, undef, undef, 0.01) }
    $who .= " alone" unless -e $other;
  }
  open(my $to, ">>", $ENV{SENDERS}) or die;
  print $to "$who\n";
  return length $_[1];
};
1;
STANDIN
unsent() { # which one ends early, or nobody
  rm -f "$work/senders" "$work/senders.first" "$work/senders.second"
  sent=0
  said_sent="$(export ENDS="$1" SENDERS="$work/senders" PERL5OPT="-I$work/perl -MNoSend"; burst 127.0.0.1 9001 51)" || sent=$?
  if [ "$sent" = 0 ]; then echo "$said_sent, all"; else echo "${said_sent:-none}, not all"; fi
}
by_each() { unsent nobody; LC_ALL=C sort "$work/senders" | uniq -c | tr -s ' ' | paste -sd, -; }
expect "51, all
 26 first, 25 second" "two senders share them at once, and both are waited for" by_each
expect "26, not all" "one of the two ended early" unsent second
expect "none, not all" "the other did" unsent first

# The burst with its recording, as both scripts run it, with nothing sent and nothing recorded: these stand in
# for sudo (and tcpdump), the interfaces, the sender and the waiting, which here is for the stand-in to end.
recorded_burst() ( # tcpdump's text, its last words, [the port whose sender fails]
  out="$work/recorded"
  rm -rf "$out"
  mkdir "$out"
  text="$1" words="$2" fails="${3:-none}"
  # shellcheck disable=SC2329 # record-lib.sh calls them
  sudo() {
    [ "$1" = sh ] || return 0
    echo "$3 | $6" > "$out/asked"
    echo 1 > "$5"
    cat "$text"
    cat "$words" >&2
  }
  # shellcheck disable=SC2329
  ifconfig() { echo "lo0 en0 en1"; }
  # shellcheck disable=SC2329
  sleep() { wait "$watch" 2> /dev/null || :; }
  # shellcheck disable=SC2329
  burst() {
    echo "$*" >> "$out/sent"
    if [ "$2" = "$fails" ]; then echo 6500; return 1; fi
    echo "$3"
  }
  if whole_burst > "$out/log"; then echo holds; else echo void; fi
  echo "$burst_found"
)
burst_lines 13000 9001 0.4 > "$work/burst"
numbers="13000 packets in 0.40 s on en0; 13000 packets captured, 13005 packets received by filter, 0 packets dropped by kernel"
expect "holds
$numbers" "the burst with its recording" recorded_burst "$work/burst" "$work/burst-kept"
expect "203.0.113.1 9001 13000,203.0.113.1 9002 13000,203.0.113.1 9003 13000" "three tries" paste -sd, "$work/recorded/sent"
expect "holds
$numbers; not all were sent to port 9002: 6500 of 13000" "a sender that failed in another try is said" recorded_burst "$work/burst" "$work/burst-kept" 9002
expect "void
13000 packets in 0.40 s on en0; 13000 packets captured, 14059 packets received by filter, 1059 packets dropped by kernel" \
  "the burst with a recording that lost some" recorded_burst "$work/burst" "$work/burst-lost"
expect "en0,en1" "every interface but this Mac's own is recorded" sed 's/.* | //' "$work/recorded/asked"
# Each packet takes what -s keeps of it, and under 76 bytes that the kernel puts before it.
fits() {
  keeps="$(sed 's/.* -s \([0-9]*\) .*/\1/' "$work/recorded/asked")"
  holds="$(sed 's/.* -B \([0-9]*\) .*/\1/' "$work/recorded/asked")"
  if [ $((burst_packets * (keeps + 76))) -le $((holds * 1024)) ]; then echo yes; else echo no; fi
}
expect yes "tcpdump's buffer holds a whole burst" fits

# The looks at the programs: begun before all else, they go on through each recording and end when told to, or when
# the script ends early. Here `ps` gives a new program each time, and counts.
looked() ( # what happens meanwhile
  out="$work/looked"
  rm -rf "$out"
  mkdir "$out"
  : > "$out/times"
  # shellcheck disable=SC2329 # record-lib.sh calls them
  ps() {
    echo x >> "$out/times"
    echo "  $(wc -l < "$out/times" | tr -d ' ')     1    90 Thu Jan  1 12:00:00 2026     /t/one of two"
  }
  # shellcheck disable=SC2329
  sed() { case "$1" in -lE) shift; command sed -E "$@" ;; *) command sed "$@" ;; esac; } # GNU's has another -l
  # shellcheck disable=SC2329
  sudo() { [ "$1" = sh ] || return 0; echo 1 > "$5"; cat "$work/burst"; cat "$work/burst-kept" >&2; }
  # shellcheck disable=SC2329
  ifconfig() { echo "lo0 en0"; }
  # shellcheck disable=SC2329
  burst() { echo "$3"; }
  # shellcheck disable=SC2329
  sleep() { command sleep 0.05; }
  looks_start
  "$1"
  if [ -e "$out/looking" ]; then echo "still told to look"; fi
  wait "$looks"
  command sed 's/^[0-9:]* //; 1q' "$out/programs.txt"
  if [ "$(wc -l < "$out/times")" -eq "$(wc -l < "$out/programs.txt")" ]; then echo "each look is written"; fi
)
more_looks() { # waits until there are more than now
  had=$(wc -l < "$out/times")
  for _ in $(seq 1 100); do
    if [ "$(wc -l < "$out/times")" -gt $((had + 1)) ]; then return 0; fi
    sleep 0.1
  done
  echo "no more looks"
}
told() { more_looks; looks_end; }
a_burst() { whole_burst > "$out/log"; more_looks; looks_end; }
burst_lines 13000 9001 0.4 > "$work/burst"
written="1 1 90 Thu-Jan-1-12:00:00-2026 /t/one of two
each look is written"
looked_plainly() { looked "$1" | tr -s ' ' | sed 's/^ //'; }
expect "$written" "the looks end when they are told to" looked_plainly told
expect "$written" "a recording that ends does not end them" looked_plainly a_burst
# As the script does it, with a build that fails.
fails_early() (
  out="$work/early-end"
  rm -rf "$out"
  mkdir "$out"
  set +e
  (
    # shellcheck disable=SC2329
    ps() { echo "  1     1    90 Thu Jan  1 12:00:00 2026     /t/one"; }
    # shellcheck disable=SC2329
    sed() { shift; command sed -E "$@"; }
    eval "$(grep '^trap ' "$(dirname "$0")/run-claude-code.sh")"
    looks_start
    set -e
    sleep 0.5
    (exit 7)
    echo "it went on"
  )
  echo "ended with $?"
  if [ -e "$out/looking" ]; then echo "still told to look"; fi
)
expect "ended with 7" "the looks end when the build fails" fails_early
# The order in the script itself, which runs on a hosted Mac only: each of these is one line of it, in this order.
in_order() {
  # shellcheck disable=SC2016 # the text of the script, not this shell's
  for step in "trap 'looks_end; watch_ends' EXIT\$" 'looks_start$' 'set -e$' 'curl .*/darwin-arm64/claude' 'cargo build ' \
    'if ! whole_burst' 'on_purpose "\$control_last"' 'looks_end$' 'judged '; do
    grep -nE "^ *$step" "$(dirname "$0")/run-claude-code.sh" | cut -d: -f1 | paste -sd' ' -
  done > "$work/order"
  if [ "$(grep -cxE '[0-9]+' "$work/order")" != 9 ]; then echo "not once each"; fi
  if LC_ALL=C sort -n -u "$work/order" | cmp -s - "$work/order"; then echo yes; else echo no; fi
}
expect yes "the looks begin before the download and the build, and end after the last connection" in_order

# The run of 27 December 2026 sent its last one to the proxy, which was the first one's address: whichever
# way Claude Code takes, it ends at the one place that is looked for.
expect "ANTHROPIC_BASE_URL=http://192.0.2.7:9 HTTP_PROXY=http://192.0.2.7:9 HTTPS_PROXY=http://192.0.2.7:9" \
  "all ways lead to the same place" towards 192.0.2.7

# 81's parent has ended, and 84's had before the first look: only its group is left.
printf '%s\n' '12:00:00 1 0 1 then /sbin/launchd' '12:00:01 80 1 80 then /t/bin/claude' '12:00:02 81 80 80 then claude' \
  '12:00:03 81 80 80 then /usr/bin/curl' '12:00:04 81 1 80 then /usr/bin/curl' '12:00:04 84 1 80 then /usr/bin/nc' \
  '12:00:05 85 1 85 then /usr/libexec/new one' > "$work/programs"
goes() { line "en0, proc $1, svc BE, out" '203.0.113.7.443: Flags [S], length 0'; }
printf '%s\n' "$first" "$child" "$(goes nc:84)" "$(goes 'new one:85')" "$(goes 'Some Helper:83')" "$last" > "$work/network"
expect 'Some Helper 83: not seen
curl 81, group 80: /usr/bin/curl < /t/bin/claude < /sbin/launchd
nc 84, group 80: /usr/bin/nc < /t/bin/claude < /sbin/launchd
new one 85, group 85: /usr/libexec/new one < /sbin/launchd' "whose an unknown program was" origins "$work/network" "$work/programs"

# The rule for a program nobody knows: what the records must show of it. A new line of PROGRAMS each time.
excuses() { # want why name:number programs...
  want="$1" why="$2" sender="$3"
  shift 3
  printf '%s\n' '12:00:00 1 0 1 then /sbin/launchd' '12:00:00 70 1 70 then /bin/bash' '12:00:03 80 70 70 then /t/bin/claude' "$@" > "$work/programs"
  printf '%s\n' "$asks_on_purpose" "$first" "$(goes "$sender")" "$last" > "$work/network"
  expect "$want" "$why" network_word "$work/network" "$work/kept" "$work/programs"
}
service=/usr/libexec/remindd
kit=/System/Library/PrivateFrameworks/Some.framework
excuses holds "a service of macOS that launchd started" remindd:90 "12:00:04 90 1 90 then $service"
excuses holds "its name as tcpdump cuts it" networkservicepr:90 '12:00:04 90 1 90 then /usr/libexec/networkserviceproxy'
excuses holds "a service of a framework" Helper:90 "12:00:04 90 1 90 then $kit/Helper.xpc/Contents/MacOS/Helper"
excuses holds "a service of the part macOS updates apart" BreachAgent:90 '12:00:04 90 1 90 then /System/Cryptexes/App/usr/libexec/BreachAgent'
excuses holds "one that another service started" remindd:90 "12:00:04 90 91 90 then $service" '12:00:04 91 1 91 then /usr/libexec/starter'
excuses holds "one seen as it starts and as it ends" remindd:90 "12:00:04 90 1 1 then $service" "12:00:04 90 1 90 then $service" '12:00:05 90 1 90 then (remindd)'
excuses holds "GitHub's agent" hosted-compute-a:75 '12:00:00 75 70 70 then /opt/hca/hosted-compute-agent'
excuses unlisted "a child of Claude Code" remindd:90 "12:00:04 90 80 80 then $service"
excuses unlisted "a child of Claude Code in a group of its own" remindd:90 "12:00:04 90 80 90 then $service"
excuses unlisted "a grandchild of Claude Code" remindd:90 "12:00:04 90 91 91 then $service" '12:00:04 91 80 91 then /usr/libexec/starter'
excuses unlisted "a child whose starter ended while we looked" remindd:90 "12:00:04 90 80 90 then $service" "12:00:05 90 1 90 then $service"
excuses unlisted "one whose starter ended before we looked" remindd:90 "12:00:04 90 1 80 then $service"
excuses unlisted "one started by this script" remindd:90 "12:00:04 90 70 90 then $service"
excuses unlisted "one that was not seen" remindd:90 "12:00:04 91 1 91 then $service"
excuses unlisted "one with no path" remindd:90 '12:00:04 90 1 90 then remindd'
excuses unlisted "one of which only the short name was seen" remindd:90 '12:00:04 90 1 90 then (remindd)'
excuses unlisted "a starter that was not seen" remindd:90 "12:00:04 90 91 90 then $service"
excuses unlisted "a starter with no path" remindd:90 "12:00:04 90 91 90 then $service" '12:00:04 91 1 91 then starter'
excuses unlisted "a program that became another" remindd:90 '12:00:04 90 1 90 then /t/other' "12:00:05 90 1 90 then $service"
excuses unlisted "a number that was given to another later" remindd:90 "12:00:04 90 1 90 then $service" "12:00:09 90 1 90 later $service"
excuses holds "one that ended and was not yet cleared" remindd:90 "12:00:04 90 1 90 then $service" '12:00:05 90 1 90 then <defunct>'
excuses unlisted "one that was seen only once it had ended" remindd:90 '12:00:05 90 1 90 then <defunct>'
excuses unlisted "records without the start times" remindd:90 "12:00:04 90 1 90 $service"
excuses unlisted "a program that calls itself another" worker:90 "12:00:04 90 1 90 then $service"
excuses unlisted "a longer name than it has" remind:90 "12:00:04 90 1 90 then $service"
for path in /usr/bin/curl /usr/bin/nc /usr/bin/ssh /bin/sh /bin/zsh /usr/bin/python3 /usr/bin/perl /usr/bin/ruby \
  /usr/bin/osascript /usr/bin/open /usr/bin/new-tool /usr/sbin/new-tool /usr/libexec/curl /usr/libexec/sshd-session \
  /System/Library/Frameworks/Ruby.framework/Versions/2.6/usr/bin/ruby $kit/python3 $kit/osascript \
  /System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc \
  /System/Library/Frameworks/Python.framework/Resources/Some \
  /System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/Networking.xpc/Contents/MacOS/Networking \
  /System/Library/CoreServices/Applications/Some.app/Contents/MacOS/Some /System/Applications/Mail.app/Contents/MacOS/Mail \
  /usr/local/libexec/tool /Library/Some/tool /System/Volumes/Data/t/tool /usr/libexec/../local/tool /t/usr/libexec/tool; do
  excuses unlisted "$path, though launchd started it" "$(basename "$path" | cut -c1-16):90" "12:00:04 90 1 90 then $path"
done
excuses unlisted "the agent's path, but not there from the start" hosted-compute-a:75 '12:00:09 75 70 70 then /opt/hca/hosted-compute-agent'
excuses unlisted "the agent's name elsewhere" hosted-compute-a:75 '12:00:00 75 70 70 then /t/hca/hosted-compute-agent'
agent='12:00:00 75 70 70 then /opt/hca/hosted-compute-agent' sudo='12:00:00 77 75 70 then sudo'
helper=/var/folders/ab/c0de/T/provjobd924599959
excuses holds "GitHub's helper, there before Claude Code" provjobd92459995:78 "$agent" "$sudo" "12:00:00 78 77 70 then $helper"
expect "exception: provjobd92459995 78: $helper < sudo < /opt/hca/hosted-compute-agent" "it is named as an exception" \
  excused "$work/network" "$work/programs"
excuses unlisted "its name, started after Claude Code" provjobd92459995:78 "$agent" "$sudo" "12:00:09 78 77 70 then $helper"
excuses unlisted "its name and number, but another start" provjobd92459995:78 "$agent" "$sudo" "12:00:00 78 77 70 then $helper" "12:00:09 78 77 70 later $helper"
excuses unlisted "its name, with another starter" provjobd92459995:78 "$agent" "12:00:00 77 70 70 then sudo" "12:00:00 78 77 70 then $helper"
excuses unlisted "its name, started by another of the agent's" provjobd92459995:78 "$agent" '12:00:00 77 75 70 then other' "12:00:00 78 77 70 then $helper"
excuses unlisted "its name, started by the agent itself" provjobd92459995:78 "$agent" "12:00:00 78 75 70 then $helper"
excuses unlisted "its name, started by Claude Code" provjobd92459995:78 "$agent" "12:00:00 78 80 70 then $helper"
excuses unlisted "its name, and a starter that was not seen" provjobd92459995:78 "$agent" "12:00:00 78 77 70 then $helper"
excuses unlisted "its name, and an agent elsewhere" provjobd92459995:78 '12:00:00 75 70 70 then /t/hosted-compute-agent' "$sudo" "12:00:00 78 77 70 then $helper"
excuses unlisted "its name, and an agent of another start" provjobd92459995:78 "$agent" '12:00:09 75 70 70 later /opt/hca/hosted-compute-agent' "$sudo" "12:00:00 78 77 70 then $helper"
excuses unlisted "its name, in another folder" provjobd92459995:78 "$agent" "$sudo" '12:00:00 78 77 70 then /t/T/provjobd924599959'
excuses unlisted "its name, and more than digits" provjobdx:78 "$agent" "$sudo" '12:00:00 78 77 70 then /var/folders/ab/c0de/T/provjobdx'
excuses unlisted "its name, and Claude Code there at the first look" provjobd92459995:78 "$agent" "$sudo" "12:00:00 78 77 70 then $helper" '12:00:00 81 70 70 then /t/bin/claude'
grep -v claude "$work/programs" > "$work/without"
expect unlisted "its name, and Claude Code never seen" network_word "$work/network" "$work/kept" "$work/without"
excuses unlisted "a child of the agent" helper:76 '12:00:00 75 70 70 then /opt/hca/hosted-compute-agent' '12:00:00 76 75 70 then /t/helper'
excuses unlisted "one the records excuse, its second name empty" 'remindd:90, eproc :90' "12:00:04 90 1 90 then $service"
# A widget of macOS's own apps, which launchd had started before Claude Code was there.
app=/System/Applications/Some.app/Contents
widget=$app/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget
there="12:00:00 90 1 90 then $widget"
excuses holds "a widget of macOS, there before Claude Code" SomeWidget:90 "$there"
expect "SomeWidget 90: $widget < /sbin/launchd" "it is named among the excused" excused "$work/network" "$work/programs"
grep -v /claude "$work/programs" > "$work/without"
expect unlisted "a widget, and Claude Code never seen" network_word "$work/network" "$work/kept" "$work/without"
sed 's,/sbin/launchd,/t/launchd,' "$work/programs" > "$work/without"
expect unlisted "a widget, and another first program" network_word "$work/network" "$work/kept" "$work/without"
long_widget=$app/PlugIns/SomeWidgetExtension.appex/Contents/MacOS/SomeWidgetExtension
excuses holds "its name as tcpdump cuts it" SomeWidgetExten:90 "12:00:00 90 1 90 then $long_widget"
excuses unlisted "its name cut shorter than that" SomeWidgetExte:90 "12:00:00 90 1 90 then $long_widget"
excuses unlisted "a widget that calls itself another" OtherWidget:90 "$there"
excuses unlisted "a widget that came later, before Claude Code" SomeWidget:90 "12:00:02 90 1 90 then $widget"
excuses unlisted "a widget that came after Claude Code" SomeWidget:90 "12:00:04 90 1 90 then $widget"
excuses unlisted "a widget, and Claude Code there at the first look" SomeWidget:90 "$there" '12:00:00 81 70 70 then /t/bin/claude'
excuses unlisted "a widget that Claude Code started" SomeWidget:90 "12:00:00 90 80 90 then $widget"
excuses unlisted "a widget that a shell started" SomeWidget:90 "12:00:00 90 70 90 then $widget"
excuses unlisted "a widget that a service started" SomeWidget:90 "12:00:00 90 91 90 then $widget" '12:00:00 91 1 91 then /usr/libexec/starter'
excuses unlisted "a service that a widget started" remindd:91 "$there" "12:00:00 91 90 91 then $service"
excuses unlisted "a widget in another's group" SomeWidget:90 "12:00:00 90 1 70 then $widget"
excuses unlisted "a widget in launchd's group" SomeWidget:90 "12:00:00 90 1 1 then $widget"
excuses unlisted "a widget that left its group" SomeWidget:90 "$there" "12:00:05 90 1 70 then $widget"
excuses unlisted "a widget that became another" SomeWidget:90 "$there" '12:00:05 90 1 90 then /t/other'
excuses unlisted "a widget that got another starter" SomeWidget:90 "$there" "12:00:05 90 80 90 then $widget"
excuses unlisted "a widget of another start" SomeWidget:90 "$there" "12:00:05 90 1 90 later $widget"
for path in $app/MacOS/Some /System/Applications/Mail.app/Contents/MacOS/Mail \
  /Applications/Some.app/Contents/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget \
  /Users/some/Applications/Some.app/Contents/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget "/t$widget" "/System/Volumes/Data$widget" \
  /Users/some$widget $app/PlugIns/SomeWidget.appex/Contents/MacOS/Other $app/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget.appex \
  $app/Library/SomeWidget.appex/Contents/MacOS/SomeWidget $app/PlugIns/MoreWidget.appex/Contents/MacOS/SomeWidget \
  $app/Extensions/SomeWidget.appex/Contents/MacOS/SomeWidget $app/PlugIns/SomeWidget.appex/Contents/SomeWidget \
  $app/PlugIns/SomeWidget.appex/Contents/MacOS/More/SomeWidget $app/PlugIns/More/SomeWidget.appex/Contents/MacOS/SomeWidget \
  $app/PlugIns/SomeWidget.app/Contents/MacOS/SomeWidget $app/PlugIns/SomeWidget/Contents/MacOS/SomeWidget \
  $app/PlugIns/../SomeWidget.appex/Contents/MacOS/SomeWidget $app/PlugIns/./SomeWidget.appex/Contents/MacOS/SomeWidget \
  $app//PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget /System/Applications/../PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget \
  /System/Applications/Some/Contents/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget \
  /System/Applications/More/Some.app/Contents/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget \
  $app/Applications/In.app/Contents/PlugIns/SomeWidget.appex/Contents/MacOS/SomeWidget \
  $app/PlugIns/osascript.appex/Contents/MacOS/osascript $app/PlugIns/python3.appex/Contents/MacOS/python3; do
  excuses unlisted "no widget of macOS, though there first: $path" "$(basename "$path" | cut -c1-15):90" "12:00:00 90 1 90 then $path"
done
excuses holds "two widgets that were both there" SomeWidget:90 "$there" "12:00:00 91 1 91 then $widget"
printf '%s\n' "$asks_on_purpose" "$first" "$(goes SomeWidget:90)" "$(goes SomeWidget:91)" "$last" > "$work/network"
expect holds "and both went out" network_word "$work/network" "$work/kept" "$work/programs"
printf '%s\n' '12:00:00 1 0 1 then /sbin/launchd' "$there" '12:00:03 80 1 80 then /t/bin/claude' "12:00:04 91 1 91 then $widget" > "$work/programs"
expect unlisted "two of one name, one of them later" network_word "$work/network" "$work/kept" "$work/programs"
expect unlisted "no records of the programs" network_word "$work/network" "$work/kept" "$work/nothing"
# Two of one name, and one of them Claude Code's.
printf '%s\n' '12:00:00 1 0 1 then /sbin/launchd' '12:00:03 80 1 80 then /t/bin/claude' "12:00:04 90 1 90 then $service" "12:00:04 95 80 80 then $service" > "$work/programs"
printf '%s\n' "$asks_on_purpose" "$first" "$(goes remindd:90)" "$(goes remindd:95)" "$last" > "$work/network"
expect unlisted "two of one name, one of them a child" network_word "$work/network" "$work/kept" "$work/programs"
expect "remindd 90: /usr/libexec/remindd < /sbin/launchd" "who was excused, and why" excused "$work/network" "$work/programs"

# A whole run's saved files, judged from the folder alone.
saved="$work/saved"
mkdir "$saved"
for name in contract contract-by-script; do
  rows 43 > "$saved/$name.txt"
  echo 0 > "$saved/$name-status.txt"
  echo 11.2 > "$saved/$name-seconds.txt"
done
echo "the script started 7 times and joined 7" >> "$saved/contract-by-script.txt"
echo '{"loggedIn": true, "authMethod": "claude.ai"}' | tee "$saved/login-before.txt" > "$saved/login-after.txt"
printf '%s\n' "$first" "$asks_on_purpose" "$last" > "$saved/network.txt"
cp "$work/kept" "$saved/network-errors.txt"
cp "$work/seen" "$saved/left-on-purpose.txt"
: > "$saved/left.txt"
accounts() { # how many that end as they should
  i=0
  while [ "$i" -lt "$1" ]; do echo "same|same"; i=$((i + 1)); done
}
accounts 9 > "$saved/accounts.txt"
expect holds "each account case has its word" account_word "$saved/accounts.txt"
{ accounts 8; echo "same|stopped first"; } > "$work/accounts"
expect broken "a plan that HyperMe no longer knows" account_word "$work/accounts"
{ accounts 8; echo "stopped first|same"; } > "$work/accounts"
expect broken "one that should have been stopped" account_word "$work/accounts"
{ accounts 8; echo "same|"; } > "$work/accounts"
expect broken "one that gave no answer" account_word "$work/accounts"
{ accounts 8; echo "|"; } > "$work/accounts"
expect broken "one without a word" account_word "$work/accounts"
accounts 8 > "$work/accounts"
expect broken "one was not asked" account_word "$work/accounts"
accounts 10 > "$work/accounts"
expect broken "one too many" account_word "$work/accounts"
expect void "no account was asked about" account_word "$work/empty"
whole() { judged "$1" 2> /dev/null | whole_word; }
expect passed "all seven hold" whole "$saved"
for name in contract.txt contract-status.txt contract-by-script.txt contract-by-script-status.txt \
  login-before.txt login-after.txt network.txt network-errors.txt left-on-purpose.txt left.txt accounts.txt; do
  mv "$saved/$name" "$work/away"
  expect "not passed" "$name was not saved" whole "$saved"
  mv "$work/away" "$saved/$name"
done
printf '%s\n' "$first" "$asks_on_purpose" "$child" "$last" > "$saved/network.txt"
expect "not passed" "an unknown program went out" whole "$saved"
printf '%s\n' "$first" "$asks_on_purpose" "$(goes remindd:90)" "$last" > "$saved/network.txt"
cp "$work/programs" "$saved/programs.txt"
expect passed "one that the records excuse" whole "$saved"
rm "$saved/programs.txt"
expect "not passed" "the programs were not saved" whole "$saved"
printf '%s\n' "$first" "$asks_on_purpose" "$child" "$last" > "$saved/network.txt"
known_programs="$known_programs curl"
expect passed "a person has said that it was not Claude Code's" whole "$saved"
five() { judged "$saved" | sed 1d | whole_word; }
expect "not passed" "one was not asked" five
expect "not passed" "nobody asked anything" whole_word < /dev/null

cat > "$work/sizes" << 'TRACE'
{"size":{"request":90,"run":90}}
{"row":{"name":"a rule","holds":true}}
{"size":{"request":1200,"run":1290}}
{"size":{"model_at_once":2}}
TRACE
expect "$(printf 'model_at_once 2\nrequest 1200\nrun 1290')" "the largest of each size, as a number" largest < "$work/sizes"

# What may be made public. No line of this file has the shape of a secret: each is put together here.
long=0123456789abcdefABCDEF0123456789
open="$work/open"
# A pair for this test alone.
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=test -keyout "$work/half" -out "$work/certificate" 2> /dev/null
RECORDS_FOR="$(cat "$work/certificate")"
export RECORDS_FOR
trace='{"row":{"name":"a rule","holds":true}}'
fresh() { # a run's folder with its saved files, judged as passed unless a word is given
  rm -rf "$open"
  mkdir "$open" "$open/bin"
  cp "$saved"/*.txt "$open/"
  echo "never" > "$open/bin/claude"
  printf '%s\n' "$first" "$asks_on_purpose" "$last" > "$open/network.txt"
  judged "$open" > "$open/judged.txt"
  if [ -n "${1:-}" ]; then echo "one more|$1" >> "$open/judged.txt"; fi
  printf '| a question | holds |\n\nVerdict: **passed**\n' > "$open/summary.md"
  echo "$trace" > "$open/contract-trace.txt"
  echo "$trace" > "$open/contract-by-script-trace.txt"
  echo "12:00:00 71 70 70 then /bin/a-program" > "$open/programs.txt"
  echo "71 a-program --with-words" > "$open/left.txt"
  printf 'BROKEN a rule\nit tried to reach example.com\n' >> "$open/contract.txt"
  GITHUB_STEP_SUMMARY="$work/page"
  export GITHUB_STEP_SUMMARY
  : > "$GITHUB_STEP_SUMMARY"
}
ends() { if made_public "$open" > "$work/said" 2>&1; then echo 0; else echo 1; fi; }
opened() { openssl smime -decrypt -binary -inform DER -inkey "$work/half" -in "$open/public/$1" 2> /dev/null || echo "not opened"; }
clear() { cat "$work/said" "$GITHUB_STEP_SUMMARY" "$open"/public/* | grep -acF -e "$trace" -e "$first" -e /bin/a-program -e "tried to reach" -e --with-words || true; }
readable() { find "$open/public" -type f ! -name '*.enc' -exec basename {} \; | sort | paste -sd ' ' -; }
is_public() { if [ -e "$open/public/$1" ]; then echo yes; else echo no; fi; }
page() { sed -n 's/^Verdict: //p' "$GITHUB_STEP_SUMMARY"; }

fresh
expect 0 "a run without a secret" ends
expect yes "its files are public" is_public contract.txt
expect no "the traces are not needed when it passed" is_public contract-trace.txt
expect no "nor encrypted" is_public contract-trace.txt.enc
expect yes "what used the network is public when it passed" is_public network.txt
expect no "the program is never public" is_public bin
fresh
echo "remindd 90: /usr/libexec/remindd < /sbin/launchd" > "$open/excused.txt"
expect 0 "a run that passed with one excused" ends
expect no "who was excused is not in clear, though it passed" is_public excused.txt
expect no "nor where each program is" is_public programs.txt
expect "$(cat "$open/programs.txt")" "the other half opens that too" opened programs.txt.enc
expect "$(cat "$open/excused.txt")" "the other half opens who was excused" opened excused.txt.enc
expect "**passed**" "the run's page has the summary" page
fresh void
expect 0 "a run that did not pass" ends
for name in contract contract-by-script; do
  expect no "$name: no clear trace is public" is_public "$name-trace.txt"
  expect "$trace" "$name: the other half opens the encrypted one" opened "$name-trace.txt.enc"
done
for name in network programs left contract contract-by-script; do
  expect no "$name: not public in clear" is_public "$name.txt"
  expect "$(cat "$open/$name.txt")" "$name: the other half opens the encrypted one" opened "$name.txt.enc"
done
expect 0 "nothing of a record is readable" clear
expect "judged.txt rules.txt summary.md" "only these can be read" readable
expect 1 "a broken rule is named" grep -cx "BROKEN a rule" "$open/public/rules.txt"
unsealed() { # why: no record goes, the rest does, and the log says so
  expect 1 "$1" ends
  expect 0 "$1: no record is public" count_public '*.enc'
  expect 0 "$1: nor in clear" clear
  expect "judged.txt rules.txt summary.md" "$1: the rest is" readable
  expect 1 "$1: the log says so" grep -c '^the records are not uploaded' "$work/said"
}
count_public() { find "$open/public" -name "$1" | wc -l | tr -d ' '; }
fresh void
RECORDS_FOR=""
unsealed "no certificate"
RECORDS_FOR="not one"
unsealed "a certificate that is none"
RECORDS_FOR="$(cat "$work/certificate")"
one_fails() ( # the second record cannot be encrypted, the first can
  # shellcheck disable=SC2329 # made_public calls it
  openssl() { case "$*" in *by-script*) return 1 ;; *) command openssl "$@" ;; esac; }
  unsealed "one of two cannot be encrypted"
  [ "$failures" -eq 0 ]
)
one_fails || failures=$((failures + 1))
fresh void
printf 'gh%s_%s\n' s "$long" >> "$open/contract-trace.txt"
expect 1 "a record that holds a secret" ends
expect no "stays out, encrypted too" is_public contract-trace.txt.enc
expect yes "and the other one goes" is_public contract-by-script-trace.txt.enc
fresh
rm "$open/judged.txt"
expect 0 "a run that ended early" ends
expect "$trace" "its traces go encrypted too" opened contract-trace.txt.enc
expect no "and never clear" is_public contract-trace.txt
fresh
for kind in oat01 api03 ort01; do printf 'plan=sk-%s-%s-invented-plan-for-a-test\n' ant "$kind"; done >> "$open/names.txt"
expect 0 "the run's own made-up logins" ends
expect yes "do not keep a file out" is_public names.txt

shape() { # kind text...: that text, put together, keeps its file out and is never said
  kind="$1"
  shift
  text="$(printf '%s' "$@")"
  fresh
  printf 'before %s after\n' "$text" >> "$open/network.txt"
  expect 1 "$kind: the run is not passed" ends
  expect no "$kind: the file stays out" is_public network.txt
  expect yes "$kind: the others are public" is_public contract.txt
  expect "**not passed**" "$kind: the page says so" page
  expect "- network.txt: $kind" "$kind: its name and kind are said" grep '^- ' "$work/said"
  expect 0 "$kind: its text is nowhere" count_of "$text"
}
count_of() { cat "$work/said" "$GITHUB_STEP_SUMMARY" "$open"/public/* | grep -cF -e "$1" || true; }
shape github gh s_ "$long"
shape github git hub_pat_ "$long"
shape signed-token ey J "$long"
shape model-key s k-ant-api03- "$long"
# In a trace a new line is written as two characters, and the second is a letter.
shape model-key 'a line\n' s k-ant-api03- "$long"
shape bearer Bea 'rer ' "$long"
shape bearer '"BEA' 'RER": "' "$long"
shape basic-login 'AUTHORIZATION: ba' 'sic ' "$long"
shape signed-address 'https://example.com/a?si' g= "$long"
shape signed-address 'a\u0026access_to' ken= "$long"
shape signed-address 'a%26si' g%3D "$long"
shape cloud-key AK IA 0123456789ABCDEF
shape private-key '-----BEG' 'IN RSA PRIV' 'ATE KEY-----'

fresh
printf 'gh%s_%s\n' s "$long" >> "$open/summary.md"
expect 1 "the summary itself holds one" ends
expect 0 "it is not on the page" count_of "$long"
expect 1 "but why it is missing is" grep -c '^- summary.md: github$' "$GITHUB_STEP_SUMMARY"
fresh
ln -s "$work/nowhere" "$open/gone.txt"
expect 1 "a file cannot be read" ends
expect no "nothing is public then" is_public contract.txt
fresh
broken() (
  # shellcheck disable=SC2329 # made_public calls it
  shapes() { :; }
  ends
)
expect 1 "the guard finds nothing any more" broken
expect no "nothing is public then either" is_public contract.txt
fresh
printf '%s\n' /usr/libexec/disk-image-of-a-long-name task-budgets-2026-03-13 TOKEN=marker-secret 'no Bearer authentication' >> "$open/programs.txt"
expect 0 "long names, ordinary words and the check's invented file are no secret" ends
fresh
late() ( # something writes to a file once it has been looked at
  # shellcheck disable=SC2329 # made_public calls it
  shapes() {
    case "$1" in
      */one) echo github ;;
      */network.txt) echo "a late line" >> "$open/network.txt" ;;
    esac
  }
  ends
)
expect 0 "a file grows meanwhile" late
expect 0 "what came later is not public" count_of "a late line"
nowhere() { if made_public "$work/nowhere" > /dev/null 2>&1; then echo 0; else echo 1; fi; }
expect 1 "there is no folder at all" nowhere
[ "$failures" -eq 0 ]
