# HyperMe product requirements (PRD)

**Status:** adopted, 26 November 2026, after the owner's interview of the same day (section 12).
Items still marked *proposed* wait for the owner. The PRD grows with the product: a phase spec
that settles an open question updates it.

## How the documents fit together

This file is the source of truth for **what** HyperMe is, **why** and **for whom**. The other
documents trace back to it:

| Document | Says | Wins on |
| --- | --- | --- |
| `docs/PRD.md` (this file) | What, why, for whom: users, jobs, principles, features and priority, non-goals, success, privacy | Product scope and priority |
| [VISION.md](VISION.md) | Where it is going: what HyperMe is (a personal assistant), the knowledge base and the direction past 0.5 | The vision and its direction |
| [ROADMAP.md](ROADMAP.md) | When: phases, their order and their gates | Order and gates |
| `specs/<issue>-<slug>/` | How, per phase or feature: requirements (`R-n`), acceptance criteria (`AC-n`), design | Behaviour of one feature |
| [UX.md](UX.md) | How it looks and feels | Surfaces, copy, settings layout |
| [SPEC.md](SPEC.md) | Architecture and budgets | Components and technical choices |
| [PITCH.md](PITCH.md) | How it is described in public, and which claims are earned | Public wording |
| `CLAUDE.md` | Decisions already made, and working rules | Rules for sessions |

When two documents disagree, the owner's latest dated decision wins, and the older document is
corrected in the same pull request. A spec that adds a feature not listed in section 7 updates
this file first.

## 1. Product in one paragraph

The concept is a personal assistant for your workday that you talk to ([VISION.md](VISION.md), owner, 22 December 2026).

HyperMe is a small, open-source desktop assistant that you drive with your voice. You hold one
key and speak. If you are writing, clean text lands at your cursor, faster than you could type
it. If you start with "Hyper, …", it answers a short question, prepares an action in your tools
and shows it before anything leaves the app, or turns your meeting into notes and tickets. It runs on your own keys, keeps your data on your Mac, and stays light enough to
forget it is running. Mac first; Linux and Windows later.

## 2. Identity: voice to done

Decided by the owner on 26 November 2026 (Q-1). Dictation apps turn voice into text. HyperMe turns voice into
an outcome: text, an answer, an action or a task. Text is the first outcome and
the one that has to be perfect, because it is used dozens of times a day.

What that means for decisions:

- **Wispr Flow is a bar, not a template.** HyperMe must match it on dictation speed and quality,
  because that is what people compare. It does not copy Wispr Flow's product shape, its Hub
  window or its feature list. Where Wispr stops at text (its Command Mode takes no action in other
  apps, [FIELD.md](FIELD.md)), HyperMe keeps going.
- **Wispr Flow's feel, OpenWhispr's choice.** The owner, a daily Wispr Flow user, finds its
  dictation experience excellent and OpenWhispr's the opposite: rich options (many providers,
  models listed from each key, downloadable local models) behind a poor experience. HyperMe aims
  for both: Wispr-level use, with OpenWhispr's range of choice kept out of sight in Settings
  (owner, 26 November 2026).
- **Quick things happen at the pill, lasting things in Home** ([UX.md](UX.md), decisions U-8 to U-10).
  The pill and its cards are for talking. A small quick sheet from the dot at the bottom centre
  shows Ask, Now, the top three items waiting for you, and the last dictation with Retry. The
  Home window, with a sidebar (Home, History, Dictionary, Style, Meetings; Settings, Help), is
  the full app for lasting work.
- **"Hyper" is someone you address.** Commands start with the name, the way you would address a
  colleague. The name is also the future wake word (`CLAUDE.md`).

What sets it apart, in order of how hard it is for others to copy
([RESEARCH.md](RESEARCH.md) section 1.2):

1. One key for everything you say: dictation, a question, a previewed action.
2. Speak, preview card, Enter, in under a second.
3. Meetings that end as proposed tickets with an owner and the exact quote.
4. Light and native, with cloud speed, open source and on your own keys.

## 3. Users

### Primary: the owner

The owner dictates daily in Spanish and English, uses Wispr Flow today, and works with coding
agents. Every phase gate is first a gate on the owner's own use ([ROADMAP.md](ROADMAP.md)).

### First outside users

Decided by the owner on 26 November 2026 (Q-4), amended 22 December 2026 (V-2): people who work in
technology companies, on a Mac, with no group first: product managers, managers, developers and
data people alike. (Until then: developers first, because they dictate all day into coding agents and chat, already use
GitHub and can get their own API keys.) Product owners, product managers and people who work with
data should feel just as at home: their day is tickets, meetings, mail and quick questions, and
the trackers they use (GitHub Projects, then Linear) are the first connectors. In the one thread
with usage reports, commenters described thousands of dictated prompts, mostly into coding
agents ([RESEARCH.md](RESEARCH.md) section 2).

### Not for, at first

- People who need offline or fully local dictation (later).
- Windows and Linux users (later).
- Teams that need admin controls, shared billing or single sign-on.
- Languages other than English and Spanish as a promise: other languages the speech provider
  detects work, labelled "untested", and contributors can add samples to test them (owner, Q-10).

