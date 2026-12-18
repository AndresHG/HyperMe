#!/bin/sh
# Tests the self-hosted runner's files (issue 1058, AC-10): the guard that runs before every job
# (scripts/runner-job-started.sh), the clean-up after it (scripts/runner-job-completed.sh) and
# scripts/runner-setup.sh, all offline. The costly failures: a fork's pull request, or a Mac job
# other than rust-macos and swift-macos, running on the owner's Mac; the clean-up deleting
# anything outside the runner's volume; the setup script running sudo itself.
#
#   sh scripts/test-runner-setup.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}
JQ=$(command -v jq)
export JQ

# --- The guard before every job. -------------------------------------------------------------
# started <want 0|1> <name> <repository> <event> <job> [<head repo in the event file>]
started() {
  want=$1 name=$2
  if [ -n "${6+x}" ]; then
    printf '{"pull_request":{"head":{"repo":{"full_name":"%s"}}}}' "$6" > "$work/event.json"
  else
    printf '{}' > "$work/event.json"
  fi
  got=0
  env -i PATH="$PATH" JQ="$JQ" GITHUB_REPOSITORY="$3" GITHUB_EVENT_NAME="$4" GITHUB_JOB="$5" \
    GITHUB_EVENT_PATH="$work/event.json" sh "$root/scripts/runner-job-started.sh" > /dev/null 2>&1 || got=$?
  [ "$got" = 0 ] || got=1
  if [ "$got" = "$want" ]; then ok "AC-10 guard: $name"; else not_ok "AC-10 guard: $name (exit $got)"; fi
}
started 0 "push, rust-macos runs" AndresHG/HyperMe push rust-macos
started 0 "manual run, swift-macos runs" AndresHG/HyperMe workflow_dispatch swift-macos
started 0 "own pull request runs" AndresHG/HyperMe pull_request rust-macos AndresHG/HyperMe
started 0 "the repository's name in another case" andreshg/hyperme pull_request rust-macos AndresHG/HYPERME
started 1 "a fork's pull request is refused" AndresHG/HyperMe pull_request rust-macos someone/HyperMe
started 1 "a pull request with no head is refused" AndresHG/HyperMe pull_request rust-macos ""
started 1 "a pull request with no event file is refused" AndresHG/HyperMe pull_request rust-macos
started 1 "pull_request_target is refused" AndresHG/HyperMe pull_request_target rust-macos AndresHG/HyperMe
started 1 "a schedule is refused" AndresHG/HyperMe schedule rust-macos
started 1 "another job (app-start) is refused" AndresHG/HyperMe push start
started 1 "the e2e job is refused" AndresHG/HyperMe push e2e
started 1 "a job named like it (rust-macos-x) is refused" AndresHG/HyperMe push rust-macos-x
started 1 "another repository is refused" someone/HyperMe push rust-macos
started 1 "a look-alike repository is refused" AndresHG/HyperMe2 push rust-macos
started 1 "no repository is refused" "" push rust-macos
printf 'not json' > "$work/bad.json"
if env -i PATH="$PATH" JQ="$JQ" GITHUB_REPOSITORY=AndresHG/HyperMe GITHUB_EVENT_NAME=pull_request GITHUB_JOB=rust-macos \
  GITHUB_EVENT_PATH="$work/bad.json" sh "$root/scripts/runner-job-started.sh" > /dev/null 2>&1; then
  not_ok "AC-10 guard: an event file that is not JSON is refused"
else
  ok "AC-10 guard: an event file that is not JSON is refused"
fi

# --- The clean-up after every job. -----------------------------------------------------------
mkdir -p "$work/ws/target/debug" "$work/ws/spikes/flowbench/target"
completed() { env -i PATH="$PATH" "$@" sh "$root/scripts/runner-job-completed.sh" > "$work/completed.out" 2>&1; }
if completed RUNNER_VOLUME="$work" GITHUB_WORKSPACE="$work/ws" && [ -d "$work/ws/target" ]; then
  ok "AC-10 clean-up: a volume outside /Volumes deletes nothing"
