#!/bin/bash
# The refusal cases pass their commands to eval as written ($r expands there), and rehearse takes
# extra arguments only sometimes.
# shellcheck disable=SC2016,SC2119,SC2120
# T-10 (docs/plans/2026-12-10-test-system.md): the release rehearsal's own checks that need no Mac.
# Runs anywhere; builds, signs, starts and uploads nothing. Each case names the criterion it holds.
# The costly failures it guards: a rehearsal that reads green when the real release would fail to
# build, sign or update; a rehearsal that can publish, tag or alter a release; a manifest or
# archive that differs from what scripts/release-macos.sh really produces; the real updater key or
# any secret reachable from the job.
#
#   bash scripts/test-release-rehearsal.sh
set -euo pipefail
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work" "$offline_dir"' EXIT
failed=0
ok() { echo "ok $1"; }
bad() { echo "not ok $1: $2"; failed=1; }

# shellcheck source=rig/rehearsal/fake-release.sh
. "$root/rig/rehearsal/fake-release.sh"
# shellcheck source=rig/probe/verdict.sh
. "$root/rig/probe/verdict.sh"
# shellcheck source=rig/rehearsal/lib.sh
. "$root/rig/rehearsal/lib.sh"
# The update test's judge of the permission message (#692) and its record line, shared.
UPGRADE="$work/upgrade"
REPO=example/none
# shellcheck source=rig/update/lib.sh
. "$root/rig/update/lib.sh"

# ------------------------------------------------- the rehearse mode of the real release script
# Each case runs the repository's own scripts/release-macos.sh (copied byte for byte) on the
# stand-in machine of rig/rehearsal/fake-release.sh.

n=0
fresh() { n=$((n + 1)); r="$work/release-$n"; fake_release_root "$r" "$root"; }
rehearse() {
  HYPERME_UPDATER_KEY="$r/rehearsal.key" HYPERME_UPDATER_KEY_PASSWORD=throwaway \
    fake_release "$r" --unsigned --skip-checks --rehearse "$@"
}
dist() { echo "$r/dist/v0.9.1"; }
CAND=89abcdef0123456789abcdef0123456789abcdef  # the rehearsed candidate a publish names (#973 AC-9)
FILES="HyperMe_0.9.1_${ARCH_UNDER_TEST:=$(uname -m | sed 's/arm64/aarch64/')}.dmg HyperMe_0.9.1_${ARCH_UNDER_TEST}.app.tar.gz HyperMe_0.9.1_${ARCH_UNDER_TEST}.app.tar.gz.sig latest.json SHA256SUMS"

# A rehearsal makes every file a release uploads, and uploads nothing: gh is never called.
fresh
if ! rehearse; then
  bad "rehearse makes the release's files" "exit non-zero: $(tail -3 "$r/out.txt")"
else
  missing=""
  for f in $FILES; do [ -s "$(dist)/$f" ] || missing="$missing $f"; done
  if [ -n "$missing" ]; then
    bad "rehearse makes the release's files" "missing:$missing"
  elif grep -q '^gh ' "$r/calls.log"; then
    bad "rehearse uploads nothing" "gh was called: $(grep '^gh ' "$r/calls.log")"
  elif ! grep -q 'nothing was uploaded' "$r/out.txt"; then
    bad "rehearse says it uploaded nothing" "$(tail -3 "$r/out.txt")"
  else
    ok "rehearse makes the five files of a release and never calls gh"
  fi
fi

# The rehearsal's updater key is its own: never the keychain, always the password it was given.
if grep -q 'find-generic-password' "$r/calls.log"; then
  bad "rehearse reads no keychain" "$(grep find-generic-password "$r/calls.log")"
elif ! grep -q '^signer password=throwaway$' "$r/calls.log"; then
  bad "rehearse signs with the given password" "$(grep '^signer' "$r/calls.log" || echo "never signed")"
elif ! grep -q "^cargo tauri signer sign -f $r/rehearsal.key " "$r/calls.log"; then
  bad "rehearse signs with the given key" "$(grep '^cargo tauri signer' "$r/calls.log")"
else
  ok "rehearse signs with its own key and password, never the keychain's"
fi

# It takes the published path's signing: the local identity named, and its Authority checked.
if ! grep -q 'bundle-macos .*--register-scheme' "$r/calls.log" || ! grep -q '^codesign -dvv ' "$r/calls.log"; then
  bad "rehearse signs as a published release" "$(grep -E '^(bundle-macos|codesign)' "$r/calls.log")"
else
  ok "rehearse checks the bundle's Authority as a published release does"
fi

