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
by default until 0.3.5 turns it on, so nobody meets these faults before that.

N-2 and N-5 name the test and the live check that come with #1308. The other three tags name a test
that does not exist, on purpose, because the gate is red for a name it cannot find. Only these
change them:

- N-1: when the motion recording (`approve-images.yml` with `which=motions`, which comes with #1309)
  shows the hop's second half in all of its takes with Reduce motion, on the code that will ship. The
  row then names that run here and takes the tag of the test that keeps the fix. `testHopTimings`
  alone is not enough: it passes today, with the fault.
- N-3: when the fix is on `master`. The row takes the name of its test.
- N-4: when every other step of 0.3.5 is in this file. The row is then removed.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1243](https://github.com/AndresHG/hyperme/issues/1243), its criterion on the hop (spec 1049, AC-11) | Native panel on, Reduce motion on, the panel open | "Drag Hyper until the panel changes side." | The panel fades across in 100 ms. In #1232's code it was gone and then simply there in 10 of 16 recordings, 220 to 388 ms after the command (run 51628691030, on a probe branch) | MACHINE: the motion recording [run: the_hop_with_reduce_motion_shows_in_every_recording] | — |
| N-2 | [#1239](https://github.com/AndresHG/hyperme/issues/1239) (spec 1049, AC-5) | Native panel on, the panel open, also at a very tall and a very wide size | "Drag Hyper across the screen and let go." | When the panel's side has less room than 360 by 400 pt and the other side has enough, the panel changes side. In #1232's code it can shrink to a few points and end partly outside the usable area | MACHINE: a geometry test that comes with #1308 [run: panel_very_tall_or_very_wide_hops_when_its_side_is_unusable] | — |
| N-5 | As N-2 | As N-2, on a real screen | "Drag Hyper to where the panel's side is too small to use." | The panel changes side | MACHINE: live check, real mouse events [run: live::panel_hops_when_unusable] | — |
| N-3 | [#1235](https://github.com/AndresHG/hyperme/issues/1235), only its point on a fast drag after a hop (spec 1049, AC-5) | Native panel on, the panel open | "Throw Hyper across the screen and straight back in under half a second." | The panel stays inside its margin. In #1232's code it can slip past it when its side has no room at all, and stays there until Hyper moves after the 400 ms hold, or is let go | MACHINE: the simulated drags of the fix, not written yet [run: the_fix_of_1235_on_a_fast_drag] | — |
| N-4 | This file | — | "Read the list of 0.3.5 against `CHANGELOG.md`." | Every change of 0.3.5 has its step here, or a line that says why not | MACHINE: the session that puts the release together [run: the_list_of_0_3_5_is_complete] | — |
