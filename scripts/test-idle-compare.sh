#!/bin/sh
# `pass` and `fail` only print and count, and `pass` cannot fail, so `test && pass || fail` is an
# if-then-else here.
# shellcheck disable=SC2015
# T-9 AC-3: scripts/idle-compare.sh, given stand-in bundles of each kind and stand-in samples,
# refuses what it must refuse, and is red only when the after build is worse beyond the measured
# spread. Starts no app: the samples come from HM_IDLE_SAMPLER. Runs on Linux and macOS.
#
#   sh scripts/test-idle-compare.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
compare="$root/scripts/idle-compare.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
pass() { echo "ok: $*"; }

# bundle NAME IDENTIFIER WITH_T1: a stand-in .app as bundle-macos.sh writes it.
bundle() {
  b="$work/$1.app"
  mkdir -p "$b/Contents/MacOS"
  cat > "$b/Contents/Info.plist" <<PLIST
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$2</string>
  <key>HyperMeGitCommit</key><string>$1</string>
</dict>
</plist>
PLIST
  if [ "$3" = yes ]; then
    printf '#!/bin/sh\n# HYPERME_REQUIRE_TEST_COPY\nexit 0\n' > "$b/Contents/MacOS/hyperme"
  else
    printf '#!/bin/sh\nexit 0\n' > "$b/Contents/MacOS/hyperme"
  fi
  chmod +x "$b/Contents/MacOS/hyperme"
  echo "$b"
}
dev_a=$(bundle dev-a org.hyperme.HyperMe.dev yes)
dev_b=$(bundle dev-b org.hyperme.HyperMe.dev yes)
old=$(bundle old org.hyperme.HyperMe.dev no)
installed=$(bundle installed org.hyperme.HyperMe yes)
cand=$(bundle 0123456 org.hyperme.HyperMe.dev yes)
dirty=$(bundle 0123456-dirty org.hyperme.HyperMe.dev yes)

# The stand-in sampler: round N of SIDE prints line N of $work/samples/SIDE
# ("cpu_seconds footprint_start_kib footprint_end_kib wakeups").
# Round 0 (the before build's unmeasured first round) prints $work/samples/warm if there is one.
cat > "$work/sampler" <<'SH'
#!/bin/sh
if [ "$3" = 0 ]; then
  if [ -f "$SAMPLES/warm" ]; then cat "$SAMPLES/warm"; else sed -n 1p "$SAMPLES/$1"; fi
  # Its other lines (slice 0b (a) checks them): warm.extra, else the side's first round's.
  if [ -f "$SAMPLES/warm.extra" ]; then tr ';' '\n' < "$SAMPLES/warm.extra"
  elif [ -f "$SAMPLES/$1.extra" ]; then sed -n 1p "$SAMPLES/$1.extra" | tr ';' '\n'; fi
  exit 0
fi
sed -n "${3}p" "$SAMPLES/$1"
# #1193: the round's other lines (home, whole), ';' between them, from SIDE.extra.
if [ -f "$SAMPLES/$1.extra" ]; then sed -n "${3}p" "$SAMPLES/$1.extra" | tr ';' '\n'; fi
SH
chmod +x "$work/sampler"
export HM_IDLE_SAMPLER="$work/sampler"

# samples NAME BEFORE_LINES AFTER_LINES: a set of samples, three rounds a side, 600 s each.
samples() {
  mkdir -p "$work/$1"
  printf '%s\n' "$2" | tr ';' '\n' > "$work/$1/before"
  printf '%s\n' "$3" | tr ';' '\n' > "$work/$1/after"
}

run() { # SAMPLES ARGS...: the exit code of idle-compare.sh, its output in $work/out
  set_name="$1"; shift
  set +e
  SAMPLES="$work/$set_name" sh "$compare" --seconds 600 --rounds 3 "$@" >"$work/out" 2>&1
  code=$?
  set -e
  echo "$code"
}

# #839's numbers: 0.01% and 24 MB before; 0.2% to 0.33% and 25 to 32 MB after.
samples flat "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1"
samples cpu "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "1.20 24576 24576 9;1.30 24576 24576 9;1.98 24576 24576 9"
samples noisy "0.06 24576 24576 1;1.50 24576 24576 1;0.60 24576 24576 1" \
  "0.90 24576 24576 1;0.30 24576 24576 1;0.60 24576 24576 1"
samples footprint "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "0.06 24576 25600 1;0.06 24576 32768 1;0.06 24576 32768 1"
samples small "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "0.06 24576 25200 1;0.06 24576 25200 1;0.06 24576 25200 1"
samples better "1.20 24576 24576 9;1.30 24576 24576 9;1.98 24576 24576 9" \
  "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1"
samples drift "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "0.06 24576 22528 1;0.06 24576 26624 1;0.06 24576 24576 1"
# A footprint that falls inside a round (memory given back) is not drift: the pull-request check
# of 6417553 read 20 MB to 18 MB in one after round and was called red.
samples shrink "0.06 20480 20480 1;0.06 20480 20480 1;0.06 20480 20480 1" \
  "0.06 20480 20480 1;0.06 20480 18432 1;0.06 20480 20480 1"
samples timer "0.06 24576 24576 240;0.06 24576 24576 300;0.06 24576 24576 270" \
  "0.12 24576 24576 6240;0.12 24576 24576 6300;0.12 24576 24576 6270"
samples unreadable "0.06 24576 24576 1;0.06 24576;0.06 24576 24576 1" \
  "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1"
# The first round of a sitting reads apart (a wild before round): thrown away, it cannot widen
# what is allowed, so #839's CPU stays red.
samples firstwild "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1" \
  "1.20 24576 24576 9;1.30 24576 24576 9;1.98 24576 24576 9"
printf '%s\n' "3.00 24576 24576 300" > "$work/firstwild/warm"
samples exited "0.06 24576 24576 1;exited;0.06 24576 24576 1" \
  "0.06 24576 24576 1;0.06 24576 24576 1;0.06 24576 24576 1"

# Boundaries (600 s rounds: 0.06 s of CPU is 0.01%, 600 wake-ups are 1 a second). Each case sits
# just past one rule, or just inside it, so a looser or a tighter rule fails a case.
same="0.06 24576 24576 600;0.06 24576 24576 600;0.06 24576 24576 600"
# CPU: the floor (0.01 point) on a flat before build; 0.015 more is red, 0.009 more is green.
samples cpufloor "$same" "0.15 24576 24576 600;0.15 24576 24576 600;0.15 24576 24576 600"
samples cpuunder "$same" "0.114 24576 24576 600;0.114 24576 24576 600;0.114 24576 24576 600"
# CPU: the before build's range (0.02 point) is the allowance; 0.03 more is red.
samples cpurange "0.06 24576 24576 600;0.18 24576 24576 600;0.12 24576 24576 600" \
  "0.30 24576 24576 600;0.30 24576 24576 600;0.30 24576 24576 600"
# CPU: the after build's own spread (0.09 point) never widens the allowance.
samples cpuafter "$same" "0.06 24576 24576 600;0.60 24576 24576 600;0.30 24576 24576 600"
# Footprint: the floor (1 MB); 1100 KiB more is red.
samples fpfloor "$same" "0.06 25676 25676 600;0.06 25676 25676 600;0.06 25676 25676 600"
# Footprint: the before build's range (2 MB) is the allowance; 3 MB more is red.
samples fprange "0.06 24576 24576 600;0.06 26624 26624 600;0.06 25600 25600 600" \
  "0.06 28672 28672 600;0.06 28672 28672 600;0.06 28672 28672 600"
