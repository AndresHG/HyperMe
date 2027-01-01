#!/bin/sh
# The decision of the `CI gate` job in .github/workflows/ci.yml: is this run good to merge on?
# Reads the job's `needs` context as JSON from $NEEDS and exits 0 only when
#
#   - the plan, the Mac runner picker (issue 1058), the workflow lint and the Swift tokens check
#     (spec 1049, AC-4) passed,
#   - the plan answered `code`, `mac`, `swift`, `app` and `rust_mac` with true or false,
#   - the script, page and Linux Rust jobs passed (code) or were skipped (documentation only),
#   - the Mac Rust job passed (code, the Mac, and not already passed on this content by the
#     merged pull request's run; issue 721) or was skipped (otherwise),
#   - the Swift job passed (code, the Mac, and a change that can affect the Swift package) or
#     was skipped (otherwise; issue 708),
#   - the Swift job's hosted twin passed when the Swift job handed its tests over (the owner's
#     Mac had no display awake, `handoff` true) and was skipped otherwise (issue 1111),
#   - the app start passed (code, the Mac, and a change that can affect the built app) or was
#     skipped (otherwise; issues 848 and 1058). A cancelled run, as when no Mac runner was
#     acquired, is red: the app was never started.
#
# and the pull request is not a draft: a draft starts no Mac job (issue 1240), so it never passes,
# whatever passed, documentation only included, until it is marked ready. $DRAFT is the event's own
# answer: true, false, or empty when the run is no pull request's; unset fails.
#
# With --grey it is the answer of the `Draft checks` job, one line for $GITHUB_OUTPUT: `grey=true`
# when the pull request is a draft and everything that ran passed, else `grey=false`, with the
# reason on standard error. On `grey=true` alone ci.yml skips the `CI gate` job, which GitHub shows
# grey; a draft where anything failed or was cancelled still runs it, and it is red. That job is the
# only one that may be skipped by it: on any other run `Draft checks` itself must be skipped.
#
# A failed or cancelled job, a job skipped although it had to run, and a job that ran although
# it had to be skipped all exit 1 (issues 672, 678, 708 and 721). Needs jq.
#
# With REPO, RUN_ID and RUN_ATTEMPT set, a red gate also names the Mac jobs GitHub gave no machine
# ("not run: no Mac") apart from those that failed or were cancelled. It is as red for both, and
# whether GitHub answers changes only the words. GH names the `gh` command (tests give a fake).
#
#   DRAFT=false NEEDS='{"plan": {"result": "success", "outputs": {"code": "true", "mac": "true", "swift": "true", "app": "true", "rust_mac": "true"}}, ...}' sh scripts/ci-gate.sh
set -eu

: "${NEEDS:?NEEDS must hold the needs context as JSON}"
: "${DRAFT?DRAFT must say whether the pull request is a draft (empty when there is none)}"

# shellcheck source=scripts/ci-runs-lib.sh
. "$(dirname "$0")/ci-runs-lib.sh"
GH=${GH:-gh}
mode=${1:-}
case "$mode" in "" | --grey) ;; *) echo "CI gate: unknown option '$mode'" >&2; exit 2 ;; esac

# On standard error: with --grey, standard output is the answer alone.
echo "$NEEDS" | jq -r 'to_entries[] | "\(.key): \(.value.result)"' >&2

result() {
  echo "$NEEDS" | jq -r --arg job "$1" '.[$job].result // "missing"'
}

# name_unrun: which jobs got no Mac, and which failed or were cancelled.
name_unrun() {
  [ -n "${REPO:-}" ] && [ -n "${RUN_ID:-}" ] && [ -n "${RUN_ATTEMPT:-}" ] || return 0
  # Finished jobs only: this one is still running.
  kinds=$("$GH" api --paginate "repos/$REPO/actions/runs/$RUN_ID/attempts/$RUN_ATTEMPT/jobs?per_page=100" 2> /dev/null \
    | jq -c '{jobs: [.jobs[] | select(.conclusion != null)]}' 2> /dev/null | job_kinds 2> /dev/null) || kinds=
  if [ -z "$kinds" ]; then
    echo "CI gate: the run's jobs could not be read, so a job with no Mac is not told from a cancelled one."
    return 0
  fi
  unrun=$(kind_names unrun)
  other=$(kind_names other)
  [ -z "$unrun" ] || echo "CI gate: not run: no Mac: $unrun"
  [ -z "$other" ] || echo "CI gate: failed or cancelled: $other"
}

fail() {
  echo "CI gate: $1" >&2
  if [ "$mode" = --grey ]; then
    echo "grey=false"
    exit 0
  fi
  name_unrun >&2
  exit 1
}

