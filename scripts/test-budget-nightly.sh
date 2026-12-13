#!/bin/sh
# `pass` and `fail` only print and count, and `pass` cannot fail, so `test && pass || fail` is an
# if-then-else here.
# shellcheck disable=SC2015
# Spec 671, AC-17: scripts/budget-nightly.sh, given stand-in stores and a stand-in app, writes the
# report and latest.json in under 10 s, starts no program but the report and the samplers, and
# its --check is red for a red result, for one that could not read and for one older than 36
# hours, "no data" for no store, and green only for a fresh green result. An idle reading ps
# could not take, or one that fell, is not measured, never 0% CPU (issue 987). Also runs
# scripts/measure-commands.sh and scripts/measure-questions.sh, which now take their rows from the
# report. macOS only (footprint); run in CI's Mac job after the Rust tests.
#
#   sh scripts/test-budget-nightly.sh            (builds target/debug/hyperme-quality first)
#   HYPERME_QUALITY=/path/to/hyperme-quality sh scripts/test-budget-nightly.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
if [ -n "${HYPERME_QUALITY:-}" ]; then
  tool="$HYPERME_QUALITY"
else
  # Always build: a stale binary would test old code. A no-op when it is current.
  (cd "$root" && CARGO_INCREMENTAL=0 cargo build -q -p hyperme-quality)
  tool="$root/target/debug/hyperme-quality"
fi

work=$(mktemp -d)
standin=""
cleanup() {
  if [ -n "$standin" ]; then kill "$standin" 2>/dev/null; wait "$standin" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
pass() { echo "ok: $*"; }

now_ms=$(( $(date +%s) * 1000 ))
# Yesterday, so the nightly's window (the whole days before today) holds the dictations.
yesterday=$((now_ms - 86400000))

# A stand-in store: the columns the report reads, 25 dictations with key-down $2 ms, 3 commands
# and one spoken question, around $3 (yesterday by default).
store() {
  base="${3:-$yesterday}"
  sqlite3 "$1" "
  CREATE TABLE trace (id INTEGER PRIMARY KEY, history_id INTEGER, kind TEXT NOT NULL,
    started_ms INTEGER NOT NULL, duration_us INTEGER NOT NULL, outcome TEXT NOT NULL,
    speech_provider TEXT, speech_model TEXT, cleanup_provider TEXT, cleanup_model TEXT,
    cleanup_level TEXT, trace_key INTEGER);
  CREATE TABLE span (trace_id INTEGER NOT NULL, idx INTEGER NOT NULL, parent INTEGER,
    name TEXT NOT NULL, start_us INTEGER NOT NULL, duration_us INTEGER NOT NULL,
    fields TEXT NOT NULL, events TEXT NOT NULL, PRIMARY KEY (trace_id, idx));
  WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 25)
  INSERT INTO trace (id, kind, started_ms, duration_us, outcome)
    SELECT i, 'dictation', $base - i * 60000, 3500000, 'pasted' FROM n;
  INSERT INTO span SELECT id, 0, NULL, 'dictation', 0, 3500000, '{}', '{}' FROM trace;
  INSERT INTO span SELECT id, 1, 0, 'mic_start', 0, $2 * 1000, '{}', '{}' FROM trace;
  INSERT INTO span SELECT id, 2, 0, 'capture', 1000, 2999000, '{}', '{}' FROM trace;
  INSERT INTO span SELECT id, 3, 0, 'insert', 3400000, 20000, '{}', '{}' FROM trace;
  WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 3)
  INSERT INTO trace (id, kind, started_ms, duration_us, outcome)
    SELECT 100 + i, 'dictation', $base + i * 60000, 3000000 + i * 100000, 'acted' FROM n;
  INSERT INTO span SELECT id, 0, NULL, kind, 0, duration_us, '{}', '{}' FROM trace WHERE id > 100;
  INSERT INTO span SELECT id, 1, 0, 'capture', 1000, 2999000, '{}', '{}' FROM trace WHERE id > 100;
  INSERT INTO trace (id, kind, started_ms, duration_us, outcome)
    VALUES (200, 'dictation', $base + 600000, 3200000, 'answered'),
           (201, 'question', $base + 603300, 4000000, 'answered');
  INSERT INTO span SELECT id, 0, NULL, kind, 0, duration_us, '{}', '{}' FROM trace WHERE id >= 200;
  INSERT INTO span VALUES (200, 1, 0, 'capture', 1000, 2999000, '{}', '{}'),
                          (201, 1, 0, 'answer', 50000, 3900000, '{}', '{\"first_token\": 700000}');"
}

