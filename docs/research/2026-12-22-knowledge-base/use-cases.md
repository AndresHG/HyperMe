# Knowledge base (0.6), designed from use: what each feature sends today, and what it would need

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

22 December 2026. Read-only research on branch `research/knowledge-base` (08154fe). Nothing was built, run or measured here.

- **Part A** is fact, read from the code and documents, with file:line. "Planned" marks what no code does yet.
- **Parts B, C and D** are my inference. The requests, people and companies in them are invented, and the shares in D are my judgement, not a measurement.

Short paths: `core/` = `crates/hyperme-core/src/`, `providers/` = `crates/hyperme-providers/src/`, `platform/` = `crates/hyperme-platform/src/`, `app/` = `app/src-tauri/src/`. "KB proposal" = the first round of the proposal (commit `08154fe`).

## Summary

1. No feature reads any knowledge today, and no model request carries an entity id. What points at a person or company is raw: spoken words, a mail address, an attendee, a tracker link.
2. Only one place was built for knowledge: `AboutUser` in reply drafts (`core/mail/draft.rs:26-31`). But the same prompt forbids any fact "that the thread does not hold", so adding facts without changing that rule would do little.
3. Only Chat has a tool loop (three rounds, read tools). Commands, drafts and summaries are one call each, so for them knowledge must be found in Rust before the call, or added to the card after it.
4. The morning card and nudges use no model. Knowledge there must be a stored line, read locally inside 150 ms.
5. In my 35 invented cases, the entity's own card alone solves 57%, plain word search 29%, meaning search 60%. The entity card plus one link step and dates solves 80%; adding word search brings 89%. Meaning search then adds two cases (94%).
6. So the order I suggest: identify who and what (addresses, attendees, links, names), follow one link, filter by date and "still open", then words. Leave meaning search until real questions show misses.

## A. How each feature builds its request today (facts)

### A.0 Side by side

| Feature | What goes in | Size limits | Model | Time | Tool loop | What identifies who or what |
| --- | --- | --- | --- | --- | --- | --- |
| Voice command | rules, app name, now and time zone, dictionary, words, selection | one call; no output cap set by the app | `commands`, else default (Groq `openai/gpt-oss-20b`, low) | 4 s in all; target under 1 s median | no | spoken words only |
| Ticket | as above; the model fills title, body, destination if named | similar search: 200 characters, 3 shown | same | same; similar search cut at 1.5 s | no | repository or team named, default, or last used |
| Chat question | rules, now, dictionary, language, earlier turns, question, selection; the day only by tool | 20 turns a thread, 3 rounds | `chat`, else default | 6 s to the first word | **yes**, read tools only | words of the question |
| Reply draft | rules, account name, today, style, last 3 messages, the user's words | 3 messages; answer checked at 4,000 characters | `email`, else default | 8 s press to card; target 4 s median | no | thread id, then addresses |
| Mail summary | rules, last 3 messages, question or follow-up | 3 messages; finder looks back 14 days | `email`, else default | read 8 s, then 6 s to first word | no | sender name, address, subject |
| Mail waiting, triage | nothing: no model | 14 days of metadata | none | local | no | sender, thread id |
| Morning card, nudges | nothing: no model | 5 or 6 to-dos, 5 mails | none | 150 ms from presence to card | no | event title, account, link; attendees dropped |
| Deep run (planned) | task text, 3 messages or a transcript, words, style, account name | about $1 and 10 min | the user's own Claude Code or Codex | minutes | yes, the agent's own | a project: name and folders |
| Agent as last stage (draft PR 928) | words, day, open to-do titles | 4 rounds | open question | 15 s in all | yes | words |
| Meetings (0.4, planned) | cleaned transcript | not set | to be chosen | not set | not specified | calendar invite: "them" named from it |

### A.1 Voice commands, tasks and tickets

**Path.** Keyword rows first; then a classifier, or one "joined" call for a measured model; then one forced tool call (`core/commands/stages.rs:302-307`, `:439-500`).

