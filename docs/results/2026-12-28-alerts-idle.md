# Idle with 200 to-dos: 0.4 so far against 0.3.5 (spec 1291, AC-34)

28 December 2026. A hosted Mac (VirtualMac2,1, macOS 26.7.3), run 52236179819.
Before: 0.3.5 (`35deb3a`). After: 0.4 as it was with
the alerts joined (`7b1c499`): all of its work until then, not the alerts alone.

Each version had a data folder of its own, with its own 200 open to-dos, all from the next day on, put
in place before the first round and counted in every round. Three rounds a side, taken in turns, of
180 s each after 120 s to settle. Home was opened at the start and closed before that. The tools are
the idle comparison of branch `rig/1291-fair-idle` (`4515658`).

The app's main process:

| Build | Round | Processor | Memory at the end | Wake-ups per s |
| --- | --- | --- | --- | --- |
| 0.3.5 | 1 | 0.028% | 23.5 MB | 0.23 |
| 0.3.5 | 2 | 0.022% | 25.9 MB | 0.35 |
| 0.3.5 | 3 | 0.017% | 25.8 MB | 0.45 |
| 0.4 | 1 | 0.011% | 26.6 MB | 0.41 |
| 0.4 | 2 | 0.011% | 26.8 MB | 0.54 |
| 0.4 | 3 | 0.011% | 26.5 MB | 0.44 |

The whole app, with WebKit's helpers: 54.2 MB before and 56.0 MB after on average, 56.1 MB at most,
of a budget of 100 MB.

What it says:

- The idle budgets hold on the built app with 200 to-dos and no moment due.
- Memory of the main process: 1.6 MB more on average, 0.8 MB between the two medians. The first round of
  0.3.5 is 2.4 MB under its other two and makes most of that gap. With three rounds a side the size
  of the difference is not settled.
- The comparison's own verdict is green, but it allowed 3 MB here, because that is how far apart the
  rounds of 0.3.5 were. It does not show that the difference is under 1 MB.
- What holds the added memory was not measured, and the run does not tell the alerts from the rest of
  0.4. By reading the code, the alerts keep about 0.2 MB for 200 to-dos (an estimate). Without to-dos
  0.4 took 0.3 MB more in one run (52211507210).

Not measured: a Mac in use, a day with moments due, a connected account.
