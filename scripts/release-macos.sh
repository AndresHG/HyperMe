#!/bin/sh
# Builds a HyperMe release on this Mac: the checks, a signed and notarised HyperMe.app, a DMG, and
# the signed update the in-app updater installs. GitHub Actions is blocked by billing, so releases
# are made here (docs/RELEASING.md has the one-time setup and the whole procedure).
#
#   scripts/release-macos.sh [--unsigned] [--skip-checks] [--notes FILE] [--publish --candidate COMMIT]
#   scripts/release-macos.sh --unsigned --rehearse [--skip-checks] [--notes FILE]
#   scripts/release-macos.sh --checks-only
#
#   --unsigned     No Apple Developer ID (the owner's choice for now, 27 November 2026): signs
#                  with "HyperMe Local Signing" (or ad hoc for a trial), skips notarisation, and
#                  still makes the DMG and the signed update. Gatekeeper warns on first open; the
#                  README says how to open it. With --publish it needs the local identity, so
#                  every version keeps one signature and permission grants survive updates.
#   --skip-checks  Skip cargo fmt, clippy and the tests (they must have passed on this commit).
#   --checks-only  Run only the checks, then stop: nothing is built, signed or uploaded.
#   --notes FILE   Release notes for latest.json and the GitHub release (default: a link to the
#                  changelog).
#   --publish      Upload to a draft GitHub release v<version> with gh. The owner reviews the draft
#                  and publishes it; only a published release reaches the updater. It needs
#                  --candidate, and runs the version gate first (#973).
#   --candidate C  The rehearsed candidate's full commit. Before anything is built, --publish runs
#                  `scripts/version-gate.sh --version <version> --steps
#                  docs/results/<version, dots as dashes>-hands-on-steps.md --commit C
#                  --release-head HEAD` and stops on any exit but 0: every question green or
#                  excepted by the owner in C's candidate record, and HEAD differing from C only
#                  under docs/results/ (the records that land after the rehearsal). --rehearse,
#                  --checks-only and a build without --publish never run the gate.
#   --rehearse     Every step of `--unsigned --publish` but the upload (T-10, the release rehearsal
#                  on a hosted runner, .github/workflows/release-rehearsal.yml): the clean tree, the
#                  local identity and its Authority, the DMG, the signed update, latest.json and
#                  SHA256SUMS, then it stops and calls no gh. Its updater key is a throwaway one:
#                  HYPERME_UPDATER_KEY must name it (never ~/.tauri/hyperme-updater.key) and
#                  HYPERME_UPDATER_KEY_PASSWORD holds its password; the keychain is never read.
#
# The tests are CI's own commands (issue 733): `cargo nextest run` without the quarantined tests
# of .config/quarantine.txt, which then run on their own (a quarantined test that fails is
# printed as a warning and does not stop the release), and the doc tests. It needs cargo-nextest.
#
# Settings, from the environment (none of them is a secret):
#   HYPERME_SIGN_IDENTITY   Developer ID Application identity (default: the only one in the
#                           keychain)
#   HYPERME_NOTARY_PROFILE  notarytool keychain profile (default: hyperme-notary)
#   HYPERME_UPDATER_KEY     the updater's private key file (default: ~/.tauri/hyperme-updater.key)
# The updater key's password is read from the login keychain item "hyperme-updater-key".
set -eu

# A release's version is the workspace's, always: HYPERME_BUNDLE_VERSION is the update test's
# stamp for a pull request's candidate (T-8, scripts/bundle-macos.sh) and never a release's.
if [ -n "${HYPERME_BUNDLE_VERSION:-}" ]; then
  echo "release-macos: HYPERME_BUNDLE_VERSION is set ($HYPERME_BUNDLE_VERSION): a release takes its version from Cargo.toml only; unset it" >&2
  exit 1
fi

unsigned=0
checks=1
checks_only=0
notes_file=""
publish=0
rehearse=0
candidate=""
while [ $# -gt 0 ]; do
  case "$1" in
    --unsigned) unsigned=1; shift ;;
    --skip-checks) checks=0; shift ;;
    --checks-only) checks_only=1; shift ;;
    --notes) notes_file="$2"; shift 2 ;;
    --publish) publish=1; shift ;;
    --rehearse) rehearse=1; shift ;;
    --candidate) candidate="${2:-}"; shift 2 || shift ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done
