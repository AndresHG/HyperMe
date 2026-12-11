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
# The verdict is rig/probe/verdict.sh's: green only when every check ran and passed exactly once.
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
# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"

UPGRADE="$root/crates/hyperme-platform/tests/fixtures/upgrade"
INSTALLED="/Applications/HyperMe.app"
DATA="$HOME/Library/Application Support/HyperMe"
LOGS="$HOME/Library/Logs/HyperMe"
REPO="${UPDATE_TEST_REPO:-AndresHG/hyperme}"
# How long a started copy runs before it is stopped: enough to open every store at launch.
RUN_SECONDS=${UPDATE_TEST_RUN_SECONDS:-25}

die() { echo "update-test: $*" >&2; exit 1; }

# The archive of release v$1 in folder $2, checked against the release's SHA256SUMS; prints its
# path, or nothing when the release or its archive is not there.
download_release() {
  _v=$1 _dir=$2
  mkdir -p "$_dir"
  gh release download "v$_v" --repo "$REPO" --dir "$_dir" --clobber \
    --pattern "HyperMe_${_v}_aarch64.app.tar.gz" --pattern SHA256SUMS >/dev/null 2>&1 || return 0
  [ -f "$_dir/HyperMe_${_v}_aarch64.app.tar.gz" ] || return 0
  if [ -f "$_dir/SHA256SUMS" ]; then
    (cd "$_dir" && grep "HyperMe_${_v}_aarch64.app.tar.gz" SHA256SUMS | shasum -a 256 -c - >/dev/null) \
      || die "the archive of v$_v does not match its SHA256SUMS"
  fi
  echo "$_dir/HyperMe_${_v}_aarch64.app.tar.gz"
}

# Installs the bundle in archive $1 at /Applications/HyperMe.app, as a user who copied it there.
install_bundle() {
  _stage=$(mktemp -d)
  tar -xzf "$1" -C "$_stage"
  [ -d "$_stage/HyperMe.app" ] || die "no HyperMe.app at the top of $1"
  rm -rf "$INSTALLED"
  mv "$_stage/HyperMe.app" "$INSTALLED"
  rm -rf "$_stage"
}

bundle_version() { defaults read "$1/Contents/Info" CFBundleShortVersionString; }

# The pid of the process running the installed bundle's executable, if any.
installed_pid() {
  _exe="$INSTALLED/Contents/MacOS/$(defaults read "$INSTALLED/Contents/Info" CFBundleExecutable)"
  ps -axo pid=,comm= | awk -v exe="$_exe" '{ pid = $1; $1 = ""; sub(/^ /, ""); if ($0 == exe) print pid }' | head -1
}

