#!/bin/sh
# Sets up the self-hosted runner on the owner's Mac (issue 1058; docs/RUNNER.md is the guide).
# It never runs sudo and never creates a user or a token: the steps that need them are printed
# for the owner to run himself. Three steps, in this order:
#
#   sh scripts/runner-setup.sh sudo-1
#       Prints the owner's first sudo commands: the runner's APFS volume (60 GB quota), the
#       standard user `ghrunner`, his own home folder closed to others, the Xcode licence.
#
#   REG_TOKEN=<registration token> sh /tmp/runner-setup.sh runner      (as ghrunner)
#       Downloads the newest runner for macOS arm64, checks its SHA-256 against the release's
#       notes, unpacks it in /Users/ghrunner/actions-runner and registers it for this repository
#       with the label hyperme-mac and its work folder on the volume. No sudo.
#
#   sh scripts/runner-setup.sh sudo-2 [--out <folder>]
#       Writes the LaunchDaemon, the runner's .env and .path into a folder of the owner's (a new
#       temporary one unless --out names one), then prints the sudo commands that install them
#       and the two hooks, owned by root, and start the runner.
#
# Variables for tests: RUNNER_HOME (default /Users/ghrunner/actions-runner), VOLUME (default
# /Volumes/GHRunner), RUNNER_ARCHIVE (a runner .tar.gz to use instead of downloading one),
# CURL (the curl command).
set -eu

repo_url=https://github.com/AndresHG/HyperMe
user=ghrunner
label=hyperme-mac
quota=60g
runner_home=${RUNNER_HOME:-/Users/$user/actions-runner}
volume=${VOLUME:-/Volumes/GHRunner}
hooks=/usr/local/libexec/hyperme-runner
plist_name=com.hyperme.actions-runner
checkout=$(cd "$(dirname "$0")/.." && pwd -P)

usage() {
  sed -n '2,25p' "$0" >&2
  exit 2
}

# The owner's first sudo commands. Printed, never run.
sudo_1() {
  cat << EOF
# Run these yourself, in Terminal, one at a time (each asks for your password).

# 1. The runner's own APFS volume, at most $quota, in the same container as macOS.
sudo diskutil apfs addVolume "\$(diskutil info -plist / | plutil -extract APFSContainerReference raw -)" APFS GHRunner -quota $quota
sudo diskutil enableOwnership $volume

# 2. A standard user (not an administrator) for the runner, hidden from the login window.
#    sysadminctl asks for a password for it: make one up and keep it in your password manager.
sudo sysadminctl -addUser $user -fullName "GitHub runner" -password -
sudo createhomedir -c -u $user > /dev/null
sudo dscl . create /Users/$user IsHidden 1

# 3. The volume belongs to that user alone.
sudo chown $user:staff $volume
sudo chmod 700 $volume

# 4. Your own home folder closed to other users, so jobs running as $user cannot read it.
sudo chmod 700 /Users/$(id -un)

# 5. The Xcode licence and its first-launch setup, for every user (swift test needs both).
sudo xcodebuild -license accept
sudo xcodebuild -runFirstLaunch

# Then copy this script where $user can read it, and run step 2 as that user:
cp "$checkout/scripts/runner-setup.sh" /tmp/runner-setup.sh
sudo -u $user -i env REG_TOKEN=<the registration token> sh /tmp/runner-setup.sh runner
EOF
}

# As ghrunner: the runner itself. No sudo.
runner() {
  [ "$(uname -s)" = Darwin ] || [ -n "${RUNNER_ARCHIVE:-}" ] || { echo "runner-setup: macOS only" >&2; exit 1; }
  [ -d "$volume" ] || { echo "runner-setup: $volume is not there; run the commands of 'sudo-1' first" >&2; exit 1; }
  for d in work cargo rustup npm tmp cache; do mkdir -p "$volume/$d"; done
  mkdir -p "$runner_home"
  if [ -n "${RUNNER_ARCHIVE:-}" ]; then
    archive=$RUNNER_ARCHIVE
  else
    curl=${CURL:-curl}
    release=$("$curl" -fsSL https://api.github.com/repos/actions/runner/releases/latest)
    version=$(printf '%s' "$release" | /usr/bin/jq -r '.tag_name' | sed 's/^v//')
    case "$version" in "" | *[!0-9.]*) echo "runner-setup: no runner version in the release ('$version')" >&2; exit 1 ;; esac
    # The release notes carry each archive's SHA-256 between these markers.
    want=$(printf '%s' "$release" | /usr/bin/jq -r '.body' \
      | sed -n 's/.*<!-- BEGIN SHA osx-arm64 -->\([0-9a-f]\{64\}\)<!-- END SHA osx-arm64 -->.*/\1/p' | head -1)
    [ -n "$want" ] || { echo "runner-setup: the release notes give no SHA-256 for osx-arm64" >&2; exit 1; }
    archive="$volume/tmp/actions-runner-osx-arm64-$version.tar.gz"
    "$curl" -fsSL -o "$archive" \
      "https://github.com/actions/runner/releases/download/v$version/actions-runner-osx-arm64-$version.tar.gz"
    got=$(shasum -a 256 "$archive" | cut -d' ' -f1)
    [ "$got" = "$want" ] || { echo "runner-setup: SHA-256 $got is not the release's $want" >&2; rm -f "$archive"; exit 1; }
  fi
  tar -xzf "$archive" -C "$runner_home"
  if [ -z "${REG_TOKEN:-}" ]; then
    echo "runner-setup: unpacked in $runner_home. Set REG_TOKEN and run this again to register it." >&2
    exit 0
  fi
  (cd "$runner_home" && ./config.sh --unattended --replace --url "$repo_url" --token "$REG_TOKEN" \
    --name "$(scutil --get LocalHostName 2> /dev/null || hostname -s)-$label" --labels "$label" \
    --work "$volume/work")
  echo "runner-setup: registered. Now run 'sh scripts/runner-setup.sh sudo-2' as yourself."
}

