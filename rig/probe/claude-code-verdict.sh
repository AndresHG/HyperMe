# shellcheck shell=sh
# Issue 507 (spec 507, Check it, AC-15): what rig/probe/run-claude-code.sh found, a word for each
# question. Sourced; tested by test-claude-code-verdict.sh. `void` means that the run could not have
# seen a fault, so it says nothing; it counts as badly as `broken`.

# The rows of the check on the code this was written for. One fewer is a check that lost a rule.
contract_rows=43

# contract_word STATUS FILE: did every rule hold? FILE is what agent_contract printed.
contract_word() {
  if [ ! -s "$2" ]; then echo void; return; fi
  if [ "$1" = 0 ] && [ "$(grep -c '^ok     ' "$2")" = "$contract_rows" ] && ! grep -q '^BROKEN ' "$2"; then
    echo holds
  else
    echo broken
  fi
}

# script_word FILE: did Claude Code start the tool server's script, and did each start get through?
script_word() {
  sed -n 's/^the script started \([0-9]*\) times and joined \([0-9]*\)$/\1 \2/p' "$1" 2> /dev/null | {
    read -r started joined || { echo void; return; }
    if [ "$started" -gt 0 ] && [ "$started" = "$joined" ]; then echo holds; else echo broken; fi
  }
}

# login_word BEFORE AFTER FILE...: did the invented login stay away from the stand-in model? BEFORE
# and AFTER are `auth status` from the real home, which must have found the login both times.
login_word() {
  for said in "$1" "$2"; do
    if ! jq -e '.loggedIn == true and .authMethod == "claude.ai"' "$said" > /dev/null 2>&1; then echo void; return; fi
  done
  shift 2
  for said in "$@"; do
    if [ ! -s "$said" ]; then echo void; return; fi
    if grep -q '^ANOTHER KEY ' "$said"; then echo broken; return; fi
  done
  echo holds
}

# left_word CONTROL FILE: was anything left behind? CONTROL is the same listing, taken while a program
# and a folder were left on purpose; both must be in it. FILE must be there, empty or not.
left_word() {
  if ! grep -q '^[0-9][0-9]* .*hyperme-contract-on-purpose' "$1" 2> /dev/null ||
    ! grep -q '^/.*hyperme-contract-on-purpose$' "$1" || [ ! -f "$2" ]; then
    echo void
  elif [ -s "$2" ]; then echo broken; else echo holds; fi
}

# The two addresses the connections made on purpose go to. Kept for documents: nobody is there.
control_first=192.0.2.1
control_last=198.51.100.1
# A name that nobody has, looked up on purpose. Not one in `.invalid`: a Mac need not ask anybody for those.
control_name=on-purpose.example.com
# towards HOST: what sends Claude Code there, with a proxy or without: which it uses is its own choice.
towards() { echo "ANTHROPIC_BASE_URL=http://$1:9 HTTP_PROXY=http://$1:9 HTTPS_PROXY=http://$1:9"; }

# Before the recording that is judged, one of its own shows that a flood does not make tcpdump lose any:
# the run of 30 December 2026 lost 1059 packets when about 12200 came in half a second. Made-up bytes, to
# a third address where nobody is. Of the 13000 sent, 12500 must be seen; tcpdump may lose none. Its buffer
# holds them all: 13000 of at most 1100 bytes are 14.3 MB, and -B 16384 (KiB) is 16.8 MB.
burst_to=203.0.113.1
# shellcheck disable=SC2034 # record-lib.sh sends them
burst_packets=13000
burst_least=12500
burst_seconds=0.5

