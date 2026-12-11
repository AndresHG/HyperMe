# Releasing HyperMe

How a HyperMe release is built, signed, notarised and published, and how the app updates itself.
GitHub Actions is blocked by billing, so every release is made on the owner's Mac with
`scripts/release-macos.sh`. On 27 November 2026 the owner chose not to enrol in the Apple
Developer Program for now: releases are published **unsigned** (signed with the local identity,
not notarised), the way VFS ships its builds, and Developer ID waits for a later decision. The
Apple steps below are kept for that day.

## What a release contains

`scripts/release-macos.sh` writes these to `dist/v<version>/` (ignored by git):

| File | What it is |
| --- | --- |
| `HyperMe_<version>_aarch64.dmg` | The download: HyperMe.app and a link to Applications. Signed with the local identity for now; with Developer ID, also notarised and stapled |
| `HyperMe_<version>_aarch64.app.tar.gz` | The same app, for the in-app updater |
| `HyperMe_<version>_aarch64.app.tar.gz.sig` | Its updater signature (minisign, made with the HyperMe updater key) |
| `latest.json` | The update manifest: version, notes, date, and the archive's URL and signature |
| `SHA256SUMS` | Checksums of the DMG and the archive |

Only Apple silicon (`aarch64`) for now; an Intel or universal build is a follow-up.

## How updates work

- The menu-bar menu has **Check for updates…**. HyperMe checks only when the user clicks it, and
  installs only after a second click on **Install HyperMe x.y.z and restart**. There is no check
  in the background, so nothing leaves the Mac on its own (CLAUDE.md, no telemetry).
