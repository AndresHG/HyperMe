#!/bin/sh
# Builds HyperMe.app from the release binary and installs it in ~/Applications, so HyperMe has
# its own rows in System Settings > Privacy & Security instead of borrowing the terminal's.
#
#   scripts/bundle-macos.sh [--dest DIR] [--no-build] [--identity NAME] [--register-scheme]
#                           [--print-plist]
#
# Signs with the first identity it finds, best first:
#   1. "Apple Development: ..." (free, from your Apple ID in Xcode > Settings > Accounts >
#      Manage Certificates). Its Team ID gives the app a stable keychain partition, so the
#      keychain stops asking for your password after every rebuild (docs/RELEASING.md).
#   2. "HyperMe Local Signing" (scripts/create-signing-identity.sh): permission grants survive
#      rebuilds, but with no Team ID the keychain asks once per key after each rebuild.
#   3. Ad-hoc: macOS asks for the permissions again after every rebuild.
# HYPERME_LOCAL_IDENTITY names an identity to use instead. Local use only: not notarised.
#
# --identity signs with that identity instead, with the hardened runtime, a secure timestamp
# and app/src-tauri/entitlements.plist, as notarisation needs. scripts/release-macos.sh passes
# the Developer ID Application identity here (docs/RELEASING.md).
#
# The hyperme:// URL scheme (#140) is declared only in the installed app (the default
# ~/Applications) or when --register-scheme asks, as scripts/release-macos.sh does. A test copy
# built with --dest elsewhere leaves it out, so Launch Services never sends the owner's
# hyperme:// links to that copy. --print-plist prints the Info.plist and stops, for the tests.
set -eu

dest="$HOME/Applications"
build=1
release_identity=""
register_scheme=0
print_plist=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dest) dest="$2"; shift 2 ;;
    --no-build) build=0; shift ;;
    --identity) release_identity="$2"; shift 2 ;;
    --register-scheme) register_scheme=1; shift ;;
    --print-plist) print_plist=1; build=0; shift ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

case "$dest" in
  "$HOME/Applications" | "$HOME/Applications/") register_scheme=1 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
# custom-protocol: the app serves its embedded pages, not the Vite server of `tauri dev`.
[ "$build" = 1 ] && cargo build --release -p hyperme-app --features custom-protocol
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The commit the app is built from, with "-dirty" when the tree has changes, so the installed app
# can always be traced: defaults read ~/Applications/HyperMe.app/Contents/Info HyperMeGitCommit
commit=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
[ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] && commit="$commit-dirty"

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
  <key>CFBundleName</key><string>HyperMe</string>
  <key>CFBundleDisplayName</key><string>HyperMe</string>
  <key>CFBundleIdentifier</key><string>org.hyperme.HyperMe</string>
  <key>CFBundleExecutable</key><string>hyperme</string>
  <key>CFBundleIconFile</key><string>HyperMe</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
$url_types  <key>HyperMeGitCommit</key><string>$commit</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <!-- A menu-bar app: no Dock icon (spec R-22). -->
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>HyperMe listens while you hold the dictation key, and only then.</string>
</dict>
</plist>
PLIST
}
if [ "$print_plist" = 1 ]; then
  info_plist
  exit 0
fi

app="$dest/HyperMe.app"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
bundle="$stage/HyperMe.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp target/release/hyperme "$bundle/Contents/MacOS/hyperme"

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


identity="HyperMe Local Signing"
# The one Apple Development identity, if there is exactly one (several: set HYPERME_LOCAL_IDENTITY).
apple_dev=$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p')
[ "$(printf '%s' "$apple_dev" | grep -c .)" = 1 ] || apple_dev=""
local_identity="${HYPERME_LOCAL_IDENTITY:-$apple_dev}"
if [ -n "$release_identity" ]; then
  codesign --force --sign "$release_identity" --identifier org.hyperme.HyperMe \
    --options runtime --timestamp --entitlements app/src-tauri/entitlements.plist "$bundle"
  signed="with \"$release_identity\" (hardened runtime)"
elif [ -n "$local_identity" ]; then
  codesign --force --sign "$local_identity" --identifier org.hyperme.HyperMe "$bundle"
  signed="with \"$local_identity\""
elif security find-identity -v -p codesigning | grep -q "\"$identity\""; then
  codesign --force --sign "$identity" --identifier org.hyperme.HyperMe "$bundle"
  signed="with \"$identity\" (grants survive rebuilds)"
else
  codesign --force --sign - --identifier org.hyperme.HyperMe "$bundle"
  signed="ad-hoc (run scripts/create-signing-identity.sh once so grants survive rebuilds)"
fi
codesign --verify --strict "$bundle"
# The keychain lets a build read HyperMe's keys without a password prompt only if the build's
# partition is already on each key's list. A Team ID gives every build the same partition
# ("teamid:..."); without one it is "cdhash:...", new with every build (docs/RELEASING.md).
team=$(codesign -dv "$bundle" 2>&1 | sed -n 's/^TeamIdentifier=//p')
case "$team" in
  ""|"not set") keychain_note="no Team ID: the keychain will ask for your password once per key after this rebuild" ;;
  *) keychain_note="Team ID $team: keychain keys stay readable across rebuilds" ;;
esac

mkdir -p "$dest"
if pgrep -f "$app/Contents/MacOS/hyperme" >/dev/null; then
  echo "Quit HyperMe first (menu-bar icon > Quit HyperMe)." >&2
  exit 1
fi
rm -rf "$app"
mv "$bundle" "$app"
echo "Installed $app (commit $commit), signed $signed; $keychain_note."
echo "Start it with: open \"$app\""
