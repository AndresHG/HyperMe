# Quick panel: memory and CPU of the native panel (spec 1049, AC-14)

- Candidate: 272bcbd2ffa276c89b3a18c5fa27ff5ef97a3be5
- Panel idle: <https://github.com/AndresHG/HyperMe/actions/runs/51827106968>, a rig build on a GitHub-hosted Mac
- Idle check against 0.3.4: <https://github.com/AndresHG/HyperMe/actions/runs/51827084994>, normal builds

## The panel, open and closed again

### The quick panel's memory and CPU (spec 1049 AC-14, #1458), 2026-12-25

- Machine: VirtualMac2,1, macOS 26.7.3, GitHub-hosted
- Build: one rig build of commit 272bcbd2ffa276c89b3a18c5fa27ff5ef97a3be5, not the released app; every column is from it
- Rounds: 3 a side, 100 s a reading, 30 s to settle; no pointer or key event posted; the morning card moved to another day
- Not here: never opened, against the previous release (idle-check.yml, on normal builds)
- Memory: the footprint of the app and its WebKit helpers together

| Panel | Round | Hyper alone | Open | 30 s after it closed | CPU alone | CPU open |
| --- | --- | --- | --- | --- | --- | --- |
| web | 1 | 50.4 MB | 57.6 MB | 55.8 MB | 0.110% | 0.200% |
| native | 1 | 51.0 MB | 54.0 MB | 54.1 MB | 0.140% | 0.210% |
| native | 2 | 50.9 MB | 54.0 MB | 54.0 MB | 0.160% | 0.180% |
| web | 2 | 50.9 MB | 57.2 MB | 55.5 MB | 0.170% | 0.250% |
| web | 3 | 50.9 MB | 57.0 MB | 56.2 MB | 0.150% | 0.170% |
| native | 3 | 50.8 MB | 54.1 MB | 54.1 MB | 0.150% | 0.200% |

web, median: open grows the app by 6.3 MB, 5.3 MB left 30 s after it closes, CPU +0.080 points
native, median: open grows the app by 3.1 MB, 3.2 MB left 30 s after it closes, CPU +0.050 points
CPU alone read from 0.110% to 0.170% over the rounds: a CPU verdict within that spread may be chance

verdict: RED (over 2 MB left 30 s after it closes; CPU with it open over 0.02 points above Hyper alone)

## Never opened, against 0.3.4 (read the memory difference against 1 MB)

### Idle comparison (T-9), 2026-12-25

- Machine: VirtualMac2,1, macOS 26.7.3
- Before: a7c8e667 (/Users/runner/work/_temp/apps/base/HyperMe Dev.app)
- After: 272bcbd2 (/Users/runner/work/_temp/apps/point/HyperMe Dev.app)
- Rounds: 3 a side, 180 s each after 30 s to settle; verdict on the main process; the whole app read at each round's end; Home opened at the start and closed before the settle
- Tools: processor time from `ps -o time`, `footprint -p` at both ends, idle wake-ups from `top`

| Build | Round | CPU | Footprint at start | Footprint at end | Idle wake-ups per s |
| --- | --- | --- | --- | --- | --- |
| before | 1 | 0.022% | 25.0 MB | 25.0 MB | 0.41 |
| after | 1 | 0.033% | 25.0 MB | 25.0 MB | 0.43 |
| after | 2 | 0.039% | 26.0 MB | 26.0 MB | 0.39 |
| before | 2 | 0.011% | 26.0 MB | 26.0 MB | 0.46 |
| before | 3 | 0.022% | 26.0 MB | 26.0 MB | 0.46 |
| after | 3 | 0.011% | 26.0 MB | 26.0 MB | 0.55 |

before: CPU 0.019% (range 0.011), footprint 25.7 MB (range 1.0 MB), wake-ups 0.44/s (range 0.06)
after:  CPU 0.028% (range 0.028), footprint 25.7 MB (range 1.0 MB), wake-ups 0.46/s (range 0.16)
allowed: CPU +0.011, footprint +1.0 MB, wake-ups +1.00/s
verdict: GREEN

## Whole app at the end of each round

