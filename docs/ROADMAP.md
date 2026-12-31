# HyperMe roadmap

**Status: adopted by the owner on 25 November 2026.** What and why: [PRD.md](PRD.md); this file says when. It replaces the earlier phase table in
[SPEC.md](SPEC.md) section 5. The owner approved Phase 1 on 26 November 2026 (PRD Q-2), and its code is merged; its gate is
under way. On 26 November 2026 the owner also asked to start phase 2 work in parallel: see
[the plan for phases 1 and 2](plans/2026-11-26-phases-1-2.md). The first public release still waits for both gates. The weeks of daily use in the gates are important checks, but development does not stop to wait for them (owner, 27 November 2026).

Versions, dates and how a new ask finds its version: [RELEASES.md](RELEASES.md). The version order is set there: dictation (0.1), voice commands and the to-do list (0.2), email (0.3), meetings (0.4), agents (0.5), the personal knowledge base (0.6), then 1.0 (owner, 27 November 2026; 0.5 added by the owner, 21 December 2026; 0.6 on 22 December 2026, when memory and contexts moved before 1.0; the core of 0.6 opens 0.5 since 28 December 2026; 0.5.1, 0.5.2 and 0.6.1 added by the owner, 30 and 31 December 2026). Where the product is going and why: [VISION.md](VISION.md).

## Where we stand against Wispr Flow

The owner's target is Wispr Flow's performance. Measured so far, on the owner's Mac (refreshed 26 November 2026):

