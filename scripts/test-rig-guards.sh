#!/bin/sh
# Spec 671 AC-27: everything that starts a rig build or posts input stops with a message and
# starts nothing unless it runs on a GitHub-hosted macOS runner. Each slice that adds such an
# entry point adds its case here (slice 6: the rig build given a scenario, scripts/rig-sealed.sh;
# slice 7: scripts/rig-e2e.sh; slice 8a: scripts/rig-live.sh, the gesture helper and the fixture).
#
# Every case runs the entry point with a clean environment (`env -i`), as on a person's Mac: once
# with no runner variables, once with the two variables exported but no runner image. On a hosted
# runner the login user is `runner`, so these runs still differ from a real one by the
# environment alone, which is what the guards read first.
#
#   RIG_BINARY=target/debug/hyperme sh scripts/test-rig-guards.sh
#
# RIG_BINARY is a build with `--features rig`. Without it the binary's cases are "not ok": a
# check that was expected and did not run counts as failed (R-8).
set -u
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
failures=0
scratch=$(mktemp -d)
trap 'rm -rf "$scratch" "$offline_dir"' EXIT

ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# run_bounded <out> <cmd...>: runs the command for at most 20 s; prints its exit status, or
# "started" when it was still running (it got past its guard) and had to be stopped.
run_bounded() {
  out=$1
  shift
  "$@" > "$out" 2>&1 &
  pid=$!
  waited=0
  while kill -0 "$pid" 2> /dev/null; do
    if [ "$waited" -ge 200 ]; then
      kill -9 "$pid" 2> /dev/null
      wait "$pid" 2> /dev/null
      echo started
      return
    fi
    sleep 0.1
    waited=$((waited + 1))
  done
  wait "$pid"
  echo $?
}

# expect_refused <case> <made> <cmd...>: the command exits 2, says REFUSED, and <made> (a folder
# the command would make if it started) does not exist.
expect_refused() {
  name=$1 made=$2
  shift 2
  for env_set in none variables; do
    case $env_set in
      none) set -- env -i HOME="$scratch/home" PATH="$PATH" "$@" ;;
      variables) set -- env -i HOME="$scratch/home" PATH="$PATH" GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted "$@" ;;
    esac
    status=$(run_bounded "$scratch/out" "$@")
    said=$(head -c 300 "$scratch/out" | tr "\n" " ")
    if [ "$status" = 2 ] && [ ! -e "$made" ] && grep -q '^REFUSED' "$scratch/out"; then
      ok "$name ($env_set)"
    else
      not_ok "$name ($env_set): exit $status, made: $([ -e "$made" ] && echo yes || echo no), said: $said"
    fi
    rm -rf "$made"
    # Drop the env prefix again for the next round.
    case $env_set in
      none) shift 4 ;;
      variables) shift 6 ;;
    esac
  done
}

mkdir -p "$scratch/home"
cat > "$scratch/scenario.toml" << EOF
data_dir = "$scratch/rig/data"
logs_dir = "$scratch/rig/logs"
[speech]
transcript = "a made-up dictation"
[cleanup]
text = "A made-up dictation."
[[keys]]
at_ms = 1000
hold_ms = 1000
EOF

# Slice 6: the rig build given a scenario (rig.rs, `rig::begin`).
if [ -n "${RIG_BINARY:-}" ] && [ -x "${RIG_BINARY:-}" ]; then
  expect_refused "a rig build given a scenario refuses off a hosted runner and starts nothing" \
    "$scratch/rig" HYPERME_REQUIRE_TEST_COPY=1 HYPERME_RIG="$scratch/scenario.toml" "$RIG_BINARY"
else
  not_ok "a rig build given a scenario refuses off a hosted runner (not run: RIG_BINARY is not an executable rig build)"
fi

# Slice 6: the sealed run (scripts/rig-sealed.sh), which starts a rig build.
expect_refused "scripts/rig-sealed.sh refuses off a hosted runner and starts nothing" \
  "$scratch/sealed" sh "$root/scripts/rig-sealed.sh" "${RIG_BINARY:-$scratch/none}" "$scratch/sealed"

# Slice 7: the end-to-end run (scripts/rig-e2e.sh), which starts a rig build with its driver.
expect_refused "scripts/rig-e2e.sh refuses off a hosted runner and starts nothing" \
  "$scratch/e2e" bash "$root/scripts/rig-e2e.sh" "${RIG_BINARY:-$scratch/none}" "$scratch/e2e"

# Slice 8a: the live job (scripts/rig-live.sh), which starts a rig build and the fixture and runs
# the gesture helper.
# Called with no arguments: past a broken guard it would stop at its usage (exit 2, no REFUSED), so
# this case can never play a tone or set the clipboard of the Mac it runs on.
expect_refused "scripts/rig-live.sh refuses off a hosted runner and starts nothing" \
  "$scratch/live" bash "$root/scripts/rig-live.sh"