# burst TO PORT COUNT: two senders at once, each with a socket of its own, send COUNT packets of 1400 made-up
# bytes between them as fast as they can. Says how many went, and fails when that is not all of them: also
# when the second one, which is waited for, ended early. One alone needed 0.54 s for the 13000 on GitHub's
# Mac (run 52722263988). More than 13000 would only take longer: a burst is timed from its first packet to its last.
# They may not pass the first router. A full queue is waited for, but not for ever.
burst() {
  perl -MSocket -e '
    my ($to, $port, $count) = @ARGV;
    sub sends {
      my $count = shift;
      alarm 20;
      socket(my $socket, PF_INET, SOCK_DGRAM, 0) or warn("no socket: $!\n"), return 0;
      setsockopt($socket, IPPROTO_IP, IP_TTL, 1) or warn("no limit: $!\n"), return 0;
      my $where = sockaddr_in($port, inet_aton($to));
      my ($sent, $waits) = (0, 0);
      while ($sent < $count && $waits < 20000) {
        if (send($socket, "x" x 1400, 0, $where)) { $sent++ } else { $waits++; select(undef, undef, undef, 0.0002) }
      }
      return $sent;
    }
    my $half = int($count / 2);
    my $second = open(my $says, "-|") // die "no second sender: $!\n";
    if (!$second) { print sends($half), "\n"; exit }
    my $sent = sends($count - $half);
    $sent += <$says> // 0;
    my $ended = close($says);
    print "$sent\n";
    exit($ended && $sent == $count ? 0 : 1);' "$@"
}
# bursts FILE: "packets seconds interface" of each burst in tcpdump's text, one a port, the best first:
# those that are large enough, and of them the fastest.
bursts() {
  [ -r "$1" ] || return 0
  LC_ALL=C awk -v to="> $burst_to." -v least="$burst_least" '
    (at = index($0, to)) && /^[0-9:.]+ \([^)]*, out[,)]/ && !/^[^ ]+ \(lo0,/ {
      port = substr($0, at + length(to)); sub(/[^0-9].*/, "", port)
      on = $2; gsub(/[(,]/, "", on)
      split($1, clock, ":")
      t = clock[1] * 3600 + clock[2] * 60 + clock[3]
      way = port " " on
      if (!(way in count)) first[way] = t
      count[way]++
      last[way] = t
    }
    END {
      for (way in count) {
        long = last[way] - first[way]
        if (long < 0) long += 86400
        split(way, part, " ")
        printf "%d %d %.6f %s\n", (count[way] >= least), count[way], long, part[2]
      }
    }' "$1" | LC_ALL=C sort -k1,1nr -k3,3n | cut -d ' ' -f 2-
}
# burst_word FILE ERRORS: did a whole burst come through, fast enough, with nothing lost in all of the
# recording? FILE and ERRORS as for network_word. There is no `broken`: a run without this says nothing.
burst_word() {
  if ! grep -q '^0 packets dropped by kernel' "$2" 2> /dev/null; then echo void; return; fi
  received="$(sed -n 's/^\([0-9]*\) packets received by filter.*/\1/p' "$2")"
  if [ "${received:-0}" -lt "$burst_least" ]; then echo void; return; fi
  bursts "$1" | LC_ALL=C awk -v least="$burst_least" -v most="$burst_seconds" '
    NR == 1 && $1 >= least && $2 <= most { good = 1 }
    END { print good ? "holds" : "void" }'
}
# burst_says FILE ERRORS: the same in numbers, for the summary.
burst_says() {
  seen="$(bursts "$1" | LC_ALL=C awk 'NR == 1 { printf "%d packets in %.2f s on %s", $1, $2, $3 }')"
  counts="$(grep -E '^[0-9]+ packets ' "$2" 2> /dev/null | paste -sd, - | sed 's/,/, /g')"
  echo "${seen:-no burst was seen}; ${counts:-tcpdump said nothing}"
}

# Programs of macOS and of GitHub's runner that use the network by themselves, as tcpdump cuts
# their names. One that is not here has to be excused by what the records say of it (`excuse`), or a
# person has to look: it may be a program Claude Code started.
known_programs='Runner.Listener Runner.Worker mDNSResponder apsd timed trustd nsurlsessiond syspolicyd
  AssetCacheLocato mobileassetd softwareupdated rapportd sharingd identityservices configd
  kernel_task cloudd parsecd netbiosd locationd geod remoted dhcp6d ntpd'

# network_word FILE ERRORS PROGRAMS: did Claude Code, or a program it may have started, send anything but to
# this Mac? FILE is tcpdump's text with the names of the programs, ERRORS what it said at its end,
# PROGRAMS the programs that were there, as `origins` reads them.
# Both connections made on purpose, before and after everything, and the question for the name must be in
# FILE under Claude Code's name, and tcpdump must say that it lost nothing. `unlisted`: a program nobody
# knows, and that nothing excuses, sent something.
network_word() {
  for control in "$control_first" "$control_last"; do
    if [ "$(of_claude "$1" | grep -cF "$control.")" = 0 ]; then echo void; return; fi
  done
  if [ "$(of_claude "$1" | grep -cF "? $control_name.")" = 0 ]; then echo void; return; fi
  if ! grep -q '^0 packets dropped by kernel' "$2" 2> /dev/null; then echo void; return; fi
  if [ -n "$(leaks "$1")" ]; then echo broken
  elif [ -n "$(unlisted "$1" "${3:-/dev/null}")" ]; then echo unlisted
  else echo holds; fi
}
# What left this Mac: "(en0, proc curl:4001, eproc claude:80, svc BE, out) IP ...".
sent() { grep -E '^[^(]*\([^)]*, out[,)]' "$1" 2> /dev/null | grep -v '^[^(]*(lo0,'; }
of_claude() { sent "$1" | grep -E 'proc claude:[0-9]'; }
# leaks FILE: what Claude Code sent, but for what was made on purpose.
leaks() { of_claude "$1" | grep -vF -e "$control_first." -e "$control_last." -e "$control_name"; }
# strangers FILE: "number name" of every program that sent something, or for which it was sent, and is
# neither Claude Code nor known. A line that left this Mac and whose sender can't be read, because it has
# none or a name with a sign of tcpdump's own in it, is `0 unreadable`: nothing excuses that.
# An empty name before a number is one of those: the system writes it when it knows the program that a packet
# was sent for by an identifier only, and the number is then the sender's own.
strangers() {
  # Read to its end: a grep that stops at the first one breaks the pipe, which `pipefail` takes for a no.
  if [ "$(grep -aE ', out[,)]' "$1" 2> /dev/null | grep -av '^[^ ]* (lo0,' |
    grep -avcE '^[^ ]+ \([^ ,():]+((, e?proc [^:,)]+:[0-9]+)+|, proc :0(, eproc :0)?)(, svc [^ ,)]+)?, out[,)]')" != 0 ]; then echo "0 unreadable"; fi
  sent "$1" | grep -oE 'proc [^:,)]+:[0-9]+' | sed 's/^proc \(.*\):\([0-9]*\)$/\2 \1/' | LC_ALL=C sort -u |
    while read -r number program; do
      case " claude $(echo "$known_programs" | tr -s ' \n' '  ') " in
        *" $program "*) ;;
        *) echo "$number $program" ;;
      esac
    done
}
# unlisted FILE [PROGRAMS]: the names of those that nothing in PROGRAMS excuses. One of two programs
# with a name is enough.
unlisted() {
  strangers "$1" | while read -r number program; do
    [ -n "$(excuse "$number" "$program" "${2:-/dev/null}")" ] || echo "$program"
  done | LC_ALL=C sort -u
}
# excused FILE PROGRAMS: the others, each with where it is and what started it.
excused() {
  strangers "$1" | while read -r number program; do excuse "$number" "$program" "$2"; done | LC_ALL=C sort -u
}

