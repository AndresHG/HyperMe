# HyperMe releases

How HyperMe is versioned, what each version brings, and how new work finds its version. The phases,
their scope and their gates are in [ROADMAP.md](ROADMAP.md); this page binds them to version
numbers. A version not yet released has no date (owner, 9 December 2026). Adopted by the owner on 27
November 2026.

## Numbering

HyperMe follows [Semantic Versioning](https://semver.org/) with a 0.x series while the product
grows, as most open-source apps do while they move fast:

- **0.N.0**: one minor version per phase. The phase's gate is the release check.
- **0.N.x**: a patch: fixes, and small additions that serve the version's goal (see Triage).
- **0.N.0-alpha.K**: a trial build, an unsigned draft release that only the owner installs.
- **1.0.0**: when the full assistant (0.1 to 0.6) is stable: config, stored data and the MCP surface
  stop breaking between versions. After 1.0, a new major means a breaking change, never just new
  features.

In conversation, "version 3" means 0.3.

## Versions

| Version | Phase | Features | Gate (from ROADMAP.md) | Target |
| --- | --- | --- | --- | --- |
| **0.1** | 1 and 2 | Dictation as good as Wispr Flow: hold or hands-free, cleanup levels, personal dictionary with Wispr Flow import, provider settings with any key or a local server, Home and History, local traces and **Report a problem**, in-app updates; tone per app (#219), microphone handling (#221); samples: correct a dictation in History and keep it, with its audio, as ground truth for the quality harness (#267, owner, 28 November 2026); History in day cards with the whole text, Play, Copy and Correct on hover and details in a sheet (V0.1 polish, owner, 28 November 2026; Send feedback is Later, #295). First public release | Edits per 100 characters at or below Wispr Flow's 11.6, internal names right, a week of daily use | **Done: 0.1.0 released 3 December 2026.** The owner closed the version on his daily use; the open live checks, five small bugs and PR 378 moved to 0.2 (owner, 3 December 2026) |
| **0.2** | 3 and 4 (tasks) | Voice commands and the to-do list: one key for dictation, questions and commands; "Hyper, remind me to …"; the task list with dependencies, the morning card and nudges, with calendar events (the calendar page and events moved to 0.3); voice edits of selected text; answers in a card; GitHub tickets; Home sidebar: Commands, the commands run and what the agent did (#231); Insights, usage stats modeled on Wispr Flow's plus commands run and tasks done (#235, needs a spec first) | Commands and the to-do list every day for two weeks | **Done: 0.2.0 released 8 December 2026** ([record](results/2026-12-08-release-0-2-0.md)). He closed the version on his daily use, as with 0.1; the two weeks of use were skipped. The Google sign-in watch (#119), the late Bluetooth microphone start (#645, first) and the rest of the 0.2.1 milestone follow. There is no separate 0.2.1 release: the 0.2.1 milestone stays the work list, and the fixes merged before the 0.3.0 cut ship inside 0.3.0; the rest wait for 0.3.1 (owner, 8 December 2026) |
| **0.3** | 4 (email) | Email: Google mail triage, draft-only replies, approvals from connector servers; Home sidebar: Calendar with week and day views (#232); Linear as a tracker with sign-in (decided 29 November 2026); people-data hooks for the later people work (#353). Research on cleaning text while the user speaks (#220) moved to Later (owner, 7 December 2026: "0.3 stays about email and calendar. The research is done in a later version, with the speed pass.") | A week of daily mail drafts | **Done: released 9 December 2026, on the owner's word**, after his sitting on the install build (#716). The 0.2.1 fixes shipped inside it. The leftovers are the 0.3.1 milestone, built under the one-coordinator structure before his feedback list |
| **0.3.1** | patch | The leftovers of 0.2 and 0.3, and four slices of the test rig (spec 671: the replay device in the quality harness, the budget report and its nightly, the ledger with the owner's steps, the probe of a hosted Mac runner). The list is frozen: 29 issues and the four slices, each with its criteria and checks, in [the 0.3.1 plan](plans/2026-12-09-v0-3-1.md) (owner, 9 December 2026, by button: "Aprobar la lista (Recomendado)" and "Sí, las 4 piezas (Recomendado)") | Every criterion on the list passed by a machine, and by the verifier on the built app; one short sitting of the owner at the end for what only a person can check | **Done: 0.3.1 released 13 December 2026**, from master 9c994e7. No date was set beforehand (owner, 9 December 2026: "no pongas que algo tiene que ser en tal día") |
| **0.3.2** | patch | Three fixes to mail drafts found in the 0.3.1 sitting: a Draft switched off closes (#968), Gmail's approval card on the first Save (#978), and an account whose sign-in did not grant drafts shows Drafts as off, with Linear's write grant likewise (#990) | `scripts/version-gate.sh` green on the candidate; every hands-on step run by a machine first | **Done: 0.3.2 released 17 December 2026**, from master 6e96d06 (candidate a0e5a24; [record](results/2026-12-17-release-0-3-2.md)) |
| **0.3.3** | patch | The first part of the owner's feedback list: voice commands pick their own model (spec 1037) and catch near forms of the name (#1021), speech expects English and Spanish (#1025), cleanup survives a provider's limit (#1036), AssemblyAI as a speech provider (#1043), Chat in the question's language (#971), Today's rows (#1029), History's correction box (#1050), Home on a display (#1061) and the Dock (#1028), the sound's mute in Report a problem (#1075), and fixes to saving a provider's key (#1146), to menus, Today's mark and the calendar; the native quick panel (spec 1049) stays hidden | `scripts/version-gate.sh` green on the candidate; every hands-on step run by a machine first | **Done: 0.3.3 released 20 December 2026**; candidate 493a116 (PR 1144; b203b85 and dd7bad9 before it), gate run the same day ([steps](results/0-3-3-hands-on-steps.md), [record](results/candidates/493a1161b96ac95909e8dccba79edc1983c87af3.md)) |
| **0.3.4** | patch | The next part of the owner's feedback list: long dictations pasted in paragraphs (#1179), Open on a GitHub or Linear to-do and the services' own marks (#1167), History and calendar scrolling (#1191), smoother switches, walkthrough and voice bars (#1190, #1194); his decisions of 22 December 2026, dictations up to 5 minutes with a countdown (#1233) and the timing of a dictation's first sample (#1224); and, found on the way, no offer to close an issue already closed (#1138), chats no longer deleted early at launch (#1183), links in Chat (#1161) and a rare freeze at the end of a dictation (#1250); the native quick panel (spec 1049, with the fix for clicks outside it, #1213) stays hidden in 0.3.4 | `scripts/version-gate.sh` green on the candidate; every hands-on step run by a machine first, but for the two that need a person ([steps](results/0-3-4-hands-on-steps.md)) | **Done: 0.3.4 released 23 December 2026**, from master a7c8e66 (candidate b365cf8, after 9fe7ec2; [record](results/2026-12-23-release-0-3-4.md)). The owner approved the contents on 22 December 2026, as the coordinator relayed it |
| **0.3.5** | patch | The native quick panel, turned on for everyone (spec 1049; the web one stays for this version as the way back, and its removal is #1379, with the panel's other leftovers in 0.5.1, owner, 31 December 2026); a dictation into a busy app (#1390), one on a network that gets stuck (#1481) and the first one after a start with Hyper hidden (#1266); no click or key lost right after a key closes a card or the panel (#1559); History without jumps on a fast flick (#1273) and in pages with history off (#1333); Undo of a first due time on the Commands page (#1345); macOS's own tools started from one place (#1301); macOS 14.2 as the stated minimum (#1477, owner, 25 December 2026, as the coordinator relayed it). No 0.3.6 is planned: the owner wants 0.4 right after 0.3.5 (24 December 2026, as the coordinator relayed it). Side findings wait for a later patch or 0.4 (owner, 20 December 2026); the rest of the owner's feedback list is placed in the versions below (owner, 30 and 31 December 2026) | `scripts/version-gate.sh` green on the candidate; every hands-on step run by a machine first, but for those that need a person ([steps](results/0-3-5-hands-on-steps.md)); the owner has looked at the hop of the panel (step N-6); the panel's memory and CPU are in (step N-35) | **Done: 0.3.5 released 25 December 2026**, from master 35deb3a (candidate 272bcbd; [record](results/candidates/272bcbd2ffa276c89b3a18c5fa27ff5ef97a3be5.md), [memory and CPU](results/2026-12-25-quick-panel-native-memory.md)). Two limits of the panel, memory left after closing and CPU, were passed over for this version with the owner's yes, as the coordinator relayed it (#1590) |
| after 0.3.1 | patch | The test system, before the owner's feedback list: driving the built app end to end on a hosted Mac (spec 671 slices 6 to 8), the look of the native app (slice 4), and a read-only check of each connector and provider against the real service (owner, 9 December 2026, by button: "Sí, antes del feedback"). Its list is frozen when it starts: thirteen threads with their criteria and checks, what is cut, and the audit, in [the test-system plan](plans/2026-12-10-test-system.md) (draft, 10 December 2026) | The audit of how we build, shown to the owner; the plan's seeded-fault audit; `scripts/version-gate.sh` green on the candidate; no step reaches him that a machine has not run | No date; the owner started his feedback list on 17 December 2026, so what is left of this row runs beside it, in its issues |
| **0.4** | 5 | Meetings: "Transcribe?" on a call, live text while the call goes on and the final text after it, both made on the Mac, notes with their to-dos, the Meetings page. Left for later: tickets from an open item (tickets left 0.4 by his word, 26 December 2026; proposed tickets are in 0.6.1, owner, 30 December 2026), the calendar event and its guests (#1607), rooms (#1608), correcting the words (#1609), cleaning the text (#1610), repeated lines from the speakers (#1611), the question about the language (#1612) and search (#1613). Deep tasks, off by default (called deep runs in the plan of 2 December 2026): a reply draft handed to the user's own Claude Code, read-only, result back behind Enter, after a check the user starts from Settings (#507); call summaries and Chat questions come later (owner, 30 December 2026), and Codex is not in 0.4. Also: reminders by voice, when and whether alerts come, and Pause alerts (#1291); the black pill while dictating (#1364); Undo after Esc (#1486); a calendar that is easier to read (#1363, #1378); a command sends the selected text only when the words refer to it (#1567) | Over 5 real meetings, the owner accepts at least 8 of every 10 of his own proposed items with at most a small edit, and none is invented (spec 1293, section 11). Recorded after shipping, from his real use: it did not hold the release (owner, 30 December 2026) | **Done: 0.4.0 released 31 December 2026**, from master b8da6ce ([record](results/2026-12-31-release-0-4-0.md), [candidate](results/candidates/4b76771eaea5e416164a9f72b92355843d708186.md), [steps](results/0-4-0-hands-on-steps.md)). The gate of 5 real meetings is recorded after shipping. Live text and a real sleep in a meeting were not tried by hand, and the 20 minutes of recording are not a pass, on the owner's word. Known limits: up to about 10 MB of memory stays after a meeting until HyperMe is restarted (#1677), and "Transcribe?" may not come by itself (#1293) |
| **0.5** | 6 | First, the core of the knowledge base (owner, 28 December 2026: "Sí, adelántala"): the folder with people, companies and projects, "Hyper, remember …", the Knowledge page with Undo, Wrong and Forget, and learning from questions in Chat, behind a switch. Then agents (owner, 21 December 2026, by button: 0.4 meetings, 0.5 agents, 0.5 before 1.0): Hyper's own agent, off by default, "Hyper, do something" when no fixed command fits (feedback items 33 and 43; research in draft PR #928), on the small in-process tool-calling loop, no agent framework: its answers from calendar, mail and to-dos and its changes behind a yes. With them the first-run guide (#1548) and the pill's new animation and Hyper's moves (owner, 30 December 2026: they go in 0.5, for the user's experience). "This Mac" as a speech choice (spec approved 29 December 2026) ships with the guide if its tests pass, otherwise in a patch. The guide and the moves do not hold 0.5: what is not green goes in 0.5.1 (owner, 1 January 2027). A to-do whose day is counted from another one is saved with the same day as now, and its card asks to check it (#1704; owner, 2 January 2027). Knowledge's first opening with 10,000 facts is over its limit, and 0.5 ships with that written as not passed (#1719, Performance pass; owner, same day). Handing a task to the user's own Claude Code or Codex is in 0.5.2 (owner: out of 0.5 on 30 December, numbered 0.5.2 on 31 December 2026). Blocked by #1357: agent runs must not read the knowledge folder | To be specified, in the version's own spec | No date |
| **0.5.1** | 5 | Meetings, easier to start and keep (#1666), from the owner's first use (31 December 2026; after 0.5 and not before it, since both change the panel: "Sí, la 0.5 primero"): "Transcribe?" comes in every call it should, start from Hyper's panel, the Meetings page or Join, rename a meeting, one row for the notes; and a local trail of what Meetings decides. The leftovers of the native panel (#1379 and others) go with it, and so do the fixes that 0.5 left: clicks lost on the pill (#1700), an event's guessed day (#1702), cards that wait for each other (#1705), memory after a meeting (#1677), and Forget's rare cases (#1718, #1432) | To be specified | No date |
| **0.5.2** | 6 | What 0.5 was to bring and is not built, moved here so 0.5 ships with what works (owner, 30 December 2026: "Sí, a la 0.5.1", a number that became 0.5.2 on 31 December 2026; the order is the owner's to set, but the plan of the agent's harness goes first). The agent: first a plan and tests of its own for the harness, that is, the loop, how connected tools are used, permissions, when it proposes handing over, and a set of everyday tasks that measures whether it does them well (owner, 31 December 2026); then answers from the web (#1672), any connector the user adds (#1366), tickets in GitHub or Linear by the agent (#1673), handing a task to the user's own Claude Code or Codex, and reading an attachment after asking (#1661), one yes for each file (owner, same day: "Sí, después"). A deep task's project comes from the ones Claude Code already knows, with the last one used already chosen, after a spec the owner approves (#625; owner, 1 January 2027). Around it: Hyper's speech bubble (#1671), providers in one place with a map of which does each job (#1365), and a cut-off row that scrolls its text | Partly specified ([#1663](https://github.com/AndresHG/HyperMe/issues/1663), [#1366](https://github.com/AndresHG/HyperMe/issues/1366), [#1661](https://github.com/AndresHG/HyperMe/issues/1661), [#1365](https://github.com/AndresHG/HyperMe/issues/1365), [#1187](https://github.com/AndresHG/HyperMe/issues/1187)) | No date |
| **0.6** | 7 | The rest of the personal knowledge base, on the core that 0.5 brings: answering from it, learning from mail and meetings, preparing meetings (owner, 28 December 2026: "Sí, adelántala"), with a small card for new mail (#1674). The panel showing the same views as the main window (#1668) is in 0.6 or 0.6.1 (owner, 31 December 2026), with the line on a card that grows smoothly (owner, 1 January 2027). A day counted from a to-do's own day, or from something dated elsewhere, is worked out instead of only marked (#1701, #1703). The whole of it (owner, 22 December 2026, [VISION.md](VISION.md) V-7 to V-12): facts, decisions and data linked to people, companies and projects, in a Markdown folder on the Mac; learned without confirmation from meetings HyperMe transcribed (behind a switch, with a model chosen for cost and quality), from what the user tells Hyper, Chat and agent sessions, and through an accept card from work mail and calendar; a new person or company, or a merge, waits for a yes; pending tasks from a meeting arrive on the to-do list as proposals. Used first to answer questions, then to prepare meetings and work with only the relevant knowledge. Its research, functional definition and spec are done (spec approved 23 December 2026, [pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)); the parts that change what leaves the Mac get specs of their own | To be specified, in the version's own definition | No date |
| **0.6.1** | 7 | After a meeting, as one experience: tickets, sending the notes, what was said to Hyper during the call, and what goes to the knowledge base (owner, 26 and 27 December 2026). Designed as one experience before any of it is built (#1669, with #1369, #1370 and #1670; owner, 31 December 2026). Proposed tickets from a meeting are here | To be specified | No date |
| **1.0** | | The six above (0.1 to 0.6), stable | A month with no breaking change | after 0.6 |
| Later | | After 1.0, all wanted and in no set order (owner, 22 December 2026, V-13): spoken answers and a keyless "Hyper" wake word, Linux and Windows, a local mode with downloaded models and no keys, more work connectors (Microsoft 365 first); also #1675 (no version; owner, 31 December 2026), the graph view in the app; local speech models and self-hosted providers on your own network (#261), research on cleaning text while the user speaks, with the speed pass (#220), Linux and Windows, Microsoft 365 | | |

Order set by the owner on 27 November 2026: dictation first, then voice commands and the to-do list, then email and meetings; agents (0.5) before 1.0 (owner, 21 December 2026); the personal knowledge base, with memory, facts, people and companies, as 0.6 before 1.0 (owner, 22 December 2026, [VISION.md](VISION.md)); its core moved to the start of 0.5 (owner, 28 December 2026: "Sí, adelántala"). The landing page (#1676) comes before the public release (owner, 31 December 2026).

Work that is merged before its version stays off or hidden in the releases before it, and ships
with its version.

```mermaid
gantt
  title HyperMe releases
  dateFormat YYYY-MM-DD
  axisFormat %b %Y
  section 0.1 Dictation
  Wispr-level quality, dictionary, providers :done, a1, 2026-11-20, 2026-12-03
  Traces, Report a problem, first public build :done, a2, 2026-11-27, 2026-12-03
  Tone per app, mic handling :done, a3, 2026-11-27, 2026-11-28
  Samples, corrections as ground truth :done, a4, 2026-11-28, 2026-11-29
  0.1.0 released :milestone, done, 2026-12-03, 0d
  section 0.2 Commands and to-do list
  One key routes, commands, GitHub tickets :done, b1, 2026-11-28, 2026-12-08
  To-do list, morning card, nudges :done, b2, 2026-11-26, 2026-12-08
  Voice edits, answers card :done, b3, 2026-11-27, 2026-12-08
  Home sidebar, Commands and Insights :done, b4, 2026-11-29, 2026-12-08
  0.2.0 release :milestone, done, 2026-12-08, 0d
  section 0.3 Email
  Mail triage, draft replies, approvals :done, c1, 2026-11-27, 2026-12-09
  Home sidebar, Calendar week and day :done, c2, 2026-12-01, 2026-12-09
  0.3.0 release :milestone, done, 2026-12-09, 0d
  0.3.1 release :milestone, done, 2026-12-13, 0d
  0.3.2 release :milestone, done, 2026-12-17, 0d
  0.3.4 release :milestone, done, 2026-12-23, 0d
  0.3.5 release :milestone, done, 2026-12-25, 0d
  section 0.4 Meetings
  0.4.0 release :milestone, done, 2026-12-31, 0d
```

The chart shows only what is released. Next, in this order and with no dates: 0.5 Knowledge core
and Agent, 0.5.1 Meetings, 0.5.2 Agents, 0.6 Knowledge, 0.6.1 After a meeting,
1.0.

A bar names features. A big optimization (for example halving idle memory) gets its own bar;
routine tuning does not.

Each version is a GitHub milestone of the same name. Every issue carries the milestone it ships
in, or none for Later.

## Feature groups

A version is described by what a person can do with it, in groups (owner, 27 December 2026: "Sí, me
valen", to the table as it was then; amended on 30 and 31 December 2026). A new ask finds its group first, and its version from the group.

| Group | What a person can do | Where it stands | Version |
| --- | --- | --- | --- |
| Dictate | Speak, and clean text appears in any app | Released; small improvements go on | 0.1 on |
| Your day | To-dos, alerts, calendar and email | Released; the new alerts came with 0.4 | 0.2, 0.3, 0.4 |
| Meetings | Turn a call into text, read it live, and have notes | Released on 31 December 2026; the gate of 5 real meetings is still to be recorded | 0.4 |
| Deep tasks | Hand one long task, a reply draft for now, to your own Claude Code, read-only; anyone can check it and turn it on in Settings | Released in 0.4, off by default | 0.4 |
| Hyper works it out | Ask for what no command covers: it reads your calendar, mail and to-dos, and prepares a change you confirm | Built, off | 0.5 |
| Hyper works it out, further | The web, any connector, tickets, an attachment after asking, and passing work to Claude Code or Codex | Partly designed | 0.5.2 |
| Hyper your way | The pill's animation and Hyper's moves; then your providers, and which one does each job | The pill's animation is built; the moves are designed and being built | 0.5, 0.5.2 |
| First steps | A guide for somebody who has just installed HyperMe | Design chosen from a prototype | 0.5 |
| Hyper remembers | Tell it something and see, correct or forget what it knows about people, companies and projects, in a folder on your Mac | Partly built, off; its page is approved | 0.5, first |
| Hyper uses what it knows | Answers from it, learns from mail and meetings, prepares a meeting | Partly designed | 0.6 |
| Meetings, easier to start and keep | Start one from Hyper's panel (a tab of its own) or from the Meetings page; Join opens the meeting's page, ready to transcribe; give a meeting another name; one row to make the notes, with who writes them to choose; and when something fails, a trail on the Mac that says why, to read or to attach to a report | Asked for by the owner on 31 December 2026; being designed | 0.5.1 |
| The panel, worth staying in | Home, Chat and Dictations look and work the same in Hyper's panel and in the main window | Asked for by the owner on 31 December 2026 (#1668); not designed | 0.6 or 0.6.1 |
| After a meeting | Tickets, sending the notes, "Hyper, remember …" said in a call; notes by theme, with the next steps under who does them and names that link to people, companies and projects | Not designed; its design comes before any code | 0.6.1 |

## Triage: where a new ask goes

When the owner asks for something new, the answer names its version, with a recommendation:

1. A fix for something released goes in the next patch.
2. It serves the current version's goal and does not move its date: this version, or its next
   patch if the version is out.
3. It belongs to a later phase: that version's milestone. Hyper's own agent ("do something" when no fixed command fits) belongs to 0.5; its harness and what it does beyond that, and handing a task, coding included, to Claude Code or Codex, belong to 0.5.2 (owner: out of 0.5 on 30 December, numbered 0.5.2 on 31 December 2026). The core of the knowledge base (people, companies, projects, facts, what the user tells Hyper) belongs to 0.5; what uses it or feeds it from mail and meetings, to 0.6 (likewise).
4. It fits no phase: Later, as an issue without a milestone.

When a choice moves a date or changes a version's goal, the owner decides.

## Research threads

A list ready to start, each tied to the version it feeds. "Open a research thread" takes the top
item unless the owner names another. Each one ends in `docs/research/<date>-<slug>.md` and a
recommendation.

| Research | Feeds | Source |
| --- | --- | --- |
| A second speech provider as fallback: latency and accuracy on the owner's samples | 0.1 | ROADMAP phase 2 |
| Tone per app: how others pick it, and what it costs in latency | 0.1 | ROADMAP phase 2 |
| Cleaning text while the user speaks (#220; current speed is good, so not needed for 0.1; [findings](research/2026-12-01-streaming-cleanup.md): not yet) | Later, with the speed pass (owner, 7 December 2026) | ROADMAP phase 2 |
| Quick notes: memory folder, task list or both | 0.2 (task side), 0.6 (memory) | PRD Q-15 |
| How to build the personal knowledge base: files, a graph, entity links, retrieving only what is relevant; a proposal reviewed with the owner (also how Hyper notices facts). **Done:** researched, and the spec approved on 23 December 2026 ([pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)) | 0.5 (core), 0.6 | PRD Q-16; owner, 22 December 2026 (V-10) |
| "Continue with ChatGPT" in onboarding: latency of answers | 0.2 | PRD Q-17 |
| HyperMe as an MCP server: what to expose, and how it is added to Claude desktop | 0.2 or 0.3 | ROADMAP phase 3 |
| Deep runs: heavy tasks (reply drafts first, then call summaries and Chat) handed to the user's own Claude Code or Codex, everything in its setup read-only, with its questions shown in HyperMe and the result back in the task's card behind Enter ([research](research/2026-12-02-deep-drafts.md); follows the [Claude hand-off first look](research/2026-11-28-email-drafts-through-claude.md), whose extra Send step the owner found weak) | Decided 2 December 2026 (DD-1 to DD-7): 0.4, for a reply draft only, call summaries and Chat later (owner, 30 December 2026), after a one-day trial ([spec 507](../specs/507-deep-runs-trial/spec.md), approved 6 December 2026: behind a switch of its own, built after 0.3's own work and #561, no date); the agent uses everything in its own setup, read-only | Owner, 28 November and 2 December 2026 |
| Microsoft 365 mail and calendar through MCP | Later | PRD Q-7 |
| Linux and Windows: overlay, hotkey, paste and keychain | Later | ROADMAP Later |
| Self-hosted providers: your own speech and model server on your network (#261) | Later, with local speech models | Owner, 28 November 2026 |

## Optimization and research passes

When work on a version starts (0.N), two threads open on everything already shipped (0.1 to
0.N-1):

- **Optimization pass**: idle memory and CPU, key-down and release latency against the budgets in
  CLAUDE.md; dependency count and size; the quality harness on the owner's samples; numbers to
  `docs/results/`. Anything found becomes a patch or an issue in a milestone.
- **Research refresh**: what changed in the field and in providers (models, prices, speed) since
  the version shipped, against `docs/FIELD.md` and the provider catalogue.

## Releasing

How a build is made, signed and published is in [RELEASING.md](RELEASING.md). Before each
release: bump `version` in the root `Cargo.toml`, move `[Unreleased]` in `CHANGELOG.md` under the
version, and close or move the milestone's open issues.