# The files the owner installs with sudo, written into a folder of his, then the commands.
sudo_2() {
  out=${1:-$(mktemp -d)}
  mkdir -p "$out"
  cat > "$out/$plist_name.plist" << EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$plist_name</string>
  <key>ProgramArguments</key><array><string>$runner_home/run.sh</string></array>
  <key>WorkingDirectory</key><string>$runner_home</string>
  <key>UserName</key><string>$user</string>
  <key>GroupName</key><string>staff</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>30</integer>
  <key>Nice</key><integer>10</integer>
  <key>ProcessType</key><string>Background</string>
  <key>LowPriorityIO</key><true/>
  <key>LowPriorityBackgroundIO</key><true/>
  <key>EnvironmentVariables</key>
  <dict>
    <key>HOME</key><string>/Users/$user</string>
  </dict>
  <key>StandardOutPath</key><string>$runner_home/_diag/launchd.log</string>
  <key>StandardErrorPath</key><string>$runner_home/_diag/launchd.log</string>
</dict>
</plist>
EOF
  cat > "$out/.env" << EOF
LANG=en_US.UTF-8
CARGO_BUILD_JOBS=4
CARGO_INCREMENTAL=0
CARGO_HOME=$volume/cargo
RUSTUP_HOME=$volume/rustup
npm_config_cache=$volume/npm
TMPDIR=$volume/tmp
XDG_CACHE_HOME=$volume/cache
CLANG_MODULE_CACHE_PATH=$volume/cache/clang
RUNNER_VOLUME=$volume
ACTIONS_RUNNER_HOOK_JOB_STARTED=$hooks/job-started.sh
ACTIONS_RUNNER_HOOK_JOB_COMPLETED=$hooks/job-completed.sh
EOF
  printf '%s\n' "$volume/cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" > "$out/.path"
  cat << EOF
# Run these yourself, in Terminal. The files they install are in $out:
# the LaunchDaemon, the runner's .env (its limits, its folders on the volume, and the two hooks)
# and its .path. Read them first if you like.

# 1. The two hooks, owned by root, where $user cannot change them. The first refuses any job but
#    rust-macos and swift-macos of this repository, and any fork's pull request.
sudo mkdir -p $hooks
sudo install -o root -g wheel -m 755 "$checkout/scripts/runner-job-started.sh" $hooks/job-started.sh
sudo install -o root -g wheel -m 755 "$checkout/scripts/runner-job-completed.sh" $hooks/job-completed.sh

# 2. The runner's .env and .path, owned by root and locked (uchg): $user owns the folder they sit
#    in, and could otherwise rename or delete them and so take the hooks away. To change them later
#    (or to register the runner again), unlock first: sudo chflags nouchg $runner_home/.env $runner_home/.path
sudo install -o root -g wheel -m 644 "$out/.env" $runner_home/.env
sudo install -o root -g wheel -m 644 "$out/.path" $runner_home/.path
sudo chflags uchg $runner_home/.env $runner_home/.path

# 3. The LaunchDaemon: starts the runner at boot as $user, at low priority, and again if it stops.
sudo install -o root -g wheel -m 644 "$out/$plist_name.plist" /Library/LaunchDaemons/$plist_name.plist
sudo launchctl bootstrap system /Library/LaunchDaemons/$plist_name.plist

# To stop it:   sudo launchctl bootout system/$plist_name
# To start it:  sudo launchctl bootstrap system /Library/LaunchDaemons/$plist_name.plist
EOF
}

case "${1:-}" in
  sudo-1) sudo_1 ;;
  runner) runner ;;
  sudo-2)
    if [ "${2:-}" = --out ]; then sudo_2 "${3:?--out needs a folder}"; else sudo_2; fi
    ;;
  *) usage ;;
esac