**In the prompt.**
- `Context` holds now, day rules, time zone, frontmost app, dictionary line and selection, nothing else (`stages.rs:66-80`).
- The system text comes from `fields_prompt` (`stages.rs:451`, defined `:624-636`); the user message is the words and the selection in delimiters (`:452`, defined `:644`).
- The classifier sees only the command list and the words (`stages.rs:588-601`).
- Spec 27 R-30 lists what may be sent: transcript, tools, date, app, dictionary, selection, and open task titles when a task tool needs them (`specs/27-voice-commands/spec.md:291-294`). In practice the titles are not sent: the open tasks are read after the call and matched in Rust (`app/voice_commands.rs:1287-1330`, `core/commands/task_actions.rs:636-654`).

**Limits, model, time.**
- 4 s for the whole command (`core/config/default-config.toml:132`; one timeout around all stages, `stages.rs:249`). Target: under 1 s median, release to card (`specs/27-voice-commands/spec.md:314`).
- Default model Groq `openai/gpt-oss-20b` at low reasoning (`default-config.toml:269-272`); `commands` can have its own (`:276-283`). `max_output_tokens` is not set (`providers/commands.rs:132`).
- Measured, not by me: Claude Haiku 5.5 joined, 1,203 ms median and 1,948 ms p90 for stages 2 and 3 (`docs/results/command-split-real-path.md:34`); Groq default, 437 and 919 ms for stages 1 to 3 (`docs/results/2026-12-07-command-bench-slice2.md:34`).

**Loop.** None. One call, asked again once if it is invalid (`stages.rs:478-488`).

**Who or what.** No tool has a person, company, project or context field (`core/commands/tools.rs:152-236`).
- A task has title, notes, day, due, source and blockers; only a mirrored task has an account, reference and URL (`core/tasks.rs:58-81`).
- A ticket goes to a named destination, the default, or the last used tracker (`core/commands/ticket.rs:888-963`). The model writes the body from the selection or the words said (`ticket.rs:208-243`).
- An event never gets attendees (`core/commands/event.rs:143-144`).

**A measured warning.** With ten dictionary names in the joined prompt, commands in a mail thread fell from 180 to 172-177 right of 180, always on a few Spanish requests, and neutral names pulled as much as technical ones (`docs/results/2026-12-19-dictionary-in-commands.md:33-51`). Outside a thread, ten terms did no harm (`:54-66`).

**Where knowledge would go.**
- *Before the call:* a new field of `Context`, printed as fenced data by `data()` (`stages.rs:644`). The `noted` hook fires when the command is chosen and before the fields call (`stages.rs:237-245`, `:314`); it already starts the similar-ticket search early (`app/voice_commands.rs:1143-1147`). With a joined model there is no gap between choosing and filling, so the lookup must start from the words themselves.
- *After the call:* in task planning (`app/voice_commands.rs:1287-1330`) or ticket planning (`:1237-1274`), before the card is drawn.

### A.2 Chat questions

**In the prompt** (`core/chat.rs:377-397`): rules, now, dictionary and language line in the system text; earlier turns; then the question and any selection as data. Spec 271 R-14 limits it to that (`specs/271-chat/spec.md:102-104`).

**The day.** `day_context` is offered only when the question has a day word or the thread already used it (`chat.rs:198-202`). It returns titles, times and states; never notes, accounts, links, attendees or mail (`chat.rs:473-546`; `specs/271-chat/spec.md:112-117`). "What's on today?" is answered with the morning card and no model (`app/chats.rs:86-105`).

**Limits, model, time.** 20 turns a thread (`app/chats.rs:1242`); 6 s to the first word (`default-config.toml:258-260`); own model with `chat` (`:276-283`). Measured on 7 spoken questions: 329 ms median from request to first word, 1,124 ms slowest (`docs/results/2026-12-08-chat-live-check.md:15`).

**Loop.** At most three rounds, the last without tools (`chat.rs:33`, `:230-373`, `:244-245`). A call to a tool that was not offered fails the answer (`:326-339`). The search slot exists and is always empty in the app (`app/chats.rs:472`). The app's runner accepts `day_context` only (`app/chats.rs:110-120`).

**Who or what.** Nothing beyond the words. A thread tied to a mail re-reads that mail and gets no tools (`app/chats.rs:315-328`; `specs/381-mail-triage/spec.md:306-309`).

**Where knowledge would go.**
- *A first slice:* a fenced block beside the question (`chat.rs:395`).
- *To look further:* `kb_*` read tools pushed next to `day_context` (`chat.rs:199-203`) and run in `AppTools::run` (`app/chats.rs:110-120`). Spec 271 R-14 needs a line for it.

