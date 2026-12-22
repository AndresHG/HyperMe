# HyperMe

HyperMe is a lightweight, open-source copilot for your daily work on the desktop. One
always-on-top overlay that takes voice in and gets work done ("voice to done"): dictation, quick
commands ("create a ticket for this in GitHub"), short answers, a daily task list, email drafts
and meeting notes. Mac first; Linux and Windows later.

This is a personal agent for daily work, not a coding assistant. It never does coding work
itself; a later version may hand a task to Claude Code ([docs/PRD.md](docs/PRD.md)).

## Names

- The program is **HyperMe**. Folder, repository and package names are lowercase: `hyperme`.
- The assistant is addressed as **"Hyper"** ("Hyper, create a ticket for this in GitHub").
  Use that in UI copy, examples and any future wake word.
- Always write the full name HyperMe in public text; plain "Hyper" is used by many other apps.

## Read first

- `docs/VISION.md`: where HyperMe is going: a personal assistant for the workday, its three
  pillars (proactive, voice first, learning over time), the knowledge base as 0.6 before 1.0, and
  the direction past it (owner's interview, 22 December 2026)
- `docs/PRD.md`: what HyperMe is, why and for whom; users, features and priority, non-goals,
  success, and the single list of open questions. The source of truth for scope
- `docs/SPEC.md`: requirements, architecture, budgets and safety rules
- `docs/SPEED_TEST.md`: Phase 0, the first thing to build
- `docs/ROADMAP.md`: the phases and their gates, and the gap to Wispr Flow (adopted 25 November 2026)
- `docs/RELEASES.md`: version numbering, what each version (0.1 to 0.6) brings and when, and
  triage of new asks into versions (adopted 27 November 2026)
- `docs/plans/2026-11-26-phases-1-2.md`: phases 1 and 2 cut into chunks for parallel threads
- `docs/plans/2026-11-29-v0-2.md`: how 0.2 is delivered: the 0.2 preview switch (removed on
  4 December 2026: 0.2 is the default), waves of sessions, and the engineering rules every 0.2 session follows (owner, 29 November 2026)
- `docs/plans/2026-12-09-v0-3-1.md`: the frozen list of 0.3.1: each item with its criteria and
  the automatic check for each, what needs a person, and the order of work (owner, 9 December 2026)
- `docs/plans/2026-12-10-test-system.md`: the frozen list of the test system, the version after
  0.3.1 and before the owner's feedback list: what "robust" means as checks a machine answers,
  thirteen threads with criteria and checks, where each runs, what is cut, the owner's decisions
  and the audit (draft, 10 December 2026)
- `docs/plans/2026-12-01-v0-3.md`: how 0.3 (email) is delivered: what exists and what has no
  spec, the 0.3 preview switch (removed on 8 December 2026: 0.3 is the default), the waves and the rules that never bend
- `docs/PITCH.md`: pitch, positioning against Wispr Flow, and the ledger of claims still to earn
- `specs/25-dictation-core/`: draft Phase 1 spec, design and slices (approved 6 December 2026)
- `specs/96-provider-settings/`: draft spec for choosing the speech and cleanup provider in Settings
- `specs/92-daily-tasks/`: draft phase 4 spec for the task list with dependencies, the morning card
  and the scheduler (core slices 1 to 6 approved to start, 26 November 2026)
- `specs/93-personal-dictionary/`: Phase 2 spec for the personal dictionary (approved 27 November 2026)
- `specs/151-voice-edits/`: phase 3 spec for voice edits of selected text ("Hyper, make this shorter";
  approved 27 November 2026, first work of phase 3)
- `specs/166-gmail-approvals/`: spec for approvals asked by connector servers (MCP form
  elicitation), first for Gmail (approved 27 November 2026)
- `specs/182-trace-store/`: phase 2 spec for local traces of every dictation (the `tracing`
  crate, a SQLite trace store, the timing log on spans; nothing leaves the Mac); implemented
- `specs/200-diagnostics/`: spec for the Diagnostics view in Settings, stage bars on History
  items, the Report a problem bundle the user previews and attaches to an issue, and local crash
  files (approved 27 November 2026)
- `specs/257-ui-framework/`: spec for moving the UI to Svelte 5, TypeScript and Vite, with
  typed command bindings and Settings inside Home (owner asked for state-of-the-art libraries,
  27 November 2026; approved 28 November 2026)
- `specs/267-ground-truth-samples/`: spec for correcting a whole dictation in History and
  keeping it, with its audio, as a sample the quality harness scores new models against (approved 28 November 2026)
- `specs/27-voice-commands/`: 0.2 spec for voice commands: the router, three stages (keywords, a
  classifier, a small model for the fields), local actions with undo, outside actions behind a
  preview, and the commands that ship in 0.2 (approved 28 November 2026)
- `specs/381-mail-triage/`: draft 0.3 spec for mail: threads waiting for you newest first with
  Reply (opens Gmail) and Draft (a draft-only reply after a preview), summaries of one thread in
  Chat (approved by the owner, 2 December 2026; the 0.3 preview switch was removed by #675)
- `specs/271-chat/` and `specs/235-insights/`: 0.2 specs for the Chat and Insights pages of Home, with
  slices in their `tasks.md`; `docs/ux/commands-page.md` is the design note and AC-n of the Commands
  page (#231, M); all three approved by the owner, 29 November 2026. Style is a page in Settings,
  not a Home section (owner, same day)
- `specs/232-calendar/`: 0.3 spec for the Calendar section of Home (week and day views, as Google Calendar) and
  calendar events by voice behind the preview card; approved by the owner, 2 December 2026
- `specs/382-linear/`: 0.3 spec for Linear as a tracker: "Sign in with Linear" (OAuth discovery
  and client registration), the preset, and the ticket command and mirrors made tracker-generic
  with GitHub unchanged (approved by the owner, 2 December 2026)
- `specs/391-dot-quick-sheet/`: 0.2 spec for reaching HyperMe from the bubble (the dot):
  hover, click, right-click, a shortcut, dragging, the ring, a tabbed quick sheet (Today, Waiting,
  Chat, Dictations) with an ask box, and the answer card's way into Chat (approved by the owner,
  2 December 2026: a draggable bubble, a resizable sheet). On the Mac the bubble is a native Swift
  piece and everything else stays in Rust and the web page (owner, same day, D-8): the logo
  pill, which stays on screen while the pill and cards open beside it (QS-11, QS-12)
- `specs/507-deep-runs-trial/`: spec for the deep-runs trial (deep reply drafts in the
  user's own Claude Code, read-only, behind a switch of its own; the agent's asks on a card);
  approved by the owner, 6 December 2026; built after 0.3's own work and #561, no date
- `specs/560-provider-layer/`: draft spec for one provider layer: every provider on its own API
  (Anthropic Messages, OpenAI Responses, Groq's compatible API), reasoning levels per model, one
  entry per provider, and a default model for tasks with per-task overrides (approved 6 December 2026)
- `specs/671-test-rig/`: spec for the test rig: a machine runs every step before the owner does
  (the input seam and replay microphone, the mic-start tool, nightly checks, the budget report);
  approved by the owner in full, 8 December 2026
- `docs/CLEANUP.md`: the rules that delete old build output, and the daily job that applies them
- `docs/RUNNER.md`: the self-hosted runner on the owner's Mac for the Rust and Swift Mac jobs of CI,
  its guards and its setup (issue 1058)
- `docs/RELEASING.md`: how a release is built, signed, notarised and published, and how updates work
- `docs/FIELD.md`: existing projects and what to borrow from each
- `docs/research/2026-11-27-telemetry-and-tracing.md`: local tracing, what other users' copies may
  send, and backends (research; PRD Q-18 decided: no telemetry, a report bundle)
- `docs/research/2026-11-29-entities-and-graph.md`: people, companies and the graph for the memory
  work, now 0.6 before 1.0: what exists, the plan, the hooks 0.2 to 0.4 keep (section 8) and the owner's
  decisions E-1 to E-12 (section 9.1, 29 November 2026)
- `docs/research/2026-11-29-trackers.md`: GitHub and Linear MCP servers for "create a ticket" and
  task-list mirrors (research for #270; decided 29 November 2026: GitHub device-flow sign-in, Linear in 0.3)
- `docs/research/2026-11-30-speech-providers.md`: speech providers measured on the owner's clips,
  30 November 2026: Speechmatics, OpenAI `gpt-transcribe`, Soniox and Gemini on speed, accuracy and
  cost. Verdict: keep Speechmatics (research; long dictations still open)
- `docs/UX.md`: UX and UI by phase (one shape at the bottom centre: dot, pill, card and quick sheet; the Home window; settings and menus), with mockups in `docs/ux/` (draft)
- `docs/DESIGN.md`: the macOS design system (native window chrome, the type scale, the 4-point
  grid, radii, semantic colours, behaviour rules) and `app/web/src/lib/ui/tokens.css`. Required
  reading before any UI work; a test holds every page to the tokens
- `docs/RESEARCH.md`: verdict, product focus, pitch and field map from the research of
  24 November 2026
- `KICKOFF.md`: the first two sessions, step by step
- `docs/research/2026-12-08-how-we-build.md`: how the work is organised, adopted by the owner on
  8 December 2026: one coordinator, themes as files, four gates, one decision queue
- `docs/research/2026-12-10-how-we-test.md`: how HyperMe is tested: what each layer catches, what
  the field does, the layers to add (the real app on a clean Mac, live checks with test accounts, an
  update test, a short pass by the owner) and the owner's decisions of 10 December 2026
- `docs/themes/`: one file per big area with its decisions, rules, open questions, budgets and
  links. Read the theme file of the area you work in before you start, and update it in your
  pull request
- `CONTRIBUTING.md` and `specs/README.md`: how a change is sized, specified and tested

## Current phase

**0.3.2 released on 17 December 2026** (three fixes to mail drafts from the 0.3.1 sitting), after 0.3.1 on 13 December (the leftovers of 0.2 and 0.3), 0.3.0 on 9 December (email and calendar), 0.2.0 on 8 December (voice commands and the to-do list) and 0.1.0 on 3 December (dictation, phases 1 and 2). The 0.2.1 fixes shipped inside 0.3.0; there was no separate 0.2.1 (owner, 8 December 2026).

Work now goes into the test system (`docs/plans/2026-12-10-test-system.md`), under the one-coordinator structure (below) with its list frozen; the owner's feedback list comes after, only when he says so (`docs/RELEASES.md`).

**Phase 1: dictation core.** The owner approved it on 26 November 2026 (`docs/PRD.md` Q-2); its
code is merged and its gate (a week without Wispr Flow, idle budgets) is under way. On the same
day the owner asked to start phase 2 work, and the design of the Google connector and daily tasks,
in parallel: `docs/plans/2026-11-26-phases-1-2.md` cuts that work into chunks. The first public
release still waits for the phase 1 and phase 2 gates. A week of daily use in a gate is an
important check, but development does not stop to wait for it (owner, 27 November 2026).
Otherwise, do not start a phase before the gate of the previous one has passed. When a gate
passes, update this section and record the evidence in `docs/results/`.

## Decisions already made

- Rust core inside Tauri 2, with a thin web UI. The overlay is an NSPanel on macOS.
- Cloud speech and language-model APIs first. No local models for dictation in version 1;
  meetings on device (below) are the decided exception.
- Every provider sits behind a trait. Model names live in config, never in code.
- Connectors go through MCP (one client, `rmcp`). No integration code per service.
- No agent framework runtime (OpenClaw, Hermes and similar). A small in-process
  tool-calling loop is enough.
- SQLite for storage. Secrets in the OS keychain, never in files, logs or commits.
- Dependencies must be MIT, Apache-2.0 or BSD. Never copy GPL code (VoiceInk,
  FluidVoice): read it for ideas only.
- MPL-2.0 is allowed only for the Tauri dependencies named in `deny.toml` (`option-ext`,
  `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`), unmodified; Zlib (`foldhash`) and
  ISC (`libloading`) likewise for those crates only (owner, 26 November 2026). MIT-0 likewise for
  `borrow-or-share` only, which the JSON-schema validator `jsonschema` brings in (owner,
  29 November 2026).
- Anything that creates, sends or posts outside the app shows a preview and waits for
  confirmation. Email is draft-only.
- Success means an open-source project other people install and use. What sets it apart
  is speed and lightness, with the full feature set (owner, 24 November 2026).
- The first gate is Wispr Flow performance, shown by a command-line tool on the owner's
  own utterances. No overlay is needed for it.
- Dictation is in Spanish and English, one language per dictation, detected
  automatically. Mixed-language sentences are not a requirement.
- Privacy boundary: audio, transcript, dictionary, app name and the text before the
  cursor may leave the machine, under the user's own keys. Window text or a screenshot
  only behind a visible switch that is off by default. Never password fields. No
  telemetry. Audio stays on the Mac: dictation history (audio and text) is on by default,
  kept 30 days or unlimited, under a size limit the user sets, so a dropped connection never
  loses a dictation (owner, 26 November 2026; this replaces "no audio kept on disk").
  The text the user selects may go to their own cleanup provider when they ask Hyper to edit it
  (owner, 27 November 2026, spec 151). Calendar and mail content from a connected account may go to the user's own language-model
  provider, only when a briefing, summary, triage, question or a reply draft the user asks for needs it (owner, 26 November 2026; reply drafts added by the owner, 2 December 2026, spec 381).
- The versions are dictation (0.1), voice commands and the to-do list (0.2), email (0.3), meetings
  (0.4), agents (0.5) and the personal knowledge base (0.6), all before 1.0 (owner, 27 November,
  21 and 22 December 2026). The knowledge base holds memory ("Hyper, remember …"), facts, people,
  companies and contexts in a folder of Markdown files on the user's Mac. Facts arrive without
  approval from meetings HyperMe transcribed (behind a switch), what the user tells Hyper, Chat and
  agent sessions; work mail and calendar go through an accept card; a new person or company, or a
  merge, waits for a yes (owner, 22 December 2026, `docs/VISION.md` V-8, V-9; this replaces
  "memory after 1.0" and "nothing learned without approval"). See `docs/RELEASES.md` and
  `docs/PRD.md` section 7.5.
- 0.5 is agents (owner, 21 December 2026, by button), before 1.0, which now means 0.1 to 0.6 stable (owner, 22 December 2026): Hyper's own agent ("Hyper, do something" when no fixed command fits, on the small in-process
  loop above, no framework) and full delegation of a task, coding work included, to the user's own
  Claude Code or Codex. Its gate is to be specified. See `docs/RELEASES.md`.
- Deep runs (owner, 2 December 2026; 0.4): a heavy task (a reply draft, a call summary, a Chat
  question) may be handed, when the user starts it, to the user's own Claude Code or Codex on their
  own login, in a project they chose. The material of that one task and the user's words may go to
  the agent; the agent may use every folder and tool of its own setup to look things up, read-only,
  and search and fetch the web (each search and page shown as it happens): no shell, secret files
  refused, and every write it asks for is refused and shown as refused. The result comes back to
  the task's own card and leaves the app only after Enter. No background, scheduled or batch runs.
  See `docs/research/2026-12-02-deep-drafts.md`.
- This project's own tickets live in GitHub Projects.
- After dictation comes smart routing and actions; the first tracker connector is GitHub,
  not Linear (owner, 25 November 2026). See `docs/ROADMAP.md`.
- Licence: MIT OR Apache-2.0, dual, at the user's option (owner, 25 November 2026).
- No Apple Developer account for now: macOS releases ship unsigned (the local identity, not
  notarised), as VFS does, and Developer ID is decided later. Linux and Windows matter more than
  notarisation (owner, 27 November 2026). See `docs/RELEASING.md`.
- This repository is the one that goes public. It was recreated on 26 November 2026 with its
  history rewritten so that internal project names never appear; the private original is the
  archive (owner, 26 November 2026). See `docs/LAUNCH.md`.
- `docs/ROADMAP.md` is the adopted plan; it replaces the old phase table in `docs/SPEC.md`
  (owner, 25 November 2026).
- Code-of-conduct reports go through GitHub private reporting, like security reports; no
  personal email in the repository (owner, 25 November 2026).
- Public positioning leads with the full copilot ("the open-source voice copilot for your
  workday"), and says plainly that it starts with dictation. The name HyperMe stays for the
  public launch (owner, 25 November 2026). See `docs/PITCH.md`.
- Notes and contexts (owner, 27 November 2026): when a call is detected HyperMe asks "Transcribe?"
  every time and never records without a yes; tags are two-level contexts (Customers > Amazon),
  each a file in the memory folder; facts and to-dos link to meetings only through contexts. See
  `docs/ROADMAP.md`, "Notes, memory and contexts".
- People, companies and the graph (owner, 29 November 2026; in 0.6 with memory since 22 December 2026): three kinds
  of thing (person, organisation, context), each a file in the memory folder with a stable id;
  groups are labels, not folders (amends the line above); a spoken name links on a clear match
  and asks on a tie; no person or company is created or merged without a yes (facts about them may arrive by themselves, V-9); no Contacts access
  at first. See `docs/research/2026-11-29-entities-and-graph.md`, section 9.1.
- Paid accounts (owner, 27 November 2026): no sign-in replaces the speech key. "Continue with ChatGPT"
  is the only plan sign-in; there is no Claude sign-in, so Claude subscribers use an Anthropic key, paid
  by their plan's monthly API credits on Max, Ultra and Team. Launching a Claude Code or Codex task by
  voice uses their own command line on the user's login, never an embedded interface; deep runs
  bring a read-only result back in 0.4 (below), and full delegation, coding hand-offs included, moved to 0.5 (owner, 21 December 2026). See
  `docs/research/2026-11-27-paid-accounts-and-agent-sessions.md`.
- HyperMe stays standalone (owner, 27 November 2026): it is the one that learns and grows
  (facts, notes, memory, contexts), and other tools may read that memory through its MCP server.
  It never indexes or searches the user's files or answers questions over them, and has no
  chat-app sources. A separate app with an MCP server is reached as an ordinary connector, never
  through shared code.
- Meetings run on device first: Apple's on-device recognizer for the live transcript, and a
  cleanup setting of cloud (Groq, default), local model, or off (owner, 26 November 2026). See
  `docs/ROADMAP.md`, "Meetings on device". Dictation stays on cloud speech.

## Budgets (targets to design against)

| Measure | Target |
| --- | --- |
| Idle memory | under 100 MB |
| Idle CPU | near 0% |
| Key-down to recording | under 50 ms |
| Key release to cleaned text | under 800 ms |

## Open decisions: ask the owner, do not assume

The single list is `docs/PRD.md` section 12. The interview of 26 November 2026 settled the
earlier ones here: Google first for mail and calendar, actions wait for Enter, daily tasks and
email before meetings, first users are people in tech companies (no group first since 22 December 2026), and the
research checks are dropped.

## How the work is organised

One coordinator session and no layers (owner, 8 December 2026). 0.2.0 and 0.3.0 were finished by
their own coordinators; this shape applies from 0.3.1 on.

- **The coordinator** is the only session that asks the owner, installs or touches his running
  copy, and hands out the screen. It writes no product code.
- **Threads** are short: one issue, one writer per area of code, its own worktree, ended when
  its pull request merges. At most three to five write at once.
- **Themes are files**, not sessions: `docs/themes/<theme>.md`.
- **Gates** are fresh passes at fixed points of the build path, each defined in
  `.claude/agents/`: `architect`, `critic`, `design`, `verifier`. These are the project's own,
  not a plugin's agent of the same name.
- **Questions for the owner** are cards in one queue (`docs/DECISION_QUEUE.md`): blocking, or
  default and veto. Where the build path says to ask the owner, a thread opens a card and goes
  on with the rest; the coordinator asks him.
- **A version** has its list frozen on day one; what is not done is cut or moved. No dates on
  a version or its items (owner, 9 December 2026; this replaces "two weeks").
- **What reaches the owner is already tested** (owner, 9 December 2026): nothing is given to
  him to try unless a machine ran that same step first and it passed. Each bug he finds in a
  sitting is counted in `docs/results/sittings-ledger.md` and gets a check.

## The build path

Every new piece of code follows these steps, in this order (owner, 6 December 2026). The size of
the change (S, M or L, `CONTRIBUTING.md`) sets how heavy each step is; a step is never skipped
without saying so in the pull request.

1. **Understand it.** Say what the feature or fix is and why, in the issue.
2. **Ask the owner about behaviour.** Any choice about what the user sees or what HyperMe does is
   his; ask in plain words before building. Run a longer interview only when the behaviour is
   still unclear after that, never as a ritual.
3. **Look before building.** Search this repository for code that does the job or comes close,
   and generalise it so both places share it. Then look for a well-kept, widely used library.
   This can happen before or after the spec, but before code. Say what was found in the issue
   (S, M) or in the spec's "Prior art and reuse" section (L).
4. **Write it down.** S: the expected behaviour and a repro. M: `AC-n` in the issue. L: a spec,
   approved before production code.
5. **Review the design (L, and any M that adds a module, changes an interface, or changes what
   data goes to or comes from an outside service).** An architect
   pass and a critic pass on the spec and design, each in a clean context, before the spec is
   approved. Their findings are answered in the spec. For a change to the data flow alone, the
   architect's pass is a short one on that flow.
6. **Test first, and only tests that earn their place.** Each test proves one behaviour or one
   logic change and cites its `AC-n`. No test written to raise a count, to restate the code, or to
   cover the same behaviour twice.
7. **Review the result in a clean context.** After the code is written and the tests pass, a
   reviewer that did not write it checks that the change does what was agreed, misses nothing
   and overlaps nothing that exists. The review is told what the costly failure would be and
   answers MERGE or FIX FIRST with file and line. Anything that takes keyboard or mouse input
   from other apps, or touches the live dictation path, gets two independent reviews. A change
   the user sees also gets the design pass, on screenshots a machine made. Merge only after the
   fixes are pushed and every check is green.
8. **Verify before it is called done** (owner, 8 December 2026). A verifier that did not write
   the change runs its tests or the built app against each `AC-n` and answers passed, failed or
   "needs a person", with evidence. No hands-on step reaches the owner unless the verifier ran
   it first and wrote the step from what it ran.

The passes of steps 5, 7 and 8 are defined in `.claude/agents/` (`architect`, `critic`, `design`,
`verifier`); call them by name, in a fresh context, and give each what its file asks for. If
your session does not offer the project's gate by that name, start a general agent, tell it to
read the gate's file and follow it, and say in the pull request that you did.

| Step | S | M | L |
| --- | --- | --- | --- |
| Owner's answer on behaviour | if any behaviour changes | yes | yes |
| Reuse and library check | one line in the issue | in the issue | in the spec |
| Written down as | repro and expected behaviour | `AC-n` in the issue | spec, approved |
| Architect and critic on the design | no | when it adds a module, changes an interface, or changes what data goes to or comes from an outside service | yes |
| Clean-context review after the code | one | one | one, or two for input and dictation code |
| Design pass on screenshots | if the user sees the change | if the user sees the change | if the user sees the change |
| Verifier against each `AC-n` | its test passes; a full pass before any step goes to the owner | yes | yes, each slice |

**A machine check of the running app** (owner, 13 December 2026, #976; spec 975, section 9). Every
change that alters what the user sees or what HyperMe does brings, in its pull request, a check
that runs the app itself, for each line that fits: an E2E test (`scripts/rig-e2e-lib.sh`,
`e2e.yml`) when a page, a command, a setting, a typed or scripted ask, a scripted dictation, a
connector or a model's answer reaches it, citing the item's `AC-n` and asserting the words on
screen and what the stand-ins received (if `e2e.yml` filters the Google block by paths, the item's
files are under that filter or the filter is widened; spec 975, section 8); a live check (`scripts/rig-live.sh`, nightly) for a native window, the bubble, a drag, a
menu, focus, a paste or real key events, not done until one scheduled night is green; an approved
image (`pages-look.yml`) for how a page looks, with the design pass on the machine's images; unit tests only for logic with nothing new on
screen. And without exception:

1. A tool limit is never a reason. If the rig cannot reach the behaviour, the thread builds the
   missing rig piece first. Only the owner, on the item's own decision card, may accept the item
   without it, and then its hands-on step reads "not automated yet, #<issue>" (never a P-code).
   The thread never decides that.
2. Only spec 671's P1 to P7 skip a machine (`specs/671-test-rig/spec.md`, section 6), and the step
   names its code.
3. A fault the owner found gets the check that would have found it, failing first, in the fix's
   pull request; its row in `docs/results/sittings-ledger.md` names that check.
4. The item's hands-on step is tagged `[run: e2e::<test>]` or `[run: live::<check>]`.
5. A Google, Linear or GitHub behaviour checked against the stand-in is also covered by the live
   connector check (`examples/test_account.rs check` in `crates/hyperme-providers`, by hand until
   `live-connectors.yml`, #881) when the change alters what is sent to the service: a new tool, new
   arguments, a new scope.

## Spec first, test first

- Size every change S, M or L before coding (`CONTRIBUTING.md`). L gets
  `specs/<issue>-<slug>/spec.md` with `AC-n` criteria, approved before production code; M keeps
  its `AC-n` in the issue; S starts from a failing test.
- Write the failing test before the code. Each test cites the `AC-n` it proves; a bug fix starts
  with a test that reproduces it.
- Tests never call a paid API or need a key: use local fakes and test servers.
- CI (`.github/workflows/`) runs fmt, clippy, tests, a full-history secret scan and the licence
  and advisory policy in `deny.toml`. A red check is fixed, never skipped or allowlisted to pass.
- Never merge a pull request while any check on its head is red, CI or local. Wait for every
  check, or fix the red one first. PR 268 merged with its Linux check red and broke master's
  Linux build. GitHub does not enforce this, so a lapse in CI billing cannot block merges
  (owner, 28 November 2026).
- Keep platform code behind a trait or a `cfg(target_os)` module, so Linux and Windows can follow
  macOS without touching the core.

## Working rules

- Check external API shapes against the provider's current docs before coding against
  them. Speech and model names changed more than once in 2026.
- API keys come from environment variables or the keychain. Never print, log or commit them.
- Measure before optimising. Write numbers to `docs/results/` with date, machine and
  network.
- Reuse before building (owner, 3 December 2026). Before writing new code, look in this
  repository first: if a module already does the job, use it, and if one comes close, generalise
  it so both places share it. Never duplicate code. Then look for a state-of-the-art library:
  well known, maintained and widely used, not a small one-person project. Write our own only
  when there is a strong reason, such as the existing option missing the budgets above, and say
  why in the pull request. Keep code modular and follow the language's best practice.
- Keep dependencies few: no weak or needless crates, but never a reason to rewrite what a strong
  library already does. Say why each new crate is needed in the commit message.
- When borrowing code, record the source repository, commit and licence in `NOTICE.md`.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and tests pass before every commit.
- Changed files end in a pull request into `master` with its `## Lessons` filled in: never
  a commit on `master`, never left uncommitted. An uncommitted plan was missing for the
  session that needed it, and a clean-context check found six errors (PR 1).
- Rename an auto-created `claude/*` branch before the first push. GitHub cannot re-point
  a pull request's head.
- A claim about the field or a competitor in `docs/` names its source or says it is
  unverified. The first analysis took its own field list as checked and its headline was
  wrong (PR 1).
- Small commits with clear messages. Open a GitHub issue for anything deferred.
- The owner uses the installed HyperMe.app on the same Mac where sessions build and test. Never
  quit it by name (`osascript -e 'quit app "HyperMe"'`, `killall hyperme`, `pkill -f hyperme`):
  that quits the owner's copy too. Stop only the process you started, by its pid. A copy run from
  `target/` or a temporary folder is a test copy: it keeps `~/Library/Application Support/HyperMe
  Dev` and opens no window unless asked (`HYPERME_WALKTHROUGH`, `HYPERME_OPEN_HOME`,
  `HYPERME_OPEN_SETTINGS`). Those windows show on the owner's screen, so open them only when a
  check needs them, and never replace or reinstall `~/Applications/HyperMe.app` unless the owner
  asked. On 28 November 2026 about 30 test copies and several quits by name looked to the owner like
  HyperMe opening and closing windows at random.
- Build output fills the owner's disk: each worktree's `target/` grows to 5 to 20 GB, and on
  29 November 2026 there were 338 GB of them. Build with `CARGO_INCREMENTAL=0`. When your pull
  request merges, remove your worktree (`git worktree remove <path>`), which takes its `target/`
  with it. `scripts/clean-builds.sh` runs daily and enforces the rest (`docs/CLEANUP.md`); run it
  by hand with `--apply` when the disk is low.
- Work data from the owner's employer is out of scope until the owner says otherwise.
- The repository is meant to be public. Never commit audio, transcripts, meeting notes, personal
  or family details, or anything naming the owner's employer, clients or other projects.
  `docs/results/` holds numbers only.
