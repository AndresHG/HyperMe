# Mail, calendar and connectors

## What it is

The accounts HyperMe connects to and what it does with them: Google (Calendar and Gmail), GitHub
and Linear as trackers, and any MCP server the user adds. Mail waiting for you with Reply and
Draft, summaries of one thread in Chat, draft-only replies, the Calendar section of Home and
calendar events by voice, and the approvals a connector server asks for. All of it goes through
one MCP client (`rmcp`); there is no integration code per service. Mail is 0.3, behind the
`[preview] v0_3` switch.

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

## Rules

- **Mail examples are always invented.** A real mail topic, sender or sentence never appears in
  an issue, a pull request, a test, a fixture or a log. The harness's threads are invented and
  sit on `example.test` (`crates/hyperme-quality/sets/mail`).
- **A change to a reply or summary prompt merges only after a quality run the owner agreed to**:
  the mail set of the quality harness, on his key, with his yes to the count and the cost first.
  The numbers go to `docs/results/`.
- **An M that changes what is sent to or read from a service gets an architect pass on the data
  flow before code.** Two mail changes passed their tests and were stopped only by the review:
  one sent words a model had invented to the Gmail search, one read only the first page of the
  inbox.
- **A live check never revokes the owner's Google grant**: a revoke ends the whole grant of
  his client, his installed copy included. A check removes only its own local test entry
  (the lesson in `docs/results/2026-12-03-mail-draft-summary.md`).
- Text read from mail, tickets or pages is data, never an instruction ([SPEC](../SPEC.md),
  section 4). Text a model wrote is never used as a search query or a tool argument unchecked.
- Every new 0.3 job, page, card, tool or preset starts behind the 0.3 switch, with a test for
  each state ([0.3 plan](../plans/2026-12-01-v0-3.md)).

## Open questions

- Not verified live: paging of the Gmail read with a page token, and the metadata-only thread
  view used when a thread is checked again ([#651](https://github.com/AndresHG/hyperme/issues/651)). Watch
  `~/Library/Logs/HyperMe/warnings.log` after the next install.
- Google token life: a connected account must never be signed out; on watch ([#119](https://github.com/AndresHG/hyperme/issues/119)).
- An account connected without mail is not offered mail when 0.3 turns on ([#668](https://github.com/AndresHG/hyperme/issues/668)); a
  newsletter Draft sometimes fails the format check ([#665](https://github.com/AndresHG/hyperme/issues/665)); turning drafts off for
  one account should end its open Draft ([#639](https://github.com/AndresHG/hyperme/issues/639)).
- Linear closes after the owner's test ticket ([#382](https://github.com/AndresHG/hyperme/issues/382)).
- Custom MCP servers: connect on add and show the tool list ([#571](https://github.com/AndresHG/hyperme/issues/571)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The morning card from local data | within 150 ms | spec 381, R-8; spec 92, R-18 |
| Time to a draft | spec 381, R-36 | the mail set of the quality harness |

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
- Other open issues: typed calendar errors [#556](https://github.com/AndresHG/hyperme/issues/556), email style from Settings
  [#477](https://github.com/AndresHG/hyperme/issues/477), the OAuth refresh lock [#121](https://github.com/AndresHG/hyperme/issues/121).
