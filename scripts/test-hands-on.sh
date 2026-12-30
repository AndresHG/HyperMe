#!/bin/sh
# Tests scripts/hands-on.sh (the hands-on runner, test-system plan item T-4, issue #857). The
# costly mistakes: a step that reads as passed when it was not run, was interrupted, or ran on
# another commit or another copy; evidence or free text that could carry dictated or mail text
# into the repository; a reset that reaches the installed app's data. So most cases are the ways
# a step can look as if it passed.
#
# Nothing here starts, stops or looks up a real process: `ps`, `open`, `kill`, the window list,
# `screencapture` and the ledger are stand-ins, the bundles are made-up folders, HOME is a
# temporary folder, and the stores are SQLite files made here.
#
# Prints `ok <case>` or `not ok <case>` per case, and exits non-zero when any case failed.
#
#   sh scripts/test-hands-on.sh
set -eu
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
ho="$root/scripts/hands-on.sh"
W=$(mktemp -d)
W=$(cd "$W" && pwd -P)
TABLE="$W/2000-01-01-hands-on-9.9.9.md"   # report's --out: a name of the results pattern
inrepo="$root/target/hands-on-test-$$"
trap 'rm -rf "$W" "$inrepo" "$inrepo.txt" "$root/docs/results/Ann said hello" "$offline_dir"' EXIT INT TERM
failures=0

C=1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa   # the commit of the dev app under test
D=2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb   # another commit

ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}
# code <case> <expected exit code> <command...>: runs it, output in $W/out
code() {
  name=$1 want=$2
  shift 2
  set +e
  "$@" > "$W/out" 2>&1
  got=$?
  set -e
  if [ "$got" = "$want" ]; then ok "$name"; else not_ok "$name"; echo "#   exit $got, expected $want"; sed 's/^/#   /' "$W/out"; fi
}
has() {
  if grep -qF -- "$3" "$2"; then ok "$1"; else not_ok "$1"; echo "#   '$3' not in $2:"; sed 's/^/#   /' "$2"; fi
}
lacks() {
  if grep -qF -- "$3" "$2"; then not_ok "$1"; echo "#   '$3' is in $2"; else ok "$1"; fi
}
# row <file> <step>: the report table's row of one step
row() {
  grep "^| $2 |" "$1" || true
}
verdict() {
  got=$(row "$TABLE" "$2")
  case "$got" in
    *"| $3"*) ok "$1" ;;
    *) not_ok "$1"; echo "#   expected '$3' for $2, got: $got" ;;
  esac
}

# ------------------------------------------------------------------ stand-ins

mkdir -p "$W/bin" "$W/home" "$W/apps"
: > "$W/ps.txt"
: > "$W/open.log"
: > "$W/kill.log"
: > "$W/capture.log"
: > "$W/ledger.log"

# bundle <name> <identifier> <commit>: a made-up app bundle
bundle() {
  b="$W/apps/$1.app"
  mkdir -p "$b/Contents/MacOS"
  : > "$b/Contents/MacOS/hyperme"
  cat > "$b/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleExecutable</key><string>hyperme</string>
<key>HyperMeGitCommit</key><string>$3</string>
</dict></plist>
EOF
}
bundle "HyperMe Dev" org.hyperme.HyperMe.dev 1111111
bundle "HyperMe" org.hyperme.HyperMe 1111111
bundle "Wrong" org.hyperme.HyperMe 1111111
bundle "Dirty Dev" org.hyperme.HyperMe.dev 1111111-dirty
DEV="$W/apps/HyperMe Dev.app"
DEVEXE="$DEV/Contents/MacOS/hyperme"
MINE="$W/apps/HyperMe.app/Contents/MacOS/hyperme"

cat > "$W/bin/ps" <<EOF
#!/bin/sh
cat "$W/ps.txt"
EOF
# open: logs its arguments and starts a made-up process of the bundle it was given (pid 4242,
# then 4243 on the next start).
cat > "$W/bin/open" <<EOF
#!/bin/sh
echo "\$*" >> "$W/open.log"
for last; do :; done
n=\$(wc -l < "$W/open.log" | tr -d ' ')
printf '%s\t%s\n' "\$((4241 + n))" "\$last/Contents/MacOS/hyperme" >> "$W/ps.txt"
EOF
cat > "$W/bin/kill" <<EOF
#!/bin/sh
echo "kill \$1" >> "$W/kill.log"
grep -v "^\$1	" "$W/ps.txt" > "$W/ps.new" || true
mv "$W/ps.new" "$W/ps.txt"
EOF
cat > "$W/bin/windows" <<EOF
#!/bin/sh
echo "windows \$1" >> "$W/capture.log"
echo 77
echo 78
EOF
cat > "$W/bin/capture" <<EOF
#!/bin/sh
for last; do :; done
echo "capture \$*" >> "$W/capture.log"
echo png > "\$last"
EOF
cat > "$W/bin/ledger" <<EOF
#!/bin/sh
echo "\$*" >> "$W/ledger.log"
for last; do :; done
cp "\$last/spec.md" "$W/spec-seen.md"
n=\$(grep -c '^- \*\*AC-' "\$last/spec.md")
echo "Ledger of \$last"
[ -n "\${LEDGER_EMPTY:-}" ] && exit 1
i=1
while [ "\$i" -le "\$n" ]; do
  echo "AC-\$i  \${LEDGER_SAYS:-failed}  core::made_up  linux, run 7"
  i=\$((i + 1))
done
exit 1
EOF
chmod +x "$W/bin/"*

export HOME="$W/home"
export HANDS_ON_PS="$W/bin/ps"
export HANDS_ON_OPEN="$W/bin/open"
export HANDS_ON_KILL="$W/bin/kill"
export HANDS_ON_WINDOWS="$W/bin/windows"
export HANDS_ON_SCREENCAPTURE="$W/bin/capture"
export HANDS_ON_LEDGER="$W/bin/ledger"
export HANDS_ON_WAIT=2

DATA="$HOME/Library/Application Support/HyperMe Dev"
mkdir -p "$DATA/history"
python3 - "$DATA" <<'PY'
import sqlite3, sys
d = sys.argv[1]
# WAL, as the app's stores are: a read must make no -wal or -shm beside them.
t = sqlite3.connect(d + "/hyperme.sqlite3")
t.execute("PRAGMA journal_mode=WAL")
t.executescript("""
CREATE TABLE task (id INTEGER PRIMARY KEY, title TEXT, status TEXT);
CREATE TABLE job (name TEXT PRIMARY KEY, last_run INTEGER, last_status TEXT);
CREATE TABLE mail_meta (id TEXT, to_answer INTEGER);
INSERT INTO task (title, status) VALUES ('an old to-do', 'open');
""")
t.commit()
h = sqlite3.connect(d + "/history/history.sqlite3")
h.execute("PRAGMA journal_mode=WAL")
h.executescript("CREATE TABLE dictations (id INTEGER PRIMARY KEY, state TEXT);")
h.commit()
for db in (t, h):
    db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    db.close()
PY
# drop <pattern>: removes the made-up processes whose line matches
drop() {
  grep -v "$1" "$W/ps.txt" > "$W/ps.new" || true
  mv "$W/ps.new" "$W/ps.txt"
}
# tidy: the app's own SQLite removes a store's -wal and -shm when it closes it; Apple's
# /usr/bin/python3 keeps them, empty. So after a helper writes, empty ones are removed, and a
# -wal or -shm left beside a store can only come from the runner's reads.
tidy() {
  for st in "$DATA/hyperme.sqlite3" "$DATA/history/history.sqlite3"; do
    if [ -e "$st-wal" ] && [ ! -s "$st-wal" ]; then rm -f "$st-wal" "$st-shm"; fi
  done
}
sql() {
  python3 -c 'import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.executescript(sys.argv[2]); c.commit(); c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.close()' "$DATA/$1" "$2"
  tidy
}
tidy