else
  not_ok "AC-10 clean-up: a volume outside /Volumes deletes nothing"
fi
if completed RUNNER_VOLUME=/Volumes/GHRunner-test-absent GITHUB_WORKSPACE="$work/ws" && [ -d "$work/ws/target" ]; then
  ok "AC-10 clean-up: a workspace outside the volume is left alone"
else
  not_ok "AC-10 clean-up: a workspace outside the volume is left alone"
fi
if completed RUNNER_VOLUME="/Volumes/GHRunner-test-absent" GITHUB_WORKSPACE="/Volumes/GHRunner-test-absent/../..$work/ws" \
  && [ -d "$work/ws/target" ]; then
  ok "AC-10 clean-up: a workspace that climbs out with .. is left alone"
else
  not_ok "AC-10 clean-up: a workspace that climbs out with .. is left alone"
fi
if completed && [ -d "$work/ws/target" ]; then
  ok "AC-10 clean-up: no variables, nothing deleted, no failure"
else
  not_ok "AC-10 clean-up: no variables, nothing deleted, no failure"
fi
# On a Mac, /Volumes/Macintosh HD is the start-up volume, so real folders can be tried.
mac_hd="/Volumes/Macintosh HD"
if [ -d "$mac_hd$work/ws" ]; then
  # Issue 1065: under the cap the build folders are kept for the next job.
  if completed RUNNER_VOLUME="$mac_hd" GITHUB_WORKSPACE="$mac_hd$work/ws" \
    && [ -d "$work/ws/target/debug" ] && [ -d "$work/ws/spikes/flowbench/target" ] \
    && grep -q 'kept the build folders' "$work/completed.out"; then
    ok "1065 AC-4 clean-up: keeps the job's target folders under the cap"
  else
    not_ok "1065 AC-4 clean-up: keeps the job's target folders under the cap ($(cat "$work/completed.out"))"
  fi
  # A cap the folders pass (0 GB, and anything that is not a number falls back to 30 GB).
  if completed RUNNER_VOLUME="$mac_hd" GITHUB_WORKSPACE="$mac_hd$work/ws" RUNNER_TARGET_CAP_GB=junk \
    && [ -d "$work/ws/target/debug" ]; then
    ok "1065 AC-4 clean-up: a cap that is not a number is the default, not zero"
  else
    not_ok "1065 AC-4 clean-up: a cap that is not a number is the default, not zero"
  fi
  dd if=/dev/zero of="$work/ws/target/debug/blob" bs=1024 count=2048 2> /dev/null
  if completed RUNNER_VOLUME="$mac_hd" GITHUB_WORKSPACE="$mac_hd$work/ws" RUNNER_TARGET_CAP_GB=0 \
    && [ ! -d "$work/ws/target" ] && [ ! -d "$work/ws/spikes/flowbench/target" ] && [ -d "$work/ws/spikes" ]; then
    ok "1065 AC-4 clean-up: past the cap deletes both target folders inside the volume, nothing else"
  else
    not_ok "1065 AC-4 clean-up: past the cap deletes both target folders inside the volume, nothing else ($(cat "$work/completed.out"))"
  fi
fi

# --- Rebuilding this repository's crates on a kept target/ (issue 1065). ----------------------
# A stand-in cargo that names two packages and records what it is asked to clean, run with the
# real jq; a workspace with no target/ yet is skipped.
mkdir -p "$work/own/a/target" "$work/own/b" "$work/fakebin"
cat > "$work/fakebin/cargo" << 'STUB'
#!/bin/sh
case "$1" in
  metadata) printf '{"packages":[{"name":"hyperme-core"},{"name":"hyperme-app"}]}\n' ;;
  clean) shift; printf '%s\n' "$*" >> "$CLEAN_LOG" ;;
