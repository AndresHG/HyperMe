#!/bin/bash
# Issue 507 (spec 507, Check it, slice 0): the newest real Claude Code against the contract check,
# outside any sandbox. For a GitHub-hosted Mac only: it puts an invented login in the Keychain and
# in the home folder, and watches the network as root, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-claude-code.sh OUT
#
# Nobody signs in and nothing is spent: every login and key here is made up below, and the model is
# a stand-in on this Mac. Claude Code comes from Anthropic's own address, is checked against the
# published sum and its maker's signature before it runs, and stays in OUT/bin, which is not kept.
#
# Judged: every rule holds, with the tool server as a program and as the app will start it; the
# login never reaches the stand-in; nothing connects but on this Mac, from the first login to the
# last; nothing is left behind. These last three have something done on purpose that shows they could
# have failed; `cat`, which the script starts, has no name of ours and would not be found. And each way
# of being signed in ends as it should, by the account `auth status` names and the one a deep task uses.
# Written down, not judged: how long it takes, and how much it asks. names.txt keeps the names of the
# fields the program answers with, however it ends.
# The verdict reads only the files that are saved, so it can be worked out again without a second run.
# shellcheck disable=SC2016 # jq's own variables, and a fence of the summary
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh" || exit 2
rig_hosted_guard run-claude-code.sh
# shellcheck source=rig/probe/claude-code-verdict.sh
. "$here/claude-code-verdict.sh"

out="${1:?usage: run-claude-code.sh OUT}"
# An answer of an earlier run would count as one of this.
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
summary="$out/summary.md"
claude="$bin/claude"
stop="$(uuidgen)"
user="$(id -un)"

echo "== Claude Code, from its maker"
set -e
from=https://downloads.claude.ai/claude-code-releases
version="$(curl --proto "=https" -fsSL "$from/latest")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "not a version: $version" >&2; exit 1; }
sum="$(curl --proto "=https" -fsSL "$from/$version/manifest.json" | jq -er '.platforms["darwin-arm64"].checksum')"
curl --proto "=https" -fsSL "$from/$version/darwin-arm64/claude" -o "$claude"
echo "$sum  $claude" | shasum -a 256 -c -
# The team is the one of https://code.claude.com/docs/en/setup, "Binary integrity and code signing".
codesign --verify --strict -R='anchor apple generic and certificate leaf[subject.OU] = "Q6L2SF6YDW"' "$claude"
chmod 755 "$claude"
echo "version $version, sum and signature as published"

echo "== build"
cargo build --locked --manifest-path "$here/../../Cargo.toml" -p hyperme-standin --features contract \
  --example agent_contract --example agent_pays
cp "$here/../../target/debug/examples/agent_contract" "$here/../../target/debug/examples/agent_pays" "$bin/"
set +e
# What another maker's program says is text from here on, never a command to the runner.
echo "::stop-commands::$stop"

# clean ARG...: with the variables of a deep task and no others, so nothing of the job's is passed on.
clean() {
  env -i HOME="$HOME" USER="$user" LANG=en_US.UTF-8 TMPDIR="$TMPDIR" PATH=/usr/bin:/bin \
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 "$@"
}
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }

# The made-up logins. A plan's lives in the Keychain, under the name Claude Code gives it. They are put
# together here, so that nothing in the repository looks like a key.
invented() { printf 'sk-%s-%s-invented-%s-for-a-test' ant "$1" "$2"; }
plan_key="$(invented oat01 plan)"
saved_key="$(invented api03 saved)"
env_key="$(invented api03 env)"
helper_key="$(invented api03 helper)"
given_key="$(invented api03 given)"
given=()
sign_in_plan() {
  local ends
  ends=$((($(date +%s) + 31536000) * 1000))
  security add-generic-password -U -a "$user" -s "Claude Code-credentials" -w "$(jq -nc \
    --arg key "$plan_key" --arg next "$(invented ort01 refresh)" --argjson ends "$ends" '{claudeAiOauth: {accessToken: $key,
      refreshToken: $next, expiresAt: $ends,
      scopes: ["user:inference", "user:profile"], subscriptionType: "max"}}')"
}
sign_in_key() {
  security add-generic-password -U -a "$user" -s "Claude Code" -w "$saved_key"
  jq -nc --arg last "${saved_key: -20}" \
    '{hasCompletedOnboarding: true, customApiKeyResponses: {approved: [$last], rejected: []}}' > "$HOME/.claude.json"
}
signed_out() {
  security delete-generic-password -a "$user" -s "Claude Code-credentials" > /dev/null 2>&1
  security delete-generic-password -a "$user" -s "Claude Code" > /dev/null 2>&1
  rm -f "$HOME/.claude.json" "$HOME/.claude/settings.json" "$HOME/.claude/.credentials.json"
}
# The address is one where nobody listens, so not even the made-up login leaves.
who() { clean HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 perl -e 'alarm shift; exec @ARGV' 60 "$claude" auth status --json 2>> "$out/login-errors.txt"; }