# ------------------------------------------------------------------ a made-up steps file

STEPS="$W/steps.md"
cat > "$STEPS" <<'EOF'
# Made-up steps

| # | Item | Action | Expected | Who |
| --- | --- | --- | --- | --- |
| S-1 | setup | Build it | — | OWNER [person: P2] |
| R-1 | unit | — | — | [run: core::made_up] |
| M-1 | menu | Open the menu | "Updates are off" | MACHINE [mac: M-1] |
| M-2 | to-do | Type "add oat milk" | a to-do | MACHINE [mac: M-2] |
| M-3 | mail | Open Waiting | two threads | MACHINE [mac: M-3] |
| M-4 | history | Correct a dictation | a sheet | MACHINE [mac: M-4] |
| M-5 | keys | Hold the key | a pill | MACHINE [mac: M-5] |
| K-1 | idle | A script | numbers | [m: scripts/hands-on.sh] |

## Runner blocks

price: model-call 0.5

### M-1
window: menu
do: Open the menu-bar menu
expect: Updates are off in a test copy

### M-2
do: Type "Hyper, add oat milk to my list" in the ask box
expect: a to-do about oat milk
paid: 2 model-call
check: after | tasks | SELECT COUNT(*) FROM task WHERE title LIKE '%oat milk%' | +1
check: before | tasks | SELECT COUNT(*) FROM task | >= 0
restore: delete the to-do

### M-3
do: Open Home, Waiting
expect: two threads
needs: mail-synced
check: after | tasks | SELECT COUNT(*) FROM mail_meta WHERE to_answer = 1 | = 2

### M-4
do: Correct a dictation in History, then Quit
expect: Save your correction before quitting?
private: yes
check: before | history | SELECT COUNT(*) FROM dictations WHERE state = 'done' | >= 1
check: after | app | running | = 0

### M-5
do: Hold the dictation key
expect: the pill
needs: keys
EOF

# variant <name> <sed expression>: a copy of the steps file with one change
variant() {
  sed "$2" "$STEPS" > "$W/$1.md"
}

# ------------------------------------------------------------------ AC-1, AC-12, AC-10: plan

code "AC-1 plan accepts a good steps file" 0 sh "$ho" plan "$STEPS"
has "AC-1 plan says where each step runs" "$W/out" "M-1"
has "AC-1 plan names the person code" "$W/out" "P2"

variant untagged 's/| MACHINE \[mac: M-1\] |/| MACHINE |/'
code "AC-1 a step with no tag is refused" 2 sh "$ho" plan "$W/untagged.md"
has "AC-1 the refusal names the step" "$W/out" "M-1"
variant twotags 's/| \[run: core::made_up\] |/| [run: core::made_up] [person: P1] |/'
code "AC-1 a step with two tags is refused" 2 sh "$ho" plan "$W/twotags.md"
variant p8 's/\[person: P2\]/[person: P8]/'
code "AC-1 a person code outside P1 to P7 is refused" 2 sh "$ho" plan "$W/p8.md"
variant pm 's/\[person: P2\]/[person: M]/'
code "AC-1 M is never a person reason" 2 sh "$ho" plan "$W/pm.md"
variant noblock '/^### M-1$/,/^expect: Updates/d'
code "AC-1 a mac step with no block is refused" 2 sh "$ho" plan "$W/noblock.md"
variant badkey 's/^window: menu$/colour: blue/'
code "AC-1 a block key outside the list is refused" 2 sh "$ho" plan "$W/badkey.md"
variant dup 's/^| R-1 | unit |/| S-1 | unit |/'
code "AC-1 a duplicate step id is refused" 2 sh "$ho" plan "$W/dup.md"
variant noscript 's/\[m: scripts\/hands-on.sh\]/[m: scripts\/no-such.sh]/'
code "AC-1 an m step naming no script is refused" 2 sh "$ho" plan "$W/noscript.md"
variant noid 's/^| S-1 | setup |/| — | setup |/'
code "AC-1 a step with no id is refused" 2 sh "$ho" plan "$W/noid.md"
variant private 's/^check: after | app | running | = 0$//'
code "AC-12 a private step with no result check is refused" 2 sh "$ho" plan "$W/private.md"
variant write "s/SELECT COUNT(\*) FROM task WHERE title/DELETE FROM task WHERE title/"
code "AC-10 a check that is not a count is refused" 2 sh "$ho" plan "$W/write.md"
variant two "s/FROM task | >= 0/FROM task WHERE 1; DELETE FROM task | >= 0/"
code "AC-10 a check with two statements is refused" 2 sh "$ho" plan "$W/two.md"
variant store 's/after | tasks | SELECT COUNT(\*) FROM mail_meta/after | ..\/HyperMe\/x | SELECT COUNT(*) FROM mail_meta/'
code "AC-10 a store outside the closed list is refused" 2 sh "$ho" plan "$W/store.md"
variant pragma "s/FROM task | >= 0/FROM task WHERE title IN (SELECT name FROM pragma_table_info('task')) | >= 0/"
code "AC-10 a check that reads a pragma is refused" 2 sh "$ho" plan "$W/pragma.md"

# ------------------------------------------------------------------ AC-5: the paid count

code "AC-5 plan prints the paid count" 0 sh "$ho" plan "$STEPS"
has "AC-5 plan counts the model calls" "$W/out" "2 model-call"
has "AC-5 plan estimates the cost" "$W/out" "estimate 1.00 US cents"
variant noprice 's/^price: model-call 0.5$//'
code "AC-5 plan says when a price is unknown" 0 sh "$ho" plan "$W/noprice.md"
has "AC-5 an unknown price is said" "$W/out" "unknown"

R="$W/run"
code "AC-5 start with paid steps refuses without a yes" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV"
code "AC-5 start refuses a yes under the estimate" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --yes-cost 0.5
code "AC-5 start refuses any yes when a price is unknown" 2 sh "$ho" start --run "$R" --steps "$W/noprice.md" --bundle "$DEV" --yes-cost 100
if [ -s "$W/open.log" ]; then not_ok "AC-5 a refused start opens nothing"; else ok "AC-5 a refused start opens nothing"; fi

# ------------------------------------------------------------------ AC-4, AC-7: start

code "AC-4 start refuses the installed bundle" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$W/apps/Wrong.app" --skip-paid
code "AC-4 start refuses a dirty build" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$W/apps/Dirty Dev.app" --skip-paid
printf '900\t%s\n' "$MINE" >> "$W/ps.txt"
code "AC-4 start refuses the keys while the installed app runs" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --skip-paid --keys
printf '901\t%s --flag\n' "$DEVEXE" >> "$W/ps.txt"
code "AC-4 start refuses while another dev app runs" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --skip-paid
drop '^901	'
code "AC-7 start refuses a run folder inside the repository" 2 sh "$ho" start --run "$inrepo" --steps "$STEPS" --bundle "$DEV" --skip-paid
if [ -e "$inrepo" ]; then not_ok "AC-7 a refused run folder is not made"; else ok "AC-7 a refused run folder is not made"; fi
if [ -s "$W/open.log" ]; then not_ok "AC-4 the refused starts opened nothing"; else ok "AC-4 the refused starts opened nothing"; fi

code "AC-4 start without the keys runs beside the installed app" 0 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --yes-cost 1
has "AC-4 start asks the copy to refuse an installed bundle" "$W/open.log" "HYPERME_REQUIRE_TEST_COPY=1"
lacks "AC-4 start passes no keys switch" "$W/open.log" "HYPERME_DEV_KEYS"
has "AC-4 start records the pid it started" "$R/run.txt" "pid: 4242"
code "AC-13 start without resume refuses an existing run" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --yes-cost 1
has "AC-13 the refusal asks for --resume" "$W/out" "pass --resume"

