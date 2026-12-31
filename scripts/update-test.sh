#!/bin/bash
# T-8 (docs/plans/2026-12-10-test-system.md): the upgrade fixtures and the update test, on a
# GitHub-hosted macOS runner only. A published HyperMe opens the data folder and keychain of the
# Mac it runs on, so neither part may ever run on a person's Mac (finding A4 of the plan).
#
#   bash scripts/update-test.sh fixture <version> <out folder>
#       AC-1: installs release v<version> as a user would (/Applications/HyperMe.app), starts it
#       once so it creates its own stores, stops it, fills them with invented rows through SQL in
#       that version's schema (crates/hyperme-platform/tests/fixtures/upgrade/fill/<version>/),
#       and copies the data folder to <out folder>/data-<version>, with what made it in
#       <out folder>/made-<version>.txt. The job uploads that for a pull request.
#
#   bash scripts/update-test.sh run --from <version> --candidate <HyperMe_x_aarch64.app.tar.gz>
#       --driver <update_swap binary> --checker <upgrade_check binary> --signer <tauri CLI>
#       --evidence <folder> [--previous <archive>] [--record <candidate record file>]
#       AC-3, AC-4: installs release v<version> (or --previous), fills its data folder from that
#       version's fixture and starts it once; then Tauri's own updater (the driver), with a key
#       made in this run, finds the candidate, refuses it signed with another key, with no
#       signature and signed for another version, and installs it signed right, as the menu's
#       Install does; the candidate is started and must find the fixture's rows, saved jobs and
#       settings, and name the permissions it is missing (#692) instead of a silent key.
#
#   bash scripts/update-test.sh reopen --binary <rig build with the driver> --key <minisign key>
#       --signer <tauri CLI> --work <folder>
#       #1318 AC-4, AC-5: installs the rig build as /Applications/HyperMe.app and drives it under a
#       scenario: "Relaunch HyperMe", a setting's "Restart HyperMe", and the menu's "Check for
#       updates…" and Install, each of which must end with HyperMe running again in a new process.
#       Spec 1293 AC-8: an Install pressed during a meeting does so only once the meeting has ended.
#       The build trusts --key's public half and asks the loopback address of
#       app/src-tauri/rig/tauri.rig.json for updates (e2e.yml builds it so). #1465: the setting's
#       restart must also run the old process's Exit first and keep a dictation in progress, so
#       the installed copy is given its permissions for it. The tests are
#       scripts/rig-e2e-lib.sh's $reopen_tests; the report is <work>/reopen.tap.
#
# The verdict of `run` is rig/probe/verdict.sh's: green only when every check ran and passed exactly once.
# A run that started nothing (no previous release, no fixture) is red (AC-5). With --record, the
# candidate record gets one line, `update-test <passed|failed> <run link>`, for the version gate
# (scripts/version-gate.sh, R-5).
#
# Unlike the other launching scripts this one starts the INSTALLED kind of HyperMe: an update is
# of the installed app, and a test copy never updates and keeps another data folder (#750). That
# is why it sets no HYPERME_REQUIRE_TEST_COPY, and why it refuses every machine but a hosted
# runner before anything else (app/src-tauri/src/launch_scripts_tests.rs names it as the one
# exception, held to that guard).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
# Before anything else, for every subcommand: this script installs and starts published builds.
rig_hosted_guard scripts/update-test.sh
# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"
# shellcheck source=rig/probe/grant.sh
. "$root/rig/probe/grant.sh"

UPGRADE="$root/crates/hyperme-platform/tests/fixtures/upgrade"
INSTALLED="/Applications/HyperMe.app"
DATA="$HOME/Library/Application Support/HyperMe"
LOGS="$HOME/Library/Logs/HyperMe"
REPO="${UPDATE_TEST_REPO:-AndresHG/hyperme}"
# How long a started copy runs before it is stopped: enough to open every store at launch.
RUN_SECONDS=${UPDATE_TEST_RUN_SECONDS:-25}
# shellcheck source=rig/update/lib.sh
. "$root/rig/update/lib.sh"

