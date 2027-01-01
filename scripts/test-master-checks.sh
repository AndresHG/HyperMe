#!/bin/sh
# Tests scripts/master-checks.sh (issue 977): `report`, the morning report's section on master's
# head (AC-1), and `track`, the tracking issue "Master checks are red" (AC-2). The costly
# failures are a red or cancelled run on master that reads green or is told to nobody, and a
# tracking issue that opens on noise (a superseded cancel, a cancel being re-run) until nobody
# reads it. GitHub is a fake: `gh api <path>` prints the file the path names; a write
# (`gh api -X <method> <path> -f ...`) is appended to a log.
#
# Prints `ok <case>` or `not ok <case>` per case, and exits non-zero when any case failed.
#
#   sh scripts/test-master-checks.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
script="$root/scripts/master-checks.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

cat > "$work/gh" <<'EOF'
#!/bin/sh
[ "$1" = api ] || exit 2
shift
if [ "$1" = -X ]; then
  echo "$*" >> "$FAKE_API/writes"
  [ ! -f "$FAKE_API/write-fails" ] || exit 1
  exit 0
fi
all=no
if [ "$1" = --paginate ]; then all=yes; shift; fi
file=$FAKE_API/$(printf '%s' "$1" | tr '/?&=' '____')
[ ! -f "$file.404" ] || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; }
[ -f "$file" ] || { echo "gh: not found: $1" >&2; exit 1; }
# A line "--page--" starts the next page; without --paginate only the first is served.
if [ "$all" = yes ]; then grep -v '^--page--$' "$file"; else sed '/^--page--$/,$d' "$file"; fi
EOF
chmod +x "$work/gh"

api="$work/api"
H=abcdef1234567890abcdef1234567890abcdef12
fresh() {
  rm -rf "$api"
  mkdir "$api"
  # By default: no other finished push run on master, and issue 70 has no comment.
  printf '{"workflow_runs":[]}' > "$api/$(f "repos/owner/name/actions/runs?branch=master&event=push&status=completed&per_page=100")"
  echo '[]' > "$api/$(f "repos/owner/name/issues/70/comments?per_page=100")"
}
f() { printf '%s' "$1" | tr '/?&=' '____'; }
# head_is <sha>: master's head commit.
head_is() { printf '{"sha":"%s"}' "$1" > "$api/$(f repos/owner/name/commits/master)"; }
# r <id> <file> <name> <event> <status> <conclusion> [attempt] [branch] [repository] [sha]: one run.
r() {
  jq -n --argjson id "$1" --arg file "$2" --arg name "$3" --arg event "$4" --arg status "$5" \
    --arg conclusion "$6" --argjson attempt "${7:-1}" --arg branch "${8:-master}" --arg repo "${9:-owner/name}" \
    --arg sha "${10:-$H}" \
    '{id: $id, path: ".github/workflows/\($file)", name: $name, event: $event, status: $status,
      conclusion: (if $conclusion == "null" then null else $conclusion end), run_attempt: $attempt,
      head_branch: $branch, head_sha: $sha, repository: {full_name: $repo},
      html_url: "https://example.invalid/runs/\($id)"}'
}
# on_head <run json>...: the runs listed for master's head.
on_head() {
  printf '%s\n' "$@" | jq -s '{workflow_runs: .}' > "$api/$(f "repos/owner/name/actions/runs?branch=master&head_sha=$H&per_page=100")"
}
# pushed <run json>...: the finished push runs on master, newest first.
pushed() {
  printf '%s\n' "$@" | jq -s '{workflow_runs: .}' > "$api/$(f "repos/owner/name/actions/runs?branch=master&event=push&status=completed&per_page=100")"
}
# one <run json>: the run as `actions/runs/<id>` gives it.
one() { printf '%s' "$1" > "$api/$(f "repos/owner/name/actions/runs/$(printf '%s' "$1" | jq -r .id)")"; }
# newest_of <file> <id>: the newest run of that workflow on master, of any event, as
# scripts/ci-rerun-cancelled.sh asks it (review of PR 981, finding 4).
newest_of() {
  printf '{"workflow_runs":[{"id":%s}]}' "$2" > "$api/$(f "repos/owner/name/actions/workflows/$1/runs?branch=master&per_page=1")"
}
# jobs_of <id> <attempt> <json jobs array>
jobs_of() { printf '{"jobs":%s}' "$3" > "$api/$(f "repos/owner/name/actions/runs/$1/attempts/$2/jobs?per_page=100")"; }
# issues <json array>: the open issues labelled harness.
issues() { printf '%s' "$1" > "$api/$(f "repos/owner/name/issues?state=open&labels=harness&per_page=100")"; }

