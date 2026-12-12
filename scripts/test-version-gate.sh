#!/bin/sh
# Tests scripts/version-gate.sh (test-system plan, item T-12, AC-1 and AC-2). The costly failure
# is a gate that says green for a version that is not robust. So, past one all-green candidate,
# every case plants one bad input and expects that question, and only that one, red: an untagged
# step, a person code outside P1 to P7, an `[m]` or `[mac]` step with no green result, an owner
# row naming a test that does not exist or in prose, a stale or silent nightly, a provider change
# with no check, a missing release record, a report that ran nothing read as passed.
#
# Everything is made up: a throwaway git repository, reports in the ledger's own formats, a steps
# file, a hands-on table, a candidate record, a stand-in `gh` and a stand-in budget tool. The
# gate's own helpers run for real (hands-on.sh plan, rig-ledger.sh, budget-nightly.sh --check).
#
# Prints `ok <case>` or `not ok <case>` per case, and exits non-zero when any case failed.
#
#   sh scripts/test-version-gate.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
gate="$root/scripts/version-gate.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
failures=0

ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# ------------------------------------------------------------------ a made-up repository

R="$work/repo"
mkdir -p "$R/crates/hyperme-providers/src" "$R/crates/hyperme-core/tests" "$R/scripts" \
  "$R/docs/results/candidates"
git -C "$R" init -q
git -C "$R" config user.email gate@example.invalid
git -C "$R" config user.name gate
git -C "$R" config commit.gpgsign false
git -C "$R" config tag.gpgsign false
echo "v1" > "$R/crates/hyperme-providers/src/speechmatics.rs"
echo "v1" > "$R/crates/hyperme-providers/src/mcp.rs"
echo "pub mod speechmatics;" > "$R/crates/hyperme-providers/src/lib.rs"
mkdir -p "$R/crates/hyperme-providers/src/llm"
echo "v1" > "$R/crates/hyperme-providers/src/llm/openai.rs"
cat > "$R/scripts/provider-files.txt" <<'EOF'
# made up
provider speechmatics.rs
provider lib.rs
provider llm/
connector mcp.rs
EOF
cat > "$R/crates/hyperme-core/tests/mail.rs" <<'EOF'
#[test]
fn the_fake_applies_the_jobs_allowlist() {}
#[test]
fn a_test_that_fails() {}
#[test]
fn a_test_no_report_holds() {}
EOF
printf '#!/bin/sh\necho case-a\n' > "$R/scripts/test-made-up.sh"
git -C "$R" add -A && git -C "$R" commit -qm base
git -C "$R" tag v0.3.0
BASE=$(git -C "$R" rev-parse HEAD)
echo "v2" > "$R/crates/hyperme-providers/src/speechmatics.rs"
git -C "$R" commit -qam "a provider change"
CHANGE=$(git -C "$R" rev-parse HEAD)
echo "v2" > "$R/crates/hyperme-providers/src/mcp.rs"
git -C "$R" commit -qam "a connector change"
C=$(git -C "$R" rev-parse HEAD)   # the candidate

# ------------------------------------------------------------------ reports for the candidate

REP="$work/reports"
mkdir -p "$REP/linux" "$REP/scripts"
echo "$C" > "$REP/linux/commit"
echo "run 7" > "$REP/linux/run"
cat > "$REP/linux/core.junit.xml" <<'EOF'
<testsuites>
  <testsuite name="hyperme-core::mail">
    <testcase name="the_fake_applies_the_jobs_allowlist"/>
    <testcase name="a_test_that_fails"><failure message="no"/></testcase>
    <testcase name="a_skipped_test"><skipped/></testcase>
  </testsuite>
</testsuites>
EOF
echo "$C" > "$REP/scripts/commit"
printf '# scripts/test-made-up.sh\nok case-a\n# exit 0\n' > "$REP/scripts/made-up.tap"

# ------------------------------------------------------------------ the version's records

STEPS="$work/steps.md"
write_steps() {
  cat > "$STEPS" <<'EOF'
# Made-up steps

| # | Item | Action | Expected | Who |
| --- | --- | --- | --- | --- |
| S-1 | setup | Build it | — | OWNER [person: P2] |
| R-1 | unit | — | — | [run: hyperme_core::mail::the_fake_applies_the_jobs_allowlist] |
| M-1 | menu | Open the menu | "Updates are off" | MACHINE [mac: M-1] |
| K-1 | idle | A script | numbers | [m: scripts/hands-on.sh] |

## Runner blocks

### M-1
window: menu
do: Open the menu-bar menu
expect: Updates are off in a test copy
EOF
}