## 4. Problems

| Problem | Today | Cost to the user |
| --- | --- | --- |
| Typing is slow next to speaking | Dictation apps exist; the good ones are closed and run on the vendor's servers, by subscription | Money, privacy, lock-in |
| Small tasks break focus | "Create a ticket for this", "what's next today", "draft a reply": each needs a switch of app and a few minutes | Attention, many times a day |
| Voice assistants are slow to act | The Claude path opens a chat turn that takes seconds; dictation apps stop at text | You type it yourself instead |
| Meetings end as notes, not work | Granola and Wispr Flow stop at notes and create no tickets ([RESEARCH.md](RESEARCH.md) section 1.2) | Action points get lost or retyped |
| Desktop helpers are heavy | Electron apps with hundreds of MB idle | Battery, memory, trust |

## 5. Jobs to be done

| ID | When I… | I want to… | So that… | Phase |
| --- | --- | --- | --- | --- |
| J-1 | am writing in any app | speak and get clean text at my cursor | I write three times faster, in my own words | 1, 2 |
| J-2 | have a quick question mid-task | ask it out loud and see a short answer | I don't leave what I'm doing | 3 |
| J-3 | think "this needs a ticket", "remind me", "tell X" | say it and confirm a preview | the task is captured in my tools in seconds | 3 |
| J-4 | start or plan my day, or remember something mid-task | see what's next and what's pending, and add to it by voice | nothing slips | 4 |
| J-5 | face my inbox | get it triaged and replies drafted | mail takes minutes, and nothing is sent without me | 4 |
| J-6 | finish a meeting | get notes, action points and proposed tickets | the meeting becomes work, not a document | 5; tickets out of 0.4 (owner, 26 December 2026), in 0.6.1 (owner, 30 December 2026) |
| J-7 | want code written or a bug looked at | say it and have the task handed to Claude Code | I start the work without switching apps; the agent does the coding, not HyperMe | 0.5.2 (owner: out of 0.5 on 30 December, numbered 0.5.2 on 31 December 2026) |
| J-8 | use it every day | have it learn my words, names, people, projects and style | it gets better the more I use it | 2 (dictionary), 0.5 (knowledge core; owner, 28 December 2026), 0.6 (the rest of the knowledge base; owner, 22 December 2026) |

## 6. Principles

These settle trade-offs when a spec does not.

1. **Speed is the feature.** Dictation has a hard budget (section 10). Anything that adds
   latency to the dictation path needs a number that shows it fits.
2. **Dictation is never worse because of the rest.** Commands, cards, the Home window and connectors must not
   slow, complicate or break dictation. One key, but the dictation path stays the fast default.
3. **Preview before anything leaves the app.** Anything that creates, sends or posts outside the
   app shows a preview and waits for confirmation. Email is draft-only (`CLAUDE.md`).
4. **Your keys, your Mac.** Bring your own keys, data on disk only on your Mac, no telemetry, no
   account with us (section 9).
5. **Light to run.** Under 100 MB idle, near 0% CPU; features that are not open cost nothing.
6. **Never take focus.** The pill and its cards never steal the cursor from the app you are in; the quick sheet and the Home window take focus only when you open them
   ([UX.md](UX.md)).
7. **Use what exists.** Connectors through MCP, scheduling through a small built-in scheduler,
   coding through the agents' own interfaces. No integration code per service, no agent
   framework runtime (`CLAUDE.md`).
8. **Earn every claim.** Nothing goes in public text before the evidence exists
   ([PITCH.md](PITCH.md), claims ledger).
9. **Open by default.** Permissive licence, readable code, no closed edition.

## 7. Features and priority

Priority: **P0** is needed to pass that phase's gate; **P1** belongs in the phase but can slip
to the next release; **P2** is nice to have. The phase is from [ROADMAP.md](ROADMAP.md).

### 7.1 Dictation (J-1)

