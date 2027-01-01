# Deep runs and agents

## What it is

Handing one heavy task (a reply draft, later a call summary or a Chat question) to the user's
own Claude Code or Codex, on their own login, in a project they chose, read-only, with the
result coming back to the task's own card. Also everything about other agents and paid accounts:
plan sign-ins, HyperMe's own MCP server that lets other tools read its memory, and coding
hand-offs, decided for 0.5 on 21 December 2026 and now in 0.5.2 (owner: out of 0.5 on 30 December, numbered
0.5.2 on 31 December 2026). HyperMe is a personal agent for daily work and never does coding work itself.

Not here: the quick draft and its card ([mail-calendar-connectors.md](mail-calendar-connectors.md)),
and how this repository's own agents work ([platform-build-tests.md](platform-build-tests.md)).

## Decisions

- Deep runs (owner, 2 December 2026, DD-1 to DD-7): started by the user, one task, the agent
  may read every folder and tool of its own setup and search the web, each search and page
  shown; no shell, secret files refused, every write refused and shown as refused; the result
  leaves the app only after Enter; no background, scheduled or batch runs
  ([CLAUDE.md](../../CLAUDE.md), [research](../research/2026-12-02-deep-drafts.md)).
- The trial: deep reply drafts in Claude Code only, behind a switch of its own, approved by
  the owner on 6 December 2026 ("Approve the spec";
  [spec 507](../../specs/507-deep-runs-trial/spec.md)).
  Checked again against master and Claude Code on 22 December 2026 and cut into nine slices
  ([tasks](../../specs/507-deep-runs-trial/tasks.md)); he approved that refresh the same day. Slices 1 to
  7 are written, and so is the half of 8 that needs no sign-in (invented mails that try to turn the agent); the contract check passed on the real Claude Code 2.1.352 on 23 December and did not pass with the runner that lets go (below); their hosted checks have not run and none is merged yet; 0.3.4, which they waited for, came out on 23 December; the trial day waits for his word.
- A run may use the tool servers its project has configured, with no list to pick from (owner, 24 December 2026; he is not firm on the
  list). One yes per project on a card that shows each command, asked again only if the list changes; servers that need a key or a sign-in, and
  those added to Claude Code for one project, stay out of the trial (owner, by button, the same day; spec 507, section 12, slice 7b).