### A.3 Mail: drafts, summaries, triage

**Reply draft.**
- The system text holds who writes, today, language, style and the rules; the user message holds the wrapped mails, earlier turns, last draft and words (`core/mail/draft.rs:77-121`).
- The last three messages (`core/sync.rs:2279`), each with from, to, cc, date, subject and body (`core/mail.rs:93-110`). I found no cap on a body's length in `read_thread` (`sync.rs:2314-2354`).
- No tools, no fallback provider (`mail.rs:170`; `specs/381-mail-triage/spec.md:352`). The app, not the model, sets the recipients (`spec.md:219`).
- 8 s from press to card, paused during an approval (`app/mail_draft.rs:21-22`, `:875-880`); target 4 s median, 6 s p90 (`spec.md:390-392`).
- Measured without the Gmail read: 1,356 ms median, 2,486 ms p90, 497 tokens in (`docs/results/2026-12-06-mail-quality.md:19`, `:26`). In that run the judge found no invented facts in 13 of 20 drafts, so 7 had some (`:60`).

**The slot.** Spec 381 R-15a asks for "a named slot for what the app knows about the user and the people in the thread" (`spec.md:213-216`). It is `AboutUser`, with only `email_style` (`draft.rs:26-31`), filled at `app/mail_draft.rs:1037`.

**The block.** The rule "Never promise or state a date, time, amount, place, decision or fact that the thread does not hold" (`draft.rs:94-95`) would forbid the very facts retrieved.

**Where it shows.** Spec 577 moved the draft to a panel beside Hyper; it concerns where the draft shows and its keys (`specs/577-draft-in-sheet/spec.md:26-30`), not what the request holds.

**When the people are known.** The thread is read inside `prepare`, after `Inputs` is built (`draft.rs:1183-1209`). The lookup by address therefore belongs between the read and `DraftAsk` (`draft.rs:1194-1209`), not where the app fills `Inputs` today. The spoken words and the cached sender allow an earlier start.

**Summary and mail questions.** The finder matches the words against cached sender names, addresses and subjects, 14 days back, three choices (`core/mail/summary.rs:31-34`, `:95-128`), then searches Gmail (`:202-236`). The model never picks the thread. The prompt (`:328-358`) says never to add a fact the thread does not hold. In the same quality run, summaries resisted 2 of 5 injected instructions (`2026-12-06-mail-quality.md:34`).

**Triage.** No model sorts mail: newest first from the cache (`spec.md:88-90`, `sync.rs:2041`). Metadata is kept 14 days (`sync.rs:1076`). Knowledge could only add a label or a line to a row, locally.

### A.4 Calendar, nudges and the morning card

- **No model.** `core/brief.rs:1-3` says "No store, no network, no model call". The card is built by `morning()` (`brief.rs:242-290`) and must show within 150 ms (`specs/92-daily-tasks/spec.md:123`).
- **What a meeting carries.** Title, start, end, account, link (`brief.rs:29-37`).
- **Attendees are stored, then dropped.** `Event` has organizer and attendees (`sync.rs:336-352`), kept in the table `event_people` (`platform/task_store.rs:158`, read `:1543`). `sync::Meeting` leaves them out (`sync.rs:1041-1049`). The comment on `Event` says they are never sent to a model.
- **Cache range.** Yesterday to the end of the seventh day ahead, pulled every 30 minutes (`specs/232-calendar/spec.md:52`).
- **Nudge.** Two minutes before (`app/tasks/nudges.rs:6`); shows title, minutes, times and Join (`:66-98`). Its id is the start time, not the event (`:40`), so it cannot lead to the attendees by itself.
- **Names to addresses.** `people::candidates` turns a spoken name into addresses from the mail and calendar caches (`core/people.rs:134`). Nothing in the app calls it; only tests do.
- **Planned.** "Before a meeting, a card that prepares it" (`docs/VISION.md:44`). No spec yet.

**Where knowledge would go.** For the card, new optional lines on `Meeting`, `MailLine` and to-do lines, filled from local data in `Sources` before `morning()`. For preparation, a new job: event id, attendees, slice, one model call, stored card.

### A.5 Deep runs and agents (planned)