# Installs the bundle in archive $1 at /Applications/HyperMe.app, as a user who copied it there.
install_bundle() {
  _stage=$(mktemp -d)
  tar -xzf "$1" -C "$_stage"
  [ -d "$_stage/HyperMe.app" ] || die "no HyperMe.app at the top of $1"
  rm -rf "$INSTALLED"
  mv "$_stage/HyperMe.app" "$INSTALLED"
  rm -rf "$_stage"
}


# The pids of the processes running the installed bundle's executable, and the first of them.
installed_pid() { installed_pids | head -1; }
installed_pids() {
  _exe="$INSTALLED/Contents/MacOS/$(defaults read "$INSTALLED/Contents/Info" CFBundleExecutable)"
  ps -axo pid=,comm= | awk -v exe="$_exe" '{ pid = $1; $1 = ""; sub(/^ /, ""); if ($0 == exe) print pid }'
}

# Starts the installed bundle with `open`, so it runs as a user's copy does: launchd is its
# parent and it has none of the shell's permission grants (docs/results/2026-12-09-rig-probe.md).
# Waits $RUN_SECONDS, then stops that one process by its pid. Returns 1 when it never ran or did
# not stay up.
run_installed() {
  _log=$1
  open -n --stdout "$_log.stdout" --stderr "$_log.stderr" /Applications/HyperMe.app
  _pid=""
  for _ in $(seq 1 40); do
    _pid=$(installed_pid)
    [ -n "$_pid" ] && break
    sleep 0.5
  done
  [ -n "$_pid" ] || { echo "the installed copy never started" >&2; return 1; }
  sleep "$RUN_SECONDS"
  if ! kill -0 "$_pid" 2>/dev/null; then
    echo "the installed copy (pid $_pid) stopped on its own within $RUN_SECONDS s" >&2
    return 1
  fi
  kill -TERM "$_pid"
  for _ in $(seq 1 20); do
    kill -0 "$_pid" 2>/dev/null || return 0
    sleep 0.5
  done
  kill -KILL "$_pid" 2>/dev/null || true
}

# ------------------------------------------------------------------------------------- fixture

fixture() {
  _v=${1:?the version, as 0.3.0} _out=${2:?the out folder}
  mkdir -p "$_out"
  _work=$(mktemp -d)
  _archive=$(download_release "$_v" "$_work")
  [ -n "$_archive" ] || die "no published release v$_v with HyperMe_${_v}_aarch64.app.tar.gz"
  [ ! -e "$DATA" ] || die "$DATA exists before the start: not a clean runner"
  install_bundle "$_archive"
  [ "$(bundle_version "$INSTALLED")" = "$_v" ] || die "v$_v's bundle says $(bundle_version "$INSTALLED")"
  run_installed "$_out/start-$_v" || die "v$_v did not run"
  [ -f "$DATA/config.toml" ] || die "v$_v wrote no config.toml"
  settle_databases "$DATA"
  # The schema this version made, before any row: the evidence the fill was written against.
  find "$DATA" -type f \( -name '*.sqlite' -o -name '*.sqlite3' \) | sort | while IFS= read -r db; do
    echo "-- ${db#"$DATA/"}"
    sqlite3 "$db" .schema
    echo "-- user_version $(sqlite3 "$db" 'PRAGMA user_version;')"
  done > "$_out/schema-$_v.sql"
  fill_folder "$_v" "$DATA"
  settle_databases "$DATA"
  rm -rf "$_out/data-$_v"
  cp -R "$DATA" "$_out/data-$_v"
  {
    echo "version $_v"
    echo "archive sha256 $(shasum -a 256 "$_archive" | cut -d' ' -f1)"
    echo "made by ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} on ${ImageOS:-} ${ImageVersion:-}"
    echo "filled from crates/hyperme-platform/tests/fixtures/upgrade/fill/$_v"
  } > "$_out/made-$_v.txt"
  (cd "$_out/data-$_v" && find . -type f | sort) > "$_out/files-$_v.txt"
  echo "fixture of v$_v in $_out/data-$_v"
  rm -rf "$_work"
}

# ----------------------------------------------------------------------------------------- run

CHECKS="previous-found fixture-found previous-started refused-wrong-key refused-no-signature refused-other-version update-applied candidate-started data-kept permission-named"