esac
STUB
chmod +x "$work/fakebin/cargo"
if (cd "$work/own" && CARGO="$work/fakebin/cargo" CLEAN_LOG="$work/clean.log" \
  sh "$root/scripts/runner-clean-own-crates.sh" a b > "$work/own.out" 2>&1) \
  && [ "$(cat "$work/clean.log")" = "--locked -p hyperme-core -p hyperme-app" ]; then
  ok "1065 AC-3 cleans exactly this repository's crates, once, --locked, and skips a workspace never built"
else
  not_ok "1065 AC-3 cleans exactly this repository's crates, once, and skips a workspace never built ($(cat "$work/own.out" "$work/clean.log" 2> /dev/null))"
fi
if (cd "$work/own" && sh "$root/scripts/runner-clean-own-crates.sh" > /dev/null 2>&1); then
  not_ok "1065 AC-3 no workspace named is an error"
else
  ok "1065 AC-3 no workspace named is an error"
fi
# The workflow: the owner's Mac keeps target/, GitHub's Macs still clean (issue 1065).
job=$(awk '/^  rust-macos:/{on=1} on&&/^  [a-z-]+:$/&&!/rust-macos/{exit} on' "$root/.github/workflows/ci.yml")
for want in "clean: \${{ runner.environment == 'github-hosted' }}" \
  "git clean -ffdx -e /target/ -e /spikes/flowbench/target/" \
  "rm -rf target/rig-reports target/nextest spikes/flowbench/target/nextest" \
  "sh scripts/runner-clean-own-crates.sh . spikes/flowbench"; do
  if printf '%s\n' "$job" | grep -qF -- "$want"; then ok "1065 AC-3 rust-macos has '$want'"; else not_ok "1065 AC-3 rust-macos has '$want'"; fi
done
if [ "$(printf '%s\n' "$job" | grep -c "if: runner.environment != 'github-hosted'")" -eq 2 ]; then
  ok "1065 AC-3 both kept-build steps run only off GitHub's Macs"
else
  not_ok "1065 AC-3 both kept-build steps run only off GitHub's Macs"
fi

# --- The setup script. -----------------------------------------------------------------------
# A stand-in sudo that only records being called: the script must never call it.
mkdir -p "$work/bin"
printf '#!/bin/sh\necho called >> "%s/sudo-called"\n' "$work" > "$work/bin/sudo"
chmod +x "$work/bin/sudo"
setup() { PATH="$work/bin:$PATH" sh "$root/scripts/runner-setup.sh" "$@"; }

out1=$(setup sudo-1)
for want in "addVolume" "-quota 60g" "sysadminctl -addUser ghrunner" "IsHidden 1" "chmod 700 /Users/" \
  "xcodebuild -license accept" "sh /tmp/runner-setup.sh runner"; do
  if printf '%s\n' "$out1" | grep -qF -- "$want"; then ok "AC-10 sudo-1 prints '$want'"; else not_ok "AC-10 sudo-1 prints '$want'"; fi
done
if printf '%s\n' "$out1" | grep -q -- '-admin'; then not_ok "AC-10 the user is not an administrator"; else ok "AC-10 the user is not an administrator"; fi

out2=$(setup sudo-2 --out "$work/files")
plist="$work/files/com.hyperme.actions-runner.plist"
for want in "<key>UserName</key><string>ghrunner</string>" "<key>Nice</key><integer>10</integer>" \
  "<key>ProcessType</key><string>Standard</string>" \
  "/Users/ghrunner/actions-runner/run.sh"; do
  if grep -qF -- "$want" "$plist"; then ok "AC-10 the LaunchDaemon has $want"; else not_ok "AC-10 the LaunchDaemon has $want"; fi
done
# Issue 1065: Background throttled the timers and the disk, and the timed tests failed under it.
for unwanted in Background LowPriorityIO LowPriorityBackgroundIO; do
  if grep -qF -- "$unwanted" "$plist"; then
    not_ok "1065 AC-1 the LaunchDaemon has no $unwanted"
  else
    ok "1065 AC-1 the LaunchDaemon has no $unwanted"
  fi