out="$work/out"
code=0
go() {
  code=0
  FAKE_API="$api" GH="$work/gh" REPO=owner/name sh "$script" "$@" > "$out" 2>&1 || code=$?
}
has() { if grep -qE -- "$2" "$out"; then ok "$1"; else not_ok "$1"; echo "#   /$2/ not in:"; sed 's/^/#   /' "$out"; fi; }
hasnt() { if grep -qE -- "$2" "$out"; then not_ok "$1"; echo "#   /$2/ in:"; sed 's/^/#   /' "$out"; else ok "$1"; fi; }
exits() { if [ "$code" = "$2" ]; then ok "$1"; else not_ok "$1 (exit $code, wanted $2)"; sed 's/^/#   /' "$out"; fi; }
writes() { if [ -f "$api/writes" ]; then cat "$api/writes"; fi; }
wrote() { if writes | grep -qE -- "$2"; then ok "$1"; else not_ok "$1"; echo "#   writes: $(writes)"; fi; }
wrote_nothing() { if [ -s "$api/writes" ]; then not_ok "$1"; echo "#   writes: $(writes)"; else ok "$1"; fi; }

# ------------------------------------------------------------------ report (AC-1)

GH_ISSUE='[{"number":70,"title":"Master checks are red"},{"number":71,"title":"Other"}]'

fresh; head_is "$H"; issues '[]'
on_head "$(r 11 ci.yml CI push completed success)" "$(r 12 e2e.yml "End to end" push completed success)" \
  "$(r 13 security.yml Security schedule completed success)" "$(r 14 approve-images.yml "Approve images" workflow_dispatch completed failure)"
go report
has "AC-1 the report names master's head" "^Master's head abcdef1"
has "AC-1 a green run is listed with its name, conclusion, attempt and link" "^CI \\(ci.yml\\): success, attempt 1, green, https://example.invalid/runs/11$"
has "AC-1 a scheduled run on the head is listed" "^Security \\(security.yml\\): success, attempt 1, green"
hasnt "AC-1 a hand-started run is not master's health" "Approve images"
has "AC-1 all green says so" "^Master: green"
exits "AC-1 all green exits 0" 0

fresh; head_is "$H"; issues "$GH_ISSUE"
on_head "$(r 21 ci.yml CI push completed success)" "$(r 22 pages-look.yml Look push completed failure)" \
  "$(r 23 rig-build.yml "Rig build" push completed cancelled 2)" "$(r 24 e2e.yml "End to end" push in_progress null)"
go report
has "AC-1 a failed run reads red, by name" "^Look \\(pages-look.yml\\): failure, attempt 1, red, https://example.invalid/runs/22$"
has "AC-1 a cancelled run reads red, with its attempt" "^Rig build \\(rig-build.yml\\): cancelled, attempt 2, red"
has "AC-1 a run still going reads running" "^End to end \\(e2e.yml\\): in_progress, attempt 1, running"
has "AC-1 the report names the open tracking issue" "^Tracking issue: #70 Master checks are red$"
has "AC-1 the last line names every red run and the open issue" "^Master: red \\(Look: failure; Rig build: cancelled; tracking issue #70 open\\)$"
exits "AC-1 a red run exits 1" 1

