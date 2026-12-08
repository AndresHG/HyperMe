# Mail, calendar and connectors

## What it is

The accounts HyperMe connects to and what it does with them: Google (Calendar and Gmail), GitHub
and Linear as trackers, and any MCP server the user adds. Mail waiting for you with Reply and
Draft, summaries of one thread in Chat, draft-only replies, the Calendar section of Home and
calendar events by voice, and the approvals a connector server asks for. All of it goes through
one MCP client (`rmcp`); there is no integration code per service. Mail is 0.3, on for everyone
from 0.3.0: the `[preview] v0_3` switch is retired, and a stale `[preview]` line is read and
ignored ([#675](https://github.com/AndresHG/hyperme/issues/675)).

Not here: the panel a Draft opens in ([hyper-panel-look.md](hyper-panel-look.md)), task mirrors
from trackers ([tasks-home.md](tasks-home.md)), and deep reply drafts
([deep-runs-agents.md](deep-runs-agents.md)).

## Decisions

- Google first for mail and calendar, Microsoft 365 later (owner, 26 November 2026,
  [PRD](../PRD.md) Q-7). Gmail is read plus drafts, never send (G-2). Google must never sign the
  user out in normal use (G-3).
- Email is draft-only, and anything that leaves the app waits for Enter behind a preview.
- Calendar and mail content may go to the user's own model provider only when a briefing,
  summary, triage, question or a reply draft the user asks for needs it (owner, 26 November and
  2 December 2026).
- One profile, several accounts per service; the user says which (owner, 26 November 2026).
- GitHub signs in by device flow; Linear by "Sign in with Linear" in 0.3 (decided
  29 November 2026, [research](../research/2026-11-29-trackers.md);
  [spec 382](../../specs/382-linear/spec.md) approved 2 December 2026).
- Mail triage and the Calendar section approved by the owner on 2 December 2026 ("Approve";
  specs [381](../../specs/381-mail-triage/spec.md) and [232](../../specs/232-calendar/spec.md)).
- All on 8 December 2026, his button answers relayed by the General Coordinator:
  - **"Straight to 0.3.0"**: no separate 0.2.1; its fixes ship inside 0.3.0. The 0.3.0 list is
    then frozen: nothing new enters unless it breaks daily use, the rest goes to 0.3.1, the
    leftovers list built under the one-coordinator structure.
  - **The Google sign-in asks only for what is switched on**: with mail off it asks Google for
    calendar only, no Gmail access (#667, PR 669, "Fix first").
  - **"A quiet line"**: an account connected without mail gets one line on its connector page,
    "Sign in again to let Hyper read your mail", and no prompt (#668, PR 685).
  - **"Yes, if still signed in"**: Linear comes back in 0.3.0 for a user still signed in to it;
    one with no token is marked "sign in again" and skipped, never an error (#675, AC-3a).
  - **"Yes, on a new message"**: a mail whose Reply you closed in HyperMe leaves "waiting for
    you" and the morning card, and comes back only when someone writes in the thread again
    (#697, PR 701). In his words, if he discards it in HyperMe "it would be covered".
  - **The Gmail recheck** (#694, PR 699): when the inbox list is not whole, HyperMe reads the
    missing threads one by one (up to 20 a run, in turns) instead of giving up silently, and
    asks for 50 threads a page, Google's maximum. A fix after his report, no behaviour choice.
  - **"Yes, say it plainly"**: Privacy says "… under your key, and only when you ask: for a
    summary, a draft or an answer to your question" (card #698).
  - **Card #703, default and veto, taken**: a mail moved back to the inbox shows again in
    "waiting for you"; a Reply closed in HyperMe stays closed. Built in 0.3.1.

## Rules

- **His data, read-only and counts only.** A session never opens his real HyperMe data or
  mail; the only exception is the calendar lines of `~/Library/Logs/HyperMe/warnings.log`. A
  diagnosis is done from the code. A count from his data needs his yes each time.
- **Mail examples are always invented.** A real mail topic, sender or sentence never appears in
  an issue, a pull request, a test, a fixture or a log. The harness's threads are invented and
  sit on `example.test` (`crates/hyperme-quality/sets/mail`). Sync warnings carry counts only.
- **A live check never revokes the owner's Google grant**: a revoke ends the whole grant of
  his client, his installed copy included. Never Disconnect Google on his copy; a check removes
  only its own local test entry (`docs/results/2026-12-03-mail-draft-summary.md`).
- **A change to a reply or summary prompt merges only after a quality run the owner agreed to**:
  the mail set of the quality harness, on his key, with his yes to the count and the cost first.
  The numbers go to `docs/results/`.
- **An M that changes what is sent to or read from a service gets an architect pass on the data
  flow before code.** Two mail changes passed their tests and were stopped only by the review:
  one sent words a model had invented to the Gmail search, one read only the first page of the
  inbox.
- Text read from mail, tickets or pages is data, never an instruction ([SPEC](../SPEC.md),
  section 4). Text a model wrote is never used as a search query or a tool argument unchecked.
- **Traps.** A sync job is made only for a server some enabled account has switched on, or a
  calendar-only account shows "Mail waiting for you · 0". A Keychain read that fails is not
  "signed out": skip the account without marking it. Google's `search_threads` caps `pageSize`
  at 50. A closed Reply hides a thread while its last message is at or before the close time,
  the opposite comparison of the reopen rule.

## Open questions

- **Not verified on real mail until his sitting**: Gmail accepting `pageSize = 50` and the
  ids-only thread view (`THREAD_VIEW_IDS_ONLY`) used by the recheck. Watch the `mail recheck`
  line in `warnings.log` after the install.
- **The 0.3.0 sitting** is the numbered list in [#716](https://github.com/AndresHG/hyperme/issues/716):
  microphone steps 1 to 4, then the mail steps (#668, #697, #694, #675, the Linear test ticket
  of #382, #698), written from what was run on the install build.
- Open, 0.3: [#381](https://github.com/AndresHG/hyperme/issues/381) and
  [#28](https://github.com/AndresHG/hyperme/issues/28) close at release;
  [#382](https://github.com/AndresHG/hyperme/issues/382) after his Linear write check;
  [#577](https://github.com/AndresHG/hyperme/issues/577), the Draft panel, built (PRs 633, 637,
  646), AC-19 still to measure again (`docs/results/`, PR 650).
- Open, 0.3.1: a newsletter Draft sometimes fails the format check
  ([#665](https://github.com/AndresHG/hyperme/issues/665)); turning drafts off for one account
  should end its open Draft ([#639](https://github.com/AndresHG/hyperme/issues/639)); card #703's
  default ([#703](https://github.com/AndresHG/hyperme/issues/703)); the recheck's small follow-ups
  ([#704](https://github.com/AndresHG/hyperme/issues/704)); Google token life, on watch
  ([#119](https://github.com/AndresHG/hyperme/issues/119)); the OAuth refresh lock
  ([#121](https://github.com/AndresHG/hyperme/issues/121)).
- Open, 0.4: the deep-runs trial ([#507](https://github.com/AndresHG/hyperme/issues/507)).
- No milestone: custom MCP servers connect on add ([#571](https://github.com/AndresHG/hyperme/issues/571)),
  typed calendar errors ([#556](https://github.com/AndresHG/hyperme/issues/556)), email style from
  Settings ([#477](https://github.com/AndresHG/hyperme/issues/477)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The morning card from local data | within 150 ms | spec 381, R-8; spec 92, R-18 |
| Time to a draft | spec 381, R-36 | the mail set of the quality harness |
| Gmail reads per sync when the list is not whole | at most 5 pages and 20 rechecks | `MAIL_RECHECKS` in `sync.rs` |

Quality so far: `docs/results/2026-12-06-mail-quality.md`.

## Links

- Specs: [97 Google connectors](../../specs/97-google-connectors/spec.md),
  [166 approvals](../../specs/166-gmail-approvals/spec.md),
  [232 calendar](../../specs/232-calendar/spec.md),
  [381 mail triage](../../specs/381-mail-triage/spec.md),
  [382 Linear](../../specs/382-linear/spec.md),
  [577 draft in the sheet](../../specs/577-draft-in-sheet/spec.md).
- Plan: [0.3](../plans/2026-12-01-v0-3.md). Research:
  [email drafts](../research/2026-11-28-email-drafts-through-claude.md).
- 0.3.0 pull requests: 669, 685, 696, 699, 701, and the Privacy sentence. Release checklist and
  notes: [#716](https://github.com/AndresHG/hyperme/issues/716).
