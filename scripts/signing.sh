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
  identities=$(security find-identity -v -p codesigning)
  apple_dev=$(printf '%s\n' "$identities" | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p')
  if [ "$(printf '%s' "$apple_dev" | grep -c .)" = 1 ]; then
    echo "$apple_dev"
  elif printf '%s\n' "$identities" | grep -q '"HyperMe Local Signing"'; then
    echo "HyperMe Local Signing"
  fi
}

# The Team ID a signed bundle or binary carries; nothing when it has none.
team_id() {
  team=$(codesign -dv "$1" 2>&1 | sed -n 's/^TeamIdentifier=//p')
  [ "$team" = "not set" ] || echo "$team"
}

# Signs a measuring script's test binary with the local identity, under the app's identifier,
# so it reads HyperMe's keys without a keychain dialog. Never the installed app: refuses any
# path inside an .app bundle. With no Team ID it prints one line saying the dialog will come.
sign_test_binary() {
  case "$1" in
    *.app/*) echo "sign_test_binary: $1 is inside an app bundle; not signing it." >&2; return 1 ;;
  esac
  identity=$(local_signing_identity)
  if [ -n "$identity" ]; then
    codesign --force --sign "$identity" --identifier org.hyperme.HyperMe "$1" 2>/dev/null ||
      echo "Could not sign $1 with \"$identity\"." >&2
  fi
  team=$(team_id "$1")
  if [ -n "$team" ]; then
    echo "Signed $1 with Team ID $team: no keychain dialog." >&2
  else
    echo "No Team ID identity: a keychain dialog will appear; the owner must answer it." >&2
  fi
}
