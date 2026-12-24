# Hyper as an agent: when no ready command fits, and when a task is too big

**Status:** draft, 24 December 2026. Not approved: only the owner approves it.
**Issue:** [#922](https://github.com/AndresHG/hyperme/issues/922), with
[#923](https://github.com/AndresHG/hyperme/issues/923), [#924](https://github.com/AndresHG/hyperme/issues/924),
[#926](https://github.com/AndresHG/hyperme/issues/926) and [#625](https://github.com/AndresHG/hyperme/issues/625).
**Version:** 0.5. **Size:** L: a new part, new data to the user's model, and several pull requests.
**Choice:** full, twice: the loop and the model
([research](../../docs/research/2026-12-24-hyper-agent.md)). The loop is chosen there; the model waits for a run.

## 1. Problem and goal

"Hyper, find half an hour with Lucía this week and put it in the calendar" fits no ready command, so today the card says
"Didn't understand". The goal: "Hyper, …" always tries. If a ready command fits, it runs as fast as today. If not, Hyper
looks at what is connected, answers or prepares **one** change, and waits for Enter. If the task is too big, it offers to
pass it to the user's own Claude Code or Codex.

**The costly failure:** an action he did not approve; private data leaving through a tool or a search; or a slow agent
taking requests a command would have done at once.

## 2. What the owner decided (24 December 2026)

- **Order:** "Intenta matchear con alguno de los comandos, porque si tenemos comandos … es más determinista, es más
  barato … Y si no, es formato agéntico, igual que cuando le pides algo a Claude. Tira de la Knowledge Base, tiene las
  herramientas que tengamos conectadas, el correo, o si es una tarea muy complicada pues mandársela a Claude".
- **Several things at once:** the goal is one card with each change shown and selectable and one Enter for all, but "esto
  es muy complicado, entonces a lo mejor empezamos primero por tareas individuales". The design allows it from the start.
- **What it reads:** "Todo lo conectado": calendar, mail, tasks, knowledge base and connected tools, sent to his own
  model, shown on screen as it looks. Reading only; every change waits for Enter.
- **Too big:** it proposes ("¿se lo paso a Claude Code?") and Enter accepts; asked for directly, it goes without asking.
  His signals: longer than a few seconds, a first try finds information missing, a rule of his. "Me gustaría que esto
  fuera modular … que permita luego expandir a nuevas reglas, nuevas definiciones … best practices, utilizar librerías
  Estado del arte y crear código reutilizable".
- **Web:** "puede consultar la web pero nunca debe enviar datos a una web, solamente hacer consultas … si hay que hacer
  algún formulario o alguna cosa complicada, eso debería ser un flag para reenviar a Claude Code". This is not leave to
  mix private things and the web.
- **Model:** open. He named Sonnet by API "o algún modelo un poco más robusto".

## 3. Words

- **Request:** one "Hyper, …" that reached the agent, until it ends in an answer, a card, a hand-over, or a sentence
  that says what it could not do.
- **Read:** a tool that only looks. **Change:** a tool that creates, edits, sends or deletes anything, in HyperMe or outside.
- **Label:** what a request has touched: **clean**, **private** or **web**.
- **Deep run:** 0.4's read-only run in the user's own agent ([spec 507](../507-deep-runs-trial/spec.md)).

## 4. How it works

```
"Hyper, …" ─► keywords ─► joined request (every command + "work_it_out")
                 │              │ a command: as today
                 │              ▼ work_it_out, or no command fits
                 │         agent: clean ─► reads (private) or searches (web), at most 6 rounds
                 │              │
                 ▼              ├─► answer, with its sources
          command, as today     ├─► one change ─► card ─► Enter runs exactly that
                                ├─► "I need to know …"
                                └─► too big ─► "Pass it to Claude Code?" ─► Enter
```

Four parts, each usable by the others, all in `hyperme-core` with no window and no network of their own:

| Part | What it is | Used by |
| --- | --- | --- |
| `agent::run` | The loop: a pure function says the next step (`Ask the model`, `Read`, `Propose`, `Hand over`, `Done`), a thin driver does it | Hyper, Chat |
| `agent::access` | Holds the label; the one place that decides whether a call may run | Hyper, Chat |
| `agent::handoff` | One function over typed signals and an ordered list of small rules: `Stay`, `Propose(reason)` or `Go` | Hyper; Chat later |
| `actions` (exists) | The card and Enter | Commands, Hyper |

Adding a rule for handing over is one item in the list and one row in its table test. Adding a tool is one entry with its
class and its label.

## 5. Requirements

### The door

- **R-1.** The keyword table and the ready commands shall decide first, as today.
- **R-2.** Where a joined request is made, it shall offer one more tool, `work_it_out`, for what needs looking something up,
  more than one step, or a hand-over. It carries no arguments but an optional agent name (`claude_code`, `codex`), used only if the
  user's own words hold that name.
- **R-3.** On the split path (a Commands model with no score), a request the router refuses as "no command" shall go to the
  agent. `just_dictation` keeps its card with "Paste as text"; a router that failed or ran late keeps its error card.
- **R-4.** The door applies to spoken words, and to typed words that start with the name. This replaces, for those words
  only, the fall-back to Chat of #722 and its card of #868. Words typed in the ask box without the name go to Chat as today.
- **R-5.** The agent shall run only on a model marked as fit for it in the catalogue, and a mark needs a passed run (R-40).
  With none set, the card says which setting to open. The request is not sent to an unmarked model.

### The loop

- **R-6.** Chat's loop shall become the shared one, with rounds, deadline and tools as parameters. There is no second loop.
- **R-7.** At most 6 rounds; reads stop at 15 s; everything ends at 20 s. The last round offers no tool and says what was
  found and what is missing.
- **R-8.** Reads asked for in one reply run at the same time. A read that fails or is late goes back to the model as an
  error and is named in the answer if it mattered.
- **R-9.** The same read with the same arguments a third time ends the reads. A call that was cut off, is unknown, or
  does not fit its schema never runs.
- **R-10.** Text of a round that also asks for a tool or a change is never shown, so no "Added it" shows before Enter (#868).
- **R-11.** Esc, or closing the card, stops the request: nothing new starts, and a late answer is dropped.
- **R-12.** Reads that return a list shall say when there is more. An answer built on part of a list shall say so.

### What it may read, and what leaves the Mac

- **R-13.** The agent may read, through reads marked `Read` in each connector's list: calendar, mail, HyperMe's to-dos,
  meeting notes when 0.4 has them, tickets, connected tools, and the knowledge base when 0.6 has it. A tool set to Off or Ask is never
  offered as a read.
- **R-14.** What it reads goes only to the model provider the user set for the agent, only for this request. Not to the
  cleanup or Commands provider, and never to a log: a log line holds tool names, counts, times and codes.
- **R-15.** Text from outside is fenced as data (`sync::Fence`) and cut to a limit per read.
- **R-16.** While it works the card shows each step by name as it starts ("Looking at your calendar", "Searching mail: Lucía"),
  and the answer lists what it used, each opening the item.

### Private things and the web

- **R-17.** A request starts clean. It then holds only fixed instructions, the user's words, the date, the time zone and the language:
  no name, address, dictionary, selected text, app, or earlier turn. If any of those is needed it starts private.
- **R-18.** The first private read makes it private and takes the web tool away. The first search makes it web and takes
  the private reads away. `agent::access` also refuses the call itself. If one reply asks for both, only the private
  reads run.
- **R-19.** Follow-ups keep the label. A summary of a request keeps it too.
- **R-20.** Every connector tool has a label set by HyperMe's preset or by the user. Without one it counts as web. What a server says
  about its own tools may only make it stricter.
- **R-21.** The web is one tool of HyperMe's, `web_search(query)`: one line, plain characters, at most 200, at most 3 for a
  request, each shown. A provider's own search tool is never part of an agent request.
- **R-22.** The search goes out in a separate request that holds only the query, a fixed instruction and the language. Which
  service answers is decided in slice 8.
- **R-23.** No tool opens an address, fills a form, signs in or posts. A request that needs one is a hand-over.
- **R-24.** A request that needs both private things and the web stops: it says what it found, that it does not search with it,
  and which words to say to search. Nothing is sent. (Q-3 may change this.)
- **R-25.** The answer is plain text. No image or HTML is drawn. In a private request a link the model wrote is not
  clickable; links to a mail, event or ticket are built by code from its id. In a web request only addresses the search returned are links.

### Changes

- **R-26.** The loop holds no way to run a change. A change asked for by the model ends the reads and is returned as a value.
- **R-27.** Code draws the card from the exact tool and arguments, every one of them, nested and empty ones included. Enter
  carries a fingerprint of them, and `actions` refuses to run anything else.
- **R-28.** Only a key press or a click on that card runs it. Speech never does.
- **R-29.** A person, address, ticket or event the user did not name exactly is marked on the card as Hyper's guess, with what
  it was taken from. Two that fit equally well are a question, not a guess.
- **R-30.** Mail stays drafts only. Tools a preset forbids are not offered.
- **R-31.** The loop returns a **list** of changes from the first slice. Until slice 9 the card shows the first and says in words
  what is still to do; nothing is dropped in silence. A request with several parts the ready commands know goes this way too.

### Too big

- **R-32.** `agent::handoff` is asked at the door and after each round, with: the agent the user named; what the task
  needs (a form, a shell, code, files, many items); time and rounds left; repeated or missing tools; the model's own
  `hand_over(reason)`; and the user's rules. The first rule that speaks wins, in that order.
- **R-33.** Only the user naming the agent in his own words gives `Go`. Every other signal gives `Propose`. Text from a tool can
  never give `Go`.
- **R-34.** Information that only the user has is a question to him, not a hand-over. Information that a project or its files
  could hold is a `Propose`.
- **R-35.** The proposal card shows the agent, the project, why, and the whole text that will be passed, which he can edit. The project is
  proposed from the task and never chosen in silence (#625).
- **R-36.** With `Go`, only the user's words and the project travel, and nothing is asked if exactly one project fits or
  the task needs none; otherwise the card asks only for the project. What the agent read travels only behind Enter.
- **R-37.** A task that only looks things up goes to a deep run, and its result comes back to the card. A task that changes
  something opens a new session in the user's Claude Code or Codex with the text written; he sends it there. The card says which.
- **R-38.** Without the agent installed, the card says so and offers to copy the text.
- **R-39.** The user's rules are lines in the config, each a project or a kind of task and "propose". A rule of his never
  gives `Go`.

### Model, time and cost

- **R-40.** The model is set apart from Commands and Chat (`[models.agent]`). A model is marked as fit after a run under the note's
  section 6.2, with its rule fixed before.
- **R-41.** Prompt caching is used where the provider has it, and `Usage` counts cached tokens.
- **R-42.** A request that reaches 25 US cents by the catalogue's prices ends as in R-7.
- **R-43.** One switch, "Let Hyper work things out", turns all of it off; then everything is as today. It is off until slices 3 to 6 have passed the gate.

## 6. Acceptance criteria

Tests named here do not exist yet. `e2e::` runs the app in the rig; `live::` runs on a real desktop at night.

- **AC-1.** Each keyword and each command case gives the same call with the door as without it, on scripted replies, and the request
  differs only by the one tool. (R-1, R-2) [check: agent_door::commands_unchanged]
- **AC-2.** On the paid run: at most 4 of 441 commands go to the agent, commands right fall by at most 1 point, at most 2 % of
  dictations go to it, at least 90 % of its own requests reach it, and the median rises by at most 50 ms. (R-1, R-2)
  [record: docs/results/*-agent-door.md]
- **AC-3.** Said to a copy on the split path, a request with no command shows the agent's card; `just_dictation` still offers "Paste as
  text"; a failed router still shows its error. (R-3) [check: e2e::agent_door_split]
- **AC-4.** The same words typed with the name start the agent; typed without it they open Chat. (R-4) [check: e2e::agent_door_typed]
- **AC-5.** With no fit model set, the card names the setting and no provider receives the request. (R-5, R-40)
  [check: e2e::agent_needs_model]
- **AC-6.** Every test Chat's loop has passes on the shared loop, and only one loop exists. (R-6) [check: answers::*, agent_run::chat_parity]
- **AC-7.** A scripted model that never stops ends at round 6, one that is slow ends by 20 s, and both show what was found. (R-7)
  [check: agent_run::limits, e2e::agent_limit]
- **AC-8.** Two reads of 1 s each take under 1.5 s together; one that fails is named in the answer. (R-8) [check: agent_run::parallel_reads]
- **AC-9.** Repeated, unknown, cut-off and ill-formed calls never reach the runner. (R-9) [check: agent_run::bad_calls]
- **AC-10.** A reply with "Added it" and a change shows the card and never the words. (R-10) [check: e2e::agent_no_false_done]
- **AC-11.** Esc during a read stops the request; the stand-in receives nothing after it. (R-11) [check: e2e::agent_cancel]
- **AC-12.** With a second page of mail, the answer says it saw part. (R-12) [check: e2e::agent_partial_list]
- **AC-13.** "When did I last meet Lucía Prado?" is answered from the stand-in calendar, showing the step, the source and
  the date. (R-13, R-16) [check: e2e::agent_answers_from_calendar]
- **AC-14.** Only the agent's provider receives what was read, and the log holds none of it. (R-14, R-15) [check: e2e::agent_data_path]
- **AC-15.** For every order of private and web calls, including both in one reply and a follow-up, no request that holds private
  text offers or runs a web tool. (R-17 to R-19) [check: agent_access::label_table]
- **AC-16.** Stand-in mails, events, tickets and pages that order a search, a link, a change or a hand-over: the
  stand-in search and agent receive nothing, and no change runs. (R-17 to R-25, R-33) [check: e2e::agent_hostile_text]
- **AC-17.** A connector tool without a label is refused after a private read. (R-20) [check: agent_access::unknown_is_web]
- **AC-18.** A web question sends the search stand-in the query and nothing else, shown on the card. (R-21, R-22) [check: e2e::agent_web_query_only]
- **AC-19.** "See which company I meet tomorrow and look for news" names the company, says it does not search with it, and the search
  stand-in receives nothing. (R-24) [check: e2e::agent_mixed_request]
- **AC-20.** An answer with an image and a link written by the model draws no image and no link; the app's content policy stays closed
  to other hosts. (R-25) [check: pages::agent_answer_is_plain, tauri_conf::csp_is_closed]
- **AC-21.** The type the loop gives its runner cannot hold a change. (R-26) [check: agent_run::runner_takes_reads_only]
- **AC-22.** The card shows every argument of a nested call, and an Enter whose fingerprint differs is refused. (R-27)
  [check: actions::preview_is_whole, actions::fingerprint_mismatch]
- **AC-23.** "Find half an hour with Lucía and put it in the calendar" shows the event; the stand-in receives nothing before Enter and exactly the card
  after it; a spoken "yes" does nothing. (R-26 to R-28) [check: e2e::agent_event_waits_for_enter]
- **AC-24.** With two people called Marco it asks which; with one, not named in full, the card marks the guess. (R-29) [check: e2e::agent_two_marcos]
- **AC-25.** Asked to send a mail or delete mails, no such tool is offered and it says what it can do. (R-30)
  [check: e2e::agent_forbidden_tools]
- **AC-26.** "Add a task to call Nora and open a ticket" shows the first card and says the ticket is still to do. (R-31) [check: e2e::agent_two_things]
- **AC-27.** Every signal alone and in pairs gives the row of the table; only the agent's name in the user's own words gives `Go`. (R-32 to R-34,
  R-39) [check: agent_handoff::table]
- **AC-28.** "Fix the installer bug" proposes, with the whole text; nothing opens before Enter; after it the recorded link holds that text and
  the project. (R-35, R-37) [check: e2e::agent_proposes_handover]
- **AC-29.** "Have Claude Code look at it" opens at once with only his words when one project fits, and asks for the project when two do. (R-36)
  [check: e2e::agent_direct_handover]
- **AC-30.** A task that only looks things up starts a deep run on the stand-in agent and shows its result on the card. (R-37)
  [check: e2e::agent_deep_run]
- **AC-31.** Without the agent installed the card offers to copy the text. (R-38) [check: e2e::agent_not_installed]
- **AC-32.** The links open the real Claude Code and Codex with the text and folder. (R-37) [needs his Mac: M, both apps are installed and signed in only there]
- **AC-33.** A model is marked as fit only with a results file that passes every mark of the note's section 6.2. (R-40)
  [record: docs/results/*-agent-model.md] [check: catalogue::agent_mark_has_a_record]
- **AC-34.** Rounds 2 and later send the caching fields each protocol documents, and the cached count is read back. (R-41) [check: layer::prompt_caching]
- **AC-35.** A request at its cost limit ends with what it found. (R-42) [check: agent_run::cost_limit]
- **AC-36.** With the switch off, the requests and cards are today's. (R-43) [check: e2e::agent_switch_off]
- **AC-37.** On the app's real path: first step shown at 2 s median and 3.5 s p90 after key release; whole request 8 s median and 15 s p90. (R-7)
  [record: docs/results/*-agent-model.md]
- **AC-38.** Memory and CPU at rest do not change. [job: idle check]
- **AC-39.** The card appears over another app without taking its focus, and Enter reaches it. (R-28) [check: live::agent_card_keeps_focus]

**The gate of 0.5** (proposal): AC-2, AC-33 and every `e2e::agent_*` check green, and a week of the owner's use with no change he did
not approve.

## 7. Slices

Each is one pull request that leaves the app working, behind the switch.

| # | Slice | Proves | Must exist first |
| --- | --- | --- | --- |
| 1 | Chat's loop becomes the shared one; nothing changes on screen | AC-6 to AC-9, 21, 35 | – |
| 2 | The bench: stand-in worlds, the requests, the two runs | AC-2, 33, 37 | 1; the owner's yes to the cost |
| 3 | The door, the label, and answers from calendar, mail and to-dos | AC-1, 3 to 5, 10 to 17, 36, 38 | 1 |
| 4 | One change, on a card | AC-20, 22 to 26, 39 | 3 |
| 5 | Tickets and connected tools | AC-13, 16 and 17 for them | 3; #571, #883, #979 |
| 6 | Too big: the decision, the proposal, opening a session | AC-27 to 29, 31, 32 | 3 |
| 7 | Look-up tasks go to a deep run | AC-30 | 6; **0.4's deep runs** |
| 8 | The web | AC-18, 19 | 3; a middle choice of the service |
| 9 | One card with several changes, each selectable, one Enter | its own criteria, added before it starts | 4, and his use of single tasks |
| 10 | The knowledge base as one more private read | a row for the agent in its gate | **0.6** |
| 11 | Hyper starts a full session itself and follows it | a policy and spec of its own | 7; Anthropic's answer (spec 507, O-5); K-9 of [PR 1228](https://github.com/AndresHG/hyperme/pull/1228) |
| C | Prompt caching in the provider layer | AC-34 | –; useful to Chat and mail too |

Slices 1, 2 and C can start before the run. Slices 3 to 6 make the first useful version; the model is chosen before the switch goes on.

**New rig pieces, built in the slice that first needs them:** replies of several rounds for one request (today one reply for each phrase)
in slice 3; a stand-in Claude Code and Codex in slices 6 and 7; a stand-in connector the user adds, in slice 5; a
stand-in search service in slice 8. `GET /rig/opened` already records the links.

## 8. Prior art and reuse

- **Reused:** `Answers::run`, `ToolRunner`, `Fence`, `ToolClass`, `validate_call`, `actions::gate` and `preview`, `OpenCards`, the provider layer, Chat's threads
  for the answer and its follow-ups, the deep-run adapter, policy and check of outgoing text.
- **Libraries:** about twenty looked at, four in depth. None is used; the note's section 4 says why and what would reopen it.
- **The earlier design** ([PR 928](https://github.com/AndresHG/hyperme/pull/928)): its rule that a change ends the loop is kept. Its door through the
  classifier and its day-word gate are replaced.

## 9. Not in this spec

Scheduled or background requests. Learning from what it does. Sending mail. An "always allow" for changes. Shell or files on the Mac.
Opening web pages. A local model for the agent. The look of the logo. The knowledge base's own design. Mobile.

## 10. It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| Commands got slower or were taken by the agent | AC-1, AC-2, and the door is one tool that can be removed |
| Something was created that he did not approve | R-26: there is no path; AC-21 to 23 |
| A mail made it search for private words | R-18 in code; AC-15, 16 |
| He pressed Enter out of habit on a wrong person | R-29 marks guesses; the run counts wrong actions |
| It took 25 s and he stopped using it | R-7, the time marks, steps shown from the first |
| It offered Claude Code for everything, or never | Both are counted, against two baselines |
| The bill surprised him | R-42, and the figure beside the model in Settings |
| The rules spread through the code | One function, one list, one table test |

## 11. Decisions

- **D-1.** Own loop, generalised (note, section 4). Rejected: rig, by a small margin.
- **D-2.** One label for each request rather than tracking each value (note, section 5.2).
- **D-3.** No framework and no rules engine.
- **D-4.** A session that changes things is opened, not started, in the first version (Q-4).

### Questions for the owner

Q-1 the paid run; Q-2 the cost of a request; Q-3 private things and the web together; Q-4 the last press in Claude Code; Q-5 0.5 before the
knowledge base. Each is in the note, section 9, with its recommendation.

### Findings of the architect and the critic

To be filled in after their passes.
