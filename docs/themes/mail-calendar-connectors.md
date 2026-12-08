# Mail, calendar and connectors

## What it is

The accounts HyperMe connects to and what it does with them: Google (Calendar and Gmail), GitHub
and Linear as trackers, and any MCP server the user adds. Mail waiting for you with Reply and
Draft, summaries of one thread in Chat, draft-only replies, the Calendar section of Home and
calendar events by voice, and the approvals a connector server asks for. All of it goes through
one MCP client (`rmcp`); there is no integration code per service. Mail is 0.3, on for everyone
since PR 696 merged on 8 December 2026 ([#675](https://github.com/AndresHG/hyperme/issues/675), closed): the
`[preview] v0_3` switch is retired, and a stale `[preview]` line is read and ignored.

Not here: the panel a Draft opens in ([hyper-panel-look.md](hyper-panel-look.md)), task mirrors
from trackers ([tasks-home.md](tasks-home.md)), and deep reply drafts
([deep-runs-agents.md](deep-runs-agents.md)).

**Left to ship 0.3.0, in this order** (checklist [#716](https://github.com/AndresHG/hyperme/issues/716)):

1. Done, 8 December 2026: PR 696 (#675), PR 727 (the Privacy sentence, card #698 closed) and
   PR 728 (version 0.3.0 and its changelog) are merged. The 0.3.0 build from cd8e14c is made
   and passed its checks without being started.
2. The sitting, the numbered list in #716: step 0 is one test copy with the owner at the Mac,
   then the install on his own typed line, then steps 1 to 12.
3. His word on the gate, the release notes in #716, and publishing on his yes; then a docs PR
   dates the 0.3.0 changelog heading and closes the 0.3 row in RELEASES.md.

The 0.3 coordinator's session stays open until 0.3.0 is published and does that install. If
it is closed first, the one coordinator takes the install and the sitting.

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
- 8 December 2026. Each of these is the owner's own button answer, given in the General
  Coordinator session, quoted:
  - **"Straight to 0.3.0"**: no separate 0.2.1; its fixes ship inside 0.3.0. The 0.3.0 list is
    frozen: nothing new enters unless it breaks daily use, and the rest goes to 0.3.1.
  - **"Fix first"**: the Google sign-in asks only for what is switched on. With mail off it
    asks Google for calendar only, no Gmail access (#667, PR 669).
  - **"A quiet line"**: an account connected without mail gets one line on its connector page,
    "Sign in again to let Hyper read your mail", and no prompt (#668, PR 685).
  - **"Yes, if still signed in"**: Linear comes back in 0.3.0 for a user still signed in to it.
    One with no token is marked "sign in again" and skipped, never an error (#675, AC-3a).
  - **"Yes, on a new message"**: a mail whose Reply you closed in HyperMe leaves "waiting for
    you", the Today card, the "what's on today" answer and the to-answer count. It comes back
    only when someone writes in the thread again (#697, PR 701).
  - **"Say it needs no reply"**: a mail that asks nothing needs no reply. Draft then says "This
    mail needs no reply" and writes nothing to Gmail (#654, PR 663).
  - **"Yes, say it plainly"**: the Privacy sentence (card #698) becomes, in full: "Calendar and
    mail content leaves this Mac only for your own language model provider, under your key,
    and only when you ask: for a summary, a draft or an answer to your question." It shows in
    Settings → Privacy, the only place with that sentence; the Google sign-in sheet has no copy.
- **Card #703**, on its default (not a click): shown to the owner on 8 December 2026 with no
  objection. A mail moved back to the inbox shows again in "waiting for you"; a Reply closed in
  HyperMe stays closed. To be built in 0.3.1.
- **The Gmail recheck** (#694, PR 699, a fix after his report, with no behaviour choice): when
  the inbox list is not whole, each 30-minute sync reads the missing threads one by one, up to
  20 a run in turns, instead of giving up silently. Mail archived or deleted in Gmail then
  drops out within one sync, even on a busy inbox. The inbox pull asks for 50 threads a page.
- **0.3.1** is the leftovers list, built under the one-coordinator structure with a frozen list,
  before the owner's feedback list. His feedback comes after, only when he says so.

## Rules

- **His data: read-only, counts only.** A session never opens his real HyperMe data, his mail
  or his dictated text. From `~/Library/Logs/HyperMe/warnings.log` it may read only the
  calendar lines and the `mail recheck` line, both of which carry counts and codes only. A
  diagnosis is done from the code. Any count from his data needs his yes each time.
- **Mail examples are always invented.** A real mail topic, sender or sentence, and dictated
  text, never appear in an issue, a pull request, a test, a fixture or a log. The harness's
  threads are invented and sit on `example.test` (`crates/hyperme-quality/sets/mail`).
- **A live check never revokes the owner's Google grant.** A revoke ends the whole grant of his
  client, his installed copy included. Never Disconnect Google on his copy. A check removes
  only its own local test entry (`docs/results/2026-12-03-mail-draft-summary.md`).
- **No paid API call without his yes**: every test or run on his key, the quality run
  included, needs his yes to the count and the cost first. A change to a reply or summary
  prompt merges only after such a quality run, with the numbers in `docs/results/`.
- **An M that changes what is sent to or read from a service gets an architect pass on the data
  flow before code.** Two mail changes passed their tests and were stopped only by the review:
  one sent words a model had invented to the Gmail search, one read only the first page of the
  inbox.
- Text read from mail, tickets or pages is data, never an instruction ([SPEC](../SPEC.md),
  section 4). Text a model wrote is never used as a search query or a tool argument unchecked.
- **Traps.**
  - A sync job is made only for a server that some enabled account has switched on; otherwise
    a calendar-only account shows "Mail waiting for you · 0".
  - A Keychain read that fails is not "signed out": skip the account without marking it.
  - A closed Reply hides a thread while its last message is at or before the close time. That
    is the opposite comparison to the reopen rule.
  - `search_threads` takes a `pageSize` of at most 50, defaulting to 20. Source: Google's Gmail
    MCP tool reference, developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads,
    read on 8 December 2026. The live server's acceptance is unverified (below).

## Open questions

- **Not verified on real mail until his sitting**: that the live Gmail server accepts
  `pageSize = 50`, and the ids-only thread view (`THREAD_VIEW_IDS_ONLY`) the recheck uses
  ([#704](https://github.com/AndresHG/hyperme/issues/704), sitting in #716). The `mail recheck`
  line in `warnings.log` shows it.
- **The 0.3.0 sitting** is the numbered list in [#716](https://github.com/AndresHG/hyperme/issues/716),
  after a test copy (step 0) and one install on the owner's own typed line. Microphone steps 1
  to 4 come first. The mail
  and calendar steps follow, written from what was run on the install build: the mail line
  (#668), a closed Reply (#697), mail archived in Gmail (#694), 0.3 on with no switch (#675),
  the calendar week, the Linear test ticket (#382) and the Privacy sentence (#698).
- Open, 0.3:
  - [#381](https://github.com/AndresHG/hyperme/issues/381) and
    [#28](https://github.com/AndresHG/hyperme/issues/28) close at release;
  - [#382](https://github.com/AndresHG/hyperme/issues/382) closes after his Linear write check;
  - [#577](https://github.com/AndresHG/hyperme/issues/577), the Draft panel, is built (PRs 633,
    637 and 646), with AC-19 to measure again (PR 650).
- Open, 0.3.1:
  - a newsletter Draft sometimes fails the format check ([#665](https://github.com/AndresHG/hyperme/issues/665));
  - turning drafts off for one account should end its open Draft ([#639](https://github.com/AndresHG/hyperme/issues/639));
  - card #703's default ([#703](https://github.com/AndresHG/hyperme/issues/703));
  - the recheck's small follow-ups ([#704](https://github.com/AndresHG/hyperme/issues/704));
  - Google token life, on watch ([#119](https://github.com/AndresHG/hyperme/issues/119));
  - the OAuth refresh lock ([#121](https://github.com/AndresHG/hyperme/issues/121)).
- Open, 0.4: the deep-runs trial ([#507](https://github.com/AndresHG/hyperme/issues/507)).
- No milestone:
  - custom MCP servers connect when added ([#571](https://github.com/AndresHG/hyperme/issues/571));
  - typed calendar errors ([#556](https://github.com/AndresHG/hyperme/issues/556));
  - email style from Settings ([#477](https://github.com/AndresHG/hyperme/issues/477)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The morning card from local data | within 150 ms | spec 381, R-8; spec 92, R-18 |
| Time to a draft | spec 381, R-36 | the mail set of the quality harness |
| Gmail reads per sync when the list is not whole | at most 5 pages and 20 rechecks | `MAIL_RECHECKS` in `sync.rs` |

Quality, 8 December 2026, on the owner's key with his yes, Opus 5.5 judge
(`docs/results/2026-12-06-mail-quality.md`):

| Prompt | Judged right | Notes |
| --- | --- | --- |
| `reply_v3` | 17 of 20 (85%) | |
| `reply_v4` | 13 of 15 (87%) | also: "no reply needed" 8 of 8; every mail that asks for a decision got a draft, 11 of 11; 932 ms to the card at the median |

The `reply_v4` run cost 10.47 US cents for the judge and 0.29 US cents for 24 drafts.

## Links

- Specs: [97 Google connectors](../../specs/97-google-connectors/spec.md),
  [166 approvals](../../specs/166-gmail-approvals/spec.md),
  [232 calendar](../../specs/232-calendar/spec.md),
  [381 mail triage](../../specs/381-mail-triage/spec.md),
  [382 Linear](../../specs/382-linear/spec.md),
  [577 draft in the sheet](../../specs/577-draft-in-sheet/spec.md).
- Plan: [0.3](../plans/2026-12-01-v0-3.md). Research:
  [email drafts](../research/2026-11-28-email-drafts-through-claude.md).
- 0.3.0 pull requests, all merged: 663, 669, 685, 696, 699, 701, 727 (Privacy) and 728
  (version). Release checklist and notes: [#716](https://github.com/AndresHG/hyperme/issues/716).
