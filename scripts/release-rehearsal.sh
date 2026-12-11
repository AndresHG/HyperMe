#!/bin/bash
# T-10 (docs/plans/2026-12-10-test-system.md): the release rehearsal, on a GitHub-hosted macOS
# runner only. .github/workflows/release-rehearsal.yml runs the real scripts/release-macos.sh with
# --rehearse (every step of an unsigned publish but the upload) on a throwaway signing identity and
# updater key, then this script checks what it made, as a user and as the updater would meet it.
# Nothing here uploads, tags or changes a release: the job's token reads only.
#
#   bash scripts/release-rehearsal.sh identity
#       A throwaway "HyperMe Local Signing" in a throwaway keychain, made by
#       scripts/create-signing-identity.sh and trusted for code signing in the runner's admin
#       domain, so the release script signs as it does on the owner's Mac.
#
#   bash scripts/release-rehearsal.sh run --dist <dist/v<version>> --pubkey <throwaway .pub>
#       --driver <update_swap> --evidence <folder> [--record <candidate record file>]
#       AC-2: the five files, SHA256SUMS, latest.json as the updater reads it, a version above every
#       published one, the archive signed by the throwaway key and not the real one, no replay or
#       rig symbol in the shipped binary, the local identity's signature, the DMG holding the
#       archive's very app, and Tauri's own updater (the update test's driver, this app's settings)
#       accepting the archive with its own signature; then the app is installed from the DMG
#       into a temporary Applications folder and started with `open`.
#       AC-3: on a runner with no grants it stays up 60 s, writes its launch line naming the
#       missing permissions and how it showed them (#692), quits on request with no panic, leaves
#       no helper process and writes no crash report (the checks of scripts/rig-app-start.sh,
#       shared through rig/probe/start-lib.sh).
#
# The verdict is rig/probe/verdict.sh's: green only when every check ran and passed exactly once;
# a run that found no release files is red (AC-5). With --record the candidate record gets
# `rehearsal <passed|failed> <run link>` (scripts/version-gate.sh, R-5).
#
# Like scripts/update-test.sh, it starts the INSTALLED kind of HyperMe: a release is what users
# install, so it sets no test-copy switch, and it refuses every machine but a hosted runner before
# anything else (app/src-tauri/src/launch_scripts_tests.rs names it as an exception, held to that
# guard).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
# Before anything else, for every subcommand: this script trusts a certificate in the runner's
# admin domain, installs a release and starts it.
rig_hosted_guard scripts/release-rehearsal.sh
# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"
# shellcheck source=rig/probe/start-lib.sh
. "$root/rig/probe/start-lib.sh"
UPGRADE="$root/crates/hyperme-platform/tests/fixtures/upgrade"
REPO="${REHEARSAL_REPO:-AndresHG/hyperme}"
# shellcheck source=rig/update/lib.sh
. "$root/rig/update/lib.sh"
# shellcheck source=rig/rehearsal/lib.sh
. "$root/rig/rehearsal/lib.sh"

# AC-3's 60 s, and the waits of the shared quit and crash checks (as scripts/rig-app-start.sh).
ALIVE_SECONDS=60
QUIT_SECONDS=15
HELPERS_SECONDS=15
REPORT_SECONDS=60

CHECKS="assets-found sums-match manifest-right version-new rehearsal-key binary-clean signed-local dmg-matches-archive installed updater-accepts first-start alive permission-named quit helpers-gone reports-work no-crash"

# ------------------------------------------------------------------------------------ identity

identity() {
  kc="${RUNNER_TEMP:?}/rehearsal-signing.keychain-db"
  pw=$(openssl rand -hex 16)
  security create-keychain -p "$pw" "$kc"
  security set-keychain-settings -lut 21600 "$kc"
  security unlock-keychain -p "$pw" "$kc"
  # shellcheck disable=SC2046 # one argument per keychain already listed
  security list-keychains -d user -s "$kc" $(security list-keychains -d user | tr -d '"')
  HYPERME_SIGNING_KEYCHAIN="$kc" HYPERME_SIGNING_TRUST=admin sh "$root/scripts/create-signing-identity.sh"
  # codesign may use the key without a dialog, which a runner could never answer.
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pw" "$kc" > /dev/null
  security find-identity -v -p codesigning | grep '"HyperMe Local Signing"'
}

# ----------------------------------------------------------------------------------------- run