**Deep runs.** Spec 507 is approved and not built.
- Everything goes through standard input, never the command line or a file: task text, the last three messages, the words, the email style and the account name (`specs/507-deep-runs-trial/spec.md:68-71`; `docs/research/2026-12-02-deep-drafts.md:135-145`). For a call summary, the transcript (`deep-drafts.md:142-143`).
- HyperMe sends no project files; the agent reads the folders itself (`deep-drafts.md:147-151`).
- Limits: about $1.00 and 10 minutes on the start card (`deep-drafts.md:114-116`). The time is unmeasured; the document estimates 30 s to 3 minutes (`:523-526`).
- The loop is the agent's, read-only: file reads, web, and MCP tools on a read list (`spec.md:78-83`, R-14).
- What it is about is a **project**: the one named, else the last used for that sender's address, else the default, else a question (`deep-drafts.md:107-108`). That is already a link from a person to a project.

**Hyper's own agent.** PR 928 is an open, documents-only proposal (`docs/research/2026-12-11-agentic-commands.md` on its branch).
- It recommends Chat's loop, generalised, only when no command fits; reads run, and the first write ends the loop on a card.
- Proposed limits: four rounds and 15 s in all. First tools: the day, open to-do titles and "add a to-do".
- It names memory and contexts as later tools. No agent turn was run.

**Where knowledge would go.** A fenced block on standard input beside the thread, as short as a draft's; and `kb_*` tools from HyperMe's MCP server on the read list. For Hyper's own agent, the same read tools as Chat.

### A.6 Meetings, 0.4 (planned, no code)

- Live transcript on the Mac, then cleanup in the cloud, locally or off (`docs/ROADMAP.md:42-61`).
- Two tracks, "me" and "them", with "them" named from the calendar invite (`ROADMAP.md:53`).
- Afterwards, notes, action points and proposed tickets from the cleaned transcript (`ROADMAP.md:54`). No deadline is stated.
- A calendar event is attached when the times overlap within 15 minutes (`ROADMAP.md:76`). Meetings and to-dos link only through shared contexts (`ROADMAP.md:80`).
- In 0.6, facts from the meeting save themselves, and a new person or company waits for a yes (`docs/VISION.md:65`, `:68`).

**Where knowledge would go.** Before the notes call, as a short list of known people, projects, open commitments and current decisions; and after it, in Rust, to link names and find the fact a new one replaces. The 0.4 hooks in the KB proposal, section 6 (meeting id, event id, attendees), are what makes this possible.

## B. What I conclude from that (inference)

1. **Identify first.** The strongest keys already exist and are exact: a mail address, an attendee's address, a ticket link. A spoken first name is the weak one. Resolve the exact ones in code and ask only on a tie.
2. **Three ways of adding knowledge, by feature.**

| Way | Features | Why |
| --- | --- | --- |
| Found in Rust, put in the one call | drafts, summaries, meeting preparation, after a meeting, deep-run input | one call, and the people are known by address |
| A first slice, then read tools | Chat, Hyper's agent, deep runs | a loop can take the second step the slice missed |
| No prompt: shown or linked on the card | tasks, most tickets, morning card, nudges | under a second or no model |

3. **Keep commands almost free of knowledge.** A to-do needs a link to Acme more than Acme's facts in the prompt. The dictionary result above is a warning that extra names can change what the model does. For tickets, let the call run as today and offer "Add: failed before on 3 December" on the preview card; put facts in the call only when the words point at something ("what we agreed"). This needs the command quality set before and after.
4. **Drafts need a new rule with the slot.** For example: a fact may come from the thread or from the knowledge block; one from the block is marked on the card with its source; anything else stays a blank. Knowledge that is private to the user (a margin, an opinion about the person) must not reach the draft, so a fact needs a "may be told to them" test, or the card must show each fact used. This is the largest risk I found: a wrong or private fact goes to another person, in the user's name.
5. **Meeting preparation could be worked out ahead.** (The owner decided on 22 December 2026: only when asked, with a switch for this, off by default.) The event is known up to seven days before, so a card can be ready long before the two-minute nudge. Refresh it when the event or its facts change, or the user asks.
6. **"Open" and "when" matter as much as text.** Many cases ask for what is still pending, the last time, or last week. That needs dates, a state on commitments, and a link to the meeting. No kind of text search gives it.
7. **Two languages hurt word search.** The KB proposal suggests that the model asking for a slice passes words in both languages. Chat's tool can do that. Commands and drafts have one call, so there is no earlier model to supply them: they depend on the entity, or on facts stored in one language plus a small list of equivalents.
8. **Knowledge text is untrusted data.** Facts from mail and meetings carry other people's words. They need the same random fence as mail (`core/mail.rs:130-161`), and never the system text.
9. **Rules to amend, for the owner.** Spec 27 R-30 and spec 271 R-14 (what may be sent); spec 381 R-25 and R-29 (a mail request holds one thread); the comment that attendees never reach a model. A slice can use an attendee's address to look up facts without sending the address.

