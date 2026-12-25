# shellcheck shell=sh
# shellcheck disable=SC2016 # the stand-ins' bodies are written as they run, $ and all
# T-10: a stand-in machine for scripts/release-macos.sh, so its tests drive the real script on any
# machine, Linux included, with nothing built, signed, uploaded or read from a keychain. Sourced
# by scripts/test-release-symbols.sh (AC-1) and scripts/test-release-rehearsal.sh.
#
# fake_release_root DIR REPO makes DIR a repository root holding byte-for-byte copies of the real
# scripts/release-macos.sh and scripts/release-symbols.sh of the repository REPO (the script under test computes its
# root from its own path, so it runs here as it runs in the repository), a Cargo.toml, a stand-in
# scripts/bundle-macos.sh, and DIR/bin with stand-ins for every outside tool the script calls.
# Every stand-in writes what it was asked to DIR/calls.log.
#
# fake_release DIR ARGS... runs the copied release-macos.sh in DIR with DIR/bin first on PATH and
# returns its exit status; its output goes to DIR/out.txt. HOME is DIR/home (FAKE_HOME to name
# another), so no case ever reaches the real ~/.tauri/hyperme-updater.key of the Mac it runs on.
#
# What the stand-ins answer is set by files in DIR (all optional):
#   nm.txt          the symbol list nm prints for any binary (default: one microphone symbol)
#   identities.txt  what `security find-identity` prints (default: "HyperMe Local Signing")
#   authority.txt   the Authority line `codesign -dvv` prints (default: HyperMe Local Signing)
#   dirty.txt       what `git status --porcelain` prints (default: nothing, a clean tree)
#   untracked.txt   what it prints with --untracked-files=all, the records check of a publish
#                   (default: nothing)
#   gate.txt        the exit code of the stand-in scripts/version-gate.sh (default: 0, all green)
#   minimum.txt     the exit code of the stand-in scripts/macos-minimum.sh (default: 0; its own test
#                   is scripts/test-macos-minimum.sh)

fake_release_root() {
  _fr=$1 _real=$2
  mkdir -p "$_fr/scripts" "$_fr/bin"
  cp "$_real/scripts/release-macos.sh" "$_real/scripts/release-symbols.sh" "$_fr/scripts/"
  printf '[workspace.package]\nversion = "0.9.1"\n' > "$_fr/Cargo.toml"
  : > "$_fr/calls.log"

  # bundle-macos.sh: a bundle whose binary is a plain file; nm's stand-in gives its symbols.
  cat > "$_fr/scripts/bundle-macos.sh" <<'SH'
#!/bin/sh
echo "bundle-macos $*" >> "$FAKE_ROOT/calls.log"
while [ $# -gt 0 ]; do
  case "$1" in
    --dest) dest=$2; shift 2 ;;
    *) shift ;;
  esac
done
mkdir -p "$dest/HyperMe.app/Contents/MacOS"
echo "a stand-in binary" > "$dest/HyperMe.app/Contents/MacOS/hyperme"
echo "version 0.9.1" > "$dest/HyperMe.app/Contents/Info.plist"
SH

  # The version gate (#973 AC-9): records how it was called; exits with gate.txt's code.
  cat > "$_fr/scripts/version-gate.sh" <<'SH'
#!/bin/sh
echo "version-gate $*" >> "$FAKE_ROOT/calls.log"
echo "R-1 green steps: a stand-in"
exit "$(cat "$FAKE_ROOT/gate.txt" 2>/dev/null || echo 0)"
SH

  for _tool in cargo codesign hdiutil security git gh nm xcrun spctl; do
    printf '#!/bin/sh\necho "%s $*" >> "$FAKE_ROOT/calls.log"\n' "$_tool" > "$_fr/bin/$_tool"
  done
  # cargo: `tauri --version`, and `tauri signer sign -f KEY --app-version V FILE` writes FILE.sig.
  cat >> "$_fr/bin/cargo" <<'SH'
if [ "$1 $2 $3" = "tauri signer sign" ]; then
  for last; do :; done
  echo "signed by $5 for version $7" > "$last.sig"
  echo "signer password=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD-unset}" >> "$FAKE_ROOT/calls.log"
fi
exit 0
SH
  cat >> "$_fr/bin/codesign" <<'SH'
case "$1" in
  -dvv) if [ -f "$FAKE_ROOT/authority.txt" ]; then cat "$FAKE_ROOT/authority.txt" >&2
        else echo "Authority=HyperMe Local Signing" >&2; fi ;;
esac
exit 0
SH
  cat >> "$_fr/bin/hdiutil" <<'SH'
for last; do :; done
[ "$1" = create ] && echo "a stand-in disk image" > "$last"
exit 0
SH
  cat >> "$_fr/bin/security" <<'SH'
case "$1" in
  find-identity) if [ -f "$FAKE_ROOT/identities.txt" ]; then cat "$FAKE_ROOT/identities.txt"
                 else echo '  1) 0123456789ABCDEF "HyperMe Local Signing"'; fi ;;
  find-generic-password) echo "a-keychain-password" ;;
esac
exit 0
SH
  cat >> "$_fr/bin/git" <<'SH'
case "$1" in
  status) case "$*" in
            *--untracked-files=all*) cat "$FAKE_ROOT/untracked.txt" 2>/dev/null ;;
            *) cat "$FAKE_ROOT/dirty.txt" 2>/dev/null ;;
          esac ;;
  rev-parse) echo 0123456789abcdef0123456789abcdef01234567 ;;
esac
exit 0
SH
  cat >> "$_fr/bin/nm" <<'SH'
if [ -f "$FAKE_ROOT/nm.txt" ]; then cat "$FAKE_ROOT/nm.txt"
else echo '0000000100abc000 t __ZN16hyperme_platform10microphone4cpal10CpalBackend6inputs17h0123456789abcdefE'; fi
SH
  for _tool in gh xcrun spctl; do echo 'exit 0' >> "$_fr/bin/$_tool"; done
  cat > "$_fr/scripts/macos-minimum.sh" <<'SH'
#!/bin/sh
echo "macos-minimum $*" >> "$FAKE_ROOT/calls.log"
exit "$(cat "$FAKE_ROOT/minimum.txt" 2>/dev/null || echo 0)"
SH
  chmod +x "$_fr"/bin/* "$_fr/scripts/bundle-macos.sh" "$_fr/scripts/version-gate.sh"
  # A throwaway key file for the rehearsal's own key setting.
  echo "a stand-in updater key" > "$_fr/rehearsal.key"
}

fake_release() {
  _fr=$1
  shift
  mkdir -p "${FAKE_HOME:-$_fr/home}"
  (cd "$_fr" && FAKE_ROOT="$_fr" HOME="${FAKE_HOME:-$_fr/home}" PATH="$_fr/bin:$PATH" sh scripts/release-macos.sh "$@") > "$_fr/out.txt" 2>&1
}
