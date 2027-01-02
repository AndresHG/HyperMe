#!/bin/sh
# Tests rig/probe/guard.sh (spec 671, slice 5). The costly mistake: the probe's scripts running
# on a person's Mac, where they would write TCC.db, restart the audio daemon and change the
# keychain search list. Only the guard's check is run here, never a probe script's body.
#
#   sh rig/probe/test-guard.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd -P)
failures=0

# expect <case> <want: pass|refuse> <user> [VAR=value ...]: runs the check in a clean environment.
expect() {
  name="$1" want="$2" user="$3"
  shift 3
  # shellcheck disable=SC2016 # the inner shell expands $1 and $2, not this one
  if env -i "$@" sh -c '. "$1"; rig_hosted_check "$2"' check "$here/guard.sh" "$user"; then
    got=pass
  else
    got=refuse
  fi
  if [ "$got" = "$want" ]; then
    echo "ok $name"
  else
    echo "not ok $name (wanted $want, got $got)"
    failures=$((failures + 1))
  fi
}

hosted="GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted"
# shellcheck disable=SC2086
{
  expect "both variables and the wrong user are refused" refuse owner $hosted ImageOS=macos26
  expect "both variables without ImageOS are refused" refuse runner $hosted
  expect "a Linux runner image is refused" refuse runner $hosted ImageOS=ubuntu24
  expect "no variables are refused" refuse runner ImageOS=macos26
  expect "a self-hosted runner is refused" refuse runner GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=self-hosted ImageOS=macos26
  expect "a GitHub-hosted macOS runner passes" pass runner $hosted ImageOS=macos26
}

# The guard reads the user with `id -un`, not from the environment: with the variables set and
# `id` answering a user that is not `runner` (as on the owner's Mac), it exits 2 and says REFUSED.
# shellcheck disable=SC2016 # the inner shell expands $1, not this one
if out=$(env -i GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26 USER=runner PATH="$PATH" \
  sh -c 'id() { echo owner; }; . "$1"; rig_hosted_guard probe; echo passed' guard "$here/guard.sh" 2>&1); then
  echo "not ok the guard refuses a user that is not runner, even with USER=runner (it passed: $out)"
  failures=$((failures + 1))
else
  case "$out" in
    REFUSED:*) echo "ok the guard refuses a user that is not runner, even with USER=runner" ;;
    *) echo "not ok the guard refuses a user that is not runner (said: $out)"; failures=$((failures + 1)) ;;
  esac
fi

# Issue 848: scripts/rig-app-start.sh starts an app, asks it to quit and runs tcpdump with sudo;
# here, with the variables set but not on a runner, it refuses before any of that (exit 2). The
# folder it is given must not be created: nothing ran.
scratch=$(mktemp -d)
code=0
out=$(env -i GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted PATH="$PATH" HOME="$scratch" \
  bash "$here/../../scripts/rig-app-start.sh" "$scratch/none.app" "$scratch/evidence" 2>&1) || code=$?
if [ "$code" = 2 ] && [ ! -e "$scratch/evidence" ] && case "$out" in REFUSED:*) true ;; *) false ;; esac; then
  echo "ok scripts/rig-app-start.sh refuses off a hosted runner and starts nothing"
else
  echo "not ok scripts/rig-app-start.sh off a hosted runner: exit $code, said: $out"
  failures=$((failures + 1))
fi
rm -rf "$scratch"

