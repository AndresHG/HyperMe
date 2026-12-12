# Approved window images (spec 671 AC-31)

Each image is the window as captured on a hosted macOS runner by `scripts/rig-live.sh` (no shadow),
taken from a green live run's evidence (`look/`) and read by the design gate before it is
committed. `scripts/rig-windows.swift compare` checks each night's capture against it: over 1% of
pixels changed (a channel off by more than 24), or another size, is red.

- `bubble.png`: the bubble at rest (from run 48893246332, trial 8)
- `card.png`: the answer card for "what is a leap year" (from run 48893246332, trial 8)
- `pill.png`: the pill saying "Not available in password fields" (not yet: trial 8 captured it blank)

To approve a new look after an intended change, copy the run's `look/<name>.png` here in the pull
request that makes the change, and say so in it.