| Measure | Wispr Flow | HyperMe today (`flowbench`, CLI only) | Gap |
| --- | --- | --- | --- |
| Key release to cleaned text | Published budget under 700 ms, a p99 target ([Wispr, Sept 2025](https://wisprflow.ai/post/technical-challenges)). Not yet timed on the owner's Mac ([#5](https://github.com/AndresHG/hyperme/issues/5)) | Median 426 ms, p90 587 ms: Speechmatics `melia-1` EU plus Groq `gpt-oss-20b`, prompt `v1`, wired, 38 of 50 samples ([results](results/2026-11-25-eu-speech.md)) | Ahead of Wispr's own budget on paper. Needs the full 50 samples, Wi-Fi, and Wispr Flow timed side by side |
| Language, Spanish and English | 21 languages; mixed-language behaviour not stated | 38 of 38 right | Even so far |
| Formatting quality, edits per 100 characters against the owner's gold texts (lower is better) | 11.6 on the owner's 50 samples, 4 of 50 exact ([results](results/2026-11-26-wispr-comparison.md)). Voice Arena reports 79.3% zero-edit, US English only ([voicearena.com](https://voicearena.com/dictation-bench)) | 7.6 with prompt `v3`, 5 of 50 exact; 6.5 and 8 of 50 exact with a dictionary learned from corrections ([results](results/2026-11-26-dictionary.md)) | Ahead on the same samples. Wispr still gets the owner's internal names right without help; the dictionary closes that |
| Personal dictionary | Yes | Substitution before cleanup works in flowbench and in the app's config; no way to learn or edit it in the app | Being designed in its own thread |
| Per-app style, cleanup levels | Yes | No | Phase 2 |
| Works in any app: hotkey, paste at cursor | Yes | Yes: the Phase 1 menu-bar app, hold Fn, paste at the cursor, history and Retry (PRs #47 to #91) | Live checks and the owner's week of use still to run |
| Key-down to recording | Not published | Median about 65 to 70 ms ([results](results/2026-11-26-mic-start-latency.md)) | Misses the 50 ms budget; a decision for the owner |
| Idle memory | Electron plus a Swift helper (third-party teardown, unverified) | 59.4 MB and 0% CPU, before any dictation ([results](results/2026-11-26-idle-usage-baseline.md)) | Within the 100 MB budget; still to measure after 20 dictations |

Speed and formatting are ahead of Wispr Flow on the owner's samples. What separates us now is
daily use of the app itself, the personal dictionary in the app, and a release others can install.

## Phases

| Phase | Goal | Scope | Gate to pass before the next phase |
| --- | --- | --- | --- |
| **0. Speed test** (done: the owner approved Phase 1 on 26 November 2026, PRD Q-2) | Prove Wispr Flow speed on the owner's voice | All 50 samples; full benchmark on Speechmatics EU; Wispr Flow timed on the same samples ([#4](https://github.com/AndresHG/hyperme/issues/4), [#5](https://github.com/AndresHG/hyperme/issues/5), [#15](https://github.com/AndresHG/hyperme/issues/15)) | Median at or under 800 ms, p90 at or under 1200 ms, language right on 50 of 50, formatting accepted beside Wispr Flow |
| **1. Dictation core** (now: code merged, gate under way; [spec](../specs/25-dictation-core/spec.md)) | Use it instead of Wispr Flow for daily dictation | Tauri 2 menu-bar app; hold-to-talk hotkey; connection warmed on key-down; Speechmatics streaming behind the speech trait; Groq cleanup with fallback to the raw transcript; paste at the cursor; a minimal pill that shows state; keys in the keychain | A full week without opening Wispr Flow (the earlier Phase 2 gate). Idle memory and CPU measured against the budgets |
| **2. Wispr-level quality and first release** | Match Wispr Flow on formatting, then let others install it | Gold set and zero-edit rate; prompt tuning; personal dictionary; cleanup levels (none, light, medium); tone per app; clean text in pieces while the user speaks; a second speech provider as fallback; import from Wispr Flow and Superwhisper; Anthropic as a key provider, with a note that Claude Max, Ultra and Team plans include API credits ([research](research/2026-11-27-paid-accounts-and-agent-sessions.md)); microphone handling (pause media, mic priority); a build others can install with in-app updates, unsigned at first (no Apple Developer account for now, owner, 27 November 2026); local traces of every dictation, a Diagnostics view and a **Report a problem** bundle the user attaches to an issue, with no telemetry (PRD Q-18, [research](research/2026-11-27-telemetry-and-tracing.md)) | **Adopted by the owner on 27 November 2026 (#75):** on the owner's 50 samples, edits per 100 characters at or below Wispr Flow's 11.6 with the shipped app's own pipeline, every internal name in the owner's dictionary right, and a week of daily use with cleanup levels and the dictionary on. The week of use is an important check, but development does not wait for it (owner, 27 November 2026). (It replaces a zero-edit rate at or above Wispr Flow's, already met on paper, 5 of 50 against 4 of 50.) Then the first public release: "open-source dictation for your Mac, as fast as Wispr Flow" ([RESEARCH.md](RESEARCH.md) section 3). Licence decided: MIT OR Apache-2.0 |
| **3. Smart routing and actions** | One key for everything you say | The same key routes to dictation, a question or an action; command mode sends the transcript to a tool-calling model (how others do it: [voice commands research](research/2026-11-27-voice-commands.md)); one MCP client (`rmcp`); the first tracker connector; "speak, preview card, Enter" in under a second; short spoken questions answered in a card; voice edits of selected text; "Continue with ChatGPT" as an answers provider; HyperMe as an MCP server (phase 3 or 4) ([research](research/2026-11-26-competitors-and-plan-sign-in.md)); the to-do list from phase 4 ships with this phase in 0.2 ([RELEASES.md](RELEASES.md)) | Owner uses commands every day for two weeks. Covers items 1 and 2 of "what nobody ships" ([RESEARCH.md](RESEARCH.md) section 1.2) |
| **4. Daily tasks and email** | The assistant for the workday | Ships as email only in 0.3; the task list, calendar, morning card and nudges ship in 0.2 with phase 3 ([RELEASES.md](RELEASES.md)). Calendar connector, Google first; HyperMe's own task list with voice capture ("Hyper, remind me to …") and tasks blocked by other tasks; a morning card and "meeting now" nudges ([draft spec](../specs/92-daily-tasks/spec.md)); new items pulled into the task list from calendar, mail and tracker; scheduled jobs, each with a tool allowlist; email triage and replies, draft-only | Owner relies on it for a week of daily planning and mail drafts |
| **5. Meetings** | Meetings become tasks | Note-taker with live gray transcript and batch cleanup to white ([#20](https://github.com/AndresHG/hyperme/issues/20)), local-first: see [meetings on device](#meetings-on-device) below; notes; a "Transcribe?" card when a call is detected; one Meetings page for transcripts with or without a calendar event; deep runs in 0.4 for a reply draft only (a preview switch of their own proposed), handed to the user's own Claude Code (Codex is not in 0.4), everything in its setup read-only, result back in the task's card behind Enter, after a one-day trial at the end of 0.3 (owner, 2 December 2026, [research](research/2026-12-02-deep-drafts.md)). Meetings easier to start and keep, with a local trail of what Meetings decides, in 0.5.1 (#1666); proposed tickets with owner and quote out of 0.4 (owner, 26 December 2026) and in 0.6.1, with the rest of what comes after a meeting (#1669); deep runs for a call summary or a Chat question later (owner, 30 and 31 December 2026). Released as 0.4.0 on 31 December 2026, with the text made on the Mac; cleaning it is left for later (#1610) | 0.4: over 5 real meetings, the owner accepts at least 8 of every 10 of his own proposed items with at most a small edit, and none is invented ([spec 1293](../specs/1293-meetings/spec.md), section 11); recorded after shipping (owner, 30 December 2026) |
| **6. Agents** (0.5 and 0.5.2; owner, 21 December 2026, before 1.0) | Hyper does what no fixed command covers, and hands real work on | In 0.5, Hyper's own agent, off by default: "Hyper, do something" when no fixed command fits (feedback items 33 and 43; research in draft PR #928), on the small in-process tool-calling loop, no agent framework. In 0.5.2, the plan of the agent's harness first (#1663), then web answers, tickets, any connector and attachments after asking, and full delegation of a task, coding work included, to the user's own Claude Code or Codex on their login, with no embedded interface (it leaves Later; owner, 26 and 27 November 2026 set the first look, [research](research/2026-11-27-paid-accounts-and-agent-sessions.md); out of 0.5 on 30 December, numbered 0.5.2 on 31 December 2026). Deep runs stay in 0.4 | To be specified, in the version's own spec |
| **7. Knowledge** (0.6; owner, 22 December 2026, before 1.0; its core in 0.5) | Hyper knows your work and gets better over time | The personal knowledge base ([VISION.md](VISION.md), V-7 to V-12): facts, decisions and data linked to people, companies and projects, in the Markdown folder below; learned without confirmation from meetings HyperMe transcribed (a switch, a model chosen for cost and quality), what the user tells Hyper, Chat and agent sessions; from work mail and calendar only through an accept card; facts save themselves, a new person or company or a merge waits for a yes; pending tasks from a meeting arrive as proposals on the to-do list. The core, in 0.5 (owner, 28 December 2026: "Sí, adelántala"): the folder, "Hyper, remember …", the Knowledge page and learning from questions in Chat. In 0.6: answers, learning from mail and meetings, and meeting and work preparation with only the relevant knowledge. Research, functional definition and spec are done (approved 23 December 2026, [pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)) | To be specified, in the version's own definition |
| **Later** | | After 1.0, in no set order (owner, 22 December 2026, [VISION.md](VISION.md) V-13): spoken answers and a keyless "Hyper" wake word; a local mode with downloaded models and no keys; more work connectors, Microsoft 365 first; the graph view in the app; a direct link from a fact or to-do to a meeting, only if contexts prove not enough; local speech models for dictation; Linux and Windows, including a local meeting option there in place of Apple's recognizer (for example Whisper through whisper.cpp or sherpa-onnx, both behind the speech trait); opt-in telemetry, off by default, revisited after the first release with real issues in hand: crash reports (Sentry's free plan or a self-hosted equivalent) and an anonymous weekly summary of versions, latencies and error counts, each shown in full before it is sent and kept in a log the user can read ([research](research/2026-11-27-telemetry-and-tracing.md) section 5.2) | |

## Meetings on device

**Adopted by the owner on 26 November 2026.** Meetings do not need dictation's
speed, so they can run on the Mac instead of paying Speechmatics by the minute. That would
avoid USD 10 to 16 a month at 8 hours of meetings a week. Measured on the owner's Mac
([results](results/2026-11-26-local-meetings.md)):

| Step | Proposal | Why | Load on the Mac |
| --- | --- | --- | --- |
| Live gray transcript | Apple's on-device recognizer (SpeechAnalyzer, macOS 26), behind the speech trait in a `cfg(target_os = "macos")` module with a small Swift bridge | Spanish and English, 15% of words wrong on the samples against 13% (es) and 11% (en) for Wispr Flow's engine. Free, nothing to download or ship | About 1 to 2.5% of one CPU core, runs on the Neural Engine, no GPU |
| White text, in batches of sentences | The cleanup trait, as in dictation, with a setting of three choices (owner, 26 November 2026): **cloud** (Groq `gpt-oss-20b`, the default), **local** (a model through any OpenAI-compatible server: Ollama, LM Studio, `mlx_lm.server`), or **off** (the transcript only, no cleanup, nothing leaves the Mac) | Groq cleans clearly better (7.2 edits per 100 characters against 9.8 for local Qwen3 4B) and costs about USD 0.2 to 0.35 a month for 8 hours a week | Groq: none. Local Qwen3 4B: GPU busy about 15% of the meeting, 2.3 GB of memory |
| Who spoke | Two tracks to start: the microphone is "me", system audio is "them", named from the calendar invite. Real diarization later, after the meeting, with FluidAudio (Apache-2.0, on the Neural Engine) | No extra model for the first version | None for two tracks |
| After the meeting | Notes and action points from the cleaned transcript, with the same language model provider; proposed tickets out of 0.4 (owner, 26 December 2026), in 0.6.1 (owner, 30 December 2026) | A 4-minute transcript summarised locally in 10 s; the cloud is quicker | Short burst |

Not chosen: NVIDIA Parakeet v3 switched to English on meeting-length Spanish audio; Whisper small
made too many Spanish errors; Whisper large-v3-turbo is accurate but keeps the GPU busy, so it is
kept only as an optional re-transcription after the meeting. For the settings screen and the
meeting view, look first at how Wispr Flow and OpenWhispr present them; check the licence before
borrowing any code and record it in `NOTICE.md`. Still to measure before phase 5:
battery drain, Apple's live mode on far-field meeting audio, and diarization.

Apple's recognizer exists only on macOS. Windows and Linux get their own local option later
(owner, 26 November 2026); see the Later row.

This does not change the dictation core, which stays on cloud speech for speed.

## Notes, memory and contexts

**Adopted by the owner on 27 November 2026** after the [research](research/2026-11-27-notes-memory-tags.md) and an interview (N-1 to N-4 in
[PRD.md](PRD.md) section 12). Not for the current version. Scheduled for 0.6, before 1.0 (owner, 22 December 2026; it was after 1.0 since 27 November), its core for 0.5 (owner, 28 December 2026); what is learned without approval changed the same day ([VISION.md](VISION.md) V-8, V-9); the phase numbers below are where each piece was first placed.

| Piece | Decision | Phase |
| --- | --- | --- |
| Meeting prompt | When a call app holds the microphone, or a calendar meeting with other attendees starts, the dot shows "In a meeting. Transcribe?". Enter starts; Esc or 20 seconds dismisses; mute per app. Nothing records without a yes, as in Wispr Flow and Granola. Noticed through a macOS "microphone in use" event, so no polling and no idle CPU | 5 |
| Meetings page | One list for every transcript. A calendar event is attached when the times overlap (within 15 minutes, as Granola) and can be changed by hand; without one, the title is generated after the meeting | 5 |
| Contexts (tags) | Two levels: a group (Customers, Family) holds contexts (Amazon, Mother). Each context is a Markdown file in the memory folder (`customers/amazon.md`) with its facts and aliases ("AWS", "mamá"); groups are folders. Tasks, facts and meetings carry context ids in the SQLite index. *Amended 29 November 2026 (E-2, [people and names](#people-and-names-06)): groups are labels and files are kept by kind, so one person can be in two groups* | 3 (memory), 4 (tasks), 5 (meetings) |
| Linking | Local and deterministic: names and aliases matched in Rust, no extra model call. The command call that already parses "remember …" may pick the context. A new context goes to the approval list; a fact that replaces an old one follows the source rules of [VISION.md](VISION.md) V-8 and V-9 (amended 22 December 2026) | 0.6 |
| Fact format | One fact per line with its date, `[[links]]` to other files, aliases in the file's properties, readable in Obsidian. A fact can be marked as replaced by a newer one | 3 |
| Meetings and to-dos | No direct link. "For Amazon" puts a to-do or fact under Amazon, and the Amazon meeting shows beside it through the shared context | 5 |

Not now, but to evaluate again when there is bandwidth (owner, 27 November 2026): a local
embeddings index for fuzzy recall ("what did we say about pricing?"), and an AI knowledge graph
that extracts entities and facts with a model, as Zep and Mem0 do. The owner likes both. Before
either is planned, interview the owner to settle the product questions: what it may learn
without approval, the cost per capture, where the index lives and its memory budget. Then pick
the best approach. Not chosen: free-depth tags, which Tana itself calls experimental and slow.

### People and names (0.6)

Asked by the owner on 29 November 2026, during the 0.2 task commands; not for 0.2 to 0.4. Since 28 December 2026 the core (people and the names they go by) is in 0.5 and the rest in 0.6.
Hyper should know who a spoken name means, as part of the memory work above:

- **One person, several names and roles.** "My sister", her first name and "my landlord"
  can be the same person; "my manager" and a nickname too. A person is a context with aliases and
  with relations to the user (family, work), so any of them resolves to the same entry.
- **The right one of two.** When two people share a first name, Hyper picks by what is being said
  (the project, the meeting, the app in front) and asks when it cannot tell.
- **Tasks know their people.** "Remind me to call my sister" links the task to that person, so
  "what do I owe her?" and a person's page can list tasks, facts and meetings together.
- **Learned with approval where it matters.** A new person or company, a new relation, or a
  merge is proposed and approved; facts about a known person arrive by themselves from the
  sources of [VISION.md](VISION.md) V-8, visible and undoable (owner, 22 December 2026). Nothing
  about people is stored outside the memory folder on the user's Mac.

Researched on 29 November 2026: [people, companies and the graph](research/2026-11-29-entities-and-graph.md).
**Decided by the owner the same day** (E-1 to E-12, section 9.1 of the research):

- The graph is the memory folder: one file per person, company or context, with a stable id and a
  type, links between files and the SQLite index. No graph database and no model that extracts
  entities from everything said.
- Three kinds of thing: person, organisation, and context for everything else. A calendar event
  or meeting is its own record linked to its people, not a fourth kind.
- Contexts stay, with one change to N-3: folders by kind and groups as a label, so one person
  can be in two groups (E-2).
- A spoken name resolves on the Mac with no model call: a clear match links and shows a chip, a
  tie asks, no match stays text. Two people are never merged without a yes, and a new person is
  never created without one.
- On screen: first a chip on the task that filters the list, then the card. The graph view is
  Obsidian's first; an in-app one is decided after the cards have been used.
- No Contacts access at first; names of approved people go to the dictionary so dictation spells
  them right; facts about other people are not exposed through the MCP server by default.
- A model helps where rules cannot (owner, 29 November 2026): when several people fit a name,
  the Commands model ranks them inside the call a command already makes and the user decides;
  and a tidy-up pass by a strong model, run from a button, proposes links, merges and clean-ups
  for approval (format-only fixes apply by themselves), so the graph improves over time.

Where this differs from the bullets above (a person is a kind of its own beside contexts; when
several people fit, Hyper shows the options instead of picking by itself; links from tasks to
people live with the task list in SQLite, as tasks do), the decisions of 29 November stand.

The research lists the few things 0.2 to 0.4 should do or avoid so this is not blocked (its
section 8). How Hyper notices facts by itself was decided with the knowledge base's spec,
approved on 23 December 2026 ([PRD](PRD.md) Q-16). Tracked in issue [#349](https://github.com/AndresHG/HyperMe/issues/349). Until then, task
commands in 0.2 match a name to tasks by their text only.

## How this differs from the earlier plan

- Dictation moves from Phase 2 to Phase 1, because the owner's gate is Wispr Flow performance
  first and the speed test now passes on paper.
- Quality gets its own phase. Speed is close to done; formatting is the open risk, and it is
  what the owner will notice every day.
- The first public release comes after dictation alone, not after the full product. Research
  found single-purpose launches do far better than all-in-one ones ([RESEARCH.md](RESEARCH.md)
  section 1.4).
- Crons move behind commands. Research found them the most crowded part of the field.
- Meetings come last and start from the live note-taker, since bot-less capture alone is a
  commodity ([research](research/2026-11-24/02-meetings.md)).

## Open decisions for the owner

The single list of open questions is now [PRD.md](PRD.md) section 12. Earlier items:

1. ~~What comes after dictation~~: decided 25 November 2026, smart routing and actions (phase 3).
   Email before meetings: decided 26 November 2026 (PRD Q-6).
2. ~~First tracker connector~~: decided 25 November 2026, GitHub (this project's own tickets live there).
3. ~~Mail and calendar provider~~: decided 26 November 2026, Google first (PRD Q-7).
4. ~~Licence~~: decided 25 November 2026, MIT OR Apache-2.0 ([#7](https://github.com/AndresHG/hyperme/issues/7)).
5. ~~Trial and baseline as gates~~: dropped 26 November 2026 (PRD Q-13); #5 and #6 closed.
6. ~~The first outside user~~: decided 26 November 2026, people in tech companies, developers
   first (PRD Q-4).
7. ~~Where meeting cleanup runs~~: decided 26 November 2026, a setting with three choices: cloud
   (Groq, default), local model, or off. See [meetings on device](#meetings-on-device).

## Not checked

Whether a roadmap exists on a GitHub Projects board: this session can read the repository and
its issues but not the account's Projects. Milestones 0.1 to 0.4 exist in the repository (0.5 has its own too), one
per version in [RELEASES.md](RELEASES.md), 0.6.1 included.