**Size: a budget I would start from, unmeasured.** Command 0 to 300 tokens; draft 500 to 1,000 (today's median request is about 500, so the KB proposal's 2,000 would be most of the prompt); Chat 2,000 and then tools; meeting preparation and after a meeting up to 6,000; morning card one stored line. The effect on Groq's rate limit and on first-word time needs a run.

## C. Invented requests by use case (inference)

Each row gives a fact I assume is stored, in the language I assume it was saved in, because that decides whether words match.

**How it is found:** *entity* = the card of the person, company or project named or linked; *words* = the same word forms; *meaning* = similar sense, across languages; *time* = dates or "still open"; *two steps* = one entity leads to another.

**Time allowed** follows Part A where a limit exists; the rest is my proposal. All local lookups should take a few tens of milliseconds, which is also a proposal.

### C.1 Do a task

**Time allowed:** Command: 4 s in all, under 1 s wanted, so linking happens after the call. Opening a to-do in Home: about 1 s, no model.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 1.1 | ES: Hyper, recuérdame mandarle a Alex el presupuesto revisado antes de la reunión. | Which Alex, and when they next meet. *Event: "Acme weekly", Thursday, Alex attends* | entity, then their next event | The to-do has no day, or arrives late | Linked to another Alex: wrong day |
| 1.2 | EN: Hyper, add a to-do: send the Acme contract to legal. | Who handles it. *"Acme's contracts go to legal through Sam."* | entity; words also work | One more lookup by hand | Contract sent to the wrong person |
| 1.3 | EN: (opens the to-do "Prepare the migration plan") | What was decided. *"Decision: the migration runs in two weekends."* | words; the title names no entity | The plan starts from zero | The plan follows an old decision |
| 1.4 | ES: ¿Qué me falta para cerrar lo de Acme? | Open commitments. *"To send Acme: security form, by 15 Jan."* | entity and still open | A promise is forgotten | Work done twice, or thought finished |

### C.2 Create a ticket

**Time allowed:** Same 4 s. Facts may arrive on the card up to about 1.5 s later, as similar tickets do today.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 2.1 | EN: Hyper, create a ticket: the export is broken for Acme again. | The earlier failure and its repository. *"The Acme export failed on 3 Dec; it lives in the rocket repository."* | words; or company, then project | A thin ticket, or a duplicate | Filed in the wrong repository; visible on the card before Enter |
| 2.2 | ES: Hyper, crea un ticket para lo que acordamos ayer con Sam sobre los permisos. | The decision. *"Decision, 21 Dec, with Sam: only admins change permissions."* | entity and yesterday; meaning crosses the language | The ticket says "what we agreed" and nothing else | The team builds the wrong rule |
| 2.3 | EN: Hyper, open a ticket for the login thing Alex complained about. | The complaint. *"Alex says the team is signed out every hour."* | entity; meaning | The user has to type it | Another bug is described |
| 2.4 | ES: Hyper, crea un ticket en el repo del cliente nuevo: falta el logo. | Who the new customer is and their repository. *"Globex signed on 10 Dec." "Globex's site is in globex-web."* | a description, then date, then project; best to ask | Goes to the default repository | A customer's work shown to another team |

### C.3 Ask a question

