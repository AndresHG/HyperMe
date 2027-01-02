# Documentation index

The documents a session or a contributor may need, with what each is for. Paths are from the
repository root. `CLAUDE.md` names the few to read first; add a new document here, not there.
Numbers from measurements are in `docs/results/`.

- `docs/VISION.md`: where HyperMe is going: a personal assistant for the workday, the
  knowledge base as 0.6 before 1.0, and the direction past it (owner's interview, 22 December 2026)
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
- `docs/plans/2026-12-23-kb-idle-in-app.md`: what the knowledge base's index adds to the app's idle
  memory: the plan and the rule, written before the run, 23 December 2026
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

## Also

- `docs/HOW_WE_DECIDE.md`: how much evidence a choice needs, and how a comparison is run
- `docs/COORDINATOR.md`: the coordinator's role, its routine and the brief each thread gets
- `docs/DECISION_QUEUE.md`: how a question reaches the owner
- `docs/BUDGETS.md`: the budget report and its nightly
- `docs/LAUNCH.md`: the checklist for going public
- `docs/config-rollback.md`: lines to remove from `config.toml` when going back to an older HyperMe
- `docs/research/2026-11-26-competitors-and-plan-sign-in.md`: competitors, and signing in with a paid Claude or ChatGPT plan
- `docs/research/2026-11-27-notes-memory-tags.md`: notetaker prompts, memory capture and tags: how others do it, and options for HyperMe
- `docs/research/2026-11-27-paid-accounts-and-agent-sessions.md`: paid Claude and ChatGPT accounts, and launching agent tasks
- `docs/research/2026-11-27-voice-commands.md`: voice commands: how others do it, and what HyperMe should copy
- `docs/research/2026-11-28-email-drafts-through-claude.md`: Email drafts through the user's own Claude or ChatGPT
- `docs/research/2026-12-01-streaming-cleanup.md`: cleaning text while the user speaks
- `docs/research/2026-12-02-bubble-and-home.md`: the bubble's sheet and the Home window: one interface or two?
- `docs/research/2026-12-02-deep-drafts.md`: deep runs: heavy tasks handed to the user's own Claude Code or Codex
- `docs/research/2026-12-03-companion-avatar.md`: HyperMe as a companion on the screen: scope and how to build it
- `docs/research/2026-12-05-chat-page-layout.md`: chat page layout: where the history goes (5 December 2026)
- `docs/research/2026-12-09-mail-recheck.md`: mail recheck: why archived mail leaves 20 at a time, and what to do instead
- `docs/research/2026-12-12-audit-test-system.md`: audit of the development and test system (12 to 13 December 2026)
- `docs/research/2026-12-17-speech-and-cleanup-providers.md`: speech and cleanup providers: the full comparison, 17 and 18 December 2026
- `docs/research/2026-12-18-command-stage-split.md`: how to split command stages 2 and 3, and which model runs commands
- `docs/research/2026-12-19-openrouter-models.md`: commands and cleanup on OpenRouter: eight cheap models against Haiku and Groq
- `docs/research/2026-12-22-mic-start.md`: opening the microphone sooner: where the time goes and what can be done, 22 December 2026
- `docs/research/2026-12-23-everyday-experience.md`: what would make HyperMe part of every day: a day with it as it is, what the field shows, and a ranked shortlist (research only, nothing decided, shelved), 23 December 2026
- `docs/research/2026-12-23-hyper-animations.md`: Hyper's animations: what there is, what other companions do, and what keeps movement from tiring
- `docs/research/2026-12-24-hyper-agent.md`: Hyper as an agent (0.5): the loop, safety, the model and its run, and handing over to Claude Code or Codex, 24 December 2026
- `docs/research/2026-12-24-mac-capacity.md`: more Mac capacity for the checks: Apple's licence, what a Windows or Linux computer would and would not save, and every way to get another Mac (research only), 24 December 2026
- `docs/research/2026-12-24-black-dictation-pill.md`: Hyper as the old black pill while dictating: the look, how it would be drawn, what to measure (the look decided as a try, not built), 24 December 2026
- `docs/research/2026-12-23-mobile.md`: HyperMe on a phone: the moments, what the phone allows, the shapes compared and how it would be built (research only, nothing decided, shelved), 23 December 2026
- `docs/research/2026-12-24-who-a-name-means.md`: two people called Alex: how it is settled which one is meant, the options compared, and the test with its marks (nothing run yet), 24 December 2026
- `specs/1037-commands-model/spec.md`: Commands on their own model: a measured split per model, and an automatic default
- `specs/1049-quick-panel-native/spec.md`: The quick panel in native Swift, moving with Hyper
- `specs/1192-pill-motion/spec.md`: The pill moves in and out, in one step, from Hyper's side (issue 1192)
- `specs/1276-hyper-moves/spec.md`: Hyper's moves and its speech bubble (issue 1276)
- `specs/1291-alerts/spec.md`: Alerts and "Remind me later" (issue 1291)
- `specs/1364-black-pill/spec.md`: Hyper as the old black pill while dictating (issue 1364, draft)
- `specs/1293-meetings/spec.md`: Meetings: transcribe a call on the Mac, with notes, decisions and to-dos (issue 1293)
- `specs/1548-first-run-guide/spec.md`: the first-run guide, "One morning" (issue 1548, draft); its
  prototype, with the kept alternative, is `docs/ux/first-run-guide.html`
- `specs/567-choices/spec.md`: Choices: pick one of a fixed set, with a confidence score, first for routing voice commands
- `specs/577-draft-in-sheet/spec.md`: Mail Draft in the quick-sheet panel beside Hyper
- `specs/97-google-connectors/spec.md`: Google account (Calendar and Gmail) and the Connectors settings
- `specs/975-rig-mail-standin/spec.md`: A stand-in mail and calendar connector for the test rig
- `specs/98-home-window/spec.md`: Home window and History
- `specs/research-focus/spec.md`: the source of the product-focus decisions of 24 November 2026