The main process and every WebKit helper macOS holds it responsible for, found again at the
reading; `footprint -f bytes -p` of each. The after build is red when a round of it is over the
budget; a difference from the before build is reported, not judged.

| Build | Round | Processes | Each | Total |
| --- | --- | --- | --- | --- |
| before | 1 | 4 | hyperme 25.5 MB, com.apple.WebKit.Networking 5.3 MB, com.apple.WebKit.WebContent 16.3 MB, com.apple.WebKit.GPU 7.3 MB | 54.4 MB |
| after | 1 | 4 | hyperme 25.4 MB, com.apple.WebKit.Networking 5.2 MB, com.apple.WebKit.WebContent 16.3 MB, com.apple.WebKit.GPU 7.4 MB | 54.2 MB |
| after | 2 | 4 | hyperme 25.5 MB, com.apple.WebKit.Networking 5.2 MB, com.apple.WebKit.WebContent 16.6 MB, com.apple.WebKit.GPU 7.3 MB | 54.7 MB |
| before | 2 | 4 | hyperme 25.6 MB, com.apple.WebKit.Networking 5.3 MB, com.apple.WebKit.WebContent 16.5 MB, com.apple.WebKit.GPU 7.4 MB | 54.8 MB |
| before | 3 | 4 | hyperme 25.8 MB, com.apple.WebKit.Networking 5.2 MB, com.apple.WebKit.WebContent 16.5 MB, com.apple.WebKit.GPU 7.3 MB | 54.9 MB |
| after | 3 | 4 | hyperme 25.6 MB, com.apple.WebKit.Networking 5.2 MB, com.apple.WebKit.WebContent 16.5 MB, com.apple.WebKit.GPU 7.3 MB | 54.6 MB |

after: whole app 54.5 MB mean, 54.7 MB largest: under the 100 MB budget
before: whole app 54.7 MB mean, 54.9 MB largest: under the 100 MB budget

## Opened 100 times: does it grow?

Run <https://github.com/AndresHG/HyperMe/actions/runs/51834737170>.

### The quick panel opened 100 times: does its memory grow? (#1458), 2026-12-25

- Machine: VirtualMac2,1, macOS 26.7.3, GitHub-hosted
- Build: one rig build of commit c6589333142b725509b8f65c7a68eac5bfdcb1d5, not the released app
- One start, the native panel; 30 s to settle, 30 s before each reading; no pointer or key event posted; the morning card moved to another day
- Memory: the footprint of the app and its WebKit helpers together
- A leak, by the rule written before the run: over 1 MB from close 10 to close 100, or a rise at every reading
- The rig build's own notes grow with each opening, which the released app's do not: an estimated 0.3 to 0.4 MB from close 10 to close 100, not taken off below

| Closes | Memory | Over Hyper alone | Since the reading before |
| --- | --- | --- | --- |
| none yet (Hyper alone) | 49.87 MB | | |
| 1 | 53.90 MB | +4.03 MB | +4128 KiB |
| 10 | 54.15 MB | +4.28 MB | +256 KiB |
| 50 | 53.55 MB | +3.69 MB | -608 KiB |
| 100 | 53.93 MB | +4.06 MB | +384 KiB |

From close 1 to close 100: +0.03 MB. From close 10 to close 100: -0.22 MB (-224 KiB)

verdict: FLAT

Each reading, with the closes the app itself marked (KiB):

closes	app_kib	helpers_kib	together_kib
0	21346	29716	51062
1	25458	29732	55190
10	25618	29828	55446
50	24850	29988	54838
100	25170	30052	55222

## Two limits passed over, with the owner's yes

The native panel is over two limits of spec 1049 on the candidate, 272bcbd2ffa276c89b3a18c5fa27ff5ef97a3be5. The panel run is red and stays red: no limit, script or check was changed.

| Median of 3 rounds | Native panel | Web panel | Limit |
| --- | --- | --- | --- |
| Memory left 30 s after it closes (R-20) | 3.2 MB (3.1 to 3.3) | 5.3 MB | 2 MB |
| CPU with it open, over Hyper alone (R-21) | +0.050 points | +0.080 points | 0.02 points |

CPU with no panel open read from 0.110% to 0.170% over the rounds, so the CPU number may be chance. The memory one is not: all three rounds agree.

