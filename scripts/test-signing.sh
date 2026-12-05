#!/bin/sh
# Tests scripts/signing.sh's sign_test_binary with `codesign` and `security` stubbed, so nothing
# is signed and no keychain is read. It must sign a test binary under the repository's target/
# folder or $TMPDIR, and refuse anything that could be the installed app: a bundle folder, a
# path into a bundle in any letter case (APFS ignores case), a link, a hard link, and any path
# outside target/ and $TMPDIR (issue 522, review of PR 533).
#
#   sh scripts/test-signing.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
outer=$(mktemp -d)
mkdir -p "$root/target"
in_target=$(mktemp -d "$root/target/signing-test.XXXXXX")
trap 'rm -rf "$outer" "$in_target"' EXIT INT TERM

# The stubs: `security` lists one Apple Development identity; `codesign` logs each signing and
# reports a Team ID.
stubs="$outer/stubs"
mkdir -p "$stubs"
log="$outer/codesign.log"
: > "$log"
cat > "$stubs/security" <<'EOF'
#!/bin/sh
echo '  1) 0000 "Apple Development: Test (TEST000000)"'
EOF
cat > "$stubs/codesign" <<EOF
#!/bin/sh
case "\$1" in
  -dv) echo "TeamIdentifier=TEST000000" >&2 ;;
  *) echo "\$*" >> "$log" ;;
esac
EOF
chmod +x "$stubs/security" "$stubs/codesign"
PATH="$stubs:$PATH"
unset HYPERME_LOCAL_IDENTITY

# $TMPDIR is a folder of its own; $outer, beside it, is outside both allowed roots.
TMPDIR="$outer/tmp"
mkdir -p "$TMPDIR"
export TMPDIR

# shellcheck source=scripts/signing.sh
. "$root/scripts/signing.sh"

failed=0
signed() { grep -qF -- "$1" "$log"; }
expect_refused() {
  if sign_test_binary "$1" 2>/dev/null || signed "$1"; then
    echo "FAIL: signed $1" >&2
    failed=1
  fi
}
expect_signed() {
  if ! sign_test_binary "$1" 2>/dev/null || ! signed "--identifier org.hyperme.HyperMe $1"; then
    echo "FAIL: did not sign $1" >&2
    failed=1
  fi
}
binary() { mkdir -p "$(dirname "$1")" && printf 'bin' > "$1"; }

# A bundle in $TMPDIR, reached as typed, in other cases, as its folder, and through links.
bundle="$TMPDIR/Fake.app"
binary "$bundle/Contents/MacOS/bin"
printf '<plist/>' > "$bundle/Contents/Info.plist"
expect_refused "$bundle"
expect_refused "$bundle/Contents/MacOS/bin"
expect_refused "$TMPDIR/fake.APP/contents/macos/bin"
expect_refused "$TMPDIR/FAKE.App/Contents/MacOS/bin"
ln -s "$bundle/Contents/MacOS/bin" "$TMPDIR/link"
expect_refused "$TMPDIR/link"
ln -s "$bundle/Contents/MacOS" "$TMPDIR/linked-folder"
expect_refused "$TMPDIR/linked-folder/bin"
ln "$bundle/Contents/MacOS/bin" "$TMPDIR/hard-link"
expect_refused "$TMPDIR/hard-link"

# A bundle-like folder with no ".app" in its name is still a bundle.
binary "$TMPDIR/Plain/Contents/MacOS/bin"
printf '<plist/>' > "$TMPDIR/Plain/Contents/Info.plist"
expect_refused "$TMPDIR/Plain/Contents/MacOS/bin"

# Outside target/ and $TMPDIR.
binary "$outer/elsewhere/hyperme"
expect_refused "$outer/elsewhere/hyperme"

# Test binaries: in $TMPDIR, and in the repository's target/ folder.
binary "$TMPDIR/build/hyperme"
expect_signed "$TMPDIR/build/hyperme"
binary "$in_target/release/hyperme"
expect_signed "$in_target/release/hyperme"

if [ "$failed" = 0 ]; then
  echo "signing: all checks passed"
else
  exit 1
fi
