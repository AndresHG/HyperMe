# 0.3.5: every hands-on step, in one place

No candidate yet, and the list of 0.3.5 is not complete here: its other steps are added when it is
put together. This file starts with the three open faults of the native quick panel, so that
`scripts/version-gate.sh` stops the release while one of them is open (the coordinator,
24 December 2026, when #1232 was allowed to merge before they are fixed).

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md).

## Open faults of the native quick panel (spec 1049)

The panel is off by default until 0.3.5 turns it on (`HYPERME_NATIVE_PANEL=1`), so nobody meets
these faults before that. Each is a criterion that failed, not an accepted limit.

The tag `[not automated: #n]` is used here because the gate's R-1 is red while one remains. When a
fault is fixed on `master`, its row's tag becomes the test that proves it, or the row goes if a
test outside this file's tags proves it, with a line here that names the test and its run. A row
never goes while its fault is open. Whether a fault may stay in 0.3.5 is the owner's decision, in
his own words in the candidate's record.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1243](https://github.com/AndresHG/hyperme/issues/1243), its criterion on the hop (spec 1049, AC-11) | Native panel on, Reduce motion on, the panel open | "Drag Hyper until the panel changes side." | The panel fades across within 100 ms. Today it is often gone and then simply there: 10 of 16 recordings, 220 to 388 ms after the command (run 51628691030) | MACHINE: the motion recording, `approve-images.yml` with `which=motions` [not automated: #1243] | `QuickPanel.swift` |
| N-2 | [#1239](https://github.com/AndresHG/hyperme/issues/1239) (spec 1049, AC-5) | Native panel on, the panel open, also at a very tall and a very wide size | "Drag Hyper across the screen and let go." | The panel changes side before its own side is too small to use. Today it can shrink to a few points and end partly outside the usable area | MACHINE: the geometry tests that come with the fix [not automated: #1239] | `QuickPanel.swift` |
| N-3 | [#1235](https://github.com/AndresHG/hyperme/issues/1235), only its point on a fast drag after a hop (spec 1049, AC-5) | Native panel on, the panel open | "Drag Hyper very fast past the point where the panel changes side." | The panel stays inside its margin. Today it can be outside for up to 400 ms after the change of side, until the drop corrects it | MACHINE: the simulated drags of the geometry tests [not automated: #1235] | `QuickPanel.swift` |