# The stand-in app: sleep, started through a link at an app's executable path (a copy of a system
# binary is killed for its signature). The nightly may read it and must send it nothing.
app="$work/Stand In.app"
mkdir -p "$app/Contents/MacOS"
ln -s /bin/sleep "$app/Contents/MacOS/hyperme"
"$app/Contents/MacOS/hyperme" 300 &
standin=$!

# Every program the script starts goes through a logging wrapper in an otherwise empty PATH, so a
# program outside this list fails the run ("not found") instead of starting.
shim="$work/shim"
log="$work/started.log"
mkdir -p "$shim"
real_path="$PATH"
for cmd in date mkdir pgrep ps footprint swift sleep awk mv rm find sort tr dirname; do
  real=$(command -v "$cmd") || { echo "no $cmd on this machine" >&2; exit 1; }
  cat > "$shim/$cmd" <<EOF
#!/bin/sh
echo "\${0##*/}" >> "$log"
PATH="$real_path" exec "$real" "\$@"
EOF
  chmod +x "$shim/$cmd"
done

nightly() { # out-dir, db, extra...
  out_dir="$1"; db="$2"; shift 2
  : > "$log"
  PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$tool" --out-dir "$out_dir" \
    --db "$db" --app "$app" --sample-seconds 1 "$@"
}
check() { sh "$root/scripts/budget-nightly.sh" --check --tool "$tool" --out-dir "$1"; }
verdict() { grep -Eo '"verdict": ?"[a-z_]+"' "$1/latest.json" | sed 's/.*"\([a-z_]*\)"$/\1/'; }
day=$(date +%Y-%m-%d)

# 1. A green store with the stand-in app running.
store "$work/green.sqlite3" 60
started=$(date +%s)
if nightly "$work/green" "$work/green.sqlite3" 2> "$work/err"; then pass "the nightly ran"; else fail "the nightly failed: $(cat "$work/err")"; fi
took=$(( $(date +%s) - started ))
[ "$took" -lt 10 ] && pass "under 10 s ($took s)" || fail "took $took s"
[ ! -s "$work/err" ] && pass "nothing on standard error" || fail "standard error: $(cat "$work/err")"
[ -f "$work/green/$day.md" ] && pass "the day's report is written" || fail "no $day.md"
[ "$(verdict "$work/green")" = green ] && pass "latest.json is green" || fail "latest.json: $(cat "$work/green/latest.json")"
grep -q '"value"' "$work/green/latest.json" && pass "the stand-in app was sampled" || fail "no idle sample: $(cat "$work/green/latest.json")"
grep -qx footprint "$log" && grep -qx ps "$log" && pass "footprint and ps sampled it" || fail "samplers not run: $(sort -u "$log" | tr '\n' ' ')"
kill -0 "$standin" 2>/dev/null && pass "the stand-in app is still running" || fail "the stand-in app was stopped"
ps -o stat= -p "$standin" | grep -q T && fail "the stand-in app was suspended" || pass "the stand-in app was not suspended"
out=$(check "$work/green") && code=0 || code=$?
[ "$code" = 0 ] && [ "$out" = green ] && pass "--check is green" || fail "--check: $code $out"

# 2. A red store: key-down 300 ms on every dictation.
store "$work/red.sqlite3" 300
nightly "$work/red" "$work/red.sqlite3" 2>/dev/null || fail "the nightly failed on the red store"
[ "$(verdict "$work/red")" = red ] && pass "latest.json is red" || fail "latest.json: $(cat "$work/red/latest.json")"
check "$work/red" > /dev/null && code=0 || code=$?
[ "$code" = 1 ] && pass "--check is red for a red result" || fail "--check gave $code for a red result"