# #973 AC-9: a publish names the rehearsed candidate, which the version gate reads.
if [ "$publish" = 1 ] && [ "$rehearse" = 0 ]; then
  [ -n "$candidate" ] || { echo "--publish needs --candidate <the rehearsed commit>: the version gate reads its record (docs/RELEASING.md)." >&2; exit 2; }
  echo "$candidate" | grep -Eq '^[0-9a-f]{40}$' || { echo "--candidate takes a full commit (40 hexadecimal characters), not '$candidate'." >&2; exit 2; }
elif [ -n "$candidate" ]; then
  echo "--candidate is used only with --publish." >&2
  exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

# A rehearsal builds exactly what a publish would, and never uploads. Its key is never the real
# one, by name or by the keychain item that holds the real one's password.
if [ "$rehearse" = 1 ]; then
  [ "$publish" = 0 ] || { echo "--rehearse never uploads; drop --publish." >&2; exit 2; }
  [ "$unsigned" = 1 ] || { echo "--rehearse is of an --unsigned release only: Developer ID needs the real notary account." >&2; exit 2; }
  [ -n "${HYPERME_UPDATER_KEY:-}" ] \
    || { echo "--rehearse needs HYPERME_UPDATER_KEY: a throwaway updater key made for the rehearsal." >&2; exit 2; }
  [ "${HYPERME_UPDATER_KEY_PASSWORD+set}" = set ] \
    || { echo "--rehearse needs HYPERME_UPDATER_KEY_PASSWORD, the throwaway key's password; it never reads the keychain." >&2; exit 2; }
  real_key="$HOME/.tauri/hyperme-updater.key"
  given_dir=$(cd "$(dirname "$HYPERME_UPDATER_KEY")" 2>/dev/null && pwd -P || true)
  real_dir=$(cd "$(dirname "$real_key")" 2>/dev/null && pwd -P || true)
  if [ "$HYPERME_UPDATER_KEY" = "$real_key" ] || { [ -n "$real_dir" ] && [ "$given_dir" = "$real_dir" ] \
    && [ "$(basename "$HYPERME_UPDATER_KEY")" = hyperme-updater.key ]; }; then
    echo "--rehearse refuses the real updater key ($real_key); make a throwaway one." >&2
    exit 2
  fi
fi
# The published path's steps: a clean tree, the local identity named and its Authority checked.
as_published=$publish
[ "$rehearse" = 1 ] && as_published=1
say() { printf '\n==> %s\n' "$*"; }
need() { command -v "$1" >/dev/null || { echo "missing: $1 ($2)" >&2; exit 1; }; }

need cargo "https://rustup.rs"

# fmt, Clippy, and the tests as CI runs them, quarantine included (scripts/ci-quarantine.sh).
run_checks() {
  say "Checks: fmt, clippy, tests"
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings
  sh scripts/ci-quarantine.sh run macos
  sh scripts/ci-quarantine.sh report macos
  cargo test --doc --locked
}
if [ "$checks" = 1 ] || [ "$checks_only" = 1 ]; then
  cargo nextest --version >/dev/null 2>&1 \
    || { echo "missing: cargo nextest (cargo install cargo-nextest --locked, or brew install cargo-nextest)" >&2; exit 1; }
fi
if [ "$checks_only" = 1 ]; then
  run_checks
  exit 0
fi

need codesign "Xcode command line tools"
need hdiutil "macOS"
cargo tauri --version >/dev/null 2>&1 \
  || { echo "missing: cargo tauri (cargo install tauri-cli --version 2.12.6 --locked)" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
tag="v$version"
case "$(uname -m)" in
  arm64) arch=aarch64 ;;
  x86_64) arch=x86_64 ;;
  *) echo "unsupported CPU: $(uname -m)" >&2; exit 1 ;;
esac
out="dist/$tag"