# ------------------------------------------------------------------ AC-13: next, record

code "AC-13 next names the first runner step" 0 sh "$ho" next --run "$R"
has "AC-13 next is M-1" "$W/out" "M-1"
has "AC-13 next prints the words to expect" "$W/out" "Updates are off in a test copy"
code "AC-12 record refuses a reason outside the list" 2 sh "$ho" record --run "$R" M-1 not-run --reason "the mail from Ann said hello"
code "AC-12 record refuses free text" 2 sh "$ho" record --run "$R" M-1 passed "looked fine"
code "AC-12 record refuses a verdict outside the list" 2 sh "$ho" record --run "$R" M-1 ok
code "AC-3 record refuses a run step" 2 sh "$ho" record --run "$R" R-1 passed
code "AC-1 record refuses a person step" 2 sh "$ho" record --run "$R" S-1 passed
code "AC-2 record refuses an unknown step" 2 sh "$ho" record --run "$R" M-9 passed

# M-1: a screenshot, then passed.
code "AC-2 shot captures the copy's own windows" 0 sh "$ho" shot --run "$R" M-1
has "AC-2 the windows asked for are the recorded pid's" "$W/capture.log" "windows 4242"
has "AC-2 each window is captured by id" "$W/capture.log" "-l 77"
if [ -f "$R/shots/M-1-1.png" ] && [ -f "$R/shots/M-1-2.png" ]; then ok "AC-7 the shots are in the run folder"; else not_ok "AC-7 the shots are in the run folder"; fi
code "AC-13 a failed record" 0 sh "$ho" record --run "$R" M-1 failed
code "AC-13 then a passed record" 0 sh "$ho" record --run "$R" M-1 passed
code "AC-13 next moves on after a final verdict" 0 sh "$ho" next --run "$R"
has "AC-13 next is M-2" "$W/out" "M-2"

# M-2: before 1 to-do, after 2 with oat milk: +1. Recorded passed with a shot.
code "AC-10 state before" 0 sh "$ho" state --run "$R" M-2 before
sql hyperme.sqlite3 "INSERT INTO task (title, status) VALUES ('buy oat milk', 'open');"
code "AC-10 state after" 0 sh "$ho" state --run "$R" M-2 after
for f in hyperme.sqlite3-wal hyperme.sqlite3-shm history/history.sqlite3-wal history/history.sqlite3-shm; do
  if [ -e "$DATA/$f" ]; then not_ok "AC-10 a check on a closed WAL store makes no $f"; else ok "AC-10 a check on a closed WAL store makes no $f"; fi
done
sh "$ho" shot --run "$R" M-2 > /dev/null
sh "$ho" record --run "$R" M-2 passed --unattended > /dev/null
lacks "AC-12 the state file holds no query text" "$R/state.txt" "oat milk"

# M-3: mail not synced since the copy started: not run, then synced: two waiting.
sql hyperme.sqlite3 "INSERT INTO job VALUES ('sync:google-gmail', 1000, 'ok'); INSERT INTO mail_meta VALUES ('a', 1), ('b', 1);"
code "AC-10 state before a sync" 0 sh "$ho" state --run "$R" M-3 before
has "AC-10 no sync yet reads not run" "$W/out" "not-synced"
code "AC-10 wait-sync gives up without a sync" 1 sh "$ho" wait-sync --run "$R" --seconds 1

sh "$ho" shot --run "$R" M-3 > /dev/null
sh "$ho" record --run "$R" M-3 passed > /dev/null

# M-4: private, no dictation in History: the precondition fails.
code "AC-12 shot refuses a private step" 2 sh "$ho" shot --run "$R" M-4
lacks "AC-12 nothing was captured for the private step" "$W/capture.log" "M-4"
code "AC-10 a failed precondition" 0 sh "$ho" state --run "$R" M-4 before
has "AC-10 a count under its >= reads as a failed precondition" "$W/out" "not-run:precondition"
sh "$ho" record --run "$R" M-4 passed > /dev/null

# M-5 needs the keys, which this run did not start with.
sh "$ho" shot --run "$R" M-5 > /dev/null
sh "$ho" record --run "$R" M-5 passed > /dev/null

# K-1 an m step, with its evidence file.
echo "numbers" > "$W/k1.txt"
code "#973 --unattended is for a [mac] step only (an [m] step is always a script)" 2 sh "$ho" record --run "$R" K-1 passed --evidence "$W/k1.txt" --unattended
code "AC-2 an m step records its evidence file" 0 sh "$ho" record --run "$R" K-1 passed --evidence "$W/k1.txt"

# ------------------------------------------------------------------ AC-2, AC-3, AC-7: report

code "AC-2 report with a red step exits 1" 1 sh "$ho" report --run "$R" --commit "$C" --out "$TABLE" --candidates "$W/cand"
verdict "AC-1 a person step reads needs a person" S-1 "needs a person P2"
verdict "AC-3 a run step takes the ledger's verdict" R-1 "failed"
has "AC-3 the ledger is asked for the run's commit" "$W/ledger.log" "--commit $C"
verdict "AC-2 a step with a shot and a verdict passes" M-1 "passed"
verdict "AC-10 a step whose count rose as expected passes" M-2 "passed"
verdict "AC-10 a step needing a sync that never came is not run" M-3 "not run (not-synced)"
verdict "AC-10 a failed precondition is not run, not failed" M-4 "not run (precondition)"
verdict "AC-4 a keys step in a run without the keys is not run" M-5 "not run"
verdict "AC-2 an m step with evidence passes" K-1 "passed"
has "AC-7 the table names the commit" "$TABLE" "1111111"
has "#973 a [mac] step recorded without --unattended reads the owner present" "$TABLE" "| M-1 | mac | passed | the dev app on his Mac, the owner present (full-screen control) |"
has "#973 a [mac] step recorded --unattended reads unattended" "$TABLE" "| M-2 | mac | passed | the dev app on his Mac, unattended (background control) |"
has "AC-7 the table names the shot inside the run folder" "$TABLE" "run folder shots/M-1-1.png"
lacks "AC-7 the table holds no run folder path" "$TABLE" "$R"
lacks "AC-7 the table holds no step's words" "$TABLE" "oat milk"
has "AC-7 the candidate record gets one line" "$W/cand/$C.md" "hands-on failed"

LEDGER_SAYS=passed sh "$ho" report --run "$R" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-3 a run step passed by the ledger passes" R-1 "passed"
sql hyperme.sqlite3 "INSERT INTO task (title, status) VALUES ('more oat milk', 'open');"
code "AC-10 state after with one row too many" 0 sh "$ho" state --run "$R" M-2 after
has "AC-10 a count that rose by 2 fails a +1 check" "$W/out" "failed"
sql hyperme.sqlite3 "DELETE FROM task WHERE title = 'more oat milk';"
sh "$ho" state --run "$R" M-2 after > /dev/null
if [ "$(grep -c '^hands-on ' "$W/cand/$C.md")" = 1 ]; then ok "AC-7 the candidate line is replaced, not added"; else not_ok "AC-7 the candidate line is replaced, not added"; fi

