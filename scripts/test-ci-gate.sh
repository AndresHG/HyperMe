#!/bin/sh
# Tests scripts/ci-gate.sh, the decision of the `CI gate` job (issue 672, AC-4; issue 678, AC-6;
# issue 708, AC-4; issue 721, AC-4).
# The costly mistake is a gate that passes although a job failed, was cancelled or never ran.
#
#   sh scripts/test-ci-gate.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
failures=0
# What every run but a draft's gives the gate (issue 1240); the draft cases set their own.
export DRAFT=false

# needs <plan> <code> <mac> <swift> <lint> <scripts> <pages> <rust-linux> <rust-macos> <swift-macos>
# The plan's rust_mac answer is $RUST_MAC, `true` unless a case sets it (issue 721); its app answer
# is $APP, `true` unless a case sets it, and the Mac runner picker's result is $PICKER, `success`
# unless a case sets it (issue 1058). The Swift job's handoff output is $HANDOFF (empty unless a
# case sets it) and its hosted twin's result $SWIFT_HOSTED, `skipped` unless a case sets it
# (issue 1111).
needs() {
  printf '{"plan":{"result":"%s","outputs":{"code":"%s","mac":"%s","swift":"%s","app":"%s","rust_mac":"%s"}},' "$1" "$2" "$3" "$4" "${APP-true}" "${RUST_MAC-true}"
  printf '"mac-runner":{"result":"%s"},' "${PICKER-success}"
  # The Swift tokens check (spec 1049, AC-4): $TOKENS, `success` unless a case sets it. It always runs.
  printf '"swift-tokens":{"result":"%s"},' "${TOKENS-success}"
  printf '"lint-workflows":{"result":"%s"},"scripts":{"result":"%s"},"pages":{"result":"%s"},' "$5" "$6" "$7"
  # The app start (issue 848): $APP_START, or what a good run gives (code, the Mac and the app: success).
  app_start=skipped
  [ "$2 $3 ${APP-true}" = "true true true" ] && app_start=success
  printf '"rust-linux":{"result":"%s"},"rust-macos":{"result":"%s"},"swift-macos":{"result":"%s","outputs":{"handoff":"%s"}},' "$8" "$9" "${10}" "${HANDOFF-}"
  printf '"swift-macos-hosted":{"result":"%s"},' "${SWIFT_HOSTED-skipped}"
  # Spec 1049 R-25: the hosted render job, $RENDERS; `success` when the Swift job passed on the
  # owner's Mac (handoff false), `skipped` otherwise, unless a case sets it.
  renders=skipped
  [ "${10} ${HANDOFF-}" = "success false" ] && renders=success
  printf '"swift-renders-hosted":{"result":"%s"},' "${RENDERS-$renders}"
  printf '"app-start":{"result":"%s"}}' "${APP_START-$app_start}"
}

