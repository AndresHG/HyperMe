# The budget report and its nightly

The budget report reads the trace store of dictations (spec 182) and says whether the speed
budgets held: key-down to recording, key release to cleaned text, release to a command card,
release to an answer's first word, release to replaced for voice edits, and, when the nightly
sampled the running app, idle memory and processor time. It is slice 2 of the test rig
([spec 671](../specs/671-test-rig/spec.md), section 7.4; [design](../specs/671-test-rig/design.md),
section 4). It exists because the first words cut with a Bluetooth microphone in 0.2 were
visible in the traces and nothing was reading them.

## What it does, and what it never does

```sh
hyperme-quality budgets --db FILE [--days 7] [--utc-offset +0100] [--require MEASURE]...
                        [--idle-memory-kib N --idle-cpu-percent F] [--no-counts]
                        [--out FILE] [--json FILE]
hyperme-quality budgets --db FILE --since-ms N --each MEASURE
hyperme-quality budgets --check latest.json
```

- **It reads the whole days before today**, per day and for the window, and prints count, median
  and 90th percentile of each measure (nearest rank, as Diagnostics), and for key-down the share
  over 150 ms. Exit: 0 green, 1 red, 2 could not read, 3 no data.
- **Red** is a measure over its threshold with enough rows (20; 10 for cards, first words and
  edits), over the window or on the last day alone; it names the day the latest run of red days
  began. **Not measured** (no rows while there were enough dictations: a renamed span, a lost
  stage; or 20 traces in the window whose root span core does not declare) is red. **Too few**
  is not red. **No data** (an empty store, a store of another shape, no dictation in the window,
  too few to judge key-down and release to text) is never green.
- **The thresholds are agreed from the owner's last 30 days** (below, "The thresholds, agreed
  from this table"). Every report names the file they were agreed from; they change only by a
  pull request that shows which days turn red (spec R-22).
- **Numbers only.** What it reads from a trace becomes numbers and fixed words at once; no name,
  label, field value or text of the store is printed, written or logged. Held by
  `budgets::numbers_only`, over stores full of planted words, app names, device names and window
  titles, and the history's own text table.