| Feature | Phase | Priority | Notes |
| --- | --- | --- | --- |
| Hold-to-talk on one hotkey, default hold Fn | 1 | P0 | Spec R-1, R-8 |
| Streaming speech, warm connections on key-down | 1 | P0 | Speechmatics `melia-1` EU today |
| Cleanup with a small fast model, raw-text fallback after a deadline | 1 | P0 | Groq `gpt-oss-20b`, prompt `v4`; deadline 1.5 s, configurable |
| Spanish and English, detected per dictation | 1 | P0 | Never translated. Other languages work, labelled "untested" (owner, Q-10) |
| Paste at the cursor, clipboard restored | 1 | P0 | Paste matrix in the Phase 1 design |
| Pill with state, start and stop sounds | 1 | P0 | [UX.md](UX.md) |
| Dictation history on the Mac, retry after a lost connection | 1 | P0 | Owner, 26 November 2026 |
| Keys in the keychain, onboarding that tests each step | 1 | P0 | |
| Recommended setup in onboarding: our pick of speech and cleanup models, the keys it needs, and an estimate of the monthly cost from the hours a week you dictate | 1 | P0 | Owner, Q-5. Version 1 asks only for the recommended keys (Speechmatics, Groq) |
| Choose a provider and model per role (speech, cleanup, answers) in Settings → Advanced: enter a provider's key and pick from the models that key offers, or any OpenAI-compatible hosted model | 2 | P1 | Owner, Q-5. The range of options follows OpenWhispr's, not its interface. OpenAI is the first extra provider |
| Personal dictionary, learned from corrections, in the Home window | 2 | P0 | Replace sound-alikes before cleanup: 7 of 7 names right ([results](results/2026-11-26-dictionary.md)) |
| Cleanup levels (none, light, medium) and tone per app, on the Style page of the Home window | 2 | P1 | |
| Hands-free: double-tap to lock recording | 2 | P1 | Owner, U-3 |
| Second speech provider as fallback | 2 | P1 | |
| Clean in pieces while speaking | 2 | P2 | Only if long dictations miss the budget |
| Snippets (a spoken shortcut expands to saved text) | 2 | P2 | *Proposed* |
| Import dictionary and snippets from Wispr Flow and Superwhisper, where their exports allow | 2 | P1 | Owner, 26 November 2026, from the [competitor research](research/2026-11-26-competitors-and-plan-sign-in.md). Raycast does this to win switchers |
| Microphone handling: pause or lower playing media while recording, a microphone priority list, keep the input warm | 2 | P1 | Owner, 26 November 2026, from the [competitor research](research/2026-11-26-competitors-and-plan-sign-in.md) |
| Anthropic as a key provider for cleanup and answers in provider settings, with onboarding and Settings copy telling Claude Max, Ultra and Team users that their plan's monthly API credits pay for the key | 2 | P1 | Owner, 27 November 2026 ([paid accounts research](research/2026-11-27-paid-accounts-and-agent-sessions.md)). The allowed way to use a Claude plan: no Claude sign-in exists for third-party apps. Measure cleanup latency before marking it recommended for cleanup ([spec 96](../specs/96-provider-settings/spec.md)) |

### 7.2 Questions and commands (J-2, J-3)

| Feature | Phase | Priority | Notes |
| --- | --- | --- | --- |
| "Hyper, …" routes the same key to a question or an action; optional command key in Settings | 3 | P0 | Owner, 26 November 2026 (Q-3) |
| Answers in a card that grows from the pill, a few lines, with sources when it searched | 3 | P0 | Its own "answers" model, chosen in Settings; the default is a very cheap, very fast hosted model (the class of `gpt-6-luna` or Claude Haiku; the name lives in config). Web search as an MCP tool, used only when the question needs fresh facts (owner, Q-11) |
| Switch the model from the answer card and regenerate the last answer | 3 | P1 | Owner, Q-11 |
| Preview card for actions, Enter to confirm, Esc to drop | 3 | P0 | Under one second from release to card. Default for every tool; a tool can be switched to fire at once in Settings later; email stays draft-only (owner, Q-8) |
| One MCP client; GitHub as the first connector | 3 | P0 | Owner, 25 November 2026 |
| Voice edit of selected text ("Hyper, make this shorter", "translate this"): the edit replaces the selection | 3 | P0 | Owner, 26 November 2026. The most common feature after dictation (Wispr Flow Command Mode, Raycast, OpenWhispr). Uses the cleanup path, no tool call, so it can ship before MCP actions ([competitor research](research/2026-11-26-competitors-and-plan-sign-in.md); [spec](../specs/151-voice-edits/spec.md)) |
| Context of the frontmost app and selected text | 3 | P1 | Within the privacy boundary (section 9) |
| "Continue with ChatGPT" as a provider for the answers model: a Plus or Pro user connects their plan instead of a key, through OpenAI's official Sign in with ChatGPT for open-source apps | 3 | P1 | Owner, 26 November 2026. Text only, so speech still needs its key; cleanup stays on its own model. Measure latency first. No Claude equivalent: Anthropic forbids third-party Claude.ai login ([competitor research](research/2026-11-26-competitors-and-plan-sign-in.md)). Built as a provider whose `auth` is `chatgpt` in provider settings, reusing the Google connector's sign-in; also offered for voice edits and commands, and for cleanup only behind "Show advanced" after a latency measurement ([paid accounts research](research/2026-11-27-paid-accounts-and-agent-sessions.md)). See Q-17 |
| HyperMe as an MCP server: tasks, dictation history, memory and later meeting notes, readable from Claude, ChatGPT, Claude Code and Cursor | 3 or 4 | P1 | Owner, 26 November 2026. The allowed way for a Claude subscriber to use their plan with HyperMe's data ([competitor research](research/2026-11-26-competitors-and-plan-sign-in.md)). Read-only first; any write goes through the preview |
| Dot at the bottom centre with a quick sheet (Ask, Now, top 3 waiting, last dictation); cards for answers and previews | 3 | P0 | Owner, U-8 and U-10 |
| Linear connector, after GitHub Projects | 3+ | P1 | Owner, Q-4. Any MCP server the user adds works without code |

### 7.3 Daily tasks and email (J-4, J-5)