# The files a rehearsal makes are the files the real publish uploads, byte for byte but for the
# date and the signature (another key): the same script, the same manifest.
rehearsed=$r
fresh
mkdir -p "$r/home/.tauri"
echo "a stand-in real key" > "$r/home/.tauri/hyperme-updater.key"
if ! FAKE_HOME="$r/home" fake_release "$r" --unsigned --skip-checks --publish --candidate "$CAND"; then
  bad "the publish run of the same script" "$(tail -3 "$r/out.txt")"
else
  # The notes span lines: the upload's files are on its last line.
  uploaded=$(sed -n '/^gh release create/,$p' "$r/calls.log" | tr ' ' '\n' | grep -c "dist/v0.9.1/" || true)
  masked() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1])); m["pub_date"]="-"
for p in m["platforms"].values(): p["signature"]="-"
print(json.dumps(m, sort_keys=True))' "$1"; }
  if [ "$(masked "$rehearsed/dist/v0.9.1/latest.json")" != "$(masked "$(dist)/latest.json")" ]; then
    bad "the rehearsed manifest is the published one" "$(diff <(masked "$rehearsed/dist/v0.9.1/latest.json") <(masked "$(dist)/latest.json"))"
  elif [ "$uploaded" != 5 ]; then
    bad "publish uploads the five files the rehearsal makes" "uploaded $uploaded: $(grep '^gh release create' "$r/calls.log")"
  elif ! cmp -s "$rehearsed/dist/v0.9.1/HyperMe_0.9.1_${ARCH_UNDER_TEST}.dmg" "$(dist)/HyperMe_0.9.1_${ARCH_UNDER_TEST}.dmg"; then
    bad "the rehearsed DMG is the published one" "they differ"
  else
    ok "the rehearsed files and manifest are what the real publish uploads (date and signature aside)"
  fi
fi

# ------------------------------------------------- #973 AC-9: --publish runs the version gate

# A publish runs the gate on the candidate before anything is built, and stops on any exit but 0.
gate_called() { grep -q '^version-gate ' "$r/calls.log"; }
fresh
mkdir -p "$r/home/.tauri"
echo "a stand-in real key" > "$r/home/.tauri/hyperme-updater.key"
if ! FAKE_HOME="$r/home" fake_release "$r" --unsigned --skip-checks --publish --candidate "$CAND"; then
  bad "#973 AC-9 a publish with a green gate goes on" "$(tail -3 "$r/out.txt")"
elif ! grep -qx "version-gate --version 0.9.1 --steps docs/results/0-9-1-hands-on-steps.md --commit $CAND --release-head HEAD" "$r/calls.log"; then
  bad "#973 AC-9 the gate is asked about the candidate, the version's steps and the released commit" "$(grep '^version-gate' "$r/calls.log" || echo "never called")"
elif [ "$(grep -n '^version-gate ' "$r/calls.log" | cut -d: -f1)" -gt "$(grep -n '^bundle-macos ' "$r/calls.log" | cut -d: -f1)" ]; then
  bad "#973 AC-9 the gate runs before the build" "it ran after bundle-macos"
else
  ok "#973 AC-9 --publish asks the gate about the candidate and the released commit before it builds"
fi
for gate_exit in 1 2; do
  fresh
  echo "$gate_exit" > "$r/gate.txt"
  mkdir -p "$r/home/.tauri"
  echo "a stand-in real key" > "$r/home/.tauri/hyperme-updater.key"
  if FAKE_HOME="$r/home" fake_release "$r" --unsigned --skip-checks --publish --candidate "$CAND"; then
    bad "#973 AC-9 a gate exit $gate_exit stops the publish" "it went on"
  elif grep -qE '^(bundle-macos|gh )' "$r/calls.log"; then
    bad "#973 AC-9 a gate exit $gate_exit stops the publish before anything is built or uploaded" "$(grep -E '^(bundle-macos|gh )' "$r/calls.log")"
  elif ! grep -qi 'version gate' "$r/out.txt"; then
    bad "#973 AC-9 a gate exit $gate_exit says the version gate refused" "$(tail -2 "$r/out.txt")"
  else
    ok "#973 AC-9 a gate exit $gate_exit stops --publish before anything is built or uploaded"
  fi