# Ways a step can look passed when it is not. The first run's copy is stopped first.
sh "$ho" stop --run "$R" > /dev/null
code "AC-4 shot refuses when the run's copy is not running" 1 sh "$ho" shot --run "$R" M-1
code "AC-2 record refuses a file as a mac step's evidence" 2 sh "$ho" record --run "$R" M-1 passed --evidence "$W/k1.txt"
mkdir -p "$root/target"
echo "numbers" > "$inrepo.txt"
code "AC-7 record refuses evidence inside the repository outside docs/results" 2 sh "$ho" record --run "$R" K-1 passed --evidence "$inrepo.txt"
has "AC-7 the refusal names docs/results" "$W/out" "docs/results"
echo "numbers" > "$W/old.txt"
touch -t 200001010000 "$W/old.txt"
code "AC-2 record refuses evidence older than the build under test" 2 sh "$ho" record --run "$R" K-1 passed --evidence "$W/old.txt"
R2="$W/run2"
sh "$ho" start --run "$R2" --steps "$STEPS" --bundle "$DEV" --skip-paid > /dev/null 2>&1 || true
pid2=$(sed -n 's/^pid: \([0-9]*\).*/\1/p' "$R2/run.txt" | tail -1)
sh "$ho" record --run "$R2" M-1 passed > /dev/null
sh "$ho" shot --run "$R2" M-2 > /dev/null
sh "$ho" record --run "$R2" M-2 passed > /dev/null
sql hyperme.sqlite3 "UPDATE job SET last_run = 99999999999999, last_status = 'error';"
code "AC-10 a sync job that ended in an error is not a sync" 1 sh "$ho" wait-sync --run "$R2" --seconds 1
sql hyperme.sqlite3 "UPDATE job SET last_status = 'ok';"
code "AC-10 wait-sync ends when a sync finished since the copy started" 0 sh "$ho" wait-sync --run "$R2" --seconds 1
sh "$ho" state --run "$R2" M-3 before > /dev/null
sh "$ho" shot --run "$R2" M-3 > /dev/null
code "AC-10 state after" 0 sh "$ho" state --run "$R2" M-3 after
sql hyperme.sqlite3 "INSERT INTO mail_meta VALUES ('c', 1);"
sh "$ho" state --run "$R2" M-3 after > /dev/null
sql hyperme.sqlite3 "DELETE FROM mail_meta WHERE id = 'c';"
sh "$ho" record --run "$R2" M-3 passed > /dev/null
sql history/history.sqlite3 "INSERT INTO dictations (state) VALUES ('done');"
sh "$ho" state --run "$R2" M-4 before > /dev/null
code "AC-10 the running check counts the recorded copy" 0 sh "$ho" state --run "$R2" M-4 after
sh "$ho" record --run "$R2" M-4 passed > /dev/null
sh "$ho" report --run "$R2" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-2 a passed record with no shot is not run" M-1 "not run"
verdict "AC-5 a paid step in a run that skipped paid steps is not run" M-2 "not run (paid-not-approved)"
verdict "AC-10 a result check that failed makes the step failed" M-3 "failed"
verdict "AC-12 a private step whose app was still running fails its check" M-4 "failed"
verdict "AC-2 a step with no record is not run" M-5 "not run"
verdict "AC-2 an m step with no record is not run" K-1 "not run"

# Resume after the copy quit (M-4's Quit): start --resume adds a pid; records are kept.
code "AC-4 stop stops the recorded pid" 0 sh "$ho" stop --run "$R2"
has "AC-4 the recorded pid got the signal" "$W/kill.log" "kill $pid2"
printf '4299\t%s\n' "$DEVEXE" >> "$W/ps.txt"
sh "$ho" state --run "$R2" M-4 after > "$W/out" 2>&1
has "AC-10 the running check counts a copy that started again by itself" "$W/out" "M-4 after: failed"
code "AC-4 start --resume refuses while a relaunched copy runs" 2 sh "$ho" start --run "$R2" --steps "$STEPS" --bundle "$DEV" --skip-paid --resume
drop '^4299	'
LOOSE="$W/a target/debug/hyperme"
mkdir -p "$W/a target/debug"
: > "$LOOSE"
printf '4298\t%s --flag\n' "$LOOSE" >> "$W/ps.txt"
sh "$ho" state --run "$R2" M-4 after > "$W/out" 2>&1
has "AC-10 the running check counts a copy run from target/" "$W/out" "M-4 after: failed"
code "AC-4 start refuses while a copy from target/ runs" 2 sh "$ho" start --run "$R2" --steps "$STEPS" --bundle "$DEV" --skip-paid --resume
drop '^4298	'
sh "$ho" state --run "$R2" M-4 after > /dev/null
code "AC-13 resume refuses other switches than the run's" 2 sh "$ho" start --run "$R2" --steps "$STEPS" --bundle "$DEV" --yes-cost 1 --resume
has "AC-13 the refusal names the run's switches" "$W/out" "resume it the same way"
code "AC-13 start --resume" 0 sh "$ho" start --run "$R2" --steps "$STEPS" --bundle "$DEV" --skip-paid --resume
if [ "$(grep -c '^pid: ' "$R2/run.txt")" = 2 ]; then ok "AC-13 resume adds the new pid"; else not_ok "AC-13 resume adds the new pid"; fi
has "AC-13 resume keeps the records" "$R2/records.txt" "M-4"
sh "$ho" report --run "$R2" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-12 a private step passes on its checks alone, without a shot" M-4 "passed"
lacks "AC-12 a private step has no shot path" "$TABLE" "M-4-1.png"
code "AC-13 next after the copy's restart" 0 sh "$ho" next --run "$R2"
has "AC-13 next skips a step this run cannot run" "$W/out" "M-5 skipped in this run: keys-off"
has "AC-13 next names the step left to do" "$W/out" "next: K-1"
# A shot from the first pid of a run counts; a shot whose pid this run never started does not.
printf 'M-1\tshots/M-1-9.png\t31337\n' >> "$R2/shots.txt"
echo png > "$R2/shots/M-1-9.png"
sh "$ho" report --run "$R2" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-4 a shot of a pid the run did not start is not evidence" M-1 "not run (no screenshot)"

# stop refuses a pid that is no longer the recorded copy.
pid3=$(sed -n 's/^pid: \([0-9]*\).*/\1/p' "$R2/run.txt" | tail -1)
drop "^$pid3	"
printf '%s\t/usr/bin/some-other-program\n' "$pid3" >> "$W/ps.txt"
: > "$W/kill.log"
code "AC-4 stop refuses a pid that is now another program" 1 sh "$ho" stop --run "$R2"
if [ -s "$W/kill.log" ]; then not_ok "AC-4 nothing else was signalled"; else ok "AC-4 nothing else was signalled"; fi
drop "^$pid3	"

# ------------------------------------------------------------------ AC-6: interrupt

R3="$W/run3"
sh "$ho" start --run "$R3" --steps "$STEPS" --bundle "$DEV" --skip-paid > /dev/null 2>&1
pid4=$(sed -n 's/^pid: \([0-9]*\).*/\1/p' "$R3/run.txt" | tail -1)
sh "$ho" shot --run "$R3" M-1 > /dev/null
sh "$ho" record --run "$R3" M-1 passed > /dev/null
sh "$ho" shot --run "$R3" M-3 > /dev/null
: > "$W/kill.log"
code "AC-6 interrupt" 0 sh "$ho" interrupt --run "$R3" M-3
has "AC-6 interrupt stops the copy by its pid" "$W/kill.log" "kill $pid4"
LEDGER_SAYS=passed sh "$ho" report --run "$R3" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-6 a step before the interruption keeps its verdict" M-1 "passed"
verdict "AC-6 the interrupted step is not run" M-3 "not run (interrupted)"
verdict "AC-6 the steps after it are not run" M-4 "not run (interrupted at M-3)"
verdict "AC-6 an m step after it is not run" K-1 "not run (interrupted at M-3)"
has "AC-6 a candidate line with an interrupted step is not passed" "$W/cand/$C.md" "hands-on not run"
# After the interrupt and before a resume, nothing can read as evidence: M-4's `running = 0`
# would hold only because the interrupt stopped the copy.
sql history/history.sqlite3 "INSERT INTO dictations (state) VALUES ('done');"
code "AC-6 state is refused after an interrupt" 1 sh "$ho" state --run "$R3" M-4 after
has "AC-6 the refusal asks for a resume" "$W/out" "start --resume"
code "AC-6 a passed record is refused after an interrupt" 1 sh "$ho" record --run "$R3" M-4 passed
code "AC-6 a screenshot is refused after an interrupt" 1 sh "$ho" shot --run "$R3" M-1
has "AC-6 the screenshot refusal names the interrupt" "$W/out" "interrupted"
code "AC-6 a failed record is still taken after an interrupt" 0 sh "$ho" record --run "$R3" M-5 failed
LEDGER_SAYS=passed sh "$ho" report --run "$R3" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-6 a step after the interrupt still reads not run" M-4 "not run (interrupted at M-3)"