# Footprint: the after build's own spread (4 MB) never widens the allowance; 4 MB more is red.
samples fpafter "$same" "0.06 26624 26624 600;0.06 30720 30720 600;0.06 28672 28672 600"
# Wake-ups: the floor (1 a second); 1.5 more is red.
samples wkfloor "$same" "0.06 24576 24576 1500;0.06 24576 24576 1500;0.06 24576 24576 1500"
# Wake-ups: the before build's range (2 a second) is the allowance; 3 more is red.
samples wkrange "0.06 24576 24576 600;0.06 24576 24576 1800;0.06 24576 24576 1200" \
  "0.06 24576 24576 3000;0.06 24576 24576 3000;0.06 24576 24576 3000"
# Wake-ups: the after build's own spread (6 a second) never widens the allowance.
samples wkafter "$same" "0.06 24576 24576 600;0.06 24576 24576 4200;0.06 24576 24576 2400"

# Refusals, before any round.
[ "$(run flat "$installed" "$dev_b")" = 2 ] && grep -q "not the dev app's" "$work/out" &&
  pass "refuses the installed app's identifier" || fail "an org.hyperme.HyperMe bundle was not refused: $(cat "$work/out")"
[ "$(run flat "$dev_a" "$installed")" = 2 ] &&
  pass "refuses the installed app's identifier as the after build" || fail "after = installed was not refused"
[ "$(run flat "$old" "$dev_b")" = 2 ] && grep -q "without T-1" "$work/out" &&
  pass "refuses a build without T-1" || fail "a build without T-1 was not refused: $(cat "$work/out")"
[ "$(run flat "$dev_a" "$work/missing.app")" = 2 ] &&
  pass "refuses a folder that is not a bundle" || fail "a missing bundle was not refused"
# A run of no rounds, or of a length that is not a number, would measure nothing.
[ "$(run flat --rounds 0 "$dev_a" "$dev_b")" = 2 ] &&
  grep -q "REFUSED: --rounds" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "refuses --rounds 0" || fail "--rounds 0 was not refused: $(cat "$work/out")"
[ "$(run flat --rounds abc "$dev_a" "$dev_b")" = 2 ] &&
  grep -q "REFUSED: --rounds" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "refuses --rounds that is not a number" || fail "--rounds abc was not refused: $(cat "$work/out")"
[ "$(run flat --seconds 10m "$dev_a" "$dev_b")" = 2 ] &&
  grep -q "REFUSED: --seconds" "$work/out" &&
  pass "refuses --seconds that is not a whole number" || fail "--seconds 10m was not refused: $(cat "$work/out")"
# T-9 (verifier on PR 948): a round of no time measures nothing.
[ "$(run flat --seconds 0 "$dev_a" "$dev_b")" = 2 ] &&
  grep -q "REFUSED: --seconds" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "refuses --seconds 0" || fail "--seconds 0 was not refused: $(cat "$work/out")"
# A bundle already running is refused: a stand-in that stays up, started from its own path.
live=$(bundle live org.hyperme.HyperMe.dev yes)
printf '#!/bin/sh\n# HYPERME_REQUIRE_TEST_COPY\nwhile :; do sleep 1; done\n' > "$live/Contents/MacOS/hyperme"
"$live/Contents/MacOS/hyperme" &
live_pid=$!
sleep 1
[ "$(run flat "$dev_a" "$live")" = 2 ] && grep -q "already running" "$work/out" &&
  pass "refuses a bundle that is already running" || fail "a running bundle was not refused: $(cat "$work/out")"
kill "$live_pid" 2>/dev/null || true
wait "$live_pid" 2>/dev/null || true
# Off a GitHub-hosted macOS runner (this machine, or an Ubuntu runner), --runner is refused, so it
# cannot waive the T-1 check on a person's Mac.
code=$(GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=ubuntu24 run flat --runner "$old" "$dev_b")
[ "$code" = 2 ] && grep -q "GitHub-hosted macOS runner" "$work/out" &&
  pass "--runner is refused off a hosted Mac runner" || fail "--runner was accepted off a runner: $(cat "$work/out")"

# Verdicts.
[ "$(run flat "$dev_a" "$dev_b")" = 0 ] && grep -q "verdict: GREEN" "$work/out" &&
  pass "the same numbers are green" || fail "flat samples were not green: $(cat "$work/out")"
[ "$(run cpu "$dev_a" "$dev_b")" = 1 ] && grep -q "verdict: RED (worse: CPU)" "$work/out" &&
  pass "#839's CPU (0.01% to 0.2-0.33%) is red" || fail "a CPU regression was not red: $(cat "$work/out")"
[ "$(run noisy "$dev_a" "$dev_b")" = 0 ] &&
  pass "a difference inside the measured spread is green" || fail "noise was called red: $(cat "$work/out")"
[ "$(run footprint "$dev_a" "$dev_b")" = 1 ] && grep -q "footprint" "$work/out" &&
  pass "#839's footprint (24 MB to 25-32 MB) is red" || fail "a footprint regression was not red: $(cat "$work/out")"
[ "$(run small "$dev_a" "$dev_b")" = 0 ] &&
  pass "a footprint under 1 MB more is green" || fail "0.6 MB more was called red: $(cat "$work/out")"
[ "$(run drift "$dev_a" "$dev_b")" = 1 ] && grep -q "footprint drift" "$work/out" &&
  pass "an after footprint that grows 2 MB inside a round is red" || fail "drift was not red: $(cat "$work/out")"
[ "$(run shrink "$dev_a" "$dev_b")" = 0 ] &&
  pass "a footprint that falls inside a round is green" || fail "memory given back was called red: $(cat "$work/out")"