done
# A rehearsal, a trial build and the checks alone never need the gate.
fresh
echo 1 > "$r/gate.txt"
if ! rehearse || gate_called; then bad "#973 AC-9 --rehearse never runs the gate" "$(grep '^version-gate' "$r/calls.log" || tail -2 "$r/out.txt")"
else ok "#973 AC-9 --rehearse never runs the gate"; fi
fresh
echo 1 > "$r/gate.txt"
mkdir -p "$r/home/.tauri"
echo "a stand-in real key" > "$r/home/.tauri/hyperme-updater.key"
if ! fake_release "$r" --unsigned --skip-checks || gate_called; then bad "#973 AC-9 a trial build never runs the gate" "$(grep '^version-gate' "$r/calls.log" || tail -2 "$r/out.txt")"
else ok "#973 AC-9 a trial build (no --publish) never runs the gate"; fi
fresh
echo 1 > "$r/gate.txt"
printf '#!/bin/sh\necho "ci-quarantine $*" >> "$FAKE_ROOT/calls.log"\n' > "$r/scripts/ci-quarantine.sh"
if ! fake_release "$r" --checks-only || gate_called; then bad "#973 AC-9 --checks-only never runs the gate" "$(grep '^version-gate' "$r/calls.log" || tail -2 "$r/out.txt")"
else ok "#973 AC-9 --checks-only never runs the gate"; fi

# Refusals, each before anything is built: the case, the arguments and environment, the reason.
refused() { # name, expected words, command...
  _name=$1 _words=$2
  shift 2
  fresh
  if "$@"; then
    bad "$_name" "it ran"
  elif ! grep -qi "$_words" "$r/out.txt"; then
    bad "$_name" "wrong reason: $(tail -2 "$r/out.txt")"
  elif grep -q '^bundle-macos' "$r/calls.log"; then
    bad "$_name" "it built before refusing"
  else
    ok "$_name"
  fi
}
refused "#973 AC-9 --publish refuses without --candidate, the rehearsed commit" "needs --candidate" \
  eval 'fake_release "$r" --unsigned --skip-checks --publish'
refused "#973 AC-9 --candidate takes a full commit" "full commit" \
  eval 'fake_release "$r" --unsigned --skip-checks --publish --candidate abc123'
refused "#973 AC-9 --candidate is only for --publish" "only with --publish" \
  eval 'fake_release "$r" --unsigned --skip-checks --candidate "$CAND"'
refused "#973 AC-10 --publish refuses an untracked record under docs/results/ (the gate would read what the release lacks)" \
  "commit the records" \
  eval 'echo "?? docs/results/2026-12-13-provider-check.md" > "$r/untracked.txt" && fake_release "$r" --unsigned --skip-checks --publish --candidate "$CAND"'
refused "rehearse refuses --publish (it can never upload)" "never uploads" \
  eval 'HYPERME_UPDATER_KEY="$r/rehearsal.key" HYPERME_UPDATER_KEY_PASSWORD=x fake_release "$r" --unsigned --skip-checks --rehearse --publish'
refused "rehearse refuses without --unsigned (Developer ID needs the real notary account)" "is of an --unsigned release only" \
  eval 'HYPERME_UPDATER_KEY="$r/rehearsal.key" HYPERME_UPDATER_KEY_PASSWORD=x fake_release "$r" --skip-checks --rehearse'
refused "rehearse refuses without HYPERME_UPDATER_KEY" "needs HYPERME_UPDATER_KEY:" \
  eval 'HYPERME_UPDATER_KEY_PASSWORD=x fake_release "$r" --unsigned --skip-checks --rehearse'
refused "rehearse refuses the real key's place, even when a file is there" "real updater key" \
  eval 'mkdir -p "$r/home/.tauri"; echo k > "$r/home/.tauri/hyperme-updater.key"; FAKE_HOME="$r/home" HYPERME_UPDATER_KEY="$r/home/.tauri/hyperme-updater.key" HYPERME_UPDATER_KEY_PASSWORD=x fake_release "$r" --unsigned --skip-checks --rehearse'
refused "rehearse refuses the real key's place spelt another way" "real updater key" \
  eval 'mkdir -p "$r/home/.tauri"; echo k > "$r/home/.tauri/hyperme-updater.key"; FAKE_HOME="$r/home" HYPERME_UPDATER_KEY="$r/home/.tauri/../.tauri/hyperme-updater.key" HYPERME_UPDATER_KEY_PASSWORD=x fake_release "$r" --unsigned --skip-checks --rehearse'
refused "rehearse refuses without HYPERME_UPDATER_KEY_PASSWORD (it never reads the keychain)" "HYPERME_UPDATER_KEY_PASSWORD" \
  eval 'HYPERME_UPDATER_KEY="$r/rehearsal.key" fake_release "$r" --unsigned --skip-checks --rehearse'
refused "rehearse refuses a dirty tree, as a publish does" "clean tree" \
  eval 'echo " M x" > "$r/dirty.txt"; rehearse'