# Slice 8a: the gesture helper, which posts mouse and key events, and the fixture app. Built here
# from the repository's source; without swiftc they are "not ok": not run is not passed (R-8).
if command -v swiftc > /dev/null 2>&1 \
  && swiftc -O "$root/rig/fixture/Gesture.swift" -o "$scratch/gesture" > "$scratch/swiftc.out" 2>&1 \
  && swiftc -O "$root/rig/fixture/KeyFilter.swift" -o "$scratch/key-filter" >> "$scratch/swiftc.out" 2>&1 \
  && swiftc -O "$root/rig/fixture/CallApp.swift" -o "$scratch/call-app" >> "$scratch/swiftc.out" 2>&1 \
  && swiftc -O "$root/rig/fixture/Fixture.swift" -o "$scratch/fixture" >> "$scratch/swiftc.out" 2>&1; then
  # Each is given arguments it would refuse past its guard (exit 64, no REFUSED), so a broken
  # guard fails this case without posting an event or opening a window where it runs. The guard
  # comes before the arguments are read, so the refusal proves it.
  expect_refused "the gesture helper refuses off a hosted runner and posts nothing" \
    "$scratch/gesture-ran" "$scratch/gesture" key none
  # No arguments: past a broken guard it would stop at its usage.
  expect_refused "the key filter helper refuses off a hosted runner and posts nothing" \
    "$scratch/key-filter-ran" "$scratch/key-filter"
  # No arguments here too: past a broken guard it would open the microphone (spec 1291 AC-33).
  expect_refused "the call app refuses off a hosted runner and opens no microphone" \
    "$scratch/call-app-ran" "$scratch/call-app"
  expect_refused "the live fixture refuses off a hosted runner and opens no window" \
    "$scratch/fixture-log" "$scratch/fixture"
else
  not_ok "the gesture helper, the key filter helper, the call app and the live fixture refuse off a hosted runner (not run: they could not be built here: $(head -c 200 "$scratch/swiftc.out" 2> /dev/null))"
fi

# #1221: how the gesture helper waits for the button, with a made-up button and clock.
if bash "$root/rig/fixture/test-button-wait.sh" > "$scratch/wait.out" 2>&1; then
  ok "#1221: the gesture helper waits for a late press and release, and says when one is never taken"
else
  not_ok "#1221: the gesture helper waits for a late press and release, and says when one is never taken ($(head -c 200 "$scratch/wait.out"))"
fi

# #1364: how the window list tool joins the window server's two answers, with made-up windows.
if bash "$root/rig/fixture/test-window-list.sh" > "$scratch/list.out" 2>&1; then
  ok "#1364: a window that comes or goes as the list is read gets no place in its order"
else
  not_ok "#1364: a window that comes or goes as the list is read gets no place in its order ($(head -c 200 "$scratch/list.out"))"
fi

# #1364: how the frame sampler waits for its tick, with a made-up clock and a made-up late timer.
if bash "$root/rig/fixture/test-exact-wait.sh" > "$scratch/exact.out" 2>&1; then
  ok "#1364: the frame sampler wakes at its tick though the timer is late, and skips the ticks it missed"
else
  not_ok "#1364: the frame sampler wakes at its tick though the timer is late, and skips the ticks it missed ($(head -c 200 "$scratch/exact.out"))"
fi

# Spec 1049, slice 0: the quick panel spike's job script (it starts a rig build and runs the
# gesture helper), the spike (it posts a drag and keys) and its idle programs (they open a window).
# Called with no arguments, and the spike with none either: past a broken guard each stops at its
# usage (exit 2 or 64, no REFUSED) or would open a window that this case stops at 20 s.
expect_refused "scripts/quick-panel-spike.sh refuses off a hosted runner and starts nothing" \
  "$scratch/qp" bash "$root/scripts/quick-panel-spike.sh"
if command -v swiftc > /dev/null 2>&1 \
  && swiftc -O "$root/spikes/quickpanel-child/Spike.swift" -o "$scratch/qp-spike" > "$scratch/qp-swiftc.out" 2>&1 \
  && swiftc -O -D SWIFTUI "$root/spikes/quickpanel-child/Idle.swift" -o "$scratch/qp-idle" >> "$scratch/qp-swiftc.out" 2>&1; then
  expect_refused "the quick panel spike refuses off a hosted runner and posts nothing" \
    "$scratch/qp-spike-ran" "$scratch/qp-spike"
  expect_refused "the quick panel idle program refuses off a hosted runner and opens no window" \
    "$scratch/qp-idle-ran" "$scratch/qp-idle"
