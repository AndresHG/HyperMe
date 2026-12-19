# The self-hosted runner on the owner's Mac

GitHub's hosted Macs can keep a job waiting for hours. Two Mac jobs of `ci.yml` can run on the
owner's own Mac instead, as a second user at low priority: `rust-macos` (Clippy and the tests on
macOS) and `swift-macos` (the native bubble's Swift tests). Issue 1058; the owner chose it on
17 December 2026.

Every other Mac job stays on GitHub's Macs: they open windows, install into /Applications, or
write TCC or the keychain, and the rig refuses any machine that is not a hosted runner
(`rig/probe/guard.sh`).

Steps marked **Your hands** need the owner: sudo, a password, or a token. Nothing here is run
for him.

## What keeps other people's code off the Mac

Three guards, each enough on its own for a fork's pull request:

1. **The picker** (`scripts/ci-mac-runner.sh`, the job "Pick the Mac runner") chooses the Mac only
   for a push, a manual run, or a pull request whose branch is in this repository, and only when
   the runner is online. A fork's pull request never gets the token it needs, and gets a hosted
   Mac.
2. **The workflow** itself sends a fork's pull request to a hosted Mac, whatever the picker said
   (the `runs-on` of both jobs).
3. **The runner's own guard** (`scripts/runner-job-started.sh`), which a workflow cannot change: it
   is installed owned by root and runs before every job. It refuses any job that is not
   `rust-macos` or `swift-macos` of this repository, and any pull request from a fork. A fork can
   rewrite its own copy of `ci.yml`; it cannot rewrite this.

And one setting, below: GitHub asks the owner to approve any outside contributor's run first.

What these do not stop: the code of **any branch of this repository** runs on this Mac, as the
user `ghrunner`. Only the owner and his sessions push here; keep it that way. The runner's user
cannot read the owner's home folder (step 1 closes it) and has no administrator rights.

## Setup

### 1. Your hands: the volume, the user, the Xcode licence

In Terminal, in a checkout of this repository:

```bash
sh scripts/runner-setup.sh sudo-1
```

It prints the commands, and runs none. Run them one at a time. They:

- make an APFS volume `GHRunner` with a **60 GB quota**, in the same container as macOS, for
  everything the runner builds or downloads (its work folder, Cargo, rustup, npm and temporary
  files);
- make a **standard user `ghrunner`** (not an administrator), hidden from the login window. It asks
  you for a password for it: make one up and keep it in your password manager;
- give the volume to that user alone;
- close your home folder to other users (`chmod 700`), so a job cannot read your files;
- accept the **Xcode licence** for every user, and run Xcode's first-launch setup.

### 2. Your hands: the registration token

On GitHub: the repository, **Settings → Actions → Runners → New self-hosted runner**, macOS,
ARM64. Copy the token from the `./config.sh` line (it is valid for one hour). Do not paste it into
a chat or a file.

### 3. The runner, as `ghrunner` (no sudo in the script)

The last two lines `sudo-1` printed copy the script where `ghrunner` can read it and run it as
that user, with the token:

```bash
cp scripts/runner-setup.sh /tmp/runner-setup.sh
```

```bash
sudo -u ghrunner -i env REG_TOKEN=<the registration token> sh /tmp/runner-setup.sh runner
```

**Your hands** (sudo and the token). It downloads the newest runner for macOS arm64, checks its
SHA-256 against the one GitHub published in the release notes, unpacks it in
`/Users/ghrunner/actions-runner`, and registers it for this repository with the label
`hyperme-mac` and its work folder on the volume.

### 4. Your hands: the service, the limits and the guard

Back as yourself:

```bash
sh scripts/runner-setup.sh sudo-2
```

It writes three files into a new temporary folder and prints the commands that install them:

- **The LaunchDaemon** `/Library/LaunchDaemons/com.hyperme.actions-runner.plist`. It starts the
  runner at boot as `ghrunner` (`UserName ghrunner`) with `Nice 10`, so your own work gets the CPU
  first, and `ProcessType Standard`. It restarts the runner if it stops. Not `Background` (issue
  1065): that also throttles timers and the disk, and the timed tests failed under it.
- **The runner's `.env`**: `CARGO_BUILD_JOBS=4` and `CARGO_INCREMENTAL=0`; Cargo, rustup, npm
  and caches on the volume; and the two hooks below. It leaves `TMPDIR` to macOS (`ghrunner`'s
  own per-user temporary folder), the one place the install tests count as a test place (issue
  1065). It is owned by root and
  locked (`chflags uchg`): `ghrunner` owns the runner's folder and could otherwise rename it away,
  and the hooks with it. To change it later, or before registering the runner again, unlock it
  first: `sudo chflags nouchg /Users/ghrunner/actions-runner/.env /Users/ghrunner/actions-runner/.path`.
- **The runner's `.path`**: Cargo's tools on the volume, then the system's. No Homebrew.

and the two hooks, owned by root in `/usr/local/libexec/hyperme-runner/`:

- `job-started.sh`, the guard above;
- `job-completed.sh`, which keeps the job's `target/` folders for the next job and deletes them
  only when together they pass 30 GB, and deletes temporary files on the volume older than a day,
  only inside the volume (issue 1065).

### 5. Your hands: the fine-grained token for the picker

The picker asks GitHub whether the runner is online. That needs a token:

1. GitHub → **Settings → Developer settings → Personal access tokens → Fine-grained tokens →
   Generate new token**.
2. Resource owner: you. Repository access: **Only select repositories → HyperMe**.
3. Permissions: **Repository → Administration: Read-only**. Nothing else. That is the only
   permission that lists a repository's runners; it cannot change anything.
4. Expiry: a year. When it expires, both jobs quietly go back to GitHub's Macs, and the picker's
   log says why.
5. Save it in the repository: **Settings → Secrets and variables → Actions → New repository
   secret**, name `MAC_RUNNER_TOKEN`.

Until this secret exists, both jobs run on GitHub's Macs as before.

### 6. Your hands: approval for outside contributors

The repository, **Settings → Actions → General → Approval for running fork pull request workflows
from contributors**: choose **Require approval for all external contributors**. GitHub then waits
for you before it runs any workflow from someone outside the repository.

### 7. The first run: check that both jobs pass on the Mac

The coordinator starts CI by hand on master (**Actions → CI → Run workflow**) and reads the run:

- "Pick the Mac runner" says `rust=["self-hosted","hyperme-mac"]` and the same for swift;
- `Rust (macOS)` and `Native bubble (Swift, macOS)` ran on this Mac (the runner's name is in the
  job's first lines), and both are green;
- the CI gate is green.

Then the same through a pull request, which is the path where the runner's guard reads GitHub's event
file: a throwaway pull request from a branch of this repository (any small change to a script
that `ci.yml` tests). Its `Rust (macOS)` job's "Set up runner" lines show
`Runner guard: rust-macos for pull_request on AndresHG/HyperMe may run here.`, both Mac jobs are
green on this Mac, and the CI gate is green. Close the pull request without merging.

**No login session.** A LaunchDaemon's user has no login session. The Swift job passed without
one on 18 December 2026 (PR run 50206076727): its panels and Metal renders work. Its one failure
in another run, a 60 ms glide that did not finish in 3 s, came from the Background priority, not
from a missing session (issue 1065).

## The first runs, and whether the runner is worth it (issue 1065)

The first runs on 18 December 2026 were red, and `MAC_RUNNER_JOBS` is `none` since:

- **Background priority.** `ProcessType Background` with `LowPriorityIO` throttles the CPU, the
  timers and the disk. Six timed Rust tests ran 3 to 10 times over their limits (history search
  5.2 s against 500 ms), one Swift glide never finished, and checkout, toolchain and Node took 20
  minutes before any compile. On this Mac, `taskpolicy -b` (the same throttling) failed two of
  those tests alone; `nice -n 10` failed none.
- **`TMPDIR` on the volume.** Five install tests and one dev-bundle test build a scratch bundle in
  the temporary folder and expect it to read as a test copy; the volume is not a test place.
- **Cold builds.** The hook deleted `target/` after each job, and GitHub's cache is not used here,
  so every Rust job compiled everything; the job hit its 45 minutes.

The fix: `ProcessType Standard` without `LowPriorityIO` (still `Nice 10`), `TMPDIR` left to macOS,
and `target/` kept between jobs: the checkout does not clean on this Mac, a step cleans all but
the two build folders, and `scripts/runner-clean-own-crates.sh` deletes this repository's own
crates so they compile again, as `rust-cache` does on GitHub's Macs. The timed tests keep their
limits: a factor large enough for Background would make them meaningless.

**To apply it (your hands)**, once this change is on master, from an up-to-date checkout (`sudo-2`
installs the hooks from the checkout you run it in), and when no job is running on the runner
(stopping it ends a running job): unlock the `.env` and `.path`, then run step 4 again
(`sh scripts/runner-setup.sh sudo-2` and the commands it prints), and restart the runner:

```bash
sudo chflags nouchg /Users/ghrunner/actions-runner/.env /Users/ghrunner/actions-runner/.path
```

```bash
sudo launchctl bootout system/com.hyperme.actions-runner
```

Then the commands `sudo-2` prints, which install the new files, lock them again and start it.

**Switching it back on.** `MAC_RUNNER_JOBS` stays `none` until a run on this Mac is fully green.
To try one: set it to `swift` (the lighter job, about 6 minutes), start CI by hand on master, and
check the run as in step 7; tell the coordinator before switching it on for good.

**Is it worth it?** Probably not for Rust. The repository is public, so GitHub's Macs cost nothing;
the runner was meant to shorten their queue, and issue 1058 already cut the hosted Mac jobs by
about 60%. This Mac has 10 cores and 16 GB and already carries a load of 12 to 17 from your own
work; at normal priority a 4-job build and 2 400 tests compete with it, at Background priority the
timed tests fail, and one runner takes one job at a time, so a slow Rust job holds every pull
request's Mac job. Swift is light and the better candidate. Bring Rust back only if GitHub's Mac
queue is still a real problem.

## Day to day

- **Send a job back to GitHub's Macs** without a pull request: the repository variable
  `MAC_RUNNER_JOBS` (**Settings → Secrets and variables → Actions → Variables**). `rust swift` is
  the default (both here), `rust` or `swift` keeps one, `none` sends both back.
- **The Mac asleep or away.** The runner is offline while the Mac sleeps. GitHub marks it offline
  after a short while; until then the picker can still choose it, and the job waits for the Mac
  (up to a day). To unblock a pull request, cancel its CI run and use **Re-run all jobs**: the
  picker asks again and chooses a GitHub Mac. Such a job is never re-run on its own
  (`rerun-cancelled.yml` re-runs only GitHub's Macs).
- **The display asleep (issue 1111).** AppKit runs no window animation while every display
  sleeps, so the bubble's glide test (`testARealGlideEndsThroughItsCompletion`) cannot pass then.
  This was confirmed in the power log and reproduced on this Mac on 19 December 2026. The Swift job first asks
  whether a display is awake (`scripts/ci-display.sh`). If none is, or it cannot tell, the job runs
  no tests here and `Native bubble (Swift, hosted Mac)` runs them on a GitHub Mac. The CI gate
  then counts only that job's pass. Nothing changes your power or lock settings. A display that
  falls asleep in the minutes the tests run still fails that one test; re-running the job asks
  again.
- **One job at a time.** One runner takes one job; the Rust and Swift jobs of a run, and those of
  several pull requests, wait their turn behind a slow one.
- **Slow while you work.** At `Nice 10`, a build takes longer when the Mac is busy. The timed
  checks (the speed tests, the replay suite under 10 s, the budget report's test) may then run
  slow; if one fails only here, set `MAC_RUNNER_JOBS` to send that job back and open an issue.
- **The Swift job empties the kept build.** Both jobs share one work folder, and the Swift job's
  checkout cleans it, so a Rust job after a Swift job on this Mac builds from cold. With
  `MAC_RUNNER_JOBS=swift` alone it does not matter.
- **Disk.** Everything the jobs make is on the `GHRunner` volume, at most 60 GB; the runner itself
  and its logs stay in `/Users/ghrunner`. `target/` is kept between jobs up to 30 GB, then
  deleted, and the next job builds from cold.

## Stop or remove it

Your hands, as yourself:

```bash
sudo launchctl bootout system/com.hyperme.actions-runner
```

starts nothing again until the next `launchctl bootstrap` (`sudo-2` prints it). To remove it for
good: on GitHub, **Settings → Actions → Runners → the runner → Remove**, then

```bash
sudo rm /Library/LaunchDaemons/com.hyperme.actions-runner.plist
```

```bash
sudo rm -r /usr/local/libexec/hyperme-runner
```

```bash
sudo sysadminctl -deleteUser ghrunner
```

```bash
sudo diskutil apfs deleteVolume GHRunner
```

and delete the `MAC_RUNNER_TOKEN` secret and the fine-grained token. Both jobs go back to
GitHub's Macs.
