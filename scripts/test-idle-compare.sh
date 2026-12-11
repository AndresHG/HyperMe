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
samples shrink "0.06 20480 20480 1;0.06 20480 19456 1;0.06 20480 20480 1" \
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

# Refusals, before any round.
[ "$(run flat "$installed" "$dev_b")" = 2 ] && grep -q "not the dev app's" "$work/out" &&
  pass "refuses the installed app's identifier" || fail "an org.hyperme.HyperMe bundle was not refused: $(cat "$work/out")"
[ "$(run flat "$dev_a" "$installed")" = 2 ] &&
  pass "refuses the installed app's identifier as the after build" || fail "after = installed was not refused"
[ "$(run flat "$old" "$dev_b")" = 2 ] && grep -q "without T-1" "$work/out" &&
  pass "refuses a build without T-1" || fail "a build without T-1 was not refused: $(cat "$work/out")"
[ "$(run flat "$dev_a" "$work/missing.app")" = 2 ] &&
  pass "refuses a folder that is not a bundle" || fail "a missing bundle was not refused"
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
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" --seconds 60 "$dev_a" "$cand")" = 2 ] &&
  pass "--record refuses a run shorter than 600 s" || fail "a 60 s run was recorded"
[ "$(rec flat --out "$repo/docs/results/idle.md" --record "$sha" --rounds 1 "$dev_a" "$cand")" = 2 ] &&
  pass "--record refuses fewer than three rounds" || fail "a one-round run was recorded"

# The rounds alternate, so a drift of the machine falls on both sides.
run flat "$dev_a" "$dev_b" >/dev/null
order=$(grep -o '^Round [1-9], [a-z]*' "$work/out" | sed 's/^Round //' | tr '\n' ' ')
[ "$order" = "1, before 1, after 2, after 2, before 3, before 3, after " ] &&
  pass "rounds alternate before, after, after, before" || fail "round order: $order"

echo "$failures failure(s)"
[ "$failures" = 0 ]