TABLE="docs/results/2026-12-11-hands-on-0.3.2.md"
write_table() { # <commit of the dev app> <verdict of M-1> <verdict of K-1> [<verdict of R-1>]
  sum=$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest()[:12])' "$STEPS")
  cat > "$R/$TABLE" <<EOF
# Hands-on pass of 0.3.2

Dev app \`org.hyperme.HyperMe.dev\` built from \`$1\`; steps file \`steps.md\` (SHA-256 \`$sum\`); keys no; paid none.

| Step | Tag | Verdict | Where | Commit | Evidence |
| --- | --- | --- | --- | --- | --- |
| S-1 | person | needs a person P2 | — | ${1%"${1#???????}"} | — |
| R-1 | run | ${4:-passed} | the ledger | ${1%"${1#???????}"} | — |
| M-1 | mac | $2 | the dev app on his Mac | ${1%"${1#???????}"} | shots/M-1.png |
| K-1 | m | $3 | his Mac, a script | ${1%"${1#???????}"} | k.txt |
EOF
}

REC="$R/docs/results/candidates/$C.md"
write_record() {
  mkdir -p "$R/docs/results"
  echo "# made up" > "$R/docs/results/2026-12-11-update-test.md"
  cat > "$REC" <<EOF
hands-on passed $TABLE
update-test passed docs/results/2026-12-11-update-test.md
idle-compare passed https://github.com/example/runs/1
rehearsal passed $RUN
EOF
  rehearsal_run "$C" success
}
# The rehearsal run the record's line names (#920), as gh api answers for it.
RUN=https://github.com/AndresHG/HyperMe/actions/runs/2
rehearsal_run() { # <head commit> <conclusion> [<event>] [<workflow>]
  mkdir -p "$FIX"
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "${4:-.github/workflows/release-rehearsal.yml}" "${3:-workflow_dispatch}" \
    "$(git -C "$R" rev-parse "$1")" completed "$2" "$RUN" > "$FIX/run-2.tsv"
}

write_provider_check() { # <commit> <result>
  cat > "$R/docs/results/2026-12-11-provider-check.md" <<EOF
# Provider check, 2026-12-11

Commit: $1
Result: $2

- speech speechmatics \`x\`: passed, 300 ms
EOF
}

LEDGER_FILE="$R/docs/results/sittings-ledger.md"
write_ledger() { # extra rows on stdin are appended
  {
    cat <<'EOF'
# The sittings ledger

## Found by the owner

| Version | What | Issue | Why no check caught it | The check added |
| --- | --- | --- | --- | --- |
| 0.3.0 | Old fault | #1 | none | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist` |
EOF
    cat
    printf '\n## Caught before him, 0.3.1\n\n| Pull request | Gate | What |\n| --- | --- | --- |\n| 1 | review | prose is fine here |\n'
  } > "$LEDGER_FILE"
}

# ------------------------------------------------------------------ stand-in gh and budget tool

FIX="$work/gh"
mkdir -p "$FIX"
cat > "$work/gh.sh" <<'EOF'
#!/bin/sh
# A stand-in for gh: answers from files in $GATE_FIX, and only when run inside the repository
# the gate was given (--root), as the real gh needs.
[ "$(pwd -P)" = "$GATE_ROOT" ] || { echo "gh stand-in: run in $(pwd -P), not in the repository" >&2; exit 9; }
case "$1 $2" in
  "run list")
    while [ $# -gt 0 ]; do [ "$1" = --workflow ] && wf=$2; shift; done
    cat "$GATE_FIX/runs-$wf.json" 2>/dev/null || echo "[]" ;;
  "issue list") cat "$GATE_FIX/issues.json" 2>/dev/null || echo "[]" ;;
  # candidate-record.sh check reads a run: its fields as the --jq of read_run prints them.
  "api repos/"*) id=${2##*/}; cat "$GATE_FIX/run-$id.tsv" 2>/dev/null || { echo "HTTP 404: no run $id" >&2; exit 1; } ;;
  *) echo "gh stand-in: $*" >&2; exit 9 ;;
