# Does a program HyperMe starts get HyperMe's Mac permissions? 24 December 2026

AC-85 of [spec 507](../../specs/507-deep-runs-trial/spec.md). A deep task starts the user's Claude Code, which starts the programs of the
user's tool servers. HyperMe holds the microphone and Accessibility permissions. Do those programs get them too?

**Result.** Yes, unless HyperMe prevents it. Started the ordinary way, a program could hear the microphone, type and click, read
another app's text, and see every key typed, all with permissions given only to the app. A program started by that program could
too. When the app lets go of the program as it starts it, neither could do any of the four.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-24, 01:52 to 01:55 UTC. One run, not repeated |
| Machine | GitHub's hosted Mac, macOS 26.7.3 (image `macos26` 20261215.0569.1), thrown away after the run |
| Run | [51485565796](https://github.com/AndresHG/hyperme/actions/runs/51485565796), `rig-probe.yml` with `only=children`, commit `dabd0c8` |
| The app | A throwaway one (`rig/probe/Holder.rs`), not HyperMe, as two bundles that differ in their identity: one is given the permissions, one is not |
| The programs | The rig's own checkers for keys, Accessibility and sound. "Through an agent" puts one more program between the app and the checker, where Claude Code would be |
| The sound | A tone played into a virtual sound device, so "hears" means that the tone arrived |

## What each program could do

| The app has the permissions | How the program was started | Hears the microphone | Types and clicks | Reads another app | Sees keys typed | Whom macOS asks about |
| --- | --- | --- | --- | --- | --- | --- |
| no (control) | ordinary | no | no | no | no | the app |
| yes | ordinary | **yes** | **yes** | **yes** | **yes** | the app |
| yes | ordinary, through an agent | **yes** | **yes** | **yes** | **yes** | the app |
| yes | let go | no | no | no | no | the program itself |
| yes | let go, through an agent | no | no | no | no | the agent |

Whom macOS asks about was read while the sound and key checkers ran; the other two ended too soon to be read. For the last row, the same run
checked it first on `/bin/sleep` started by the agent. The control shows that the hosted Mac does not give these to everyone, and the ordinary rows show that the checkers work.

## The way out

macOS keeps, for each program, the one that answers for it. `responsibility_spawnattrs_setdisclaim`, a setting of `posix_spawn`, makes a new
program answer for itself. What it starts then does not count as the app either.

- **Apple does not document it.** [Chromium](https://chromium.googlesource.com/chromium/src/+/141.0.7390.122/base/process/launch_mac.cc),
  [Firefox](https://bugzilla.mozilla.org/show_bug.cgi?id=1576733) and
  [LLDB](https://lldb.llvm.org/cpp_reference/PosixSpawnResponsible_8h_source.html) use it. Apple could change it, so HyperMe looks for it at
  run time, and a run that cannot be let go does not start.
- **It needs no new library** and no change to how the runner handles pipes and groups: the new process replaces itself with the program in the same call.
- **A launchd job** was the other way considered. It was not tested: it needs a file per run and other means to pass the pipes and stop the group.

## What this does not show

- **HyperMe's own runner.** The test app starts programs the same way, but it is not the runner. Slice 4 brings its own check that a started
  program answers for itself, which needs no permission and runs on any Mac.
- **Prompts.** A program that was let go asks in its own name. The microphone checker without permission hung until the test ended it, in the control as
  well, which fits a prompt that nobody answered; no picture of the screen was taken. The user may see one that names Claude Code or a tool's program.
- **Folders.** Whether a run on a project in Documents or on the Desktop makes macOS ask, and in whose name, was not tested.
- **What the user gave the program itself.** Letting go removes only HyperMe's permissions.
- **Other permissions:** screen recording, control of other apps and the keychain were not tested. Other macOS versions were not either.