refused "rehearse refuses with no local signing identity, as a publish does" "HyperMe Local Signing" \
  eval ': > "$r/identities.txt"; rehearse'

# A bundle signed by anything but the local identity stops the rehearsal before the DMG.
fresh
echo "Authority=Apple Development: someone" > "$r/authority.txt"
if rehearse; then
  bad "rehearse stops on another signer" "it went on"
elif grep -q '^hdiutil create' "$r/calls.log"; then
  bad "rehearse stops on another signer" "it made a DMG first"
else
  ok "rehearse stops before the DMG when the bundle is not signed by the local identity"
fi

# A release binary with a replay symbol stops the rehearsal too (AC-1, through the real script).
fresh
printf '%s\n' '0000000100abc000 t __ZN16hyperme_platform10microphone4cpal10CpalBackend6inputs17h0123456789abcdefE' \
  '0000000100abd000 t __ZN16hyperme_platform10microphone6replay13ReplayBackend7advance17h0123456789abcdefE' > "$r/nm.txt"
if rehearse; then
  bad "AC-1: rehearse stops on a replay symbol" "it went on"
else
  ok "AC-1: rehearse stops on a replay symbol in the release binary"
fi

# #1477: so does one that an older macOS than it states refuses to start, and one not measured.
for code in 1 3; do
  fresh
  echo "$code" > "$r/minimum.txt"
  if rehearse; then
    bad "#1477: rehearse stops when the minimum check exits $code" "it went on"
  elif ! grep -q '^macos-minimum .*/HyperMe.app/Contents/MacOS/hyperme$' "$r/calls.log"; then
    bad "#1477: rehearse checks the app it made" "$(grep '^macos-minimum' "$r/calls.log" || echo "never called")"
  elif grep -q '^hdiutil create' "$r/calls.log"; then
    bad "#1477: rehearse stops before the DMG" "it made one first"
  else
    ok "#1477: rehearse stops before the DMG when the minimum check exits $code"
  fi
done

# ------------------------------------------------------------------ the run's decisions (lib)
# Each decision of `scripts/release-rehearsal.sh run`, green on the right input and red on each
# wrong one (its mutant).

results="$work/checks.tsv"
# shellcheck disable=SC2329 # called by the judges
pass() { printf 'pass\t%s\t%s\n' "$1" "$2" >> "$results"; }
# shellcheck disable=SC2329 # called by the judges
fail() { printf 'fail\t%s\t%s\n' "$1" "$2" >> "$results"; }
expect() { # want, name, command...
  _want=$1 _name=$2
  shift 2
  : > "$results"
  _got=pass
  "$@" > /dev/null 2>&1 || _got=fail
  # A judge that returned 0 must have written a pass, and one that returned 1 a fail.
  if [ "$_got" = pass ] && ! grep -q '^pass' "$results"; then _got="pass with no line"; fi
  if [ "$_got" = fail ] && ! grep -q '^fail' "$results"; then _got="fail with no line"; fi
  if [ "$_got" = "$_want" ]; then ok "$_name"; else bad "$_name" "wanted $_want, got $_got: $(cat "$results")"; fi
}

# A release folder as release-macos.sh writes it (its real files come from the rehearse case).
good="$work/good"
cp -R "$rehearsed/dist/v0.9.1" "$good"
A=$ARCH_UNDER_TEST
mutant() { rm -rf "$work/m"; cp -R "$good" "$work/m"; }

# AC-5: a rehearsal with no release to check is red.
expect pass "assets: the five files" judge_assets "$good" 0.9.1 "$A"
mkdir -p "$work/empty"
expect fail "AC-5: assets: an empty release folder is red" judge_assets "$work/empty" 0.9.1 "$A"
expect fail "AC-5: assets: no release folder at all is red" judge_assets "$work/none" 0.9.1 "$A"
mutant; rm "$work/m/HyperMe_0.9.1_${A}.app.tar.gz.sig"
expect fail "assets: no updater signature" judge_assets "$work/m" 0.9.1 "$A"
mutant; : > "$work/m/HyperMe_0.9.1_${A}.dmg"
expect fail "assets: an empty DMG" judge_assets "$work/m" 0.9.1 "$A"
expect fail "assets: the files of another version" judge_assets "$good" 0.9.2 "$A"
mutant; rm "$work/m/HyperMe_0.9.1_$A.app.tar.gz"
expect fail "assets: no archive (the update itself)" judge_assets "$work/m" 0.9.1 "$A"