# Boundaries: each kills a looser or tighter rule (a doubled range, a raised floor, the after
# build's spread taken into the allowance).
for c in "cpufloor CPU" "cpurange CPU" "cpuafter CPU" "fpfloor footprint" "fprange footprint" \
  "fpafter footprint" "wkfloor wake-ups" "wkrange wake-ups" "wkafter wake-ups"; do
  name=${c%% *}; rule=${c#* }
  [ "$(run "$name" "$dev_a" "$dev_b")" = 1 ] && grep -q "verdict: RED (worse: $rule)" "$work/out" &&
    pass "boundary $name is red on $rule" || fail "boundary $name was not red on $rule alone: $(cat "$work/out")"
done
[ "$(run cpuunder "$dev_a" "$dev_b")" = 0 ] &&
  pass "0.009 point more CPU, under the floor, is green" || fail "under the CPU floor was red: $(cat "$work/out")"
[ "$(run timer "$dev_a" "$dev_b")" = 1 ] && grep -q "verdict: RED (worse: wake-ups)" "$work/out" &&
  pass "a 100 ms timer (ten more wake-ups a second, little CPU) is red" || fail "a 100 ms timer was not red: $(cat "$work/out")"
[ "$(run better "$dev_a" "$dev_b")" = 0 ] &&
  pass "a build that got better is green" || fail "an improvement was called red"
[ "$(run exited "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "a round that measured nothing is never a verdict" || fail "an exited round gave a verdict: $(cat "$work/out")"

[ "$(run unreadable "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "a reading that could not be taken is never a verdict" || fail "an unreadable round gave a verdict: $(cat "$work/out")"
[ "$(run firstwild "$dev_a" "$dev_b")" = 1 ] && grep -q "Round 0, before" "$work/out" && ! grep -q "| before | 0 |" "$work/out" &&
  pass "the sitting's first round is run and thrown away" || fail "round 0 counted or a wild first round hid a regression: $(cat "$work/out")"

# --record writes the candidate record's line (AC-5, read by version-gate.sh R-5), and only for a
# verdict. The repository is a copy, so the real docs/results/candidates is never written.
repo="$work/repo"
mkdir -p "$repo/scripts" "$repo/rig/probe"
cp "$compare" "$root/scripts/sample-lib.sh" "$repo/scripts/"
cp "$root/rig/probe/guard.sh" "$repo/rig/probe/"
sha=0123456789abcdef0123456789abcdef01234567
record="$repo/docs/results/candidates/$sha.md"
rec() { # SAMPLES ARGS...
  set_name="$1"; shift
  set +e
  SAMPLES="$work/$set_name" sh "$repo/scripts/idle-compare.sh" --seconds 600 "$@" >"$work/out" 2>&1
  echo $?
  set -e
}
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" "$dev_a" "$cand")" = 0 ] &&
  [ "$(cat "$record")" = "idle-compare passed docs/results/idle.md" ] &&
  pass "a green comparison records 'idle-compare passed <evidence>'" || fail "green record: $(cat "$record" 2>&1) $(cat "$work/out")"
[ "$(rec cpu --out "$repo/docs/results/idle.md" --record "$sha" "$dev_a" "$cand")" = 1 ] &&
  [ "$(tail -1 "$record")" = "idle-compare failed docs/results/idle.md" ] &&
  pass "a red comparison records 'idle-compare failed'" || fail "red record: $(cat "$record")"
before_lines=$(wc -l < "$record")
[ "$(rec exited --out "$repo/docs/results/idle.md" --record "$sha" "$dev_a" "$cand")" = 2 ] &&
  [ "$(wc -l < "$record")" = "$before_lines" ] &&
  pass "an unmeasured round records nothing" || fail "an unmeasured round wrote a line: $(cat "$record")"
[ "$(rec flat --record "$sha" "$dev_a" "$cand")" = 2 ] &&
  pass "--record without --out is refused" || fail "--record without --out was accepted"
[ "$(rec flat --out "$work/elsewhere.md" --record "$sha" "$dev_a" "$cand")" = 2 ] &&
  pass "--record with evidence outside the repository is refused" || fail "outside evidence accepted"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record abc123 "$dev_a" "$dev_b")" = 2 ] &&
  pass "--record refuses a short commit" || fail "a short commit was accepted"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" "$dev_a" "$dev_b")" = 2 ] && grep -q "another commit" "$work/out" &&
  pass "--record refuses an after build of another commit" || fail "another commit's build was recorded: $(cat "$work/out")"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" "$dev_a" "$dirty")" = 2 ] && grep -q "not a clean commit" "$work/out" &&
  pass "--record refuses an after build with uncommitted changes" || fail "a -dirty build was recorded: $(cat "$work/out")"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" --seconds 60 "$dev_a" "$cand")" = 2 ] &&
  pass "--record refuses a run shorter than 600 s" || fail "a 60 s run was recorded"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" --rounds 1 "$dev_a" "$cand")" = 2 ] &&
  pass "--record refuses fewer than three rounds" || fail "a one-round run was recorded"