# 3. A green result older than 36 hours.
old=$((now_ms - 37 * 3600 * 1000))
sed "s/\"generated_ms\": [0-9]*/\"generated_ms\": $old/" "$work/green/latest.json" > "$work/green/stale.json"
mv "$work/green/stale.json" "$work/green/latest.json"
out=$(check "$work/green") && code=0 || code=$?
[ "$code" = 1 ] && pass "--check is red for a stale result" || fail "--check gave $code for a stale result: $out"
case "$out" in *"older than 36 hours"*) pass "it says why" ;; *) fail "stale message: $out" ;; esac
out=$(sh "$root/scripts/budget-nightly.sh" --check --tool "$tool" --out-dir "$work/green" --max-age-hours 60) && code=0 || code=$?
[ "$code" = 0 ] && [ "$out" = green ] && pass "--max-age-hours 60 reads the 37-hour result as green (T-12 AC-3)" || fail "--max-age-hours 60: $code $out"

# 4. No store: no data, not green.
nightly "$work/none" "$work/missing.sqlite3" 2>/dev/null || fail "the nightly failed with no store"
[ "$(verdict "$work/none")" = no_data ] && pass "no store is no data" || fail "latest.json: $(cat "$work/none/latest.json")"
[ -e "$work/missing.sqlite3" ] && fail "the missing store was created" || pass "no store was created"
check "$work/none" > /dev/null && code=0 || code=$?
[ "$code" = 3 ] && pass "--check is no data (3)" || fail "--check gave $code for no store"

# 5. A store that cannot be read.
printf 'not a database, not at all, not even a little bit of one' > "$work/broken.sqlite3"
nightly "$work/broken" "$work/broken.sqlite3" 2>/dev/null || fail "the nightly failed on an unreadable store"
[ "$(verdict "$work/broken")" = could_not_read ] && pass "an unreadable store is could_not_read" || fail "latest.json: $(cat "$work/broken/latest.json")"
check "$work/broken" > /dev/null && code=0 || code=$?
[ "$code" = 1 ] && pass "--check is red when the store could not be read" || fail "--check gave $code"

# 5b. A report tool that dies without writing a result.
printf '#!/bin/sh\nkill -9 $$\n' > "$work/dying-tool"
chmod +x "$work/dying-tool"
: > "$log"
PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$work/dying-tool" --out-dir "$work/died" \
  --db "$work/green.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed when the tool died"
[ "$(verdict "$work/died")" = could_not_read ] && pass "a tool that died is could_not_read" || fail "latest.json: $(cat "$work/died/latest.json" 2>/dev/null)"

# 5c. The same, with a green result left behind by an earlier run that died before its mv.
mkdir -p "$work/stale-tmp"
printf '{"verdict":"green","generated_ms":%s}\n' "$now_ms" > "$work/stale-tmp/.latest.json.tmp"
PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$work/dying-tool" --out-dir "$work/stale-tmp" \
  --db "$work/green.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed with a stale result"
[ "$(verdict "$work/stale-tmp")" = could_not_read ] && pass "a stale green result never stands in for a dead tool" || fail "latest.json: $(cat "$work/stale-tmp/latest.json" 2>/dev/null)"

# 5c'. A tool that exits 0 and writes no result, with a stale green result left behind.
printf '#!/bin/sh\nexit 0\n' > "$work/silent-tool"
chmod +x "$work/silent-tool"
printf '{"verdict":"green","generated_ms":%s}\n' "$now_ms" > "$work/stale-tmp/.latest.json.tmp"
PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$work/silent-tool" --out-dir "$work/stale-tmp" \
  --db "$work/green.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed with a silent tool"
[ "$(verdict "$work/stale-tmp")" = could_not_read ] && pass "a stale green result never stands in for a silent tool" || fail "latest.json: $(cat "$work/stale-tmp/latest.json" 2>/dev/null)"