run_test() {
  from="" candidate="" driver="" checker="" signer="" ev="" previous="" record=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --from) from=$2; shift 2 ;;
      --candidate) candidate=$2; shift 2 ;;
      --driver) driver=$2; shift 2 ;;
      --checker) checker=$2; shift 2 ;;
      --signer) signer=$2; shift 2 ;;
      --evidence) ev=$2; shift 2 ;;
      --previous) previous=$2; shift 2 ;;
      --record) record=$2; shift 2 ;;
      *) die "unknown option: $1" ;;
    esac
  done
  for need in from candidate driver checker signer ev; do
    [ -n "${!need}" ] || die "--$need is required"
  done
  mkdir -p "$ev"
  results="$ev/checks.tsv"
  : > "$results"
  pass() { printf 'pass\t%s\t%s\n' "$1" "$2" >> "$results"; echo "PASS $1: $2"; }
  fail() { printf 'fail\t%s\t%s\n' "$1" "$2" >> "$results"; echo "FAIL $1: $2" >&2; }
  # rig_verdict reads $results, so this stays the trap's job whatever stopped the script.
  # shellcheck disable=SC2317 # called by the trap
  finish() {
    status=$?
    _pid=$( [ -d "$INSTALLED" ] && installed_pid || true )
    [ -n "$_pid" ] && kill -KILL "$_pid" 2>/dev/null || true
    cp -R "$LOGS" "$ev/logs" 2>/dev/null || true
    verdict=0
    rig_verdict "$CHECKS" "$results" "$status" "${UPDATE_TEST_TAP:-}" scripts/update-test.sh || verdict=1
    if [ -n "$record" ]; then
      record_line "$verdict" "$record" \
        "${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-$REPO}/actions/runs/${GITHUB_RUN_ID:-unknown}"
    fi
    exit "$verdict"
  }
  trap finish EXIT

  # AC-5: nothing to update from is red, never a quiet pass.
  previous=$(update_sources "$from" "$previous" "$ev/previous" pass fail) || exit 1
  fixture_dir="$UPGRADE/data-$from"
  [ -f "$candidate" ] || die "no candidate archive at $candidate"
  if [ -e "$DATA" ]; then
    fail previous-started "$DATA exists before the start: not a clean runner"
    exit 1
  fi

  # The previous release, installed and holding the fixture's data, runs once as a user's did.
  install_bundle "$previous"
  [ -w /Applications ] || die "/Applications is not writable: the updater would ask for a password"
  mkdir -p "$(dirname "$DATA")"
  cp -R "$fixture_dir" "$DATA"
  if run_installed "$ev/previous"; then
    pass previous-started "v$(bundle_version "$INSTALLED") ran $RUN_SECONDS s on the fixture"
  else
    fail previous-started "v$from did not run on its fixture"
    exit 1
  fi
  # What the candidate must keep: the folder as the previous release left it.
  before="$ev/before"
  rm -rf "$before"
  cp -R "$DATA" "$before"

  # The candidate's version, from its own bundle.
  stage=$(mktemp -d)
  tar -xzf "$candidate" -C "$stage"
  new=$(bundle_version "$stage/HyperMe.app")
  rm -rf "$stage"
  hash_installed() { (cd "$INSTALLED" && find . -type f -print0 | sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1); }

  # Two keys made here and thrown away with the runner: the updater trusts the first only.
  keys="$ev/keys"
  mkdir -p "$keys"
  "$signer" signer generate --ci --password "" -w "$keys/trusted.key" >/dev/null
  "$signer" signer generate --ci --password "" -w "$keys/other.key" >/dev/null
  sign() { # key, app version, out folder
    mkdir -p "$3"
    cp "$candidate" "$3/update.app.tar.gz"
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" "$signer" signer sign -f "$1" --app-version "$2" "$3/update.app.tar.gz" >/dev/null
  }
  sign "$keys/other.key" "$new" "$ev/served/wrong-key"
  sign "$keys/trusted.key" "$new" "$ev/served/no-signature"
  : > "$ev/served/no-signature/update.app.tar.gz.sig"
  sign "$keys/trusted.key" 9.9.9 "$ev/served/other-version"
  sign "$keys/trusted.key" "$new" "$ev/served/right"
  rm -f "$keys"/*.key

  drive() { # case, expect
    "$driver" --bundle "$INSTALLED" --served "$ev/served/$1" --version "$new" --from "$from" \
      --pubkey "$keys/trusted.key.pub" --expect "$2" > "$ev/driver-$1.txt" 2>&1
  }
  installed_hash=$(hash_installed)
  for case in wrong-key no-signature other-version; do
    driven=0
    drive "$case" refused || driven=$?
    judge_refused "$case" "$driven" "$installed_hash" "$(hash_installed)" \
      "$(tail -1 "$ev/driver-$case.txt")" || true
  done
  driven=0
  drive right installed || driven=$?
  judge_applied "$driven" "$(bundle_version "$INSTALLED")" "$new" "$from" \
    "$(tail -1 "$ev/driver-right.txt")" || exit 1

  # The candidate, started as the user's copy after the update's restart.
  started=$(date +%s)
  ran=0
  run_installed "$ev/candidate" || ran=$?
  judge_started "$ran" "$(bundle_version "$INSTALLED")" "$new" || true
  kept=0
  "$checker" "$before" "$DATA" "$UPGRADE/fill/$from" > "$ev/data-kept.txt" 2>&1 || kept=$?
  judge_kept "$kept" "$(tail -1 "$ev/data-kept.txt")" || true
  # AC-4: the candidate's own launch line in its permissions log (issue 692), its time dropped.
  line=$(awk -v t="$started" '$1 >= t && $2 == "launch"' "$LOGS/permissions.log" 2>/dev/null | tail -1)
  judge_permission "${line#* }" || true
}

# -------------------------------------------------------------------------------------- reopen

# Called by scripts/rig-e2e-lib.sh's $reopen_tests.
# shellcheck disable=SC2329
installed_version() { bundle_version "$INSTALLED"; }
# reinstall_old: the installed app is the one before the update again, whatever a test installed.
# shellcheck disable=SC2329
reinstall_old() {
  stop
  install_bundle "$work/installed.app.tar.gz"
}
# start_installed [NAME=value…]: stops the copy of the test before and starts the installed one as a
# user does, with `open`, under the scenario and with these variables; sets pid and session.
# shellcheck disable=SC2120,SC2329
start_installed() {
  stop
  _envs=()
  for _set in "${session_env[@]}" "$@"; do _envs+=(--env "$_set"); done
  open -n --stdout "$work/app.out" --stderr "$work/app.out" "${_envs[@]}" /Applications/HyperMe.app
  for _ in $(seq 1 40); do
    pid=$(installed_pid)
    [ -n "$pid" ] && break
    sleep 0.5
  done
  [ -n "$pid" ] && driver_up
}
# allow_installed: stops the copy of the test before and gives the installed app the microphone, which the
# dictation of the restart records, and listening to keys, without which it wires no dictation (runtime.rs,
# wire): opened by launchd, it has none of the shell's. It pastes nothing, so it gets nothing else.
# shellcheck disable=SC2329
allow_installed() {
  stop
  grant "$(defaults read "$INSTALLED/Contents/Info" CFBundleIdentifier)" Microphone ListenEvent > "$work/grant.txt"
  # The permission daemon reads its rows again when launchd starts it again.
  sudo killall tccd 2> /dev/null
  sleep 2
}

reopen() {
  binary="" key="" signer="" work=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --binary) binary=$2; shift 2 ;;
      --key) key=$2; shift 2 ;;
      --signer) signer=$2; shift 2 ;;
      --work) work=$2; shift 2 ;;
      *) die "unknown option: $1" ;;
    esac
  done
  for need in binary key signer work; do
    [ -n "${!need}" ] || die "--$need is required"
  done
  [ ! -e "$INSTALLED" ] || die "$INSTALLED exists before the start: not a clean runner"
  mkdir -p "$work/served" "$work/panel"
  work=$(cd "$work" && pwd -P)
  port=$((20000 + RANDOM % 20000))
  data_dir="$work/data" base="http://127.0.0.1:$port" tap="$work/reopen.tap" pid="" session="" server=""
  # shellcheck source=scripts/rig-e2e-lib.sh
  . "$root/scripts/rig-e2e-lib.sh"
  tests=$reopen_tests
  echo "# e2e" > "$tap"
  # Whatever ends the script, only the installed copy and the server it started are stopped, and
  # the report ends with the status, so a run that broke off is red.
  # shellcheck disable=SC2317,SC2329 # called by the trap
  finish_reopen() {
    code=$?
    set +e
    stop
    for _pid in $(installed_pids); do kill -KILL "$_pid" 2>/dev/null || true; done
    [ -z "$server" ] || kill "$server" 2>/dev/null || true
    rm -rf "$INSTALLED"
    for _set in "${session_env[@]}"; do launchctl unsetenv "${_set%%=*}"; done
    tally
    [ "$failures" = 0 ] || code=1
    say "# exit $code"
    exit "$code"
  }
  # What the scenario needs, for the whole login session: the copy the app itself opens again
  # gets it too, whether or not `open` passes on the variables of the process that called it.
  session_env=("HYPERME_RIG=$work/scenario.toml" "TAURI_WEBDRIVER_PORT=$port" HYPERME_NO_WALKTHROUGH=1
    GITHUB_ACTIONS=true "RUNNER_ENVIRONMENT=$RUNNER_ENVIRONMENT" "ImageOS=$ImageOS")
  trap finish_reopen EXIT
  for _set in "${session_env[@]}"; do launchctl setenv "${_set%%=*}" "${_set#*=}"; done
  say "# login session: $(launchctl managername), scenario: $(launchctl getenv HYPERME_RIG)"

  cat > "$work/scenario.toml" <<TOML
data_dir = "$work/data"
logs_dir = "$work/logs"
meetings = true
[speech]
transcript = "water the plants"
# Long, so the dictation of the settings' restart is still in progress when Restart is pressed.
delay_ms = 10000
[cleanup]
text = "Water the plants."
TOML

  # The same build twice: as the installed app, and, stamped $UPDATE_TO, as the update on offer.
  "$root/scripts/bundle-macos.sh" --binary "$binary" --dest "$work/bundle" > "$work/bundle.txt"
  tar -czf "$work/installed.app.tar.gz" -C "$work/bundle" HyperMe.app
  install_bundle "$work/installed.app.tar.gz"
  HYPERME_BUNDLE_VERSION=$UPDATE_TO "$root/scripts/bundle-macos.sh" --binary "$binary" --dest "$work/bundle" >> "$work/bundle.txt"
  COPYFILE_DISABLE=1 tar -czf "$work/served/update.app.tar.gz" -C "$work/bundle" HyperMe.app
  rm -rf "$work/bundle"
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" "$signer" signer sign -f "$key" --app-version "$UPDATE_TO" "$work/served/update.app.tar.gz" > /dev/null
  endpoint=$(jq -r '.plugins.updater.endpoints[0]' "$root/app/src-tauri/rig/tauri.rig.json")
  jq -n --arg v "$UPDATE_TO" --arg s "$(cat "$work/served/update.app.tar.gz.sig")" --arg u "${endpoint%/*}/update.app.tar.gz" \
    '{version: $v, notes: "#1318", pub_date: "2026-12-24T00:00:00Z", platforms: {"darwin-aarch64": {signature: $s, url: $u}}}' \
    > "$work/served/latest.json"
  at=${endpoint#http://127.0.0.1:}
  python3 -m http.server "${at%%/*}" --bind 127.0.0.1 --directory "$work/served" > "$work/served.txt" 2>&1 &
  server=$!

  # The tests judge what they read themselves; a check that is false must not end the script.
  set +e
  for t in $tests; do "$t"; done
  set -e
}

case "${1:-}" in
  fixture) shift; fixture "$@" ;;
  run) shift; run_test "$@" ;;
  reopen) shift; reopen "$@" ;;
  *) echo "usage: scripts/update-test.sh fixture <version> <out> | run --from <version> ... | reopen --binary <build> ..." >&2; exit 2 ;;
esac