**Time allowed:** 6 s to the first word; up to three rounds.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 3.1 | EN: Hyper, what did we agree with Acme on price? | The current decision and its source. *"Decision, 3 Dec: Acme pays 40 per seat, yearly."* | entity; meaning | "I don't know": annoying, honest | A wrong price repeated to the customer |
| 3.2 | ES: ¿Quién lleva la facturación en Acme? | *"Robin runs billing at Acme."* | entity; meaning crosses the language | Asks a colleague | Writes to someone who left the job |
| 3.3 | EN: What did we decide last week? | Every decision dated last week | time only | A list with holes, which looks complete | Old decisions shown as new |
| 3.4 | ES: ¿Por qué descartamos al proveedor anterior? | *"Dropped Initech: exports took a day."* | meaning; the name is not said | The old debate is repeated | A false reason about a company |
| 3.5 | EN: Which office does Alex's manager work from? | *"Alex reports to Robin." "Robin works from Lisbon."* | two steps | "I don't know" | Travel or a call planned for the wrong place |

### C.4 Draft a reply

**Time allowed:** 8 s from press to card, including the Gmail read; 4 s wanted.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 4.1 | EN: (presses Draft on Alex's mail: "Could you send the numbers?") | What "the numbers" are here. *"Acme gets the usage report on the first Monday."* | sender's address, then card | A blank or a vague reply | Another customer's figures promised |
| 4.2 | ES: Dile que sí, con las condiciones que hablamos. | *"Terms offered to Sam: 30 days, 10% off."* | recipient's address; meaning | Blanks to fill by hand | Wrong terms offered in writing |
| 4.3 | EN: Say we can't make that date and offer the one the team agreed. | *"Decision: the Rocket launch moves to 20 Jan."* | person, company, project, latest decision | [date] stays blank, as today | A wrong date committed outside |
| 4.4 | ES: (presses Draft on a mail from jo@acme.example, a new sender: «¿Seguimos con el piloto?») | *"The Acme pilot ends on 31 Jan; Alex decides."* | company by mail domain; meaning | A polite reply with no substance | Private news told to a stranger |

### C.5 Prepare a meeting

**Time allowed:** Asked for: 6 s to the first word. Minutes, only with the switch that prepares ahead.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 5.1 | EN: (on its own, before "Acme weekly" with Alex and Robin) | Who they are, last decisions, what is open on both sides | attendees, then cards, last meeting, still open | The user goes in unprepared, as now | Embarrassed in front of the customer |
| 5.2 | ES: Hyper, prepárame la reunión de mañana con Alex. | As above, for one person | entity and tomorrow's event | As above | The brief is about another Alex |
| 5.3 | EN: Get me ready for the budget review. | *"Budget for tools capped at 5k."* and others, across projects | words; colleagues' cards are noise | A number is missed | Argues from an old cap |
| 5.4 | ES: ¿Qué le prometí a Sam la última vez? | *"To send Sam: API keys, by Friday."* | entity, last meeting; meaning | A broken promise | Apologises for something already done |
| 5.5 | EN: (on its own, before "Intro Globex") | *"Alex introduced Globex's founder, Jo."* | company; words | No warm opening | Thanks the wrong person |

### C.6 After a meeting

**Time allowed:** About one or two minutes, with no one waiting. Here the lookup helps to link, replace and avoid doubles.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 6.1 | ES: «Vale, Rocket lo lanzamos el 20 de enero.» | The fact it replaces. *"Rocket launches on 10 Jan."* | project named; meaning | Two launch dates, both "current" | A true fact marked as ended |
| 6.2 | EN: "Alex will send the API keys." | Which Alex. *Two are known; one was in the meeting* | attendees | The task has no owner | Saved on another person: spoils later answers |
| 6.3 | ES: «Sam se pasa al equipo de Robin.» | *"Sam works in support."* | entity; words, through the name | Sam's old team stays | Gossip or a joke saved as fact |
| 6.4 | EN: "Let's do the same as with the other customer." | Which customer, and what was done | not findable with confidence: keep the quote, ask | A decision without content | An invented decision |
| 6.5 | ES: «Habrá que mirar lo del export.» | *Open ticket: "Export is broken"* | words; meaning | A second to-do for the same thing | A new problem hidden under an old ticket |

### C.7 Morning card

**Time allowed:** 150 ms, no model: one line stored earlier.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 7.1 | EN: What's on today? (10:00 "Acme weekly") | One line: "Still open: usage report" | attendees, still open | The card as it is today | A false alarm early in the day |
| 7.2 | ES: ¿Quién es Jo y qué quiere? (a mail in the list) | *"Jo is Acme's contact for the pilot."* | address or name; words | Opens the mail | Treats a customer as a stranger |
| 7.3 | ES: ¿Qué tengo hoy? (to-do "Llamar a Robin") | *"Robin runs billing at Acme; mornings are best."* | entity; words, through the name | Calls without context | Calls at a bad time |
| 7.4 | EN: What am I forgetting? | Commitments past their date, or untouched for long | time and still open, over everything | The point of the card is lost | Nagging: the user stops reading it |

### C.8 Hand work to an agent

**Time allowed:** Well under a second to build the input; the run takes minutes and can ask again.

| # | Request | Knowledge a good answer needs | How it is found | If missing | If wrong |
| --- | --- | --- | --- | --- | --- |
| 8.1 | EN: Have Claude Code find out why Acme's export fails. | Folder, history, limits. *"Acme's export runs in Rocket." "Rocket's code is in ~/code/rocket."* | company, then project, then folder | The agent asks, or searches in vain | Works in the wrong repository, reads another customer's code |
| 8.2 | ES: Pásale a Claude el ticket de permisos con lo que decidimos. | *"Decision (MOB-42): only admins change permissions."* | the ticket's link; meaning | The agent reopens a settled choice | It builds a dropped decision |
| 8.3 | EN: Deep draft: answer Alex about the outage. | *"Outage on 12 Dec: queue full; fixed on 13 Dec."*, linked to Acme | words; or person, then company | A slower run, a weaker answer | A wrong cause given to the customer |
| 8.4 | ES: Que investigue si ya hicimos algo parecido para otro cliente. | Similar past work, in other words | meaning; the agent can try many words | The work is done twice | One customer's details reach another |

## D. Use case by retrieval need (my judgement, not a measurement)

Each cell counts the requests that way of searching would solve **alone**. "Solve" means the needed facts come among the first ten or so results. A request can count in several columns, so the columns do not add up. The two "Needs" columns count what the request requires, not what solves it.

| Use case | Requests | Entity card alone | Word search alone | Meaning search alone | Needs dates or "still open" | Needs a second step | Entity + one link step + dates |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Do a task | 4 | 2 | 2 | 2 | 2 | 1 | 3 |
| Create a ticket | 4 | 2 | 1 | 3 | 2 | 2 | 3 |
| Ask a question | 5 | 2 | 0 | 3 | 1 | 1 | 4 |
| Draft a reply | 4 | 3 | 0 | 2 | 1 | 1 | 4 |
| Prepare a meeting | 5 | 4 | 2 | 3 | 3 | 0 | 4 |
| After a meeting | 5 | 3 | 2 | 3 | 0 | 1 | 3 |
| Morning card | 4 | 3 | 2 | 2 | 2 | 0 | 4 |
| Hand work to an agent | 4 | 1 | 1 | 3 | 0 | 2 | 3 |
| **All** | **35** | **20 (57%)** | **10 (29%)** | **21 (60%)** | 11 (31%) | 8 (23%) | **28 (80%)** |

Added up in order:

| Built | Solved | Share |
| --- | --- | --- |
| Entity card | 20 of 35 | 57% |
| + one link step and dates | 28 of 35 | 80% |
| + word search | 31 of 35 | 89% |
| + meaning search | 33 of 35 | 94% |

- Meaning search is the only way for 3.4, 8.4. Both could also be tried by a loop that searches several words, in Chat or an agent.
- Nothing here solves 2.4, 6.4. Hyper should ask, not guess.

**How far to trust it.** I wrote the requests, the stored facts and the verdicts, so the table shows my reasoning, not evidence. Three choices move it most:
- **Language.** Many Spanish requests meet facts I assumed were saved in English. With facts and questions in one language, word search would do better.
- **Perfect links.** I assumed every fact is linked to the right person and company. Each missed link takes a case away from the entity column.
- **Cases that name someone.** Most of mine do. A user who asks more by topic would need words and meaning more.

The real test is a set of the user's own questions with known answers, scored with each method in turn, before choosing embeddings.

## E. Not checked

- Nothing was run: no timing of a lookup, no prompt with knowledge in it, no effect on tokens, rate limits or accuracy.
- Meetings, meeting preparation, deep runs and Hyper's agent have no code, so their insertion points are proposals.
- `docs/research/2026-12-02-deep-drafts.md` was searched and read in part, not in full.