# 5d. A tool that writes a green result and then panics (exit 101).
cat > "$work/panicking-tool" <<'TOOL'
#!/bin/sh
while [ $# -gt 0 ]; do
  if [ "$1" = --json ]; then printf '{"verdict":"green"}\n' > "$2"; fi
  shift
done
exit 101
TOOL
chmod +x "$work/panicking-tool"
PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$work/panicking-tool" --out-dir "$work/panicked" \
  --db "$work/green.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed when the tool panicked"
[ "$(verdict "$work/panicked")" = could_not_read ] && pass "a tool that panicked after writing is could_not_read" || fail "latest.json: $(cat "$work/panicked/latest.json" 2>/dev/null)"

# 6. The app not running: not sampled, still green.
PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$tool" --out-dir "$work/away" \
  --db "$work/green.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed with no app"
grep -q '"not_sampled"' "$work/away/latest.json" && pass "no app: not sampled" || fail "latest.json: $(cat "$work/away/latest.json")"

# 6b. The app running but ps reading nothing (issue 987, AC-1), and 6c. a second reading below
# the first, as when a process leaves during the window (AC-2): not measured, never 0% CPU.
ps_standin() { # name, body of the stand-in ps
  cp -R "$shim" "$work/shim-$1"
  printf '#!/bin/sh\necho ps >> "%s"\n%s\n' "$log" "$2" > "$work/shim-$1/ps"
  chmod +x "$work/shim-$1/ps"
}
ps_standin fails 'exit 1'
ps_standin falls "if [ -e '$work/ps-read' ]; then echo '00:05.00'; else : > '$work/ps-read'; echo '00:10.00'; fi"
for case in fails falls; do
  : > "$log"
  PATH="$work/shim-$case" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$tool" --out-dir "$work/ps-$case" \
    --db "$work/green.sqlite3" --app "$app" --sample-seconds 1 2> "$work/err" || fail "the nightly failed when ps $case"
  grep -qx ps "$log" && pass "ps $case: ps was read" || fail "ps $case: ps not read: $(sort -u "$log" | tr '\n' ' ')"
  grep -q '"not_sampled"' "$work/ps-$case/latest.json" && ! grep -q '"value"' "$work/ps-$case/latest.json" \
    && pass "ps $case: the idle sample is not measured, not 0%" || fail "ps $case: latest.json: $(cat "$work/ps-$case/latest.json")"
  grep -q 'not measured' "$work/err" && pass "ps $case: it says so" || fail "ps $case: standard error: $(cat "$work/err")"
  [ "$(verdict "$work/ps-$case")" = green ] && pass "ps $case: the stored days are still read (green)" || fail "ps $case: verdict $(verdict "$work/ps-$case")"
done

# 7. The measure scripts take their rows from the report.
# 7. The night's boundary follows the Mac's own UTC offset (date +%z), not UTC. Under UTC+14 the
# dictations are put where that offset and UTC disagree on their day: before UTC's midnight but
# after UTC+14's (today there, so left out: no data), or, late in the UTC day, after UTC's
# midnight but before UTC+14's (yesterday there: green). A nightly that ignored the offset would
# give the other answer.
day_ms=86400000
utc_midnight=$((now_ms / day_ms * day_ms))
if [ $((now_ms - utc_midnight)) -lt $((10 * 3600000)) ]; then
  store "$work/offset.sqlite3" 60 $((utc_midnight - 6 * 3600000)); expected=no_data
else
  store "$work/offset.sqlite3" 60 $((utc_midnight + 5 * 3600000)); expected=green
fi
TZ=Pacific/Kiritimati PATH="$shim" /bin/sh "$root/scripts/budget-nightly.sh" --tool "$tool" --out-dir "$work/offset" \
  --db "$work/offset.sqlite3" --app "$work/Not There.app" --sample-seconds 1 2>/dev/null || fail "the nightly failed under UTC+14"
[ "$(verdict "$work/offset")" = "$expected" ] && pass "the night's boundary follows the UTC offset ($expected)" || fail "under UTC+14 expected $expected: $(cat "$work/offset/latest.json" 2>/dev/null)"

out=$(HYPERME_QUALITY="$tool" sh "$root/scripts/measure-commands.sh" --db "$work/green.sqlite3" --since 0)
case "$out" in *"| 3 | 200 | 300 |"*) pass "measure-commands.sh reads the report" ;; *) fail "measure-commands.sh: $out" ;; esac
out=$(HYPERME_QUALITY="$tool" sh "$root/scripts/measure-questions.sh" --db "$work/green.sqlite3" --since 0)
case "$out" in *"| 1 | 1000 | 1000 | 0 |"*) pass "measure-questions.sh reads the report" ;; *) fail "measure-questions.sh: $out" ;; esac

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "all passed"