# The real round (no stand-in sampler), on stand-in bundles with --settle 1 --seconds 1: a copy that
# exits, and a copy whose footprint cannot be read (`footprint` replaced by one that prints
# nothing), are never a verdict. What a stand-in cannot reach: the numbers ps, footprint and top
# give for a real app, and `sample`; those run only on a Mac with a dev-app bundle (the PR check).
real() { # BEFORE AFTER: the exit code, output in $work/out
  set +e
  env -u HM_IDLE_SAMPLER PATH="$work/nofootprint:$PATH" sh "$compare" --settle 1 --seconds 1 --rounds 1 "$1" "$2" >"$work/out" 2>&1
  echo $?
  set -e
}
mkdir -p "$work/nofootprint"
printf '#!/bin/sh\nexit 1\n' > "$work/nofootprint/footprint"
chmod +x "$work/nofootprint/footprint"
[ "$(real "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED: round 1 of before exited" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "a real round whose copy exits is never a verdict" || fail "an exited copy gave a verdict: $(cat "$work/out")"
stay=$(bundle stay org.hyperme.HyperMe.dev yes)
printf '#!/bin/sh\n# HYPERME_REQUIRE_TEST_COPY\nwhile :; do sleep 1; done\n' > "$stay/Contents/MacOS/hyperme"
[ "$(real "$stay" "$stay")" = 2 ] && grep -q "NOT MEASURED: round 1 of before .*unreadable" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "a real round whose footprint cannot be read is never a verdict" || fail "an unreadable reading gave a verdict: $(cat "$work/out")"
# T-9 (verifier on PR 948): a ps that cannot read the copy gave 0.00 s of CPU, a perfect idle.
# With the footprint readable and ps failing, the round is not measured.
mkdir -p "$work/nops"
printf '#!/bin/sh
exit 1
' > "$work/nops/ps"
printf '#!/bin/sh
echo "hyperme [1]: 64-bit    Footprint: 24 MB"
' > "$work/nops/footprint"
chmod +x "$work/nops/ps" "$work/nops/footprint"
set +e
env -u HM_IDLE_SAMPLER PATH="$work/nops:$PATH" sh "$compare" --settle 1 --seconds 1 --rounds 1 "$stay" "$stay" >"$work/out" 2>&1
code=$?
set -e
[ "$code" = 2 ] && grep -q "NOT MEASURED: round 1 of before .*unreadable" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "a real round whose CPU time ps cannot read is never a verdict" || fail "a failed ps reading gave a verdict: $(cat "$work/out")"

# #1193: the whole app (--whole) and Home opened and closed (--home).
# extra NAME BEFORE_LINES AFTER_LINES: each side's other lines, round by round ('|' between rounds).
extra() {
  printf '%s\n' "$2" | tr '|' '\n' > "$work/$1/before.extra"
  printf '%s\n' "$3" | tr '|' '\n' > "$work/$1/after.extra"
}
w3() { printf '%s|%s|%s' "$1" "$1" "$1"; }
# 20 MB main, 40 and 12 MB WebContent, 8 MB GPU, 4 MB Networking: 84 MB.
app84="whole 86016 hyperme:20480 com.apple.WebKit.WebContent:40960 com.apple.WebKit.WebContent:12288 com.apple.WebKit.GPU:8192 com.apple.WebKit.Networking:4096"
app90="whole 92160 hyperme:20480 com.apple.WebKit.WebContent:47104 com.apple.WebKit.WebContent:12288 com.apple.WebKit.GPU:8192 com.apple.WebKit.Networking:4096"
app120="whole 122880 hyperme:20480 com.apple.WebKit.WebContent:77824 com.apple.WebKit.WebContent:12288 com.apple.WebKit.GPU:8192 com.apple.WebKit.Networking:4096"
samples whole "$same" "$same"
extra whole "$(w3 "$app84")" "$app84|$app90|$app84"
# AC-1, AC-2: each process and the total of every round, each side's mean and largest against the
# budget.
[ "$(run whole --whole "$dev_a" "$dev_b")" = 0 ] && grep -q "verdict: GREEN" "$work/out" &&
  grep -q "^| after | 2 | 5 | hyperme 20.0 MB, com.apple.WebKit.WebContent 46.0 MB, com.apple.WebKit.WebContent 12.0 MB, com.apple.WebKit.GPU 8.0 MB, com.apple.WebKit.Networking 4.0 MB | 90.0 MB |$" "$work/out" &&
  grep -q "^before: whole app 84.0 MB mean, 84.0 MB largest: under the 100 MB budget$" "$work/out" &&
  grep -q "^after: whole app 86.0 MB mean, 90.0 MB largest: under the 100 MB budget$" "$work/out" &&
  pass "AC-1, AC-2: --whole gives each process, the total and each side against the budget" ||
  fail "AC-1, AC-2: whole-app report: $(cat "$work/out")"
samples over "$same" "$same"
extra over "$(w3 "$app84")" "$app84|$app120|$app84"
# AC-2, AC-5: an after round over the budget is said and is red, with the main process flat.
[ "$(run over --whole "$dev_a" "$dev_b")" = 1 ] && grep -q "verdict: RED (worse: whole app over the 100 MB budget)" "$work/out" &&
  grep -q "^after: whole app 96.0 MB mean, 120.0 MB largest: OVER the 100 MB budget$" "$work/out" &&
  pass "AC-2, AC-5: an after build over the budget in one round is red" ||
  fail "AC-2, AC-5: over the budget: $(cat "$work/out")"
# AC-5: exactly at the budget is over (the budget is "under 100 MB"); the before build over it is
# reported, not judged; a whole app larger than the before build's but under the budget is green
# (only the budget is judged).
app100="whole 102400 hyperme:20480 com.apple.WebKit.WebContent:81920"
app99="whole 102399 hyperme:20480 com.apple.WebKit.WebContent:81919"
samples at "$same" "$same"
extra at "$(w3 "$app84")" "$(w3 "$app100")"
[ "$(run at --whole "$dev_a" "$dev_b")" = 1 ] && grep -q "verdict: RED (worse: whole app over the 100 MB budget)" "$work/out" &&
  grep -q "^after: whole app 100.0 MB mean, 100.0 MB largest: OVER the 100 MB budget$" "$work/out" &&
  pass "AC-5: exactly 100 MB is over" ||
  fail "AC-5: at the budget: $(cat "$work/out")"
samples before "$same" "$same"
extra before "$(w3 "$app120")" "$(w3 "$app99")"
[ "$(run before --whole "$dev_a" "$dev_b")" = 0 ] && grep -q "verdict: GREEN" "$work/out" &&
  grep -q "^before: whole app 120.0 MB mean, 120.0 MB largest: OVER the 100 MB budget$" "$work/out" &&
  pass "AC-5: just under 100 MB is green, and a before build over the budget is not judged" ||
  fail "AC-5: before over the budget: $(cat "$work/out")"
samples bigger "$same" "$same"
extra bigger "$(w3 "$app84")" "$(w3 "$app99")"
[ "$(run bigger --whole "$dev_a" "$dev_b")" = 0 ] && grep -q "verdict: GREEN" "$work/out" &&
  pass "AC-5: 16 MB more than the before build, under the budget, is green" ||
  fail "AC-5: a larger whole app under the budget: $(cat "$work/out")"
# AC-3: a round whose whole app was not read is not measured, never a total that leaves one out.
for bad in "whole unreadable" "whole no-helper" ""; do
  samples wbad "$same" "$same"
  extra wbad "$(w3 "$app84")" "$app84|$bad|$app84"
  [ "$(run wbad --whole "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED: round 2 of after: the whole app was not read" "$work/out" &&
    ! grep -q "verdict:" "$work/out" &&
    pass "AC-3: '${bad:-no whole line}' is not measured" || fail "AC-3: '${bad:-no whole line}' gave: $(cat "$work/out")"
done
# AC-5: without --whole, the same rounds report no whole app.
[ "$(run whole "$dev_a" "$dev_b")" = 0 ] && ! grep -q "Whole app" "$work/out" && grep -q "; main process only$" "$work/out" &&
  pass "AC-5: without --whole the report is the main process's only" || fail "AC-5: whole app without --whole: $(cat "$work/out")"
# AC-4: Home that did not open or did not close is not measured; closed is a round.
samples home "$same" "$same"
extra home "$(w3 "home closed")" "$(w3 "home closed")"
[ "$(run home --home "$dev_a" "$dev_b")" = 0 ] && grep -q "Home opened at the start and closed before the settle" "$work/out" &&
  pass "AC-4: --home with Home closed in every round is measured" || fail "AC-4: home closed: $(cat "$work/out")"
for bad in "home not-opened" "home not-closed" ""; do
  extra home "$(w3 "home closed")" "home closed|home closed|$bad"
  [ "$(run home --home "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED: round 3 of after: Home" "$work/out" &&
    ! grep -q "verdict:" "$work/out" &&
    pass "AC-4: '${bad:-no home line}' is not measured" || fail "AC-4: '${bad:-no home line}' gave: $(cat "$work/out")"
done
# AC-4: home_once itself, the real function of idle-compare.sh, read out of it and run here with
# a stand-in gesture helper (HM_GESTURE) and a `sleep` that returns at once. Nothing is started
# and nothing clicked, and the runner guard of --home is untouched: only the function is run.
# Each state it prints is then fed to a --home run, so a Home that never closes is a round not
# measured, end to end.
sed -n '/^gesture() {$/,/^}$/p; /^home_once() {$/,/^}$/p' "$compare" > "$work/home_once.sh"
grep -q '^gesture() {$' "$work/home_once.sh" && grep -q '^home_once() {$' "$work/home_once.sh" ||
  fail "AC-4: gesture or home_once not found in idle-compare.sh"
mkdir -p "$work/nosleep"
printf '#!/bin/sh\nexit 0\n' > "$work/nosleep/sleep"
# HOME_MODE: closes (Home is open until its close button is clicked), stays (its frame never goes
# away), never (it never opens). A click is written to $HOME_STATE/close-pid.
cat > "$work/gesture" <<'SH'
#!/bin/sh
case "$1:$HOME_MODE" in
  frame:never) exit 1 ;;
  frame:stays) exit 0 ;;
  frame:closes) [ ! -f "$HOME_STATE/closed" ]; exit $? ;;
  close:*) echo "$2" > "$HOME_STATE/close-pid"; [ "$HOME_MODE" != closes ] || : > "$HOME_STATE/closed"; exit 0 ;;
  *) exit 2 ;;
esac
SH
chmod +x "$work/nosleep/sleep" "$work/gesture"
home_run() { # MODE: what home_once prints for a copy of pid 4242
  rm -rf "$work/hs"; mkdir -p "$work/hs"
  # A child shell, not a ( ) group, so the stand-in PATH is never set in a subshell (SC2030).
  env HM_GESTURE="$work/gesture" HOME_MODE="$1" HOME_STATE="$work/hs" PATH="$work/nosleep:$PATH" \
    sh -c ". \"\$1\" && home_once 4242" sh "$work/home_once.sh"
}
h=$(home_run closes)
[ "$h" = "home closed" ] && [ "$(cat "$work/hs/close-pid" 2>/dev/null)" = 4242 ] &&
  pass "AC-4: home_once: Home that closes after the click is 'home closed'" ||
  fail "AC-4: home_once on a Home that closes gave '$h'"
samples homereal "$same" "$same"
extra homereal "$(w3 "home closed")" "home closed|home closed|$h"
[ "$(run homereal --home "$dev_a" "$dev_b")" = 0 ] &&
  pass "AC-4: home_once's 'home closed' is a measured round" || fail "AC-4: home closed from home_once: $(cat "$work/out")"
h=$(home_run stays)
[ "$h" = "home not-closed" ] && [ "$(cat "$work/hs/close-pid" 2>/dev/null)" = 4242 ] &&
  pass "AC-4: home_once: Home whose frame never goes away is 'home not-closed'" ||
  fail "AC-4: home_once on a Home that stays gave '$h'"