# An open tracking issue is never green, even when every run on the head is (a workflow whose
# paths the head did not touch has no run on it; review of PR 981, finding 2).
fresh; head_is "$H"; issues "$GH_ISSUE"; on_head "$(r 25 ci.yml CI push completed success)"
go report
has "AC-1 an open tracking issue reads red" "^Master: red \\(tracking issue #70 open\\)$"
exits "AC-1 an open tracking issue exits 1" 1

# Only the newest run of a workflow on the head counts: a re-run that passed replaces the cancel.
fresh; head_is "$H"; issues '[]'
on_head "$(r 31 pages-look.yml Look push completed cancelled)" "$(r 35 pages-look.yml Look push completed success)"
go report
has "AC-1 the newest run of a workflow on the head is the one read" "^Look \\(pages-look.yml\\): success, attempt 1, green, https://example.invalid/runs/35$"
exits "AC-1 a cancel replaced by a green run is green" 0

for c in timed_out startup_failure action_required; do
  fresh; head_is "$H"; issues '[]'; on_head "$(r 41 ci.yml CI push completed "$c")"
  go report
  has "AC-1 conclusion $c reads red" "^CI \\(ci.yml\\): $c, attempt 1, red"
  exits "AC-1 conclusion $c exits 1" 1
done

# A draft's run ends `success` with its gate grey: a pull request's run never counts for master.
fresh; head_is "$H"; issues '[]'; on_head "$(r 51 ci.yml CI pull_request completed success)"
go report
has "AC-1 a pull request's run on the head, a draft's included, is not master's" "^Master: red \\(no run on master's head"
exits "AC-1 a pull request's run alone exits 1" 1

fresh; head_is "$H"; issues '[]'; on_head
go report
has "AC-1 no run on master's head reads red" "^Master: red \\(no run on master's head"
exits "AC-1 no run on master's head exits 1" 1

fresh
go report
has "AC-1 GitHub not answering reads red" "^Master: red \\(could not ask GitHub"
exits "AC-1 GitHub not answering exits 1" 1

fresh; head_is "$H"; on_head "$(r 51 ci.yml CI push completed success)"
go report
exits "AC-1 the issues not answering exits 1" 1

# ------------------------------------------------------------------ track (AC-2)

issue_red='[{"number":70,"title":"Master checks are red","body":"opened"}]'

# A failed push run on master opens the issue when none is open.
fresh; issues '[]'; one "$(r 101 pages-look.yml Look push completed failure)"
go track 101
exits "AC-2 a red run on master is tracked" 0
wrote "AC-2 a red run opens the issue, titled and labelled" "^-X POST repos/owner/name/issues -f title=Master checks are red -f labels\\[\\]=harness -f body=Look \\(pages-look.yml\\): failure on master at abcdef1, attempt 1: https://example.invalid/runs/101$"

# ... and adds to it when it is open.
fresh; issues "$issue_red"; one "$(r 102 ci.yml CI push completed timed_out)"
go track 102
wrote "AC-2 a red run adds to the open issue" "^-X POST repos/owner/name/issues/70/comments -f body=CI \\(ci.yml\\): timed_out on master at abcdef1"

for c in startup_failure action_required; do
  fresh; issues '[]'; one "$(r 103 ci.yml CI push completed "$c")"
  go track 103
  wrote "AC-2 conclusion $c is tracked" "body=CI \\(ci.yml\\): $c on master"
done

# A second cancel is tracked as one.
fresh; issues '[]'; one "$(r 104 e2e.yml "End to end" push completed cancelled 2)"; newest_of e2e.yml 104
go track 104
wrote "AC-2 a cancel in a later attempt is tracked" "body=End to end \\(e2e.yml\\): cancelled twice on master at abcdef1, attempt 2"

# A second cancel a newer push replaced says nothing either (review of PR 981, finding 7).
fresh; issues '[]'; one "$(r 114 e2e.yml "End to end" push completed cancelled 2)"; newest_of e2e.yml 198
go track 114
wrote_nothing "AC-2 a superseded second cancel opens nothing"

