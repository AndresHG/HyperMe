# Insights: the live check on your Mac

**Slice 4** of [tasks.md](tasks.md), for AC-10 and the live half of R-17. About 20 minutes, and
it fits in the same sitting as the voice-edits and Chat checks: Part C below is the same idle
measure as Part C of [the voice-edits check](../151-voice-edits/live-check.md), so do it once for
both. Everything here stays on your Mac: the outputs hold counts and milliseconds, never text or
app names.

## Before you start

1. **The build.** HyperMe from `master` at commit `c8dddee` (PR 340) or later, installed with
   `scripts/bundle-macos.sh`, the same build the voice-edits check uses. When it opens, macOS asks
   for your login password once so HyperMe can read its keys: click **Always Allow**.
2. **The 0.2 preview switch:** Settings → General → turn on **Show advanced**, then Advanced →
   turn on **0.2 preview**, and restart HyperMe. Insights appears in Home's sidebar, after the
   Dictionary. The 0.2 preview row is gone (#497): skip this step.
3. **For Part C only**, the session prepares two release builds before the sitting, so you build
   nothing:
   - "before": `master` at `7c76e75`, the last commit before Insights;
   - "after": the build you installed.

   Each is built with
   `cargo build --release -p hyperme-app --features custom-protocol`, in its own checkout.

## Part A: the page (about 10 minutes)

Open Home (the HyperMe menu → **Open HyperMe**) and click **Insights**, or press its key shown in the
sidebar.

| # | Check | OK? | Notes |
| --- | --- | --- | --- |
| 1 | The page opens at once, with no visible wait. | | |
| 2 | **Words** this week is the same number as "words this week" on the Home page. | | |
| 3 | **Time saved** this week is the same as on the Home page. | | |
| 4 | The grid shows your last 26 weeks. Days with history are shaded; days after today are blank. | | |
| 5 | Hover over a shaded day: the line under the grid shows its date, words and the app you used most. Click the grid and use the arrow keys: the line follows. | | |
| 6 | **Streak** looks right: the days in a row, up to today or yesterday, that you dictated. | | |
| 7 | Dictate one sentence anywhere, then look at Insights again (within a second or two): words and the grid's today cell have gone up. | | |
| 8 | **Top apps** lists the apps you dictate into most over the last 30 days. | | |
| 9 | **Fixes** counts this week only. They start at zero today, because older dictations kept no fixes. | | |
| 10 | Click "questions asked" (if you've asked Hyper any): it opens Chat, or Home until Chat is in the sidebar. | | |
| 11 | Turn off Settings → Privacy → **Keep usage stats**, dictate one sentence: Insights does not change. Turn it back on. | | |
| 12 | Under the tiles: "Counted on this Mac. Nothing is sent." | | |

Commands show "Your first command shows here" until voice commands record their outcome (spec 27
slice 9, #284). Don't press **Reset stats** unless you want to start the counts over: it can't be
undone, though history and chats stay.

## Part B: how fast on your own history (R-17, 2 minutes)

In a terminal, in the repository folder, run:

```bash
cargo run --release -p hyperme-platform --example insights_timing
```

It copies only your history's index to a temporary folder, reads the page from the copy 20
times, and deletes the copy. It never opens your real history, so the running HyperMe isn't
touched. It prints a small table: how many dictations and days it read, the median and the
slowest time. The budget is under **20 ms**. On three years of synthetic history it took about
1 ms on this Mac.

## Part C: memory with Home closed (AC-10, about 25 minutes, shared with voice edits)

`scripts/measure-idle.sh` refuses to run while another HyperMe is running, so quit your
installed HyperMe first (the HyperMe menu → **Quit HyperMe**), and close Safari and Mail. Then run each build
for 10 minutes, without opening Home:

```bash
scripts/measure-idle.sh --build 7c76e75 --out /tmp/idle-before.md path/to/before/target/release/hyperme
```

```bash
scripts/measure-idle.sh --build c8dddee --out /tmp/idle-after.md path/to/after/target/release/hyperme
```

The session gives you the two paths. AC-10 passes when "after" uses no more than **1 MB** more
memory than "before", with CPU near 0% in both. Open your installed HyperMe again afterwards.

## Already measured (no action)

Home's gzipped JavaScript (AC-10's first half) depends only on the build, not on the Mac, and was
measured when the page was built (PR 340):

| | JavaScript, gzipped |
| --- | --- |
| Home before Insights | 18.85 kB |
| Home with Insights | 19.22 kB (+0.37 kB) |
| The Insights page, loaded only when you open it | 3.98 kB, plus 1.15 kB of styles |

The budget is under 10 kB in all.

## Going back to the installed 0.1 build

The 0.1 build stops at launch if `config.toml` holds a setting it doesn't know, such as
`keep_usage`. Before you open it again, remove the lines listed in
[config-rollback.md](../../docs/config-rollback.md).

## What to send back

The filled table, the table printed in Part B, the two idle files from Part C, and anything that
surprised you. The session turns them into `docs/results/`, with the date and this Mac.