done
if command -v plutil > /dev/null 2>&1; then
  if plutil -lint "$plist" > /dev/null; then ok "AC-10 the LaunchDaemon is a valid plist"; else not_ok "AC-10 the LaunchDaemon is a valid plist"; fi
fi
for want in CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_HOME=/Volumes/GHRunner/cargo \
  RUNNER_VOLUME=/Volumes/GHRunner ACTIONS_RUNNER_HOOK_JOB_STARTED=/usr/local/libexec/hyperme-runner/job-started.sh \
  ACTIONS_RUNNER_HOOK_JOB_COMPLETED=/usr/local/libexec/hyperme-runner/job-completed.sh; do
  if grep -qxF -- "$want" "$work/files/.env"; then ok "AC-10 .env has $want"; else not_ok "AC-10 .env has $want"; fi
done
# Issue 1065: the install tests count only the per-user temporary folder and /tmp as test places.
if grep -q '^TMPDIR=' "$work/files/.env"; then
  not_ok "1065 AC-2 .env leaves TMPDIR to macOS"
else
  ok "1065 AC-2 .env leaves TMPDIR to macOS"
fi
for want in "install -o root -g wheel -m 755" "/runner-job-started.sh" "-m 644 \"$work/files/.env\" /Users/ghrunner/actions-runner/.env" \
  "/Library/LaunchDaemons/com.hyperme.actions-runner.plist" "launchctl bootstrap system" \
  "sudo chflags uchg /Users/ghrunner/actions-runner/.env /Users/ghrunner/actions-runner/.path"; do
  if printf '%s\n' "$out2" | grep -qF -- "$want"; then ok "AC-10 sudo-2 prints '$want'"; else not_ok "AC-10 sudo-2 prints '$want'"; fi
done

# The runner step, against a stand-in archive whose config.sh records its arguments.
mkdir -p "$work/pkg" "$work/vol" "$work/home"
printf '#!/bin/sh\nprintf "%%s\\n" "$@" > "%s/config-args"\n' "$work" > "$work/pkg/config.sh"
chmod +x "$work/pkg/config.sh"
tar -czf "$work/runner.tar.gz" -C "$work/pkg" config.sh
if RUNNER_ARCHIVE="$work/runner.tar.gz" VOLUME="$work/vol" RUNNER_HOME="$work/home" setup runner > /dev/null 2>&1 \
  && [ -x "$work/home/config.sh" ] && [ -d "$work/vol/work" ] && [ -d "$work/vol/cargo" ] && [ ! -f "$work/config-args" ]; then
  ok "AC-10 runner: unpacks and makes its folders, registers nothing without a token"
else
  not_ok "AC-10 runner: unpacks and makes its folders, registers nothing without a token"
fi
if REG_TOKEN=reg-123 RUNNER_ARCHIVE="$work/runner.tar.gz" VOLUME="$work/vol" RUNNER_HOME="$work/home" setup runner > /dev/null 2>&1 \
  && grep -qx -- hyperme-mac "$work/config-args" && grep -qx -- "$work/vol/work" "$work/config-args" \
  && grep -qx -- https://github.com/AndresHG/HyperMe "$work/config-args"; then
  ok "AC-10 runner: registers with the label hyperme-mac and its work folder on the volume"
else
  not_ok "AC-10 runner: registers with the label hyperme-mac and its work folder on the volume"
fi
if RUNNER_ARCHIVE="$work/runner.tar.gz" VOLUME="$work/absent" RUNNER_HOME="$work/home" setup runner > /dev/null 2>&1; then
  not_ok "AC-10 runner: refuses when the volume is not there"
else
  ok "AC-10 runner: refuses when the volume is not there"
fi

if [ -f "$work/sudo-called" ]; then not_ok "AC-10 the setup script never runs sudo"; else ok "AC-10 the setup script never runs sudo"; fi

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