# Starts the installed bundle with `open`, so it runs as a user's copy does: launchd is its
# parent and it has none of the shell's permission grants (docs/results/2026-12-09-rig-probe.md).
# Waits $RUN_SECONDS, then stops that one process by its pid. Returns 1 when it never ran or did
# not stay up.
run_installed() {
  _out=$1
  open -n --stdout "$_out.stdout" --stderr "$_out.stderr" /Applications/HyperMe.app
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

# Folds each SQLite write-ahead log into its database, so the folder is plain files.
settle_databases() {
  find "$1" -type f \( -name '*.sqlite' -o -name '*.sqlite3' \) | while IFS= read -r db; do
    sqlite3 "$db" 'PRAGMA wal_checkpoint(TRUNCATE);' >/dev/null
    for side in "$db-wal" "$db-shm"; do
      [ -f "$side" ] && [ ! -s "$side" ] && rm -f "$side"
    done
    true
  done
}

# Applies fill/<version>/: each *.sql to the database its first line names (`-- db: <path in the
# data folder>`), and settings.txt (`<section>.<key> = <TOML value>`) to config.toml.
fill_folder() {
  _v=$1 _data=$2 _fill="$UPGRADE/fill/$1"
  [ -d "$_fill" ] || die "no fill for $_v at $_fill: a fixture with no invented rows proves nothing"
  _n=0
  for sql in "$_fill"/*.sql; do
    [ -f "$sql" ] || continue
    db=$(sed -n '1s/^-- db: //p' "$sql")
    [ -n "$db" ] || die "$sql does not name its database on its first line"
    [ -f "$_data/$db" ] || die "v$_v made no $db, but $sql fills it"
    sqlite3 -bail "$_data/$db" < "$sql"
    _n=$((_n + 1))
  done
  [ "$_n" -gt 0 ] || die "no SQL in $_fill"
  [ -f "$_fill/settings.txt" ] || die "no settings.txt in $_fill"
  python3 - "$_data/config.toml" "$_fill/settings.txt" <<'PY'
import re, sys
path, wanted = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
for raw in open(wanted, encoding="utf-8"):
    line = raw.strip()
    if not line or line.startswith("#"):
        continue
    name, value = (part.strip() for part in line.split("=", 1))
    section, key = name.rsplit(".", 1)
    # The section's own lines: from its header to the next header.
    head = re.search(r"(?m)^\[" + re.escape(section) + r"\]\s*$", text)
    if not head:
        sys.exit(f"config.toml has no [{section}]")
    end = re.search(r"(?m)^\[", text[head.end():])
    body_end = head.end() + (end.start() if end else len(text[head.end():]))
    body = text[head.end():body_end]
    line_re = re.compile(r"(?m)^#?\s*" + re.escape(key) + r"\s*=.*$")
    if not line_re.search(body):
        sys.exit(f"config.toml has no {key} in [{section}]")
    body = line_re.sub(f"{key} = {value}", body, count=1)
    text = text[:head.end()] + body + text[body_end:]
open(path, "w", encoding="utf-8").write(text)
PY
}

# ------------------------------------------------------------------------------------- fixture

fixture() {
  rig_hosted_guard "scripts/update-test.sh fixture"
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
  rig_hosted_guard "scripts/update-test.sh run"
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
    word=failed
    if rig_verdict "$CHECKS" "$results" "$status" "${UPDATE_TEST_TAP:-}" scripts/update-test.sh; then
      word=passed
    fi
    if [ -n "$record" ]; then
      mkdir -p "$(dirname "$record")"
      link="${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-$REPO}/actions/runs/${GITHUB_RUN_ID:-unknown}"
      echo "update-test $word $link" >> "$record"
    fi
    [ "$word" = passed ] && exit 0
    exit 1
  }
  trap finish EXIT

  # AC-5: nothing to update from is red, never a quiet pass.
  if [ -z "$previous" ]; then
    previous=$(download_release "$from" "$ev/previous")
  fi
  if [ -z "$previous" ] || [ ! -f "$previous" ]; then
    fail previous-found "no published release v$from with its archive"
    exit 1
  fi
  pass previous-found "$(basename "$previous")"
  fixture_dir="$UPGRADE/data-$from"
  if [ ! -f "$fixture_dir/config.toml" ]; then
    fail fixture-found "no fixture at crates/hyperme-platform/tests/fixtures/upgrade/data-$from"
    exit 1
  fi
  pass fixture-found "data-$from"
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
    if drive "$case" refused && [ "$(hash_installed)" = "$installed_hash" ]; then
      pass "refused-$case" "the updater refused it; the installed bundle is unchanged"
    else
      fail "refused-$case" "accepted, or the installed bundle changed ($(tail -1 "$ev/driver-$case.txt"))"
    fi
  done
  if drive right installed && [ "$(bundle_version "$INSTALLED")" = "$new" ]; then
    pass update-applied "v$from to v$new by Tauri's updater, signed with this run's key"
  else
    fail update-applied "$(tail -1 "$ev/driver-right.txt")"
    exit 1
  fi

  # The candidate, started as the user's copy after the update's restart.
  started=$(date +%s)
  if run_installed "$ev/candidate"; then
    pass candidate-started "v$new ran $RUN_SECONDS s"
  else
    fail candidate-started "v$new did not stay up"
  fi
  if "$checker" "$before" "$DATA" "$UPGRADE/fill/$from" > "$ev/data-kept.txt" 2>&1; then
    pass data-kept "$(tail -1 "$ev/data-kept.txt")"
  else
    fail data-kept "$(tail -1 "$ev/data-kept.txt")"
  fi
  # AC-4: the candidate's own launch line in its permissions log (issue 692).
  line=$(awk -v t="$started" '$1 >= t && $2 == "launch"' "$LOGS/permissions.log" 2>/dev/null | tail -1)
  case "$line" in
    *"missing=none"*) fail permission-named "the candidate saw no missing permission on a runner with none: $line" ;;
    *"shown=none"*) fail permission-named "a missing permission was not shown: $line" ;;
    *missing=*shown=*) pass permission-named "${line#* }" ;;
    *) fail permission-named "no launch line in the candidate's permissions.log" ;;
  esac
}

case "${1:-}" in
  fixture) shift; fixture "$@" ;;
  run) shift; run_test "$@" ;;
  *) echo "usage: scripts/update-test.sh fixture <version> <out> | run --from <version> ..." >&2; exit 2 ;;
esac