# expect <pass|fail> <name> <the ten values of needs>
expect() {
  want=$1 name=$2
  shift 2
  if NEEDS=$(needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  if [ "$got" != "$want" ]; then
    echo "FAIL: $name: expected $want, got $got" >&2
    failures=$((failures + 1))
  fi
}

# The three good runs.
expect pass "code, every job passed" success true true true success success success success success success
expect pass "documentation only, heavy jobs skipped" success false true true success skipped skipped skipped skipped skipped
expect pass "code without the Mac (private repository)" success true false true success success success success skipped skipped

# A job failed or was cancelled.
expect fail "Linux Rust failed" success true true true success success success failure success success
expect fail "Mac Rust failed" success true true true success success success success failure success
expect fail "Swift tests failed" success true true true success success success success success failure
expect fail "page tests failed" success true true true success success failure success success success
expect fail "scripts failed" success true true true success failure success success success success
expect fail "Mac Rust cancelled" success true true true success success success success cancelled success
expect fail "Linux Rust cancelled" success true true true success success success cancelled success success
expect fail "workflow lint failed on documentation" success false true true failure skipped skipped skipped skipped skipped
expect fail "workflow lint cancelled" success true true true cancelled success success success success success

# A job that had to run was skipped.
expect fail "code, Mac Rust skipped" success true true true success success success success skipped success
expect fail "code, Swift tests skipped" success true true true success success success success success skipped
expect fail "code, page tests skipped" success true true true success success skipped success success success
expect fail "code, everything skipped" success true true true success skipped skipped skipped skipped skipped

# The plan failed or gave no answer, so every job after it was skipped.
expect fail "plan failed" failure "" "" "" success skipped skipped skipped skipped skipped
expect fail "plan cancelled" cancelled "" "" "" success skipped skipped skipped skipped skipped
expect fail "plan passed without an answer on code" success "" true true success skipped skipped skipped skipped skipped
expect fail "plan passed without an answer on the Mac" success true "" "" success success success success skipped skipped
expect fail "an answer that is not true or false" success yes true true success success success success success success

# A job ran although the plan said to skip it: the plan and the jobs disagree.
expect fail "documentation, but Rust ran and failed" success false true true success skipped skipped failure skipped skipped
expect fail "documentation, but Rust ran and passed" success false true true success skipped skipped success skipped skipped
expect fail "no Mac, but the Mac job ran" success true false true success success success success success skipped

# Issue 708, AC-4: the Swift job runs only when a change can affect the Swift package.
expect pass "code, nothing for Swift, Swift skipped" success true true false success success success success success skipped
expect pass "documentation, Swift answer true, Swift skipped" success false true true success skipped skipped skipped skipped skipped
expect pass "no Mac, Swift answer true, Swift skipped" success true false true success success success success skipped skipped
expect fail "code, Swift needed and failed" success true true true success success success success success failure
expect fail "code, Swift needed and cancelled" success true true true success success success success success cancelled
expect fail "code, Swift needed but skipped" success true true true success success success success success skipped
expect fail "code, nothing for Swift, but Swift ran and failed" success true true false success success success success success failure
expect fail "code, nothing for Swift, but Swift ran and passed" success true true false success success success success success success
expect fail "code, nothing for Swift, Mac Rust failed" success true true false success success success success failure skipped
expect fail "plan passed without an answer on Swift" success true true "" success success success success success skipped
expect fail "a Swift answer that is not true or false" success true true yes success success success success success success

# Issue 721, AC-4: on master, the Rust Mac job runs only when the merged pull request's run did
# not already pass it on the same content.
expect_rust() {
  want=$1 name=$2 answer=$3
  shift 3
  if RUST_MAC=$answer NEEDS=$(RUST_MAC=$answer needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_rust pass "already passed: Rust Mac skipped" false success true true true success success success success skipped success
expect_rust pass "already passed: both Mac jobs skipped" false success true true false success success success success skipped skipped
expect_rust pass "documentation: rust_mac true, Rust Mac skipped" true success false true true success skipped skipped skipped skipped skipped
expect_rust pass "no Mac: rust_mac true, Rust Mac skipped" true success true false true success success success success skipped skipped
expect_rust fail "already passed, but Rust Mac ran and passed" false success true true true success success success success success success
expect_rust fail "already passed, but Rust Mac ran and failed" false success true true true success success success success failure success
expect_rust fail "needed, but Rust Mac skipped" true success true true true success success success success skipped success
expect_rust fail "needed and Rust Mac failed" true success true true true success success success success failure success
expect_rust fail "needed and Rust Mac cancelled" true success true true true success success success success cancelled success
expect_rust fail "already passed, Linux Rust failed" false success true true true success success success failure skipped success
expect_rust fail "already passed, the Swift job failed" false success true true true success success success success skipped failure
expect_rust fail "no answer on rust_mac" "" success true true true success success success success skipped success  # the job a wrong answer would allow
expect_rust fail "rust_mac is not true or false" yes success true true true success success success success skipped success  # the job a wrong answer would allow

# Issue 848, AC-7: the app start runs on every pull request with code, on the Mac; a failed,
# cancelled (an unavailable runner) or skipped run is red, and so is one that ran when skipped.
expect_app() {
  want=$1 name=$2 result=$3
  shift 3
  if NEEDS=$(APP_START=$result needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_app pass "code: the app start passed" success success true true true success success success success success success
expect_app fail "code: the app start failed" failure success true true true success success success success success success
expect_app fail "code: the app start cancelled (no runner)" cancelled success true true true success success success success success success
expect_app fail "code: the app start skipped" skipped success true true true success success success success success success
expect_app fail "code: the app start missing" missing success true true true success success success success success success
expect_app pass "documentation: the app start skipped" skipped success false true true success skipped skipped skipped skipped skipped
expect_app fail "documentation, but the app start ran" success success false true true success skipped skipped skipped skipped skipped
expect_app pass "no Mac: the app start skipped" skipped success true false true success success success success skipped skipped
expect_app fail "no Mac, but the app start ran" success success true false true success success success success skipped skipped
expect_app fail "no Mac, the app start failed" failure success true false true success success success success skipped skipped
expect_app pass "already passed on master: the app start still runs" success success true true false success success success success success skipped
expect_app fail "already passed on master, the app start skipped" skipped success true true false success success success success success skipped

# Issue 1058, AC-4: the app start runs only when the change can affect the built app (app=true).
expect_app_answer() {
  want=$1 name=$2 answer=$3 result=$4
  shift 4
  if NEEDS=$(APP=$answer APP_START=$result needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_app_answer pass "app=false: the app start skipped" false skipped success true true true success success success success success success
expect_app_answer fail "app=false, but the app start ran" false success success true true true success success success success success success
expect_app_answer fail "app=false, the app start failed" false failure success true true true success success success success success success
expect_app_answer pass "app=true: the app start passed" true success success true true true success success success success success success
expect_app_answer fail "app=true, the app start skipped" true skipped success true true true success success success success success success
expect_app_answer fail "no answer on app" "" skipped success true true true success success success success success success
expect_app_answer fail "app is not true or false" yes skipped success true true true success success success success success success
expect_app_answer pass "documentation, app=false: everything skipped" false skipped success false true true success skipped skipped skipped skipped skipped

# Issue 1058, AC-9: the Mac runner picker must pass; when it does not, the Mac jobs after it are
# skipped, and the gate must not read that as a pass.
expect_picker() {
  want=$1 name=$2 result=$3
  shift 3
  if NEEDS=$(PICKER=$result needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_picker pass "picker passed" success success true true true success success success success success success
expect_picker fail "picker failed" failure success true true true success success success success success success
expect_picker fail "picker cancelled" cancelled success true true true success success success success success success
expect_picker fail "picker skipped" skipped success false true true success skipped skipped skipped skipped skipped
expect_picker fail "picker missing" missing success true true true success success success success success success

# The Swift tokens check (spec 1049, AC-4): it always runs, so only its success passes.
for r in failure cancelled skipped missing; do
  if TOKENS=$r NEEDS=$(TOKENS=$r needs success true true true success success success success success success) sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then
    echo "FAIL: Swift tokens $r: expected fail, got pass" >&2
    failures=$((failures + 1))
  fi
done
if TOKENS=failure NEEDS=$(TOKENS=failure needs success false true true success skipped skipped skipped skipped skipped) sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then
  echo "FAIL: Swift tokens failed on documentation only: expected fail, got pass" >&2
  failures=$((failures + 1))
fi

# Issue 1111: a Swift job on the owner's Mac with no display awake hands its tests to the hosted
# twin and passes without running them. Its pass alone must never pass the gate.
expect_handoff() {
  want=$1 name=$2 handoff=$3 hosted=$4
  shift 4
  if NEEDS=$(HANDOFF=$handoff SWIFT_HOSTED=$hosted needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_handoff pass "1111 handed over, the hosted twin passed" true success success true true true success success success success success success
expect_handoff fail "1111 handed over, the hosted twin failed" true failure success true true true success success success success success success
expect_handoff fail "1111 handed over, the hosted twin cancelled" true cancelled success true true true success success success success success success
expect_handoff fail "1111 handed over, the hosted twin skipped" true skipped success true true true success success success success success success
expect_handoff pass "1111 tests ran on the Mac, the twin skipped" false skipped success true true true success success success success success success
expect_handoff pass "1111 tests ran hosted (no display step), the twin skipped" "" skipped success true true true success success success success success success
expect_handoff fail "1111 no handoff, yet the twin ran" false success success true true true success success success success success success
expect_handoff fail "1111 the Swift job failed, the twin passed" true success success true true true success success success success success failure

# Spec 1049 R-25: the Swift job on the owner's Mac skips the quick panel's renders; its pass counts
# only with the hosted render job's.
expect_renders() {
  want=$1 name=$2 handoff=$3 renders=$4
  shift 4
  if NEEDS=$(HANDOFF=$handoff RENDERS=$renders needs "$@") sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then got=pass; else got=fail; fi
  [ "$got" = "$want" ] || { echo "FAIL: $name: expected $want, got $got" >&2; failures=$((failures + 1)); }
}
expect_renders pass "1049 ran on the Mac, the renders passed hosted" false success success true true true success success success success success success
expect_renders fail "1049 ran on the Mac, the renders failed hosted" false failure success true true true success success success success success success
expect_renders fail "1049 ran on the Mac, the renders cancelled" false cancelled success true true true success success success success success success
expect_renders fail "1049 ran on the Mac, the renders skipped" false skipped success true true true success success success success success success
expect_renders fail "1049 handed over, yet the renders ran" true success success true true true success success success success success success
expect_renders fail "1049 ran hosted (no display step), yet the renders ran" "" success success true true true success success success success success success
expect_renders pass "1049 ran hosted (no display step), the renders skipped" "" skipped success true true true success success success success success success

# Issue 1240, AC-2: a pull request in draft skips its Mac jobs (the plan answers mac=false), and
# the gate is never green for it, whatever passed; its message says why. A Linux failure comes first.
# expect_draft <DRAFT> <pass|fail> <name> <words the output must hold> <the ten values of needs>
expect_draft() {
  draft=$1 want=$2 name=$3 says=$4
  shift 4
  if out=$(DRAFT=$draft NEEDS=$(needs "$@") sh "$root/scripts/ci-gate.sh" 2>&1); then got=pass; else got=fail; fi
  if [ "$got" != "$want" ] || ! printf '%s\n' "$out" | grep -qF -- "$says"; then
    echo "FAIL: 1240 $name: expected $want saying '$says', got $got: $out" >&2
    failures=$((failures + 1))
  fi
}
unrun="the Mac jobs have not run: this pull request is a draft"
expect_draft true fail "a draft, every Linux job passed" "$unrun" success true false true success success success success skipped skipped
expect_draft true fail "a draft that changes documentation only" "$unrun" success false false true success skipped skipped skipped skipped skipped
expect_draft true fail "a draft whose Mac jobs ran and passed" "$unrun" success true true true success success success success success success
expect_draft true fail "a draft with a Linux failure names it first" "rust-linux must be 'success'; it is 'failure'" success true false true success success success failure skipped skipped
expect_draft false pass "a ready pull request" "Good to merge on" success true true true success success success success success success
expect_draft false fail "a ready pull request with its Mac jobs skipped" "rust-macos must be 'success'" success true true true success success success success skipped skipped
expect_draft "" pass "a push or a run by hand, which is no pull request" "Good to merge on" success true true true success success success success success success
expect_draft yes fail "an answer other than true or false" "gave no answer on draft" success true true true success success success success success success
if (unset DRAFT; NEEDS=$(needs success true true true success success success success success success) sh "$root/scripts/ci-gate.sh") > /dev/null 2>&1; then
  echo "FAIL: 1240 a gate not told whether the pull request is a draft: expected fail, got pass" >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the workflow's own text, not shell
if ! sed -n '/^  gate:/,$p' "$root/.github/workflows/ci.yml" | grep -qxF '          DRAFT: ${{ github.event.pull_request.draft }}'; then
  echo "FAIL: 1240 the gate job does not tell scripts/ci-gate.sh whether the pull request is a draft" >&2
  failures=$((failures + 1))
fi

# A job missing from the list the gate waits for.
if NEEDS='{"plan":{"result":"success","outputs":{"code":"true","mac":"true","swift":"true","rust_mac":"true"}},"lint-workflows":{"result":"success"},"scripts":{"result":"success"},"pages":{"result":"success"},"rust-linux":{"result":"success"},"rust-macos":{"result":"success"}}' \
  sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then
  echo "FAIL: a job missing from needs: expected fail, got pass" >&2
  failures=$((failures + 1))
fi
if NEEDS='not json' sh "$root/scripts/ci-gate.sh" > /dev/null 2>&1; then
  echo "FAIL: NEEDS that is not JSON: expected fail, got pass" >&2
  failures=$((failures + 1))
fi

# Every job the gate script reads is one the workflow's gate waits for, and the other way round,
# so a job added to the workflow cannot be left out of the decision.
waited=$(sed -n '/^  gate:/,$p' "$root/.github/workflows/ci.yml" | sed -n 's/^    needs: \[\(.*\)\]$/\1/p' | tr -d ' ' | tr ',' '\n' | sort)
read_by_script="app-start
lint-workflows
mac-runner
pages
plan
rust-linux
rust-macos
scripts
swift-macos
swift-macos-hosted
swift-renders-hosted
swift-tokens"
if [ "$waited" != "$read_by_script" ]; then
  echo "FAIL: the gate job waits for:" >&2
  echo "$waited" >&2
  echo "but scripts/ci-gate.sh decides on:" >&2
  echo "$read_by_script" >&2
  failures=$((failures + 1))
fi
# And the gate waits for every other job in the workflow.
jobs=$(sed -n '/^jobs:/,$p' "$root/.github/workflows/ci.yml" | sed -n 's/^  \([a-z][a-z0-9-]*\):$/\1/p' | grep -v '^gate$' | sort)
if [ "$jobs" != "$waited" ]; then
  echo "FAIL: the workflow's jobs are:" >&2
  echo "$jobs" >&2
  echo "but the gate waits for:" >&2
  echo "$waited" >&2
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-gate: all passed"