expect pass "sums: SHA256SUMS matches" judge_sums "$good"
mutant; echo tampered >> "$work/m/HyperMe_0.9.1_${A}.app.tar.gz"
expect fail "sums: a changed archive" judge_sums "$work/m"
mutant; grep -v 'tar.gz' "$good/SHA256SUMS" > "$work/m/SHA256SUMS"
expect fail "sums: the archive left out of SHA256SUMS" judge_sums "$work/m"

R=AndresHG/hyperme
expect pass "manifest: the release's own" judge_manifest "$good" 0.9.1 "$A" "$R"
expect fail "manifest: another version announced" judge_manifest "$good" 0.9.2 "$A" "$R"
expect fail "manifest: another repository" judge_manifest "$good" 0.9.1 "$A" someone/else
manifest_mutant() { mutant; python3 -c "import json,sys; p='$work/m/latest.json'; m=json.load(open(p)); $1; json.dump(m, open(p,'w'))"; }
manifest_mutant "m['platforms']['darwin-$A']['url']=m['platforms']['darwin-$A']['url'].replace('/v0.9.1/','/v0.9.0/')"
expect fail "manifest: a URL into another release" judge_manifest "$work/m" 0.9.1 "$A" "$R"
manifest_mutant "m['version']='0.9.2'"
expect fail "manifest: another version inside, the URL unchanged" judge_manifest "$work/m" 0.9.1 "$A" "$R"
manifest_mutant "m['platforms']['darwin-$A']['signature']='another'"
expect fail "manifest: a signature that is not the .sig file" judge_manifest "$work/m" 0.9.1 "$A" "$R"
manifest_mutant "m['platforms']['windows-x86_64']=m['platforms']['darwin-$A']"
expect fail "manifest: a platform the release does not hold" judge_manifest "$work/m" 0.9.1 "$A" "$R"
manifest_mutant "m['notes']=''"
expect fail "manifest: no notes" judge_manifest "$work/m" 0.9.1 "$A" "$R"
manifest_mutant "m['pub_date']='yesterday'"
expect fail "manifest: a date the updater cannot read" judge_manifest "$work/m" 0.9.1 "$A" "$R"
mutant; echo '{' > "$work/m/latest.json"
expect fail "manifest: not JSON" judge_manifest "$work/m" 0.9.1 "$A" "$R"

# The version a release would publish is new: a tag that exists would make the upload fail.
expect pass "version: above every published one" judge_version_new 0.3.1 "$(printf '0.3.0\n0.2.0\n0.1.0\n0.1.0-alpha.1')"
expect pass "version: a pre-release above the newest" judge_version_new 0.4.0-alpha.1 "$(printf '0.3.0\n0.2.0')"
expect fail "version: already published" judge_version_new 0.3.0 "$(printf '0.3.0\n0.2.0')"
expect fail "version: below the newest" judge_version_new 0.2.5 "$(printf '0.3.0\n0.2.0')"
expect fail "version: a pre-release of a published one" judge_version_new 0.3.0-alpha.1 "$(printf '0.3.0')"
expect fail "version: no published version read" judge_version_new 0.3.1 ""

# The rehearsal signed with its own key, never the real one: the key id in the signature.
keys="$work/keys"
mkdir -p "$keys"
python3 - "$keys" <<'PY'
import base64, sys
out = sys.argv[1]
b64 = lambda b: base64.b64encode(b).decode()
def pub(kid):
    return b64(f"untrusted comment: minisign public key: {kid.hex().upper()}\n{b64(b'Ed' + kid + bytes(32))}\n".encode())
def sig(kid):
    return b64(f"untrusted comment: signature from tauri secret key\n{b64(b'ED' + kid + bytes(64))}\ntrusted comment: timestamp:1\tfile:x\n{b64(bytes(64))}\n".encode())
real, mine, other = bytes(range(8)), bytes(range(8, 16)), bytes(range(16, 24))
open(f"{out}/real.pub", "w").write(pub(real))
open(f"{out}/mine.pub", "w").write(pub(mine))
open(f"{out}/by-mine.sig", "w").write(sig(mine))
open(f"{out}/by-real.sig", "w").write(sig(real))
open(f"{out}/by-other.sig", "w").write(sig(other))
open(f"{out}/garbage.sig", "w").write("not base64 at all !!")
PY
realkey=$(cat "$keys/real.pub")
expect pass "key: signed by the rehearsal's key" judge_keys "$keys/by-mine.sig" "$realkey" "$keys/mine.pub"
expect fail "key: signed by the real updater key" judge_keys "$keys/by-real.sig" "$realkey" "$keys/real.pub"
expect fail "key: signed by a key that is neither" judge_keys "$keys/by-other.sig" "$realkey" "$keys/mine.pub"
expect fail "key: a signature that cannot be read" judge_keys "$keys/garbage.sig" "$realkey" "$keys/mine.pub"
expect fail "key: no signature file" judge_keys "$keys/none.sig" "$realkey" "$keys/mine.pub"
# The real public key is read from tauri.conf.json, as the app reads it.
conf_key=$(release_pubkey "$root/app/src-tauri/tauri.conf.json")
decoded=$(printf '%s' "$conf_key" | base64 -d 2>/dev/null || true)
if [ -n "$conf_key" ] && [[ "$decoded" == *"minisign public key"* ]]; then
  ok "key: the real public key is read from tauri.conf.json"