esac
EOF
NOW="2026-12-11T12:00:00Z"
run_at() { # <hours before NOW> <conclusion> -> one run
  python3 -c 'import datetime,sys,json
t=datetime.datetime(2026,12,11,12,tzinfo=datetime.timezone.utc)-datetime.timedelta(hours=float(sys.argv[1]))
print(json.dumps([{"databaseId":1,"status":"completed","conclusion":sys.argv[2],"event":"schedule","createdAt":t.strftime("%Y-%m-%dT%H:%M:%SZ"),"url":"https://example.invalid/run/1"}]))' "$1" "$2"
}
printf 'app-start.yml Nightly app start is red\n' > "$R/scripts/nightly-jobs.txt"
run_at 10 success > "$FIX/runs-app-start.yml.json"
echo "[]" > "$FIX/issues.json"

# The budget nightly's report tool: --check answers from $BUDGET_VERDICT and $BUDGET_AGE_H.
cat > "$work/quality.sh" <<'EOF'
#!/bin/sh
# budgets --check <file> --max-age-hours <n>
[ "$1 $2" = "budgets --check" ] || { echo "stand-in: $*" >&2; exit 9; }
[ "$4" = --max-age-hours ] || { echo "stand-in: no --max-age-hours" >&2; exit 9; }
if [ "${BUDGET_AGE_H:-1}" -gt "$5" ]; then echo "red: the last result is older than $5 hours"; exit 1; fi
case "${BUDGET_VERDICT:-green}" in
  green) echo green; exit 0 ;;
  red) echo red; exit 1 ;;
  no_data) echo "no data"; exit 3 ;;
esac
EOF
chmod +x "$work/quality.sh" "$work/gh.sh"
mkdir -p "$work/budgets"

export GATE_FIX="$FIX"
GATE_ROOT=$(cd "$R" && pwd -P); export GATE_ROOT
export VERSION_GATE_GH="sh $work/gh.sh"
export VERSION_GATE_NOW="$NOW"
export VERSION_GATE_BUDGET="sh $root/scripts/budget-nightly.sh --check --tool $work/quality.sh --out-dir $work/budgets"

fresh() {
  write_steps
  write_table "$C" passed passed
  write_record
  write_provider_check "$CHANGE" passed
  write_ledger < /dev/null
  printf 'app-start.yml Nightly app start is red\n' > "$R/scripts/nightly-jobs.txt"
  run_at 10 success > "$FIX/runs-app-start.yml.json"
  echo "[]" > "$FIX/issues.json"
  unset BUDGET_VERDICT BUDGET_AGE_H VERSION_GATE_LEDGER || true
}

OUT="$work/out"
run_gate() { # extra arguments; output in $OUT, exit code in $code
  set +e
  (cd "$work" && sh "$gate" --root "$R" --commit "$C" --version 0.3.2 --steps "$STEPS" --reports "$REP" --no-github "$@") > "$OUT" 2>&1
  code=$?
  set -e
}

# expect <case> <R-n> <word>: that line has that word
expect() {
  got=$(grep "^$2 " "$OUT" || true)
  case "$got" in
    "$2 $3 "*) ok "$1" ;;
    *) not_ok "$1"; echo "#   expected '$2 $3', got: ${got:-no line}"; sed 's/^/#   /' "$OUT" ;;
  esac
}
# only_red <case> <R-n>: that question is red and every other answered one is not
only_red() {
  others=$(grep '^R-[0-9] red' "$OUT" | grep -v "^$2 " || true)
  if grep -q "^$2 red " "$OUT" && [ -z "$others" ] && [ "$code" = 1 ]; then ok "$1"; else
    not_ok "$1"; echo "#   exit $code"; sed 's/^/#   /' "$OUT"; fi
}
has() { if grep -qF -- "$2" "$OUT"; then ok "$1"; else not_ok "$1"; echo "#   '$2' not in:"; sed 's/^/#   /' "$OUT"; fi; }

# ------------------------------------------------------------------ AC-1: all green, one line each

fresh
run_gate
if [ "$code" = 0 ] && [ "$(grep -c '^R-[1-6] green ' "$OUT")" = 6 ] && [ "$(grep -c '^R-' "$OUT")" = 6 ]; then
  ok "AC-1 a candidate with every input green answers R-1 to R-6 green, one line each, exit 0"
else
  not_ok "AC-1 a candidate with every input green answers R-1 to R-6 green, one line each, exit 0"
  echo "#   exit $code"; sed 's/^/#   /' "$OUT"
fi

fresh
run_gate steps release
if [ "$(grep -c '^R-' "$OUT")" = 2 ] && grep -q '^R-1 ' "$OUT" && grep -q '^R-5 ' "$OUT"; then
  ok "AC-1 a named question answers only that question"
else not_ok "AC-1 a named question answers only that question"; sed 's/^/#   /' "$OUT"; fi

