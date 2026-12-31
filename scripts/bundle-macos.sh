#!/bin/sh
# Builds HyperMe.app from the release binary and installs it in ~/Applications, so HyperMe has
# its own rows in System Settings > Privacy & Security instead of borrowing the terminal's.
#
#   scripts/bundle-macos.sh [--dest DIR] [--no-build] [--identity NAME] [--register-scheme]
#                           [--print-plist] [--dev] [--binary FILE]
#
# Signs with the local identity scripts/signing.sh picks, best first: HYPERME_LOCAL_IDENTITY,
# then "Apple Development: ..." (its Team ID gives the app a stable keychain partition, so the
# keychain stops asking for your password after every rebuild; docs/RELEASING.md), then
# "HyperMe Local Signing" (permission grants survive rebuilds, but with no Team ID the keychain
# asks after each rebuild), then ad-hoc (macOS asks for the permissions again after every
# rebuild). Local use only: not notarised.
#
# --identity signs with that identity instead, with the hardened runtime, a secure timestamp
# and app/src-tauri/entitlements.plist, as notarisation needs. scripts/release-macos.sh passes
# the Developer ID Application identity here (docs/RELEASING.md).
#
# The hyperme:// URL scheme (#140) is declared only in the installed app (the default
# ~/Applications) or when --register-scheme asks, as scripts/release-macos.sh does. A test copy
# built with --dest elsewhere leaves it out, so Launch Services never sends the owner's
# hyperme:// links to that copy. --print-plist prints the Info.plist and stops, for the tests.
#
# --dev builds the test copy as an application of its own (#841): "HyperMe Dev.app" in the
# folder --dest names, with the identifier org.hyperme.HyperMe.dev and the name "HyperMe Dev",
# signed by the same local rules. macOS gives it permission rows of its own; the app treats it as
# a test copy wherever it runs (app/src-tauri/src/install.rs). It needs --dest, and refuses
# ~/Applications, /Applications, --register-scheme and --identity, so it can never stand in for
# the installed app. --binary bundles FILE instead of building target/release/hyperme.
set -eu

dest="$HOME/Applications"
build=1
release_identity=""
register_scheme=0
print_plist=0
dev=0
dest_given=0
binary=target/release/hyperme
binary_given=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dest) dest="$2"; dest_given=1; shift 2 ;;
    --no-build) build=0; shift ;;
    --identity) release_identity="$2"; shift 2 ;;
    --register-scheme) register_scheme=1; shift ;;
    --print-plist) print_plist=1; build=0; shift ;;
    --dev) dev=1; shift ;;
    --binary) binary="$2"; binary_given=1; build=0; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

