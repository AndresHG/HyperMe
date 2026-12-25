# 0.3.5: every hands-on step, in one place

No candidate yet, and most of 0.3.5's steps are still missing here. This file starts with three open
faults of the native quick panel, so that `scripts/version-gate.sh` stops the release while one of
them is open (the coordinator, 24 December 2026, when #1232 was allowed to merge before they are
fixed). They are not everything that is open on the panel: see #1235, #1243 and spec 1049's slice
table.

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md).

## What stops the release

Each row is red by itself until its test passes on the candidate, so an exception for one never
lifts another. Each fault is a criterion that failed, not an accepted limit: whether one may stay in
0.3.5 is the owner's decision, in the owner's own words in the candidate's record. The panel is off
by default up to 0.3.4; #1330 turns it on for 0.3.5, with the fixes of N-1, N-2, N-3 and N-5.

N-1, N-2, N-3 and N-5 name the tests and the live check that come with #1330. N-1's fault was also
looked for in the motion recording of the code that will ship: with Reduce motion the hop shows in
all 16 takes (run 51696597885, 94e95fc). N-4 names a test that does not exist, on purpose, because
the gate is red for a name it cannot find. Only this changes it:

- N-4: when every other step of 0.3.5 is in this file, and the owner's answer to N-6 is written in
  its row. The row is then removed.

**N-6 is open, and 0.3.5 is not released before the owner has done it** (the coordinator,
25 December 2026). To the question whether the full hop shows a flash, the design gate answered on
the recording from GitHub's virtual Mac: "flash: yes, as a blink". `version-gate.sh` does not stop
for a person's step by itself, so N-4 stays red for it. If the owner sees the blink, the fix goes
into 0.3.5; if not, it waits for 0.4 (#1441).

**N-35 is open too** (the coordinator, 25 December 2026): the panel's memory and CPU hold the release,
not the merge of #1330. They are measured on the candidate. The owner's Mac measures only what a
hosted one can't tell. If a number is over its limit, 0.3.5 is not released until the coordinator has
seen it.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1243](https://github.com/AndresHG/hyperme/issues/1243), its criterion on the hop (spec 1049, AC-11) | Native panel on, Reduce motion on, the panel open | "Drag Hyper until the panel changes side." | The panel fades across in 100 ms. In #1232's code it was gone and then simply there in 10 of 16 recordings, 220 to 388 ms after the command (run 51628691030, on a probe branch) | MACHINE: the test that keeps the fix, and the motion recording, run 51696597885 [run: testAReducedHopIsOneStep] | — |
| N-2 | [#1239](https://github.com/AndresHG/hyperme/issues/1239) (spec 1049, AC-5) | Native panel on, the panel open, also at a very tall and a very wide size | "Drag Hyper across the screen and let go." | When the panel's side has less room than 360 by 400 pt and the other side has enough, the panel changes side. In #1232's code it can shrink to a few points and end partly outside the usable area | MACHINE: a geometry test [run: panel_very_tall_or_very_wide_hops_when_its_side_is_unusable] | — |
| N-5 | As N-2 | As N-2, on a real screen | "Drag Hyper to where the panel's side is too small to use." | The panel changes side | MACHINE: live check, real mouse events [run: live::panel_hops_when_unusable] | — |
| N-3 | [#1235](https://github.com/AndresHG/hyperme/issues/1235), only its point on a fast drag after a hop (spec 1049, AC-5) | Native panel on, the panel open | "Throw Hyper across the screen and straight back in under half a second." | The panel stays inside its margin. In #1232's code it can slip past it when its side has no room at all, and stays there until Hyper moves after the 400 ms hold, or is let go | MACHINE: simulated drags [run: panel_thrown_to_the_edge_and_back_stays_inside] | — |
| N-6 | [#1441](https://github.com/AndresHG/hyperme/issues/1441): the hop's time (spec 1049, 5.2) | Reduce motion off, the quick panel open, N-5 passed | **Open.** "Drag Hyper slowly across the screen until the panel changes side, then back. Do it a few times." | The panel fades out on one side and in on the other, and it feels like one move. It is planned at 200 ms; on GitHub's virtual Mac it took 258 ms at the median and the panel was gone for a moment in the middle. A real Mac has not been measured. Say if you see it disappear, or if it feels slow | Taste; N-5 has already checked that the panel changes side [person: P3] | — |
| N-35 | [#1458](https://github.com/AndresHG/hyperme/issues/1458): the panel's memory and CPU (spec 1049, AC-14, R-20 and R-21) | The candidate, on the owner's Mac, nobody at it | **Open.** A script opens the panel with no pointer or key event and reads memory and CPU: Hyper alone, the panel never opened, open for 100 s, and 30 s after it closes | Never opened: within 1 MB of 0.3.4. Open: grows no more than the web panel did, and 12 MB at most; CPU within 0.02 points of Hyper alone. 30 s after it closes: within 2 MB of before | MACHINE: the script does not exist yet; then this is an `[m]` step [not automated: #1458] | — |
| N-4 | This file | — | "Read the list of 0.3.5 against `CHANGELOG.md`." | Every change of 0.3.5 has its step here, or a line that says why not | MACHINE: the session that puts the release together [run: the_list_of_0_3_5_is_complete] | — |