# A published release must be traceable to one clean commit.
if { [ "$unsigned" = 0 ] || [ "$as_published" = 1 ]; } && [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "Commit or stash your changes first: a release is built from a clean tree." >&2
  exit 1
fi

# #973 AC-9, AC-10: a publish goes on only when the version gate passes for the candidate and this
# commit differs from it only in what does not ship. Before the long build and any upload.
if [ "$publish" = 1 ]; then
  # The gate reads records from the tree: an untracked one would pass a release that lacks it.
  if [ -n "$(git status --porcelain --untracked-files=all -- docs/results)" ]; then
    echo "Commit the records under docs/results/ first: the gate reads them, and the release must hold them." >&2
    exit 1
  fi
  steps="docs/results/$(echo "$version" | tr . -)-hands-on-steps.md"
  say "Version gate of $version on the candidate ${candidate%"${candidate#???????}"}"
  gate=0
  sh scripts/version-gate.sh --version "$version" --steps "$steps" --commit "$candidate" --release-head HEAD || gate=$?
  if [ "$gate" != 0 ]; then
    echo "The version gate refused (exit $gate): nothing was built or uploaded. Fix each red line, or record the owner's exception of that cause in docs/results/candidates/$candidate.md (docs/RELEASING.md)." >&2
    exit 1
  fi
fi

# Signing settings, checked before the long build.
key_file="${HYPERME_UPDATER_KEY:-$HOME/.tauri/hyperme-updater.key}"
[ -f "$key_file" ] || { echo "No updater key at $key_file (docs/RELEASING.md, one-time setup)." >&2; exit 1; }
if [ "$rehearse" = 1 ]; then
  key_password=$HYPERME_UPDATER_KEY_PASSWORD
else
  key_password=$(security find-generic-password -s hyperme-updater-key -a hyperme -w 2>/dev/null) \
    || { echo "No keychain item hyperme-updater-key (docs/RELEASING.md, one-time setup)." >&2; exit 1; }
fi
identity=""
profile="${HYPERME_NOTARY_PROFILE:-hyperme-notary}"
if [ "$unsigned" = 0 ]; then
  identity="${HYPERME_SIGN_IDENTITY:-}"
  if [ -z "$identity" ]; then
    count=$(security find-identity -v -p codesigning | grep -c '"Developer ID Application:' || true)
    if [ "$count" != 1 ]; then
      echo "Found $count Developer ID Application identities; set HYPERME_SIGN_IDENTITY." >&2
      echo "With no Apple Developer account yet, try --unsigned." >&2
      exit 1
    fi
    identity=$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p')
  fi
  need xcrun "Xcode"
  xcrun notarytool history --keychain-profile "$profile" >/dev/null 2>&1 \
    || { echo "notarytool profile \"$profile\" is not set up (docs/RELEASING.md)." >&2; exit 1; }
elif [ "$as_published" = 1 ]; then
  # An ad-hoc signature changes with every build, and macOS would drop the user's grants on each
  # update. The local identity keeps one signature across versions.
  security find-identity -v -p codesigning | grep -q '"HyperMe Local Signing"' \
    || { echo "Publishing an unsigned build needs \"HyperMe Local Signing\" (scripts/create-signing-identity.sh)." >&2; exit 1; }
fi

if [ "$checks" = 1 ]; then
  run_checks
fi

say "HyperMe.app $version ($arch)"
rm -rf "$out"
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
if [ -n "$identity" ]; then
  scripts/bundle-macos.sh --dest "$stage" --identity "$identity" --register-scheme
elif [ "$as_published" = 1 ]; then
  # Name the local identity: left to itself, bundle-macos.sh prefers an Apple Development
  # certificate, whose name carries the owner's Apple ID and differs from the identity every
  # published version must share (0.1.0 was first built that way).
  HYPERME_LOCAL_IDENTITY="HyperMe Local Signing" scripts/bundle-macos.sh --dest "$stage" --register-scheme
else
  scripts/bundle-macos.sh --dest "$stage" --register-scheme
fi
app="$stage/HyperMe.app"
# Spec 671 AC-6, T-10 AC-1 (#789): the binary that ships holds no replay microphone and no rig,
# checked before notarisation, the DMG, the updater signature and any upload; a failure stops here.
say "Release guard: no replay or rig code in the binary"
sh scripts/release-symbols.sh "$app/Contents/MacOS/hyperme"
say "Release guard: nothing it needs at launch is newer than the macOS it says it runs on (#1477)"
sh scripts/macos-minimum.sh "$app/Contents/MacOS/hyperme"
if [ -z "$identity" ] && [ "$as_published" = 1 ]; then
  codesign -dvv "$app" 2>&1 | grep -qx 'Authority=HyperMe Local Signing' \
    || { echo "HyperMe.app is not signed with \"HyperMe Local Signing\"; refusing to publish." >&2; exit 1; }
fi

if [ -n "$identity" ]; then
  say "Notarising the app (a few minutes)"
  ditto -c -k --keepParent "$app" "$stage/HyperMe.zip"
  xcrun notarytool submit "$stage/HyperMe.zip" --keychain-profile "$profile" --wait
  xcrun stapler staple "$app"
fi

say "DMG"
dmg="$out/HyperMe_${version}_${arch}.dmg"
mkdir "$stage/dmg"
cp -R "$app" "$stage/dmg/"
ln -s /Applications "$stage/dmg/Applications"
hdiutil create -volname "HyperMe $version" -srcfolder "$stage/dmg" -fs HFS+ -format UDZO -ov "$dmg" >/dev/null
if [ -n "$identity" ]; then
  codesign --force --sign "$identity" --timestamp "$dmg"
  xcrun notarytool submit "$dmg" --keychain-profile "$profile" --wait
  xcrun stapler staple "$dmg"
fi

say "Signed update"
archive="HyperMe_${version}_${arch}.app.tar.gz"
# The updater expects HyperMe.app at the top of the archive.
COPYFILE_DISABLE=1 tar -czf "$out/$archive" -C "$stage" HyperMe.app
# --app-version binds the signature to this version (requireSignedVersion in tauri.conf.json).
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$key_password" \
  cargo tauri signer sign -f "$key_file" --app-version "$version" "$out/$archive" >/dev/null
unset key_password
signature=$(cat "$out/$archive.sig")

if [ -n "$notes_file" ]; then
  notes=$(cat "$notes_file")
else
  notes="See https://github.com/AndresHG/hyperme/blob/master/CHANGELOG.md"
fi
# latest.json: Tauri's static update format. The URL points at the asset of the same release.
python3 - "$out/latest.json" "$version" "$notes" "$arch" \
  "https://github.com/AndresHG/hyperme/releases/download/$tag/$archive" "$signature" <<'PY'
import datetime, json, sys
path, version, notes, arch, url, signature = sys.argv[1:]
manifest = {
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {f"darwin-{arch}": {"signature": signature, "url": url}},
}
with open(path, "w") as f:
    json.dump(manifest, f, indent=2)
    f.write("\n")
PY

say "Verifying"
codesign --verify --deep --strict "$app"
if [ -n "$identity" ]; then
  spctl --assess --type execute "$app"
  spctl --assess --type open --context context:primary-signature "$dmg"
  xcrun stapler validate "$dmg"
fi
(cd "$out" && shasum -a 256 ./*.dmg ./*.tar.gz > SHA256SUMS)
ls -l "$out"

if [ "$rehearse" = 1 ]; then
  echo "Rehearsal of $tag: nothing was uploaded. A publish would upload these to a draft release:"
  (cd "$out" && ls -1 "$(basename "$dmg")" "$archive" "$archive.sig" latest.json SHA256SUMS)
elif [ "$publish" = 1 ]; then
  need gh "https://cli.github.com"
  say "Draft GitHub release $tag"
  release_notes="$notes"
  if [ "$unsigned" = 1 ]; then
    release_notes="$notes

This build is not notarised by Apple, so macOS blocks it the first time. Open it once from System Settings > Privacy & Security > Open Anyway, or run \`xattr -dr com.apple.quarantine /Applications/HyperMe.app\`. Updates from the app menu install without this step."
  fi
  gh release create "$tag" --draft --title "HyperMe $version" --notes "$release_notes" \
    --target "$(git rev-parse HEAD)" \
    "$dmg" "$out/$archive" "$out/$archive.sig" "$out/latest.json" "$out/SHA256SUMS"
  echo "Review the draft on GitHub, then publish it. The updater sees only published releases."
elif [ "$unsigned" = 1 ]; then
  echo "Unsigned build in $out (not notarised). Run again with --unsigned --publish --candidate <the rehearsed commit> --skip-checks to upload a draft."
else
  echo "Release $version is in $out. Run again with --publish --candidate <the rehearsed commit> --skip-checks to upload a draft."
fi