- A test copy (a build run from `target/` or a temporary folder, `app/src-tauri/src/install.rs`)
  never updates: it does not register the updater, its menu line reads **Updates are off in a
  test copy**, and its Restart only quits it ([#750](https://github.com/AndresHG/hyperme/issues/750)).
  The update path can be checked live only on an installed copy.
- The check downloads
  `https://github.com/AndresHG/hyperme/releases/latest/download/latest.json`, which GitHub serves
  from the newest published release. Drafts and pre-releases are not seen.
- The download is verified against the public key in `app/src-tauri/tauri.conf.json` before
  anything is replaced. `requireSignedVersion` is on: the signature must name the version the
  manifest announces, so an older signed build cannot be passed off as a newer one.
- Tauri's updater plugin replaces HyperMe.app in place and restarts it. Every published version
  is signed with the same identity ("HyperMe Local Signing" now, Developer ID later), so the
  Accessibility, Input Monitoring and Microphone grants should survive updates; not yet checked on
  a second Mac. The update is downloaded by the app, not a browser, so Gatekeeper does not block
  it a second time. Moving from the local identity to Developer ID later changes the signature
  once: users grant the permissions again after that one update.
- The repository is private until launch, so the endpoint answers 404 until then and the menu
  shows "Update failed". That is expected.

## One-time setup

### Updater key (done 26 November 2026)

The key that signs updates. It is free and has nothing to do with Apple.

- Private key: `~/.tauri/hyperme-updater.key` on the owner's Mac, encrypted with a password.
- Password: login keychain, item `hyperme-updater-key`, account `hyperme`.
- Public key: `plugins.updater.pubkey` in `app/src-tauri/tauri.conf.json`.

**Back up the private key file and its password** (a password manager is fine). If the key is
lost, installed copies can never update again: users would have to download a new DMG by hand.
Never commit it, paste it into an issue, or put it in a cloud copy of the repository.

Made with:

```sh
cargo install tauri-cli --version 2.12.6 --locked
pw=$(openssl rand -hex 24)
security add-generic-password -U -s hyperme-updater-key -a hyperme -w "$pw"
cargo tauri signer generate --ci -p "$pw" -w ~/.tauri/hyperme-updater.key
unset pw
```

### Local signing identity (done)

`scripts/create-signing-identity.sh` made "HyperMe Local Signing", a self-signed certificate in
the owner's login keychain. Unsigned releases are signed with it, and the script refuses to
publish without it. **Back it up with the updater key** (Keychain Access > export as .p12): a new
identity would make every installed copy lose its permission grants on the next update.

### Apple Development certificate for local builds (free, optional)

The keychain lets a build read HyperMe's keys without a password prompt only if the build's
*partition* is on the key's list. A build signed by a certificate Apple issued has the partition
`teamid:<team id>`, the same for every build. A build without a Team ID (the local signing
identity, or ad hoc) has `cdhash:<hash of that build>`, new with every build, so after each
rebuild macOS asks for the login password before the first read (checked 28 November 2026: the
owner's HyperMe items listed up to 34 old build hashes). No access list or script change gets
around this; only a Team ID does.

A free Apple Development certificate gives local builds a Team ID; it needs only an Apple
account, not the paid Developer Program:

1. Xcode > Settings > Accounts > **+** > Apple Account, and sign in.
2. Select the account's Personal Team > **Manage Certificates…** > **+** > **Apple Development**.
3. `security find-identity -v -p codesigning` now lists `Apple Development: <name> (<id>)`.

`scripts/bundle-macos.sh` then signs with it on its own (or with `HYPERME_LOCAL_IDENTITY`) and
says which Team ID the build has. The first build signed with it asks once more for the keychain
and for Accessibility (a new signer); later rebuilds ask for neither. Releases keep the local
signing identity.

The measuring scripts (`scripts/gate-391.sh`, `scripts/hyper-spike.sh`) sign their test binary
the same way before they start it (`scripts/signing.sh` picks the identity for all three), so a
fresh `target/release/hyperme` reads the keys without a dialog that would block its main
thread. With no Team ID identity they say at start-up that a keychain dialog will appear and
the owner must answer it. Test copies only read the provider keys: their Settings refuse to save
one, and they never move an old per-key item into the shared one (issue 522).

### Apple Developer ID (deferred by the owner, 27 November 2026)

1. Enrol in the Apple Developer Program as an individual (developer.apple.com/programs).
2. In Xcode, Settings > Accounts > Manage Certificates, add a **Developer ID Application**
   certificate. It lands in the login keychain; `security find-identity -v -p codesigning` then
   lists `Developer ID Application: <name> (<team id>)`.
3. Make an app-specific password at account.apple.com (Sign-In and Security), and store the
   notarisation credentials in the keychain once:

   ```sh
   xcrun notarytool store-credentials hyperme-notary \
     --apple-id <apple id> --team-id <team id> --password <app-specific password>
   ```

   The release script reads the profile `hyperme-notary`; nothing is written to the repository.

## Making a release

1. Bump `version` in the root `Cargo.toml` (the app's version comes from there only; the
   numbering, including `-alpha.K` trial builds, is in [RELEASES.md](RELEASES.md)) and move the
   `[Unreleased]` entries in `CHANGELOG.md` under the new version. Merge that pull request.
   The bump also updates `Cargo.lock` and `spikes/flowbench/Cargo.lock`: flowbench keeps a
   lockfile of its own that names the workspace crates, and CI builds it with `--locked` (0.3.0
   failed CI until it did).
2. Run the idle check on the release commit against the previous release, and wait for it to
   be green (about 50 minutes on a hosted Mac; T-9 AC-4):

   ```sh
   gh workflow run idle-check.yml -f base=v<previous version> -f point=<release commit>
   ```

   The comparison of the candidate on the owner's Mac (`scripts/idle-compare.sh --record`, T-9
   AC-5) is a step of its own, which `scripts/version-gate.sh release` reads (R-5).
3. On an up-to-date, clean `master`:

   ```sh
   scripts/release-macos.sh --unsigned --notes notes.md --publish
   ```

   It runs fmt, clippy and the tests; the tests are CI's own command
   (`sh scripts/ci-quarantine.sh run macos`, then `report macos`), so the tests on
   `.config/quarantine.txt` are left out of the run that can stop the release, run on their own,
   and a quarantined test that fails is printed as a warning; then the doc tests, as CI's own
   step runs them. It needs cargo-nextest
   (`cargo install cargo-nextest --locked` or `brew install cargo-nextest`);
   `scripts/release-macos.sh --checks-only` runs the checks alone. It then builds HyperMe.app and signs it with the local identity;
   makes the DMG; signs the update; checks the app with `codesign`; and uploads a **draft**
   release `v<version>` with `gh`. The draft's notes add how to open an app that is not
   notarised (the same steps as the README).

   With Developer ID set up, drop `--unsigned`: the script then signs with the hardened runtime,
   notarises and staples the app and the DMG, and checks them with `spctl` and `stapler` too.
4. Open the draft on GitHub, read it, and publish it. Publishing is what makes the update visible
   to installed copies.
5. Tag check: `gh release view v<version>` shows the five files.

### Trial run

```sh
scripts/release-macos.sh --unsigned
```

Builds everything into `dist/` and uploads nothing. Without the local identity it signs ad hoc,
which is fine for a trial but never published.

### What users see with an unsigned build

macOS blocks the first open of an app that is not notarised. The user opens it once from
System Settings > Privacy & Security > **Open Anyway** (on recent macOS, right-click > Open no
longer offers this), or runs `xattr -dr com.apple.quarantine /Applications/HyperMe.app`. Later
updates from the menu install without this step.

Without a Team ID, each update also asks once for the login password, so the new build may read
HyperMe's provider keys: all of a service's keys share one keychain item (one prompt, not one per
key; `crates/hyperme-platform/src/keychain.rs`). Developer ID removes the prompt.

## Settings

All optional; none is a secret.

| Variable | Default |
| --- | --- |
| `HYPERME_SIGN_IDENTITY` | The only `Developer ID Application` identity in the keychain |
| `HYPERME_NOTARY_PROFILE` | `hyperme-notary` |
| `HYPERME_UPDATER_KEY` | `~/.tauri/hyperme-updater.key` |