The owner was asked, on 25 December 2026: «¿Publico la 0.3.5 con esos dos límites superados, si la memoria no se acumula?» The answer: «Sí, si no se acumula» (as the coordinator relayed it).

The condition, "if the memory does not pile up", was measured on the same app code: 100 openings in one start, 49.87 MB with Hyper alone, 53.90 after 1 close, 54.15 after 10, 53.55 after 50, 53.93 after 100; from close 10 to close 100, -0.22 MB. In this start the first close left 4.03 MB, more than the 3.2 MB median above, which is the number the owner was asked with. The likely reason, not proven: that run read Hyper alone about 100 s earlier after its start than the first one did. Both numbers were given to the owner (as the coordinator relayed it). The rule, written before the run: over 1 MB there, or a rise at every reading, is a leak. Verdict: FLAT (run 51834737170, commit c6589333142b725509b8f65c7a68eac5bfdcb1d5, which differs from the candidate in the workflow and two scripts only).

The exception is for 0.3.5 only. The limits stay as they are; #1590 brings both numbers under them.

## On the owner's Mac

Read by pid by the coordinator, 25 December 2026. Medians, from the lines below:

| The candidate, its own process only | Memory | Processor time over about 9 s |
| --- | --- | --- |
| Panel never opened | 37 MB | 0.00 s |
| Panel open | 37 MB | 0.03 s, about 0.3% |
| 30 s after it closed | 37 MB | 0.00 s |

The memory agrees with the hosted reading: no growth that a step of 1 MB shows. The CPU reading is one of
about 9 s, in steps of 0.01 s (0.1%), so it cannot be held against the limit of 0.02 points. It is higher
than the hosted Mac's +0.050 points over 100 s, and why is not known; #1590 asks for a steadier reading.

```
The candidate built on the owner's Mac (DMG SHA-256 2977d777...), opened by the owner at 22:00:21 local; built-in display, Reduce motion off.
The app's own process only; WebKit helpers cannot be told apart from other apps' and are not counted. 0.3.4 was read only with the panel closed, after 9 h 45 min running, so the two versions are not compared here.
0.3.4-closed 21:57:07 cputime=  0:27.36 | hyperme [24504]: 64-bit    Footprint: 31 MB (16384 bytes per page)
0.3.4-closed 21:57:09 cputime=  0:27.36 | hyperme [24504]: 64-bit    Footprint: 31 MB (16384 bytes per page)
0.3.4-closed 21:57:11 cputime=  0:27.36 | hyperme [24504]: 64-bit    Footprint: 31 MB (16384 bytes per page)
0.3.4-closed 21:57:13 cputime=  0:27.36 | hyperme [24504]: 64-bit    Footprint: 31 MB (16384 bytes per page)
0.3.4-closed 21:57:16 cputime=  0:27.37 | hyperme [24504]: 64-bit    Footprint: 31 MB (16384 bytes per page)
0.3.5-never-opened 22:01:37 cputime=  0:02.69 | hyperme [6402]: 64-bit    Footprint: 38 MB (16384 bytes per page)
0.3.5-never-opened 22:01:39 cputime=  0:02.69 | hyperme [6402]: 64-bit    Footprint: 38 MB (16384 bytes per page)
0.3.5-never-opened 22:01:41 cputime=  0:02.69 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-never-opened 22:01:44 cputime=  0:02.69 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-never-opened 22:01:46 cputime=  0:02.69 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-open 22:04:20 cputime=  0:03.00 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-open 22:04:22 cputime=  0:03.01 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-open 22:04:24 cputime=  0:03.02 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-open 22:04:26 cputime=  0:03.03 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-open 22:04:29 cputime=  0:03.03 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-closed-30s 22:05:30 cputime=  0:03.23 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-closed-30s 22:05:32 cputime=  0:03.23 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-closed-30s 22:05:35 cputime=  0:03.23 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-closed-30s 22:05:37 cputime=  0:03.23 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
0.3.5-closed-30s 22:05:39 cputime=  0:03.23 | hyperme [6402]: 64-bit    Footprint: 37 MB (16384 bytes per page)
```