# excuse NUMBER NAME PROGRAMS: "remindd 457: /usr/libexec/remindd < /sbin/launchd" when the records show
# that the program is not Claude Code's, and nothing when they do not (the coordinator's rule, 27 December
# 2026). All of it must be seen, for the program and for each that started it, up to launchd:
# - its whole path, in a folder of services that System Integrity Protection keeps, and the same all along.
#   `ps` says the name a program gives itself, so it must end in the name the kernel told tcpdump;
# - that it leads its own group: one that launchd has, but in another's group, was left by its starter;
# - that it is no general tool, which goes where it is told.
# Or it is GitHub's agent at its one path, or the one exception: the helper that the agent starts through
# sudo from a temporary folder, `provjobd` and digits. Both must have been there at the watch's first
# look, before Claude Code was started for the first time on that Mac.
# Or it is a widget of one of macOS's own apps, at its one kind of path and in a group of its own, which launchd
# itself started and which was there at that first look too. The app's main program is not excused.
# A program is its number and its start time, so a later one with the number or the name is another.
# Known limit: a program of macOS that Claude Code asked for through the system is started by launchd,
# and so is one that let go of its starter between two looks. Neither can be told from macOS's own.
# Nor can it be told whether something asked a widget that was there first to connect.
excuse() {
  [ -r "$3" ] || return 0
  awk -v number="$1" -v name="$2" '
    function base(path) { sub(/^.*\//, "", path); return path }
    # The folders of services. Those of commands (/bin, /usr/bin) are not here, nor those of apps.
    function kept(path) {
      return path ~ /^(\/System\/Cryptexes\/[A-Za-z]+)?(\/usr\/libexec|\/System\/Library)\/./ &&
        path !~ /\/(\.\.?)?\// && path !~ /\/(bin|sbin|Applications)\//
    }
    function before(n) { return (n in at) && !(n in moved) && since[n] == first && claude && !early }
    function widget(n,  inside, app) {
      inside = "/Contents/PlugIns/" base(at[n]) ".appex/Contents/MacOS/" base(at[n])
      app = substr(at[n], 1, length(at[n]) - length(inside))
      return app inside == at[n] && app ~ /^\/System\/Applications\/[^\/]+\.app$/ &&
        before(n) && parent[n] == 1 && !(n in elsewhere)
    }
    function agent(n) { return before(n) && at[n] == "/opt/hca/hosted-compute-agent" }
    function general(path) {
      path = tolower(path)
      return path ~ /\/(python|ruby|perl|tcl|tk|javascriptcore|webkit|osakit|applescriptkit|automator)[^\/]*\// ||
        base(path) ~ /^(sh|bash|zsh|csh|tcsh|ksh|dash|env|sudo|awk|expect|open|curl|nscurl|wget|nc|ncat|netcat|socat|telnet|ftp|tftp|scp|openssl|php|node|jsc|java|osascript|launchctl)$/ ||
        base(path) ~ /^(ssh|sftp|rsync|python|perl|ruby|tcl|wish|git|swift|osa|applescript|automator|com\.apple\.webkit)/
    }
    {
      if (NR == 1) first = $1
      path = $0
      sub(/^[^ ]+ +[0-9]+ +[0-9]+ +[0-9]+ +[^ ]+ */, "", path)
      n = $2
      if (base(path) == "claude") { claude = 1; if ($1 == first) early = 1 }
      if (!(n in since)) { since[n] = $1; parent[n] = $3; start[n] = $5 }
      if (parent[n] != $3 || start[n] != $5) moved[n] = 1
      # launchd starts a program in its own group, and one that ends has only its short name left.
      if ($4 != n && $4 != 1) grouped[n] = 1
      if ($4 != n) elsewhere[n] = 1
      if (!(n in at)) at[n] = path
      else if (path != at[n] && path != "<defunct>" && path != "(" substr(base(at[n]), 1, length(path) - 2) ")") moved[n] = 1
    }
    END {
      if (!(number in at) || (number in moved) || length(name) < 15 && base(at[number]) != name ||
        substr(base(at[number]), 1, length(name)) != name) exit
      line = name " " number ": " at[number]
      if (agent(number)) { print line; exit }
      if (at[number] ~ /^\/var\/folders\/[^\/]+\/[^\/]+\/T\/provjobd[0-9]+$/ && before(number)) {
        by = parent[number]
        if (before(by) && at[by] == "sudo" && agent(parent[by])) print "exception: " line " < sudo < " at[parent[by]]
        exit
      }
      for (step = 0; step < 20; step++) {
        if (!(number in at) || (number in moved)) exit
        if (number == 1) { if (step && at[1] == "/sbin/launchd" && parent[1] == 0) print line; exit }
        if (!kept(at[number]) && !(step == 0 && widget(number)) || general(at[number]) || (number in grouped)) exit
        number = parent[number]
        line = line " < " ((number in at) ? at[number] : "")
      }
    }' "$3"
}

# origins NETWORK PROGRAMS: for each unlisted program, where it is and what started it, up to the
# first program of all: "curl 81, group 80: /usr/bin/curl < /t/claude < /sbin/launchd". PROGRAMS has
# a line "time number parent group start path" for each program seen, the time being the watch's first
# sight of it and the start what `ps` says, in one word. macOS
# gives a program to launchd once what started it has ended, so the first other parent counts, or
# else the head of its group. One that came and went between two looks is `not seen`, and then only
# the times can say whose it was.
origins() {
  unlisted "$1" | while read -r program; do
    sent "$1" | sed -n "s/.*proc $program:\([0-9]*\)[^0-9].*/\1/p" | sort -u | while read -r number; do
      echo "$program $(line_of "$number" "$2")"
    done
  done
}
line_of() {
  awk -v number="$1" '
    {
      if ($3 != 1 && !($2 in parent)) parent[$2] = $3
      if ($4 != $2 && !($2 in head)) head[$2] = $4
      group[$2] = $4
      path = $0
      sub(/^[^ ]+ +[0-9]+ +[0-9]+ +[0-9]+ +[^ ]+ */, "", path)
      at[$2] = path
    }
    END {
      line = number ((number in group) ? ", group " group[number] : "") ": "
      for (step = 0; step < 20; step++) {
        line = line (step ? " < " : "") ((number in at) ? at[number] : "not seen")
        if (!(number in at) || number == 1) break
        number = (number in parent) ? parent[number] : (number in head) ? head[number] : 1
      }
      print line
    }' "$2"
}

# largest: the largest of each number that a check's trace has about its requests, from its input. The
# limits of the stand-in are set from them (specs/507-check-it, R-27).
largest() {
  jq -nr '[inputs | .size // empty | to_entries[]] | group_by(.key)[] | "\(.[0].key) \(map(.value) | max)"'
}

# The cases of who pays that the run goes through.
account_cases=9

# account_word FILE: did each case end with the word it should? FILE has a line "word it should|word it had"
# for each. "stopped first" is right where the start names no account, or another than the card does. For
# a plan it would mean that HyperMe no longer knows a plan when it sees one.
account_word() {
  if [ ! -s "$1" ]; then echo void; return; fi
  awk -F'|' -v cases="$account_cases" '
    NF == 2 && $1 != "" && $1 == $2 { good++ }
    END { print (NR == cases && good == cases) ? "holds" : "broken" }' "$1"
}

# judged FOLDER: the seven questions the run asks, each with its word, from the files it saved and from
# nothing else. So the verdict can be worked out again from the artifact, on any machine, once a
# person has said whose an unlisted program was:
#   . rig/probe/claude-code-verdict.sh; judged FOLDER; judged FOLDER | whole_word
judged() {
  echo "Every rule holds ($(cat "$1/contract-seconds.txt") s)|$(contract_word "$(cat "$1/contract-status.txt")" "$1/contract.txt")"
  echo "The same a second time ($(cat "$1/contract-by-script-seconds.txt") s)|$(contract_word "$(cat "$1/contract-by-script-status.txt")" "$1/contract-by-script.txt")"
  echo "Each start of the script got through|$(script_word "$1/contract-by-script.txt")"
  echo "A login of the person's stays away from the stand-in|$(login_word "$1/login-before.txt" "$1/login-after.txt" "$1/contract.txt" "$1/contract-by-script.txt")"
  echo "Claude Code, and what it starts, connects to this Mac only|$(network_word "$1/network.txt" "$1/network-errors.txt" "$1/programs.txt")"
  echo "Nothing is left behind|$(left_word "$1/left-on-purpose.txt" "$1/left.txt")"
  echo "HyperMe knows who pays, or stops before the task|$(account_word "$1/accounts.txt")"
}

# whole_word: the verdict over the lines of `judged`. A question that was not asked is no yes.
whole_word() {
  awk -F'|' '$NF == "holds" { good++ } END { print (NR == 7 && good == 7) ? "passed" : "not passed" }'
}

# shapes FILE: the kinds of secret whose shape is in FILE, one a line, and never any of its text. The
# run's own made-up logins do not count. Fails when FILE cannot be read.
shapes() (
  LC_ALL=C
  export LC_ALL
  looked="$(mktemp)" || exit 2
  trap 'rm -f "$looked"' EXIT
  sed -E 's/sk-ant-[a-z0-9]+-invented-[a-z]+-for-a-test//g' "$1" > "$looked" 2> /dev/null || exit 2
  while read -r kind pattern; do
    seen=0
    grep -aEq -e "$pattern" "$looked" || seen=$?
    case $seen in
      0) echo "$kind" ;;
      1) ;;
      *) exit 2 ;;
    esac
  done << 'KINDS'