set +e
sh "$gate" --root "$R" --bogus > "$OUT" 2>&1; code=$?
set -e
if [ "$code" = 2 ]; then ok "AC-1 an unknown argument is a wrong call (exit 2)"; else not_ok "AC-1 an unknown argument is a wrong call (exit 2), got $code"; fi

# ------------------------------------------------------------------ AC-1, R-1: the steps

fresh
sed -i.bak 's/| MACHINE \[mac: M-1\] |/| MACHINE |/' "$STEPS"
run_gate
only_red "AC-1 R-1 is red for a step with no tag" R-1
has "AC-1 R-1 says the steps file is refused" "the steps file is refused"

fresh
sed -i.bak 's/\[person: P2\]/[person: P9]/' "$STEPS"
run_gate
only_red "AC-1 R-1 is red for a person code outside P1 to P7" R-1

fresh
sed -i.bak 's/\[person: P2\]/[person: M]/' "$STEPS"
run_gate
only_red "AC-1 R-1 is red for M given as a person's reason (plan finding R3)" R-1

fresh
write_table "$C" "not run (no verdict)" passed
run_gate
only_red "AC-1 R-1 is red for a [mac] step with no green result" R-1
has "AC-1 R-1 names the [mac] step" "M-1 [mac]"

fresh
write_table "$C" passed failed
run_gate
only_red "AC-1 R-1 is red for an [m] step that failed" R-1
has "AC-1 R-1 names the [m] step" "K-1 [m]"

fresh
grep -v '^| K-1 ' "$R/$TABLE" > "$R/$TABLE.new" && mv "$R/$TABLE.new" "$R/$TABLE"
run_gate
only_red "AC-1 R-1 is red for an [m] step missing from the hands-on table" R-1

fresh
sed -i.bak 's/the_fake_applies_the_jobs_allowlist\]/a_test_no_report_holds]/' "$STEPS"
write_table "$C" passed passed "not run"
run_gate
only_red "AC-1 R-1 is red for a [run] step whose test no report holds" R-1

fresh
cp "$R/$TABLE" "$work/outside-table.md"
grep -v '^hands-on ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
echo "hands-on passed ../outside-table.md" >> "$REC"
run_gate
expect "AC-1 R-1 is red for a hands-on table outside the repository" R-1 red
expect "AC-1 R-6 is red for that line's evidence outside the repository" R-6 red

fresh
grep -v '^hands-on ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
run_gate
only_red "AC-1 R-1 is red when the candidate record has no hands-on line" R-1
has "AC-1 R-1 says the record has no hands-on line" "the candidate record has no hands-on line"

fresh
write_table "$C" passed passed
sed -i.bak 's/Build it/Build it again/' "$STEPS"
run_gate
only_red "AC-1 R-1 is red when the hands-on table answers another steps file" R-1