else
  bad "key: the real public key is read from tauri.conf.json" "read: $conf_key"
fi

# AC-1 on the shipped asset: release-symbols.sh on the archive's own binary.
printf '#!/bin/sh\ncat "$FAKE_NM"\n' > "$work/nm"
chmod +x "$work/nm"
mkdir -p "$work/nmbin"; cp "$work/nm" "$work/nmbin/nm"
echo '0000000100abc000 t __ZN16hyperme_platform10microphone4cpal10CpalBackend6inputs17h0123456789abcdefE' > "$work/clean.txt"
{ cat "$work/clean.txt"; echo '0000000100abe000 t __ZN7hyperme3rig5begin17h0123456789abcdefE'; } > "$work/rig.txt"
touch "$work/binary"
expect pass "binary: no replay or rig symbol" env FAKE_NM="$work/clean.txt" PATH="$work/nmbin:$PATH" bash -c ". '$root/rig/rehearsal/lib.sh'; pass() { printf 'pass\t%s\t%s\n' \"\$1\" \"\$2\" >> '$results'; }; fail() { printf 'fail\t%s\t%s\n' \"\$1\" \"\$2\" >> '$results'; }; root='$root'; judge_binary '$work/binary'"
expect fail "binary: a rig symbol" env FAKE_NM="$work/rig.txt" PATH="$work/nmbin:$PATH" bash -c ". '$root/rig/rehearsal/lib.sh'; pass() { printf 'pass\t%s\t%s\n' \"\$1\" \"\$2\" >> '$results'; }; fail() { printf 'fail\t%s\t%s\n' \"\$1\" \"\$2\" >> '$results'; }; root='$root'; judge_binary '$work/binary'"

# Signed by the local identity, as every published version must be (grants survive updates).
expect pass "signed: verified, by the local identity" judge_signed 0 "$(printf 'Identifier=org.hyperme.HyperMe\nAuthority=HyperMe Local Signing\n')"
expect fail "signed: the signature does not verify" judge_signed 1 "Authority=HyperMe Local Signing"
expect fail "signed: ad hoc" judge_signed 0 "$(printf 'Identifier=org.hyperme.HyperMe\nSignature=adhoc\n')"
expect fail "signed: another identity" judge_signed 0 "Authority=Apple Development: someone (ABCDE12345)"

expect pass "dmg: the same app as the archive" judge_same abc abc
expect fail "dmg: another app than the archive" judge_same abc abd
expect fail "dmg: nothing hashed" judge_same "" ""

# Tauri's own updater, with this app's settings, accepts the release's own archive and signature.
expect pass "updater: installed the release" judge_swap 0 "installed 0.9.1" 0.9.1
expect fail "updater: refused it" judge_swap 1 "refused: install: signature verification failed" 0.9.1
expect fail "updater: exit 0 but no install line" judge_swap 0 "refused: x" 0.9.1
expect fail "updater: installed another version" judge_swap 0 "installed 0.9.0" 0.9.1

expect pass "installed: the release's version, signature intact" judge_installed 0.9.1 0.9.1 0
expect fail "installed: another version" judge_installed 0.9.0 0.9.1 0
expect fail "installed: the copy's signature broke" judge_installed 0.9.1 0.9.1 1

# AC-3 (#692): the permission message on a runner with no grant, the update test's own judge.
expect pass "permission: a missing permission named and shown" judge_permission "launch missing=accessibility,input-monitoring shown=accessibility"
expect fail "permission: none missing on a runner with none" judge_permission "launch missing=none shown=none"
expect fail "permission: missing but not shown" judge_permission "launch missing=accessibility shown=none"
expect fail "permission: no launch line" judge_permission ""

