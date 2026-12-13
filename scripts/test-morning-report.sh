#!/bin/sh
# Tests scripts/morning-report.sh (test-system plan, item T-12, AC-3): with stand-in `gh` answers
# and a stand-in budget tool, it prints every nightly job's newest run and age, the budget
# nightly's --check, and every open tracking issue; older than 36 hours reads "late", older than
# 60 hours "red" (R-3's one rule). The costly failure is a morning report that hides a red or
# silent nightly from the coordinator.
#
# Prints `ok <case>` or `not ok <case>` per case, and exits non-zero when any case failed.
#
# Issue 977 AC-1: after the nightly jobs it prints master's head section from
# scripts/master-checks.sh report, and a red or cancelled run on master makes it red.
#
#   sh scripts/test-morning-report.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

R="$work/repo"
mkdir -p "$R/scripts"
git -C "$R" init -q
git -C "$R" -c user.email=m@example.invalid -c user.name=m -c commit.gpgsign=false commit -q --allow-empty -m base
cat > "$R/scripts/nightly-jobs.txt" <<'EOF'
# made up
app-start.yml Nightly app start is red
live.yml Nightly rig is red
connectors.yml Nightly connectors are red
EOF

FIX="$work/gh"
mkdir -p "$FIX"
cat > "$work/gh.sh" <<'EOF'
#!/bin/sh
case "$1 $2" in
  "run list")
    while [ $# -gt 0 ]; do [ "$1" = --workflow ] && wf=$2; shift; done
    cat "$GATE_FIX/runs-$wf.json" 2>/dev/null || echo "[]" ;;
  "issue list") cat "$GATE_FIX/issues.json" ;;
  api\ *) f=$GATE_FIX/api-$(printf '%s' "$2" | tr '/?&=' '____'); [ -f "$f" ] && cat "$f" || exit 1 ;;
  *) exit 9 ;;
esac
EOF
run_at() { # <hours before 2026-12-11T12:00Z> <conclusion>
  python3 -c 'import datetime,sys,json
t=datetime.datetime(2026,12,11,12,tzinfo=datetime.timezone.utc)-datetime.timedelta(hours=float(sys.argv[1]))
print(json.dumps([{"databaseId":5,"status":"completed","conclusion":sys.argv[2],"event":"schedule","createdAt":t.strftime("%Y-%m-%dT%H:%M:%SZ"),"url":"https://example.invalid/run/5"}]))' "$1" "$2"
}
cat > "$work/quality.sh" <<'EOF'
#!/bin/sh
if [ "${BUDGET_AGE_H:-1}" -gt "$5" ]; then echo "red: the last result is older than $5 hours"; exit 1; fi
echo green
EOF
chmod +x "$work/quality.sh"
export GATE_FIX="$FIX"
export VERSION_GATE_GH="sh $work/gh.sh"
export VERSION_GATE_NOW="2026-12-11T12:00:00Z"
chmod +x "$work/gh.sh"
export GH="$work/gh.sh" REPO=owner/name
# master_runs <conclusion>: master's head with one push run of Look that ended so.
H=abcdef1234567890abcdef1234567890abcdef12
master_runs() {
  printf '{"sha":"%s"}' "$H" > "$FIX/api-repos_owner_name_commits_master"
  printf '{"workflow_runs":[{"id":3,"name":"Look","path":".github/workflows/pages-look.yml","event":"push","status":"completed","conclusion":"%s","run_attempt":1,"html_url":"https://example.invalid/runs/3"}]}' "$1" \
    > "$FIX/api-repos_owner_name_actions_runs_branch_master_head_sha_${H}_per_page_100"
  echo '[]' > "$FIX/api-repos_owner_name_issues_state_open_labels_harness_per_page_100"
}
master_runs success
export VERSION_GATE_BUDGET="sh $root/scripts/budget-nightly.sh --check --tool $work/quality.sh --out-dir $work"

OUT="$work/out"
report() {
  set +e
  sh "$root/scripts/morning-report.sh" --root "$R" > "$OUT" 2>&1
  code=$?
  set -e
}
has() { if grep -qE -- "$2" "$OUT"; then ok "$1"; else not_ok "$1"; echo "#   /$2/ not in:"; sed 's/^/#   /' "$OUT"; fi; }