run() {
  dist="" pubkey="" driver="" ev="" record=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --dist) dist=$2; shift 2 ;;
      --pubkey) pubkey=$2; shift 2 ;;
      --driver) driver=$2; shift 2 ;;
      --evidence) ev=$2; shift 2 ;;
      --record) record=$2; shift 2 ;;
      *) die "unknown option: $1" ;;
    esac
  done
  for need in dist pubkey driver ev; do
    [ -n "${!need}" ] || die "--$need is required"
  done
  mkdir -p "$ev"
  results="$ev/checks.tsv"
  : > "$results"
  # shellcheck disable=SC2329 # called by the judges and the shared checks
  pass() { printf 'pass\t%s\t%s\n' "$1" "$2" >> "$results"; echo "PASS $1: $2"; }
  # shellcheck disable=SC2329 # called by the judges and the shared checks
  fail() { printf 'fail\t%s\t%s\n' "$1" "$2" >> "$results"; echo "FAIL $1: $2" >&2; }
  app_pid="" mnt=""
  # rig_verdict reads $results, so this stays the trap's job whatever stopped the script.
  # shellcheck disable=SC2317,SC2329 # called by the trap
  finish() {
    status=$?
    [ -n "$app_pid" ] && kill -KILL "$app_pid" 2>/dev/null || true
    [ -n "$mnt" ] && hdiutil detach "$mnt" -force > /dev/null 2>&1 || true
    cp -R "$HOME/Library/Logs/HyperMe" "$ev/logs" 2>/dev/null || true
    verdict=0
    rig_verdict "$CHECKS" "$results" "$status" "${REHEARSAL_TAP:-}" scripts/release-rehearsal.sh || verdict=1
    if [ -n "$record" ]; then
      record_line "$verdict" "$record" \
        "${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-$REPO}/actions/runs/${GITHUB_RUN_ID:-unknown}" rehearsal
    fi
    exit "$verdict"
  }
  trap finish EXIT

  version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
  arch=$(uname -m | sed 's/^arm64$/aarch64/')
  archive="HyperMe_${version}_${arch}.app.tar.gz"
  dmg="HyperMe_${version}_${arch}.dmg"

  # --- What release-macos.sh made (AC-2, AC-5) -----------------------------------------------
  judge_assets "$dist" "$version" "$arch" || exit 1
  judge_sums "$dist" || true
  judge_manifest "$dist" "$version" "$arch" "$REPO" || true
  # Published versions are the repository's tags (a draft has none); no token is needed.
  published=$(git ls-remote --tags "https://github.com/$REPO" 'refs/tags/v*' \
    | sed -n 's|.*refs/tags/v\([^^]*\)$|\1|p' | sort -u)
  judge_version_new "$version" "$published" || true
  judge_keys "$dist/$archive.sig" "$(release_pubkey "$root/app/src-tauri/tauri.conf.json")" "$pubkey" || true

  # The app the updater would install, as the archive holds it.
  mkdir -p "$ev/archive"
  tar -xzf "$dist/$archive" -C "$ev/archive"
  shipped="$ev/archive/HyperMe.app"
  [ -d "$shipped" ] || { fail binary-clean "no HyperMe.app at the top of the archive"; exit 1; }
  judge_binary "$shipped/Contents/MacOS/hyperme" || true
  verified=0
  codesign --verify --deep --strict "$shipped" 2> "$ev/codesign-verify.txt" || verified=$?
  codesign -dvv "$shipped" > "$ev/codesign.txt" 2>&1 || true
  judge_signed "$verified" "$(cat "$ev/codesign.txt")" || true

  # The app a user drags from the DMG: the archive's very app, then installed.
  mnt="$ev/dmg"
  mkdir -p "$mnt"
  hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mnt" "$dist/$dmg" > /dev/null
  judge_same "$(tree_hash "$shipped")" "$(tree_hash "$mnt/HyperMe.app")" || true
  apps="${RUNNER_TEMP:?}/rehearsal/Applications"
  case "$apps" in
    /Applications* | "$HOME/Applications"*) die "the rehearsal installs only into a temporary Applications folder" ;;
  esac
  rm -rf "$apps"
  mkdir -p "$apps"
  # Kept as the DMG has it, URL scheme and signature included: this is the release as installed.
  ditto "$mnt/HyperMe.app" "$apps/HyperMe.app"
  hdiutil detach "$mnt" > /dev/null
  mnt=""
  app="$apps/HyperMe.app"
  copied=0
  codesign --verify --deep --strict "$app" 2>> "$ev/codesign-verify.txt" || copied=$?
  judge_installed "$(bundle_version "$app")" "$version" "$copied" || exit 1

  # Tauri's own updater, with this app's settings and the throwaway public key, takes the
  # release's own archive and signature (requireSignedVersion: the signature names this version).
  mkdir -p "$ev/served" "$ev/swap"
  cp "$dist/$archive" "$ev/served/update.app.tar.gz"
  cp "$dist/$archive.sig" "$ev/served/update.app.tar.gz.sig"
  tar -xzf "$dist/$archive" -C "$ev/swap"
  driven=0
  "$driver" --bundle "$ev/swap/HyperMe.app" --served "$ev/served" --version "$version" --from 0.0.0 \
    --pubkey "$pubkey" --expect installed > "$ev/driver.txt" 2>&1 || driven=$?
  judge_swap "$driven" "$(tail -1 "$ev/driver.txt")" "$version" || true

  # --- The first start, on a runner with no grants (AC-2, AC-3) -------------------------------
  if [ -e "$HOME/Library/Application Support/HyperMe" ]; then
    fail first-start "a HyperMe data folder exists before the start: not a clean runner"
    exit 1
  fi
  pass first-start "no HyperMe data folder before the start"
  start_crash_control || exit 1
  started=$(date +%s)
  open -n --stdout "$ev/app-stdout.txt" --stderr "$ev/app-stderr.txt" "$app"
  app_pid=$(start_find_pid "$app/Contents/MacOS/hyperme")
  if [ -z "$app_pid" ]; then
    fail alive "the app's process never appeared in 20 s"
    exit 1
  fi
  echo "app pid $app_pid"
  start_alive "$started" || exit 1
  # #692: its own launch line, written this run, names what is missing and how it was shown.
  line=$(awk -v t="$started" '$1 >= t && $2 == "launch"' "$HOME/Library/Logs/HyperMe/permissions.log" 2>/dev/null | tail -1)
  judge_permission "${line#* }" || true
  screencapture -x "$ev/screen.png" || true
  start_quit org.hyperme.HyperMe
  start_helpers_gone
  start_crash_verdict
}

case "${1:-}" in
  identity) identity ;;
  run) shift; run "$@" ;;
  *) echo "usage: scripts/release-rehearsal.sh identity | run --dist <folder> ..." >&2; exit 2 ;;
esac