# The verdict: every check of the run is written by the script, and one that did not run is red.
script="$root/scripts/release-rehearsal.sh"
CHECKS=$(sed -n 's/^CHECKS="\(.*\)"$/\1/p' "$script")
unwritten=""
for c in $CHECKS; do
  grep -Eq "(pass|fail) $c( |$)" "$script" "$root/rig/rehearsal/lib.sh" "$root/rig/probe/start-lib.sh" "$root/rig/update/lib.sh" \
    || unwritten="$unwritten $c"
done
# The exact list (PR 952 verification): dropping a check together with its call reads red here.
pinned="assets-found sums-match manifest-right version-new rehearsal-key binary-clean signed-local dmg-matches-archive installed updater-accepts first-start alive permission-named quit helpers-gone reports-work no-crash"
if [ "$CHECKS" != "$pinned" ]; then
  bad "verdict: the run's 17 checks, by name" "CHECKS is '$CHECKS'"
else
  ok "verdict: the run's 17 checks, by name"
fi
if [ -z "$CHECKS" ]; then
  bad "verdict: the run's checks" "no CHECKS line in scripts/release-rehearsal.sh"
elif [ -n "$unwritten" ]; then
  bad "verdict: every check is written somewhere" "never written:$unwritten"
else
  ok "verdict: each of the run's $(echo "$CHECKS" | wc -w | tr -d ' ') checks is written by the script or a judge it calls"
fi
: > "$results"
for c in $CHECKS; do pass "$c" x; done
if ! rig_verdict "$CHECKS" "$results" 0 > /dev/null 2>&1; then
  bad "verdict: all passed is green" "red"
else
  ok "verdict: every check passed once is green"
fi
sed -i.bak '$d' "$results"
if rig_verdict "$CHECKS" "$results" 0 > /dev/null 2>&1; then
  bad "AC-5: verdict: a check that did not run" "green"
else
  ok "AC-5: verdict: one check not run is red"
fi

# The candidate record's line (R-5): `rehearsal passed` only on a green verdict.
rec="$work/record/abc.md"
record_line 0 "$rec" https://github.com/x/y/actions/runs/1 rehearsal
record_line 1 "$rec" https://github.com/x/y/actions/runs/2 rehearsal
if [ "$(cat "$rec")" = "$(printf 'rehearsal passed https://github.com/x/y/actions/runs/1\nrehearsal failed https://github.com/x/y/actions/runs/2')" ]; then
  ok "record: rehearsal passed on green, failed on red"
else
  bad "record: the rehearsal's line" "$(cat "$rec")"
fi
# The exit trap's last word: a red verdict writes `rehearsal failed`, whatever the exit status.
: > "$results"
for c in $CHECKS; do pass "$c" x; done
sed -i.bak '$d' "$results"
if rehearsal_close "$CHECKS" "$results" 0 "$work/record/close.md" https://github.com/x/y/actions/runs/4 > /dev/null 2>&1; then
  bad "record: the trap on a red rehearsal" "it returned green"
elif [ "$(cat "$work/record/close.md")" != "rehearsal failed https://github.com/x/y/actions/runs/4" ]; then
  bad "record: the trap on a red rehearsal" "$(cat "$work/record/close.md")"
else
  ok "record: the trap writes rehearsal failed for a red rehearsal"
fi
echo "pass	no-crash	x" >> "$results"
if ! rehearsal_close "$CHECKS" "$results" 0 "$work/record/close2.md" https://github.com/x/y/actions/runs/5 > /dev/null 2>&1 \
  || [ "$(cat "$work/record/close2.md")" != "rehearsal passed https://github.com/x/y/actions/runs/5" ]; then
  bad "record: the trap on a green rehearsal" "$(cat "$work/record/close2.md" 2>/dev/null)"
else
  ok "record: the trap writes rehearsal passed for a green rehearsal"
fi
record_line 0 "$work/record/u.md" https://github.com/x/y/actions/runs/3
if [ "$(cat "$work/record/u.md")" = "update-test passed https://github.com/x/y/actions/runs/3" ]; then
  ok "record: the update test's line is unchanged"
else
  bad "record: the update test's line is unchanged" "$(cat "$work/record/u.md")"
fi

# -------------------------------------------------------------- the script and the workflow

# Off a hosted runner the script refuses at once, whatever it is asked, and writes nothing.
for args in "identity" "run --dist $work/x --pubkey x --driver x --evidence $work/ev"; do
  # shellcheck disable=SC2086 # one word per argument
  if env -u GITHUB_ACTIONS bash "$script" $args > "$work/refused.txt" 2>&1; then
    bad "refuses off a hosted runner ($args)" "it ran"
  elif [ "$?" != 2 ] || ! grep -q REFUSED "$work/refused.txt"; then
    bad "refuses off a hosted runner ($args)" "$(cat "$work/refused.txt")"
  elif [ -e "$work/ev" ]; then
    bad "refuses off a hosted runner ($args)" "it wrote the evidence folder"
  else
    ok "refuses off a hosted runner ($(echo "$args" | cut -d' ' -f1))"
  fi