Decided by the owner on 26 November 2026 (D-1 to D-3). HyperMe keeps **its own task list**,
because things come up during the day ("Hyper, remind me to call the dentist today") that belong in no
tracker. Each item has an optional day or date, and items not done roll over to the next day. On
a schedule, the list also pulls new items that are yours from the tracker, the calendar and mail,
linked back to their source (whether marking an item done in HyperMe also closes it at the
source, through the preview, is still open). A
morning card from the dot, at a time you set, shows the day (meetings, top tasks, mail to
answer); during the day the only nudges are a few minutes before a meeting and when a dated task
is due. Everything else waits on the Home page. Google Keep sync was considered and rejected: too
few options.

| Feature | Phase | Priority | Notes |
| --- | --- | --- | --- |
| "Hyper, remind me to …" adds to HyperMe's task list, with an optional day or date; the list on the Home page; roll-over | 4 | P0 | Owner, D-1 and D-3 |
| Morning card at a time you set; nudges only before meetings and for due tasks | 4 | P0 | Owner, D-2. *Proposed* in [spec 92](../specs/92-daily-tasks/spec.md): shown the first time you sit down after the morning time, from local data in under 150 ms |
| Tasks blocked by other tasks ("after the insurance call", "first …, then …"); blocked tasks wait under "Waiting on" and return to Today when unblocked | 4 | P0 | Owner, 26 November 2026. [Spec 92](../specs/92-daily-tasks/spec.md) |
| Evening summary at a time you set (default 18:30): done, still open with one-key choices, close the day | Later | P2 | Asked for by the owner, then deferred the same day, 26 November 2026. Designed in [spec 92](../specs/92-daily-tasks/spec.md) |
| Pull new items from tracker, calendar and mail into the list, on a schedule | 4 | P0 | Owner, D-1 |
| One profile with several accounts per service; you say which ("in my personal calendar") | 4 | P0 | Owner, Q-12. Separate profiles only if people ask |
| Calendar connector, "meeting now" nudges | 4 | P0 | Google first, Microsoft 365 later (owner, Q-7) |
| Scheduled jobs: a prompt plus a tool allowlist each | 4 | P0 | Built in, small; no agent runtime |
| Email triage and reply drafts, draft-only | 4 | P0 | Gmail first. Never sends |
| One "Waiting for you" queue on the Home page of the Home window, its top three in the quick sheet | 4 | P1 | [UX.md](UX.md) |

### 7.4 Meetings (J-6)

Daily tasks and email (7.3) and meetings are the two most important capabilities after
commands (owner, Q-6). Meetings follow daily tasks and email, or run in parallel with them.

| Feature | Phase | Priority | Notes |
| --- | --- | --- | --- |
| Live transcript on device (Apple's recognizer), grey to white cleanup | 5 | P0 | Owner, 26 November 2026 |
| Two tracks: me (microphone) and them (system audio) | 5 | P0 | Visible indicator always on |
| Notes, action points and proposed tickets with owner and quote | 5; tickets 0.6.1 | P0 | Tickets go through the preview; they are out of 0.4 (owner, 26 December 2026), in 0.6.1 (owner, 30 December 2026) |
| Diarization after the meeting | 5+ | P2 | FluidAudio (Apache-2.0) |
| A "Transcribe?" card when a call is detected; nothing records without a yes | 5 | P0 | Owner, N-1. [ROADMAP](ROADMAP.md#notes-memory-and-contexts) |
| One Meetings page, with or without a calendar event (attached by time overlap) | 5 | P0 | Owner, 27 November 2026 |

### 7.5 Memory and learning (J-8)

Decided by the owner on 26 November 2026 (M-1 to M-3); version 0.6, before 1.0 (owner, 22 December 2026), its core in 0.5 (owner, 28 December 2026: "Sí, adelántala") (after 1.0 from 27 November until 22 December, [RELEASES.md](RELEASES.md)). **Amended 22 December 2026** ([VISION.md](VISION.md), V-6 to V-12): the personal knowledge base is version 0.6, before 1.0 (since 28 December 2026 its core is in 0.5); learning is decided feature by feature; facts arrive without approval from meetings HyperMe transcribed (behind a switch), what the user tells Hyper, Chat and agent sessions; work mail and calendar go through an accept card; a new person or company, or a merge, still waits for a yes. The bullets below follow these decisions. How the learning works was settled by the
knowledge base's spec, approved on 23 December 2026 (Q-16).

- **How it learns.** "Hyper, remember that …" saves at once. Hyper also notices things (a name
  corrected twice, a person mentioned often). Facts from meetings HyperMe transcribed, what the
  user tells Hyper, Chat and agent sessions are saved without approval, visible and undoable;
  facts from work mail and calendar, a new person or company, and a merge wait in an approval
  list on the Home page of the Home window (owner, 22 December 2026, V-8, V-9).
- **Where it lives.** A folder of plain Markdown files on the user's Mac (people, projects,
  preferences, facts), readable and editable in any editor and usable as an Obsidian vault, shown
  as a graph. SQLite is only a search index over the files. The folder is the user's data: never
  in any repository and never sent anywhere except as context to the user's own providers.
- **Contexts.** Two levels of tags (Customers > Amazon, Family > Mother), each context a file in
  the memory folder with its facts and aliases. Tasks, facts and meetings share them, so "for
  Amazon" files a to-do or a fact in one place (owner, N-2 to N-4,
  [research](research/2026-11-27-notes-memory-tags.md)).
