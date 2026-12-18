# Quick panel, slice 1 (spec 1049): the rig's first runs

- Date: 18 December 2026
- Machine: GitHub-hosted runner, image `macos-26-arm64`; the second sampler measure on an Apple M1
  Pro, macOS 26.6.2, with no HyperMe window open (the sampler read Finder's windows)
- Build: ce3e0d0 (`rig/1049-slice-1`), the rig build (`--features rig`)
- Runs: live <https://github.com/AndresHG/HyperMe/actions/runs/50274745390> (hand start,
  `soak=false`); end to end <https://github.com/AndresHG/HyperMe/actions/runs/50274683934>
- Not checked: macOS 13 to 15 (no runner has them).

## The two checks added red

| Check | Waits for | Reported | Run's verdict |
| --- | --- | --- | --- |
| `live::panel_follows_drag` | slice 6 | `not ok` once; the panel was on screen in none of 841 frames | green (7 of 11 ok; soak, idle and budgets not run by hand) |
| `e2e::panel_tabs_show_the_seed` | slice 3 | `not ok` once | green ("not ok, as expected") |

No retry ran: an awaiting check reporting `not ok` is not red, so `needs_retry` did not start one.

## The drag

The gesture helper posted 1,200 drag events over 10.0 s (120 a second). Hyper's window moved from
x = 464 to x = 102 (its centre to the target x = 150), through 242 different positions, between
1.2 s and 11.0 s of the 14 s sampled.

## The accessibility reader

All eight of the reader's checks passed in `e2e.yml`. That job may use accessibility
(`AXIsProcessTrusted` from the job's shell). On the fixture the reader reads, in order: the window
and its title, the three tabs by id and title, the tab that is on, each row with its label and
whether it is selected, the field's text, and a frame for each element. A window that is not there
is an error that lists the windows there.

## The sampler's own cost (section 9)

`rig-windows.swift frames`, reading both windows' frames from the window server, 60 a second.

| Run | Samples | Seconds | Processor (ms a second) | Median gap (ms) | 90th (ms) | Longest (ms) | Gaps over 25 ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Runner, as built at ce3e0d0 | 841 | 14.0 | 37.6 | 5.3 | 53.0 | 97.0 | 216 of 840 |
| M1 Pro, as built at ce3e0d0 | 301 | 5.0 | 65.7 | 16.8 | 21.2 | 37.9 | 10 of 300 |
| M1 Pro, after the fix below | 300 | 5.0 | 15.7 | 16.8 | 20.2 | 35.0 | 5 of 299 |

On the runner, 60 samples a second on average hid stalls of about 50 ms followed by bursts. The
stalls came from the sampler, not the window server's bounds call. While the panel is not on screen
(slice 1 builds no panel), every sample looked for it in the full window list, which is slow on the
runner. A late sample then took the ticks it missed back to back, recording the same frame several
times. The fix looks for a missing window at most every 100 ms and skips missed ticks. Its runner
numbers come from the next live run on master; slice 6, which judges the frames, checks them there.
