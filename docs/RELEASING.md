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
- While a meeting is open an update waits (spec 1293, R-17). What was downloaded stays in memory, so a quit
  leaves the app as it was; once the meeting has closed the update that was pressed is installed and
  HyperMe restarts. The menu line says why it waits (`State::Waiting` in `app/src-tauri/src/update.rs`).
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

## The release rehearsal (before every release)

`.github/workflows/release-rehearsal.yml` (T-10 of the
[test-system plan](plans/2026-12-10-test-system.md)) rehearses the release on a clean hosted Mac,
from the candidate's commit, and publishes nothing. Start it by hand on the commit you will
release (after the version bump is merged): `gh workflow run release-rehearsal.yml --ref master`.
It also runs on pull requests that change the release path.

What it does:

1. Makes a throwaway "HyperMe Local Signing" (`scripts/release-rehearsal.sh identity`, through
   `scripts/create-signing-identity.sh`) and a throwaway updater key, both gone with the runner.
2. Runs the real `scripts/release-macos.sh --unsigned --skip-checks --rehearse`: every step of
   `--unsigned --publish` (the clean tree, the local identity and its Authority, the release
   guard on the binary, the DMG, the signed update, `latest.json`, `SHA256SUMS`) but the upload.
   `--rehearse` refuses `--publish`, refuses the real key's path, never reads the keychain and
   never calls `gh`. The checks (fmt, clippy, tests) are skipped: CI ran them on that commit.