done

wf="$root/.github/workflows/release-rehearsal.yml"
# Nothing the rehearsal runs can publish, tag or change a release, or push.
publishing=$(grep -nE 'gh release (create|upload|edit|delete)|gh api .*releases|git push|git tag|--publish|contents: write|actions: write|softprops/action-gh-release|ncipollo/release-action' \
  "$wf" "$script" "$root/rig/rehearsal/lib.sh" | grep -vE '^[^:]+:[0-9]+:[[:space:]]*#' || true)
if [ -n "$publishing" ]; then
  bad "nothing can publish" "$publishing"
else
  ok "no publish, tag, push or write permission in the workflow or the script"
fi
# The job's token can read only, and no secret reaches it.
if grep -n 'secrets\.' "$wf"; then
  bad "no secret reaches the job" "the workflow names a secret"
elif [ "$(awk '/^permissions:/{p=1; next} p && /^[^ ]/{p=0} p' "$wf" | grep -v '^ *#' | grep .)" != "  contents: read" ]; then
  bad "the token reads only" "the top-level permissions are not 'contents: read' alone"
elif grep -nE '^[[:space:]]+permissions:' "$wf"; then
  bad "the token reads only" "a job sets permissions of its own"
else
  ok "the token reads contents only and no secret is named"
fi
checkouts=$(grep -c 'uses: actions/checkout@' "$wf" || true)
nocred=$(grep -c 'persist-credentials: false' "$wf" || true)
# A job that calls another workflow takes no timeout: the called workflow's jobs carry theirs.
jobs=$(grep -c 'runs-on:' "$wf" || true)
timeouts=$(grep -c 'timeout-minutes:' "$wf" || true)
if [ "$checkouts" = 0 ] || [ "$checkouts" != "$nocred" ]; then
  bad "no token left in .git" "$checkouts checkouts, $nocred with persist-credentials: false"
elif [ "$jobs" = 0 ] || [ "$timeouts" -lt "$jobs" ]; then
  bad "every job has a timeout" "$jobs jobs, $timeouts timeouts"
elif ! grep -q '^concurrency:' "$wf"; then
  bad "the workflow has a concurrency group" "none"
else
  ok "every checkout drops its token, every job has a timeout, and runs share a concurrency group"
fi
# The rehearsal runs the real script with its own key, and T-8's update test on the same archive.
if ! grep -q 'scripts/release-macos.sh --unsigned --skip-checks --rehearse' "$wf"; then
  bad "the real release script" "the workflow does not run scripts/release-macos.sh --rehearse"
elif grep -q 'hyperme-updater.key\|hyperme-updater-key' "$wf"; then
  bad "the real key's names" "the workflow names the real updater key or its keychain item"
elif ! grep -q 'uses: ./.github/workflows/update-test.yml' "$wf" || ! grep -q 'candidate_artifact:' "$wf"; then
  bad "the update test on the rehearsed archive" "update-test.yml is not called with the archive"
else
  ok "the workflow runs the real release script with a throwaway key and T-8's update test on its archive"
fi
# AC-4: the record line sits at record/<commit>.md of the artifact, where candidate-record.sh
# reads it. upload-artifact roots an artifact at its paths' common parent, so every path of
# rehearsal-evidence must sit under runner.temp (PR 952 review: dist/ beside it moved the record).
paths=$(awk '/name: rehearsal-evidence/{p=1; next} p && /path: \|/{q=1; next} q && /^ *[a-z-]+:/{exit} q' "$wf" | sed 's/^ *//' | grep . || true)
if [ -z "$paths" ]; then
  bad "the evidence artifact's paths" "no path list found for rehearsal-evidence"
elif printf '%s\n' "$paths" | grep -v '^\${{ runner.temp }}/'; then
  bad "the evidence artifact's paths" "a path outside runner.temp would move record/ inside the artifact"
elif ! grep -qx '\${{ runner.temp }}/record' <<< "$paths"; then
  bad "the evidence artifact's paths" "the record folder is not uploaded"
else
  ok "the evidence artifact holds record/<commit>.md at its top"
fi

if [ "$failed" != 0 ]; then
  echo "release-rehearsal: some checks failed" >&2
  exit 1
fi
echo "release-rehearsal: all checks passed"
