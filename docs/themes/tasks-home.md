# Tasks and Home

## What it is

HyperMe's own task list (tasks with dependencies, the morning card, the scheduler, mirrors of
tracker issues) and the Home window with its sections: History, Chat, Insights, Commands,
Dictionary, and Settings inside Home, with Diagnostics and Report a problem. Home is where the
user reads and manages; the bubble and the sheet are where they act.

Not here: the Calendar section and mail rows ([mail-calendar-connectors.md](mail-calendar-connectors.md)),
the Commands page's content ([commands-router.md](commands-router.md)), and the design system
([hyper-panel-look.md](hyper-panel-look.md)).

## Decisions

- HyperMe keeps its own task list and rolls unfinished items over; daily tasks and email come
  before meetings (owner, 26 November 2026, [PRD](../PRD.md) Q-6, D-1 to D-3). The evening
  summary is deferred ([spec 92](../../specs/92-daily-tasks/spec.md)).
- An open task with neither a day nor a due date stays in Today after the day it arrived, until
  done or dropped, in the last group, oldest first, with no roll-over count (owner, 9 December
  2026, "Fix in 0.3.0 overnight"; [#737](https://github.com/AndresHG/hyperme/issues/737), spec 92
  R-21 amended). Shipped in 0.3.0, published 9 December 2026 from 1ad7d11; the order was shown to
  him in the re-check as default-and-veto. Of the two rare gaps found then
  ([#740](https://github.com/AndresHG/hyperme/issues/740), 0.3.1), one is fixed in review: such a
  task whose arrival day is after today (the Mac's zone moved west) shows in Today instead of no
  list. The other already held since #621: a Reply to-do reopened as new takes the sync's time
  and day, so it sorts among today's arrivals. Today's rule lives twice, in `belongs_to` and in the store's `WANTED` query:
  change both together.
- This project's own tickets live in GitHub Projects; task mirrors start with GitHub, then
  Linear.
- Home and History approved 27 November 2026 ([spec 98](../../specs/98-home-window/spec.md));
  Chat and Insights approved 29 November 2026, "Approve all three"
  (specs [271](../../specs/271-chat/spec.md) and [235](../../specs/235-insights/spec.md)).
- Settings lives inside Home ([spec 257](../../specs/257-ui-framework/spec.md), approved
  28 November 2026); Style is a page in Settings, not a Home section (owner, 29 November 2026).
- No telemetry: traces stay on the Mac, with a Diagnostics view and a report bundle the user
  previews (owner, PRD Q-18, [spec 200](../../specs/200-diagnostics/spec.md)).
- Insights are computed on the Mac.
- With history off, History lists the failed dictations with audio in pages of 50, as every
  dictation with it on ([#1333](https://github.com/AndresHG/hyperme/issues/1333)). A short page tells
  the page that nothing is left, so a filter belongs in the store's `scan`, never on a page after it.
- History's correction box fits its text, 4 to 10 lines, then scrolls, and keeps a height set by
  hand (owner, 17 December 2026, [#1050](https://github.com/AndresHG/hyperme/issues/1050)). The
  sizing is `fitText` in `app/web/src/lib/ui`, since macOS 14's web view has no `field-sizing`;
  Chat's field grows with code of its own and can move to it.

- Task rows (feedback theme C, owner's notepad of 6 December 2026 and his words of 17 December
  2026; [#1029](https://github.com/AndresHG/hyperme/issues/1029)): a mail task reads
  "Sender · Subject", both cut to fit, with no "Reply:"; every row carries a small soft tag for its
  source (Mail, the connector's name, "You" for one added in HyperMe) in one list; Reply and Draft
  never move on hover; a narrow row folds its tools into "⋯"; no Rename button (double-click, or
  Enter on the focused title). The tag's look went to the owner as a default-and-veto card
  ([#1048](https://github.com/AndresHG/hyperme/issues/1048)); he did not accept it and picked,
  from machine-made frames on 17 December 2026: a coloured source icon after the check (a grey
  person for his own tasks), in Home a short tint behind it for Mail (blue), Linear (teal) and
  Calendar (green), none for GitHub or his own; every row one line of one height at rest; on
  hover or keyboard focus the row grows and shows Reply, Draft and "⋯" on a line under its text,
  in Home and in the quick panel (Reply and Draft there too). This settles feedback items 11
  and 12 (buttons that moved on hover, buttons that overlapped on a narrow window). The trade he
  accepted: when the pointer leaves an open row it folds and the rows below lift by one line, so a
  fast flick down can land on the next row's actions line rather than its check (never on another
  row's Done); keyboard focus only grows the row downward.
  A row narrower than 200 points (Home's smallest window) drops its icon, keeps a few letters of
  its title while the marks give way, and wraps its actions inside the row (design pass on #1033;
  default and veto, #1063).
- Open on an issue's row (owner's feedback 54, 20 December 2026;
  [#1167](https://github.com/AndresHG/hyperme/issues/1167)): a to-do mirrored from a GitHub or
  Linear issue shows **Open** on its actions line, in Today and Later, opening the issue's page at
  its source; its icon is the service's own mark, in one colour and unaltered, as their brand pages
  ask (Linear's turns from teal to the label colour; its row keeps the teal tint), 12 points wide
  as the mail icon. The owner accepted the word ("Open", the tooltip "Open in GitHub" or "Open in
  Linear") and the marks as proposed, "Sí, así vale" (20 December 2026, through the coordinator).
- Alerts and "Remind me later" (owner, 23 December 2026, by button, "Sí a las seis";
  [spec 1291](../../specs/1291-alerts/spec.md), approved; slice 1, the alert at the hour, and the
  first part of slice 2, syncs beside the scheduler's loop, are built and wait for their Mac run;
  Remind me later is built in Home, the quick panel (3a, 3b), on the alert itself (slice 4) and by voice
  (slice 5), and so are the Alerts group in Settings and the menu's pause (slice 7), and quiet in a call (slice 8), none yet run on a Mac;
  so are the reading, storage and rules of Google's reminders (6a), whose card is still to do; the rest
  is not;
  [#1291](https://github.com/AndresHG/hyperme/issues/1291)):
  - a to-do with a time alerts 10 minutes before, and again at its time if the first got no answer;
  - Later (⌘K) opens the times to put it off, in the alert, and Esc closes that alert;
  - meetings alert when Google Calendar's reminders say, and 2 minutes before;
  - what came due with the Mac closed comes together on return;
  - in a call to-dos wait, for an hour at most, and meetings do not;
  - "for Thursday", with no hour, alerts at 9:00.

  What one alert shows, who may speak and each moment's 60 seconds are rules in
  `crates/hyperme-core/src/alerts/` (`view.rs`, `speaker.rs`, `words.rs`). The app follows them in one
  place, `keep_the_alert`: anything that may change what is up calls `tasks::alerts_changed()` and
  decides nothing itself. What came with the lid shut, during a dictation or with nobody there waits,
  and speaks when it can.
  An edit's text left alone for 2 minutes gives its place to the alert, a Draft only to a meeting that is
  about to start, and both come back as they were. The morning card is the alert of the to-dos on it.

  A call is another app with the microphone for 30 seconds, on the list of call apps or not (`call.rs`).
  Who uses it comes from the app's one sensor (`app/src-tauri/src/call_sense.rs`, shared with meetings);
  where macOS cannot say, nothing is held. A meeting HyperMe records is a call at once
  (`tasks::meeting_recorded`, told by the recorder of spec 1293 at each change). An alert of to-dos that is up when a call starts goes too, with
  its mark, and has the rest of its minute later.

  When they come is `[alerts]` in the config (`config/sections.rs`), kept by the store so that every write
  plans by it. A value it cannot read counts as that row's default: a bad one must not silence alerts. The
  pause's end is kept in the store, and `alerts::paused` alone says whether it still runs.

  Put-off to-dos sit below the active ones with a small separation and no sections. What a row can do
  to its reminder is in one place, `app/src-tauri/src/tasks/put_off.rs`, which Home's `tasks_act` and the
  quick panel both call, and an alert's Later for all its to-dos at once; each of its changes keeps what
  undoes it, for ⌘Z. An alert is
  always Hyper's own, never a macOS notification. How it looks and moves is
  [spec 1276](../../specs/1276-hyper-moves/spec.md). Taken in the spec and not named in the
  question he answered, so his to overrule: no sound, declined events stay silent, "Remind me
  later" replaces Tomorrow, and a meeting about to start passes a Draft left alone (section 11).

## Rules

- A page calls Rust only through the generated bindings (`app/web/src/lib/bindings.ts`); after
  changing a command, regenerate them ([CONTRIBUTING](../../CONTRIBUTING.md), "Checks").
- A change to a page runs the page checks and, on a Mac, the screenshot checks
  (`app/ui-tests`).
- The owner's own history, chats and tasks are read for counts, classes and timings only, never
  text, with his yes each time and read-only
  ([platform-build-tests.md](platform-build-tests.md), "Rules").
- Chat's list is one page of the newest 200 threads, never more. A thread opened from past that
  page (an answer card's ⌘O) is read by its id with `chat_thread` and kept at the list's end only
  while it is open ([#400](https://github.com/AndresHG/hyperme/issues/400)).
- The agent's threads (spec 922, R-22) carry a mark, a label (clean or private) and the accounts read, stored before each read. Every way to ask in one goes to
  the agent's model (`chats::answer_any`), never to Chat's; there is no Switch model, and its text is plain, with no live link. A thread from before the mark
  counts as private, from accounts not known. What HyperMe adds under an answer (`Turn::note`: an account not read, a partial list) shows with it and is
  never sent in a follow-up. Disconnecting an account deletes the threads that read it.
- What an agent's answer used shows on the card and in Chat by title and time only (`pill::UsedView`). A page never gets an address: it asks for the item by its
  place in the turn's list, and `chats::chat_open_used` checks the kept address again before it opens it (spec 922, R-21, R-30). Its date is written by `commands::event`, as on the event card; tests and page images take theirs from
  `app/web/src/lib/pieces/used-when.json`, which `agent_calendar.rs` holds to the code.
- Sheets: the order they opened decides both which one Esc closes and which one is drawn on
  top (`Sheet`'s stack). A page's own keys under a sheet check `onTopSheet` before acting; a
  question meant to sit over another sheet opens only once that sheet shows
  ([#374](https://github.com/AndresHG/hyperme/issues/374)).
- A task row's tag, sender and shown title are made in one place, `RowLabels`
  (`app/src-tauri/src/tasks/today.rs`), for Home's Today, Later and the quick sheet. The stored
  title of a mail task keeps "Reply: " (the briefing and Chat read it); only the row drops it.
  The tag's word comes from the connectors' presets (`into = "mail"` is Mail; otherwise the
  connector's name), never a table in code (#1029).
- An issue row's link comes from `RowLabels` too (`LineRow.link`, `issue_link`): only a pull with
  `into = "issues"` and only `https://`. Its command (`tasks_open_issue`) takes the task's id and
  reads the link from the store, never from the page, as Reply does (#1167).
- History's list (`HistoryList.svelte`) keeps a scroll cheap
  ([#1191](https://github.com/AndresHG/hyperme/issues/1191)): the viewport is read at most once a
  frame; the day cards are built when the items change and each day's label is formatted once,
  never when a row is measured; the rows in view come from a binary search over their tops; a row
  above the viewport whose measured height differs from its estimate never moves what is in view;
  rows sit on a `translateY`. The list never writes the scroll position while a scroll runs, as one
  of the two is lost ([#1273](https://github.com/AndresHG/hyperme/issues/1273)): the difference
  waits in `shift` until the scroll stops or nears the top. A row's estimate follows the list's
  width (`lineLength`, from the row's columns and the body font): change it with either, so little
  is left to correct. Page checks count the reads and labels
  (`history-scroll-*`), and a real trackpad flick runs it nightly (`live::history_flick_keeps_place`,
  and `live::history_flick_reaches_top` for the list's start,
  `scripts/rig-live.sh` run 2f); keep them when changing the list.
- Home's reports to Rust that a later decision reads (`home_draft_changed`, which Quit reads)
  are synchronous commands, so they land in the order sent; an async one can land late
  ([#634](https://github.com/AndresHG/hyperme/issues/634)).
- A task title a command writes starts with a capital letter, set once in
  `commands/task_actions.rs` (`task_title`), never in a page; only that letter changes, and a
  first word that is a name with an inner capital, a link or a number is left alone. Tasks
  mirrored from mail, GitHub or Linear keep their titles
  ([#1027](https://github.com/AndresHG/hyperme/issues/1027), owner's feedback 22). So is a first
  word with a `/` or a `.` followed by a letter or digit: a bare domain, a path or a file name
  (`example.com`, `src/main.rs`, `package.json`; [#1057](https://github.com/AndresHG/hyperme/issues/1057)).
- Home opens wholly on a display: its saved place (R-4) is kept when it fits one display (the Dock
  included), else moved the least onto the display it overlaps most (the main one if none), clear of
  the Dock, and shrunk only past that area's size (`hyperme_core::geometry::fit_window`,
  [#1061](https://github.com/AndresHG/hyperme/issues/1061)).
- What is deleted from the to-dos' file (to-dos, events, mail summaries) and from the dictionary's is
  overwritten ([#1429](https://github.com/AndresHG/HyperMe/issues/1429), `deleted_words.rs`). A new
  function of `task_store.rs` that takes words away calls `empty_log_after`, or they stay in the
  write-ahead log. Costs: [25 December 2026](../results/2026-12-25-deleted-words.md); limit:
  [#1438](https://github.com/AndresHG/HyperMe/issues/1438).
- A dictation does not wait behind an async task that waits for a store. The to-dos' and the dictionary's
  are read straight from async tasks, and the rebuild of #1429 holds their locks as long as it takes: a task
  that waits on its worker can stop the timers and connections of the whole app. So their locks, and a lock
  that is kept across a call to one of them (`Alerts.planning`, `READS`, Home's state, `Asked::writing`), are
  taken with `hyperme_platform::store_lock::lock`, which gives the worker's other tasks to another thread
  first; the call itself stays where it was, in its order. The main thread still waits (#1653).

## Open questions

- Alerts (spec 1291), to prove while building: Google's reminders have not been seen in a real
  `list_events` answer (6b looks first; without them only the 2-minute alert comes), and that a real call app is seen on the owner's Mac (slice 8; the
  hosted Mac sees a small app of ours, `live::call_is_noticed`).
- State on 9 December 2026, after 0.3.0 was published: #400, #374, #634 and #740 are in the 0.3.1
  milestone; #490, #228 and #349 have no milestone.
- Quit during a slow ⌘↵ save shows nothing until the save lands (PR 632's choice); whether to
  show that the quit waits is the owner's call, on the card
  [#790](https://github.com/AndresHG/hyperme/issues/790)
  ([#634](https://github.com/AndresHG/hyperme/issues/634), item 2).
- Quit waits for ever when Home's page never answers `home://quit`: no timeout or fallback
  ([#791](https://github.com/AndresHG/hyperme/issues/791)).
- GitHub mirrors: a renamed or transferred repository brings a second task ([#490](https://github.com/AndresHG/hyperme/issues/490)).
- Report a problem: record outbound calls with a fake opener ([#228](https://github.com/AndresHG/hyperme/issues/228)).
- Later: people and names ([#349](https://github.com/AndresHG/hyperme/issues/349)); memory and the graph come after 1.0
  ([research](../research/2026-11-29-entities-and-graph.md)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The morning card from local data | within 150 ms | spec 92, R-18 |
| Home open and closed | the app's idle memory budget | `docs/results/2026-11-26-home-window-memory.md` |

## Links

- Specs: [92 daily tasks](../../specs/92-daily-tasks/spec.md),
  [98 Home and History](../../specs/98-home-window/spec.md),
  [1291 alerts and Remind me later](../../specs/1291-alerts/spec.md),
  [200 diagnostics](../../specs/200-diagnostics/spec.md),
  [235 Insights](../../specs/235-insights/spec.md), [271 Chat](../../specs/271-chat/spec.md).
- [UX.md](../UX.md), "Home"; research:
  [Chat page layout](../research/2026-12-05-chat-page-layout.md).
- Roadmap tracker: [#28](https://github.com/AndresHG/hyperme/issues/28).