extra homereal "$(w3 "home closed")" "home closed|home closed|$h"
[ "$(run homereal --home "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED: round 3 of after: Home not-closed" "$work/out" &&
  ! grep -q "verdict:" "$work/out" &&
  pass "AC-4: home_once's 'home not-closed' is a round not measured" || fail "AC-4: home not-closed from home_once: $(cat "$work/out")"
h=$(home_run never)
[ "$h" = "home not-opened" ] && [ ! -f "$work/hs/close-pid" ] &&
  pass "AC-4: home_once: Home that never opens is 'home not-opened', with no click" ||
  fail "AC-4: home_once on a Home that never opens gave '$h'"
extra homereal "$(w3 "home closed")" "home closed|home closed|$h"
[ "$(run homereal --home "$dev_a" "$dev_b")" = 2 ] && grep -q "NOT MEASURED: round 3 of after: Home not-opened" "$work/out" &&
  ! grep -q "verdict:" "$work/out" &&
  pass "AC-4: home_once's 'home not-opened' is a round not measured" || fail "AC-4: home not-opened from home_once: $(cat "$work/out")"
# AC-4: --home starts a copy, opens a window and clicks: refused off a hosted Mac runner.
set +e
env -u HM_IDLE_SAMPLER sh "$compare" --home --settle 1 --seconds 1 --rounds 1 "$dev_a" "$dev_b" >"$work/out" 2>&1
code=$?
set -e
[ "$code" = 2 ] && grep -q "REFUSED: --home" "$work/out" &&
  pass "AC-4: --home is refused off a hosted Mac runner" || fail "AC-4: --home was accepted here: $(cat "$work/out")"

# AC-1, AC-3: the real reading (no stand-in sampler) on a stand-in copy that stays up, with
# stand-ins for footprint (10 MB each), top and the responsible-pid tool: the copy and one stand-in
# helper whose command line names WebKit are read and summed; with no helper the round is not
# measured. The tool holds only the stand-in helper against the copy, so a real WebKit process
# of this machine is never counted. A stand-in ps gives the copy a fixed processor time (its other
# readings, the process names, are the real ps's): the copy's shell loop gained one ps tick
# (0.01 s, 1% of a 1 s round) on a busy Mac, and that red CPU verdict failed this case (PR 1199).
mkdir -p "$work/wholebin"
real_ps=$(command -v ps)
cat > "$work/wholebin/ps" <<SH
#!/bin/sh
case "\$*" in *time=*) echo "0:00.00"; exit 0 ;; esac
exec "$real_ps" "\$@"
SH
# The footprint of the pid in NO_FOOTPRINT cannot be read (AC-3), as when a helper is gone.
cat > "$work/wholebin/footprint" <<'SH'
#!/bin/sh
for a in "$@"; do [ "$a" = "${NO_FOOTPRINT:-none}" ] && exit 1; done
echo "x [1]: 64-bit    Footprint: 10485760 B"
SH
cat > "$work/wholebin/top" <<'SH'
#!/bin/sh
while [ $# -gt 0 ]; do [ "$1" = -pid ] && p=$2; shift; done
echo "PID IDLEW"; echo "$p 0"
SH
cat > "$work/wholebin/responsible" <<'SH'
#!/bin/sh
app=$1; shift
echo "$app $app"
for p in "$@"; do if [ "$p" = "${FAKE_HELPER:-none}" ]; then echo "$p $app"; else echo "$p 1"; fi; done
SH
chmod +x "$work/wholebin/footprint" "$work/wholebin/top" "$work/wholebin/responsible" "$work/wholebin/ps"
real_whole() { # the exit code, output in $work/out
  set +e
  env -u HM_IDLE_SAMPLER PATH="$work/wholebin:$PATH" HM_RESPONSIBLE_PID="$work/wholebin/responsible" \
    sh "$compare" --whole --settle 1 --seconds 1 --rounds 1 "$stay" "$stay" >"$work/out" 2>&1
  echo $?
  set -e
}
[ "$(real_whole)" = 2 ] && grep -q "NOT MEASURED: round 1 of before: the whole app was not read (no-helper)" "$work/out" &&
  pass "AC-3: a real round that finds no helper is not measured" || fail "AC-3: no helper gave: $(cat "$work/out")"
sh -c 'while :; do sleep 1; done' com.apple.WebKit.WebContent &
FAKE_HELPER=$!
export FAKE_HELPER
sleep 1
[ "$(real_whole)" = 0 ] && grep -q "^| before | 1 | 2 | .* 10.0 MB, sh 10.0 MB | 20.0 MB |$" "$work/out" &&
  pass "AC-1: a real round reads the copy and its helper, found at the reading" || fail "AC-1: real whole reading: $(cat "$work/out")"
# AC-3: a helper whose footprint cannot be read is not measured, never a total without it.
NO_FOOTPRINT=$FAKE_HELPER
export NO_FOOTPRINT
[ "$(real_whole)" = 2 ] &&
  grep -q "NOT MEASURED: round 1 of before: the whole app was not read (unreadable)" "$work/out" && ! grep -q "verdict:" "$work/out" &&
  pass "AC-3: a real round whose helper's footprint cannot be read is not measured" ||
  fail "AC-3: unreadable helper gave: $(cat "$work/out")"
unset NO_FOOTPRINT
kill "$FAKE_HELPER" 2>/dev/null || true
wait "$FAKE_HELPER" 2>/dev/null || true
unset FAKE_HELPER

# Spec 1192, slice 0b (a): one bundle against itself, HYPERME_STAGE=worst on the after side only
# (--after-env), at rest or with the working pill (--env HYPERME_PILL_DEMO=working).
# stage_set NAME VIEW BEFORE_CPU AFTER_CPU BEFORE_HELPERS AFTER_HELPERS: three measured rounds a
# side whose main process is flat; the CPU (seconds, every process) and the helpers' footprint
# (KiB, split over the three kinds) are the side's in every round.
stage_line() { # SIDE VIEW
  if [ "$1" = after ]; then echo "3008x1692 120x32 1 seen moving $2"; else echo "120x32 120x32 1 seen moving $2"; fi
}
app_line() { # HELPERS_KIB [MAIN_KIB]
  main_kib=${2:-20480}
  echo "whole $((main_kib + $1)) hyperme:$main_kib com.apple.WebKit.WebContent:$(($1 - 12288)) com.apple.WebKit.GPU:8192 com.apple.WebKit.Networking:4096"
}
stage_round() { # SIDE VIEW CPU HELPERS_KIB [MAIN_KIB]: the other lines of one good round
  echo "$(app_line "$4" "${5:-}");cpu $3;stage start $(stage_line "$1" "$2");stage end $(stage_line "$1" "$2")"
}
stage_set() {
  samples "$1" "$same" "$same"
  extra "$1" "$(w3 "$(stage_round before "$2" "$3" "$5")")" "$(w3 "$(stage_round after "$2" "$4" "$6")")"
}
worst="--after-env HYPERME_STAGE=worst"
working="$worst --env HYPERME_PILL_DEMO=working"
stage_run() { # SAMPLES OPTIONS: run with one bundle on both sides
  # shellcheck disable=SC2086 # one word per option
  run "$1" $2 "$dev_a" "$dev_a"
}
stage_is() { # WHAT CODE SAMPLES OPTIONS WORDS: that exit code, and WORDS in the output
  got=$(stage_run "$3" "$4")
  if [ "$got" = "$2" ] && grep -qF -- "$5" "$work/out" && { [ "$2" = 0 ] || ! grep -q "verdict: PASS" "$work/out"; }; then
    pass "slice 0b (a): $1"
  else
    fail "slice 0b (a): $1: exit $got: $(cat "$work/out")"
  fi
}

# The allowed list, and what a stage run may not be mixed with.
stage_set stage none 0.60 0.60 32768 32768
stage_is "refuses a variable off the list" 2 stage "--after-env HYPERME_OPEN_HOME=home" "REFUSED: --after-env"
stage_is "refuses a stage that is not worst" 2 stage "--after-env HYPERME_STAGE=best" "REFUSED: --after-env"
stage_is "refuses a shared variable off the list" 2 stage "$worst --env HYPERME_STAGE=worst" "REFUSED: --env"
stage_is "refuses a demo that is not working" 2 stage "$worst --env HYPERME_PILL_DEMO=done" "REFUSED: --env"
stage_is "refuses --env without --after-env" 2 stage "--env HYPERME_PILL_DEMO=working" "REFUSED: --env"
stage_is "refuses --home with a stage" 2 stage "$worst --home" "REFUSED: --after-env"
stage_is "refuses --record with a stage" 2 stage "$worst --out $root/x.md --record 0123456789abcdef0123456789abcdef01234567" "REFUSED: --after-env"
stage_is "refuses two rounds a side" 2 stage "$worst --rounds 2" "REFUSED: --after-env"
stage_is "refuses rounds under 180 s" 2 stage "$worst --seconds 179" "REFUSED: --after-env"
[ "$(run stage --after-env "" "$dev_a" "$dev_a")" = 2 ] && grep -q "REFUSED: --after-env" "$work/out" &&
  pass "slice 0b (a): refuses an empty --after-env, never the plain comparison" ||
  fail "slice 0b (a): an empty --after-env gave: $(cat "$work/out")"
[ "$(run stage --after-env HYPERME_STAGE=worst --env "" "$dev_a" "$dev_a")" = 2 ] && grep -q "REFUSED: --env" "$work/out" &&
  pass "slice 0b (a): refuses an empty --env, never a rest run named working" ||
  fail "slice 0b (a): an empty --env gave: $(cat "$work/out")"
[ "$(run stage --after-env HYPERME_STAGE=worst "$dev_a" "$dev_b")" = 2 ] && grep -q "REFUSED: --after-env" "$work/out" &&
  pass "slice 0b (a): refuses two different bundles" || fail "slice 0b (a): two bundles gave: $(cat "$work/out")"
set +e
env -u HM_IDLE_SAMPLER sh "$compare" --after-env HYPERME_STAGE=worst "$dev_a" "$dev_a" >"$work/out" 2>&1
code=$?
set -e
[ "$code" = 2 ] && grep -q "REFUSED: --after-env .*GitHub-hosted macOS runner" "$work/out" &&
  pass "slice 0b (a): refused off a hosted Mac runner" || fail "slice 0b (a): accepted here: $(cat "$work/out")"

# The pass, and the report's evidence: each side's web view, helpers and numbers.
stage_is "the same numbers pass" 0 stage "$worst" "verdict: PASS"
grep -q "^| at rest | unset | 1 | 3 | 32.0 | 20.0 | 0.100 | 120x32 | 120x32 | 1 |$" "$work/out" &&
  grep -q "^| at rest | worst | 3 | 3 | 32.0 | 20.0 | 0.100 | 3008x1692 | 120x32 | 1 |$" "$work/out" &&
  pass "slice 0b (a): the report holds each round's helpers, footprints, CPU and real web view size" ||
  fail "slice 0b (a): report rows: $(cat "$work/out")"
# Memory: the helpers' difference times 4 is under 10 MB, so 2560 KiB is out and 2559 is in.
stage_set mem-at none 0.60 0.60 32768 35328
stage_is "helpers 2.5 MB more (10 MB at scale 2) fail" 1 mem-at "$worst" "verdict: FAIL (memory)"
stage_set mem-in none 0.60 0.60 32768 35327
stage_is "helpers just under 2.5 MB more pass" 0 mem-in "$worst" "verdict: PASS"
stage_set mem-work working 0.60 0.60 32768 35328
stage_is "the memory rule holds for the working pill too" 1 mem-work "$working" "verdict: FAIL (memory)"
# The main process giving memory back never hides what the helpers took.
samples mem-main "$same" "$same"
extra mem-main "$(w3 "$(stage_round before none 0.60 32768)")" "$(w3 "$(stage_round after none 0.60 35840 10240)")"
stage_is "a smaller main process does not hide the helpers' growth" 1 mem-main "$worst" "verdict: FAIL (memory)"
# The app's own process is on a line of its own and is no part of the spec's rule; growing by
# 10 MB at scale 2 it ends the run inconclusive, and never hides a fail.
main_set() { # NAME AFTER_MAIN_KIB AFTER_HELPERS_KIB
  samples "$1" "$same" "$same"
  extra "$1" "$(w3 "$(stage_round before none 0.60 32768)")" "$(w3 "$(stage_round after none 0.60 "$3" "$2")")"
}
main_set app-at 23040 32768
stage_is "the app's own process 2.5 MB more (10 MB at scale 2) is inconclusive" 2 app-at "$worst" "verdict: INCONCLUSIVE (the app's own process grew)"
grep -q "^app's own process: unset 20.00 MB, worst 22.50 MB; the difference times 4 is 10.00 MB" "$work/out" &&
  pass "slice 0b (a): the app's difference is on a line of its own" || fail "slice 0b (a): the app's line: $(cat "$work/out")"
main_set app-in 23039 32768
stage_is "the app's own process just under 2.5 MB more passes" 0 app-in "$worst" "verdict: PASS"
main_set app-both 23040 35328
stage_is "the app's growth never hides a fail" 1 app-both "$worst" "verdict: FAIL (memory)"
# CPU, every process, at rest: under 0.5% (3 s of 600), and at most the unset side's mean plus
# its spread.
stage_set cpu-at none 3.00 3.00 32768 32768
stage_is "0.5% at rest fails" 1 cpu-at "$worst" "verdict: FAIL (CPU at rest not under 0.5%)"
stage_set cpu-more none 0.60 0.66 32768 32768
stage_is "more CPU than the unset side plus its spread fails, the main process flat" 1 cpu-more "$worst" \
  "verdict: FAIL (CPU at rest over the unset side plus its spread)"
samples cpu-spread "$same" "$same"
extra cpu-spread "$(stage_round before none 0.60 32768)|$(stage_round before none 0.72 32768)|$(stage_round before none 0.66 32768)" \
  "$(w3 "$(stage_round after none 0.78 32768)")"
stage_is "CPU at the unset side's mean plus its spread passes" 0 cpu-spread "$worst" "verdict: PASS"
samples cpu-own "$same" "$same"
extra cpu-own "$(w3 "$(stage_round before none 0.60 32768)")" \
  "$(stage_round after none 0.60 32768)|$(stage_round after none 1.20 32768)|$(stage_round after none 0.90 32768)"
stage_is "the worst side's own spread never widens the allowance" 1 cpu-own "$worst" "verdict: FAIL (CPU at rest over"
stage_set cpu-work working 6.00 9.00 32768 32768
stage_is "the working pill's CPU is reported, not judged" 0 cpu-work "$working" "reported, not judged"

# Planted faults: in round 2 one line is not what a measured round has. Never a verdict.
planted() { # WHAT SIDE SED VIEW OPTIONS WORDS
  stage_set planted "$4" 0.60 0.60 32768 32768
  sed "2$3" "$work/planted/$2.extra" > "$work/planted/x" && mv "$work/planted/x" "$work/planted/$2.extra"
  stage_is "$1 is inconclusive" 2 planted "$5" "$6"
  ! grep -q "verdict:" "$work/out" || fail "slice 0b (a): $1 gave a verdict"
}
planted "a stage never applied" after 's/3008x1692/120x32/g' none "$worst" "NOT MEASURED: round 2 of after: the web view is 120x32"
planted "a stage lost during the round" after 's/end 3008x1692/end 120x32/' none "$worst" "NOT MEASURED: round 2 of after: the web view is 120x32"
planted "a stage a little short" after 's/3008x1692/3007.6x1692/g' none "$worst" "NOT MEASURED: round 2 of after: the web view is 3007.6x1692"
planted "a stage on the side without the variable" before 's/start 120x32/start 3008x1692/' none "$worst" \
  "NOT MEASURED: round 2 of before: the web view is 3008x1692"
planted "no stage reading" after 's/;stage end.*//' none "$worst" "NOT MEASURED: round 2 of after: the stage was not read"
planted "an app that did not answer" before 's/stage start.*;stage/stage start no-answer;stage/' none "$worst" \
  "NOT MEASURED: round 2 of before: the stage was not read"
planted "a panel nobody can see" after 's/seen/occluded/g' none "$worst" "NOT MEASURED: round 2 of after: the panel is occluded"
planted "a panel ordered out" before 's/end 120x32 120x32 1 seen/end 120x32 120x32 1 ordered-out/' none "$worst" \
  "NOT MEASURED: round 2 of before: the panel is ordered-out"
planted "a working pill not shown" after 's/moving working/moving none/g' working "$working" "NOT MEASURED: round 2 of after: the panel shows none"
planted "a working pill gone by the end" before 's/\(end .*\) working/\1 done/' working "$working" "NOT MEASURED: round 2 of before: the panel shows done"
planted "a card on the panel at rest" after 's/moving none/moving card/g' none "$worst" "NOT MEASURED: round 2 of after: the panel shows card"
planted "a working pill standing still (Reduce motion)" after 's/moving/still/g' working "$working" "NOT MEASURED: round 2 of after: the working pill stands still"
planted "zero helpers" after 's/^whole [^;]*/whole no-helper/' none "$worst" "NOT MEASURED: round 2 of after: the whole app was not read"
planted "a GPU helper missed" after 's/ com.apple.WebKit.GPU:8192//' none "$worst" "NOT MEASURED: round 2 of after: no GPU helper"
planted "a WebContent helper missed" after 's/ com.apple.WebKit.WebContent:20480//' none "$worst" "NOT MEASURED: round 2 of after: no WebContent helper"
planted "another number of helpers than round 1" before 's/ com.apple.WebKit.GPU:8192/&&/' none "$worst" "NOT MEASURED: round 2 of before: 4 helpers"
planted "a helper replaced during the round" after 's/cpu 0.60/cpu changed/' none "$worst" "NOT MEASURED: round 2 of after: the CPU of every process was not read"
for s in before after; do
  planted "a WebContent footprint of 0 on the $s side" $s 's/WebContent:20480/WebContent:0/' none "$worst" "NOT MEASURED: round 2 of $s: com.apple.WebKit.WebContent reads 0"
  planted "an app footprint of 0 on the $s side" $s 's/hyperme:20480/hyperme:0/' none "$worst" "NOT MEASURED: round 2 of $s: hyperme reads 0"
  planted "a CPU sum of 0 on the $s side" $s 's/cpu 0.60/cpu 0.00/' none "$worst" "NOT MEASURED: round 2 of $s: the CPU of every process reads 0"
  planted "a display at scale 2 on the $s side" $s 's/ 1 seen/ 2 seen/g' none "$worst" "NOT MEASURED: round 2 of $s: the display's scale is 2, not 1"
  planted "a display whose scale changed on the $s side" $s 's/\(end .*\) 1 seen/\1 2 seen/' none "$worst" "NOT MEASURED: round 2 of $s: the display's scale is 2, not 1"
done
planted "a scale that is no number" after 's/ 1 seen/ x seen/g' none "$worst" "NOT MEASURED: round 2 of after: the display's scale is x, not 1"
planted "a reading without a scale" after 's/ 1 seen/ seen/g' none "$worst" "NOT MEASURED: round 2 of after: the stage was not read"
# What was measured before the round that stopped the run is printed and kept, marked not judged.
grep -q "^| at rest | unset | 1 | 3 | 32.0 | 20.0 | 0.100 | 120x32 | 120x32 | 1 |$" "$work/out" &&
  grep -q "^Not judged: the run stopped at round 2 of after" "$work/out" &&
  pass "slice 0b (a): the rounds measured so far are printed, not judged" || fail "slice 0b (a): an early stop printed: $(cat "$work/out")"
stage_run planted "$worst --out $work/partial.md" > /dev/null
grep -q "^Not judged: " "$work/partial.md" 2>/dev/null && ! grep -q "verdict:" "$work/partial.md" &&
  pass "slice 0b (a): and written to --out" || fail "slice 0b (a): --out of an early stop"
# Round 0 is checked as the others are and stops a bad setup there; its numbers are never counted.
stage_set zero none 0.60 0.60 32768 32768
stage_round before none 0.60 32768 | sed 's/ 1 seen/ 1 occluded/g' > "$work/zero/warm.extra"
stage_is "a bad round 0 stops the run" 2 zero "$worst" "NOT MEASURED: round 0 of before: the panel is occluded"
! grep -q "^Round 1" "$work/out" && pass "slice 0b (a): before round 1" || fail "slice 0b (a): round 1 ran after a bad round 0"
stage_round before none 60 65536 > "$work/zero/warm.extra"
stage_is "round 0's own numbers are not counted" 0 zero "$worst" "verdict: PASS"
! grep -q "^| at rest | unset | 0 |" "$work/out" && pass "slice 0b (a): nor listed" || fail "slice 0b (a): round 0 is in the table"
planted "no CPU reading of every process" before 's/;cpu 0.60//' none "$worst" "NOT MEASURED: round 2 of before: the CPU of every process was not read"

# The real functions of a stage round, read out of idle-compare.sh as home_once is above and run in
# a child shell with stand-ins: the runner guard is untouched and no app is started.
# shellcheck disable=SC2016 # each in_stage script expands in the child shell, not here
stage_functions() {
for f in stage_launch stage_reading app_cpu cpu_between stage_verdict whole_reading real_round stop; do
  grep -q "^$f() {" "$compare" || fail "slice 0b (a): $f not found in idle-compare.sh"
  sed -n "/^$f() {/,/^}\$/p" "$compare"
done > "$work/stage.sh"
in_stage() { # SCRIPT ARGS...: SCRIPT with the functions and sample-lib.sh loaded
  script="$1"; shift
  env PATH="$work/wholebin:$PATH" HM_RESPONSIBLE_PID="$work/wholebin/responsible" \
    sh -c ". \"\$1\"; . \"\$2\"; shift 2; $script" sh "$root/scripts/sample-lib.sh" "$work/stage.sh" "$@"
}
# Fewer rounds than planned are inconclusive, whatever the numbers.
printf 'before 1 3 32768 20480 0.60 a b\nafter 1 3 32768 20480 0.60 a b\nbefore 2 3 32768 20480 0.60 a b\n' > "$work/short"
v=$(in_stage 'stage_verdict "$1" 2 180 "at rest"' "$work/short")
echo "$v" | grep -q "^verdict: INCONCLUSIVE" &&
  pass "slice 0b (a): a missing round is inconclusive" || fail "slice 0b (a): a missing round gave: $v"
printf 'before 1 3 32768 20480 0.60 a b\nafter 1 3 32768 20480 0.60 a b\nafter 2 3 32768 20480 0.60 a b\n' > "$work/short"
v=$(in_stage 'stage_verdict "$1" 2 180 "at rest"' "$work/short")
echo "$v" | grep -q "^verdict: INCONCLUSIVE" &&
  pass "slice 0b (a): a missing unset round is inconclusive" || fail "slice 0b (a): a missing unset round gave: $v"
v=$(in_stage 'stage_verdict "$1" 3 180 "at rest"' /dev/null)
echo "$v" | grep -q "^verdict: INCONCLUSIVE" &&
  pass "slice 0b (a): no rounds are inconclusive" || fail "slice 0b (a): no rounds gave: $v"
# The variable reaches the after copy only, even when the job's own environment has it.
printf '#!/bin/sh\nenv | grep "^HYPERME_" | sort\n' > "$work/showenv"
chmod +x "$work/showenv"
launched() { # SIDE SHARED_ENV
  rm -rf "$work/rigs"
  HYPERME_STAGE=worst HYPERME_PILL_DEMO="done" in_stage \
    'rigs=$1; after_env=HYPERME_STAGE=worst; shared_env=$4; stage_launch "$2" 1 "$3"; wait "$pid"' "$work/rigs" "$1" "$work/showenv" "$2"
  cat "$work/rigs/$1-1/app.out"
}
e=$(launched after "HYPERME_PILL_DEMO=working")
echo "$e" | grep -qx "HYPERME_STAGE=worst" && echo "$e" | grep -qx "HYPERME_PILL_DEMO=working" &&
  echo "$e" | grep -qx "HYPERME_RIG=$work/rigs/after-1/scenario.toml" &&
  grep -qx "data_dir = \"$work/rigs/after-1/data\"" "$work/rigs/after-1/scenario.toml" &&
  pass "slice 0b (a): the after copy gets the stage, the demo and a scenario of its own" || fail "slice 0b (a): after copy's variables: $e"
e=$(launched before "")
! echo "$e" | grep -q "HYPERME_STAGE\|HYPERME_PILL_DEMO" && echo "$e" | grep -q "^HYPERME_RIG=" &&
  pass "slice 0b (a): the before copy gets neither, whatever the job's environment has" || fail "slice 0b (a): before copy's variables: $e"
# The stage is asked of the port in the copy's own config; no config or no answer is no reading.
cat > "$work/wholebin/curl" <<'SH'
#!/bin/sh
for a in "$@"; do url=$a; done
[ "$url" = "http://127.0.0.1:4242/rig/stage" ] || exit 7
echo "3008x1692 120x32 1 seen moving none"
SH
chmod +x "$work/wholebin/curl"
mkdir -p "$work/r1/data" "$work/r2/data"
printf 'endpoint = "ws://127.0.0.1:4141/v2"\nendpoint = "http://127.0.0.1:4242/v1"\n' > "$work/r1/data/config.toml"
printf 'endpoint = "http://127.0.0.1:4343/v1"\n' > "$work/r2/data/config.toml"
[ "$(in_stage 'stage_reading "$1"' "$work/r1")" = "3008x1692 120x32 1 seen moving none" ] &&
  [ "$(in_stage 'stage_reading "$1"' "$work/r2")" = no-answer ] && [ "$(in_stage 'stage_reading "$1"' "$work/none")" = no-answer ] &&
  pass "slice 0b (a): the stage is read from the copy itself, and no answer is said" || fail "slice 0b (a): stage_reading"
# CPU over every process: the copy and its helper are summed; a helper ps cannot read, no helper,
# or a helper replaced between the two readings gives no number.
cat > "$work/wholebin/ps" <<'SH'
#!/bin/sh
for p in "$@"; do :; done
[ "$p" = "${NO_CPU:-none}" ] && exit 1
echo "0:01.25"
SH
sh -c 'while :; do sleep 1; done' com.apple.WebKit.WebContent &
FAKE_HELPER=$!
export FAKE_HELPER
sleep 1
[ "$(in_stage 'app_cpu 4242')" = "4242,$FAKE_HELPER, 2.50" ] &&
  pass "slice 0b (a): the CPU is the copy's and its helper's" || fail "slice 0b (a): app_cpu: $(in_stage 'app_cpu 4242')"
# A whole stage round of a stand-in copy: started, read at both ends and stopped, every line there.
# Its sleeps first wait for the copy to be up (30 s at most): on a busy Mac it once was not in time.
cat > "$work/stagecopy" <<'SH'
#!/bin/sh
d=$(sed -n 's/^data_dir = "\(.*\)"$/\1/p' "$HYPERME_RIG")
mkdir -p "$d"
echo 'endpoint = "http://127.0.0.1:4242/v1"' > "$d/config.toml"
echo $$ > "$d/pid"
while :; do sleep 1; done
SH
chmod +x "$work/stagecopy"
mkdir -p "$work/copy.app/Contents/MacOS"
cp "$work/stagecopy" "$work/copy.app/Contents/MacOS/hyperme"
rm -rf "$work/rigs"
l=$(in_stage 'rigs=$1; stage=1; whole=1; home=0; settle=1; seconds=1; stacks=; after_env=HYPERME_STAGE=worst; shared_env=
  sleep() { n=0; until [ -f "$rigs/after-2/data/pid" ] || [ $n -ge 60 ]; do command sleep 0.5; n=$((n + 1)); done; command sleep "$1"; }
  real_round "$2" after 2' "$work/rigs" "$work/copy.app")
copy_pid=$(cat "$work/rigs/after-2/data/pid" 2>/dev/null || echo 0)
[ "$(echo "$l" | sed 's/^whole .*/whole/' | tr '\n' ';')" = "0.00 10240 10240 0;whole;cpu 0.00;stage start 3008x1692 120x32 1 seen moving none;stage end 3008x1692 120x32 1 seen moving none;" ] &&
  echo "$l" | grep -q "^whole 20480 " && [ "$copy_pid" != 0 ] && ! kill -0 "$copy_pid" 2>/dev/null &&
  pass "slice 0b (a): a real round gives the CPU, the whole app and the stage at both ends, and stops its copy" ||
  fail "slice 0b (a): a real stage round gave: $l"
[ "$(NO_CPU=$FAKE_HELPER in_stage 'app_cpu 4242')" = unreadable ] &&
  pass "slice 0b (a): a helper ps cannot read is never left out of the sum" || fail "slice 0b (a): an unread helper gave a sum"
kill "$FAKE_HELPER" 2>/dev/null || true
wait "$FAKE_HELPER" 2>/dev/null || true
unset FAKE_HELPER
[ "$(in_stage 'app_cpu 4242')" = no-helper ] &&
  pass "slice 0b (a): no helper is no CPU reading" || fail "slice 0b (a): app_cpu without helpers gave a sum"
[ "$(in_stage 'cpu_between "1,2, 2.50" "1,2, 3.75"')" = 1.25 ] && [ "$(in_stage 'cpu_between "1,2, 2.50" "1,3, 3.75"')" = changed ] &&
  [ "$(in_stage 'cpu_between "1,2, 2.50" unreadable')" = unreadable ] && [ "$(in_stage 'cpu_between no-helper no-helper')" = no-helper ] &&
  pass "slice 0b (a): a helper replaced during the round gives no CPU" || fail "slice 0b (a): cpu_between"
}
stage_functions

# The rounds alternate, so a drift of the machine falls on both sides.
run flat "$dev_a" "$dev_b" >/dev/null
order=$(grep -o '^Round [1-9], [a-z]*' "$work/out" | sed 's/^Round //' | tr '\n' ' ')
[ "$order" = "1, before 1, after 2, after 2, before 3, before 3, after " ] &&
  pass "rounds alternate before, after, after, before" || fail "round order: $order"

echo "$failures failure(s)"
[ "$failures" = 0 ]