3. Checks what it made (`scripts/release-rehearsal.sh run`): the five files, `SHA256SUMS`,
   `latest.json` field by field (this version, the archive's URL in release `v<version>`, the
   `.sig` file's own text), a version above every published tag, the archive signed by the
   throwaway key and not the real one, no replay or rig symbol in the shipped binary, the local
   identity's signature, the DMG holding the archive's very app, and Tauri's own updater, with
   this app's settings, installing the archive with its own signature.
4. Installs the app from the DMG into a temporary Applications folder, starts it with `open` on a
   runner with no grants, and checks it stays up 60 seconds, names the missing permissions
   (#692), quits on request, leaves no helper process and writes no crash report.
5. Runs T-8's update test (`update-test.yml`) on that very archive, from the newest published
   release.

Each part writes its line for the candidate record. Bring them in with
`sh scripts/candidate-record.sh fetch <run link>`, which checks that the run is this workflow's,
started by hand, finished, and of that commit, and writes `passed` only from a run that
concluded success; then commit `docs/results/candidates/<commit>.md` by pull request.

The rehearsal does not run the runner's idle check (`idle-check.yml`, T-9): that is "Making a
release" step 2, started on its own; issue 958 holds whether the rehearsal should call it.

### Rehearsing a given commit

A hand-started run rehearses the head of the branch it is started on, and its record lines are
that commit's. To rehearse an exact commit, put a branch on it (a branch, never a tag: a `v*` tag
would read as a published version) and start the run there:

```sh
commit=<the candidate's full commit>
git push origin "$commit:refs/heads/rehearse/$commit"
gh workflow run release-rehearsal.yml --ref "rehearse/$commit"
gh run list --workflow release-rehearsal.yml --branch "rehearse/$commit" --limit 1 --json url -q '.[0].url'
# wait for that run to finish, then:
sh scripts/candidate-record.sh fetch <that run's link>
sh scripts/candidate-record.sh check "$commit" <that run's link>
git push origin --delete "rehearse/$commit"
```

`fetch` appends the `rehearsal` and `update-test` lines to
`docs/results/candidates/$commit.md`; commit that file by pull request. `scripts/version-gate.sh`
calls `check` again for each line (R-5, R-6), so a line copied by hand or from another commit's
run reads red.

Only a commit that holds the rehearsal itself (`--rehearse` in `scripts/release-macos.sh`,
`scripts/release-rehearsal.sh`, this workflow) can be rehearsed: the run uses that commit's own
release script, never a newer one's. A candidate older than the rehearsal has no rehearsal
line; to get one, the candidate moves to a commit that holds it.

### What the rehearsal cannot prove, and how release day covers it

The rehearsal signs with keys it makes and throws away, and uploads nothing. Three things are
therefore checked only by a person, on release day, in this order:

1. **The real signing identity.** The release script refuses to publish a bundle whose Authority
   is not "HyperMe Local Signing", but only the owner's keychain holds the real one, whose
   certificate every earlier version was signed with. After `scripts/release-macos.sh --unsigned
   --notes notes.md --publish` (below), before publishing the draft, mount the DMG
   (`hdiutil attach -readonly dist/v<version>/HyperMe_<version>_aarch64.dmg`) and compare the
   certificate with the previous release's: `codesign -d --extract-certificates=/tmp/new
   "/Volumes/HyperMe <version>/HyperMe.app"`, the same for the installed previous version into
   `/tmp/old`, then `shasum /tmp/new0 /tmp/old0` gives one hash twice. A different certificate
   would make every installed copy lose its permission grants on the update. Then
   `hdiutil detach "/Volumes/HyperMe <version>"`.
2. **The real updater key.** The signature must verify against the public key every installed
   copy holds. On the owner's Mac: `cat dist/v<version>/HyperMe_<version>_aarch64.app.tar.gz.sig |
   base64 -d | sed -n 2p | base64 -d | xxd -s 2 -l 8 -p` gives the signature's key id, and
   `jq -r .plugins.updater.pubkey app/src-tauri/tauri.conf.json | base64 -d | sed -n 2p | base64 -d
   | xxd -s 2 -l 8 -p` the app's; they must be equal. The release script signs with
   `--app-version`, which the rehearsal proved the updater accepts.
3. **GitHub's release upload.** `gh release view v<version>` shows the five files, and the draft's
   `latest.json` is the one in `dist/v<version>/` (`gh release download v<version> -p latest.json
   -O - | diff - dist/v<version>/latest.json`). After publishing, an installed copy of the
   previous version finds the update from **Check for updates…** and installs it (the owner's
   fifteen minutes, with the first-launch permission prompts clicked as a user would).

Two parts of the release script the rehearsal skips, which the real run does on its own: the
rehearsal runs with `--skip-checks`, so the release's own fmt, clippy and test run happens first
on release day (CI ran the same checks on the commit), and it reads the updater key's password
from the environment, so the release's read of it from the keychain is first tried on release
day too. Either one failing stops the release before anything is uploaded.

## Making a release

1. Bump `version` in the root `Cargo.toml` (the app's version comes from there only; the
   numbering, including `-alpha.K` trial builds, is in [RELEASES.md](RELEASES.md)) and move the
   `[Unreleased]` entries in `CHANGELOG.md` under the new version, headed
   `## [x.y.z] - not yet released`. Merge that pull request. The date is written only after
   publishing (step 4), in the pull request that adds the version's upgrade fixture
   (`.github/workflows/upgrade-fixtures.yml`, made on a hosted Mac): `upgrade_fixtures.rs` reads
   `CHANGELOG.md`, and a dated version with no fixture turns it red (PR 989, undone by PR 991;
   issue 994). A commit from before issue 994's fix of `sample_store.rs` (0.3.1 and older) fails
   a test when its folder's path contains "private" (`/private/tmp` and the like): rehearse or
   build such a commit in a folder outside that path.
   The bump also updates `Cargo.lock` and `spikes/flowbench/Cargo.lock`: flowbench keeps a
   lockfile of its own that names the workspace crates, and CI builds it with `--locked` (0.3.0
   failed CI until it did).
   Then rehearse that commit ("The release rehearsal", above) and bring its lines into the
   candidate record; `scripts/version-gate.sh release` reads them (R-5).
2. Run the idle check on the release commit against the previous release, and wait for it to
   be green (about 50 minutes on a hosted Mac; T-9 AC-4). Then write its link as the
   candidate's `idle-compare` line; `scripts/version-gate.sh release` checks the run itself (R-5,
   `scripts/candidate-record.sh check-idle`: started by hand, green, the candidate measured
   against the previous release, from a commit whose `scripts/` and `.github/` are the
   candidate's). Its artifact is kept 14 days; after that, run it again.

   ```sh
   gh workflow run idle-check.yml -f base=v<previous version> -f point=<release commit>
   # when it is green:
   echo "idle-compare passed <that run's link>" >> docs/results/candidates/<release commit>.md
   ```

   The comparison on the owner's Mac (`scripts/idle-compare.sh --record`, T-9 AC-5) writes the
   same line with its report as evidence, when it can run.
3. Write the candidate's records by one pull request that changes only `docs/results/` (the
   rehearsal's and the idle check's lines, the hands-on table, the owner's exceptions in his own
   words, one `exception R-<n>:<cause>` line for each cause he accepted, as the gate prints it;
   [the format](results/candidates/README.md)), and run the gate on the candidate until it exits 0:

   ```sh
   sh scripts/version-gate.sh --version <version> --steps docs/results/<version, dots as dashes>-hands-on-steps.md --commit <candidate>
   ```

   **The released commit and the rehearsed one** (#973). The records pull request always lands
   after the rehearsed commit, and specs, theme files and test-system scripts merge all the time,
   so `master` is never the candidate itself. The rule: the commit released must contain the
   candidate and may differ from it only in what does not ship. That is documentation as
   `scripts/ci-docs-only.sh` reads it (never a document the build reads, never Rust), and the
   test-system paths `scripts/release-may-differ.txt` lists. Never `app/`, `crates/`, `Cargo.toml`,
   `Cargo.lock` or any other root file but Markdown, `CHANGELOG.md` (a test reads it), `.cargo/`, `.config/`, the scripts that build,
   sign, check or publish the release, or the gate's own files and inputs (`version-gate.sh`, that
   list, `ci-docs-only.sh`, `candidate-record.sh`, `hands-on.sh`, `rig-ledger.sh`,
   `nightly-jobs.txt`, `provider-files.txt`), whatever that list says. The gate runs from the
   released tree, so a change to it could judge itself; the list is read as the candidate has it.
   Anything else makes a new candidate, rehearsed again. The release script holds the rule: it refuses to publish otherwise, and refuses an
   untracked file under `docs/results/` (the gate would read a record the release lacks).
