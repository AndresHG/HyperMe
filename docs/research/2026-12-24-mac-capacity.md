# More Mac capacity for the checks: what a second computer can and cannot do, 24 December 2026

Research only: nothing was bought, installed, set up or changed. Two questions: may macOS run in a
virtual machine on a computer that is not Apple's, and what is the best way to give the project
more Mac capacity. Every source was read on 24 December 2026. **Read** means the publisher's own
page or document; **reported** means a search result or a third party, not confirmed at the source.

## 1. Answer

1. **No macOS on a computer that is not Apple's.** Apple's licence forbids it, in a virtual machine
   or not (section 2). It is out, whatever the technical state.
2. **A Windows or Linux computer does not shorten the Mac queue: 0 minutes.** Our Linux jobs wait
   6 seconds at the median. The jobs that wait need macOS (section 3).
3. **What shortens it is another Mac.** Best fit: a Mac mini kept for tests, as a runner for this
   repository's own branches only and on a network separated from everything else (sections 5 and 6).
   Confidence: high that it is allowed and can run the jobs that open no window. **Low to medium that
   those alone get a pull request green sooner**: they are 16% of the minutes, and the jobs that open
   the app would still wait for GitHub's Macs until the rig's guard changes. A pilot decides it.
4. **Free, and worth asking first:** Namespace's open-source programme. Its Macs are not in anyone's
   home. How its by-the-minute Macs meet Apple's leasing terms (section 2), whether it accepts the project, and whether its Macs are included, is unknown.

## 2. The licence