# A script that cannot load the guard must stop there: bash goes on after a missing file (spec 1293,
# slice 0). Read, not run: a script that failed this would change this very machine.
for script in "$here"/*.sh "$here"/meet/*.sh; do
  line=$(grep -E '^\. ".*guard\.sh"' "$script" || true)
  case "${script#"$here"/}:$line" in
    guard.sh: | start-lib.sh: | verdict.sh: | test-guard.sh: | test-verdict.sh:) ;; # these change nothing by themselves
    children-verdict.sh: | marked.sh: | test-children-verdict.sh:) ;; # nor these: functions run-children.sh reads after the guard, and their test
    claude-code-verdict.sh: | record-lib.sh: | test-claude-code-verdict.sh:) ;; # nor these: the same for run-claude-code.sh and run-burst.sh
    senders-lib.sh: | test-senders.sh:) ;; # nor these: the same for run-senders.sh
    meet/lib.sh:)
      if grep -q '^rig_hosted_guard .*|| exit 2$' "$script"; then echo "ok meet/lib.sh asks the guard itself"
      else echo "not ok meet/lib.sh does not ask the guard"; failures=$((failures + 1)); fi ;;
    grant.sh:) # sourced: one function and nothing outside it, whose first line asks, word for word
      # shellcheck disable=SC2016 # the text of the script, not this shell's
      if [ "$(grep -v '^#' "$script" | sed -n 2p)" = '  rig_hosted_check "$(id -un)" || { echo "grant runs only on a GitHub-hosted macOS runner" >&2; return 1; }' ] &&
        [ "$(grep '^[^ #]' "$script")" = "$(printf 'grant() { # bundle-identifier service...\n}')" ] &&
        [ "$(grep -v '^#' "$script" | sed -n '1p;$p')" = "$(printf 'grant() { # bundle-identifier service...\n}')" ]; then echo "ok grant.sh asks the guard before it gives anything"
      else echo "not ok grant.sh does not ask the guard first"; failures=$((failures + 1)); fi ;;
    *"|| exit 2") # loading the guard is not asking it: the next line must
      if grep -A1 '^\. ".*guard\.sh" || exit 2$' "$script" | grep -q '^rig_hosted_guard [^|&;]*$'; then echo "ok ${script#"$here"/} stops when the guard cannot be loaded, and asks it next"
      else echo "not ok ${script#"$here"/} loads the guard and does not ask it next"; failures=$((failures + 1)); fi ;;
    *) echo "not ok ${script#"$here"/} goes on when the guard cannot be loaded"; failures=$((failures + 1)) ;;
  esac
done

# Who gets what (the owner allowed a list, and screen recording is not on it): grant writes what its caller
# names and nothing else, and each caller's list is held here. The database is never reached: the only
# `sudo` in this PATH is one that prints what it was asked.
scratch=$(mktemp -d)
mkdir "$scratch/bin"
for tool in id date; do ln -s "$(command -v "$tool")" "$scratch/bin/$tool"; done
# shellcheck disable=SC2016 # the stand-in's text
printf '#!/bin/sh\necho "$*"\n' > "$scratch/bin/sudo"
chmod +x "$scratch/bin/sudo"
given() { # arguments of grant -> the services written, in both databases
  shell=$(command -v bash)
  # shellcheck disable=SC2016 # the inner shell's
  PATH="$scratch/bin" "$shell" -c 'rig_hosted_check() { return 0; }; . "$1"; shift; grant "$@"' grant "$here/grant.sh" "$@" 2>&1 |
    grep -o "values ('kTCCService[A-Za-z]*', '[^']*'" | sed "s/values ('kTCCService//; s/', '/ /; s/'\$//" | paste -sd, -
}
expect_given() { # want why got
  if [ "$1" = "$3" ]; then echo "ok $2"; else
    echo "not ok $2 (wanted '$1', got '$3')"
    failures=$((failures + 1))
  fi
}
expect_given "Microphone a.b,ListenEvent a.b,Microphone a.b,ListenEvent a.b" "grant writes what its caller names, in both databases" "$(given a.b Microphone ListenEvent)"
expect_given "" "grant without a service writes nothing" "$(given a.b)"
rm -rf "$scratch"
callers() { # each call of grant in a file: the services, sorted
  sed -nE 's/^ *grant (org[^ ]*|"\$\([^)]*\)") *([A-Za-z ]*).*/\2/p' "$1" | while read -r services; do
    # shellcheck disable=SC2086 # one word per service
    printf '%s\n' $services | sort | paste -sd' ' -
  done | paste -sd, -
}
root="$here/../.."
expect_given "Accessibility ListenEvent Microphone PostEvent" "run-children.sh gives its own app four" "$(callers "$here/run-children.sh")"
expect_given "ListenEvent Microphone" "update-test.sh gives the installed test app two" "$(callers "$root/scripts/update-test.sh")"
five="Accessibility ListenEvent Microphone PostEvent ScreenCapture"
expect_given "$five,$five" "run-permissions.sh gives its two probes the five it always gave" "$(callers "$here/run-permissions.sh")"
expect_given "rig/probe/run-permissions.sh" "no other script names screen recording as a permission to write" \
  "$(cd "$root" && grep -rlE 'kTCCServiceScreenCapture|^ *grant .*ScreenCapture|for service in.*ScreenCapture' rig scripts .github | grep -v 'rig/probe/test-guard.sh' | paste -sd' ' -)"
expect_given "rig/probe/run-children.sh rig/probe/run-permissions.sh scripts/update-test.sh" "nobody else gives permissions with grant.sh" \
  "$(cd "$root" && grep -rlE '/grant\.sh"$' rig scripts | grep -v 'rig/probe/test-guard.sh' | sort | paste -sd' ' -)"

[ "$failures" -eq 0 ]
