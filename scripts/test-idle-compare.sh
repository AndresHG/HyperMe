#!/bin/sh
# `pass` and `fail` only print and count, and `pass` cannot fail, so `test && pass || fail` is an
# if-then-else here. Commands in single quotes are run later, by the shell a test starts (store_case).
# shellcheck disable=SC2015,SC2016
# T-9 AC-3: scripts/idle-compare.sh, given stand-in bundles of each kind and stand-in samples,
# refuses what it must refuse, and is red only when the after build is worse beyond the measured
# spread. Starts no app: the samples come from HM_IDLE_SAMPLER. Runs on Linux and macOS.
#
#   sh scripts/test-idle-compare.sh
set -eu
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd)
compare="$root/scripts/idle-compare.sh"
work=$(mktemp -d)
trap 'rm -rf "$work" "$offline_dir"' EXIT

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
# top answers, so that what cannot be read is only what the case is about.
# shellcheck disable=SC2016 # the stand-in's own
printf '#!/bin/sh\nwhile [ $# -gt 0 ]; do [ "$1" = -pid ] && echo "$2 5"; shift; done\n' > "$work/nofootprint/top"
chmod +x "$work/nofootprint/footprint" "$work/nofootprint/top"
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
cp "$work/nofootprint/top" "$work/nops/top"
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

# Spec 1291, AC-34 (--stores): a round counts only when its build held every to-do.
mkdir -p "$work/stores"
samples held "$same" "$same"
extra held "$(w3 "store held 200")" "$(w3 "store held 200")"
[ "$(run held --stores "$work/stores" "$dev_a" "$dev_b")" = 0 ] && grep -q "own data folder, 200 open to-dos held in every round" "$work/out" &&
  pass "AC-34: both builds held their to-dos in every round" || fail "AC-34: held: $(cat "$work/out")"
extra held "store held 200|store off|store held 200" "$(w3 "store held 200")"
[ "$(run held --stores "$work/stores" "$dev_a" "$dev_b")" = 2 ] && ! grep -q "verdict:" "$work/out" &&
  grep -q "NOT MEASURED: round 2 of before: its to-dos: off" "$work/out" &&
  pass "AC-34: a before round with its to-dos off is not measured" || fail "AC-34: off: $(cat "$work/out")"
extra held "$(w3 "store held 200")" "store held 200|store held 200|"
[ "$(run held --stores "$work/stores" "$dev_a" "$dev_b")" = 2 ] && grep -q "round 3 of after: its to-dos: no reading" "$work/out" &&
  pass "AC-34: a round with no reading of its to-dos is not measured" || fail "AC-34: no reading: $(cat "$work/out")"
set +e
env -u HM_IDLE_SAMPLER HOME="$work/nohome" sh "$compare" --stores "$work/stores" --settle 1 --seconds 1 --rounds 1 "$dev_a" "$dev_b" >"$work/out" 2>&1
code=$?
set -e
[ "$code" = 2 ] && grep -q "REFUSED: --stores" "$work/out" && [ ! -e "$work/nohome" ] &&
  pass "AC-34: --stores is refused off a hosted Mac runner" || fail "AC-34: --stores was accepted here: $(cat "$work/out")"

# The script's own functions on real to-do files, with a stand-in lsof and a home of the test's.
sed -n '/^data="/,/^  else echo "store held/p' "$compare" > "$work/store_lib.sh"
echo '}' >> "$work/store_lib.sh"
grep -q '^put_store()' "$work/store_lib.sh" && grep -q '^store_line()' "$work/store_lib.sh" ||
  fail "AC-34: the store functions were not found in $compare"
mkdir -p "$work/lsofbin"
cat > "$work/lsofbin/lsof" <<'SH'
#!/bin/sh
case " $* " in *" -p 4242 "*) printf 'p4242\nn%s\n' "${OPEN_FILE:-/dev/null}" ;; esac
SH
chmod +x "$work/lsofbin/lsof"
todo_file() { # FOLDER COUNT SCHEMA
  mkdir -p "$1"
  sqlite3 "$1/hyperme.sqlite3" "CREATE TABLE task (id INTEGER PRIMARY KEY, status TEXT DEFAULT 'open');
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < $2) INSERT INTO task (id) SELECT i FROM n;
    PRAGMA user_version = $3;"
}
todo_file "$work/stores/before" 5 15
todo_file "$work/stores/after" 5 21
mkdir -p "$work/home/Library/Application Support/HyperMe Dev" "$work/home/Library/Logs/HyperMe Dev"
live="$work/home/Library/Application Support/HyperMe Dev"
echo "daily tasks are off: from an earlier round" > "$work/home/Library/Logs/HyperMe Dev/warnings.log"
touch "$live/left-by-the-other-side"
store_case() { # SIDE COMMAND: SIDE's store put in place, COMMAND run, then store_line of pid 4242
  env HOME="$work/home" PATH="$work/lsofbin:$PATH" OPEN_FILE="$live/${FILE_OPEN:-hyperme.sqlite3}" stores="$work/stores" live="$live" \
    sh -euc '. "$1"; put_store "$2"; n=$(warning_lines); eval "$3"; store_line "$2" 4242 "$n"' sh "$work/store_lib.sh" "$1" "$2"
}
store_is() { # WANT GOT WHAT
  [ "$1" = "$2" ] && pass "AC-34: $3" || fail "AC-34: $3: '$2'"
}
store_is "store held 5" "$(store_case before :)" "the before build's own file, open, is held (an older warning is not this round's)"
[ ! -e "$live/left-by-the-other-side" ] && pass "AC-34: nothing of the other side's folder is left" || fail "AC-34: the folder was not replaced"
store_is "store held 5" "$(store_case after :)" "the after build's own file is held"
store_is "store changed (to-dos and schema: 5 15, now 5 21)" \
  "$(store_case before 'sqlite3 "$live/hyperme.sqlite3" "PRAGMA user_version = 21"')" "a file another build upgraded does not count"
store_is "store changed (to-dos and schema: 5 15, now 4 15)" \
  "$(store_case before 'sqlite3 "$live/hyperme.sqlite3" "DELETE FROM task WHERE id = 1"')" "a to-do missing does not count"
store_is "store off" "$(store_case before 'echo "WARN daily tasks are off: tasks" >> "$HOME/Library/Logs/HyperMe Dev/warnings.log"')" \
  "a build that logged its tasks off does not count"
store_is "store not-open" "$(FILE_OPEN=history.sqlite3 store_case before :)" "a build without the file open does not count"
store_is "store unreadable" "$(store_case before 'rm "$live/hyperme.sqlite3"')" "a file that is gone does not count"

# The rounds alternate, so a drift of the machine falls on both sides.
run flat "$dev_a" "$dev_b" >/dev/null
order=$(grep -o '^Round [1-9], [a-z]*' "$work/out" | sed 's/^Round //' | tr '\n' ' ')
[ "$order" = "1, before 1, after 2, after 2, before 3, before 3, after " ] &&
  pass "rounds alternate before, after, after, before" || fail "round order: $order"

echo "$failures failure(s)"
[ "$failures" = 0 ]