# A first cancel that a newer push replaced says nothing.
fresh; issues '[]'; one "$(r 105 pages-look.yml Look push completed cancelled)"; newest_of pages-look.yml 199
go track 105
wrote_nothing "AC-2 a superseded cancel opens nothing"
has "AC-2 a superseded cancel says so" "199"

# Mac jobs no runner took, in a re-run workflow: GitHub ends the run `failure`, and
# rerun-cancelled.yml re-runs it.
lost='[{"name":"Rust (macOS)","conclusion":"cancelled","runner_name":null,"steps":[],"labels":["macos-26"]},{"name":"CI gate","conclusion":"failure","runner_name":"r","steps":[{}],"labels":["ubuntu-latest"]}]'
fresh; issues '[]'; one "$(r 116 ci.yml CI push completed failure)"; newest_of ci.yml 116; jobs_of 116 1 "$lost"
go track 116
wrote_nothing "AC-2 a lost runner being re-run opens nothing"
has "AC-2 a lost runner being re-run says so" "rerun-cancelled"
# ... lost again in the re-run: tracked. Beside a real failure: tracked as the failure.
fresh; issues '[]'; one "$(r 117 ci.yml CI push completed failure 2)"; newest_of ci.yml 117; jobs_of 117 2 "$lost"
go track 117
wrote "AC-2 a runner lost twice is tracked" "body=CI \\(ci.yml\\): cancelled twice on master at abcdef1, attempt 2"
fresh; issues '[]'; one "$(r 118 ci.yml CI push completed failure)"; newest_of ci.yml 118
jobs_of 118 1 "$(printf '%s' "$lost" | jq -c '. + [{"name":"Rust (Linux)","conclusion":"failure","runner_name":"r","steps":[{}],"labels":["ubuntu-latest"]}]')"
go track 118
wrote "AC-2 a lost runner beside a real failure is tracked" "body=CI \\(ci.yml\\): failure on master"

# Issue 1496, AC-3: one half of End to end lost while the other passed: re-run first, then tracked.
half_lost='[{"name":"End to end, half 1 of 2 (macos-26)","conclusion":"success","runner_name":"r","steps":[{}],"labels":["macos-26"]},{"name":"End to end, half 2 of 2 (macos-26)","conclusion":"cancelled","runner_name":null,"steps":[],"labels":["macos-26"]}]'
fresh; issues '[]'; one "$(r 120 e2e.yml "End to end" push completed failure)"; newest_of e2e.yml 120; jobs_of 120 1 "$half_lost"
go track 120
wrote_nothing "1496 AC-3 a half that lost its Mac, being re-run, opens nothing"
fresh; issues '[]'; one "$(r 121 e2e.yml "End to end" push completed failure 2)"; newest_of e2e.yml 121; jobs_of 121 2 "$half_lost"
go track 121
wrote "1496 AC-3 a half that lost its Mac twice is tracked" "body=End to end \\(e2e.yml\\): cancelled twice on master at abcdef1, attempt 2"

# ... replaced by a newer push, which is tracked itself: silent. Replaced by a run by hand, which is
# not: tracked, because the re-run leaves it too.
for event in push workflow_dispatch; do
  fresh; issues '[]'; one "$(r 119 ci.yml CI push completed failure)"; jobs_of 119 1 "$lost"
  printf '{"workflow_runs":[{"id":902,"event":"%s"}]}' "$event" > "$api/$(f "repos/owner/name/actions/workflows/ci.yml/runs?branch=master&per_page=1")"
  go track 119
  if [ "$event" = push ]; then wrote_nothing "AC-2 a lost runner replaced by a newer push opens nothing"
  else wrote "AC-2 a lost runner replaced by a run by hand is tracked" "body=CI \\(ci.yml\\): failure on master"; fi
done
# A lost runner in a workflow that is not re-run is tracked: nothing else will run it.
fresh; issues '[]'; one "$(r 107 gates.yml Gates push completed failure)"; newest_of gates.yml 107; jobs_of 107 1 "$lost"
go track 107
wrote "AC-2 a lost runner no workflow re-runs is tracked" "body=Gates \\(gates.yml\\): failure on master"