# Splits the folder $1, which may not exist yet, into its nearest existing folder ($_dir, links
# and ".." resolved) and the rest as written ($_rest). Walked from the end: a link whose target
# does not exist yet is followed, so a link to a missing ~/Applications still leads there; each
# ".." cancels the name before it, as mkdir -p then the kernel would, and those left over climb
# from the existing folder. When that climb leads back above names that exist (a link's target
# "missing/../../x"), it splits again, until the rest starts with a name that does not exist.
split_dir() {
  _hops=0
  _split_once "$1"
  while [ -n "$_rest" ] && [ "$_hops" -lt 40 ]; do
    _first=${_rest#/}
    _first=${_first%%/*}
    [ -d "$_dir/$_first" ] || [ -L "$_dir/$_first" ] || break
    _hops=$((_hops + 1))
    _split_once "$_dir$_rest"
  done
}

_split_once() {
  _rest=""
  _dir=$1
  _ups=0
  while [ ! -d "$_dir" ]; do
    if [ -L "$_dir" ] && [ "$_hops" -lt 40 ]; then
      _hops=$((_hops + 1))
      _to=$(readlink "$_dir")
      case "$_to" in /*) _dir=$_to ;; *) _dir="$(dirname "$_dir")/$_to" ;; esac
      continue
    fi
    _name=$(basename "$_dir")
    _dir=$(dirname "$_dir")
    case "$_name" in
      .) ;;
      ..) _ups=$((_ups + 1)) ;;
      *) if [ "$_ups" -gt 0 ]; then _ups=$((_ups - 1)); else _rest="/$_name$_rest"; fi ;;
    esac
  done
  # A folder it cannot open (#846) is refused here, never walked from an empty path.
  _seen=$_dir
  _dir=$(CDPATH='' cd -- "$_seen" 2>/dev/null && pwd -P) || cannot_open "$_seen"
  while [ "$_ups" -gt 0 ]; do
    _ups=$((_ups - 1))
    _dir=$(CDPATH='' cd -- "$_dir/.." 2>/dev/null && pwd -P) || cannot_open "$_dir/.."
  done
}

# The folder $1, above --dest, cannot be opened: refused with exit 2 (#846). Inside a command
# substitution this ends only that subshell, so its caller passes the status on (`in_applications`
# below); `inside` also stops its walks on an empty path or ".".
cannot_open() {
  echo "bundle-macos.sh: cannot open $1; give a --dest under a folder you can open" >&2
  exit 2
}

# A folder's identity: its device and inode, the same for every spelling of it (a link, "//",
# /Volumes/<startup disk>, the /System/Volumes/Data firmlink, another case). -L: the folder a
# link leads to, never the link (split_dir already gives real paths; this is the second layer).
folder_id() { stat -L -c %d:%i "$1" 2>/dev/null || stat -L -f %d:%i "$1"; }
lower() { printf '%s\n' "$1" | tr '[:upper:]' '[:lower:]'; }

# The key of folder $1: the identity of its nearest existing folder, then the rest in lower case
# (APFS ignores case), so a folder that does not exist yet still has one key for all spellings.
folder_key() {
  split_dir "$1"
  printf '%s%s\n' "$(folder_id "$_dir")" "$(lower "$_rest")"
}

# Whether folder $1 is folder $2 or inside it, by key: each folder above $1, existing or not to be.
inside() {
  # A folder above $2 it cannot open has already been said; this ends the caller's subshell too.
  _want=$(folder_key "$2") || exit 2
  split_dir "$1"
  _id=$(folder_id "$_dir")
  _path=$(lower "$_rest")
  while :; do
    [ "$_id$_path" = "$_want" ] && return 0
    [ -z "$_path" ] && break
    _path=$(dirname "$_path")
    [ "$_path" = / ] && _path=""
  done
  # The folders above it ($_dir itself was the first key above).
  above_is "$_dir" "$_want"
}

# Whether a folder above $1 ($1 itself left out), walked up with dirname, has the identity $2.
# Stops at the root, and at "." and "", where dirname stops moving (#846, T-1 AC-10), so a
# folder that could not be resolved is never walked forever.
above_is() {
  _up=$1
  while :; do
    case "$_up" in / | // | . | "") return 1 ;; esac
    _up=$(dirname "$_up")
    [ "$(folder_id "$_up")" = "$2" ] && return 0
  done
}

# The user's home folder from the user database, not $HOME, which a session may have changed.
user_home() {
  dscl . -read "/Users/$(id -un)" NFSHomeDirectory 2>/dev/null | sed -n 's/^NFSHomeDirectory: //p' ||
    true
  getent passwd "$(id -un)" 2>/dev/null | cut -d: -f6 || true
}

# Whether $1 is in ~/Applications (by $HOME or by the user database) or /Applications; prints
# which. One folder per line, so a home folder with spaces stays whole.
in_applications() {
  _list=$(printf '%s/Applications\n/Applications\n' "$HOME"; user_home | sed 's|$|/Applications|')
  _ifs=$IFS
  IFS='
'
  set -f
  for _apps in $_list; do
    IFS=$_ifs
    if inside "$1" "$_apps"; then
      set +f
      echo "$_apps"
      return 0
    fi
  done
  set +f
  IFS=$_ifs
  return 1
}

if [ "$dev" = 1 ]; then
  refuse() { echo "--dev: $1" >&2; exit 2; }
  [ "$dest_given" = 1 ] || refuse "give --dest DIR, a scratch folder (never ~/Applications)"
  [ "$register_scheme" = 0 ] || refuse "the dev app never declares hyperme:// (no --register-scheme)"
  [ -z "$release_identity" ] || refuse "the dev app is never a release (no --identity)"
fi
# The dev app and a given binary are test bundles: never into either Applications folder, where
# they could stand in for or replace the installed app. A relative --dest is taken from the
# caller's folder, and one with ".." is refused outright.
if [ "$dev" = 1 ] || { [ "$binary_given" = 1 ] && [ "$print_plist" = 0 ]; }; then
  mode=--dev
  [ "$dev" = 1 ] || mode=--binary
  case "/$dest/" in */../*) echo "$mode: give --dest without \"..\"" >&2; exit 2 ;; esac
  case "$dest" in /*) ;; *) dest="$PWD/$dest" ;; esac
  # 0: in an Applications folder; 1: not; anything else: a folder above --dest could not be
  # opened, already said (#846).
  found=0
  apps=$(in_applications "$dest") || found=$?
  case "$found" in
    0)
      echo "$mode: $dest is in $apps; build test bundles into a scratch folder" >&2
      exit 2
      ;;
    1) ;;
    *) exit 2 ;;
  esac
fi

case "$dest" in
  "$HOME/Applications" | "$HOME/Applications/") register_scheme=1 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
# shellcheck source=scripts/signing.sh
. scripts/signing.sh
# custom-protocol: the app serves its embedded pages, not the Vite server of `tauri dev`.
[ "$build" = 1 ] && cargo build --release -p hyperme-app --features custom-protocol
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The update test (T-8) stamps a pull request's candidate above the workspace's version, which
# is also the newest release's, so the update it tests starts from that release.
version=${HYPERME_BUNDLE_VERSION:-$version}
# The commit the app is built from, with "-dirty" when the tree has changes, so the installed app
# can always be traced: defaults read ~/Applications/HyperMe.app/Contents/Info HyperMeGitCommit
commit=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
[ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] && commit="$commit-dirty"

name=HyperMe
identifier=org.hyperme.HyperMe
if [ "$dev" = 1 ]; then
  name="HyperMe Dev"
  identifier=org.hyperme.HyperMe.dev
fi

url_types=""
if [ "$register_scheme" = 1 ]; then
  url_types='  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>org.hyperme.HyperMe</string>
      <key>CFBundleURLSchemes</key><array><string>hyperme</string></array>
    </dict>
  </array>
'
fi
info_plist() {
  cat <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>$identifier</string>
  <key>CFBundleExecutable</key><string>hyperme</string>
  <key>CFBundleIconFile</key><string>HyperMe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
$url_types  <key>HyperMeGitCommit</key><string>$commit</string>
  <key>LSMinimumSystemVersion</key><string>14.2</string>
  <!-- A menu-bar app: no Dock icon (spec R-22). -->
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>HyperMe listens while you dictate, and in a meeting only after you say yes.</string>
  <key>NSAudioCaptureUsageDescription</key><string>HyperMe records the sound of a meeting only after you say yes, and that sound stays on this Mac.</string>
</dict>
</plist>
PLIST
}
if [ "$print_plist" = 1 ]; then
  info_plist
  exit 0
fi

app="$dest/$name.app"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
bundle="$stage/$name.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/hyperme"

# The icon, from the app's PNG, with macOS's own tools.
set_dir="$stage/HyperMe.iconset"
mkdir -p "$set_dir"
for size in 16 32 128 256 512; do
  sips -z $size $size app/src-tauri/icons/icon.png --out "$set_dir/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  [ $double -le 512 ] && sips -z $double $double app/src-tauri/icons/icon.png --out "$set_dir/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$set_dir" -o "$bundle/Contents/Resources/HyperMe.icns"

info_plist > "$bundle/Contents/Info.plist"


local_identity=$(local_signing_identity)
if [ -n "$release_identity" ]; then
  codesign --force --sign "$release_identity" --identifier "$identifier" \
    --options runtime --timestamp --entitlements app/src-tauri/entitlements.plist "$bundle"
  signed="with \"$release_identity\" (hardened runtime)"
elif [ -n "$local_identity" ]; then
  codesign --force --sign "$local_identity" --identifier "$identifier" "$bundle"
  signed="with \"$local_identity\""
  [ "$local_identity" = "HyperMe Local Signing" ] && signed="$signed (grants survive rebuilds)"
else
  codesign --force --sign - --identifier "$identifier" "$bundle"
  signed="ad-hoc (run scripts/create-signing-identity.sh once so grants survive rebuilds)"
fi
codesign --verify --strict "$bundle"
# The keychain lets a build read HyperMe's keys without a password prompt only if the build's
# partition is already on each key's list. A Team ID gives every build the same partition
# ("teamid:..."); without one it is "cdhash:...", new with every build (docs/RELEASING.md).
team=$(team_id "$bundle")
case "$team" in
  "") keychain_note="no Team ID: the keychain will ask for your password once per key after this rebuild" ;;
  *) keychain_note="Team ID $team: keychain keys stay readable across rebuilds" ;;
esac

mkdir -p "$dest"
if pgrep -f "$app/Contents/MacOS/hyperme" >/dev/null; then
  echo "Quit $name first (menu-bar icon > Quit $name)." >&2
  exit 1
fi
rm -rf "$app"
mv "$bundle" "$app"
echo "Installed $app (commit $commit), signed $signed; $keychain_note."
echo "Start it with: open \"$app\""
if [ "$dev" = 1 ]; then
  echo "It listens to no global key; to test the keys: open --env HYPERME_DEV_KEYS=1 \"$app\""
fi
