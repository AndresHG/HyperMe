#!/bin/sh
# T-10 AC-4 and issue 920: scripts/candidate-record.sh, on a stand-in gh. The costly mistake is a
# `passed` line in a candidate record that no successful run of the rehearsal on that very commit
# produced: from a red run, a pull request's run, another workflow or another commit.
#
#   sh scripts/test-candidate-record.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0
ok() { echo "ok $1"; }
bad() { echo "not ok $1: $2"; failed=1; }

SHA=0123456789abcdef0123456789abcdef01234567
URL=https://github.com/AndresHG/hyperme/actions/runs/42
mkdir -p "$work/bin"
# gh: `api repos/<repo>/actions/runs/<id> --jq ...` prints run.tsv; `run download <id> -n <name>
# -D <dir>` copies artifacts/<name>/ there, or fails as gh does for a missing artifact.
cat > "$work/bin/gh" <<'SH'
#!/bin/sh
echo "gh $*" >> "$FAKE/calls.log"
case "$1 $2" in
  "api repos/AndresHG/hyperme/actions/runs/42") cat "$FAKE/run.tsv" ;;
  "run download")
    while [ $# -gt 0 ]; do
      case "$1" in -n) name=$2; shift 2 ;; -D) dir=$2; shift 2 ;; *) shift ;; esac
    done
    [ -d "$FAKE/artifacts/$name" ] || { echo "no valid artifacts found to download" >&2; exit 1; }
    mkdir -p "$dir" && cp -R "$FAKE/artifacts/$name/." "$dir/" ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
SH
chmod +x "$work/bin/gh"

n=0
# setup <conclusion> <event> <path> <head sha>: a run and its two artifacts, both lines passed.
setup() {
  n=$((n + 1))
  FAKE="$work/case-$n"
  export FAKE
  mkdir -p "$FAKE/artifacts/rehearsal-evidence/record" "$FAKE/artifacts/update-test-evidence/record" "$FAKE/candidates"
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$3" "$2" "$4" completed "$1" "$URL" > "$FAKE/run.tsv"
  echo "rehearsal passed $URL" > "$FAKE/artifacts/rehearsal-evidence/record/$4.md"
  echo "update-test passed $URL" > "$FAKE/artifacts/update-test-evidence/record/$4.md"
}
fetch() { PATH="$work/bin:$PATH" sh "$root/scripts/candidate-record.sh" fetch "$@" --candidates "$FAKE/candidates" > "$FAKE/out.txt" 2>&1; }
record() { cat "$FAKE/candidates/$SHA.md" 2>/dev/null; }
WF=.github/workflows/release-rehearsal.yml

# AC-4: a successful rehearsal of the candidate's commit puts both lines in its record.
setup success workflow_dispatch "$WF" "$SHA"
if ! fetch "$URL"; then
  bad "AC-4: a green run's lines reach the record" "$(cat "$FAKE/out.txt")"
elif [ "$(record)" != "$(printf 'rehearsal passed %s\nupdate-test passed %s' "$URL" "$URL")" ]; then
  bad "AC-4: a green run's lines reach the record" "$(record)"
else
  ok "AC-4: a green run's rehearsal and update-test lines reach docs/results/candidates/<commit>.md"
fi
# The run's id works as well as its link, and a second fetch adds the lines again (the last counts).
if ! fetch 42 || [ "$(record | grep -c .)" != 4 ]; then
  bad "the run's id" "$(cat "$FAKE/out.txt"; record)"
else
  ok "the run's id is read as its link"
fi

