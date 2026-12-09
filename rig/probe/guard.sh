# shellcheck shell=sh
# Spec 671, slice 5: the one guard of the probe's scripts, sourced by run-permissions.sh and
# run-driver.sh. What sits behind it writes TCC.db, restarts the audio daemon, installs Homebrew
# casks and changes the keychain search list, so on a person's Mac it must refuse even when
# someone exports the two GitHub variables. Two independent checks:
#   1. the variables: GITHUB_ACTIONS=true and RUNNER_ENVIRONMENT=github-hosted;
#   2. the machine: the login user is `runner` (read from the system, not the environment) and
#      ImageOS names a macOS runner image (macos26 on the probe's runner).
# The Swift and Rust probes repeat both checks in their own language.

# rig_hosted_check USER: 0 when USER and the environment are a GitHub-hosted macOS runner's.
# Takes the user as an argument so its test can pass another one; the guard passes `id -un`.
rig_hosted_check() {
  [ "${GITHUB_ACTIONS:-}" = "true" ] || return 1
  [ "${RUNNER_ENVIRONMENT:-}" = "github-hosted" ] || return 1
  [ "$1" = "runner" ] || return 1
  case "${ImageOS:-}" in
    macos*) return 0 ;;
    *) return 1 ;;
  esac
}

# rig_hosted_guard NAME: exits 2, loudly, unless this is a GitHub-hosted macOS runner.
rig_hosted_guard() {
  if ! rig_hosted_check "$(id -un)"; then
    echo "REFUSED: $1 runs only on a GitHub-hosted macOS runner (GITHUB_ACTIONS=true, RUNNER_ENVIRONMENT=github-hosted, user runner, ImageOS macos*); this machine is not one" >&2
    exit 2
  fi
}
