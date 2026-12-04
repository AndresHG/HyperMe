# Insights: usage stats, computed on the Mac

**Status:** approved by the owner, 29 November 2026 ("Approve all three"). Open questions IN-1 to
IN-3 answered by the owner the same day (Decisions). Slices: [tasks.md](tasks.md).
**Issue:** [#235](https://github.com/AndresHG/hyperme/issues/235). **Size:** L (a new Home section
and a new store of daily totals that outlives the history's retention).
**Version:** 0.2 ([RELEASES.md](../../docs/RELEASES.md)), behind the "0.2 preview" switch
([plan](../../docs/plans/2026-11-29-v0-2.md)); the 0.2 preview switch was removed on 4 December 2026 (owner: "the default code should be 0.2"), so Insights is always on.
**Traces to:** spec [98](../98-home-window/spec.md) R-7 (words this week and time saved on the Home
page, `history.rs` `stats`); spec [27](../27-voice-commands/spec.md) R-28 (commands in history);
spec [92](../92-daily-tasks/spec.md) (the task store's `day_log`); spec
[182](../182-trace-store/spec.md) (traces); [PRD](../../docs/PRD.md) section 9 and Q-18 (no
telemetry).
**Mockup:** [docs/ux/insights.svg](../../docs/ux/insights.svg).

## What Wispr Flow's Insights page shows

Read on 29 November 2026 from Wispr Flow's help article "Your Usage tab: Track your dictation stats
in Wispr Flow"
([docs](https://docs.wisprflow.ai/articles/8760230576-your-usage-tab-track-your-dictation-stats-in-wispr-flow);
the page says only "last updated 18 days ago"). Not checked in the app itself.

- Insights is a sidebar item on Mac and Windows only; **Your usage** is its default tab, and the
  article says there are other tabs without naming them.
- **Words per minute**, a gauge; speaking time leaves out silence where it can. A "Top X%" ranking
  shows only when a ranking exists.
- **Fixes made by Flow**: words corrected (fillers and other fixes) and dictionary fixes
  (dictionary and snippet replacements).
- **Total words dictated**, lifetime, desktop and mobile together, and a desktop/mobile bar.
- **Desktop usage**: number of apps, and six categories ranked by words (personal messages, work
  messages, emails, AI prompts, documents, other), each with a usage level.
- **Activity heatmap**: a calendar grid by day, shaded in bands of daily words (0, 1 to 249, 250 to
  499, 500 to 749, 750 and more), with the **current and longest streak**; hovering a day shows its
  words, apps used and top app; arrows move four weeks at a time.
- Stats refresh at start, about hourly and after each dictation, and keep counting when Wispr's
  "never store my data" is on (counts only).

Not on that page: a time-saved figure. Earlier search results (29 November 2026) also mention a
percentile, a leaderboard, a month-over-month badge and share cards; the two help articles they
pointed to (voice profile, leaderboard) returned 404 when read, so those are **unverified**.

## What HyperMe takes, and what it leaves

| Wispr Flow | HyperMe | Why |
| --- | --- | --- |
| Words per minute | **Speaking speed** (words ÷ seconds of audio) | Cheap: words and audio length are in history |
| Total words | **Words dictated**, this week and all time | Already computed for the Home page (spec 98, R-7) |
| (none) | **Time saved** against typing at 40 wpm, net of speaking | Already on the Home page; the one number that sells dictation |
| Activity heatmap and streaks | **Activity** grid by day, current and longest streak | Daily totals only (R-3) |
| Fixes made by Flow | **Fixes**: dictionary replacements, and cleanup changes (words changed between transcript and text) | Both are known at dictation time; counted, never stored as text |
| Apps and categories | **Top apps** by words (five) | The app name is kept with each dictation already; Wispr's categories need a classifier, skipped |
| (none) | **Commands run**, by outcome, and **questions asked** | HyperMe's own (#235) |
| (none) | **Tasks done** this week and all time | From the task store's `day_log` |
| Ranking, leaderboard, share cards | Not taken | A ranking needs other users' numbers, so a server and telemetry (PRD Q-18) |
| Desktop/mobile split | Not taken | No mobile app |

## Problem

The owner asked for an Insights page modelled on Wispr Flow's (27 November 2026). The numbers it
needs are mostly in local data, but history keeps only 30 days by default, so "all time" and a
longest streak would forget everything older than a month. And the page must stay cheap: no
charting library unless one earns its weight, and no scan of every dictation each time Home opens.

## Goal

Home → Insights shows, at a glance: words this week and all time, time saved, speaking speed,
streaks with a day-by-day grid, fixes, top apps, commands run, questions asked and tasks done. All
of it is computed on the Mac from small daily totals, drawn with plain Svelte and SVG, and opens in
under 100 ms.

## Requirements

EARS form. "The app" is HyperMe on macOS. Behind the 0.2 preview switch.

### Daily totals

- R-1. When a dictation, command or question finishes, the app shall add to that local day's row
  in a `usage_day` table: dictations, words, speaking milliseconds, dictionary replacements, words
  changed by cleanup, commands by outcome, questions, and words per app for the day's apps.
  Numbers and app names only; no text (spec 182, R-5 applies).
- R-2. The write shall happen after the paste, on the history writer's background task, and never
  fail or slow a dictation (as spec 182, R-11).
  *Amended 29 November 2026 (coordinator review of PR 336):* the history has no writer task of its
  own; the count runs after the paste on a blocking thread, computes cleanup's word changes before
  taking the history store, and holds it only for one transaction of two upserts: 0.35 ms median,
  0.74 ms worst of 200 on a real file (M-series Mac, release build). The next dictation's history
  entry is made after recording has started (Phase 1 AC-2), so the write never reaches key-down.
  With the preview or Keep usage stats off, nothing is computed or written.
- R-3. `usage_day` shall be kept after the history items it counts are removed by retention, so
  all-time totals and streaks survive (IN-2). **Clear history** and a **Reset stats** button on the
  page shall delete it.
- R-4. While history is off, the app shall still keep `usage_day` unless **Keep usage stats** (on
  by default, under Settings → History, beside Keep timing traces) is off (IN-2).
- R-5. On first run after this ships, the app shall fill `usage_day` once from what it still
  holds, so the page is not empty on day one: dictations, words, speaking time, words per app and
  commands by outcome from history, and questions from Chat's threads. History does not keep
  dictionary replacements or words changed by cleanup per item, so those columns start at zero for
  the filled days and count from then on.
- R-6. Tasks done shall be read from the task store's `day_log` (spec 92), not copied.

### The page

- R-7. Home shall have an **Insights** section in the sidebar, sixth: Home, Chat, History,
  Commands, Dictionary, Insights, with ⌘6 (owner, 29 November 2026; spec 271, CH-4).
- R-8. The page shall show, top to bottom (IN-1):
  - a row of four tiles: **Words** this week (and all time below), **Time saved** this week (and all
    time), **Speaking speed** (words per minute over the last 30 days), **Streak** (current, and
    longest);
  - **Activity**: a grid of the last 26 weeks, one cell per day, Monday first, shaded in five steps
    by words that day; hover or focus shows the date, words, commands and the top app; arrows move
    back 26 weeks at a time as far as `usage_day` goes;
  - **Commands and questions**: commands this week and all time, a bar split by the six outcomes of
    spec 27 R-28 (done, confirmed, dropped, undone, failed, took too long; the same list and labels
    as the Commands page), and questions asked. A click on the commands opens Home → Commands with
    no filter; a click on the questions opens Chat. There is no click per outcome: the Commands
    page filters by group (All, Done, Needs a look), not by outcome;
  - **Tasks**: done this week and all time;
  - **Fixes**: dictionary replacements and words changed by cleanup, this week;
  - **Top apps**: five apps by words in the last 30 days, a bar each.
- R-9. A **streak** shall be the count of consecutive local days, ending today or yesterday, with
  at least one finished dictation or command. A day with none breaks it.
- R-10. **Time saved** shall use the Home page's formula (spec 98, R-7): words at 40 words a minute,
  less speaking time, never below zero per day. The same number shall show on the Home page and on
  Insights.
- R-11. **Speaking speed** shall be total words ÷ total speaking minutes over the window, rounded
  to a whole number, and shown only once the window holds at least 200 words.
- R-12. A tile or block with no data yet shall say so in one line ("Your first command shows here")
  rather than show zero charts; a block whose feature is off (commands with the preview switch
  off) shall not show.
- R-13. The page shall draw the grid and bars with Svelte and inline SVG or CSS from the design
  tokens; it shall add no charting library (decision D-2). Cells and bars carry text labels for
  VoiceOver.
- R-14. The page shall show a short line under the tiles: "Counted on this Mac. Nothing is sent."

### Reading

- R-15. The app shall expose one command, `insights(range)`, that returns every number on the page
  from `usage_day`, `day_log` and the history's current week, in one call, with no per-dictation
  scan beyond the current week.
- R-16. The page shall refresh when it opens and on the history push event (spec 98, R-22), at most
  once a second.

### Budgets

- R-17. `insights` shall return in under 20 ms with three years of `usage_day` (about 1 100 rows)
  on the owner's Mac.
- R-18. The page shall add under 10 kB gzipped to the Home bundle (Home's JavaScript is about
  45 kB, 16.6 kB gzipped, in the build of 29 November 2026), and nothing to idle memory or CPU while
  Home is closed.

## Acceptance criteria

*(fake)* runs in CI with fixtures; *(live)* is measured on the owner's Mac.

- AC-1 *(fake)*: A dictation, a command and a question each add the right counts to today's
  `usage_day` row; the row holds no text from the fixture (privacy grep). (R-1)
- AC-2 *(fake)*: With the store failing every write, dictations still paste. (R-2)
- AC-3 *(fake)*: After retention removes 40-day-old items, all-time words and the longest streak
  are unchanged; Clear history and Reset stats empty `usage_day`. (R-3)
- AC-4 *(fake)*: With history off, `usage_day` still fills; with Keep usage stats off, nothing is
  written. (R-4)
- AC-5 *(fake)*: On a history of 20 days and no `usage_day`, the first run fills 20 rows that match
  a hand count. (R-5)
- AC-6 *(fake)*: On a fixed clock and fixture: words, time saved, speaking speed, streaks (a run
  ending yesterday counts; a gap breaks it; a week across a daylight-saving change), commands by
  outcome, questions and tasks done all match a hand count; time saved equals the Home page's
  number for the same week. (R-8 to R-11)
- AC-6a *(fake)*: A fixture with one command of each of the six outcomes draws six bar segments
  labelled as on the Commands page; a click on the commands opens Commands with All selected, and
  a click on the questions opens Chat. A history-filled day has zero fixes and right counts
  otherwise. (R-5, R-8)
- AC-7 *(fake)*: With 150 words in the window, speaking speed is not shown; with 200, it is.
  Empty blocks show their line; with the preview switch off, the commands block is absent. (R-11,
  R-12)
- AC-8 *(fake)*: The Home bundle's `package.json` gains no dependency; a test over the page finds
  only token colours; every grid cell has an accessible label. (R-13)
- AC-9 *(fake)*: `insights` over 1 100 rows returns in under 20 ms on CI's machine as a guard; the
  page source makes no call but `insights`. (R-15, R-17)
- AC-10 *(live)*: Home's gzipped JavaScript grows by under 10 kB; `footprint` with Home closed is
  unchanged within 1 MB; numbers to `docs/results/`. (R-18)

## Non-goals

- Rankings, leaderboards, percentiles against other users (needs telemetry, PRD Q-18).
- Share cards or image export (IN-3).
- Wispr Flow's app categories (would need a classifier per app).
- Latency stats: Diagnostics (spec 200) owns them.
- Cost per provider: a later idea; `cost.rs` estimates exist but are not shown here.
- Goals, badges or nudges to dictate more.

## Pre-mortem

It is three months later and Insights failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| "All time" reset every month as history pruned items | Daily totals outlive history (R-3), AC-3 |
| The page took a second to open after a year of use | Daily rows, one query, 20 ms budget (R-15, R-17) |
| A chart library doubled Home's bundle | No library; SVG and CSS (R-13, R-18), AC-8, AC-10 |
| Time saved on Insights disagreed with the Home page | One formula, tested equal (R-10), AC-6 |
| A user with history off found counts kept and felt watched | A switch beside Keep timing traces, and the "nothing is sent" line (R-4, R-14) |
| App names in stats looked like tracking | Counts and app names only, kept local, Reset stats on the page (R-1, R-3) |

## Questions answered by the owner

Asked on 29 November 2026 through the 0.2 coordinator; the recommendation is first.

| # | Question | Options | Answer |
| --- | --- | --- | --- |
| IN-1 | Which numbers ship | A: the full set in R-8 (words, time saved, speaking speed, streaks and grid, commands, questions, tasks, fixes, top apps). B: the dictation four only (words, time saved, speed, streak). C: A plus share cards | A (owner, 29 November 2026) |
| IN-2 | Keep daily totals after history removes the dictations | A: yes, numbers and app names only, kept until Reset stats or Clear history, with a Keep usage stats switch (on). B: no; Insights covers only what history still holds (30 days by default) | A (owner, 29 November 2026) |
| IN-3 | Share cards (an image of your week, as Wispr Flow is reported to have) | A: not in 0.2. B: a copy-as-image button | A (owner, 29 November 2026: the full set without share cards) |

## Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | Computed locally from history, traces and the task store; nothing leaves the Mac | Owner, #235; PRD Q-18 |
| D-2 | No charting library: a 26-week grid and a few bars are a few dozen lines of Svelte and SVG; libraries such as Chart.js or LayerChart would add tens of kilobytes gzipped for this (size not measured here, unverified) | This spec, from the 0.2 rule "lightweight and fast" |
| D-3 | Time saved uses the existing 40 wpm formula, shared with the Home page | Spec 98, R-7 |
| D-4 | IN-1 to IN-3 as answered above: the full set of R-8, daily totals kept after history with a Keep usage stats switch, no share cards in 0.2 | Owner, 29 November 2026 |