# Issue 920: each case that must write nothing passed.
refuse() { # name, words
  if fetch "$URL"; then
    bad "$1" "it wrote: $(record)"
  elif record | grep -q ' passed '; then
    bad "$1" "a passed line was written: $(record)"
  elif ! grep -qi "$2" "$FAKE/out.txt"; then
    bad "$1" "wrong reason: $(cat "$FAKE/out.txt")"
  else
    ok "$1"
  fi
}
setup success pull_request "$WF" "$SHA"
refuse "#920: a pull request's run is not a candidate's" "workflow_dispatch"
setup success workflow_dispatch .github/workflows/update-test.yml "$SHA"
refuse "#920: another workflow's run" "release-rehearsal.yml"
setup success workflow_dispatch "$WF" "$SHA"
printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$WF" workflow_dispatch "$SHA" in_progress "" "$URL" > "$FAKE/run.tsv"
refuse "#920: a run still going" "not finished"
setup success workflow_dispatch "$WF" "$SHA"
echo "rehearsal passed https://github.com/AndresHG/hyperme/actions/runs/41" > "$FAKE/artifacts/rehearsal-evidence/record/$SHA.md"
refuse "#920: a line that names another run" "another run"
setup success workflow_dispatch "$WF" "$SHA"
mv "$FAKE/artifacts/rehearsal-evidence/record/$SHA.md" "$FAKE/artifacts/rehearsal-evidence/record/fedcba9876543210fedcba9876543210fedcba98.md"
refuse "#920: a record line of another commit" "another commit"
setup success workflow_dispatch "$WF" "$SHA"
echo "rehearsal passed $URL extra" > "$FAKE/artifacts/rehearsal-evidence/record/$SHA.md"
refuse "a line of another shape" "shape"
setup success workflow_dispatch "$WF" "$SHA"
echo "hands-on passed $URL" > "$FAKE/artifacts/rehearsal-evidence/record/$SHA.md"
refuse "a kind this run does not write" "kind"
# A green run whose artifact holds no record/<commit>.md at its root (the upload rooted it
# elsewhere, as _temp/record/) is refused, never written as not run (PR 952 review).
setup success workflow_dispatch "$WF" "$SHA"
mkdir -p "$FAKE/artifacts/rehearsal-evidence/_temp"
mv "$FAKE/artifacts/rehearsal-evidence/record" "$FAKE/artifacts/rehearsal-evidence/_temp/record"
refuse "a green run's artifact with its record line elsewhere" "holds no record"

# A red run: its failed line lands; a passed line of it does not (the run did not conclude success).
setup failure workflow_dispatch "$WF" "$SHA"
echo "update-test failed $URL" > "$FAKE/artifacts/update-test-evidence/record/$SHA.md"
if ! fetch "$URL"; then
  bad "#920: a red run" "$(cat "$FAKE/out.txt")"
elif [ "$(record)" != "$(printf 'rehearsal not run %s\nupdate-test failed %s' "$URL" "$URL")" ]; then
  bad "#920: a red run" "$(record)"
else
  ok "#920: a red run writes its failed line, and its passed line only as not run"
fi
# A part that wrote no line (the update test never ran) is recorded as not run, never skipped.
setup success workflow_dispatch "$WF" "$SHA"
rm -rf "$FAKE/artifacts/update-test-evidence"
if ! fetch "$URL"; then
  bad "a missing part" "$(cat "$FAKE/out.txt")"
elif [ "$(record)" != "$(printf 'rehearsal passed %s\nupdate-test not run %s' "$URL" "$URL")" ]; then
  bad "a missing part" "$(record)"
else
  ok "a part with no line is recorded as not run"
fi

# `check` (for the version gate, #920): a passed line's link is a green rehearsal of that commit.
setup success workflow_dispatch "$WF" "$SHA"
if PATH="$work/bin:$PATH" sh "$root/scripts/candidate-record.sh" check "$SHA" "$URL" > "$FAKE/out.txt" 2>&1; then
  ok "check: a green rehearsal of the commit"
else
  bad "check: a green rehearsal of the commit" "$(cat "$FAKE/out.txt")"
fi
for case in "failure workflow_dispatch $WF $SHA" "success pull_request $WF $SHA" "success workflow_dispatch $WF fedcba9876543210fedcba9876543210fedcba98"; do
  # shellcheck disable=SC2086 # one word per field
  setup $case
  if PATH="$work/bin:$PATH" sh "$root/scripts/candidate-record.sh" check "$SHA" "$URL" > "$FAKE/out.txt" 2>&1; then
    bad "check refuses ($case)" "it passed"
  else
    ok "check refuses a run that is $(echo "$case" | cut -d' ' -f1,2), or of another commit"
  fi
done

if [ "$failed" != 0 ]; then
  echo "candidate-record: some checks failed" >&2
  exit 1
fi
echo "candidate-record: all checks passed"
