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
  exit 0
fi
sed -n "${3}p" "$SAMPLES/$1"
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

# The rounds alternate, so a drift of the machine falls on both sides.
run flat "$dev_a" "$dev_b" >/dev/null
order=$(grep -o '^Round [1-9], [a-z]*' "$work/out" | sed 's/^Round //' | tr '\n' ' ')
[ "$order" = "1, before 1, after 2, after 2, before 3, before 3, after " ] &&
  pass "rounds alternate before, after, after, before" || fail "round order: $order"

echo "$failures failure(s)"
[ "$failures" = 0 ]