- **The dictionary** learns from corrections and can be edited by hand.
- **HyperMe is the one that learns.** Learning, facts, notes and the growing memory belong to
  HyperMe: it is about growing, working and getting things done. Searching what the user already
  has (files, documents, bookmarks) and asking questions over it is out of scope (section 8).
  Other tools may read this memory through HyperMe's MCP server (owner, 27 November 2026).

| Feature | Phase | Priority | Notes |
| --- | --- | --- | --- |
| Dictionary learned from corrections, editable by hand | 2 | P0 | See 7.1 |
| "Hyper, remember …", the Knowledge page (Undo, Wrong, Forget), the Markdown folder of people, companies and projects | 0.5 | P0 | The core (owner, 28 December 2026) |
| The approval list for facts from mail and calendar; answers and actions that use what is known about people and projects | 0.6 | P0 | V-8, V-9 |
| Contexts in two levels, as files in the memory folder; matched by name and alias | 0.5 | P0 | Owner, N-3 and N-4 |
| Contexts on tasks and a filter by context | 0.6 | P1 | Owner, N-4 |
| Facts from use: what you tell Hyper and questions in Chat in 0.5; meetings, agent sessions, and work mail and calendar through a card in 0.6 | 0.5, 0.6 | P0 | Without approval except mail, calendar, new people and companies, and merges (V-8, V-9) |
| Graph view of the knowledge base | Later | P2 | Or open the folder in Obsidian |

### 7.6 Later