# A cancel by hand whose Mac jobs had no runner yet: rerun-cancelled.yml leaves it, so it is tracked.
unrun='[{"name":"Page images (WebKit, macos-26)","conclusion":"cancelled","runner_name":null,"steps":[],"labels":["macos-26"]},{"name":"Look scripts","conclusion":"success","runner_name":"r","steps":[{}],"labels":["ubuntu-latest"]}]'
fresh; issues '[]'; one "$(r 106 pages-look.yml Look push completed cancelled)"; newest_of pages-look.yml 106; jobs_of 106 1 "$unrun"
go track 106
wrote "AC-2 a first cancel by hand is tracked" "body=Look \\(pages-look.yml\\): cancelled on master"

# A first cancel after the job ran (not a lost runner), still the newest: tracked.
ran='[{"name":"Page images (WebKit, macos-26)","conclusion":"cancelled","runner_name":"r","steps":[{},{}],"labels":["macos-26"]}]'
fresh; issues '[]'; one "$(r 108 pages-look.yml Look push completed cancelled)"; newest_of pages-look.yml 108; jobs_of 108 1 "$ran"
go track 108
wrote "AC-2 a first cancel of a job that ran is tracked" "body=Look \\(pages-look.yml\\): cancelled on master"

# A green run closes the issue when every workflow's newest finished push run on master is green.
fresh; issues "$issue_red"; one "$(r 110 pages-look.yml Look push completed success)"
pushed "$(r 110 pages-look.yml Look push completed success)" "$(r 109 ci.yml CI push completed success)" "$(r 90 pages-look.yml Look push completed failure)"
go track 110
wrote "AC-2 green everywhere closes the issue" "^-X PATCH repos/owner/name/issues/70 -f state=closed$"
wrote "AC-2 the closing comment names the run" "^-X POST repos/owner/name/issues/70/comments -f body=Look \\(pages-look.yml\\): success on master at abcdef1, attempt 1: https://example.invalid/runs/110"

# ... and leaves it open while another workflow's newest is red.
fresh; issues '[{"number":70,"title":"Master checks are red","body":"End to end (e2e.yml): failure on master at abcdef1, attempt 1: https://example.invalid/runs/108"}]'
one "$(r 111 pages-look.yml Look push completed success)"
pushed "$(r 111 pages-look.yml Look push completed success)" "$(r 108 e2e.yml "End to end" push completed failure)"
go track 111
wrote_nothing "AC-2 a green run leaves the issue open while another workflow is red"

fresh; issues '[]'; one "$(r 112 ci.yml CI push completed success)"
go track 112
wrote_nothing "AC-2 a green run with no issue open writes nothing"

