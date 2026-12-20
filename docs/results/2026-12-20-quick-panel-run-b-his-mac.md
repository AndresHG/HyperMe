# Quick panel, run B: the child window follows a drag by hand (20 December 2026)

Spec 1049, slice 0's run B, by hand on the owner's Mac (120 Hz display), from master 32a89f2.
Tool: `spikes/quickpanel-child/Spike.swift` (`quickpanel-spike --by-hand`). Network: none used.

| Measure | Value |
| --- | --- |
| Display frames sampled | 572 |
| Frames where Hyper moved | 166 |
| Of those, the child's offset changed by over 1 pt | 0 |
| Largest change of the offset in one frame | 1.0 pt |
| Main-thread timer ticks during the drag | 784 |
| Drag events the program received | 269 |
| Hop mid-drag: child offset from Hyper | 104.0, -424.0 (asked 104, -424) |
| Shrink mid-drag: child offset from Hyper | 104.0, -304.0 (asked 104, -304) |
| After the drop | 104.0, -304.0; size 420 x 400 |

Verdict: the panel as a child window follows Hyper frame by frame at 120 Hz, and the hop and
the shrink mid-drag land where asked. Slice 6 builds the hop on the child-window path.