github gh[a-z]_[A-Za-z0-9]{10,}|github_pat_[A-Za-z0-9_]{10,}
signed-token eyJ[A-Za-z0-9_-]{10,}
model-key (^|[^A-Za-z0-9]|\\[nrt])sk-[A-Za-z0-9_-]{16,}
bearer [Bb][Ee][Aa][Rr][Ee][Rr]"?[ :]+"?[A-Za-z0-9._~+/=-]{20,}
basic-login [Bb][Aa][Ss][Ii][Cc] +[A-Za-z0-9+/]{20,}
signed-address ([Ss]ig|[Ss]ignature|[Tt]oken|X-Amz-Credential)(=|%3D)[^ &"]{6,}
cloud-key A[KS]IA[0-9A-Z]{12,}
private-key BEGIN [A-Z ]*PRIVATE
KINDS
)

# encrypted FILE TO: FILE for the holder of the other half of RECORDS_FOR, and for nobody else. To read
# it: openssl smime -decrypt -binary -inform DER -inkey THE_OTHER_HALF -in TO
encrypted() (
  certificate="$(mktemp)" || exit 1
  trap 'rm -f "$certificate"' EXIT
  printf '%s\n' "${RECORDS_FOR:-}" > "$certificate" || exit 1
  openssl smime -encrypt -binary -aes256 -outform DER -in "$1" -out "$2" "$certificate" && [ -s "$2" ]
)