- **It cannot write the store.** `TraceReader::open_read_only` opens it with SQLite's read-only
  flags and `query_only`, and never runs the store's set-up, writer or retention:
  - while the app runs (a `-wal` and `-shm` are beside the store) it opens read-only and reads
    the WAL, which holds the newest traces. A read-only connection never checkpoints, so neither
    the store nor the WAL is written. It also opens the `-shm` read-only (`readonly_shm=1`, the
    coordinator's decision on PR 837), so it writes nothing there either: no read mark, no repair
    of a header caught mid-update, and no rebuild after a crash, when it reads the WAL into its
    own memory instead. It still takes locks there as every reader does, among them a shared
    lock on the write slot for a moment when it finds the header mid-update. Its cost: a read
    that finds no read mark it can use fails, and so does one that finds the header mid-update
    after the writer has let go. Each read is one read transaction; a failed one is made again
    up to ten times, 20 ms more apart each time, read-only every time; if it still fails the
    report says it could not read (exit 2, red). `readonly_shm` is not in sqlite.org/uri.html's list: it is a URI option of SQLite's Unix
    VFS, read in `os_unix.c` (`unixOpenSharedMemory`) and in the WAL code of `sqlite3.c`
    (`walIndexReadHdr`, `walTryBeginRead`) of the bundled SQLite 3.54.1 (`libsqlite3-sys`
    0.40.0). `a_report_beside_another_process_changes_no_file`, with the app's writer in another
    process, fails if a later SQLite ignores it; `no_read_mark_is_could_not_read` and
    `after_a_crash_nothing_is_rebuilt` hold the cost and the crash case. When the app quits while
    a report is reading, the report's connection closes last; being read-only, it neither
    checkpoints nor deletes the `-wal` (sqlite.org/walformat.html, 1.4 and 2.3.2), held by
    `a_reader_closing_last_leaves_the_store_and_its_wal`;
  - when the app is not running (no `-wal`) a read-only open would leave an empty `-wal` and a
    32 KB `-shm` beside the store (SQLite's "Read-Only Databases", sqlite.org/wal.html; seen on
    SQLite 3.54), so it opens with `immutable=1`, which takes no lock and creates no file
    (sqlite.org/uri.html), and reads again if a `-wal` appears or the store's length or change
    time moves during the read (the app started, wrote and quit meanwhile);
  - a `-wal` without its `-shm` is refused (exit 2), since opening would create one;
  - one gap is left: if the app quits in the instant between the check for a `-wal` and the open,
    the read-only open leaves an empty `-wal` and a 32 KB `-shm` beside the store, as above. The
    app's next start uses them as its own; no row changes.

  It never copies the store, which also holds dictation texts. Held by
  `budgets::reads_without_writing`, `budgets::reads_without_writing_beside_a_writer`,
  `budgets::a_report_while_the_app_writes` and the reader's own tests in `trace_store.rs`.

## The coordinator's first read of the owner's 30 days (slice 2, step 3; AC-11)

Once, in the coordinator's slot, on the owner's yes (spec Q-2, answered "A", 8 December 2026).
From a release build of the tool (below), with the owner's store opened read-only:

```sh
"$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality" budgets \
  --db "$HOME/Library/Application Support/HyperMe/history/history.sqlite3" \
  --days 30 --utc-offset "$(date +%z)" --no-counts \
  --out docs/results/<the day of the run>-budgets-30-days.md
```

- **Reads:** the trace store, read-only as above. **Writes:** that one file in a worktree of the
  coordinator's, and the same table on the terminal. Nothing beside the store.
- **Prints:** per day, whether the day had enough dictations to count, key-down's median, 90th
  percentile and share over 150 ms, and the medians and 90th percentiles of the other measures;
  never how many dictations (`--no-counts`, as Q-2 allows). Exit 1 (red) was expected: the
  starting thresholds were not set from his days.
- **Then** (done, below): the same pull request sets `RULES` in `crates/hyperme-quality/src/budgets.rs` from
  that table, sets `THRESHOLDS_AGREED` to `true`, fills each rule's `justified_by` with the file,
  lists the days that turn red and why, and adds `budgets::recorded_days_keep_their_colours`
  (AC-12). The built-in microphone's known miss (about 70 ms in this measure) must sit under the
  median line on a normal day.

## The thresholds, agreed from this table (slice 2, step 3; AC-11, AC-12)

The coordinator read the owner's last 30 days once on 10 December 2026, on his yes given that day
by button, with the tool built at `46a5388`: [`results/2026-12-10-budgets-30-days.md`](results/2026-12-10-budgets-30-days.md).
Window 10 November to 9 December; 10 days had enough dictations to count.

A threshold is what the product should hold, not a line drawn above today's worst day so that
everything turns green. Where the days miss the product's budgets (`CLAUDE.md`, "Budgets") or
the spec's values, the line stays and the days stay red. Every rule kept spec section 7.4's
starting value; each rule's `justified_by` in `RULES` names the file.

| Measure | Red when | What the 30 days show | Why this line |
| --- | --- | --- | --- |
| Key-down to recording | more than 5% over 150 ms, or median over 100 ms | median 83 ms, 90th 267 ms, 24.7% over 150 ms; red on 8 of the 10 days that counted | The budget is under 50 ms to the first sample. The built-in microphone's known miss, about 70 ms in this measure (#441), sits under the median line on a normal day (medians 68 to 76 ms). The 5% share separates the days that look like that microphone alone (0.0%, 3.7%) from the days mixed with slow starts (6.7% to 72.4%). A lower median line would turn every day red for #441's known cost; a higher share would hide #860. |
| Key release to cleaned text | median over 800 ms, or 90th over 1200 ms | median 563 ms, 90th 867 ms; every day held (medians 458 to 740 ms, 90th at most 1127 ms on a counted day) | The budget itself (under 800 ms) and spec 25 AC-10. The days hold it with room; not tightened to today's numbers, which would make the line a record of the last month rather than the product's budget. |
| Release to command card | median over 1.0 s, or 90th over 1.5 s | median 1585 ms, 90th 2532 ms | Spec 27 AC-15. Whether that is still what "fast enough" means for a card is the owner's to say: decision card #862, default this line (red until met). The numbers: #861. |
| Release to an answer's first word | median over 1.5 s | too few | Spec 271 AC-13, unchanged until there are enough. |
| Release to replaced, voice edits | median over 1.0 s, or 90th over 1.5 s | too few | Spec 151 AC-17, unchanged until there are enough. |

**The days red under these rules, and why** (held by `budgets::recorded_days_keep_their_colours`,
which builds a store from the table and checks each day's numbers, colour and reasons):

| Day | Red because |
| --- | --- |
| 28 November | key-down 9.0% over 150 ms |
| 30 November | key-down 72.4% over 150 ms, median 264 ms |
| 3 December | key-down 40.0% over 150 ms, median 137 ms |
| 4 December | key-down 57.1% over 150 ms, median 161 ms |
| 5 December | key-down 6.7% over 150 ms |
| 6 December | key-down 30.2% over 150 ms |
| 7 December | key-down 57.4% over 150 ms, median 194 ms; command card median 1553 ms, and its 90th percentile over 1.5 s |
| 8 December | key-down 21.5% over 150 ms |

Green: 29 November and 9 December. Every other day had too few dictations to count ("no data").
Over the window the report is red on key-down and on cards. The table cannot say on which days
the cards were enough to count; the test takes 7 December as counted (the window's cards are red
since that day) and the other card days as too few, which changes no colour.

**The two populations of key-down** (#860). The days split into those with a median near 70 ms
and few slow starts, and those with a median of 137 to 264 ms and 40% to 72% over 150 ms. They
probably follow the microphone in use (the built-in one, or a Bluetooth headset), but the traces
of those days do not record it, so no rule is made per microphone. Newer traces do (`input` on
`mic_start`, spec 671 AC-18, #1224); the report can then give key-down per kind of input and show whether the
slow starts are all one kind, and the rules can be split if the owner wants a line per kind.
#645's fix shipped in 0.3.0 on 9 December, and 9 December is green; one day is not enough to say
more. The nightly shows the next days.

## The nightly on the owner's Mac (slice 2, step 5)

`scripts/budget-nightly.sh` runs the report on the installed app's store, samples the running
app (memory of the app and the WebKit helpers macOS holds it responsible for, and processor time
over 60 s; it sends the app nothing), and writes `~/Library/Logs/HyperMe/budgets/<date>.md` and
`latest.json`, keeping 60 days. No window, no sound, no network. Its test,
`scripts/test-budget-nightly.sh`, runs in CI's Mac job (AC-17).

The coordinator installs it, after the owner's yes, in its own slot:

1. Build the tool and put it with the scripts outside any worktree, so no build runs at night:

   ```sh
   CARGO_INCREMENTAL=0 cargo build --release -p hyperme-quality
   tools="$HOME/Library/Application Support/HyperMe Dev/tools"
   mkdir -p "$tools"
   cp target/release/hyperme-quality scripts/budget-nightly.sh scripts/sample-lib.sh \
      scripts/responsible-pid.swift "$tools/"
   ```

   Do the same again whenever the report changes.

2. Install the launchd job, nightly at 03:30 (launchd runs a job missed while the Mac slept when
   it wakes):

   ```sh
   label=dev.hyperme.budget-nightly
   plist="$HOME/Library/LaunchAgents/$label.plist"
   cat > "$plist" <<EOF
   <?xml version="1.0" encoding="UTF-8"?>
   <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
   <plist version="1.0"><dict>
     <key>Label</key><string>$label</string>
     <key>ProgramArguments</key><array>
       <string>/bin/sh</string><string>$tools/budget-nightly.sh</string>
       <string>--tool</string><string>$tools/hyperme-quality</string>
     </array>
     <key>StartCalendarInterval</key><dict>
       <key>Hour</key><integer>3</integer><key>Minute</key><integer>30</integer>
     </dict>
     <key>LowPriorityIO</key><true/>
     <key>Nice</key><integer>10</integer>
     <key>StandardOutPath</key><string>$HOME/Library/Logs/HyperMe/budgets/nightly.log</string>
     <key>StandardErrorPath</key><string>$HOME/Library/Logs/HyperMe/budgets/nightly.log</string>
   </dict></plist>
   EOF
   mkdir -p "$HOME/Library/Logs/HyperMe/budgets"
   launchctl bootstrap "gui/$(id -u)" "$plist"
   ```

   To remove it: `launchctl bootout "gui/$(id -u)/dev.hyperme.budget-nightly"` and delete the
   plist.

3. Each morning:

   ```sh
   sh "$HOME/Library/Application Support/HyperMe Dev/tools/budget-nightly.sh" --check \
     --tool "$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality"
   ```

   It prints `green` (exit 0), `red` with the reason (exit 1: a red result, a run that could not
   read the store, or a result older than 36 hours), or `no data` (exit 3: no store, an empty
   store, a file of another shape, no dictation in the window, or too few dictations to judge). When red, the coordinator opens or updates one issue with speeds and percentages
   only, never how many dictations (spec Q-3, answered "A", 8 December 2026).

"Keep timing traces" off means no traces to read: the report says "no data", not green.
