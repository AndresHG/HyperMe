# shellcheck shell=sh
# Sourced, not run: the local signing identity, shared by scripts/bundle-macos.sh and the
# measuring scripts (scripts/gate-391.sh, scripts/hyper-spike.sh), so every local build is
# signed the same way.
#
# A build without a Team ID reads the keychain under a partition named by its own code hash,
# new with every build, so macOS asks for the login password before it reads HyperMe's keys.
# Only a Team ID stops that; an ACL or "Always Allow" cannot (docs/RELEASING.md).

# The local signing identity, best first; nothing when there is none (sign ad hoc):
#   1. HYPERME_LOCAL_IDENTITY, when set.
#   2. The one "Apple Development: ..." identity (free, from an Apple ID in Xcode > Settings >
#      Accounts > Manage Certificates). Its Team ID gives every build the same keychain
#      partition. Several: set HYPERME_LOCAL_IDENTITY.
#   3. "HyperMe Local Signing" (scripts/create-signing-identity.sh): permission grants survive
#      rebuilds, but with no Team ID the keychain still asks after each rebuild.
local_signing_identity() {
  if [ -n "${HYPERME_LOCAL_IDENTITY-}" ]; then
    echo "$HYPERME_LOCAL_IDENTITY"
    return
  fi
  # No keychain search list (an ssh session) is no identity, never a silent exit under set -e.
  _sign_identities=$(security find-identity -v -p codesigning 2>/dev/null) || _sign_identities=""
  _sign_apple_dev=$(printf '%s\n' "$_sign_identities" |
    sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p')
  if [ "$(printf '%s' "$_sign_apple_dev" | grep -c .)" = 1 ]; then
    echo "$_sign_apple_dev"
  elif printf '%s\n' "$_sign_identities" | grep -q '"HyperMe Local Signing"'; then
    echo "HyperMe Local Signing"
  fi
}

# The Team ID a signed bundle or binary carries; nothing when it has none.
team_id() {
  _sign_team=$(codesign -dv "$1" 2>&1 | sed -n 's/^TeamIdentifier=//p')
  [ "$_sign_team" = "not set" ] || echo "$_sign_team"
}

# Whether the plain file $1 is a test binary this script may sign: a single link (no hard link
# to another file), its real path under the repository's target/ folder or the temporary folder
# ($TMPDIR), and no folder above it holding an Info.plist (an app bundle, whatever the case of
# its name: APFS ignores case, so a pattern on ".app" alone is not enough). Prints why not.
_sign_allowed() {
  if [ ! -f "$1" ] || [ -L "$1" ]; then
    echo "$1 is not a plain file"
    return 1
  fi
  if [ -n "$(find "$1" -prune -links +1)" ]; then
    echo "$1 has another name (a hard link)"
    return 1
  fi
  _sign_dir=$(cd "$(dirname "$1")" && pwd -P) || { echo "$1 has no readable folder"; return 1; }
  _sign_test_place "$1" "$_sign_dir" && _sign_no_bundle_above "$1" "$_sign_dir"
}

# Whether the real folder $2 (of $1) is under the repository's target/ folder or the temporary
# folder ($TMPDIR), the only places a test file or copy may be signed. Prints why not.
_sign_test_place() {
  _sign_inside=""
  for _sign_root in "$(dirname "$0")/../target" "${TMPDIR-}"; do
    [ -n "$_sign_root" ] && [ -d "$_sign_root" ] || continue
    _sign_root=$(cd "$_sign_root" && pwd -P) || continue
    case "$2/" in
      "$_sign_root"/*) _sign_inside=1 ;;
    esac
  done
  if [ -z "$_sign_inside" ]; then
    echo "$1 is outside the repository's target/ folder and \$TMPDIR"
    return 1
  fi
}

# Whether no folder from the real folder $2 (of $1) up holds an Info.plist: $1 is not inside an
# app bundle. Prints why not.
_sign_no_bundle_above() {
  _sign_up="$2"
  while :; do
    if [ -e "$_sign_up/Info.plist" ] || [ -e "$_sign_up/Contents/Info.plist" ]; then
      echo "$1 is inside an app bundle ($_sign_up)"
      return 1
    fi
    [ "$_sign_up" = / ] && break
    _sign_up=$(dirname "$_sign_up")
  done
}

# Signs a measuring script's test binary with the local identity, under the app's identifier,
# so it reads HyperMe's keys without a keychain dialog. Never the installed app: it signs only
# what _sign_allowed accepts. With no Team ID it prints one line saying the dialog will come.
sign_test_binary() {
  if ! _sign_why=$(_sign_allowed "$1"); then
    echo "sign_test_binary: $_sign_why; not signing it: a keychain dialog may appear." >&2
    return 1
  fi
  _sign_identity=$(local_signing_identity)
  _sign_team=""
  if [ -z "$_sign_identity" ]; then
    :
  elif codesign --force --sign "$_sign_identity" --identifier org.hyperme.HyperMe "$1"; then
    _sign_team=$(team_id "$1")
  else
    echo "Could not sign $1 with \"$_sign_identity\"." >&2
  fi
  if [ -n "$_sign_team" ]; then
    echo "Signed $1 with Team ID $_sign_team: no keychain dialog." >&2
  else
    echo "No Team ID identity: a keychain dialog will appear; the owner must answer it." >&2
  fi
}

# A test copy declares no URL scheme (#835, T-1 AC-8). A copy of a release bundle (ditto, cp -R)
# keeps the release's CFBundleURLTypes, and launching it registers the copy with Launch Services,
# which may then send the owner's hyperme:// links (a sign-in coming back, a notification) to it.
# Every script that copies a release bundle for a test runs this on the copy before its first
# launch: it removes CFBundleURLTypes from the copy's Info.plist, checks it is gone (a plist it
# cannot write is refused, never passed as stripped), and signs the copy again ad hoc under its
# own identifier, keeping its entitlements, flags and hardened runtime, as editing the plist breaks
# the signature. Ad hoc, as sign_test_binary signs: never the local identity, whose Team ID could
# share a keychain partition with the installed app's keys. Nested code is not signed again.
# Copying a bundle by hand for a test takes the same step: . scripts/signing.sh; strip_url_scheme
# It changes only a test copy (_strip_allowed): never a bundle in an Applications folder, the
# installed app's above all, whose links and keychain access it would break.
strip_url_scheme() {
  if ! _strip_why=$(_strip_allowed "$1"); then
    echo "strip_url_scheme: $_strip_why; not changing it" >&2
    return 2
  fi
  _strip_plist="$1/Contents/Info.plist"
  # Absent already is fine; whether it is gone is checked below.
  plutil -remove CFBundleURLTypes "$_strip_plist" 2>/dev/null || true
  if plutil -extract CFBundleURLTypes raw -o - "$_strip_plist" >/dev/null 2>&1; then
    echo "strip_url_scheme: $1 still declares a URL scheme (cannot write its Info.plist)" >&2
    return 2
  fi
  _strip_id=$(plutil -extract CFBundleIdentifier raw -o - "$_strip_plist")
  codesign --force --sign - --preserve-metadata=entitlements,flags,runtime \
    --identifier "$_strip_id" "$1"
  codesign --verify --strict "$1"
}

# Whether the bundle $1 is a test copy strip_url_scheme may change, by _sign_allowed's rules for a
# folder: a real folder (not a link) holding Contents/Info.plist, its real path (links and ".."
# resolved) under the repository's target/ folder or $TMPDIR, inside no other bundle, and in no
# Applications folder: /Applications, ~/Applications by $HOME and by the user database, whatever
# the case (APFS ignores case). The last holds for any identifier, the installed app's included,
# and matters where a scratch HOME sits under $TMPDIR. Prints why not.
_strip_allowed() {
  if [ -L "$1" ] || [ ! -d "$1" ] || [ ! -f "$1/Contents/Info.plist" ]; then
    echo "$1 is not an app bundle (a folder with Contents/Info.plist, not a link)"
    return 1
  fi
  _strip_real=$(CDPATH='' cd -- "$1" 2>/dev/null && pwd -P) || {
    echo "$1 cannot be opened"
    return 1
  }
  _strip_low=$(printf '%s/\n' "$_strip_real" | tr '[:upper:]' '[:lower:]')
  _strip_homes=$(printf '%s\n' "${HOME-}"
    dscl . -read "/Users/$(id -un)" NFSHomeDirectory 2>/dev/null | sed -n 's/^NFSHomeDirectory: //p')
  _strip_ifs=$IFS
  IFS='
'
  for _strip_apps in /Applications $(printf '%s\n' "$_strip_homes" | sed '/^$/d; s|$|/Applications|'); do
    IFS=$_strip_ifs
    [ -d "$_strip_apps" ] || continue
    _strip_apps=$(CDPATH='' cd -- "$_strip_apps" 2>/dev/null && pwd -P) || continue
    _strip_apps=$(printf '%s/\n' "$_strip_apps" | tr '[:upper:]' '[:lower:]')
    case "$_strip_low" in
      "$_strip_apps"*)
        IFS=$_strip_ifs
        echo "$1 is in an Applications folder ($_strip_real)"
        return 1
        ;;
    esac
  done
  IFS=$_strip_ifs
  _sign_test_place "$1" "$_strip_real" && _sign_no_bundle_above "$1" "$(dirname "$_strip_real")"
}
