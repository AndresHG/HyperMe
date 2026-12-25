# Approved window images (spec 671 AC-31)

Each image is the window as captured on a hosted macOS runner by `scripts/rig-live.sh` (no shadow),
taken from a green live run's evidence (`look/`) and read by the design gate before it is
committed. `scripts/rig-windows.swift compare` checks each night's capture against it: over 1% of
pixels changed (a channel off by more than 24), or another size, is red.

- `bubble.png`: the bubble at rest (from run 48893246332, trial 8)
- `card.png`: the answer card for "what is a leap year" (from run 48893246332, trial 8)
- `pill.png`: the pill saying "Not available in password fields" (from run 48959310972, trial 11; the
  same pixels in trials 10 and 11's retries). Trials 8 to 10 captured it blank: the window tool,
  run as a script, took longer than the 2 s notice; it is compiled once since.
- `panel.png`, `panel-row.png`: the quick panel on To do, and with the mail row grown under the
  pointer (spec 1049, AC-12). They come from a job of their own (run 51726616778), not from a green
  live run: the live check's own steps, from two starts, whose captures were the same.

The panel's two have a limit of their own, 3 pixels in 1000, and leave out what changes with the day:
the date, the event's time and words, the mail's age (`panel_look_ignored`). A pixel counts only over
24 levels, so a background a little darker, a lost divider or a lost hover fill passes here; the Swift
tests hold the colours. A run between 00:00 and 04:00 on the runner's clock (UTC) has no captures of
the panel: HyperMe's day starts at 04:00, so the seeded event is not in it.

To approve a new look after an intended change, copy the run's `look/<name>.png` here in the pull
request that makes the change, and say so in it.