- A tool server that a deep task starts can read what Hyper knows, and no card says so (owner, 1 January 2027: whoever adds a tool
  should take it as understood; [#1357](https://github.com/AndresHG/hyperme/issues/1357)). The README says it. Claude Code itself is
  kept out of the knowledge folder and of HyperMe's own data. Codex runs and coding tasks are asked about in 0.5.2.
- Paid accounts (owner, 27 November 2026): no sign-in replaces the speech key; "Continue with
  ChatGPT" is the only plan sign-in; a Claude Code or Codex task runs on their own command line
  on the user's login, never an embedded interface
  ([research](../research/2026-11-27-paid-accounts-and-agent-sessions.md)).
- Handing over from "Hyper, …" (owner, 24 December 2026; then for 0.5, now 0.5.2: out of 0.5 on 30 December, numbered on 31 December 2026): when a task is too big Hyper proposes it ("¿se lo paso a Claude
  Code?") and Enter accepts; asked for directly, it goes without asking. Forms and anything complicated on the web are a reason to
  hand over; Hyper itself only looks things up there. One step of his before Claude Code starts is fine
  (the same day): he presses send there, and a deep run shows its start card. The rules sit in one place and can grow. Being built since
  the owner's go-ahead (24 December 2026), off for everyone; he reviews it later: [spec 922](../../specs/922-hyper-agent/spec.md).
- What Hyper knows, in a deep task (owner, by button, 24 December 2026; for 0.6): of what Hyper knows, a reply carries only what was
  already shared with that person; a task for himself may carry what Hyper knows of that one project, listed before it starts, with
  one key that takes all of it out, and keeps its conversation only if he chose so (spec 507, section 12). Not decided: whether such
  a task may also search the web. Our stricter default until he answers: it may not.
- No agent framework runtime; a small in-process tool-calling loop is enough.
- HyperMe stays standalone: it never indexes or searches the user's files; a separate app with
  an MCP server is an ordinary connector (owner, 27 November 2026).

- 0.4 waits for a button with which anyone can check deep tasks and turn them on (owner, 27 December 2026: "No, que esperen").
  Design approved by him the same day: [spec 507, Check it](../../specs/507-check-it/spec.md). Built so far: the check as the app runs it, and Deep task that
  checks first. What passed is known in memory only; there is no record file any more. The page is not connected yet.

## Rules

- The agent is the user's own, unmodified, and read-only: a change that lets a run write,
  run a shell, or start without the user is a change to a decision above and needs the owner.
- A run never drops `--restricted` or reads the user's own Claude Code settings: a permission stored
  there let a fake send go through unasked (spec 507, section 8, P-2). HyperMe decides every call
  before it runs, and only runs a Claude Code version that passed the contract check (R-12, R-13a).
- The agent starts let go, so it gets none of HyperMe's microphone and Accessibility permissions, or it does not start (spec 507,
  R-72). `let-go.yml` checks it every night on a hosted Mac, because Apple does not document the call.
- Mail text goes to the agent marked `client_composed`: sent plainly, an `@file` in a mail is read with no
  tool call for HyperMe to refuse (spec 507, R-7a, P-7).
- What leaves in a call's arguments is compared in one place, `outgoing` in the core, for deep runs and for Hyper's own
  agent (spec 922, R-19). The agent's side, `outgoing::Request`, is built and nothing calls it yet.
- What cannot be enforced is listed in spec 507, section 6. Read it before widening what a run may use.
- Examples and test projects are invented; a run on the owner's real mail or folders is his
  own step, never a thread's.
- A change to what a run is sent or may use changes what leaves the Mac, so it is L and gets
  the architect and critic passes; spec 507 had two rounds of each.

## Open questions

- The trial's decision rule (spec 507, R-40) says whether 0.4 builds deep runs as the
  research's slices say; it has no result yet ([#507](https://github.com/AndresHG/hyperme/issues/507),
  moved to the 0.4 milestone on 8 December 2026: there is no Later milestone).
- Seen once, on 24 December 2026: macOS asked before it opened a let-go Claude Code that Homebrew had downloaded, and held it unanswered for
  the 6 minutes the run lasted. What the card does then is the owner's to decide; HyperMe never removes the mark
  ([result](../results/2026-12-23-agent-contract.md)). After he pressed Open, the same check passed that day.
- Sending a run to the project the task belongs to, proposed on the start card
  ([#625](https://github.com/AndresHG/hyperme/issues/625)).
- Deep runs that extract knowledge for the knowledge base: research ([#508](https://github.com/AndresHG/hyperme/issues/508)).
- Whether Anthropic's rules for products that run Claude Code cover an app that starts the user's own
  copy: nobody writes to them and nothing waits (owner, 27 December 2026); he is reminded once, when he
  decides on publishing ([spec](../../specs/507-check-it/spec.md), 8a and 12).
- Codex reads files by running commands in its read-only sandbox, which meets "no shell", and its hooks
  do not see web searches: the owner decides before its adapter is built (spec 507, section 5).
- For 0.6: whether a deep task that carries what Hyper knows may also search the web (spec 507, section 12, K-6).
- Whether onboarding offers "Continue with ChatGPT" ([PRD](../PRD.md) Q-17).
- Phase 5, meetings, and phase 6, agents (0.5) and coding hand-offs (0.5.2) ([#29](https://github.com/AndresHG/hyperme/issues/29)).

## Budgets

Spec 507 sets a run's limits (spend, turns, time, and 10 minutes for an unanswered card) under
its "Budgets" heading. There are no background runs, so deep runs add nothing to the app's idle
budgets.

## Links

- Spec: [507 deep runs trial](../../specs/507-deep-runs-trial/spec.md).
- Research: [deep drafts](../research/2026-12-02-deep-drafts.md),
  [paid accounts and agent sessions](../research/2026-11-27-paid-accounts-and-agent-sessions.md),
  [email drafts through Claude](../research/2026-11-28-email-drafts-through-claude.md).
- [RELEASES.md](../RELEASES.md) for what 0.4 holds.