fresh
write_table "$C" failed passed
echo "| M-1 | mac | passed | the dev app on his Mac | ${C%"${C#???????}"} | shots/M-1.png |" >> "$R/$TABLE"
run_gate
only_red "AC-1 R-1 is red when the hands-on table lists a step twice (review of PR 910)" R-1

fresh
# shellcheck disable=SC2016 # the backticks are the table's, not the shell's
sed -i.bak 's/SHA-256 `\([0-9a-f]\{4\}\)[0-9a-f]*`/SHA-256 `\1`/' "$R/$TABLE"
run_gate
only_red "AC-1 R-1 is red for a steps hash shorter than 12 characters" R-1

fresh
set +e
sh "$gate" --root "$R" --commit "$C" --version 0.3.2 --reports "$REP" --no-github steps > "$OUT" 2>&1; code=$?
set -e
expect "AC-1 R-1 is red with no steps file named" R-1 red

fresh
printf '# Made-up steps\n\nNo table here.\n' > "$STEPS"
run_gate
only_red "AC-1 R-1 is red for a steps file with no step (follow-up of PR 910)" R-1
has "AC-1 R-1 says the steps file has no step" "the steps file has no step"

fresh
write_table "${C%"${C#??????}"}" passed passed
run_gate
expect "AC-1 R-1 is red for a hands-on table naming only six characters of the commit" R-1 red

# ------------------------------------------------------------------ AC-2, R-2: the sittings ledger

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist` |
EOF
run_gate
expect "AC-2 R-2 is green for a row of the version whose test is in the tree and passed" R-2 green

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::a_test_that_does_not_exist` |
EOF
run_gate
only_red "AC-2 R-2 is red for a row naming a test that does not exist" R-2
has "AC-2 R-2 says the test is not in the tree" "is not in the tree"

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | the tests of PR 738 |
EOF
run_gate
only_red "AC-2 R-2 is red for a row in prose" R-2
has "AC-2 R-2 says the row is not test names" "is not test names in code spans"

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist` (PR 9) |
EOF
run_gate
only_red "AC-2 R-2 is red for code spans of a passing test with prose after them" R-2

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::a_test_that_fails` |
EOF
run_gate
only_red "AC-2 R-2 is red for a test in the tree that did not pass on the commit" R-2

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::a_test_no_report_holds` |
EOF
run_gate
only_red "AC-2 R-2 is red for a test in the tree that no report holds (ran nothing)" R-2

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `scripts/test-made-up.sh::case-a` |
EOF
run_gate
expect "AC-2 R-2 takes a shell test's case by its script and case name" R-2 green

fresh
write_ledger <<'EOF'
| 0.3.1 | Another version's fault | #3 | none | `hyperme_core::mail::a_test_that_fails` |
EOF
run_gate
expect "AC-2 R-2 holds only the rows of the version asked for" R-2 green

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist` |
EOF
sed -i.bak 's/^## Found by the owner$/## Found by the owner (0.3.2)/' "$LEDGER_FILE"
run_gate
only_red "AC-2 R-2 is red when the Found by the owner heading is not found (review of PR 910)" R-2

fresh
write_ledger <<'EOF'
| 0.3.2 | A new fault | #2 | none | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist` |
EOF
sed -i.bak 's/| The check added |$/| Check |/' "$LEDGER_FILE"
run_gate
only_red "AC-2 R-2 is red when the table's last column is not The check added" R-2

fresh
write_ledger <<'EOF'
| v0.3.2 | A new fault | #2 | none | `hyperme_core::mail::a_test_no_report_holds` |
EOF
run_gate
only_red "AC-2 R-2 is red for a row whose version is not a bare version (v0.3.2)" R-2

fresh
write_ledger <<'EOF'
| 0.3.2 (sitting 2) | A new fault | #2 | none | `hyperme_core::mail::a_test_no_report_holds` |
EOF
run_gate
only_red "AC-2 R-2 is red for a row whose version has words after it" R-2

fresh
set +e
sh "$gate" --root "$R" --commit "$C" --version v0.3.2 --steps "$STEPS" --reports "$REP" --no-github > "$OUT" 2>&1; code=$?
set -e
if [ "$code" = 2 ]; then ok "AC-2 --version v0.3.2 is a wrong call (exit 2)"; else not_ok "AC-2 --version v0.3.2 is a wrong call (exit 2), got $code"; fi

# The repository's own ledger: every "Found by the owner" row is test names in code spans, each
# name in the tree, and the 0.3.0 rows' tests are the ones PR 738 and PR 739 added.
set +e
sh "$gate" --root "$root" --version 0.3.1 --steps "$STEPS" --no-github ledger > "$OUT" 2>&1; code=$?
set -e
expect "AC-2 the repository's sittings ledger holds test names in code spans only" R-2 green
python3 - "$root" "$root/docs/results/sittings-ledger.md" > "$work/names" <<'PY'
import re, sys
inside = False
for line in open(sys.argv[2], encoding="utf-8"):
    if line.startswith("## "):
        inside = line.strip() == "## Found by the owner"
    elif inside and line.startswith("| 0.3.0 "):
        for n in re.findall(r"`([^`]+)`", line.rstrip().rstrip("|").split("|")[-1]):
            print(n)
PY
missing=""
while read -r n; do
  last=${n##*::}
  git -C "$root" grep -q -w -F "fn $last" HEAD -- '*.rs' || missing="$missing $n"
done < "$work/names"
if [ -s "$work/names" ] && [ -z "$missing" ]; then ok "AC-2 each test the 0.3.0 rows name is in the tree ($(wc -l < "$work/names" | tr -d ' ') names)"
else not_ok "AC-2 each test the 0.3.0 rows name is in the tree"; echo "#   missing:$missing"; fi

# ------------------------------------------------------------------ AC-1, R-3: the nightlies

fresh
run_gate
expect "AC-1 R-3 asks GitHub from the repository, not the current folder (follow-up of PR 910)" R-3 green

fresh
run_at 40 success > "$FIX/runs-app-start.yml.json"
run_gate
if grep -q '^R-3 late ' "$OUT" && [ "$code" = 0 ]; then ok "AC-1 R-3 says late, not red, for a nightly 40 hours old"
else not_ok "AC-1 R-3 says late, not red, for a nightly 40 hours old"; sed 's/^/#   /' "$OUT"; fi

fresh
run_at 61 success > "$FIX/runs-app-start.yml.json"
run_gate
only_red "AC-1 R-3 is red for a nightly older than 60 hours" R-3

fresh
run_at 5 failure > "$FIX/runs-app-start.yml.json"
run_gate
only_red "AC-1 R-3 is red for a red nightly with no open tracking issue" R-3

fresh
run_at 5 failure > "$FIX/runs-app-start.yml.json"
echo '[{"number":42,"title":"Nightly app start is red"}]' > "$FIX/issues.json"
run_gate
expect "AC-1 R-3 is green for a red nightly whose tracking issue is open (reported)" R-3 green

fresh
run_at 5 failure > "$FIX/runs-app-start.yml.json"
echo '[{"number":42,"title":"Nightly app start is red, maybe"}]' > "$FIX/issues.json"
run_gate
only_red "AC-1 R-3 takes only an issue with the exact title as the tracking issue" R-3

fresh
echo "[]" > "$FIX/runs-app-start.yml.json"
run_gate
only_red "AC-1 R-3 is red for a nightly with no run" R-3

# T-7 (spec 671 slice 8b): the repository's own list, with the live job. Before its first scheduled
# night R-3 is red for it; after a green night green; a red night with its issue open, reported.
real_list() {
  fresh
  cp "$root/scripts/nightly-jobs.txt" "$R/scripts/nightly-jobs.txt"
}
real_list
echo "[]" > "$FIX/runs-live.yml.json"
run_gate
only_red "T-7 R-3 with the repository's list is red until the live job's first night" R-3
real_list
run_at 10 success > "$FIX/runs-live.yml.json"
run_gate
expect "T-7 R-3 with the repository's list is green after a green live night" R-3 green
real_list
run_at 5 failure > "$FIX/runs-live.yml.json"
echo '[{"number":9,"title":"Nightly rig is red"}]' > "$FIX/issues.json"
run_gate
expect "T-7 R-3 reads a red live night as reported while live-report.sh's issue is open" R-3 green
real_list
run_at 5 failure > "$FIX/runs-live.yml.json"
run_gate
only_red "T-7 R-3 is red for a red live night with no tracking issue" R-3

fresh
python3 -c 'import json; print(json.dumps([{"databaseId":2,"status":"completed","conclusion":"success","event":"pull_request","createdAt":"2026-12-11T11:00:00Z","url":"u"}]))' > "$FIX/runs-app-start.yml.json"
run_gate
only_red "AC-1 R-3 does not take a pull request's run as the nightly" R-3

fresh
python3 -c 'import json; print(json.dumps([{"databaseId":3,"status":"completed","conclusion":"success","event":"workflow_dispatch","createdAt":"2026-12-11T11:00:00Z","url":"u"},{"databaseId":2,"status":"completed","conclusion":"failure","event":"schedule","createdAt":"2026-12-11T03:00:00Z","url":"u"}]))' > "$FIX/runs-app-start.yml.json"
run_gate
only_red "AC-1 R-3 does not let a hand-started green run hide a red night (review of PR 910)" R-3

fresh
BUDGET_VERDICT=red; export BUDGET_VERDICT
run_gate
only_red "AC-1 R-3 is red when the budget nightly's check is red" R-3

fresh
BUDGET_VERDICT=no_data; export BUDGET_VERDICT
run_gate
only_red "AC-1 R-3 is red when the budget nightly has no data" R-3

fresh
BUDGET_AGE_H=40; export BUDGET_AGE_H
run_gate
if grep -q '^R-3 late ' "$OUT" && [ "$code" = 0 ]; then ok "AC-1 R-3 says late for a budget result 40 hours old"
else not_ok "AC-1 R-3 says late for a budget result 40 hours old"; sed 's/^/#   /' "$OUT"; fi

fresh
BUDGET_AGE_H=61; export BUDGET_AGE_H
run_gate
only_red "AC-1 R-3 is red for a budget result older than 60 hours" R-3

fresh
: > "$R/scripts/nightly-jobs.txt"
run_gate
only_red "AC-1 R-3 is red when no nightly job is listed" R-3

# ------------------------------------------------------------------ AC-1, R-4: providers

fresh
write_provider_check "$BASE" passed
run_gate
only_red "AC-1 R-4 is red for a provider file changed after the newest check" R-4
has "AC-1 R-4 names the file" "speechmatics.rs"

fresh
write_provider_check "$CHANGE" failed
run_gate
only_red "AC-1 R-4 is red when the check after the change failed" R-4

fresh
git -C "$R" checkout -q -b sibling "$CHANGE"
echo "side" > "$R/crates/hyperme-providers/src/mcp.rs"
git -C "$R" commit -qm "a sibling of the candidate" -- crates/hyperme-providers/src/mcp.rs
SIB=$(git -C "$R" rev-parse HEAD)
git -C "$R" checkout -q "$C" 2>/dev/null
write_provider_check "$SIB" passed
run_gate
git -C "$R" branch -q -D sibling
only_red "AC-1 R-4 does not count a check on a commit the candidate does not contain (follow-up of PR 910)" R-4

fresh
write_provider_check "$C" passed
run_gate
expect "AC-1 R-4 is green for a check on the candidate itself" R-4 green

fresh
rm -f "$R/docs/results/2026-12-11-provider-check.md"
set +e
sh "$gate" --root "$R" --commit "$C" --since "$CHANGE" --version 0.3.2 --steps "$STEPS" --reports "$REP" --no-github providers > "$OUT" 2>&1; code=$?
set -e
expect "AC-1 R-4 needs no check for a connector file's change alone" R-4 green

fresh
git -C "$R" checkout -q -b extra "$C"
echo "new" > "$R/crates/hyperme-providers/src/groq.rs"
git -C "$R" add crates/hyperme-providers/src/groq.rs && git -C "$R" commit -qm "an unclassified file"
X=$(git -C "$R" rev-parse HEAD)
git -C "$R" checkout -q "$C" 2>/dev/null
write_provider_check "$X" passed
set +e
sh "$gate" --root "$R" --commit "$X" --version 0.3.2 --no-github providers > "$OUT" 2>&1; code=$?
set -e
expect "AC-1 R-4 is red for a file under the providers' src that the list does not classify" R-4 red
has "AC-1 R-4 names the unclassified file" "groq.rs is not classified"

# ------------------------------------------------------------------ AC-1, R-5: the release record

fresh
grep -v '^update-test ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
run_gate
only_red "AC-1 R-5 is red without the update test" R-5

fresh
echo "rehearsal failed https://github.com/example/runs/3" >> "$REC"
run_gate
only_red "AC-1 R-5 is red when the newest rehearsal failed" R-5

fresh
grep -v '^idle-compare ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
echo "idle-compare not run https://github.com/example/runs/4" >> "$REC"
run_gate
only_red "AC-1 R-5 is red when the idle comparison did not run" R-5

fresh
rm -f "$REC"
run_gate
expect "AC-1 R-5 is red with no candidate record" R-5 red

# #920: a passed rehearsal or update-test line names a green rehearsal run of this commit.
fresh
grep -v '^rehearsal ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
echo "rehearsal passed https://example.invalid/forged" >> "$REC"
run_gate
expect "#920 R-5 is red for a forged rehearsal line" R-5 red
expect "#920 R-6 is red for a forged rehearsal line" R-6 red

fresh
echo "update-test passed https://example.invalid/forged" >> "$REC"
run_gate
expect "#920 R-5 is red for a forged update-test line" R-5 red
expect "#920 R-6 is red for a forged update-test line" R-6 red

fresh
echo "update-test passed $RUN" >> "$REC"
run_gate
if [ "$code" = 0 ]; then ok "#920 a real-shaped rehearsal and update-test line of this commit's green run read green"; else
  not_ok "#920 a real-shaped line reads green"; sed 's/^/#   /' "$OUT"; fi

fresh
rehearsal_run "$C~1" success
run_gate
expect "#920 R-5 is red for a rehearsal run of another commit" R-5 red
has "#920 R-5 names the other commit" "rehearsed $(git -C "$R" rev-parse "$C~1")"
expect "#920 R-6 is red for a rehearsal run of another commit" R-6 red

fresh
rehearsal_run "$C" failure
run_gate
expect "#920 R-5 is red for a rehearsal run that did not conclude success" R-5 red

fresh
rehearsal_run "$C" success pull_request
run_gate
expect "#920 R-5 is red for a pull request's rehearsal run" R-5 red

fresh
rehearsal_run "$C" success workflow_dispatch .github/workflows/update-test.yml
run_gate
expect "#920 R-5 is red for a run of another workflow" R-5 red

fresh
rm -f "$FIX/run-2.tsv"
run_gate
expect "#920 R-5 is red when gh cannot read the run (no network)" R-5 red
expect "#920 R-6 is red when gh cannot read the run (no network)" R-6 red

fresh
grep -v '^rehearsal ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
echo "rehearsal passed docs/results/2026-12-11-update-test.md" >> "$REC"
run_gate
expect "#920 R-5 is red for a rehearsal line whose evidence is a file, not a run" R-5 red

fresh
grep -v '^rehearsal ' "$REC" > "$REC.new" && mv "$REC.new" "$REC"
echo "rehearsal passed https://github.com/someone/else/actions/runs/2" >> "$REC"
run_gate
expect "#920 R-5 is red for a link to another repository's run of the same number" R-5 red

# ------------------------------------------------------------------ AC-1, R-6: nothing ran reads as passed

fresh
sed -i.bak 's/the_fake_applies_the_jobs_allowlist\]/a_skipped_test]/' "$STEPS"
write_table "$C" passed passed passed
run_gate
expect "AC-1 R-6 is red when the hands-on table says passed for a skipped test" R-6 red
has "AC-1 R-6 says what the ledger said" "R-1 reads passed in the hands-on table, but the ledger says not run"

fresh
write_table "$(git -C "$R" rev-parse "$C~1")" passed passed
run_gate
expect "AC-1 R-6 is red for a hands-on table of another commit" R-6 red
expect "AC-1 R-1 is red too for a table of another commit" R-1 red

fresh
echo "update-test passed docs/results/no-such-file.md" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for a record line that says passed with no evidence" R-6

fresh
echo "upgrade passed https://example.invalid" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for a record line of no known kind" R-6

fresh
echo "update-test passed docs/results/candidates/$C.md" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for a passed line whose evidence is the record itself (follow-up of PR 910)" R-6

fresh
echo "update-test passed docs/Results/candidates/$C.md" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for the record as its own evidence with its capitals changed (follow-up of PR 910)" R-6

fresh
ln "$REC" "$R/docs/results/hard-link.md"
echo "update-test passed docs/results/hard-link.md" >> "$REC"
run_gate
rm -f "$R/docs/results/hard-link.md"
only_red "AC-1 R-6 is red for a hard link to the record as its evidence (follow-up of PR 910)" R-6

fresh
echo "rehearsal green https://example.invalid" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for a record line whose word is not passed, failed or not run" R-6

fresh
echo "update-test passed /etc/hosts" >> "$REC"
run_gate
only_red "AC-1 R-6 is red for evidence outside the repository (an absolute path)" R-6

fresh
echo "update-test passed ../outside.md" >> "$REC"
echo x > "$R/../outside.md"
run_gate
only_red "AC-1 R-6 is red for evidence outside the repository (a ../ path)" R-6

fresh
printf '#!/bin/sh\necho "rig-ledger: refused" >&2\nexit 2\n' > "$work/refuse.sh"
VERSION_GATE_LEDGER="sh $work/refuse.sh"; export VERSION_GATE_LEDGER
run_gate
expect "AC-1 R-6 is red when the ledger refuses" R-6 red
has "AC-1 R-6 says the ledger refused" "the ledger refused"

fresh
printf '#!/bin/sh\npwd -P > "%s/ledger-where"\necho "$@" >> "%s/ledger-where"\n' "$work" "$work" > "$work/where.sh"
VERSION_GATE_LEDGER="sh $work/where.sh"; export VERSION_GATE_LEDGER
run_gate
if [ "$(sed -n 1p "$work/ledger-where")" = "$GATE_ROOT" ] && grep -qF -- "--root $R" "$work/ledger-where"; then
  ok "AC-1 the ledger runs in the repository the gate reads, with --root (follow-up of PR 910)"
else
  not_ok "AC-1 the ledger runs in the repository the gate reads, with --root (follow-up of PR 910)"; sed 's/^/#   /' "$work/ledger-where"
fi

fresh
mkdir -p "$work/other/linux"
echo "$BASE" > "$work/other/linux/commit"
cp "$REP/linux/core.junit.xml" "$work/other/linux/"
set +e
sh "$gate" --root "$R" --commit "$C" --version 0.3.2 --steps "$STEPS" --reports "$work/other" --no-github > "$OUT" 2>&1; code=$?
set -e
expect "AC-1 R-1 is red when the only report is of another commit" R-1 red
expect "AC-1 R-6 is red when the hands-on table's passed [run] step ran on another commit" R-6 red

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