[ "$mode" != --grey ] || [ "$DRAFT" = true ] || fail "not a draft, so never grey."

[ "$(result plan)" = success ] || fail "the plan did not pass."
[ "$(result mac-runner)" = success ] || fail "the Mac runner picker did not pass."
[ "$(result lint-workflows)" = success ] || fail "the workflow lint did not pass."
[ "$(result swift-tokens)" = success ] || fail "the Swift tokens check did not pass (Tokens.swift is not current)."

code=$(echo "$NEEDS" | jq -r '.plan.outputs.code // ""')
mac=$(echo "$NEEDS" | jq -r '.plan.outputs.mac // ""')
swift=$(echo "$NEEDS" | jq -r '.plan.outputs.swift // ""')
app=$(echo "$NEEDS" | jq -r '.plan.outputs.app // ""')
rust_mac=$(echo "$NEEDS" | jq -r '.plan.outputs.rust_mac // ""')
case "$code" in
  true) want=success ;;
  false) want=skipped ;;
  *) fail "the plan gave no answer on code ('$code')." ;;
esac
case "$code $mac" in
  "true true") want_mac=success ;;
  "true false" | "false true" | "false false") want_mac=skipped ;;
  *) fail "the plan gave no answer on the Mac ('$mac')." ;;
esac
case "$swift" in
  true | false) ;;
  *) fail "the plan gave no answer on the Swift package ('$swift')." ;;
esac
case "$app" in
  true | false) ;;
  *) fail "the plan gave no answer on the app ('$app')." ;;
esac
case "$rust_mac" in
  true | false) ;;
  *) fail "the plan gave no answer on the Mac Rust job ('$rust_mac')." ;;
esac
want_rust_mac=skipped
[ "$want_mac $rust_mac" = "success true" ] && want_rust_mac=success
want_swift=skipped
[ "$want_mac $swift" = "success true" ] && want_swift=success
want_app=skipped
[ "$want_mac $app" = "success true" ] && want_app=success

for job in scripts pages rust-linux; do
  [ "$(result "$job")" = "$want" ] || fail "code=$code, so $job must be '$want'; it is '$(result "$job")'."
done
[ "$(result rust-macos)" = "$want_rust_mac" ] \
  || fail "code=$code, mac=$mac and rust_mac=$rust_mac, so rust-macos must be '$want_rust_mac'; it is '$(result rust-macos)'."
[ "$(result swift-macos)" = "$want_swift" ] \
  || fail "code=$code, mac=$mac and swift=$swift, so swift-macos must be '$want_swift'; it is '$(result swift-macos)'."
# Issue 1111: a Swift job that handed its tests over passed without running them; only its
# hosted twin's pass counts then.
want_swift_hosted=skipped
handoff=$(echo "$NEEDS" | jq -r '.["swift-macos"].outputs.handoff // ""')
[ "$(result swift-macos) $handoff" = "success true" ] && want_swift_hosted=success
[ "$(result swift-macos-hosted)" = "$want_swift_hosted" ] \
  || fail "swift-macos is '$(result swift-macos)' with handoff '$handoff', so swift-macos-hosted must be '$want_swift_hosted'; it is '$(result swift-macos-hosted)'."
# Spec 1049 R-25: a Swift job that ran its tests on the owner's Mac (handoff false) left the quick
# panel's renders out; only the hosted render job's pass counts for them then.
want_renders=skipped
[ "$(result swift-macos) $handoff" = "success false" ] && want_renders=success
[ "$(result swift-renders-hosted)" = "$want_renders" ] \
  || fail "swift-macos is '$(result swift-macos)' with handoff '$handoff', so swift-renders-hosted must be '$want_renders'; it is '$(result swift-renders-hosted)'."
[ "$(result app-start)" = "$want_app" ] \
  || fail "code=$code, mac=$mac and app=$app, so app-start must be '$want_app'; it is '$(result app-start)'."
if [ "$mode" = --grey ]; then
  echo "CI gate: every check a draft runs passed; its Mac jobs have not run." >&2
  echo "grey=true"
  exit 0
fi
case "$DRAFT" in
  false | "") [ "$(result draft-gate)" = skipped ] || fail "not a draft, so draft-gate must be 'skipped'; it is '$(result draft-gate)'." ;;
  true) fail "the Mac jobs have not run: this pull request is a draft. Mark it ready for review to run them (re-running this run does not)." ;;
  *) fail "the event gave no answer on draft ('$DRAFT')." ;;
esac
echo "Good to merge on: code=$code, mac=$mac, swift=$swift, app=$app, rust_mac=$rust_mac."