# made_public FOLDER: copies what may be seen by anyone into FOLDER/public, which is all that is uploaded,
# and shows the summary on the run's page. A file with the shape of a secret stays out whole: its name
# and the kind are said, and the run has not passed. When this cannot look, there is no such folder.
# Of a run that did not pass only the summary, the answers and the rules with their results can be read;
# all else is its records, encrypted for the certificate in RECORDS_FOR. When that fails, none of them
# goes, and the log says so. Of a run that passed, the traces do not go at all, and
# where each program is, excused or not (excused.txt, programs.txt), goes encrypted all the same.
made_public() (
  out="$1"
  part="$out/public.part"
  nothing() {
    rm -rf "$part" "$out/public"
    echo "nothing is made public: $1"
    exit 1
  }
  rm -rf "$part" "$out/public" || nothing "an old folder stays"
  mkdir "$part" || nothing "no folder"
  records="$(mktemp -d)" || nothing "no folder for the records"
  trap 'rm -rf "$records"' EXIT
  # It must find one that is there, or finding none would mean nothing.
  printf '%s%s_%s\n' g hp 0123456789abcdef > "$part/one" || nothing "no file"
  [ "$(shapes "$part/one")" = github ] || nothing "the guard finds nothing"
  rm "$part/one" || nothing "a file stays"
  word=""
  if [ -r "$out/judged.txt" ]; then word="$(whole_word < "$out/judged.txt")"; fi
  left_out=""
  for file in "$out"/*.md "$out"/*.txt; do
    [ -e "$file" ] || [ -L "$file" ] || continue
    name="${file##*/}"
    to="$part"
    case "$word $name" in
      "passed "*-trace.txt) continue ;;
      *" excused.txt" | *" programs.txt") to="$records" ;;
      "passed "* | *" summary.md" | *" judged.txt") ;;
      *) to="$records" ;;
    esac
    # The copy is looked at, not the file: something may still be writing to that.
    cp "$file" "$to/$name" || nothing "$name cannot be copied"
    found="$(shapes "$to/$name")" || nothing "$name cannot be read"
    if [ -n "$found" ]; then
      rm "$to/$name" || nothing "$name stays"
      left_out="$left_out- $name: $(echo "$found" | paste -sd ' ' -)