# A report run that was dropped (GitHub keeps one waiting run per concurrency group and cancels
# the one before) costs nothing: each run reads every workflow's newest finished push run on
# master and writes any red one the issue does not hold yet (review of PR 981, finding 1).
fresh; issues '[]'; one "$(r 140 ci.yml CI push completed success)"
pushed "$(r 140 ci.yml CI push completed success)" "$(r 139 gates.yml Gates push completed failure)"
go track 140
wrote "AC-2 a red run whose own report was lost is written by the next" "body=Gates \\(gates.yml\\): failure on master at abcdef1, attempt 1: https://example.invalid/runs/139$"
# ... once: a line the issue already holds, in its body or a comment, is not written again.
fresh; issues '[{"number":70,"title":"Master checks are red","body":"Gates (gates.yml): failure on master at abcdef1, attempt 1: https://example.invalid/runs/139"}]'
one "$(r 141 ci.yml CI push completed success)"
pushed "$(r 141 ci.yml CI push completed success)" "$(r 139 gates.yml Gates push completed failure)"
go track 141
wrote_nothing "AC-2 a red run already in the issue's body is not written again"
fresh; issues "$issue_red"; echo '[{"body":"Gates (gates.yml): failure on master at abcdef1, attempt 1: https://example.invalid/runs/139"}]' > "$api/$(f "repos/owner/name/issues/70/comments?per_page=100")"
one "$(r 142 ci.yml CI push completed success)"
pushed "$(r 142 ci.yml CI push completed success)" "$(r 139 gates.yml Gates push completed failure)"
go track 142
wrote_nothing "AC-2 a red run already in a comment is not written again"
# ... past 100 comments: `gh api --paginate` prints one array per page, and the second is read too.
fresh; issues "$issue_red"
{ echo '[{"body":"filler"}]'; echo --page--; echo '[{"body":"Gates (gates.yml): failure on master at abcdef1, attempt 1: https://example.invalid/runs/139"}]'; } > "$api/$(f "repos/owner/name/issues/70/comments?per_page=100")"
one "$(r 147 ci.yml CI push completed success)"
pushed "$(r 147 ci.yml CI push completed success)" "$(r 139 gates.yml Gates push completed failure)"
go track 147
wrote_nothing "AC-2 a red run in a comment on the second page is not written again"
# A cancelled run of a workflow file since deleted (404) is not tracked, and does not break track.
fresh; issues '[]'; one "$(r 148 ci.yml CI push completed success)"
pushed "$(r 148 ci.yml CI push completed success)" "$(r 149 old.yml Old push completed cancelled)"
touch "$api/$(f "repos/owner/name/actions/workflows/old.yml/runs?branch=master&per_page=1").404"
go track 148
exits "AC-2 a cancel of a deleted workflow does not break track" 0
wrote_nothing "AC-2 a cancel of a deleted workflow is not tracked"
# A red run on an older commit is written even when a newer run of its workflow is green: a
# failure with no change to the code is what the flakiness count needs (#941).
fresh; issues '[]'; one "$(r 143 pages-look.yml Look push completed failure)"
pushed "$(r 144 pages-look.yml Look push completed success)" "$(r 143 pages-look.yml Look push completed failure)"
go track 143
wrote "AC-2 a red run replaced by a green one is still written" "body=Look \\(pages-look.yml\\): failure on master at abcdef1, attempt 1: https://example.invalid/runs/143$"
# A lost runner still being re-run keeps the issue open: it is neither red nor green yet.
fresh; issues "$issue_red"; one "$(r 145 ci.yml CI push completed success)"
pushed "$(r 145 ci.yml CI push completed success)" "$(r 146 pages-look.yml Look push completed failure)"
newest_of pages-look.yml 146; jobs_of 146 1 "$unrun"
go track 145
wrote_nothing "AC-2 a lost runner being re-run leaves the issue open, unwritten"

# Never another branch, event or repository; never a run still going.
fresh; issues '[]'; one "$(r 120 ci.yml CI pull_request completed failure 1 feature/x)"
go track 120
wrote_nothing "AC-2 a pull request's run is never tracked"
fresh; issues '[]'; one "$(r 121 ci.yml CI push completed failure 1 feature/x)"
go track 121
wrote_nothing "AC-2 a push to another branch is never tracked"
fresh; issues '[]'; one "$(r 122 live.yml "Live rig" schedule completed failure)"
go track 122
wrote_nothing "AC-2 a scheduled night is left to its own issue"
fresh; issues '[]'; one "$(r 123 ci.yml CI push completed failure 1 master someone/fork)"
go track 123
wrote_nothing "AC-2 another repository's run is never tracked"
fresh; issues '[]'; one "$(r 124 ci.yml CI push in_progress null)"
go track 124
wrote_nothing "AC-2 a run still going writes nothing"

# GitHub cannot be read or refuses the write: the workflow fails, never a silent pass.
fresh
go track 130
exits "AC-2 a run that cannot be read fails" 1
fresh; one "$(r 131 ci.yml CI push completed failure)"
go track 131
exits "AC-2 issues that cannot be read fail" 1
fresh; issues '[]'; one "$(r 132 ci.yml CI push completed failure)"; : > "$api/write-fails"
go track 132
exits "AC-2 a refused write fails" 1
fresh
go track "1; echo x"
exits "AC-2 a run id that is not a number is a wrong call" 2
go nonsense
exits "a wrong command is a wrong call" 2

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