A free local mode with speech and cleanup models you download in the app, so no key is
needed (owner, Q-5); handing a task to Claude Code by voice ("Hyper, create this and send it to
Claude Code"), a trigger and nothing more at first (since 21 December 2026 this is full delegation, no longer Later, and it moved out of 0.5 on 30 December and was numbered 0.5.2 on 31 December 2026: see [RELEASES.md](RELEASES.md)), through MCP or the agent's own interface (owner, Q-6). Not urgent: it waits until the first-wave commands (tasks, reminders, email drafts) are working; then it is one action that starts Claude Code (cloud or this Mac) or Codex through their own command line on the user's own login, behind the preview card, then shows an Open link; no embedded interface (owner, 27 November 2026, [research](research/2026-11-27-paid-accounts-and-agent-sessions.md)). Deep runs, which bring a read-only result back from the user's own agent into a HyperMe card, moved to 0.4 (owner, 2 December 2026, DD-7, [research](research/2026-12-02-deep-drafts.md)). Linux and Windows; a wake word; spoken answers (text-to-speech), not for now, maybe in the future
(owner, Q-14). Jira is not on the roadmap; it may come later, and an MCP server the user
adds already works (owner, 26 November 2026).

## 8. Non-goals

- A chat app. HyperMe answers briefly and acts; long conversations belong in a chat client.
- Its own agent framework, or embedding one (OpenClaw, Hermes and similar).
- Coding. HyperMe is for daily work: dictation, meetings, moving and acting fast. It never runs
  or follows coding tasks itself; at most it hands one to a coding agent (owner, 26 November 2026).
- Sending email, or posting anywhere, without a preview and a confirmation.
- Integration code per service. If there is no MCP server, it waits or uses a generic one.
- Telemetry, accounts or a cloud of our own in version 1.
- Mixed-language sentences in one dictation.
- Window text or screenshots by default (only behind a visible switch, off by default).
- Mobile apps.
- A closed or paid edition.
- Indexing or searching the user's files, documents or bookmarks, or answering questions over
  them. A file-search or document-question app that offers an MCP server can be added as a
  connector like any other; HyperMe works fully without one and holds no code for any (owner,
  27 November 2026). In a deep run the user's own Claude Code or Codex may answer over a project's
  files; HyperMe itself still never reads or indexes them (owner, 2 December 2026, DD-7).
- Chat apps (Telegram, WhatsApp and similar) as a source, an inbox or a gateway (owner,
  27 November 2026).

## 9. Privacy, keys and trust

| Topic | Rule | Source |
| --- | --- | --- |
| What may leave the Mac | Audio, transcript, dictionary, app name and the text before the cursor, to the providers the user configured, under the user's keys; the selected text when the user asks Hyper to edit it, to their cleanup provider only | `CLAUDE.md`; owner, 27 November 2026 ([spec 151](../specs/151-voice-edits/spec.md)) |
| Behind a switch, off by default | Window text, screenshots | `CLAUDE.md` |
| Learning from Chat, off by default | When the user turns on learning from Chat, the questions of a chat that names somebody or something Hyper knows may go to the provider they chose for learning, with what Hyper knows about them and about the user, except what is marked private | Owner, 28 December 2026 (spec 12, #12) |
| Never | Password fields; telemetry; any destination the user did not configure | `CLAUDE.md`, spec R-17, R-29 |
| On disk | Dictation history, audio and text, on by default, 30 days or unlimited, under a size limit (default 1 GB); audio of a failed dictation kept for retry even with history off | Owner, 26 November 2026; spec R-18, R-31 |
| Keys | OS keychain only; never in files, logs or the web view | Spec R-25 |
| Agent safety | Text read from mail, tickets or web pages is data, never instructions; each scheduled job has a tool allowlist | [SPEC.md](SPEC.md) section 4 |
| Deep runs | When the user starts one, the material of that one task (one mail thread's last messages, or one call's transcript) and the user's words may go to their own Claude Code or Codex, on their own login, in a project they chose; the agent may look things up with the folders and tools of its own setup, read-only (no shell, secret files refused, every write refused and shown); text built from the material may go to those tools as search arguments; it may search the web and fetch pages, so a search or page address may carry words from the mail, each shown as it happens (owner: "Web yes, shell no"); nothing leaves the app without Enter; never background or batch runs | Owner, 2 December 2026, DD-2, DD-3 ([research](research/2026-12-02-deep-drafts.md)) |
| Meetings | A visible indicator whenever capture runs | [SPEC.md](SPEC.md) section 4 |
| Keys model | Bring your own keys. Onboarding guides you to our recommended models and keys, with a cost estimate; other hosted providers live in Settings → Advanced; local models that you download come in a later version | Owner, 26 November 2026 (Q-5) |

## 10. Success

### For the product (phase gates, from [ROADMAP.md](ROADMAP.md))

| Phase | Gate |
| --- | --- |
| 0 | Median ≤ 800 ms and p90 ≤ 1200 ms from key release to cleaned text; language right on 50 of 50; formatting accepted beside Wispr Flow |
| 1 | A full week without opening Wispr Flow; idle memory and CPU within budget |
| 2 | Fewer edits than Wispr Flow on the owner's samples; first public release |
| 3 | Commands used every day for two weeks |
| 4 | A week of daily planning and mail drafts relied on |
| 5 | Over 5 real meetings, the owner accepts at least 8 of every 10 of his own proposed items with at most a small edit, and none is invented ([spec 1293](../specs/1293-meetings/spec.md), section 11); recorded after shipping (owner, 30 December 2026). Tickets left 0.4 (owner, 26 December 2026); proposed tickets move to the after-a-meeting work of 0.6.1 |

### Budgets

| Measure | Target |
| --- | --- |
| Idle memory | under 100 MB |
| Idle CPU | near 0% |
| Key-down to recording | under 50 ms |
| Key release to cleaned text | median ≤ 800 ms, p90 ≤ 1200 ms (gate); design target under 800 ms at p90 |
| Release to preview card (commands) | under 1 s |

### For the project

Success is an open-source project other people install and use (owner, 24 November 2026). With
no telemetry, adoption can only be seen from the outside. The measure (owner, 26 November 2026,
Q-9): release downloads, GitHub stars, and at least 10 people outside the owner reporting weekly use in issues or
discussions within three months of the first release.

## 11. Platform and technical scope

Fixed decisions, kept here so the PRD stands alone; details in [SPEC.md](SPEC.md) and `CLAUDE.md`:
macOS first, then Linux and Windows behind traits; Rust core in Tauri 2 with a thin web UI; cloud
speech and language models for dictation, with provider and model names in config; on-device
recognition for meetings on macOS; MCP for connectors; SQLite storage; dual MIT OR Apache-2.0
licence; dependencies MIT, Apache-2.0 or BSD only.

## 12. Open questions

Asked in the interview of 26 November 2026. Recommendations first.

| ID | Question | Recommendation | Status |
| --- | --- | --- | --- |
| Q-1 | Product identity | "Voice to done"; Wispr Flow as the bar for dictation only | Decided 26 November 2026: voice to done |
| Q-2 | Phase 0 gate | Declare passed on the Wispr comparison and approve the Phase 1 spec | Decided 26 November 2026: Phase 1 approved to start, with the spec's open questions answered (hotkey Fn, cleanup deadline 1.5 s, speed gate wired only) |
| Q-3 | One key or two | One key; "Hyper, …" routes to commands; optional command key | Decided 26 November 2026: one key, "Hyper" prefix. 27 November 2026: the name must come in the first words; no intent detection without it ([research](research/2026-11-27-voice-commands.md)) |
| Q-4 | First outside user | Developers who dictate into coding agents and chat | Decided 26 November 2026: people in tech companies, developers first, product owners and data people too. Amended 22 December 2026 (V-2): no group first |
| Q-5 | Keys model for outside users | Bring your own keys only in version 1 | Decided 26 November 2026: own keys with a recommended setup and cost estimate; other providers in Advanced; a local mode in a later version |
| Q-6 | Email (phase 4) before meetings (phase 5) | Keep email first | Decided 26 November 2026: daily tasks and email first, meetings next or in parallel; coding agents move to later, as a hand-off only. Amended 2 December 2026 (DD-7): deep runs, read-only results from the user's own agent, come in 0.4; coding hand-offs stay in Later. Amended 21 December 2026: full delegation of a task to Claude Code or Codex, coding included, moves to 0.5 with Hyper's own agent. Amended 30 and 31 December 2026: that delegation moved out of 0.5 on 30 December and was numbered 0.5.2 on 31 December |
| Q-7 | Mail and calendar provider | Google first | Decided 26 November 2026: Google first, Microsoft 365 later |
| Q-8 | Ticket creation: wait for Enter or fire at once | Wait for Enter, per-tool relaxing later | Decided 26 November 2026: wait for Enter |
| Q-9 | Adoption measure | Downloads, stars, 10 outside weekly users in three months | Decided 26 November 2026: as recommended |
| Q-10 | Languages at public release | English and Spanish only | Decided 26 November 2026: Spanish and English tested; others work, labelled untested |
| Q-11 | What answers questions | A fast model, web search when needed | Decided 26 November 2026: its own model setting, cheap and fast by default, switchable from the card with regenerate |
| Q-14 | Spoken answers (text-to-speech) | Text first, an optional voice later | Decided 26 November 2026: not for now, maybe later |
| M-1 to M-3 | Memory: how it learns, where it lives, when | | Decided 26 November 2026: see 7.5 |
| D-1 to D-3 | Daily tasks: whose list, how the day arrives, when | | Decided 26 November 2026: see 7.3 |
| Q-15 | Quick notes ("Hyper, note that …"): a note in the memory folder, an item on the task list, or both | Into the task list when it has an action, into the memory folder otherwise | Open; decide with the phase 3 spec |
| Q-16 | How self-learning memory works | A design proposal comparing how other assistants build memory | Decided 23 December 2026: the owner approved the knowledge base's spec (`specs/12-knowledge-base/spec.md`, in [pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)). Storage and linking researched 27 November 2026 ([research](research/2026-11-27-notes-memory-tags.md)): files plus a SQLite index, deterministic linking |
| N-1 | What HyperMe does when it notices a call | Ask every time | Decided 27 November 2026: ask every time, never record without a yes |
| N-2 | Link facts and to-dos to a meeting | Through contexts only | Decided 27 November 2026: contexts only; a direct link stays in Later |
| N-3 | Shape of tags | Two levels, each context a memory file | Decided 27 November 2026: as recommended. Amended 29 November 2026 (E-2): groups are labels, not folders, so one person can be in two |
| N-4 | When contexts and the meeting prompt arrive | Phases 3 to 5 | Decided 27 November 2026: memory in 3, tasks in 4, meetings in 5 |
| N-5 | Memory storage and linking | Markdown files plus a SQLite index, deterministic linking | Decided 27 November 2026: as recommended. Embeddings and an AI knowledge graph go to Later, to evaluate again with an interview of the owner first |
| E-1 to E-12 | People, companies and the graph: kinds, groups, linking, learning, Contacts, order, dictation, sharing, the graph view, a model that ranks candidates, the tidy-up pass | As recommended in the [research](research/2026-11-29-entities-and-graph.md), section 9 | Decided 29 November 2026: as recommended, except E-12 (the tidy-up pass runs only on a button). E-2 amends N-3: groups are labels, not folders. See section 9.1 of the research |
| G-1 | Whose Google sign-in client | Bring your own Google Cloud client now; a shared one later if non-developers ask | Decided 26 November 2026: as recommended ([spec](../specs/97-google-connectors/spec.md)) |
| G-2 | Gmail access in the first version | Read plus drafts, never send | Decided 26 November 2026: as recommended |
| G-3 | Mail and calendar content to the model | To the user's own model provider, only when a job or question needs it | Decided 26 November 2026: as recommended. Also: Google must never sign the user out in normal use |
| MT-1 to MT-11 | Mail triage and replies (0.3): what is sent to sort mail, which model, summaries on disk, language, unasked drafts, where it shows, new mail by voice, Draft reply from a task, single-thread summaries, signature, thread text for replies | As recommended in [spec 381](../specs/381-mail-triage/spec.md) | Answered 1 and 2 December 2026: no model sorts mail (newest first); Reply opens Gmail and Draft writes a draft; no reply by dictation in 0.3; summaries open a Chat thread where a draft can be asked for; answers model; thread's language; no unasked drafts; morning card with meetings, to-dos and mail; Gmail signature; thread to the answers provider only for a draft he asks for. Spec approved 2 December 2026 |
| Q-12 | Work and personal profiles ([SPEC.md](SPEC.md) section 4) | Drop from version 1; one profile | Decided 26 November 2026: one profile, several accounts |
| Q-13 | Adopt the trial and baseline checks as gates ([RESEARCH.md](RESEARCH.md) section 1.3) | Drop as gates; the Wispr comparison covers the baseline | Decided 26 November 2026: drop both; read how Handy, Omi and OpenWhispr are built for ideas only |
| Q-17 | Does onboarding offer "Continue with ChatGPT" for answers beside the recommended keys, or only in Settings | Offer it in onboarding as an option once latency is measured; keep the recommended keys as the default | Open; decide with the phase 3 spec ([competitor research](research/2026-11-26-competitors-and-plan-sign-in.md)) |
| DD-1 to DD-7 | Deep runs: when, what is sent, what the agent may use, how the user picks, keeping a thread, which account pays, the earlier decisions they change | As in the [research](research/2026-12-02-deep-drafts.md) | Decided 2 December 2026: as recommended, except DD-3: everything in the agent's own setup, read-only, with HyperMe still sending the relevant thread |
| V-1 to V-14 | The vision: what HyperMe is, for whom, how it behaves, the knowledge base, the direction past 0.5, the story | Interview of 22 December 2026 | Decided 22 December 2026: see [VISION.md](VISION.md). V-2 amends Q-4 (no group first); V-8 and V-9 amend M-1 and E-1 to E-12 (facts without approval from some sources); V-12 moves memory and the knowledge base to 0.6, before 1.0 |
| Q-18 | What other people's copies of HyperMe may send about their use (telemetry, crash reports, diagnostics) | No telemetry in version 1: traces stay on the Mac, a Diagnostics view, and a **Report a problem** bundle the user previews and attaches to an issue; opt-in signals reconsidered after the first release | Decided 27 November 2026: as recommended ([research](research/2026-11-27-telemetry-and-tracing.md)) |

## 13. Contradictions found in the existing documents

Found while consolidating, 26 November 2026. Each is fixed in the document named once the owner
confirms, unless marked "fixed here".

Fixed in the pull request that adopted this PRD: C-1, C-3, C-4, C-5, C-10, C-12 (the identity
line), C-13, C-14, C-15, C-16. Fixed later in the Phase 1 spec: C-2 and C-9 (#76). Still open: C-7
and C-8 (the roadmap's "where we stand" table and the phase 2 gate). C-6 and C-11 need no change.

| # | Where | Contradiction | Resolution |
| --- | --- | --- | --- |
| C-1 | [PITCH.md](PITCH.md) (elevator pitch, positioning table, claims ledger), [RESEARCH.md](RESEARCH.md) section 2 | Say "keeps nothing on disk" and "no audio kept on disk"; the owner chose dictation history on disk on 26 November 2026 | Follow the newer decision; reword PITCH to "keeps your data on your Mac" |
| C-2 | Phase 1 spec R-18 | Ends with "It shall not write it to disk", against the history it describes | Delete that sentence (fixed, #76) |
| C-3 | [SPEC.md](SPEC.md) section 2 vs [ROADMAP.md](ROADMAP.md) phase 3 and [UX.md](UX.md) | Command mode on a second hotkey vs one key that routes | Q-3 decided: one key; fix SPEC section 2 |
| C-4 | `CLAUDE.md` introduction and examples | "Create a ticket for this in Linear"; GitHub is the first connector | Change the examples to GitHub |
| C-5 | `CLAUDE.md` "No local models in version 1" vs meetings on device | Meetings use Apple's on-device recognizer and an optional local cleanup model | Reword: no local models for dictation in version 1; meetings on device are the decided exception |
| C-6 | [RESEARCH.md](RESEARCH.md) section 5 "consume instead of building: meeting capture, scheduling" vs ROADMAP phases 4 and 5 | Research advised not to build capture or a scheduler; the roadmap builds both | The owner's later decisions win (meetings on device, 26 November). RESEARCH stays as history |
| C-7 | [ROADMAP.md](ROADMAP.md) "Where we stand" | Says formatting quality is "not measured"; the Wispr comparison measured 7.6 against 11.6 edits per 100 characters | Update the table |
| C-8 | ROADMAP phase 2 gate | "Zero-edit rate at or above Wispr Flow's": already met on paper (5 of 50 against 4 of 50), so it no longer separates good from not | Gate on edits per 100 characters and on internal names, and on the owner's week of use |
| C-9 | Phase 1 spec decisions | Cleanup prompt `v1`, deadline 1000 ms; the pipeline now uses dictionary substitution and prompt `v4`, deadline 1500 ms | Spec decisions table updated (fixed, #76) |
| C-10 | [SPEC.md](SPEC.md) section 4 | "Work and personal profiles keep separate connectors and storage"; no phase or spec has profiles, and work data is out of scope | Q-12 decided: one profile, several accounts; fix SPEC section 4 |
| C-11 | Budgets in `CLAUDE.md` vs ROADMAP phase 0 gate | "Under 800 ms" vs "median ≤ 800, p90 ≤ 1200" | Both kept: the gate is the median rule; under 800 ms at p90 is the design target (section 10) |
| C-12 | [PITCH.md](PITCH.md) and README | Positioning is framed entirely against Wispr Flow | Q-1 |
| C-13 | Open-decision lists in `CLAUDE.md`, ROADMAP and RESEARCH | Overlap and disagree on what is still open (licence and first connector are decided) | This section is the single list; the others link here |
| C-14 | [ROADMAP.md](ROADMAP.md) phase 5, `CLAUDE.md` introduction, [SPEC.md](SPEC.md) | Phase 5 includes starting and following Claude Code and Devin tasks, and its gate needs an agent task reported back; the owner moved coding agents to later, as a hand-off only (Q-6) | Phase 5 becomes meetings only; agent hand-off moves to Later |
| C-15 | `CLAUDE.md` "Memory and learning is part of the vision, not of a first version" | Memory now starts in phase 3 (M-3) | Reword: memory starts with commands in phase 3, after the first public release |
| C-16 | [ROADMAP.md](ROADMAP.md) phase 3 scope | Has no memory; the owner put memory in phase 3 (M-3) and the whole task list in phase 4 (D-3) | Add memory to phase 3 and the task list to phase 4 |