else
  not_ok "the quick panel spike and idle program refuse off a hosted runner (not run: they could not be built here: $(head -c 200 "$scratch/qp-swiftc.out" 2> /dev/null))"
fi

# Spec 1049, slice 1: the accessibility reader, whose `fixture` opens a window, and its test
# script. Given its fixture command: past a broken guard it would open a window, which this case
# stops at 20 s; the guard comes first, so the refusal proves it.
expect_refused "rig/probe/test-reader.sh refuses off a hosted runner and opens nothing" \
  "$scratch/reader-test" bash "$root/rig/probe/test-reader.sh"
if command -v swiftc > /dev/null 2>&1 \
  && swiftc -O "$root/rig/probe/Reader.swift" -o "$scratch/reader" > "$scratch/reader-swiftc.out" 2>&1; then
  expect_refused "the accessibility reader refuses off a hosted runner and opens no window" \
    "$scratch/reader-log" "$scratch/reader" fixture "$scratch/reader-log"
else
  not_ok "the accessibility reader refuses off a hosted runner (not run: it could not be built here: $(head -c 200 "$scratch/reader-swiftc.out" 2> /dev/null))"
fi

# AC-33: the live workflow has a schedule only while section 12 of spec 671 records the owner's
# yes to Q-1 (option A, under "The owner's answers"). With no answer recorded it is B: no
# schedule. Read from the files, so a schedule added without the answer is red here.
q1_yes() { # <spec>
  awk '/^### The owner.s answers/ { on = 1; next } /^#/ { on = 0 }
       on && /^- \*\*Q-1:\*\*/ && /option A/ { yes = 1 } END { exit !yes }' "$1"
}
scheduled() { # <workflow>: a `schedule` trigger under `on`, in block or flow style, quoted or not
  awk '
    /^["'"'"']?on["'"'"']?[[:space:]]*:/ { on = 1; if ($0 ~ /schedule/) s = 1; next }
    /^[^[:space:]#]/ { on = 0 }
    on && /^[[:space:]]+["'"'"']?schedule["'"'"']?[[:space:]]*:/ { s = 1 }
    END { exit !s }' "$1"
}
schedule_allowed() { # <workflow> <spec>
  ! scheduled "$1" || q1_yes "$2"
}
printf 'on:\n  schedule:\n    - cron: "0 3 * * *"\n  workflow_dispatch:\njobs: {}\n' > "$scratch/sched.yml"
printf 'on:\n  workflow_dispatch:\njobs:\n  x:\n    schedule: no\n' > "$scratch/nosched.yml"
printf '## 12. Decisions\n### The owner'"'"'s answers, 8 December 2026\n\n- **Q-1:** "Yes, every night", option A.\n' > "$scratch/yes.md"
printf '## 12. Decisions\n### The owner'"'"'s answers, 8 December 2026\n\n- **Q-1:** "Not yet", option B.\n' > "$scratch/no.md"
printf '## 12. Decisions\n**Q-1. Should it run?**\n- **A. Yes, every night once it is built**, option A\n### The owner'"'"'s answers\n\n- **Q-2:** option A.\n' > "$scratch/none.md"
# The other ways YAML can write the trigger (review 2 of PR 962).
printf 'on: [schedule, workflow_dispatch]\njobs: {}\n' > "$scratch/flow.yml"
printf '"on":\n  schedule:\n    - cron: "0 3 * * *"\njobs: {}\n' > "$scratch/quoted.yml"
printf 'on:\n    schedule:\n      - cron: "0 3 * * *"\njobs: {}\n' > "$scratch/deep.yml"
printf "'on': {schedule: [{cron: '0 3 * * *'}]}\njobs: {}\n" > "$scratch/inline.yml"
for c in "allowed sched.yml yes.md" "refused sched.yml no.md" "refused sched.yml none.md" "allowed nosched.yml none.md" \
  "refused flow.yml none.md" "refused quoted.yml none.md" "refused deep.yml none.md" "refused inline.yml none.md"; do
  # shellcheck disable=SC2086 # three words
  set -- $c
  if schedule_allowed "$scratch/$2" "$scratch/$3"; then got=allowed; else got=refused; fi
  if [ "$got" = "$1" ]; then ok "AC-33: $2 with $3 is $1"; else not_ok "AC-33: $2 with $3 is $1 (it was $got)"; fi
done
if schedule_allowed "$root/.github/workflows/live.yml" "$root/specs/671-test-rig/spec.md"; then
  ok "AC-33: the live workflow has a schedule only with the owner's yes to Q-1"
else
  not_ok "AC-33: the live workflow has a schedule, and section 12 of spec 671 records no yes to Q-1"
fi

[ "$failures" -eq 0 ]