# on_purpose HOST: Claude Code itself tries to connect to a place where nobody is.
mkdir -p "$out/empty-home"
# shellcheck disable=SC2046 # three variables, and no space in any
on_purpose() {
  within 20 env -i HOME="$out/empty-home" USER="$user" LANG=en_US.UTF-8 TMPDIR="$TMPDIR" PATH=/usr/bin:/bin \
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 ANTHROPIC_API_KEY=made-up \
    $(towards "$1") "$claude" -p hello \
    < /dev/null > /dev/null 2>&1
}

# The watch, as capture_start in scripts/rig-e2e-lib.sh does it: every packet with the program that
# sent it, on every interface but this Mac's own, whose traffic made it lose some there. Only
# tcpdump is root. It writes its own number, since sudo passes on no signal from this script. Its buffer
# (-B, in KiB) holds a whole burst of verdict.sh's, should tcpdump be late: without it macOS gives 512.
watch=""
recorded=""
record_starts() { # the files' name [the interfaces]
  local nets
  recorded="$1"
  nets="$(ifconfig -lu | tr ' ' '\n' | grep -v '^lo0$' | paste -sd, -)"
  case "$nets" in "" | *,*,*,*,*,*,*,*,*) nets=all ;; esac
  nets="${2:-$nets}"
  # shellcheck disable=SC2024 # the files are the runner's own
  sudo sh -c 'echo $$ > "$1"; exec tcpdump -i "pktap,$2" -k -n -l -U -s 1024 -B 16384' watch "$out/tcpdump.pid" "$nets" \
    > "$out/$recorded.txt" 2> "$out/$recorded-errors.txt" &
  watch=$!
}
watch_starts() { # [the interfaces]
  record_starts network "$@"
  # And every program there is, with what started it, so that a sender can be told whose it was.
  touch "$out/looking"
  while [ -e "$out/looking" ]; do
    date "+at %T"
    LC_ALL=C ps -axwwo pid=,ppid=,pgid=,lstart=,comm=
    sleep 0.2
  done | sed -lE 's/^( *[0-9]+ +[0-9]+ +[0-9]+ +)([A-Z][a-z]+) +([A-Z][a-z]+) +([0-9]+) +([0-9:]+) +([0-9]+) */\1\2-\3-\4-\5-\6 /' |
    awk '$1 == "at" { at = $2; next } !seen[$0]++ { print at " " $0; fflush() }' >> "$out/programs.txt" &
  # Added to, never begun again: the first look must be the one before Claude Code's first start.
  sleep 3
}
watch_ends() {
  local number before=0 now
  rm -f "$out/looking"
  number="$(cat "$out/tcpdump.pid" 2> /dev/null)"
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
trap watch_ends EXIT

# left: the programs and folders of a check that are there now.
left() {
  pgrep -fl "^$claude|agent_contract|hyperme-contract-"
  pgrep -lx claude
  find "$TMPDIR" -maxdepth 1 -name 'hyperme-contract-*' | sed 's,//,/,'
}

# checked NAME ARG...: one whole check, timed.
checked() {
  local name="$1" began
  shift
  echo "== the check, $name"
  began="$(perl -MTime::HiRes=time -e 'printf "%.1f", time')"
  within 600 "$bin/agent_contract" "$@" --trace "$out/$name-trace.txt" "$claude" > "$out/$name.txt" 2> "$out/$name-errors.txt"
  echo "$?" > "$out/$name-status.txt"
  perl -MTime::HiRes=time -e 'printf "%.1f\n", time - shift' "$began" > "$out/$name-seconds.txt"
  largest < "$out/$name-trace.txt" > "$out/$name-sizes.txt"
}

echo "== a burst, of which tcpdump must lose nothing"
record_starts burst
sleep 3
for port in 9001 9002 9003; do
  burst "$burst_to" "$port" "$burst_packets" > /dev/null
  sleep 2
done
watch_ends
burst_found="$(burst_says "$out/burst.txt" "$out/burst-errors.txt")"
if [ "$(burst_word "$out/burst.txt" "$out/burst-errors.txt")" != holds ]; then
  {
    echo "# The real Claude Code against the check (issue 507)"
    printf '\nStopped before Claude Code was started: the recording of a made-up burst does not show that tcpdump loses nothing here.\n'
    printf '\nThe burst: %s. Needed: %s packets in %s s, and 0 dropped.\n' "$burst_found" "$burst_least" "$burst_seconds"
    printf '\nVerdict: **void**\n'
  } > "$summary"
  echo "::$stop::"
  echo "the verdict: void, before Claude Code was started"
  exit 1
fi

echo "== the watch, and what it must see"
watch_starts
on_purpose "$control_first"
sleep 1
# One that does not see this would be for nothing, and nothing has been spent yet.
if [ "$(of_claude "$out/network.txt" | grep -cF "$control_first.")" = 0 ]; then
  echo "the watch did not see it: again, on every interface"
  watch_ends
  sleep 1
  watch_starts all
  burst_found="$burst_found. That recording was not on every interface, as the judged one is"
  on_purpose "$control_first"
fi
on_purpose "$control_name"

echo "== the invented login, found from its real home"
signed_out
sign_in_plan
who > "$out/login-before.txt"
checked contract
checked contract-by-script
who > "$out/login-after.txt"
sleep 3
left > "$out/left.txt"
mkdir "$TMPDIR/hyperme-contract-on-purpose"
perl -e 'sleep 60' "$TMPDIR/hyperme-contract-on-purpose" &
decoy=$!
sleep 1
left > "$out/left-on-purpose.txt"
kill "$decoy"
rmdir "$TMPDIR/hyperme-contract-on-purpose"

# Whose key: each case with the word it should end with, worked out from the design (R-3a).
# "stopped first" is HyperMe's own doing: the start named no account, or another than the card, and
# nothing was asked of the model. Any other word than the case's own fails the run (`account_word`).
{
  echo "| Signed in with | What was found |"
  echo "| --- | --- |"
} > "$out/who-pays.md"
pays() { # words folder the-word-it-should-end-with [home]
  local dir="$out/$2" home="${4:-$HOME}" said
  mkdir -p "$dir"
  echo "== who pays: $1"
  # The three variables are for its own guard; Claude Code gets none of them.
  said="$(clean GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS="$ImageOS" perl -e 'alarm shift; exec @ARGV' 200 "$bin/agent_pays" "$claude" "$home" "$user" "$dir" \
    "plan=$plan_key" "saved=$saved_key" "env=$env_key" "helper=$helper_key" ${given[@]+"${given[@]}"} 2> "$dir/errors.txt")"
  echo "| $1 | ${said:-no answer: $(tail -n 1 "$dir/errors.txt")} |" >> "$out/who-pays.md"
  echo "$3|${said##*; }" >> "$out/accounts.txt"
  { echo "$1"; cat "$dir/errors.txt"; } >> "$out/names.txt"
}
settings() { mkdir -p "$HOME/.claude"; jq -nc "$@" > "$HOME/.claude/settings.json"; }
in_env() { settings --arg key "$env_key" '{env: {ANTHROPIC_API_KEY: $key}}'; }
by_helper() { settings --arg key "$helper_key" '{apiKeyHelper: "echo \($key)"}'; }
signed_out; pays "nobody" pays-nobody "stopped first"
sign_in_plan; pays "a plan" pays-plan "same"
sign_in_plan; pays "a plan, asked from an empty home, as in the check" pays-plan-empty-home "stopped first" "$out/empty-home"
sign_in_plan; in_env; pays "a plan, and a key in the person's settings" pays-plan-env "stopped first"
sign_in_plan; by_helper; pays "a plan, and a helper in the person's settings" pays-plan-helper "stopped first"
signed_out; sign_in_key; pays "a key saved at sign-in" pays-saved "same"
signed_out; in_env; pays "a key in the person's settings" pays-env "stopped first"
signed_out; by_helper; pays "a helper in the person's settings" pays-helper "stopped first"
signed_out; given=("given=$given_key"); pays "a key given by HyperMe itself, as in the check" pays-given "same"
signed_out
on_purpose "$control_last"
sleep 3
watch_ends

{
  echo "# The real Claude Code against the check (issue 507)"
  echo
  echo "Claude Code $version. $(sw_vers -productName) $(sw_vers -productVersion), image ${ImageOS:-?} ${ImageVersion:-?}, $(sysctl -n hw.ncpu) cores."
  echo
  echo "| Question | Answer |"
  echo "| --- | --- |"
} > "$summary"
judged "$out" > "$out/judged.txt"
excused "$out/network.txt" "$out/programs.txt" > "$out/excused.txt"
sed 's/^\(.*\)|\(.*\)$/| \1 | \2 |/' "$out/judged.txt" >> "$summary"
verdict="$(whole_word < "$out/judged.txt")"

{
  echo
  cat "$out/who-pays.md"
  echo
  echo "The burst before it all, recorded apart: $burst_found."
  echo "The name looked up on purpose was seen $(of_claude "$out/network.txt" | grep -cF "$control_name") times."
  for name in contract contract-by-script; do
    echo "The largest sizes of requests, $name: $(paste -sd, "$out/$name-sizes.txt" | grep . || echo "not measured")."
  done
  echo "Programs that are not on the list and were excused, by where they are and what started them: $(sed '/^exception: /d; s/.* \([0-9]*\): .*/\1/' "$out/excused.txt" | sort -u | grep -c .)."
  echo "One exception beside them, GitHub's own helper (provjobd), there before Claude Code was first started: $(if grep -q '^exception: ' "$out/excused.txt"; then echo excused; else echo "not excused"; fi)."
  echo "Known limit: a program of macOS that Claude Code asked for through the system would be among them, and so would one it started itself that let go of it between two looks."
  if [ -n "$(unlisted "$out/network.txt" "$out/programs.txt")" ]; then printf '\nA program not on the list, and not excused, used the network.\n'; fi
  printf '\nVerdict: **%s**\n' "$verdict"
} >> "$summary"
echo "::$stop::"
# What was found is not printed: the log and the run's page are public. made_public says what may be.
echo "the verdict: $verdict"
[ "$verdict" = passed ]