# ------------------------------------------------------------------ AC-9: whose record is it

sed -e 's/^commit: .*/commit: unknown/' -e "s|^bundle: .*|bundle: $W/apps/gone.app|" "$R/run.txt" > "$W/unknown.txt"
cp "$R/run.txt" "$W/run.keep"; cp "$W/unknown.txt" "$R/run.txt"
code "AC-9 report refuses a run of an unknown commit, even asked for 'unknown'" 2 sh "$ho" report --run "$R" --commit unknown --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
cp "$W/run.keep" "$R/run.txt"
code "AC-9 report refuses another commit" 2 sh "$ho" report --run "$R" --commit "$D" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
code "AC-9 report refuses a commit too short to name one" 2 sh "$ho" report --run "$R" --commit 1 --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
cp "$STEPS" "$W/steps.bak"
awk '{print} /^\| K-1 /{print "| M-6 | late | x | y | MACHINE [person: P1] |"}' "$W/steps.bak" > "$STEPS"
code "AC-9 report refuses a steps file changed after start" 2 sh "$ho" report --run "$R" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
cp "$W/steps.bak" "$STEPS"
code "AC-9 the restored steps file is accepted again" 1 sh "$ho" report --run "$R" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
cp "$R/run.txt" "$W/run.bak"
sed 's/^app: .*/app: org.hyperme.HyperMe/' "$W/run.bak" > "$R/run.txt"
code "AC-9 report refuses a run of the installed app" 2 sh "$ho" report --run "$R" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
cp "$W/run.bak" "$R/run.txt"
sed 's/^version: .*/version: Ann said hello/' "$W/run.bak" > "$R/run.txt"
sh "$ho" report --run "$R" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand" > /dev/null || true
has "AC-7 a version edited in run.txt reads unknown" "$W/t2/2000-01-01-hands-on-9.9.9.md" "Hands-on pass of unknown"
lacks "AC-7 an edited version never reaches the table" "$W/t2/2000-01-01-hands-on-9.9.9.md" "Ann said"
cp "$W/run.bak" "$R/run.txt"
sed -i.bak 's/<string>1111111<\/string>/<string>2222222<\/string>/' "$DEV/Contents/Info.plist"
code "AC-9 report refuses when the bundle was rebuilt from another commit" 2 sh "$ho" report --run "$R" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
code "AC-13 resume refuses a bundle of another commit" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --yes-cost 1 --resume
mv "$DEV/Contents/Info.plist.bak" "$DEV/Contents/Info.plist"
awk '{print} /^\| K-1 /{print "| M-6 | late | x | y | MACHINE [person: P1] |"}' "$W/steps.bak" > "$STEPS"
code "AC-13 resume refuses a changed steps file" 2 sh "$ho" start --run "$R" --steps "$STEPS" --bundle "$DEV" --yes-cost 1 --resume
cp "$W/steps.bak" "$STEPS"
mkdir -p "$root/target"
cp -R "$R" "$inrepo"
code "AC-7 report refuses a run folder inside the repository" 2 sh "$ho" report --run "$inrepo" --commit "$C" --out "$W/t2/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
rm -rf "$inrepo"
code "AC-7 report refuses a table outside docs/results in the repository" 2 sh "$ho" report --run "$R" --commit "$C" --out "$root/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
if [ -e "$root/2000-01-01-hands-on-9.9.9.md" ]; then not_ok "AC-7 a refused table is not written"; else ok "AC-7 a refused table is not written"; fi

# ------------------------------------------------------------------ AC-3: the real ledger

mkdir -p "$W/reports/linux"
echo "$C" > "$W/reports/linux/commit"
printf '# core\nok made_up\n# exit 0\n' > "$W/reports/linux/made-up.tap"
HANDS_ON_LEDGER="" sh "$ho" report --run "$R" --commit "$C" --out "$TABLE" --candidates "$W/cand" --reports "$W/reports" --no-github > /dev/null || true
verdict "AC-3 the real ledger passes a test that passed on the commit" R-1 "passed"
echo "$D" > "$W/reports/linux/commit"
HANDS_ON_LEDGER="" sh "$ho" report --run "$R" --commit "$C" --out "$TABLE" --candidates "$W/cand" --reports "$W/reports" --no-github > /dev/null || true
verdict "AC-3 the real ledger does not count a report of another commit" R-1 "not run"
LEDGER_EMPTY=1 sh "$ho" report --run "$R" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-3 a run step the ledger gives no line for is not run" R-1 "not run"

# ------------------------------------------------------------------ a pass that passes