4. On an up-to-date, clean `master`:

   ```sh
   scripts/release-macos.sh --unsigned --notes notes.md --publish --candidate <candidate>
   ```

   Before anything else is built it runs the version gate on the candidate, with
   `--release-head HEAD` for the rule above, and stops on any exit but 0: every question green,
   or red and excepted by the owner in the candidate's record. `--rehearse`, `--checks-only` and
   a build without `--publish` never run the gate. Then it runs fmt, clippy and the tests; the tests are CI's own command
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
5. Do the release-day checks of "What the rehearsal cannot prove" (above), 1 and 2, then open the
   draft on GitHub, read it, and publish it. Publishing is what makes the update visible
   to installed copies.
6. Tag check: `gh release view v<version>` shows the five files.
7. After publishing, two changes, in one pull request or two:
   - the workspace version moved past the published one, as a working number (the next patch:
     `version` in the root `Cargo.toml`, then `Cargo.lock` and `spikes/flowbench/Cargo.lock`;
     no heading in `CHANGELOG.md`). The release rehearsal refuses a version that is not above
     the newest published one (`version-new`), so until this merges every pull request that
     starts the rehearsal is red (0.3.1, issue 996). It needs no hosted Mac, so it can go first.
     The working number is not a promise: the owner names the next release when it is cut, and
     step 1 sets it then;
   - the version's upgrade fixture and its date in `CHANGELOG.md`, together (step 1).

### Trial run

```sh
scripts/release-macos.sh --unsigned
```

Builds everything into `dist/` and uploads nothing. Without the local identity it signs ad hoc,
which is fine for a trial but never published.

### What users see with an unsigned build

macOS blocks the first open of an app that is not notarised. The user opens it once from
System Settings > Privacy & Security > **Open Anyway** (on recent macOS, right-click > Open no
longer offers this). We don't offer the Terminal command that takes macOS's quarantine mark off: it
skips a check of macOS (25 December 2026). Later updates from the menu install without this step.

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
