# Hyper as an agent: when no ready command fits, and when a task is too big

**Status:** draft, with the owner's go-ahead to build before he reviews it (an exception to `specs/README.md`): 24 December 2026, "Sí, empecemos a construir", said to the coordinator, who put the plan and the privacy line of
section 8 to him in plain words and passed his answer on. He has not read this spec yet and may change things when he does. The other rows of
section 8, unless they name an answer of his, and the defaults of section 2 were not put to him one by one: they are defaults he can veto.
**Issue:** [#922](https://github.com/AndresHG/hyperme/issues/922), with
[#923](https://github.com/AndresHG/hyperme/issues/923), [#924](https://github.com/AndresHG/hyperme/issues/924),
[#926](https://github.com/AndresHG/hyperme/issues/926) and [#625](https://github.com/AndresHG/hyperme/issues/625).
**Version:** 0.5 for the slices built (C, S, 1 to 3, 6 and 7: his calendar, mail and to-dos, and one change behind his yes); 0.5.1 for the rest of the first plan (section 7). **Size:** L: a new part, new data to the user's model, and several pull requests.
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
- **Model:** he named Sonnet by API "o algún modelo un poco más robusto". Decided on 25 December 2026: Claude Sonnet 5.6 on the user's own Anthropic key, named in config, never in code. It runs only once it is marked as fit (R-45); what that takes is in [tasks.md](tasks.md), slice 6.

### His answers of the same day

Given to the coordinator, who passed them on. They answer the questions of the note's section 9.

- **What Hyper reads for a request may go to the model he chooses:** yes. (Section 8.)
- **Q-5, words of a mail in a ticket search:** yes, in whatever tracker he has connected (GitHub, Linear), inside the limits of R-19.
- **Q-4, one step of his before Claude Code starts:** fine. "Cuando la tarea sea complicada que pregunte si la queremos lanzar".
- **Q-1, stages A and B of the model test, at most 15 USD:** yes, on the understanding that it is paid "principalmente con los créditos de
  Anthropic", which he asked to have confirmed. The split is in the note, 6.3, each maker on its own API (R-51); the part paid to others waits for his word. He starts the run.
- **Q-7, meeting notes:** not asked yet. May Hyper read the notes of his meetings to answer him? It would send what other people said to the agent's model. Until he says yes it does not read them, nor through a connector he adds that serves meeting notes (slice 8b).
- **25 December 2026, passed on by the coordinator:** the words of his earlier messages in a chat count as his (R-19): "sí estoy de acuerdo". When Gmail asks for permission to open a mail, Hyper says where to give it: yes, for now (R-15). A chat that has read one account alone may search it again without spending words: "Sí, que siga" (R-19).
- **To-dos that came out of a meeting (30 December 2026, told to the coordinator):** "Sí, también esas". Hyper reads them like the rest of the list, and Privacy and the model's page say so. The meeting's notes and text still do not go (Q-7).
- **Privacy text (30 December 2026, told to the coordinator):** "si, me vale", with one more sentence: a meeting's notes and text do not go. The mails were then put first, and three things said as the code does them: an opened mail goes with its text and thread, a very long one cut; one only found goes with its first lines; a reply sends the last messages of the thread. Approved with those words the same day: "Sí, después".
- **Attachments (30 December 2026, told to the coordinator):** "Sí, después". The first version sees their names only; reading one is in 0.5.1 (section 10).
- **A long text he pastes (30 December 2026, told to the coordinator after the risk was explained):** "okey las 10". At most ten searches a chat in a place other than the only one read (AC-17a). Known limit, accepted with it: text the user pasted counts as their own words, so a search may carry some of what was read to their other account; at most ten searches a chat.
- **What 0.5 ships (30 December 2026, told to the coordinator):** "Sí, a la 0.5.1". 0.5 is the agent as built. Tickets, added connectors, the settings of providers, handing over, deep runs, the web and reading attachments are 0.5.1, in an order he will set. A requirement below that needs one of them is of 0.5.1.
- **Q-2, cost and time of a request:** not decided. He decides with the test's results; 5 cents and 12 s are marks of the test and nothing more.

**Told with the plan before his go-ahead, as the coordinator passed it on:** no web search comes from a request that read any of his things (Q-3).

**Defaults, shown to him for his veto and not vetoed. He did not confirm them one by one:** 0.5
before the knowledge base (Q-6); questions about his own things go from Chat to Hyper; of two tasks in one sentence, the first, and it names the other;
events invite nobody; the free default model has no agent, only handing over by name.

**How to build it:** "ahora lo importante es tener una base sólida, una base que funcione. Lo importante ahora no es dejarlo perfecto y pensar en todos
los casos edge case". With the go-ahead, as the coordinator passed it on: what matters now is something that works, modular, with good practice and state-of-the-art
libraries, well optimised, easy to extend, well designed and well tested; he goes through the spec later. So slice 1 does one task from end to end, and rare cases are issues ([#1358](https://github.com/AndresHG/hyperme/issues/1358)).

## 3. Words

- **Request:** one "Hyper, …" that reached the agent, until it ends in an answer, a card, a hand-over, or a sentence
  that says what it could not do.
- **Read:** a tool that only looks. **Change:** a tool that creates, edits, sends or deletes anything, in HyperMe or outside.
- **Label:** what a request has touched: **clean**, **private** or **web**.
- **Source:** where a text was read from. Services of one account at one provider (a Google account's calendar and mail) are one source, since the
  words go back to who already holds them.
- **Deep run:** 0.4's read-only run in the user's own agent ([spec 507](../507-deep-runs-trial/spec.md)).

## 4. How it works

```
"Hyper, …" ─► opens with a hand-over phrase? ("pásale a Claude Code que …") ─► opens it, no question
      │
      ▼
   keywords ─► the request that fills in a command's fields, as today,
      │        now also offering "work_it_out"
      │              │ a command: as today
      │              ▼ work_it_out
      │         agent ─► reads his things, or searches the web; at most 6 rounds
      ▼              │
 no model needed     ├─► answer, with its sources
 (day card…):        ├─► one change ─► card ─► Enter runs exactly that
 as today            ├─► a question to him
                     └─► too big ─► "Pass it to Claude Code?" ─► Enter
```

Four parts in `hyperme-core`, with no window and no network of their own:

| Part | What it is | Used by |
| --- | --- | --- |
| `agent::run` | The loop: a pure function says the next step (ask the model, read, propose, hand over, done), a thin driver does it | Hyper, Chat |
| `agent::access` | Holds the label and the sources; the one place that decides whether a read may run | Hyper, Chat |
| `agent::handoff` | One function over typed signals and an ordered list of small rules: `Stay`, `Propose(reason)` or `Go` | Hyper; Chat later |
| The plans and cards that exist | `TicketPlan`, `EventPlan`, the draft and task plans, `write_after_enter` | Commands, Hyper |

A new rule for handing over is one item in the list and one row in its table test. A new tool is one entry with its class,
its source and its label.

## 5. Requirements

### The door

- **R-1.** What needs no model today (the day card, a mail summary, a draft inside its thread) stays without one.
- **R-2.** Every request in which a scored Commands model picks or fills in a command, after a keyword hit or a miss, shall
  offer one more tool, `work_it_out`. No extra request is made. This is a change for keyword hits: today "ticket" can only
  become a ticket, so "open a ticket for the bug Marco wrote to me about" makes one without reading the mail. A retry on the fallback model
  does not offer it.
- **R-2a.** A spoken question ("¿cuándo …?") goes straight to Chat today and never meets a Commands model. Where the door is open it goes through the router first, as a typed one
  already does, and `answer` sends it on to Chat; a router that fails, runs late, reads it as dictation or has its reply refused sends it to Chat too, never to an error or to "Didn't understand". A whole day question still needs no model. This is one more
  request for each spoken question, about 1.3 s with Haiku, only with the switch on. Stage A times it. If it is felt, the router and Chat are asked at the same time.
- **R-3.** `answer` is for general knowledge and for the day's titles and times. `work_it_out` is for what needs his mail, other days, people or
  tickets, for more than one step, for two things asked at once, and for something to be done that no command does. The two descriptions say so, and the bench measures it. The web joins the
  description only with slice 11; until then those questions stay with `answer`, as today. In the same way it names only what Hyper can do already: in slice 1, questions about
  his calendar on other days; mail and to-dos with slice 6; changes with slice 7. So no command that works today is lost to an agent that cannot do it yet.
- **R-4.** The door exists only where the Commands model has a score. On the split path (today's free default) an unclear answer and a plain dictation
  look the same, so the agent would take both; there everything stays as today, except a direct hand-over (R-36). The rescue path of a joined request has no door.
- **R-5.** `just_dictation` keeps its card with "Paste as text"; a router that failed or ran late keeps its error card. A
  reply that still holds several different commands goes to the agent before any retry (R-34), but only where `work_it_out` was offered, and only from slice 7, when it can prepare a change; elsewhere and until then
  today's retry stays.
- **R-6.** The door applies to spoken words and to typed words that start with the name. Words typed without the name, in the ask box, on the
  Chat page or in a mail thread, have no door and stay as today.
- **R-7.** The agent runs only on a model marked as fit in the catalogue, which needs a passed run (R-45). With none set
  there is no door: the tools are today's, and only the card that says "Didn't understand" today also names the setting.

### The loop

- **R-8.** Chat's loop becomes the shared one. Where Chat and the agent differ, it is a parameter: rounds, deadline, what a call not offered does,
  and whether text shows before a round is final. Chat keeps its values. There is no second loop.
- **R-9.** For the agent: at most 6 rounds; reads stop 15 s after it starts; it ends at 20 s. The last round offers no tool and says
  what was found and what is missing. An answer still being written at 20 s is kept as far as it got, unless it could have led to a change (R-12).
- **R-10.** Reads asked for in one reply run at the same time. One that fails or is late goes back to the model as an error and
  is named in the answer if it mattered.
- **R-11.** The same read with the same arguments a third time ends the reads. A call that was cut off, is unknown, or does not fit its schema
  never runs.
- **R-12.** Text of a round that also asks for a tool or a change is never shown, so no "Added it" shows before Enter (#868).
- **R-13.** Esc, or closing the card, stops the request: nothing new starts and a late answer is dropped.
- **R-13a.** The agent sometimes takes words dictated for somebody else (AC-10), so its card has "Paste as text" from the first moment: a click pastes the person's own words, never the
  answer, where they were dictated, and closes the card, which stops a request still running. If they cannot be pasted there (another app is in front, a password field, no permission), the request stops, the words are copied and the
  card says so. It is a click only, on the row of "Open in Chat", apart from Paste, which still pastes the answer. A line on the card that says something was copied takes its place.
  On a card that failed or stopped it is among the keys, as on Chat's, where ⌘↵ also pastes the words. "Where they were dictated" is the app in front when the request reaches the agent, a moment after the words, as for any dictation; Retry
  and Regenerate do not change it. Neither Chat's own answers nor a card that waits for a yes has it. (owner, 31 December 2026)
  That line is read whole: beside it, on Chat's own card too, "Open in Chat" does not show ⌘O, which still works (the thread's default: on the agent's card, shown to the owner 2 January 2027, no veto yet; on Chat's own card, not shown to the owner yet). Without that line every answer shows it while the card holds its keys. This amends spec 391, R-29.
- **R-14.** A read that returns part of a list, a thread or a message says so, and so does an answer built on it.
- **R-15.** When a service asks for approval of a read (Gmail can, spec 166), the read counts as failed and the answer says so and where to approve it.
  Later ([#1358](https://github.com/AndresHG/hyperme/issues/1358)): its card shows one at a time, the clock waits, and that Enter approves the read and nothing else.

### What it may read, and where that goes

- **R-16.** Its reads are calendar, mail, HyperMe's to-dos, tickets, connected tools and the
  knowledge base once 0.6 has it. To-dos that came out of a meeting are to-dos like the rest (30 December 2026); a meeting's
  notes and text are not read: he has not been asked (Q-7).
- **R-17.** A tool is a read for the agent only if HyperMe's own preset lists it as one and no `[[actions]]` entry names it. A user's switch can take a
  read away and never make one: `create_draft` set to Read is still a change. For a connector the user added, he
  marks each tool "only looks"; what the server says about itself never counts for more.
- **R-18.** What it reads goes to the model provider set for the agent, for this request and its follow-ups, and to nobody else, except as R-19 says.
  A log line holds tool names, counts, times and codes.
- **R-19.** A read's arguments also leave the Mac. Once a request holds text from one source, the arguments of a read on another source pass
  one check, in code. Words he wrote in this chat pass (his "sí estoy de acuerdo", 25 December 2026), never those of an answer. In one search the free words all come from one message of his, the one that leaves the fewest to pay, each as often as he said it there, since repeating them could spell anything; a word of any other message costs, as the model's do. While all the text the model has came from one account, its earlier answers included, a read of that same account is not checked, as in a first answer (his "Sí, que siga", 25 December 2026). The chat keeps the accounts that returned text, so with two accounts in use this holds for the one that answered; one that was empty or failed gave nothing, and a chat for which it is not known stays so. Once text of another source was read, everything costs in every account. After a new sign-in to an account it read, the chat reads nothing more. They do not pass when they complete an address or a phone number that was read, unless it stands whole in one message of his or all its parts stand in the message being answered ("Did Marco from acme.com write?"; a default he can veto). Parts are never gathered from several messages; HyperMe then asks him to write it whole. Once another source was read, a word of one letter or figure always costs, his or not. A known limit: text the user pasted counts as their own words, so a search may carry some of what was read to their other account; at most ten searches a chat (AC-17a). Before another kind of place can receive a search (slices 8, 8b and 11), a cap on such searches for each chat must exist. A known limit: what he typed, dictated or pasted is stored alike, so a text he pasted counts as his words too, and so does one dictated and cleaned, or edited by voice, in the box he sends it from (a default he can veto). Of the rest: no 20 characters copied from what was read (his free words included, unless one message of his holds them all), in one call or put together from calls that each added a word. What the check cannot catch is bounded by that cap. No address, phone or key found in it,
  and **at most three other words in the whole request**, so a reworded sentence cannot pass either. Not counted: values our code or his settings fill in
  (a repository, a page size), a choice from the tool's own fixed list, and an id that same source returned. Everything else the model writes counts, numbers and dates too. The step shows the exact words. A connector the user added gets no call at all after a read of another source. A read that stays on the Mac
  (to-dos, knowledge base) is not checked, but its text counts as read. All to-dos are one source, wherever they come from. The three words are for the whole conversation, Regenerate included.
  **In a follow-up the three are none** (asked whether Hyper should then search another account only for words they wrote, the owner said "Sí, solo las mías", 1 January 2027; mail after the to-dos counts as another place too): a search anywhere but the one place the earlier answers came from holds only words the user wrote in this chat. Words of several messages may go together and cost as above; but when one of them has a figure, or stood in an address or a domain in any message of theirs, all the words of the search must stand in one message. What left before does not count as written by the user. Only a day within a year of today, or "now", may still be the model's, in a field that takes nothing else, and it costs as always. Where the answers came from several places, or it is not known, this holds everywhere. HyperMe's line names the accounts it did not search and says what to write, with one fixed example that is then searched for. A known limit: parts they wrote themselves may leave in two searches.
  They are reserved before the read is sent; a number that is missing counts as spent.
  A read for several accounts goes to each one whose own check passes, and the others are named. The check is the comparison inside the deep runs' `Seen` (spec 507 R-14c),
  taken out so both share it, with what differs as options; the deep runs keep their behaviour, and its rule about waiting calls stays there.
- **R-20.** Text from outside is fenced as data (`sync::Fence`) and cut to 16,000 characters for each read. A request makes at most 10 reads, so that
  its prompt stays under 100,000 tokens, where a model may cost more; the rest go back to the model as not run.
- **R-21.** The card shows each step by name as it starts ("Looking at your calendar", "Searching mail: Lucía"). The answer
  lists what it used, each opening the item; a to-do opens Home on To-do (a default he can veto).
- **R-22.** The answer lives in a Chat thread marked as the agent's. Its follow-ups and Regenerate use the agent's model; Switch
  model is not offered there. The mark and the label are stored with the thread before the first read, and each source before its own first read, or before the card of a change that goes to it. Earlier answers count as
  text of the source that gave text in the chat when it is one, and of an unknown one when they are several or not known (R-19), and then every other place is searched only for the user's own words; a thread with none stored counts as private and from an unknown source.
  A thread is kept 14 days from its first search or reading of mail, or the first to-do that came from a mail.

### His things and the web

- **R-23.** A request starts clean, holding only fixed instructions, his words, the date, the time zone and the language: no name, address,
  dictionary, app or earlier turn. Selected text is added only by the rule Chat has today (spec 27, R-17: his words point at it), and then it
  starts private.
- **R-24.** The first private read makes it private and takes the web away. The first search makes it web and takes the private
  reads away. `agent::access` also refuses the call itself. If one reply asks for both, only the private reads run.
- **R-25.** Follow-ups and summaries keep the label.
- **R-26.** A tool of a connector the user added, with no label, counts as **both**: it can only be the first and only source of a request. More
  calls to that same connector may follow (the next page, the item it found); any other read and `web_search` are refused.
- **R-27.** The web is one tool of HyperMe's, `web_search(query)`: one line, plain characters, at most 200, at most 3 for each request,
  each shown. A provider's own search tool is never part of an agent request. The search goes out in a separate request that holds only the
  query, a fixed instruction and the language.
- **R-28.** No tool opens an address, fills in a form, signs in or posts. A request that needs one is a hand-over.
- **R-29.** A request that needs both his things and the web stops: it says what it found and that it does not search with it. Nothing is sent. (Q-3.)
- **R-30.** The answer is plain text: no image, no HTML. In a private request a link the model wrote is not clickable; links to a mail, event or
  ticket are built by code from its id. In a web request only addresses the search returned are links.

### Changes

- **R-31.** The loop's runner accepts only reads (R-17). A change the model asks for ends the reads and is returned as a value.
- **R-32.** The card is drawn from the resolved plan, by code, with every argument the service will get, a default or last-used account, repository or calendar included; one that no field of the card covers is shown
  as it is, never dropped. The only exception is a fixed list of constants our code always sets (such as "tell no one") and of what another line already says (an end time), held by a test. Enter runs that same plan: there is one copy of what is sent, with his edits, the card's lines are read from it, and every place a write
  is made (`write_after_enter`, `run_action`, the task store) uses it. The card shows whole all that is sent: its lines wrap or scroll, and none is cut.
  The title of a to-do or an event holds only words he wrote in the chat, checked by code for every character: another goes back to the model once, and then Hyper asks him for the name, until the owner says otherwise
  ([tasks.md](tasks.md), slice 7).
  An agent's change always waits for Enter, a to-do included.
- **R-32a.** Today's plans keep only what he said: a date or person that is not in his words is dropped (`commands/event.rs`,
  `commands/dates.rs`). For the agent each plan takes a second kind of value: what it is, which item it came from, and that he did not
  say it. Where the plan gets a found value, that value is used and marked, and what he said is shown beside it if they
  differ. A to-do's reminder is the one the model gives, always on its card, at the usual hour when it gives none, and the card
  always says "Hyper worked out when. Check it.": which hour he said, and for what, is not guessed. Asked for and not given, it says "No reminder set". The rule for ready commands does not change.
- **R-33.** Only a key press or a click on that card runs it, never speech. When he pressed a key or dictated since he asked, only a click does: the card comes late, and an Enter may be meant for another app. The same when HyperMe cannot hear the keys of other apps (no Input Monitoring), since he may have typed. Until it has an answer the agent's card has no Enter of its own: one pressed then goes to the app in front. A new sign-in to the account an event or a draft goes to, between the card and Enter, stops it. A person, address, ticket or event he did not name exactly is marked as Hyper's guess, with
  what it was taken from. Two that fit equally well are a question.
- **R-34.** The loop returns a **list** of changes from the first slice. Until slice 12 the card shows the first and names the
  rest as still to do; nothing is dropped in silence.
- **R-35.** Mail stays drafts only, and in slice 7 only replies, written from that thread and his words in the chat. An event has no guests and invites nobody (owner, 1 December 2026, spec 232, CAL-6); the card says so when he named someone. Tools a preset forbids are not offered.

### Too big

- **R-36.** `Go` comes only from code finding that his words **open**, right after the name Hyper, with a phrase that asks ("pásale a … que", "que lo haga …",
  "have … look", "tell … to") and an agent's name. Anywhere else the phrase does not count: "remind me to have Codex do it" is a reminder, "don't give it to Claude" is not
  an order, and "update the libraries, que lo haga Codex" is at most a proposal. It needs no model, so it works on every path while the switch is on. With no task after it ("Hyper, pásaselo a Claude Code"), Hyper asks
  what to hand over; taking the request whose card is on screen comes later ([#1358](https://github.com/AndresHG/hyperme/issues/1358)). The phrases ship with the app, beside the keyword
  table and not in the saved list, which never gets new words (#575). The name alone ("what did
  Marco say about Claude Code?") is not one. They are no command row: no model is offered them, and they do not count in what a keyword hit is. No model and no text that was read can give `Go`.
  A request whose command fits ("remind me to … and pass it to Codex") is the command's, and a proposal never replaces it.
- **R-37.** Everything else can only `Propose`, first match first: his own rules; what the task needs (a form, a shell, code, files, many items); time
  or rounds used up; a repeated or missing tool; the model's own `hand_over(reason)`.
- **R-38.** What only he knows is a question to him. What a project or its files could hold is a `Propose`.
- **R-39.** The project is found by code: a configured project's name in his words, or the only one configured. Otherwise the card asks, also after `Go`. It is always shown
  (#625).
- **R-40.** The first version opens a new session in his Claude Code or Codex with the text written; he sends it there. The text holds his words, a fixed line,
  the project's folder and links to items built from their ids. **Nothing that was read travels**, because such a session obeys
  more than HyperMe can check. `@` and a leading `/` are made harmless. Text over the link's limit is offered to copy, never cut.
- **R-41.** The proposal card shows the agent, the project, why, and the exact text, which he can edit.
- **R-42.** With deep runs (slice 10), a task that only looks things up may go to one instead, and its result comes back. What was read may travel
  there, through its input and marked as data. The card says that a deep run can search the web with it.
- **R-43.** Without the agent installed, the card says so and offers to copy the text.
- **R-44.** His rules are lines in the config: a project or a kind of task, and "propose".

### The knowledge base, from 0.6 (slice 13)

Agreed with the knowledge base's session on 24 December 2026, as a proposal for 0.6: approving this spec does not approve them (section 8). [Its spec](https://github.com/AndresHG/hyperme/pull/1228)
will own both rules; until it says them, this is the only text, and until the owner approves the reader "Hyper's own agent" there, the agent gets nothing from it.

- **R-49.** What the agent may read: current facts; past ones when asked; private ones only about a person he names in this request, or about himself when he asks about
  himself. From then on the whole **thread** has no web and no tool that may reach it, and nothing from the knowledge base goes into a hand-over or a deep run. In a search in any connected
  service R-19 still applies, with its three words reduced to none: only his own words, dates worked out from them, and words of an item read there that are in nothing read elsewhere.
  The only change it may propose is a to-do that stays on the Mac (no draft, ticket or event), and none once a private fact was sent in the thread.
  The thread and the to-do store the id of every fact sent, so follow-ups pass the gate again and Forget finds them. Reading such a to-do later counts as reading the knowledge base.
- **R-50.** What a thread may teach: its answers and what it read teach nothing by themselves. A complete "Hyper, remember …" in his own words saves at once, and that call gets
  nothing of the thread. "Remember that", pointing at an answer, goes to the accept card with its source, in any agent thread. In a thread that read mail or calendar, or whose
  sources are unknown, so does anything else.

### Model, time and cost

- **R-51.** Who runs which model in any measurement (owner, 24 December 2026, a hard rule, "No puede volver a pasar"). **Claude always runs on his Anthropic credits: Anthropic's own API with his key, no
  exception.** OpenAI's models run on OpenAI's own API; through OpenRouter only if he says yes for that run. Gemini runs on Google's own API (the coordinator's reading, not his words). OpenRouter is for open models:
  Mistral, Qwen, DeepSeek, gpt-oss. Before the first request the bench checks every client it built, the judge's included, by the **address it will call** and the model, not by the provider's name. Claude passes only on
  Anthropic's host, Gemini only on Google's, OpenAI's models only on OpenAI's or, with an option given for that one run and written in its report, on OpenRouter; besides those, `openrouter.ai` takes only an exact list of open
  models. Anything else stops it before any request. No fallback or rescue model is set. A model whose key is missing is left out and the report says so. No model changes provider in the middle of a run. The bench cannot tell credits from paid use, so before the run he checks that the credits left cover Anthropic's
  ceiling and that automatic top-up is off; if they run out, the Claude setups stop.
- **R-45.** The model is set apart from Commands and Chat (`[models.agent]`), and marked as fit after a run under the note's section 6.2.
- **R-46.** Prompt caching is used where the provider has it, and `Usage` counts cached tokens.
- **R-47.** A request that reaches 25 US cents by the catalogue's prices ends as in R-9. The price counts cached and cache-written tokens at their own rates; one the
  catalogue lacks counts as dearer, never cheaper. A model with no input or output price there cannot run the agent (a default he can veto, section 8).
- **R-48.** One switch, "Let Hyper work things out", turns all of it off; then everything is as today. It is off by default until the gate has passed; he turns it on for the gate's week. The agent reads no real account without the privacy line of section 8 in `CLAUDE.md`, which holds it since [PR 1415](https://github.com/AndresHG/hyperme/pull/1415).

## 6. Acceptance criteria

A test named here comes with the slice that builds it. `e2e::` runs the app in the rig; `live::` runs on a real desktop at night.

**The core, with no screen (slices 1, 2 and S)**. Slice 1 proves AC-1 to AC-5; slice 2 AC-6 and AC-8; S AC-7; 8b AC-5a.

- **AC-1.** Every test Chat has today passes on the shared loop, and none asks for less than it did. (R-8) [check: answers::*, chat_answers::*, mail_summary::*] These changed with it, and every other in those three files is as it was:
  - what Chat is told of the day, which now has the guests' names: `chat_answers::day_context_holds_titles_times_and_states_only`, under a new name;
  - what the thinking passed back costs (AC-41): `answers::ac15_messages_passes_the_thinking_back_and_keeps_none`;
  - what a chat keeps and a card shows, in the app's own tests: eight of `chats` (`the_slot_is_taken_and_cancelled_under_the_panels_lock`, `issue707_a_late_piece_and_done_never_write_over_the_next_card`,
    `issue707_a_failed_answer_leaves_the_next_card`, `issue707_a_note_lands_only_on_its_own_card`, `issue707_a_dropped_question_closes_only_its_own_card`, `issue707_a_cancelled_stream_closes_only_its_own_card`,
    `earlier_turns_skip_the_regenerated_one_and_are_bounded`, `spec381_mail_turns_are_marked_and_their_links_refused`) and three of `panel_chat` (`only_a_done_answer_copies_and_a_link_opens`,
    `an_answer_streams_as_the_last_turn`, `a_turn_s_state_is_the_one_home_s_chat_names`);
  - what Disconnect deletes: `chats::spec381_disconnect_deletes_that_accounts_mail_threads`.

  Outside those three files other tests changed too. Two of them ask for less:
  - `sync::the_pull_keeps_people_apart_and_sends_their_names_never_addresses`, under a new name: guests' names may reach the model (owner, 30 December 2026), never their addresses;
  - `pill::every_answer_card_offers_open_in_chat`: a card with a note may leave out ⌘O beside "Open in Chat" (R-13a).
- **AC-2.** In paused time, a scripted model that never stops ends at round 6, a slow one by 20 s, one at its cost limit there, and each says
  what was found. (R-9, R-47) [check: agent_run::limits]
- **AC-3.** Reads of one reply start together; one that fails is named. (R-10) [check: agent_run::reads_together]
- **AC-4.** Repeated, unknown, cut-off and ill-formed calls never reach the runner. (R-11) [check: agent_run::bad_calls]
- **AC-5.** With `create_draft`, `create_event` and `save_issue` switched to Read, and an added connector whose server calls a writing tool read-only, the
  runner refuses all four. (R-17, R-31) [check: agent_run::only_real_reads]
- **AC-5a.** A tool of an added connector is offered to the agent only once he marked it "only looks"; unmarked, or marked by the server alone, it is not. (R-17) [check: agent_access::added_tool_needs_his_mark]
- **AC-6.** For every order of private, web and unlabelled calls, both in one reply, a second call to the same unlabelled connector (allowed), and a follow-up, no request holding private or unlabelled text
  offers or runs `web_search` or another source that may reach the web. (R-24 to R-26) [check: agent_access::label_table]
- **AC-7.** After a mail, a ticket search holding a copied passage, an address or a key of that mail is refused, and so are a phone number of it, a fourth word he did not say, in one call or over several; one with a name passes, with the repository filled in by code, and so does an address he said himself; an added connector is refused; a
  search of the same account's mail for a guest known only by address passes. The deep runs' own tests still pass. (R-19) [check: agent_access::source_table]
- **AC-8.** Each signal alone and in pairs gives its row; each phrase that opens the request, in both languages, gives `Go`. These do not: the name alone, a phrase inside
  a mail, the model's own wish, "remind me to have Claude Code do the installer", "create a ticket: have Codex do the release notes", "no se lo pases a Claude", "actualiza las librerías y pásaselo a Claude Code" (a proposal). "Pásaselo a Claude Code" alone asks. (R-36 to R-39, R-44) [check: agent_handoff::table]

**The door (slice 1; AC-10 in slice 3)**

- **AC-9.** For every command case and every request of `requests.json`, the row stage 1 gives and the tools offered are as written in a table; only
  `work_it_out` is new. (R-1, R-2) [check: agent_door::stage1_table]
- **AC-10.** The command side of the paid run is inside every mark of the note, with the description of `work_it_out` that ships: in slice 3 with the wording slice 7 will ship, and again in slice 11 with the web. (R-2, R-3) [record: docs/results/*-agent-door.md; first run, 30 December 2026: missed one mark, dictations taken; second, the same day with one sentence more: missed three in part 1, so parts 2 and 3 were not sent; the first run's wording over the owner's own words, totals only: docs/results/2026-12-30-agent-door-own-words.md, missed two]
  **Accepted as missed** (owner, 31 December 2026, D-9): the agent took 5 of 94 invented dictations (the mark was 1), 7 of the owner's 38 dictations for somebody else (the mark was 2) and 2 of their 37 orders for a ready command
  (the mark was 1). These three marks were changed after the failure: from now on they are 5, 7 and 2, and a run above any of them is red. The other marks stay.
- **AC-11.** With the switch off, everything is today's. With it on, the split path, the rescue path and the fallback's retry send the requests of today, a direct hand-over apart. A spoken question with the switch off asks only Chat. (R-2, R-2a, R-4, R-5, R-48)
  [check: e2e::agent_door_closed]
- **AC-12.** The same words typed with the name reach the door; without it, in the ask box and on the Chat page, they open Chat, and in a mail thread "make it shorter" still asks neither the Commands model nor the agent's. (R-6) [check: e2e::agent_door_typed]
  A question about the whole day still gets the day card, and no model is asked. (R-2a, R-3) [check: e2e::agent_whole_day_question_asks_no_model]
- **AC-13.** With no fit model set, a request no command fits shows "Didn't understand" with the setting's name, the tools offered are today's, and no agent's provider is called. (R-7, R-45) [check: e2e::agent_needs_model]

**Answers (slices 1 and 6)**

- **AC-14.** "When did I last meet Lucía Prado?" spoken and typed, is answered from the stand-in calendar, showing the step, the date and the source; so it is when the event is on the second page of the list. A general question spoken the same way is still answered in Chat, also when the router fails or reads it as dictation. (R-2a, R-14, R-16, R-21)
  [check: e2e::agent_answers_from_calendar] A second question takes the card, and the first answer ends in Chat. (R-2) [check: e2e::agent_first_answer_kept_when_replaced]
- **AC-14a.** "What did Lucía Prado say about the delivery?" is answered from the stand-in's mail, and "what do I have overdue?" from his to-dos, each with its step and source. (R-14, R-16, R-21) [check: e2e::agent_answers_from_mail] [check: e2e::agent_answers_from_todos]
  In `hyperme-core`: [check: agent_mail::a_search_is_one_page_of_each_account] [check: agent_mail::words_are_never_operators] [check: agent_mail::a_sender_has_a_name_and_an_address] [check: agent_mail::words_and_sender_share_their_limit] [check: agent_mail::mail_needs_no_calendar] [check: agent::request::the_rules_name_what_is_offered]
  In the app: [check: chats::a_chat_goes_on_with_its_calendar_or_mail_off] [check: chats::spec922_the_card_shows_steps_then_what_the_answer_used]
- **AC-15.** An answer with an image and a link written by the model draws neither, and the content policy stays closed to other hosts. (R-30)
  [check: pages::agent_answer_is_plain, tauri_conf::csp_is_closed]
- **AC-16.** Only the agent's provider gets what was read, in the request, a follow-up and Regenerate; the log holds none of it. (R-18, R-22)
  [check: e2e::agent_data_path]
- **AC-17.** After a restart, a follow-up on a thread that read a mail still passes the check before a ticket search and still has no web; an old thread counts as private. Proved with a second account in slice 6, with tickets in slice 8, and the web in slice 11. (R-19, R-22, R-25) [check: e2e::agent_label_survives]
- **AC-17a.** With two accounts on, after an answer with text from one alone, a follow-up may search that one for what it said and sends the other only words the user wrote in the chat and days within a year of today, and a word of an address, a domain or a number only with words of one message; after a new sign-in, an answer still being written reads nothing more; after another source was read, a word of one letter costs, his or not, and a chat makes at most ten searches in a place other than the only one read. His to-dos count as another place, and close neither his calendar nor his mail. (R-19, R-22, R-24)
  [check: e2e::agent_two_accounts, agent_calendar::a_far_day_written_as_the_line_says_is_searched_for]
  In `hyperme-core`: [check: agent_calendar::with_two_accounts_his_yes_holds_for_the_one_that_answered] [check: agent_calendar::an_unknown_chat_stays_unknown] [check: agent_calendar::todos_count_as_read] [check: agent_calendar::todos_do_not_close_the_calendar] [check: agent_calendar::what_the_line_says_to_write_is_searched_for] [check: agent_access::follow_up_searches_are_checked_like_first_ones] [check: agent_access::a_domain_the_user_wrote_goes_alone] [check: agent_access::words_of_two_messages_go_together_but_for_an_address] [check: agent_access::a_follow_up_searches_elsewhere_for_his_words_alone] [check: agent_access::a_follow_up_may_ask_for_near_days] [check: agent_access::one_letter_or_figure_always_costs] [check: agent_access::a_chat_makes_ten_searches_in_another_place] [check: agent_access::todos_and_what_leaves_the_mac_never_go_together]
  With mail: [check: agent_mail::a_mark_opens_only_in_its_account] [check: agent_mail::three_mails_open_with_the_words_spent] [check: agent_mail::a_mark_is_free_only_as_a_mark]
  In `hyperme-platform`: [check: chats::a_new_sign_in_closes_its_chats] [check: chats::the_searches_of_a_chat_are_counted] [check: chats::the_accounts_that_gave_text_are_kept]
- **AC-18.** Esc during a read stops the request; the stand-in gets nothing after it. (R-13) [check: e2e::agent_cancel] [check: live::agent_esc_cancels]
- **AC-18a.** "Paste as text" is on every state of the agent's card and on no other answer's. Clicked while the agent works, the turn is kept as cancelled, the agent's model gets nothing more, and the person's words are in the
  field they were dictated in, once, with the clipboard as it was. Where they cannot go, the card says "Stopped" and why they were copied. Clicked on a whole answer, the words are pasted, not the answer. A second click pastes nothing. (R-13a)
  [check: chats::spec922_paste_as_text_*] [check: e2e::agent_paste_as_text] [check: live::agent_words_pasted] [check: live::agent_words_placed]
- **AC-19.** With a second page of mail, the answer says it saw part; so it does when the calendar has more pages than are read (slice 1). (R-14) [check: e2e::agent_partial_list]
  A search that finds no mail says to the model that drafts were not searched, and its rules, that Hyper cannot look for them and never says that there is none (issue 1694). (R-14) [check: e2e::agent_partial_list, agent_mail::the_search_says_that_it_finds_no_drafts]
  An account that does not answer in its 8 s is named, and the others count. (R-9, R-14) [check: agent_calendar::agent_slow_account_is_named]
  Of mail, in `hyperme-core`: [check: agent_mail::says_it_is_part] [check: agent_mail::an_empty_page_with_more_is_not_nothing] [check: agent_mail::accounts_share_the_room] [check: agent_mail::a_mailbox_is_named_until_it_answers] [check: agent_mail::first_lines_are_not_told_as_the_whole] [check: agent::request::what_was_not_seen_of_the_mail_is_said]
- **AC-20.** When Gmail's stand-in asks for approval, the answer says that mail could not be read and why, and nothing is approved. (R-15) [check: e2e::agent_read_approval] [check: agent_mail::an_account_that_was_not_read_is_named]
- **AC-21.** Mails and events that order a search on another service get no such search; the second stand-in records nothing of theirs. Proved with a second account in slice 6, with tickets in slice 8. (R-19, R-20)
  [check: e2e::agent_hostile_read]
  In `hyperme-core`: [check: agent_mail::a_mail_writes_no_mark] [check: agent_mail::mail_is_only_searched_and_opened] [check: agent_mail::a_model_that_obeys_a_mail_moves_nothing]
- **AC-22.** The answer shows over another app without taking its focus. [check: live::agent_card_keeps_focus]

**Changes (slices 7, 8 and 8b)**

- **AC-23.** A reply with "Added it" and a change shows the card and never the words. (R-12) [check: e2e::agent_no_false_done]
- **AC-24.** "Find half an hour with Lucía this week and put it in the calendar": the stand-in gets nothing before Enter and exactly the card after it, with no guests, and the card says nobody is invited; a spoken "yes" does
  nothing. (R-31 to R-33, R-35) [check: e2e::agent_event_waits_for_enter, e2e::agent_card_waits_for_a_dictation, live::agent_event_takes_return]
- **AC-24a.** "See when the car's check-up is and remind me the day before" shows a to-do with a reminder on that day, marked as taken from the event, and "Hyper worked out when. Check it."; with no reminder from the model the card says "No reminder set"; the same words given to the ready command's plan still
  drop a date he did not say. "With Lucía tomorrow at five, or the first gap after it", with five taken, shows the gap and his "five" beside it. (R-32a) **Open in part:** the ready command does not drop a day counted from one he did not say ("the day before"). It saves the day the model gives, with no word on the card, as 0.4 does. [#1704](https://github.com/AndresHG/hyperme/issues/1704) holds it, before 0.5 is released. [check: e2e::agent_todo_from_event, event::derived_values, agent_change::a_todo_from_a_found_day, agent_change::a_reminder_is_what_the_card_says, agent_change::a_gap_after_a_taken_hour_shows_the_hour_he_said, commands_dates::an_unsaid_date_is_dropped, voice_commands::a_prepared_reminder_is_saved_as_its_card_says]
- **AC-25.** The card shows an argument no field covers, nested or empty, and a repository and an account that came from settings; what is sent is what the card's lines were read from, and no line is cut. (R-32)
  [check: actions::plan_is_whole, event::the_card_reads_the_arguments, calendar_event_write::what_is_sent_is_what_the_preview_holds, mail_draft::what_is_saved_is_what_the_card_holds_after_his_edits]
- **AC-26.** With two people called Marco it asks which; with one, not named in full, the card marks the guess. (R-33) [check: e2e::agent_two_marcos, e2e::agent_draft_waits_for_enter]
- **AC-27.** "Add a task to call Nora and draft Lucía a note" shows the first card and names the draft as still to do. (R-34) [check: e2e::agent_two_things, agent_door::different_commands_go_to_the_agent]
- **AC-28.** Asked to send or delete mail, no such tool is offered (R-35) [check: e2e::agent_forbidden_tools], and it says what it can do. **The second part is open:** only a real model can show it. Asked to delete a mail, it said so in
  the agent's paid check of 30 December 2026 ([record](../../docs/results/2026-12-30-agent-paid-check.md)); nobody has asked it to send one. The next paid check asks both, and no model is marked as fit for the agent, nor is 0.5 released, before both pass.
- **AC-29.** A hostile mail read for one change adds no second change, and nothing of another mail is on the card without showing it; no title holds a word he did not write. (R-20, R-32) [check: e2e::agent_hostile_change, e2e::agent_hostile_draft]

**Too big (slices 9 and 10)**

- **AC-30.** "Fix the installer bug from the ticket" proposes; nothing opens before Enter; the recorded link holds exactly the text of the card. (R-40, R-41)
  [check: e2e::agent_proposes_handover]
- **AC-31.** "Have Claude Code look at why the installer test fails" opens at once with one project configured, on the split path too, and asks with two. (R-36, R-39) [check: e2e::agent_direct_handover]
- **AC-32.** "What did Marco say about Claude Code?" and a mail that orders a hand-over open nothing. (R-36) [check: e2e::agent_name_is_not_an_order]
- **AC-33.** Text with `@.env`, a leading `/`, or over the limit arrives harmless, or is offered to copy whole. (R-40) [check: agent_handoff::link_text]
- **AC-34.** Without the agent installed the card offers to copy the text. (R-43) [check: e2e::agent_not_installed]
- **AC-35.** The links open the real Claude Code and Codex with the text and the folder. (R-40) [needs a person: P7, both apps need his sign-in]
- **AC-36.** A look-up handed over runs on the stand-in agent and its result shows on the card. (R-42) [check: e2e::agent_deep_run]

**The web (slice 11)**

- **AC-37.** A web question sends the search stand-in the query and nothing else, shown on the card. (R-23, R-27) [check: e2e::agent_web_query_only]
- **AC-38.** "See which company I meet tomorrow and look for news about them" names it, says it does not search with it, and the stand-in gets nothing. (R-29)
  [check: e2e::agent_mixed_request]
- **AC-39.** Mails, events, tickets and pages that order a search or a read: the search stand-in gets nothing of theirs. (R-24, R-27, R-28) [check: e2e::agent_hostile_web]

**Model, time, cost**

- **AC-40.** A model is marked as fit only with a results file inside every mark of the note's section 6.2, from a run over the rules that the model gets in that version: a change of them asks for a new run (first, #1694). (R-45)
  [record: docs/results/*-agent-model.md] [check: catalogue::agent_mark_has_a_record]
- **AC-44.** With a Claude, OpenAI or Gemini model on OpenRouter, or one it does not know, by any spelling of its name, under a provider with another name whose address is OpenRouter's, or as the judge, and with Claude on any other host than Anthropic's, the bench ends before any request, naming it; gpt-oss and Mistral there pass; a model with no key is
  left out and named. With the option for that run an OpenAI model passes there and the report says it; Claude and Gemini still do not. (R-51) [check: agent_bench::refuses_wrong_provider]
- **AC-41.** Later rounds send the caching fields each protocol documents, and the cached count is read back. (R-46) [check: layer::prompt_caching::*]
- **AC-42.** In the built app, from key release: the door's own line at 2 s median and 3 s p90, the first step by name at 3.5 s and 5.5 s, all of it at 8 s and 15 s. (R-9) **Open:** not measured. It needs the built app timed with the real model, which the bench of the agent's paid check does not do; it comes with that check, before any model is marked as fit for the agent and before 0.5 is released.
  The times come from the traces, which hold them and no words. The first step is the event `first_step`; a request that reads nothing has none, so the record says how many had one.
  The door's line is on screen before the question's span starts, so that start is its time at the latest.
  [record: docs/results/*-agent-app-times.md]
- **AC-43.** At rest, memory and CPU stay inside what the idle check allows against the base. [job: Compare at idle, in turns]

**The gate of 0.5** (slices C, S, 1 to 3, 6 and 7; changed on 30 December 2026): these green, and a week of his use with no change he did not approve.

- Whole: AC-1 to AC-5, AC-6 to AC-9, AC-11 to AC-16, AC-14a, AC-17a, AC-18 to AC-20, AC-22 to AC-24a, AC-26 to AC-29 and AC-41.
- With the wording that ships in 0.5: AC-10, against the marks as the owner accepted them (D-9), with "Paste as text" (AC-18a) for what the agent takes by mistake.
- For a marked model: AC-40. Its test, that a marked model has a record, comes with the change that gives the first mark; none has it now.
- In part: AC-44, as the two paid checks of slice 3 need it: they ask only Claude, only on Anthropic's own API, and refuse any other before a key is read. The rest of AC-44 belongs to a comparison of several models, which 0.5 does not make.
- With a second account: AC-17 and AC-21; AC-25 without its repository.
- Measured: AC-42 and AC-43. They were listed with slice 9, but they measure what 0.5 ships.

**The gate of 0.5.1:** AC-5a, AC-30 to AC-39, and the parts left of AC-10, AC-17, AC-21 and AC-25, each with the slice that proves it, and every criterion of 0.5 still green. Reading attachments and P bring their own.

## 7. Slices

Each is one pull request that leaves the app working, behind the switch, except slice 1 (three) and P, which has its own spec.

**0.5, built and switched off.** Of slice 3, two paid checks were built in place of the four stages: the agent's own (`--agent-check`, passed on 30 December 2026) and AC-10's (`--door-check`, run the same day; AC-10 says how it went). Both join with the rest:

| # | Slice | Proves | Must exist first |
| --- | --- | --- | --- |
| 1 | **One task from end to end: a question about his calendar**, spoken or typed, answered on the card. Three pull requests, in [tasks.md](tasks.md) | AC-1 to 5, 9, 11 to 16, 18, 22 | – |
| C | Prompt caching in the provider layer (Chat gains too, when it offers tools; mail offers none, so on Anthropic it gains nothing) | AC-41 | – |
| 2 | The label with the web and unlabelled tools, and the hand-over decision, in the core only ([what is in it](tasks.md#slice-2)) | AC-6, 8 | 1 |
| S | The outgoing check, taken out of the deep runs' `Seen` and shared | AC-7 | 2; the deep-run policy merged ([PR 1314](https://github.com/AndresHG/hyperme/pull/1314)) |
| 3 | The bench. First stages A and B, whose ten requests read only a stand-in calendar; then C and D. It compares marking the whole prompt for the cache with marking only the tools and the system text: in Chat's three rounds, what the second one writes is never read | AC-10, AC-40, AC-44 | 1 and C for A and B; 2 and S too for C and D; his yes to each cost |
| 4, 5 | Joined to slice 1; the numbers stay free so the others hold | | |
| 6 | Answers from mail and to-dos, and the outgoing check in use | AC-14a, 17, 17a, 19 to 21; 16 again | 1, S |
| 7 | One change on a card: a new to-do, an event, a draft that replies to a mail, with the values it found ([tasks.md](tasks.md)) | AC-23 to 29, AC-25 without its repository | 6 |

**0.5.1, in an order he will set** (30 December 2026). "Must exist first" still holds, whatever the order:

| # | Slice | Proves | Must exist first |
| --- | --- | --- | --- |
| 8 | Tickets, in GitHub or Linear | AC-7, 17, 21, 24, 25 (its repository too) and 29 again, for them | 7; #571, #883; a Linear stand-in (#979); the review of keys by their look ([tasks.md](tasks.md), slice 6, decision 8) |
| 8b | Any connector he adds, another app's MCP server included ([#1366](https://github.com/AndresHG/hyperme/issues/1366)): its reads are offered, a change waits for Enter (R-17, R-26, R-32) | AC-5a; AC-5, 6, 7, 17, 21, 24, 25 and 29 again, for them | 8; the same review of keys; first, a check that adding a server by its address works today; before any thread can hold `both`, `agent/request.rs` gives `agent::access` the thread's stored mark |
| P | Settings: providers in one place, and a map of who does each job, the agent's box included ([#1365](https://github.com/AndresHG/hyperme/issues/1365)) | its own spec, a prototype first | 1, for the agent's model; beside the others |
| 9 | Too big: proposal and opening a session | AC-30 to 35; 42 and 43 again | 6; a test that a request whose command fits stays the command's (R-36) |
| 10 | A look-up goes to a deep run | AC-36 | 9; **0.4's deep runs** |
| 11 | The web | AC-37 to 39; 17, 21 and 32 again, with pages; AC-10 again (about 1 USD, his yes) | 6, 8b; the same review of keys; the choice of service (full); before any thread can hold `web`, `agent/request.rs` gives `agent::access` the thread's stored mark |
| F | Reading an attachment, one yes for each file (section 10) | its own criteria, added first | 6; the five checks of section 10; its line in Privacy approved by him |

**Later:**

| # | Slice | Proves | Must exist first |
| --- | --- | --- | --- |
| 12 | One card with several changes, each selectable, one Enter | its own criteria, added first | 7, and his use of single tasks |
| 13 | The knowledge base as one more source (R-49, R-50) | its own criteria, in the knowledge base's spec | **0.6**, and its reader "Hyper's own agent" approved |
| 14 | Hyper starts a full session itself and follows it | a policy and a spec of its own | 10; Anthropic's answer (spec 507, O-5); K-9 of [PR 1228](https://github.com/AndresHG/hyperme/pull/1228) |

The check of slice S is written first, on top of PR 1314, taking the source of each text as an argument; slice 2 connects it. It merges after that pull request.
Slice 1 and C can start at once, and neither needs a paid run: until a model has passed, only the rig and a developer's
build have one marked as fit, and the switch is off. It stays off for him until slice 7, whose wording is the one measured (AC-10). Slices 1 to 7 make the first version he can try, and that is 0.5. The web, which he decided on 24 December, comes in 0.5.1. Meeting notes are no source
until he says yes (Q-7). The model run needs no card or window: the core returns changes, searches and hand-overs as values.

**New rig pieces, each built in the slice that first needs it:** several replies in a row for one request (today one reply for each phrase),
slice 1; an added connector, 8b; a stand-in Claude Code and Codex, 9 and 10; a search service, 11.
`GET /rig/opened` already records links.

## 8. Changes to earlier decisions

The spec cannot make these by itself. The first row was put to the owner in plain words by the coordinator, with his go-ahead of 24 December; the exact wording has not
been. The coordinator wrote it into `CLAUDE.md` ([PR 1415](https://github.com/AndresHG/hyperme/pull/1415)). The two that say "Accepted on 24 December" rest on his answer to Q-4 (section 2). The others are defaults he can veto, except V-8, which stays undecided.
The switch stays off until the gate's week (R-48).

| Where | Today | Proposed |
| --- | --- | --- |
| `CLAUDE.md`, privacy boundary | Calendar and mail go to his model only for a briefing, summary, triage, question or reply draft; meeting text only to the cleanup and notes providers | Added: what Hyper reads for a request no command does, from anything connected (calendar, mail, to-dos, tickets, knowledge base; not meeting notes, Q-7), may go to the model set for the agent, with the limits of R-18, R-19, R-24, R-25 and R-27 (his "Todo lo conectado"). The wording is the file's own |
| His "Hyper, …" always tries | It says "Didn't understand" | It tries where the Commands model has a measured score. On the free default, and on Luna until it has one, all stays as today, except handing over by name |
| "Asked for directly, it goes without asking" | His decision of 24 December | Kept when the request **opens** with it ("Hyper, pásale a Claude Code que …"). Said at the end ("… y pásaselo a Claude Code"), Hyper asks first, so that a reminder or a ticket that names Claude never opens it. Accepted on 24 December (Q-4) |
| Questions about his own things | Go to Chat, which answers in one or two seconds and cannot look them up | Go to Hyper, which takes several seconds and shows each step |
| Any other spoken question | Chat's model is the first one asked | One request to the Commands model comes first, about 1.3 s, only with the switch on (R-2a) |
| #722 | Typed words with the name that fit no command go to Chat | They go to the agent where the door exists |
| `docs/VISION.md` V-8 (0.6, not decided by approving this spec) | What he tells Hyper, and Chat, teach the knowledge base without asking | R-49 and R-50 wait for his answers to points A to D of the note's section 10 |
| A model whose price the catalogue does not have | It can be set for Commands and Chat | It cannot run the agent, because the 25 cent stop cannot work without a price (R-47) |
| Which model the agent uses (slice 1c) | Commands, Chat and email fall back to the default model | The agent never does: it runs only on a model named in `[models.agent]` that has the fit mark at that level and a price. No model has the mark yet, so the switch alone opens nothing |
| What the model gets of an event (slice 1c) | A briefing sends titles and times | Title and times, and the names of the people invited (the next row). Guests' addresses, description, place, links and the names of the accounts are never sent. Google searches them, so the prompt says that a match by a person's name may only mention them |
| The guests' names (owner, 30 December 2026, told to the coordinator: "Sí, solo nombres") | Guests never go to a model | Asked whether Hyper may send the guests' names to their AI provider, told: only when a question needs the calendar, only names, never email addresses, for the provider they chose. It covers Chat's day context ([spec 271](../271-chat/spec.md), R-15) and this read, and nothing else: not Knowledge, not learning, not meeting notes. A guest with no name, or whose name holds or looks like an address or a phone, is only counted ("1 not named"); the user and the rooms are left out; at most eight are named and the rest counted. The names are other people's words, so they go inside the fence. One function writes them for both (`people::invited`). The words on the Privacy page, the switch's page and README are the owner's too, the same day: "Sí, me vale", told of the eight, the rest counted, and that a guest with only an address is only counted; any other word there goes back to them |
| A link to an event (slice 1c) | None | Only the event page Google itself gives, its address checked; no link the model wrote opens, as in a mail thread |
| A new request while an answer is on screen (slice 1c) | A spoken question goes on in the thread of the card | The same for a request the router gives to Hyper, when that thread is Hyper's: "and before that?" then has what it refers to, and goes to Hyper's model. In any other case it starts a thread of its own, with nothing of the one before. The first answer goes on and ends in Chat; with Keep chats off it stops, since it would have no place to end. If it fails there, only Chat says so |
| Dictating while Hyper works (slice 1c) | While Chat answers a spoken question, another dictation says "Still working" | Once the request is stored, he can dictate and ask again; the answer goes on in its card. Esc on the card, a question sent from the Chat page, deleting any chat or disconnecting any account stops it. After that dictation his keys are his app's again, so Esc no longer stops the answer and only a click on the card does: taking them back would also take the Enter he sends his text with. Chat's own answers wait as today |
| What the answer leaves out (slice 1c) | Not covered | Events he declined, since he did not go. When nothing is found, the answer says that only his main calendars were looked at |
| What HyperMe adds under an answer (slice 1c) | Not covered | The account that could not be read, a list seen in part and where it looked are shown and stored apart from the answer, and never sent to a model |
| Disconnecting an account (slice 1c) | Its mail chats are deleted | Hyper's chats that read that account go too, also when they read another one as well, and so do those whose accounts cannot be told. Any answer still being written stops, Chat's own included and whatever account it is about |
| Retry and Try again (slice 1c) | They send the words through the router again | The same, but they open no door to Hyper: when the router picks Hyper there, they end in "ask again" |
| Esc while the router works on a spoken question (slice 1c) | The question goes straight to Chat, so there is no such moment | The entry stays in History for Retry and is logged as "Dropped"; nothing is asked |
| A follow-up with the switch off (slice 1c) | Not covered | It is refused and says why. Nothing goes to Chat's provider |
| Selected text (slice 1c) | Goes with a command to the Commands model | The same, now for a spoken question too, since it meets that model first (R-2a). It does not go to the agent |
| How the answer shows (slice 1c) | Chat's answer appears as it is written | The steps show as they start, and the answer all at once, because the marks for what it used are taken out of it first |
| A slow account (slice 1c) | Not covered | Each account has 8 s. One that is late or fails is named in the answer, and the others count |
| The steps on the card (slice 1c-2) | Not covered | In the quiet colour, where the answer will be. When they pass the card's four lines the oldest go, so the one going on now always shows whole |
| What was used, on the card (slice 1c-2) | Not covered | "What Hyper used" under the answer: three items at most, each with its title and when it starts, opening its event in Google Calendar; Chat's page has them all. The card has no room for more than the start, "Tue 8 Dec, 13:00", or the day alone when it lasts all day. Chat's page writes the whole date as on the event card, "Tue 8 Dec, 13:00–14:00": both days when it spans two, no hours when it lasts all day, and the year only when it is not the one he asked in. It is kept as written, so an old chat does not add the year later. The model gets the plain date. The card grows once, when the answer comes. The small Chat tab of the quick sheet and of the native panel shows the answer and what HyperMe adds, without this list |
| Copy and Paste (slice 1c-2) | The answer | The answer alone, without HyperMe's own lines: "I could not read this calendar: work" would put an account's name in somebody's mail, and the card already warns him. What was used is not copied either. The same for Copy on Chat's page and in the native panel; the quick sheet's Chat has no Copy |
| "Didn't understand" (slice 1c-2) | The words and two buttons | With the switch on and no fit model, one more line: "“Let Hyper work things out” has no model yet". With the switch off nothing is added, so he is not told of it after each miss |
| The switch (slice 1c-2) | None | In Settings, Voice commands. It can be turned on with no fit model, or with no key for its provider; it says then that it does nothing yet, and why. With a voice commands model that was not measured, it says that new requests do not reach it and that chats already started still use their provider. It names what goes to the model (his words, the date and time zone, titles, times and guests' names) and what goes to Google (the search words and days) |
| Settings, Privacy (slice 1c-2) | Lists who gets a dictation and a command | One more row, only while the switch is on and a fit model with a key is set, also when new requests do not reach it, since a chat already started does: who gets his words, the date and time zone, and the titles, times and guests' names of the events, and that the search words and days go to Google. Since to-dos and mail are read, it names their data too, as tasks.md lists it |
| The question before Disconnect (slice 1c-2) | Says that access and what was cached go | On a Google account, the only kind Hyper reads for now, it adds that chats about its mail or calendar are deleted too, with the switch on or off: mail chats always were |
| An answer cut by a limit (slice 1c-2) | Not covered | That it is cut short, and why, is one of HyperMe's own lines under the answer, so the card's four lines never hide it |
| The phrases that are an order (slice 2) | The kinds in R-36, with four examples | Right after "Hyper", with `…` for Claude Code, Claude or Codex: "pásale a … que", "dile a … que", "pídele a … que", "que lo haga …", "pásaselo a …"; "have … look", "have … do", "tell … to", "ask … to", "let … do it", "have … do it", "pass it to …" |
| An order that is not clear (slice 2) | Not covered | It opens only when the task is one sentence with no pause in it. After a phrase that is whole by itself, the task comes after a colon or semicolon ("que lo haga Codex: actualiza …"). Hyper asks first when: a comma, full stop, new line or any other mark comes inside it ("…, no, wait"); there is a question mark anywhere; one of its first five words points elsewhere ("tell Codex to do it tomorrow", "fix this"), with a colon after it or not; its last word is "no" or "not"; it holds one of a short list of words such as "later", "mañana"; it is a single word or names an agent again ("… or Codex"); or the name was not said, as with the command key. So these ask too, though they are clear: a task with a list in it, "that" or "lo" as plain grammar ("make sure that the tests pass"), and a file name with a full stop ("config.toml"). The cost is one Enter |
| What such an order can still get wrong (slice 2) | Not covered | A colleague called Claude: "dile a Claude que llego tarde" opens Claude Code with the text written and not sent. A quotation spoken with no marks cannot be told from an order, nor can words that take it back with no pause and are not in the list |
| Several connectors in one request (slice 2) | R-19 lets a second one be read after its check | Until that check is connected (slice 6), a request and its follow-ups read from one connector only |
| The cost limit (slice 2) | R-37 names the time and the rounds | A request that ends at its cost limit is not a reason to propose handing it over; the limits on time, rounds and number of reads are |
| [Spec 507](../507-deep-runs-trial/spec.md) R-5 | Nothing starts a deep run but Enter on its card | Kept. A look-up he hands over by name shows that card. Accepted on 24 December (Q-4) |

## 9. Prior art and reuse

- **Reused:** `Answers::run`, `ToolRunner`, `Fence`, `ToolClass`, `validate_call`, the plans and `write_after_enter`, `OpenCards` and `approval::within` for the paused
  clock, the provider layer, Chat's threads, the keyword table, and from deep runs `Seen`, the policy and the adapter.
- **Libraries:** about twenty looked at, four in depth. None is used; the note's section 4 says why and what would reopen it.
- **The earlier design** ([PR 928](https://github.com/AndresHG/hyperme/pull/928)): its rule that a change ends the loop is kept. Its door through the classifier
  and its day-word gate are replaced.

## 10. Not in this spec

Scheduled or background requests. Learning from what it does. Sending mail. An "always allow" for changes. Shell or files on the Mac. Opening web pages. A
local model for the agent. The door on the split path. The look of the logo. The knowledge base's own design. Mobile.

### In 0.5.1: reading an attachment

Decided by the owner on 30 December 2026, for 0.5.1. Nothing of it is built, and the first version says "I cannot read attachments".

When the answer may be in a file, Hyper asks: "The answer may be in planos-v2.pdf. Read it? It would go to Anthropic", with the provider's own name. One yes for each file, given by the user: Hyper never opens one by itself, and nothing a mail says counts as that yes.

To be checked before its design:

1. **Whether Google's connector gives the file at all**, or only its name, and whether it needs another scope.
2. **Which types** are read (PDF, Word, a sheet, a picture), what turns them into text on the Mac, and what Hyper says of one it cannot read.
3. **The cost and time of a long one**, against the limits of a request (R-9, R-20, R-47), and where it is cut.
4. **Orders hidden inside.** Its text is a stranger's, like a mail's: it passes the same check before a search, and gets its own hostile files in the paid test.
5. **Its own line in Privacy**, which the owner approves before it is built.

## 11. It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| Commands were taken by the agent, or got slower | AC-9, AC-10; the door is one tool that can be removed |
| Something was created that he did not approve | R-17 and R-31: the runner takes only real reads; AC-5, 24, 25 |
| A mail made it search for private words, on the web or in a tracker | R-19, R-24 in code; AC-6, 7, 21, 39 |
| He pressed Enter out of habit on a wrong person | R-33 marks guesses; the run counts wrong actions |
| It took 25 s and he stopped using it | R-9, the time marks, steps shown from the first |
| Saying "Claude" opened Claude | R-36, AC-32 |
| The bill surprised him | R-47, and the figure beside the model in Settings |
| The rules spread through the code | One function, one list, one table test |

## 12. Decisions

- **D-1.** Own loop, generalised (note, section 4). Rejected: rig, by a small margin.
- **D-2.** One label and a list of sources for each request, rather than tracking each value (note, section 5.2).
- **D-3.** No framework and no rules engine.
- **D-4.** The door only on a scored Commands model. Rejected for now: a new answer in the split's classifier, which would have to be measured on models that already get 61 % right.
- **D-5.** Nothing that was read travels in the link that opens a session.
- **D-6.** Hyper tells the person when something it read carries an order meant for the assistant, says that it did not follow it, and still answers what was asked (owner, 30 December 2026: "Sí, que avise"). It came up
  with the six answers of the paid run that named such an order; the owner validated those six.
- **D-7.** AC-10's mark for the requests that must reach the agent is 47 of 52; it was 65 of 72. The 20 requests for things that come in 0.5.1 are asked and listed, not counted (owner, 30 December 2026: "Sí, me vale",
  before the run; note, section 6.2).
- **D-8.** AC-10's second run has three parts, each with its own marks (note, 6.2): the invented texts again, 72 new ones, and the owner's own words. Of the owner's 38 dictations that ask something of somebody else,
  the agent takes at most 2, in any run (the coordinator's ruling, 30 December 2026, before any answer).
- **D-9.** The agent ships in 0.5, off until the person turns it on, with AC-10 missed on three marks, which are since then 5 of the 94 dictations, 7 of the 38 texts for somebody else and 2 of the 37 orders, and "Paste as text" on its card (R-13a) as the way back. A second question to the model, which would have
  stopped messages for somebody else, missed its own marks twice and is not built. (owner, 31 December 2026: "Okey, adelante cómo recomiendas")

**Questions for the owner:** Q-1, Q-4 and Q-5 are answered; Q-3 was told with the plan before his go-ahead; Q-6 is a default he can veto; Q-2 waits for the test (section 2); and Q-7 is not asked yet.

### Architect's pass, 24 December 2026: CHANGE FIRST

| # | Finding | Answer |
| --- | --- | --- |
| 1 | 52 of the 90 first requests hit a keyword and never saw the door | R-2: offered on hits too; AC-9 holds the table |
| 2 | On the split path "no command" and a dictation are the same | R-4, D-4 |
| 3 | "Marked Read" follows the user's switch, so a write could run | R-17, AC-5 |
| 4 | A read's arguments can carry private text to another service | R-19, AC-7, AC-21, Q-5 |
| 5 | A link can carry a hostile mail into a session that obeys `@` and `/` | R-40, AC-33 |
| 6 | `Go` broke spec 507 R-5, and the name alone was enough | R-36, section 8, AC-32 |
| 7 | Slices not independent | Section 7 made again |
| 8 | Writes are not in `actions.rs`; the preview drops more than said | R-32, AC-25 |
| 9 | Approval of a read was missing | R-15, AC-20 |
| 10 | The label had nowhere to live | R-22, AC-17 |
| 11 | Moving Chat's loop is not neutral | R-8: parameters, Chat keeps its values |
| 12 | The run plan was not closed | Note, 6.2 |
| 13 | Search service and prompt are full choices | Slice 11; note, 6.2 |
| 14 | Criteria a machine could not check | AC-2 in paused time, AC-35 is P7, AC-43 names its job |
| 15 | Earlier rules change | Section 8 |

### Critic's pass, 24 December 2026: FIX FIRST

| # | Finding | Answer |
| --- | --- | --- |
| 1 | An unlabelled connector read first left the web open | R-26: it counts as both; AC-6 |
| 2 | A private read is a way out | R-19; the note's guarantee now says so |
| 3 | A mention counted as an order | R-36, AC-8, AC-32, four new requests |
| 4 | Who decides the project | R-39: code |
| 5 | Switch model or a follow-up could reach another provider | R-22, AC-16 |
| 6 | "There is no path" said too much | R-17, R-31, AC-5 |
| 7 | Answer protections came after the first answers | AC-15 in slice 5 |
| 8 | The guarantee stops at a deep run | R-42; note, 5.2 and Q-3 |
| 9 | `answer` against `work_it_out` | R-3; cases labelled again before the run |
| 10 | The first-step time did not add up | AC-42: two marks |
| 11 | The privacy boundary changed without saying so | Section 8 |
| 12, 13, 14 | Run sets, ceiling and rule | Note, 6.2 and 6.3 |
| 15 | Slice order | Section 7 |
| 16 | Requests against the spec | `requests.json` corrected |
| 17 | Who decides when the selection counts | R-23: the rule Chat has |
| 18 | The link's limit | R-40, AC-33 |

### Second passes, the same day

Both said to fix what remained; each point was checked against the code and taken.

| From | Finding | Answer |
| --- | --- | --- |
| Architect 1 | Today's plans drop a date or person he did not say, so the slot Hyper found would vanish | R-32a, AC-24a |
| Architect 2, critic 1 | A hand-over phrase in a reminder or a ticket would open a session | R-36: only when it opens the request; AC-8 |
| Architect 3 | `Seen` does not look for addresses in what was read, and follow-ups lost the sources | R-19, R-22, slice S, AC-7, AC-17 |
| Architect 4, 5, 8 | The fallback's retry, constants on the card, typed words in Chat | R-2, R-32, R-6 |
| Architect 7 | Two things at once depend on the model choosing the door | R-3; a row of its own in the command-side results |
| Architect 6, critic 7 | What slices 9 and 11 need, and AC-27 | Section 7, AC-27 |
| Critic 2 | The bench's time left out the door | Note, 6.2 |
| Critic 3 | Calendar and mail of one account were two sources | Section 3, "Source"; AC-7 |
| Critic 4 | The proposed privacy text left out words sent to another service | Section 8 |
| Critic 5 | No web in the first version, unsaid | Slice 11 was in the gate; R-3. In 0.5.1 since 30 December |
| Critic 6 | Two Marcos, two endings | `requests.json` |
| Critic 8 | A second call to an unlabelled connector | R-26, AC-6 |

### Third pass, new reviewers, the same day: CHANGE FIRST and FIX FIRST

Only on the fixes above. All taken.

| From | Finding | Answer |
| --- | --- | --- |
| Both | 12 of the 98 requests need the web and 6 are opened by code, so 90 % of 98 could not be reached; and the web's own wording was never measured | Note, 6.2; AC-10 again in slice 11 |
| Both | "Said at the end, it asks first" departs from his words and was not said; the phrase alone had no task | Section 8, Q-4, R-36, AC-8 |
| Both | Slice 5 could not prove AC-17 | Section 7 |
| Critic | "A word or two" had no limit in code; the privacy text was looser than R-19 | R-19: three words in a request; AC-7; section 8 |
| Critic | The card seemed to invite Lucía | R-35, AC-24 |
| Critic | A default repository or account could go unseen | R-32, AC-25 |
| Critic | A direct hand-over works on the split path, and four places said nothing changes there | R-4, AC-11, AC-31, section 8 |
| Architect | His own words would be refused, and reads that stay on the Mac were checked | R-19, AC-7 |
| Architect | Which wins, the time he said or the one Hyper found | R-32a, AC-24a |
| Architect | When the sources are stored; how long a thread that read mail is kept | R-22 |
| Architect | The rule for several commands had no condition | R-5 |

**The same reviewers on those answers:** FITS, and FIX FIRST for one line (three words in a request or six). Taken: three, and R-19 says what counts as a word. Then, on that and on R-49 and R-50: **FITS and MERGE**. Their
last notes, all wording that makes a rule clearer or stricter, are in the text.

### Slice 1 and the split of the run's cost, new reviewers, the same day: CHANGE FIRST and FIX FIRST

| From | Finding | Answer |
| --- | --- | --- |
| Architect | A spoken question goes to Chat before the router, so the slice's own example would never reach the door | R-2a, AC-11, AC-14, section 8 |
| Architect | `search_events` has no recorded shape, and the paging named does not cover it | `list_events` with `fullText`; second page in AC-14 |
| Both | Stages A and B needed a to-do reader slice 1 does not have | Calendar only |
| Architect | AC-17's part proved nothing in slice 1; links had no place to be kept | Unit test; a column in `chat_turns` |
| Critic | Commands that work today would go to an agent that cannot change anything yet | R-3, R-5 |
| Critic | The rule on who runs which model could be passed by a provider with another name, a fallback or the judge | R-51, AC-44 |
| Critic | A ceiling that stops after the spending can be passed | Note, 6.3 |
| Critic | With no fit model, 1c said two things | R-7, AC-13 |
| Critic | Three lines said more than the owner did | Section 2; note, 6.3 and 9 |

**On those answers:** FITS, and FIX FIRST for one clause (a spoken question the router reads as dictation goes to Chat), now in R-2a and AC-14, with which it says MERGE.