S5="$W/9-9-9-hands-on-steps.md"
cat > "$S5" <<'EOF'
| # | Item | Who |
| --- | --- | --- |
| S-1 | setup | [person: P4] |
| N-1 | a dropdown | [not automated: #974] |
| R-1 | a job | [run: job build step] |
| M-1 | menu | [mac: M-1] |
| M-2 | count | [mac: M-2] |
| K-1 | idle | [m: scripts/hands-on.sh] |

## Runner blocks

### M-1
do: Open the menu
expect: Updates are off in a test copy

### M-2
do: Look at Today
expect: one old to-do
check: before | tasks | SELECT COUNT(*) FROM task | >= 1
check: after | tasks | SELECT COUNT(*) FROM task WHERE title = 'an old to-do' | = 1
EOF
# #973 AC-1: a step a machine could run but the tools cannot yet is its own tag, with its issue.
code "#973 AC-1 plan accepts a not-automated step with its issue" 0 sh "$ho" plan "$S5"
has "#973 AC-1 plan prints the step as not automated with its issue" "$W/out" "not-automated #974"
has "#973 AC-1 plan counts not-automated steps apart" "$W/out" "1 not-automated"
sed 's/\[not automated: #974\]/[not automated: soon]/' "$S5" > "$W/na-noissue.md"
code "#973 AC-1 a not-automated step with no issue number is refused" 2 sh "$ho" plan "$W/na-noissue.md"
has "#973 AC-1 the refusal asks for an issue" "$W/out" "an issue number"
sed 's/\[not automated: #974\]/[not automated: #]/' "$S5" > "$W/na-empty.md"
code "#973 AC-1 a not-automated step with an empty issue is refused" 2 sh "$ho" plan "$W/na-empty.md"
R5="$W/run5"
report5() {
  code "$1" "$2" env LEDGER_SAYS=passed sh "$ho" report --run "$R5" --commit "$C" --out "$TABLE" --candidates "$W/cand" --no-github
}
sh "$ho" start --run "$R5" --steps "$S5" --bundle "$DEV" > /dev/null
sh "$ho" shot --run "$R5" M-1 > /dev/null
sh "$ho" record --run "$R5" M-1 failed > /dev/null
sh "$ho" record --run "$R5" M-2 not-run --reason not-reached > /dev/null
sh "$ho" record --run "$R5" K-1 passed > /dev/null
code "#973 AC-1 record refuses a not-automated step" 2 sh "$ho" record --run "$R5" N-1 passed
report5 "AC-2 a pass with red steps" 1
verdict "#973 AC-1 the table writes a not-automated step with its issue" N-1 "not automated #974"

verdict "AC-2 a failed record reads failed" M-1 "failed"
verdict "AC-2 a not-run record reads its reason" M-2 "not run (not-reached)"
verdict "AC-2 an m step with no evidence file is not run" K-1 "not run (no evidence)"
has "AC-3 a job step reaches the ledger as a job tag" "$W/spec-seen.md" "[job: build step]"
has "AC-3 --no-github reaches the ledger" "$W/ledger.log" "--no-github"
has "AC-13 the version comes from the steps file's name" "$TABLE" "Hands-on pass of 9.9.9"
sh "$ho" record --run "$R5" M-2 not-run --reason cannot-drive > /dev/null
report5 "AC-2 a pass with a step the tools cannot drive" 1
verdict "AC-2 a control the tools cannot drive reads its own reason" M-2 "not run (cannot-drive)"
sh "$ho" record --run "$R5" M-1 passed > /dev/null
sh "$ho" record --run "$R5" M-2 passed > /dev/null
sh "$ho" record --run "$R5" K-1 failed --evidence "$W/k1.txt" > /dev/null
report5 "AC-2 a pass with a step that has no state" 1
verdict "AC-10 a step with a precondition and no state before is not run" M-2 "not run (no state before)"
verdict "AC-2 an m step recorded failed reads failed" K-1 "failed"
sh "$ho" state --run "$R5" M-2 before > /dev/null
report5 "AC-2 a pass with a step that has no result state" 1
verdict "AC-10 a step with a result check and no state after is not run" M-2 "not run (no state after)"
sh "$ho" state --run "$R5" M-2 after > /dev/null
sh "$ho" record --run "$R5" K-1 passed --evidence "$W/k1.txt" > /dev/null
report5 "AC-2 a pass with a step that has no screenshot" 1
verdict "AC-2 a step whose checks pass but has no screenshot is not run" M-2 "not run (no screenshot)"
sh "$ho" shot --run "$R5" M-2 > /dev/null
report5 "AC-2 a pass where every runner step passed exits 0" 0
lacks "AC-7 the table's header holds no path outside the repository" "$TABLE" "$W"
lacks "AC-7 the candidate line holds no path outside the repository" "$W/cand/$C.md" "$W"
code "AC-7 report refuses a table name outside the results pattern" 2 sh "$ho" report --run "$R5" --commit "$C" --out "$W/notes about Ann.md" --candidates "$W/cand"
if [ -e "$W/notes about Ann.md" ]; then not_ok "AC-7 a table with a refused name is not written"; else ok "AC-7 a table with a refused name is not written"; fi
code "AC-7 report refuses free text in place of the version in the table's name" 2 sh "$ho" report --run "$R5" --commit "$C" --out "$W/2000-01-01-hands-on-Ann said hello.md" --candidates "$W/cand"
if [ -e "$W/2000-01-01-hands-on-Ann said hello.md" ]; then not_ok "AC-7 a table named with free text is not written"; else ok "AC-7 a table named with free text is not written"; fi
code "AC-7 report refuses a folder under docs/results" 2 sh "$ho" report --run "$R5" --commit "$C" --out "$root/docs/results/Ann said hello/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand"
if [ -e "$root/docs/results/Ann said hello" ]; then not_ok "AC-7 a refused folder under docs/results is not made"; else ok "AC-7 a refused folder under docs/results is not made"; fi
lacks "AC-7 a refused folder's name never reaches the candidate line" "$W/cand/$C.md" "Ann said"
has "AC-7 its candidate line says passed" "$W/cand/$C.md" "hands-on passed"
mkdir -p "$W/shots-keep"
mv "$R5/shots/"M-1-* "$W/shots-keep/"
report5 "AC-2 a pass whose screenshot files are gone" 1
verdict "AC-2 a shot whose file is gone is not evidence" M-1 "not run (no screenshot)"
mv "$W/shots-keep/"* "$R5/shots/"
echo "numbers" > "$W/Ann said hello.txt"
sh "$ho" record --run "$R5" K-1 passed --evidence "$W/Ann said hello.txt" > /dev/null
report5 "AC-7 a pass with evidence named by hand" 0
lacks "AC-7 a path typed by hand never reaches the table" "$TABLE" "Ann said"
has "AC-7 an evidence file outside the repository is only said to exist" "$TABLE" "a file outside the repository"
sh "$ho" record --run "$R5" K-1 failed --evidence "$W/Ann said hello.txt" > /dev/null
report5 "AC-7 a pass with a failed m step's file named by hand" 1
lacks "AC-7 a failed m step's path typed by hand never reaches the table" "$TABLE" "Ann said"
sh "$ho" record --run "$R5" K-1 passed --evidence "$W/k1.txt" > /dev/null
touch -t 200001010000 "$W/k1.txt"
report5 "AC-2 a pass whose m evidence predates the build" 1
verdict "AC-2 an m step whose evidence predates the build is not run" K-1 "not run (old evidence)"
touch "$W/k1.txt"

# The interrupted step passes only on evidence taken after the resume.
R10="$W/run10"
sh "$ho" stop --run "$R5" > /dev/null
sh "$ho" start --run "$R10" --steps "$S5" --bundle "$DEV" > /dev/null
sh "$ho" shot --run "$R10" M-1 > /dev/null
sh "$ho" state --run "$R10" M-2 before > /dev/null
sh "$ho" state --run "$R10" M-2 after > /dev/null
sh "$ho" shot --run "$R10" M-2 > /dev/null
sh "$ho" interrupt --run "$R10" M-1 > /dev/null
code "AC-6 the interrupted step's passed record waits for a resume" 1 sh "$ho" record --run "$R10" M-1 passed
code "AC-6 start --resume after an interrupt" 0 sh "$ho" start --run "$R10" --steps "$S5" --bundle "$DEV" --resume
sh "$ho" record --run "$R10" M-1 passed > /dev/null
sh "$ho" record --run "$R10" M-2 passed > /dev/null
sh "$ho" record --run "$R10" K-1 passed --evidence "$W/k1.txt" > /dev/null
report10() {
  code "$1" "$2" env LEDGER_SAYS=passed sh "$ho" report --run "$R10" --commit "$C" --out "$TABLE" --candidates "$W/cand" --no-github
}
report10 "AC-6 a pass whose evidence predates the interrupt" 1
verdict "AC-6 the interrupted step's shot from before the interrupt does not count" M-1 "not run (no screenshot)"
verdict "AC-6 a step's states from before the interrupt do not count" M-2 "not run (no state before)"
verdict "AC-6 an m step's file from before the interrupt does not count" K-1 "not run (old evidence)"
sh "$ho" shot --run "$R10" M-1 > /dev/null
sh "$ho" state --run "$R10" M-2 before > /dev/null
sh "$ho" state --run "$R10" M-2 after > /dev/null
sh "$ho" shot --run "$R10" M-2 > /dev/null
touch "$W/k1.txt"
report10 "AC-6 a pass done again after the resume" 0
verdict "AC-6 the interrupted step passes on a shot after the resume" M-1 "passed"
verdict "AC-6 a step passes on states after the resume" M-2 "passed"

# A store the running app holds open in WAL mode: read through its -shm, read-only.
mv "$DATA/hyperme.sqlite3" "$W/tasks.keep"
code "AC-10 an after check on a missing store" 0 sh "$ho" state --run "$R10" M-2 after
has "AC-10 an after check on a missing store is not run, not ok" "$W/out" "M-2 after: not-run:precondition"
code "AC-10 the sync check on a missing store" 1 sh "$ho" wait-sync --run "$R10" --seconds 1
if [ -e "$DATA/hyperme.sqlite3" ]; then not_ok "AC-10 the sync check never makes a missing store"; else ok "AC-10 the sync check never makes a missing store"; fi
mv "$W/tasks.keep" "$DATA/hyperme.sqlite3"
python3 -c '
import os, sqlite3, sys, time
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA journal_mode=WAL")
db.execute("PRAGMA wal_autocheckpoint=0")
db.execute("INSERT INTO task (title, status) VALUES (\"an old to-do\", \"open\")")
db.commit()
open(sys.argv[2] + "/writer.ready", "w").close()
for _ in range(600):
    if os.path.exists(sys.argv[2] + "/writer.done"):
        break
    time.sleep(0.05)
db.execute("DELETE FROM task WHERE rowid = (SELECT MAX(rowid) FROM task)")
db.commit()
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
db.close()
' "$DATA/hyperme.sqlite3" "$W" &
writer=$!
i=0
while [ ! -e "$W/writer.ready" ] && [ "$i" -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
shm_before=$(cksum < "$DATA/hyperme.sqlite3-shm")
sh "$ho" state --run "$R10" M-2 after > "$W/out" 2>&1 || true
if [ "$(cksum < "$DATA/hyperme.sqlite3-shm")" = "$shm_before" ]; then ok "AC-10 a read leaves the running app's -shm unchanged"; else not_ok "AC-10 a read leaves the running app's -shm unchanged"; fi
has "AC-10 a check reads rows the running app has in its -wal" "$W/out" "M-2 after: failed (1=2)"
touch "$W/writer.done"
wait "$writer"
tidy
: > "$DATA/hyperme.sqlite3-wal"
code "AC-10 a -wal without its -shm is refused" 1 sh "$ho" state --run "$R10" M-2 after
has "AC-10 the refusal names the -wal without its -shm" "$W/out" "a -wal file without its -shm"
if [ -e "$DATA/hyperme.sqlite3-shm" ]; then not_ok "AC-10 a refused read makes no -shm"; else ok "AC-10 a refused read makes no -shm"; fi
rm -f "$DATA/hyperme.sqlite3-wal"
sh "$ho" stop --run "$R10" > /dev/null

# A +n check counts its base before the step: a missing store there is a failed precondition.
S11="$W/plus.md"
cat > "$S11" <<'EOF'
| # | Item | Who |
| --- | --- | --- |
| M-1 | count | [mac: M-1] |

## Runner blocks

### M-1
do: Add a to-do
expect: one more to-do
check: after | tasks | SELECT COUNT(*) FROM task | +1
EOF
sh "$ho" start --run "$W/run11" --steps "$S11" --bundle "$DEV" > /dev/null
mv "$DATA/hyperme.sqlite3" "$W/tasks.keep"
sh "$ho" state --run "$W/run11" M-1 before > "$W/out" 2>&1 || true
has "AC-10 a +n base on a missing store is a failed precondition" "$W/out" "M-1 before: not-run:precondition"
mv "$W/tasks.keep" "$DATA/hyperme.sqlite3"
sh "$ho" stop --run "$W/run11" > /dev/null

# A +n check after an interrupt needs its base counted again after it (M-7 to M-10 of 0.3.1).
R13="$W/run13"
report13() {
  code "$1" "$2" sh "$ho" report --run "$R13" --commit "$C" --out "$TABLE" --candidates "$W/cand" --no-github
}
sh "$ho" start --run "$R13" --steps "$S11" --bundle "$DEV" > /dev/null
sh "$ho" state --run "$R13" M-1 before > /dev/null
sql hyperme.sqlite3 "INSERT INTO task (title, status) VALUES ('made before the interrupt', 'open');"
sh "$ho" interrupt --run "$R13" M-1 > /dev/null
sh "$ho" start --run "$R13" --steps "$S11" --bundle "$DEV" --resume > /dev/null
sh "$ho" state --run "$R13" M-1 after > "$W/out" 2>&1 || true
has "AC-6 a +n after an interrupt never takes its base from before it" "$W/out" "M-1 after: not-run:precondition"
sh "$ho" shot --run "$R13" M-1 > /dev/null
sh "$ho" record --run "$R13" M-1 passed > /dev/null
report13 "AC-6 a pass with a +n step resumed without its base" 1
verdict "AC-6 a +n step needs a state before taken after the interrupt" M-1 "not run (no state before)"
sh "$ho" state --run "$R13" M-1 before > /dev/null
sql hyperme.sqlite3 "INSERT INTO task (title, status) VALUES ('made after the resume', 'open');"
sh "$ho" state --run "$R13" M-1 after > /dev/null
report13 "AC-6 a +n step done again after the resume" 0
verdict "AC-6 a +n step counted again after the resume passes" M-1 "passed"
# A second interrupt: evidence taken between the two does not count after the second.
sh "$ho" interrupt --run "$R13" M-1 > /dev/null
sh "$ho" start --run "$R13" --steps "$S11" --bundle "$DEV" --resume > /dev/null
sh "$ho" record --run "$R13" M-1 passed > /dev/null
report13 "AC-6 a pass after a second interrupt" 1
verdict "AC-6 evidence between two interrupts does not count after the second" M-1 "not run (no state before)"
sh "$ho" state --run "$R13" M-1 before > /dev/null
sh "$ho" shot --run "$R13" M-1 > /dev/null
report13 "AC-6 a pass with an after state from before the interrupt" 1
verdict "AC-6 an after state from before the interrupt does not count" M-1 "not run (no state after)"
sh "$ho" stop --run "$R13" > /dev/null
sql hyperme.sqlite3 "DELETE FROM task WHERE title LIKE 'made %';"

variant hexfn "s/FROM task | >= 0/FROM task WHERE hex(title) = '' | >= 0/"
R6="$W/run6"
sh "$ho" stop --run "$R5" > /dev/null
sh "$ho" start --run "$R6" --steps "$W/hexfn.md" --bundle "$DEV" --skip-paid > /dev/null
code "AC-10 a function outside the list is refused when the check runs" 1 sh "$ho" state --run "$R6" M-2 before
mv "$DATA/history/history.sqlite3" "$W/history.keep"
sh "$ho" state --run "$R6" M-4 before > /dev/null
if [ -e "$DATA/history/history.sqlite3" ]; then not_ok "AC-10 a check never makes a missing store"; else ok "AC-10 a check never makes a missing store"; fi
mv "$W/history.keep" "$DATA/history/history.sqlite3"
sh "$ho" stop --run "$R6" > /dev/null
drop "$MINE"
: > "$W/open.log"
code "AC-7 start refuses a version that is not a version number" 2 sh "$ho" start --run "$W/run-v" --steps "$STEPS" --bundle "$DEV" --skip-paid --version "the mail from Ann"
if [ -e "$W/run-v/run.txt" ]; then not_ok "AC-7 a refused version starts no run"; else ok "AC-7 a refused version starts no run"; fi
code "AC-4 start with --keys when the installed app is not running" 0 sh "$ho" start --run "$W/run7" --steps "$STEPS" --bundle "$DEV" --skip-paid --keys
has "AC-4 the keys switch reaches the copy" "$W/open.log" "HYPERME_DEV_KEYS=1"
sh "$ho" stop --run "$W/run7" > /dev/null

# A menu-bar step runs only while the installed app is closed (two menus hold "Quit HyperMe").
awk '{print} /^window: menu$/{print "needs: installed-closed"}' "$STEPS" > "$W/closed.md"
R8="$W/run8"
sh "$ho" start --run "$R8" --steps "$W/closed.md" --bundle "$DEV" --skip-paid > /dev/null
sh "$ho" shot --run "$R8" M-1 > /dev/null
sh "$ho" record --run "$R8" M-1 passed > /dev/null
sh "$ho" report --run "$R8" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-4 a menu step with no state before is not run" M-1 "not run (no state before)"
code "AC-4 a menu step's state before" 0 sh "$ho" state --run "$R8" M-1 before
has "AC-4 a menu step is ok with the installed app closed" "$W/out" "M-1 before: ok"
sh "$ho" report --run "$R8" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-4 a menu step with the installed app closed passes" M-1 "passed"
printf '902\t%s\n' "$MINE" >> "$W/ps.txt"
sh "$ho" state --run "$R8" M-1 before > "$W/out" 2>&1
has "AC-4 a menu step reads your-hyperme-open while the installed app runs" "$W/out" "not-run:your-hyperme-open"
sh "$ho" report --run "$R8" --commit "$C" --out "$TABLE" --candidates "$W/cand" > /dev/null || true
verdict "AC-4 a menu step while the installed app runs is not run" M-1 "not run (your-hyperme-open)"
drop '^902	'
sh "$ho" stop --run "$R8" > /dev/null

# A numbers file git has as committed is never fresh evidence: checkout gives it a new time.
G="$W/repo"
mkdir -p "$G/scripts" "$G/docs/results"
cp "$ho" "$G/scripts/hands-on.sh"
echo "numbers of another commit" > "$G/docs/results/old-numbers.md"
git -C "$G" init -q
git -C "$G" add -A
git -C "$G" -c user.name=t -c user.email=t@example.invalid commit -q -m made-up
touch "$G/docs/results/old-numbers.md"
sh "$G/scripts/hands-on.sh" start --run "$W/run9" --steps "$STEPS" --bundle "$DEV" --skip-paid > /dev/null
code "AC-2 record refuses a committed numbers file as evidence" 2 sh "$G/scripts/hands-on.sh" record --run "$W/run9" K-1 passed --evidence "$G/docs/results/old-numbers.md"
echo "numbers of this build" > "$G/docs/results/new-numbers.md"
code "AC-2 record takes a numbers file written on this build" 0 sh "$G/scripts/hands-on.sh" record --run "$W/run9" K-1 passed --evidence "$G/docs/results/new-numbers.md"
echo "changed" >> "$G/docs/results/old-numbers.md"
code "AC-2 record takes a committed file changed on this build" 0 sh "$G/scripts/hands-on.sh" record --run "$W/run9" K-1 passed --evidence "$G/docs/results/old-numbers.md"
sh "$G/scripts/hands-on.sh" stop --run "$W/run9" > /dev/null
sh "$G/scripts/hands-on.sh" report --run "$R5" --commit "$C" --out "$G/docs/results/2000-01-01-hands-on-9.9.9.md" --candidates "$W/cand" > /dev/null 2>&1 || true
if [ -f "$G/docs/results/2000-01-01-hands-on-9.9.9.md" ]; then ok "AC-7 a table in docs/results itself is written"; else not_ok "AC-7 a table in docs/results itself is written"; fi

# ------------------------------------------------------------------ AC-11: reset

INST="$HOME/Library/Application Support/HyperMe"
mkdir -p "$INST/history" "$DATA/presets" "$DATA/samples"
echo keep > "$INST/history/history.sqlite3"
echo keep > "$INST/hyperme.sqlite3"
echo keep > "$DATA/config.toml"
echo keep > "$DATA/presets/google.toml"
echo x > "$DATA/bubble-place.json"
echo x > "$DATA/hyperme.sqlite3-wal"
printf '4250\t%s\n' "$DEVEXE" >> "$W/ps.txt"
code "AC-11 reset refuses while a dev app runs" 2 sh "$ho" reset --yes
drop '^4250	'
printf '4251\t%s\n' "$LOOSE" >> "$W/ps.txt"
code "AC-11 reset refuses while a copy from target/ runs" 2 sh "$ho" reset --yes
drop '^4251	'
printf '4252\t/bin/zsh -c cd %s/hyperme && ls\n' "$W" >> "$W/ps.txt"
code "AC-11 a shell in a folder named hyperme is not a copy" 0 sh "$ho" reset
drop '^4252	'
code "AC-11 reset without --yes only lists" 0 sh "$ho" reset
has "AC-11 the list names the history folder" "$W/out" "history"
if [ -d "$DATA/history" ]; then ok "AC-11 a listing deletes nothing"; else not_ok "AC-11 a listing deletes nothing"; fi
mv "$DATA/samples" "$W/samples-real"
ln -s "$INST/history" "$DATA/samples"
code "AC-11 reset refuses a symbolic link among its entries" 2 sh "$ho" reset --yes
if [ -f "$INST/history/history.sqlite3" ] && [ -d "$DATA/history" ]; then ok "AC-11 a refused reset deletes nothing"; else not_ok "AC-11 a refused reset deletes nothing"; fi
rm "$DATA/samples"
mv "$W/samples-real" "$DATA/samples"
code "AC-11 reset --yes" 0 sh "$ho" reset --yes
for gone in history hyperme.sqlite3 hyperme.sqlite3-wal samples bubble-place.json; do
  if [ -e "$DATA/$gone" ]; then not_ok "AC-11 reset deletes $gone"; else ok "AC-11 reset deletes $gone"; fi
done
for kept in config.toml presets/google.toml; do
  if [ -f "$DATA/$kept" ]; then ok "AC-11 reset keeps $kept"; else not_ok "AC-11 reset keeps $kept"; fi
done
if [ -f "$INST/history/history.sqlite3" ] && [ -f "$INST/hyperme.sqlite3" ]; then ok "AC-11 reset never touches the installed app's folder"; else not_ok "AC-11 reset never touches the installed app's folder"; fi
mv "$DATA" "$W/dev-real"
ln -s "$INST" "$DATA"
code "AC-11 reset refuses a data folder that is a link" 2 sh "$ho" reset --yes
if [ -f "$INST/history/history.sqlite3" ]; then ok "AC-11 the linked folder's target is untouched"; else not_ok "AC-11 the linked folder's target is untouched"; fi
rm "$DATA"

# ------------------------------------------------------------------ the 0.3.1 steps file

code "AC-8 the 0.3.1 steps file is valid" 0 sh "$ho" plan "$root/docs/results/0-3-1-hands-on-steps.md"
has "AC-8 its machine steps run on the dev app" "$W/out" "M-14"
has "AC-8 its paid steps are counted" "$W/out" "model-call"
# How a block's expectations are kept is checked on M-4 as a machine step, with the block it had
# (commit 4de5aa5): a quoted line first, then a line of its own. The 0.3.1 file moved M-4 to the
# owner (P4) and dropped its block after this case was written, and the case went red with no
# workflow running it (issue 977 AC-5); the case no longer hangs on where M-4 sits today.
STEPS12="$W/2000-01-01-steps-m4.md"
awk -F '|' 'BEGIN { OFS = "|" } $2 ~ /^ M-4 $/ { $7 = " MACHINE [mac: M-4] " }
  /^### M-1$/ { print "### M-4"; print "window: Home, Settings → Connectors → Google → Tools"
    print "do: After M-3, set `search_threads` to Ask before, and look at the connector'"'"'s page; then set `search_threads` back to Read"
    print "expect: \"Mail is not updating: search_threads is set to Ask before.\""
    print "expect: Set back to Read, the line goes"; print "" } { print }' \
  "$root/docs/results/0-3-1-hands-on-steps.md" > "$STEPS12"
R12="$W/run12"
sh "$ho" start --run "$R12" --steps "$STEPS12" --bundle "$DEV" --skip-paid > /dev/null
# Every runner step before M-4 gets a verdict, so next names M-4.
i=0
while [ "$i" -lt 40 ]; do
  s=$(sh "$ho" next --run "$R12" | sed -n 's/^next: \([^ ]*\).*/\1/p')
  [ -z "$s" ] || [ "$s" = M-4 ] && break
  sh "$ho" record --run "$R12" "$s" failed > /dev/null
  i=$((i + 1))
done
code "AC-8 next gives M-4 after M-3" 0 sh "$ho" next --run "$R12"
has "AC-8 M-4 keeps its first expectation" "$W/out" "expect: \"Mail is not updating: search_threads is set to Ask before.\""
has "AC-8 M-4 keeps 'the line goes' as an expectation" "$W/out" "expect: Set back to Read, the line goes"
sh "$ho" stop --run "$R12" > /dev/null

if [ "$failures" -ne 0 ]; then
  echo "# $failures failed"
  exit 1
fi
echo "# all passed"