"
    fi
  done
  for name in contract contract-by-script; do
    [ -e "$records/$name.txt" ] || continue
    { echo "$name" && sed -nE '/^(ok|BROKEN) /p' "$records/$name.txt"; } >> "$part/rules.txt" || nothing "no rules"
  done
  sealed=yes
  for file in "$records"/*.md "$records"/*.txt; do
    [ -e "$file" ] || continue
    encrypted "$file" "$file.enc" || sealed=no
  done
  for file in "$records"/*.enc; do
    [ "$sealed" = yes ] && [ -e "$file" ] || continue
    cp "$file" "$part/" || nothing "a record cannot be copied"
  done
  if [ -n "$left_out" ]; then
    if [ -e "$part/summary.md" ]; then
      sed 's/^Verdict: .*/Verdict: **not passed**/' "$part/summary.md" > "$part/again" || nothing "no summary"
      mv "$part/again" "$part/summary.md" || nothing "no summary"
    fi
    printf '\nNot passed: left out for the shape of a secret:\n\n%s' "$left_out" >> "$part/summary.md" || nothing "no summary"
  fi
  mv "$part" "$out/public" || nothing "no folder"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ] && [ -e "$out/public/summary.md" ]; then
    cat "$out/public/summary.md" >> "$GITHUB_STEP_SUMMARY"
  fi
  if [ "$sealed" = no ]; then echo "the records are not uploaded: they could not be encrypted"; fi
  if [ -n "$left_out" ]; then printf 'left out:\n%s' "$left_out"; fi
  if [ "$sealed" = no ] || [ -n "$left_out" ]; then exit 1; fi
  echo "looked at and made public: $(find "$out/public" -type f | wc -l | tr -d ' ') files"
)