# One green, one late, one red and reported.
run_at 5 success > "$FIX/runs-app-start.yml.json"
run_at 40 success > "$FIX/runs-live.yml.json"
run_at 3 failure > "$FIX/runs-connectors.yml.json"
echo '[{"number":77,"title":"Nightly connectors are red"},{"number":78,"title":"Something else"}]' > "$FIX/issues.json"
report
has "AC-3 the report prints each nightly job's newest run and its age" "app-start.yml: success, 5 h ago, green, https://example.invalid/run/5"
has "AC-3 a nightly older than 36 hours reads late" "live.yml: success, 40 h ago, late"
has "AC-3 a red nightly with its tracking issue open reads reported, with the issue" "connectors.yml: failure, 3 h ago, reported, .*tracking issue #77"
has "AC-3 the report prints the budget nightly's check" "Budget nightly on his Mac: green \\(green\\)"
has "AC-3 the report lists every open tracking issue, and only those" "Open tracking issues: #77 Nightly connectors are red$"
has "AC-3 the report ends with R-3's word" "^R-3 late "
if [ "$code" = 0 ]; then ok "AC-3 late is not red: exit 0"; else not_ok "AC-3 late is not red: exit 0, got $code"; fi

# Older than 60 hours is red, and so is a red run with no issue.
run_at 61 success > "$FIX/runs-live.yml.json"
run_at 3 failure > "$FIX/runs-connectors.yml.json"
echo '[]' > "$FIX/issues.json"
report
has "AC-3 a nightly older than 60 hours reads red" "live.yml: success, 61 h ago, red"
has "AC-3 a red nightly with no open tracking issue reads red" "connectors.yml: failure, 3 h ago, red"
has "AC-3 no open tracking issue prints none" "Open tracking issues: none"
has "AC-3 the report ends red" "^R-3 red "
if [ "$code" = 1 ]; then ok "AC-3 a red nightly makes the report exit 1"; else not_ok "AC-3 a red nightly makes the report exit 1, got $code"; fi

# The budget nightly 40 hours old is late; 61 hours, red.
run_at 5 success > "$FIX/runs-live.yml.json"
run_at 5 success > "$FIX/runs-connectors.yml.json"
BUDGET_AGE_H=40 report
has "AC-3 a budget result older than 36 hours reads late" "Budget nightly on his Mac: green \\(late\\)"
BUDGET_AGE_H=61 report
has "AC-3 a budget result older than 60 hours reads red" "Budget nightly on his Mac: red: the last result is older than 60 hours \\(red\\)"

# A nightly with no run at all.
echo "[]" > "$FIX/runs-live.yml.json"
report
has "AC-3 a nightly with no finished run reads red" "live.yml: no finished nightly run   red"

# T-7 (spec 671 slice 8b): the repository's own list names the live job, which the report prints.
cp "$root/scripts/nightly-jobs.txt" "$R/scripts/nightly-jobs.txt"
echo '[{"number":9,"title":"Nightly rig is red"}]' > "$FIX/issues.json"
run_at 4 failure > "$FIX/runs-live.yml.json"
report
has "T-7 the report prints the live job from the repository's list, reported with its issue" "live.yml: failure, 4 h ago, reported, .*tracking issue #9"

# Issue 977 AC-1: master's head, beside the nightly jobs, in the same report. (A variable set
# before a function call stays set in sh: the budget result is made young again.)
export BUDGET_AGE_H=1
cp "$root/scripts/nightly-jobs.txt" "$R/scripts/nightly-jobs.txt"
echo '[]' > "$FIX/issues.json"
run_at 4 success > "$FIX/runs-live.yml.json"
run_at 4 success > "$FIX/runs-app-start.yml.json"
master_runs success
report
has "#977 AC-1 the report lists master's head" "^Master's head abcdef1"
has "#977 AC-1 the report lists each run on master's head" "^Look \\(pages-look.yml\\): success, attempt 1, green"
has "#977 AC-1 the report says master is green" "^Master: green"
if [ "$code" = 0 ]; then ok "#977 AC-1 green nights and a green master exit 0"; else not_ok "#977 AC-1 green nights and a green master exit 0, got $code"; fi
master_runs failure
report
has "#977 AC-1 a red run on master is named" "^Master: red \\(Look: failure\\)"
has "#977 AC-1 the nightly section is still there with a red master" "^R-3 green "
if [ "$code" = 1 ]; then ok "#977 AC-1 a red run on master makes the report exit 1"; else not_ok "#977 AC-1 a red run on master makes the report exit 1, got $code"; fi
master_runs cancelled
report
has "#977 AC-1 a cancelled run on master reads red" "^Master: red \\(Look: cancelled\\)"
if [ "$code" = 1 ]; then ok "#977 AC-1 a cancelled run on master makes the report exit 1"; else not_ok "#977 AC-1 a cancelled run on master makes the report exit 1, got $code"; fi
# A red night and a green master still exits 1; the nightly rule is unchanged.
master_runs success
run_at 3 failure > "$FIX/runs-live.yml.json"
report
if [ "$code" = 1 ]; then ok "#977 AC-1 a red night with a green master still exits 1"; else not_ok "#977 AC-1 a red night with a green master still exits 1, got $code"; fi

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