| Question | What the licence says | Where |
| --- | --- | --- |
| macOS on a non-Apple computer | Not permitted: you agree not to "install, use or run the Apple Software on any non-Apple-branded computer", nor to enable others to | macOS 27, section 2J ([PDF](https://www.apple.com/legal/sla/docs/macOS27.pdf), EA2005); the same in macOS 26 ([PDF](https://www.apple.com/legal/sla/docs/macOSTahoe.pdf), EA1955). Read |
| macOS virtual machines on a Mac | Up to **two** more copies per Mac you own or control that already runs macOS, for software development, testing during development, macOS Server or personal non-commercial use. macOS 27 adds "except as otherwise provided in writing" by Apple. Not for time-sharing or similar services | Section 2B(iii), both. Read |
| Renting a Mac | Allowed for developer services, continuous integration named, for at least 24 hours in a row and with sole use of that Mac. macOS 27 adds "except as otherwise provided in writing" by Apple. **Services that sell Macs by the minute do not say on the pages read how they meet this: ask before signing up** | Section 3A, both. Read |
| Xcode and Apple's SDKs elsewhere | Authorised only on an Apple-branded product running macOS; using the SDKs separately on other hardware is expressly prohibited | Xcode and Apple SDKs Agreement, opening note, 2.5 and 2.7 ([PDF](https://www.apple.com/legal/sla/docs/xcode.pdf)). Read |

The last row also closes the side door of building the Mac app on Linux: Rust says linking for macOS
[may need Xcode or the macOS SDK](https://doc.rust-lang.org/nightly/rustc/platform-support/apple-darwin.html).

What would be missing there anyway: macOS 27 supports only Apple silicon Macs
([list](https://support.apple.com/127255), read), so there is no supported graphics, microphone
or permission behaviour to test, and a green check would say nothing about a user's Mac.

## 3. What holds us back, measured

GitHub's records of this repository, 22 December 00:00 to 24 December 20:17 UTC (68 hours): 1,439 runs
of every workflow except the three reporting ones, all attempts: 7,192 distinct jobs in 1,423 runs (8,037 records; a
partial re-run repeats its finished jobs, counted once here). Three days
before and after a release, so busier than usual. Wait is from a job's creation to its start, and
counts only jobs that started.

| | Jobs that ran | Minutes of work | Wait, median | Wait, 90th percentile | Cancelled without a machine |
| --- | --- | --- | --- | --- | --- |
| GitHub's Macs | 391 | 4,545 | 16.4 min | 62.7 min | 684 |
| GitHub's Linux | 4,002 | 4,379 | 0.1 min | 0.5 min | 120 |
| The project's own Mac runner (Swift job only) | 77 | 330 | 0.1 min | 4.5 min | 6 |

The 684 are not all GitHub's fault: newer pushes and people cancel waiting jobs too, and the records
do not separate them. The wait leaves those jobs out, so it is on the low side.

**The records point to GitHub's supply, not to the limit of five Macs.** GitHub allows five macOS jobs at once on Free, Pro and
Team ([limits](https://docs.github.com/en/actions/reference/limits), read). In the 2,736 minutes with
at least one Mac job waiting:

| Our Mac jobs running at that moment | 0 | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- | --- |
| Minutes | 641 | 844 | 709 | 395 | 127 | 20 |
| Share | 23% | 31% | 26% | 14% | 5% | 1% |

So asking GitHub Support for a higher limit, or paying for a plan, would probably not fix the wait we see.
Two things
could blur this, and neither changes the answer: leaving out the live rig, which waits by our own
rule, gives 21% with none running and 1% with five; counting the hosted Mac jobs of the account's
other repositories gives 18% and 1%.

Where the Mac minutes go, and what a faster Mac would change (median of green jobs):

| Job | Total minutes | Median | What it is made of |
| --- | --- | --- | --- |
| End to end | 1,378 | 26.4 | 24 to 25 min of driving the app, 2 to 4 of building: a faster Mac barely helps, a second one does |
| Rust (macOS) | 583 | 11.4 | Nearly all compiling and tests: a faster Mac helps |
| Live rig | 440 | 24.5 | Mostly driving the app |
| Rig build | 410 | 6.7 | Mostly compiling |
| App start | 408 | 7.1 | 3 to 10 min of building, 2 of checks |
| Page images and bubble renders | 386 | 10.0 and 6.3 | Rendering, compared with references made on `macos-26` |
| Swift tests and quick panel renders, hosted | 253 | 4.1 to 11.8 | Compiling and tests |
| Everything else (updates, releases, idle, mutants, probes) | 687 | | |

Two kinds of job open no window and could move: Rust and the Swift tests, 713 hosted minutes, **16%** of
the total. The quick panel's renders stay on GitHub's Macs, because fonts draw differently elsewhere;
each Swift run on another Mac still needs that short hosted job. The rest open the app or are compared
with images made there, and `rig/probe/guard.sh` refuses any machine that is not GitHub's.

**Speed.** The only comparison with a job of our own is the Swift one, whole job, green runs: median
2.4 min on the project's Mac runner (62 runs, 1.3 to 15.4, slow when that Mac is busy; it leaves out the renders, and
8 runs under a minute that handed the tests over are not counted) and 11.4 min
on GitHub's Macs (11 runs, 9.0 to 15.0; 3-core M1, 7 GB,
[reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), read). No M4 or
M6 was measured, and the Rust job has never been green off GitHub's Macs.

## 4. What a Windows or Linux computer is good for

| Use | What it saves | Verdict |
| --- | --- | --- |
| Take over our Linux jobs | Nothing: 6 s of wait, free on a public repository, 20 jobs at once | No |
| Threads run Clippy and tests there over SSH, instead of on a contributor's Mac | Load on that Mac. **Not measured:** nobody records local builds. One clean test build was 139 s of wall time and 628 s of processor ([8 December](../results/2026-12-08-build-and-check-speed.md)). 1,628 of the 1,954 Mac tests also ran on Linux that day (83%); code behind `cfg(target_os = "macos")` is not even compiled there | Useful, modest |
| Shared build cache (sccache) | Results for Linux do not serve macOS. Measured on one Mac on 8 December: no gain (119 s with a full cache, 102 s without). Programs, which include every test program, [cannot be cached](https://github.com/mozilla/sccache) | No |
| Send a Mac's compiling to it (sccache's distributed mode) | Mac clients are supported but have had "significantly less testing" ([guide](https://github.com/mozilla/sccache/blob/main/docs/DistributedQuickstart.md)); C code and linking need Apple's SDK, which may not be used there | No |
| HyperMe for Windows, later | GitHub has free Windows machines for builds and tests (4 cores, 16 GB). A real one gives what they lack: a person's screen, microphone and keyboard | Yes, its best use |

WSL2 needs Windows 10 build 19041 or later, or Windows 11
([Microsoft](https://learn.microsoft.com/en-us/windows/wsl/install)). By default it mounts the
Windows drives inside Linux ([settings](https://learn.microsoft.com/en-us/windows/wsl/wsl-config)):
convenient, not a wall. Code that is not trusted needs a separate machine or virtual machine.

## 5. A runner on a public repository

GitHub is plain about it ([secure use](https://docs.github.com/en/actions/reference/security/secure-use),
read): self-hosted runners should almost "never be used for public repositories", because anyone can
open a pull request, and they "can be persistently compromised by untrusted code in a workflow". Its
[setup page](https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/add-runners)
recommends them only for private repositories. Deleting the runner after each job is a partial
answer: GitHub does not guarantee that it only ever takes one.

So, by risk:

1. **SSH from the Mac to the second computer, no runner: preferred for a Windows or Linux machine.**
   GitHub knows nothing about it. It accepts one key, only from the local network, with no port
   opened in the router and no keys or accounts of anyone's on it.
2. **A runner only for this repository's own branches.** The three guards in
   [RUNNER.md](../RUNNER.md) already do this: the picker, the workflow, and a root-owned hook that
   refuses forks. Approval for every outside contributor is on (`all_external_contributors`, read
   from the repository's settings). They leave one hole: whatever is pushed to a branch here
   runs there, a bad dependency included. Dependabot's branches live in this repository
   too. Today its runs normally go to GitHub's Macs, because GitHub gives them no access to the
   picker's token, but the guard itself would let them in: a new runner's guard must refuse them. It also needs:
   - a network of its own (a guest network or VLAN) that cannot reach the other devices, and no
     port opened: a runner only needs
     [outgoing HTTPS](https://docs.github.com/en/actions/reference/runners/self-hosted-runners);
   - no personal account, key, mail or file on the machine, and a user without administrator rights;
   - for the jobs that open the app, a virtual machine that is thrown away after each job.
3. **A runner that takes pull requests from forks: never.**

A rented Mac removes the risk to a home network. The other rules still apply.

## 6. Ways to get more Mac

"Our three days" is the 4,545 hosted minutes of section 3 at that price, with **no** allowance for a
faster machine. No speed-up was measured, so none is assumed.

| Option | Price | macOS | Screen, microphone, permissions | Setup and upkeep | Speed for our jobs | Risk |
| --- | --- | --- | --- | --- | --- | --- |
| **Today:** GitHub's free Macs, plus the project's runner for Swift | 0 | 26 (label `macos-26`); a 27 toolchain label exists | Virtual screen; our rig grants permissions and adds a virtual microphone. No real microphone | None; the queue is watched by hand | Rust 11.4 min, end to end 26.4, wait 16 to 63 | None for a home |
| macOS on a non-Apple computer | n/a | n/a | n/a | n/a | n/a | **Forbidden by the licence** |
| Windows or Linux computer | Its own price | None | None for Mac | Medium | 0 min off the queue | Low by SSH |
| **New Mac mini M6**, 12 cores, 16 GB | From 1,069 € with VAT (Apple's online store, read), plus a monitor or display adapter and a USB microphone | 26 not checked for the M6; 27 yes | Real screen (needs a monitor or an adapter, untested), a USB microphone, permissions granted once by hand | A day or so for a person, then updates, disk and a watch on it | Not measured. 12 cores against 3 | Home network: section 5 |
| Mac mini M4, second-hand, 10 cores, 16 GB | About 740 to 750 € (Back Market, reported) | 26 and 27 ([26](https://support.apple.com/en-us/122867), [27](https://support.apple.com/127255), read) | As above | As above | Not measured | As above |
| Mac mini M5 Pro, 15 cores, 24 GB | From 2,019 € (read) | As the M6 | As above | As above | Not measured; more than we need | As above |
| Two macOS virtual machines on a Mac you own | No licence fee from Apple. The usual tool, [Tart](https://github.com/cirruslabs/tart/blob/main/LICENSE), allows internal use free | That of the Mac or earlier | Virtual screen; slow for frame rates (#1206); microphone unverified | More: images of 60 to 80 GB each (#1206) | Two jobs at once if memory allows: 24 GB or more advised (our estimate) | Best isolation on one's own machine |
| Rented Mac mini, Green Mini (Netherlands) | From 85 € a month plus VAT for an M6, 74 € for an M4, no long commitment ([prices](https://www.greenmini.nl/products/), read) | Not stated | Full administrator access; screen access not stated; no microphone | As one's own, without the hardware | As the same model | None for a home |
| Rented, Scaleway (France) | 149 € a month or 0.22 € an hour before tax for an M4, 24 hours minimum (reported; its page refused us) | Not confirmed | Not confirmed | As above | Not measured | None for a home |
| Rented, AWS M4 | About $1.35 to $1.48 an hour in Europe, some $1,000 a month (reported); [24 hours minimum](https://aws.amazon.com/ec2/instance-types/mac/) (read) | Not confirmed for the M4 | No microphone | High | Not measured | None for a home |
| GitHub's larger Macs (5-core M2, 14 GB; or 12-core Intel) | $0.102 or $0.077 a minute, also on public repositories ([prices](https://docs.github.com/en/billing/reference/actions-runner-pricing), read), plus an organisation on Team at $4 a user a month. Our three days: $464 or $350 | 26 | As today | Moving the repository to an organisation | Not measured | None. Shares the same limit of five |
| **Namespace** | 6 cores: about $0.06 a minute prepaid, $0.09 otherwise. An [open-source programme](https://namespace.so/opensource) sponsors compute, on application; it does not say whether Macs are included, or how much. Our three days: $273 to $409 | 14, 15, 26, 27 | A virtual machine; whether our permission setup works there is unknown | Low: change a label. Its app gets access to the repository | Not measured | None for a home; a third party |
| WarpBuild | $0.08 a minute. Our three days: $364 | 14, 15, 26 | Unknown | Low; personal accounts not stated | Not measured | As above |
| Depot, Blacksmith | $0.08 a minute | 15, 26, 27 | Unknown | **Organisations only**, not a repository of a personal account | Not measured | As above |

Sources of the last three rows, all read: Namespace [prices](https://namespace.so/pricing),
[macOS](https://namespace.so/docs/platform/compute/macos) and
[personal accounts](https://namespace.so/docs/solutions/github-actions); WarpBuild
[runners](https://www.warpbuild.com/docs/ci/cloud-runners); Depot
[overview](https://depot.dev/docs/github-actions/overview); Blacksmith
[quickstart](https://docs.blacksmith.sh/introduction/quickstart.md).
Cirrus Runners [takes no new customers](https://cirruslabs.org/).
Self-hosted runners cost nothing at GitHub; a fee of $0.002 a minute announced for March 2026 was
[postponed](https://github.com/resources/insights/2026-pricing-changes-for-github-actions) and never
covered public repositories. MacStadium shows no price without an account; MacinCloud's page refused us.

**How much one Mac mini would take.** Two bounds, all at the speed of GitHub's Macs (the project's own
Swift runs are counted at the hosted length); a faster machine needs less. The lower one is the work
that ran; the upper one adds every job cancelled while waiting, at its usual length, though many had
been replaced by a newer push.

| | Work that ran | With every cancelled job |
| --- | --- | --- |
| All Mac jobs | 1.3 Macs without a pause | 3.2 |
| Only Rust and the Swift tests | 0.4 | 0.8 |

So one mini can carry those two. It **cannot replace GitHub's Macs**: it adds to them.

A bought M6 costs about ten months of the rented one (1,069 € with VAT against 85 € plus VAT).

## 7. Recommendation

1. **A Mac mini kept for tests, instead of a Windows computer if only one is bought.** It is the only
   option that covers both needs: more Mac capacity, and a real screen and microphone for the
   checks a hosted machine cannot do. The second is the surer gain; the first is for the pilot to
   show. Whoever wants proof before buying can rent one for a month (74 € or 85 € plus VAT). If macOS
   virtual machines are meant from the start, 24 GB of memory and 512 GB of disk; Apple sells that M6, but we could not read its price.
2. **Apply to Namespace's programme meanwhile.** Asking is free; ask too how it meets
   Apple's 24-hour leasing term. If it takes us and includes Macs, it could relieve the queue; not the microphone or the timing tests.
3. **If the second computer is Windows anyway:** SSH only, Linux checks for threads now and HyperMe
   for Windows later. No GitHub runner on it.
4. **Not worth it now:** GitHub's larger Macs, AWS, a paid GitHub plan for its own sake, sccache.

Proposed rule for the pilot, written before any run. Two weeks with `rust-macos` and `swift-macos`
on the mini (the picker, guard and setup script exist; its label and the guard's text need a
small change). Swift already runs off GitHub's Macs, so the pilot mainly tests Rust. Keep it as a runner if both hold: at least 95% of its jobs end without a failure caused
by the machine, and the median time from a pull request being ready to **all its required checks green**
falls by at least a quarter against the two weeks before. The Rust result alone does not count: it
could come sooner while the pull request still waits for the rest. If only the first holds, the next
step, as a change of its own with a security review, is to move the jobs that open the app to throwaway
virtual machines there, and to measure again.

## 8. Not known

- How long Rust, end to end and App start take on an M4 or M6. A rented month would tell.
- How many builds threads run locally, and for how long. Without it, the gain of a Linux machine is
  a guess.
- Whether AppKit animates on a Mac mini with no monitor, with or without an adapter. The Swift tests
  need an awake display (#1111).
- Whether a microphone works inside a macOS virtual machine.
- Whether macOS 26 can be installed on an M6. The approved images are made on `macos-26`, so a
  runner on macOS 27 could not check them.
- Whether Namespace would take the project, and how the by-the-minute services meet Apple's leasing
  terms.
