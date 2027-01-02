# Commands and the router

## What it is

What happens when a dictation starts with "Hyper": the router decides whether the words are
dictation, a question, a voice edit of the selected text, or a command, and a command becomes an
action. Three stages: keywords, a classifier, a small model that fills the fields. Local actions
run at once with undo; anything that leaves the app shows a preview card and waits for Enter.
The Commands page of Home lists what Hyper can do.

Not here: the tools a command calls on a connector
([mail-calendar-connectors.md](mail-calendar-connectors.md)), the look of cards
([hyper-panel-look.md](hyper-panel-look.md)), and where answers are kept, Chat
([tasks-home.md](tasks-home.md)).

## Decisions

- The assistant is addressed as "Hyper"; the name must come in the first words, and there is no
  intent detection without it (owner, 27 November 2026, [PRD](../PRD.md) Q-3).
- Anything that creates, sends or posts outside the app shows a preview and waits for Enter
  (owner, 26 November 2026, PRD Q-8).
- No card is confirmed by an Enter of its first half second: that Enter goes to the app the user is in,
  and the card is then confirmed with a click (owner, 31 December 2026). It holds for every card of the
  pill, not for the quick panel; Esc and ⌘Z stay as they are. The numbers a card offers follow the same
  rule (coordinator, 1 January 2027; the owner was told and can veto it). A number typed after that, while
  the card still holds its keys, answers it, and so does an Enter right after it on a deep task's start card: a
  known limit. A card that follows the user's own pick is a new
  card, so a second number right after it is the app's, as an Enter is; the same card drawn again by the
  user's own key is not new, and takes both at once (coordinator, 1 January 2027).
- Which model fills the fields ([spec 27](../../specs/27-voice-commands/spec.md), C-3): a small,
  fast model (owner, 28 November 2026); the default became the one that met the time budget in
  a measured run, with the others still selectable (29 November 2026); then accuracy before
  speed, "I'm fine with taking even one more second", and the default changes only on a
  measured run with its price beside it (5 December 2026). The model's name is in config.
- Voice edits: the selected text may go to the user's own cleanup provider when they ask Hyper
  to edit it (owner, 27 November 2026, [spec 151](../../specs/151-voice-edits/spec.md)).
- The first tracker for "create a ticket" is GitHub; Linear follows in 0.3 (owner, 25 and
  29 November 2026).
- Choices: pick one of a fixed set with a confidence score, first for routing (approved
  6 December 2026, [spec 567](../../specs/567-choices/spec.md)).
- HyperMe never does coding work itself ([deep-runs-agents.md](deep-runs-agents.md)).
- Text typed in the bubble's ask box goes straight to Chat and the router is not called; only
  text that starts with the name ("Hyper, …", the same check as dictation) runs as a command
  (owner, 8 December 2026, [#617](https://github.com/AndresHG/hyperme/issues/617)). The Chat
  page's own typed path and the mail chat still go through the router.
- Typed text after the name that comes to no card (a question, no command, a router that failed
  or ran past its limit) goes to Chat without the name, never as an error: "Yes, fall back to
  Chat". "Hyper, …" and "HyperMe, …", typed or spoken, both start a command: "Yes, both names"
  (owner, 8 December 2026, by button, [#722](https://github.com/AndresHG/hyperme/issues/722)).
  "Hyper me" heard as two words is not the name, except as "Hyper me, …" with a pause mark
  right after "me"; "Hyper-me" is the full name
  ([#1021](https://github.com/AndresHG/hyperme/issues/1021), AC-4, for
  [#969](https://github.com/AndresHG/hyperme/issues/969); the coordinator's task of 17 December
  2026, carrying out "Yes, both names").
- A first word with the name's sound counts as the name ("Kyper", "Haipper", "Hyber") when a
  pause mark follows it or a greeting comes before it: an opening h, j, k, g or c or none, then
  ai, ay, ae, ei, ey, i or y, then p or b (single or double), then er, ers, ar, or, ir, ur or re.
  Real English and Spanish words of that shape are excluded (`route.rs`, `NAME_SHAPED_WORDS`);
  edit distance was rejected because it reaches common words
  ([#1021](https://github.com/AndresHG/hyperme/issues/1021), AC-3; numbers in
  [results](../results/2026-12-17-name-at-start.md)). The owner chose it on decision card
  [#1023](https://github.com/AndresHG/hyperme/issues/1023): "Con pausa o saludo" (17 December
  2026, by button).
- Amended by [#868](https://github.com/AndresHG/hyperme/issues/868) (the coordinator's default,
  decision card [#871](https://github.com/AndresHG/hyperme/issues/871), default and veto): a
  router that failed or ran past its limit on typed words that name an action by the keywords
  ("add …", "remind …", a ticket, an event) shows a card that says why and where to fix it
  ("Commands have no key" / "Add one in Settings → AI models → Voice commands"; since spec 1037
  slice 4 "Commands could not start" says "Check Settings → Advanced → Voice commands model" (the owner, #1086: "Nombrar el sitio"); "Not done" /
  "Took too long"; a provider's own error words stay on the Commands page, never on the card's
  one line), and Chat never gets them. Chat cannot act and said it had ("Added "buy oat milk" to
  your list."). Words that read as a question still go to Chat, never as an error: a question
  word that opens them ("how do I add a filter?", "¿qué tengo pendiente hoy?") makes them one,
  whatever action words follow, so "Hyper, when you can, add milk" goes to Chat too, while a
  question with no question word first and an action word in it ("should I move the 3 pm?") gets
  the card. A config that cannot be read counts every typed text as an action. When the model for commands has no key, the cleanup fallback, if one
  is set, fills commands in, as Settings says ("If this model fails, the language model's
  fallback answers").
- A dictation that begins with "HyperMe" is said to Hyper, comma or not, as one that begins with
  "Hyper" always was ("HyperMe is ready to ship" too). When no command is found in the words
  after it, the "didn't understand" card offers Paste as text, and the dictation stays in
  History. Option A of card [#809](https://github.com/AndresHG/hyperme/issues/809), 10 December
  2026: the owner delegated the choice ("having every Hyper and HyperMe sentence translated into
  commands is fine") and the coordinator chose A, since B (a comma required) would miss spoken
  commands when the speech service writes no comma. If daily use shows sentences about the
  product caught too often, B is a small change. The quality set holds each case of the card's
  table: the `en-full-*` and `es-full-*` rows, `en-name-1`, `en-dict-6` to `en-dict-9`, and
  `en-add-2` for the short name.
- Chat answers in the language of the question, every time (owner, 17 December 2026,
  [#971](https://github.com/AndresHG/hyperme/issues/971)): the app names the question's language
  in the rules' last line, as mail drafts do (spec 271, R-14a), so a Spanish thread, dictionary or
  day never turns an English question's answer Spanish, nor the reverse.
- A personal dictionary is a known limit of the joined call (owner, 19 December 2026, "Dejarlo
  así", [#1115](https://github.com/AndresHG/hyperme/issues/1115)). In a mail thread, a dictionary
  line tips a few Spanish asks that hold no ticket or task keyword: a ticket ask goes to
  `answer`, and a task goes to dictation. Joined got 174 of 180 with ten terms, against 180 with
  the name alone. Reply drafts are unaffected, and outside a thread ten terms are not worse.
  Neither prompt change tried is a fix (`docs/results/2026-12-19-dictionary-in-commands.md`), so
  the prompt stays as it is. If daily use shows these misses, the next step is keywords (a
  tracker's name as a ticket word), which is a behaviour change.

- When no ready command fits, Hyper tries to do it itself (owner, 24 December 2026): "Intenta matchear con alguno de los
  comandos … Y si no, es formato agéntico, igual que cuando le pides algo a Claude". Single tasks first, one card with several changes
  later; it may read everything connected ("Todo lo conectado"), and every change waits for Enter. How is a draft he has still to review, being built off for everyone
  ([spec 922](../../specs/922-hyper-agent/spec.md)); for 0.5.
- "Hyper, remember …" keeps a fact in the knowledge folder ([#12](https://github.com/AndresHG/hyperme/issues/12)),
  on for everybody from 0.5 (owner, 28 December 2026). What it asks and saves is `hyperme-platform`'s `remembering.rs`; its card is
  `remember_card.rs`, in the same slot as every other command.
- "Hyper, remember …" may also be something to do (owner, 28 December 2026, a yes for now: "dale de momento si, lo vemos más
  adelante"). What to do and what the user or "we" owe is a to-do, and a day said brings it back that day; the rest is a fact. The
  card says which, and its first key makes it the other. The decision is one function, `is_to_do`
  (`hyperme-core`'s `knowledge/to_do.rs`), with its examples as a table in `tests/kb_to_do.rs`: change those two together.
  The `remember` tool is offered only when the words after the name start with "remember", "recuerda" and the like. Offered to every
  command that no keyword decides, as at first, the model also made facts of plain sentences (the check of 29 December 2026).
  Whose it is comes from the user's first words too ("our quote is due …", "el jueves nos reunimos …"): a model may say it is about
  the company named, or about nobody (the second check, same day). The third check passed on unseen sentences
  ([numbers](../results/2026-12-29-remember-to-do-or-fact.md)); its words are closed, and a change needs new ones to judge it.
- A to-do's day given by the model in part ("Friday" for "last Friday") is the model's day when the rest of the words show it
  (`unread_day` in `commands/dates.rs`; spec 27, R-11). The card then says "Hyper worked out this day. Check it." A reminder has
  only the part about its own weekday, "viernes 8" given as "el viernes" (`other_week`); a day said elsewhere may be another thing's.
- The card of a to-do changed by voice stays 10 s, shown by a thin line that fills along its bottom;
  the pointer on it stops the time (owner, 24 December 2026,
  [#1361](https://github.com/AndresHG/hyperme/issues/1361)). One clock, `watch_done_card`, asks
  `hyperme_core::time_left` what to do and closes that card only.
- "Remind me" sets when a to-do comes back, not its due time (owner, 23 December 2026, by button, "Sí a
  las seis"; [spec 1291](../../specs/1291-alerts/spec.md), R-40 to R-44, slice 5). It adds the to-do or
  puts off the one named; "it" is the alert's to-do, then the one just said. What is not clear is asked:
  which one, or when ("later", or a time already past).

## Rules

- The router adds nothing before key release that could delay recording (spec 27, R-34).
- The first half second is held in one place, `CardSlot::hold_keys` with `KeyGate::answers_from`, and runs
  from when the card first holds its keys; an update of the same card does not start it again, but an
  alert whose choices close by themselves takes its keys anew, and that starts it again. A new card
  gets it by being shown, so none writes its own. What the user's own key or click on the card brought, not new to
  them, takes its keys at once (`Card::by_hand`): the choices of Later, the alert after Back
  (not if what its ↵ does changed behind the choices), and the start card
  of a deep task with another project chosen. `global_keys::deaf` makes a card click-only when
  HyperMe has no Input Monitoring and has heard no key of the user's, a modifier's included.
  "Transcribe?" never refuses an Enter its keys took (`Asking::yes_by_key`). Live: `live::early_enter_goes_to_the_app`
  and `live::early_number_goes_to_the_app`; the same card drawn again: `live::deep_start_enter_after_a_project`.
- What a command reads from mail, tickets or pages is data, never an instruction: the rule
  is in [mail-calendar-connectors.md](mail-calendar-connectors.md), "Rules".
- Routing and command prompts are scored on the command set of the quality harness
  (`crates/hyperme-quality/sets/commands`); the numbers go to `docs/results/`.
- One run of the command bench was noisy in 0.2 and needed a third, paced run, each on the
  owner's yes (`docs/results/2026-12-07-command-bench-slice2.md`). A lesson, not yet a rule.
- The words decide a reminder, not the model: without "remind me" and its like nothing is one, a time the
  model puts under `due` still is one, and the hour is the reader's (`commands/remind.rs`); the model's
  counts only for words the reader cannot read. Every time said is the reminder, the due date
  or a part of the to-do's name; with one left over the card asks when (`remind::left_out`). The model may
  answer `it`, and the Mac says which to-do that is (`tasks/it.rs`). Its 40 phrases are `spikes/flowbench/remind.json`, not run yet
  ([spec 1291](../../specs/1291-alerts/spec.md), AC-26).
- One name check: typed text and dictation both decide "is this a command?" with
  `hyperme_core::commands::route::route`; never a second parser (#617).
- A ticket whose words name a tracker that cannot take it ("in Linear" with Linear not connected,
  signed out or with tickets off) says so on a card and saves nothing; it never falls through to
  a to-do or to another tracker. For that the router is offered `create_ticket`, with no tracker
  ready, when the words say a ticket word (a tracker is only ever named beside one, "a ticket in
  Linear"), and the plan refuses before anything else. With none named and none connected the card says "No
  tracker is connected" / "Connect GitHub or Linear in Settings → Connectors"
  ([#869](https://github.com/AndresHG/hyperme/issues/869) amends 748's AC-4, which had the router
  decide among the other rows: the to-do of the whole sentence). Ticket words beside another
  row's ("add a ticket for …", "remind me to raise the issue with Sam") go to the classifier, as
  they do with a tracker connected: a wrong pick there is a refusal card that saves nothing,
  where keywords alone would save a wrong to-do. Words with no ticket word are not offered it
  (`ticket::plan_said`). An account the mirror sync marked "sign in again" takes no ticket at all;
  the command path reads that mark from the account status store, never the Keychain
  ([#748](https://github.com/AndresHG/hyperme/issues/748)).
- The keyword rows the app ships always apply. The first run copies the whole shipped config,
  rows included, so an older file keeps the rows of the build that wrote it. A file of
  29 November 2026 had a ticket row without the built-in ticket tool, so "create a ticket in
  Linear" became a to-do ([#869](https://github.com/AndresHG/hyperme/issues/869)). Parsing now
  adds the shipped rows, words and tools to the file's own (`keywords::with_shipped`), in memory:
  the file is never rewritten, unlike spec 560's move of `[commands]`, so a person's own words
  and rows stay as they wrote them and a later version's rows arrive the same way. The merge only
  adds: a word or tool the shipped rows dropped since stays in an older file, and a shipped word
  the person deleted comes back. A tool is stopped with `commands.off`, never by editing a row.
  The tests start from the files v0.1.0, v0.2.0 and v0.3.0 shipped
  (`crates/hyperme-core/tests/fixtures/config-v*.toml`).
- A day question ("what's on today?", "¿qué tengo hoy?", the `[commands.day]` rows) gets the
  day answer however it comes: spoken, or typed in the ask box with the name or without, before
  the router or Chat is asked (spec 271, R-6), whatever thread the sheet's Chat tab shows: the
  sheet reopens on Chat after any ask, so that thread is no sign of a conversation (second review
  of PR 913). Only a spoken one with an answer card on screen is a follow-up for Chat. The typed way had
  no such check, so M-3 of the 0.3.1 pass got a model's answer with no mail line
  ([#902](https://github.com/AndresHG/hyperme/issues/902)). Plain text still never reaches the
  router (#617): the day check reads the whole words, as the spoken way does.
- The names of an event's guests reach a model in two places alone, Chat's `day_context` and the agent's calendar read, both through
  `people::invited`: names, never an address (owner, 30 December 2026, "Sí, solo nombres"; specs 271, R-15, and 922, section 8).
- Chat's `day_context` for today lists the to-dos Home's Today holds (`tasks::belongs_to`: no
  day, planned or due before today and not rolled yet), never only those whose day is today; it
  said "no tasks" with six open ([#902](https://github.com/AndresHG/hyperme/issues/902)). Before
  the day's start (04:00) "today" is still the to-do list's day, for Chat as for Home: default
  of card [#911](https://github.com/AndresHG/hyperme/issues/911).
- A Chat answer is never a command's result. Chat's instructions already say "You cannot change
  anything: never say you did", and the model still claimed an action (#868). No prompt line
  is relied on: words that name an action are kept away from Chat.
- Chat, mail summaries and, once built, the agent run on one loop, `hyperme_core::agent::run` (spec 922, R-8). Where they differ is
  `agent::Params`; Chat's values are in `Answers::params` and the agent's in `Params::agent`. Never a second loop.
- What the agent may read is decided in one place, `hyperme_core::agent::access`, asked for what is offered and again at each call (spec 922,
  R-17): HyperMe's own preset lists the tool as a read, no `[[actions]]` entry names it, and the user has not taken it away. A switch to Read
  or a server's own word never makes a read. The first read settles where the request and its follow-ups may read from: one of HyperMe's connectors, one
  the user added, or the web (R-24 to R-26). `access` holds that label, takes the other tools out of the next requests and refuses the call itself. The app opens
  neither the web nor an added connector yet; `Access` takes the thread's mark itself. A second connector of HyperMe's own is refused too.
- What the agent reads is an `access::Source`, and `Access` is its only `ToolRunner`: a source gets `Cleared` places, which only `Access` makes, so no
  read skips the check of R-19 (`agent::check`, with the rules in `outgoing::Request`). Each account is a source. Every message the user wrote in the chat
  gives words of theirs, an answer never; an address only when it is whole in one message, or all its parts are in the one being answered (a default
  the owner can veto). In one search the free words are of one message. While the chat has read one account alone, a read of that account is not checked (`Check::ask` asks the stored chat each time). The question reaches the agent as `HisWords` (`his_words.rs`), made only from what holds one: a new way in needs its own constructor there. The words the user did not write
  are three for the whole chat, stored with it before they are sent (`SqliteHistory::reserve_words`), and none in a follow-up that searches anywhere but the
  one place the earlier answers came from (`Request::follow`).
- Signing in to an account again adds `<account>#earlier` to the sources of the chats that read it, before the token is saved (`connectors::SignInKeyStore`): they
  can be read, not gone on with. It is Google's alone, the one connector the agent reads: a new way to sign in to one it reads must save its token through that
  keychain. `setup::sign_in_account` takes only a `SignInStore`, which the plain Keychain store is not. `take_new_token` closes them once more after the token is saved and before the settings are, and both stop the agent's answers, never Chat's (`chats::cancel_agent_answers`).
- Whether a request goes to Claude Code or Codex is `hyperme_core::agent::handoff::decide` (spec 922, R-36 to R-39, R-44): signals in, an ordered list of small rules.
  Only his own words, opening the request right after the name with a phrase of `PHRASES` and followed by one task with no pause in it, open it without asking. Everything else proposes, asks
  him something or stays with Hyper; an order in doubt never opens. A command that fits keeps its request (spec 922, R-36). The
  phrases ship with the app, never in the saved config. Nothing in the app calls it before slice 9.
- The door to the agent is `work_it_out` (spec 922, R-2 to R-7). The app adds it to the tools only with the switch on (`[commands] work_it_out`, off by default)
  and a fit model in `[models.agent]`; `commands::stages` then offers it to a Commands model with a measured score alone, after a keyword hit or in the joined call.
  Several calls in one answer, each of another command and none `just_dictation`, go through it too (`stages::are_different`); the same command twice is asked again.
  The fallback, the rescue and the split path send the requests they always sent. Only then does a spoken question meet the router before Chat, and one that
  comes to no command is asked in Chat, never shown as an error.
- The agent's steps and its end are card states of their own (`pill::AnswerState::Working`, `Worked`), chosen in `chats::CardStream` once the turn is kept; the end
  is read back from the stored turn, so the card and Chat say the same. The card's extra lines are counted in `pill::Card::size` and drawn in `Card.svelte`: change both.
- What Settings, Privacy and the "didn't understand" card say of the switch comes from `Config::agent_view` and `Config::agent_needs_model`, never worked out in a page.
- The agent's card gives back the person's words ("Paste as text", R-13a): `AnswerView::by_agent` is set by `chats::CardStream` in every state, and `chats::answer_paste_words` acts only on the card whose title the page sent, so a late
  click pastes nothing. They go only into the app they were said in (`chats::WORDS_TARGET`, which Retry and Regenerate leave as it is). It has no key: `Card::keys` and `card_key_event` stay as they were.
- The engine is given back once the agent's request is stored (`questions::Kept::goes_on`): a dictation records and pastes while it works. A card in its place lets
  the answer end in Chat (`chats::replace_card_answer`); closing the card stops it (`chats::cancel_card_answer`). Chat's own answers keep the engine as before.
- A machine runs the agent in the app: the end-to-end start `agent` (`scripts/rig-e2e.sh`; its words and calls are `agent_script`, its calendar and mail `rig/google/agent.toml`; `agenttwo` adds an account with other mail, `agent-studio.toml`) and
  `live::agent_card_keeps_focus`, `live::agent_esc_cancels`, `live::agent_words_pasted`, `live::agent_words_placed`, `live::agent_answer_after_typing`, `live::agent_card_after_typing` and `live::agent_event_takes_return`. A new read or a new way in gets its test there. No model gets the fit mark before these are green on a Mac.
- What the agent reads is a `Source` (`agent::access`): the calendar, the mail (`agent::mail`, a search and the opening of what it found) and the open to-dos (`agent::todos`), taken from the store before the request runs.
  The to-dos count as another place for the check (`#todos`, and `#todos:<account>` for what came from one, so Disconnect finds its chats), and close the web and the
  added connectors, never Google. All reads share one list of marks (`agent::seen`). A chat keeps which accounts gave it text (`gave`) and how many searches it made in
  another place (`searches`, at most `outgoing::request::SEARCHES`), both stored before the model gets or sends anything.
- `calendar::for_agent` gives the accounts with the calendar on, those with mail on and those in use, apart: either is read without the other. The mail's caller may call
  the pull's two reads only and has nobody to approve one, so a mail that Google asks about is not read, and HyperMe says so.
- The one change the agent may prepare (a to-do, an event or a reply to a mail it found; spec 922, slice 7) is planned in `hyperme_core::agent::change`; each is offered only where the user's own command could run now (its command on, and for an event `event::may_add`: an account that may write and a tool that asks first; for a reply an account that may draft and an email model), and the rules name what is offered (`request::may_propose`). A title holds
  only the user's own words, in their spelling; a day may come from what was read, and the card's line says from where, and what Hyper chose itself (the time, an event's end). `actions::Preview` holds the only copy of the account and the
  arguments, and `write_after_enter` sends that one, for the ready commands too.
- An event goes the same way as a to-do (`change::Proposal`, `voice_commands::prepared_card`, `Step::Event` with `Said::agent`) and is written by `event_card::add`, as a ready command's is. `show_change` adds the account it goes to to the chat's sources, so a new
  sign-in shows as `<account>#earlier`, and `agent::may_write` asks right before the write whether the chat is there, the account is the same and the event is not over. How it ended is told from the card's own line (`event_card::ended_by`).
- A reply is today's Draft (`change::reply`, then `mail_draft::Target::of_agent` with `ChatDraft::agent` set), so it is written, shown, edited, parked and saved by the same code. The email model gets that one thread and the user's own
  messages in the chat (`change::Reply::messages`), no earlier draft and no answer of Hyper's; To and Subject come from the thread, in code. `mail_draft::guess` says whom Hyper chose; when the thread gives an address alone, the card names it as the search that found the mail did (`change::Reply::sender`, for the card only). Several changes in one reply give one card, the first that can be prepared, and `request::still_to_do` names the kinds of the others.
- `agent::answer` gives back the step and its card, and `agent::show_change` is the one place that shows it, for the card, the Chat page and Regenerate. It is a ready
  command's `Step::Confirm` or `Step::Event` with `Said::agent` set, and what is special to it hangs on that: `runtime::comes` (another command's card stays, and so do an edited text and another chat's answer, `runtime::stays`; a dictation is waited for),
  `voice_commands::answered` (no click in the first half second; an Enter of then is the app's, as on every card), `runtime::typed_since` (a click only, once a key or a dictation came after the request, or until HyperMe has heard a key typed in another app; `card_keys::key_downs`, whose
  count nothing resets). Every command still ends in `voice_commands::ended`, which there says in Chat how it ended (`agent::Ended`) and lets go of the chat. With Keep chats
  off, `History::hold_chat` keeps that chat while its card waits, under a number of its own. The command log keeps its to-do and not the request.
- A card with `CommandView::whole` wraps its lines; `pill::Card::size` counts them at `WHOLE_LETTERS` a line and `Card.svelte` scrolls what is left: change both.
- The agent runs only on a model whose prices the catalogue has, since its 25 cent stop cannot work without them (spec 922, R-47).
- The one answer slot is taken, and an answer card's stream is cancelled, under the panel's lock
  that shows or closes the card; a stream's updates show only while it holds the slot. Lock order
  is the panel's lock, then the slot's, never the reverse
  ([#596](https://github.com/AndresHG/hyperme/issues/596)).
- A card answer's stream acts only on its own card: it keeps the `pill::CardAt` its last show took
  and acts on the panel only through the `chats::AnswerPanel` gates (update while it holds the
  slot, note and close while its card is still on screen), never with a bare generation. Closing
  or replacing the answer card stops only an answer that streams into the card, never one the Chat
  page took the slot for. A Done card refused keeps its turn as cancelled. Cards and hides are
  painted to the page only if no later show or hide has painted (`pill::paint_in_order`, under
  the one `PAINTED` gate: `runtime::paint_in_order`, and the hide's paint is
  `runtime::paint_hidden`). The app's `AnswerPanel` is built over `runtime::CardPanel`
  (`show_card_as`, `settle_when` and the panel's state), so what each call passes through is held
  by a test with a panel of its own (T-11, [#814](https://github.com/AndresHG/hyperme/issues/814)
  items 7 and 8). With
  Keep chats off a card closing takes its thread only when every turn in it a card made, the page
  asks in it nothing and no other card of it shows (`chats::card_thread_gone`)
  ([#707](https://github.com/AndresHG/hyperme/issues/707)).
- The router reaches the app only through `voice_commands::CommandHost` (config, the command
  models, the blocking reads, day rules, the open mail thread, warm search, planning a call,
  ending a command, showing a card). `work_out_in`, `typed` and `run` are generic over it, and
  the ask box's way is `ask_box::box_ask`, reached from `sheet_ask` through `ask_box::BoxApp`
  so its own wiring (the day card, a command's card, Chat) is driven by a test too (verifier of
  PR 913). A test drives them with `voice_commands::stand_in`,
  so wiring between the app and a decision is held by a running test, not only the decision.
  New reads from the app go through the trait, never straight to the `AppHandle` inside the
  router ([#868](https://github.com/AndresHG/hyperme/issues/868), verifier of PR 872).
- The checks a card's write makes right before it goes read the settings through
  `tasks::LiveSettings` (the config and the connectors' registry): `voice_commands::still_asks`,
  and the Draft's `may_draft_now` and `still_saving`. The app's reads its own files; a test's
  (`tasks::SettingsFile`) a `config.toml` it writes, so those checks run in a test (T-11,
  [#836](https://github.com/AndresHG/hyperme/issues/836) item 1). A Disconnect's first steps
  (token, mail threads, open Draft) are `connectors::let_go_at_once` over `Disconnecting`, and a
  Draft write's stale result is dropped by `runtime::arrival` as its card is armed; each is held
  by a test (#836 item 3).

- Issue #1036: stage 3 falls back on a 429 as on any error, and while the limit lasts neither
  stage sends the limited model a request (the host's wait, see `dictation-speech.md`). A
  classifier error that is the limit still fails the command at once (R-21). The owner wants the
  classifier off the cleanup model, on a model of its own set in an advanced section of Settings
  (17 December 2026, #1037): pending theme B.
  Measured on 18 December 2026
  ([research note](../research/2026-12-18-command-stage-split.md)):
  - The joined call (one stage 3 call offered every row's tools) was right on 222 of 222 with
    both Haiku and Luna in the second sitting, had the best fields and the fastest median (on the
    bigger set the fields are tied), and costs about 1.6 times as
    much.
  - On a bigger set (441 cases, and 60 said in a mail thread, three runs each), joined was as
    accurate as separate and faster. In a thread it lost reply drafts until its call carried
    the draft_reply row's own words.
  - **The owner decided Q-1 on 18 December 2026:** one joined call on Haiku for now, with that
    thread line, revisited with OpenRouter later
    ([#1074](https://github.com/AndresHG/hyperme/issues/1074)).
  - **Q-5, the owner, 18 December 2026, by button on
    [#1083](https://github.com/AndresHG/hyperme/issues/1083):** "Automático y aviso". People
    whose earlier pick of the default model was removed get Automatic, and the release notes
    say so.
  - [Spec 1037](../../specs/1037-commands-model/spec.md) also keeps today's split for models
    with no scores, among them Groq gpt-oss-20b (the default) and, for now, GPT-6 Luna. It
    adds an Automatic Commands model under Advanced.
  - Slice 3 of spec 1037 builds the joined call in `Stages` (`joined`, `offered_union`, the
    thread line in `stages.rs`, which flowbench now shares). When the joined call fails, today's
    split runs once on the rescue model: the cleanup fallback, else cleanup's model when it calls
    tools, else the command fails. `ReadBy` replaces `by_fallback`. The command key opens a
    measured Commands host of its own ahead of time (R-9, the owner's Q-8). A stage 1 miss over a
    selection stays a voice edit, as before (spec 27, R-5), so the end-to-end check of AC-10
    dictates with nothing selected; the rig gained a scenario selection, `POST /rig/press` and
    `GET /rig/said` for it.
  - Slice 4 of spec 1037 moves the Commands model to Settings → Advanced → "Voice commands
    model": Automatic first, with a line that names the model it chose and why, then the models
    that call tools of each provider with a key, each at the level it would run at; the level
    control shows only for a pick. Picking Automatic removes `[models.commands]`. The Voice commands
    page keeps the key box and the tool switches and shows "Model: … · Change in Advanced"
    (the default of [#1086](https://github.com/AndresHG/hyperme/issues/1086), Q-7). The line names
    the model by its catalogue id, since the catalogue has no display names.
  - **#1074, measured on 19 December 2026**
    ([research note](../research/2026-12-19-openrouter-models.md)): eight cheap models through
    OpenRouter, each pinned to one host, against Haiku direct. Nothing has been decided from it.
    - Mistral 5 Flash alone matches Haiku on commands. It accepts 84.6 % against 86.9 %, a tie,
      at about two thirds of the cost. Its tail is slower: 101 of 1,323 answers are past 4 s.
    - The general set ran under the app's night rule for "today", which some models handle worse.
      The note gives each row with the day not counted.
    - Every other model is clearly below Haiku.
    - Haiku through OpenRouter ran without thinking, so it does not measure what OpenRouter adds.
- An undo kept for the Commands page says which fields the command left alone (`null`) and which had
  nothing before (`false`), so Undo takes a first note, day or due time away again; undos kept by an
  older version still read as they were ([#1345](https://github.com/AndresHG/hyperme/issues/1345)).

## Open questions

- Hyper as an agent: what a request may cost and take is decided with the test's results; the part of that test not paid to Anthropic waits for
  the owner's word (24 December 2026; [spec 922](../../specs/922-hyper-agent/spec.md), section 2). Being built, off for everyone, since the owner's go-ahead of the same day; he reviews the spec later
  ([tasks](../../specs/922-hyper-agent/tasks.md)).

- That speech sometimes mishears the name "Hyper", so a spoken command is pasted as text, is known
  (owner's 0.3.0 sitting, 9 December 2026). Theme A of his feedback list (17 December 2026):
  [#1021](https://github.com/AndresHG/hyperme/issues/1021) catches near forms; a form unlike
  the name is still missed. Giving the speech service the name in advance needs a
  different speech model: decision card [#1020](https://github.com/AndresHG/hyperme/issues/1020).
- "Create a ticket in Linear" with Linear not connected saved a to-do instead of saying so
  ([#748](https://github.com/AndresHG/hyperme/issues/748)): a bug, on the frozen 0.3.1 list
  (the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, by button: "Aprobar la lista (Recomendado)"). Fixed in
  [#763](https://github.com/AndresHG/hyperme/pull/763); the card's wording is default and veto
  ([#759](https://github.com/AndresHG/hyperme/issues/759)).
- Switching Keep chats off deletes every chat but the last one asked in, even one an answer card
  shows: default and veto, the code left as it is
  ([#813](https://github.com/AndresHG/hyperme/issues/813)).
- Proper nouns such as "Linear" and "Hyper" are still misheard
  ([dictation-speech.md](dictation-speech.md)): on the owner's feedback list, started on
  17 December 2026; the coordinator hands it out.
- Routing through the provider's own choice feature waits for an owner answer and his feedback
  list ([#567](https://github.com/AndresHG/hyperme/issues/567)). It is off the 0.3.1 list, with
  no milestone (9 December 2026).
- A saved config keeps its old keyword list, so new default keywords never reach existing users
  ([#575](https://github.com/AndresHG/hyperme/issues/575)).
- The selected text goes with a command only when its words refer to it: `commands::refers`, plain
  words, English and Spanish, no model ([#1567](https://github.com/AndresHG/hyperme/issues/1567)).
  Counted with a script copy of the rule on invented phrases
  (`crates/hyperme-quality/sets/refers`, and a test there holds the numbers):

  | Set | Need the text | Sent | Left out, "unsure" | Left out, "no" | Sent though not meant |
  | --- | --- | --- | --- | --- | --- |
  | 1, the rule was adjusted on it | 80 | 45 | 24 | 11 | 0 of 80 |
  | 2, adjusted on it after the reviews | 80 | 60 | 19 | 1 | 0 of 80 |
  | 3, blind, commands written to fool it | 80 | 47 | 33 | 0 | 0 of 80 |
  | 4, the phrases the reviews found | 31 | 21 | 10 | 0 | 0 of 51 |

  "Unsure" shows on the command's card: "Selected text not used. To use it, say “this text”". The
  commonest unsure ones: words after a pause ("a ticket about this, it fails on Safari") and
  "this" with a noun that is not text ("this task", "this function").

  Known misses (coordinator, 25 December 2026: the word rule is closed, no more rounds). Sent though
  not meant:
  - what is dictated after "this" with no pause: "anota esto para el lunes recoger el traje";
  - a noun for text that is not the selected one: "recuérdame renovar este contrato del gas",
    "create a ticket about that error on login";
  - a second clause with no pause, after "then", "also" or "luego": "create a ticket for the login
    bug then assign this to Ana";
  - a bug about selected text in one clause: "create a ticket for the crash with the selected text";
  - "what's highlighted" somewhere else: "remind me to check what's highlighted in the report".

  Meant but left out, and the card says so: "quiero que añadas esto a mis tareas".

  Where nothing was created yet (a ticket's or an event's preview, "Didn't understand") that card
  offers "Include the selected text" (⇧↵), the user's own yes: the command runs again with it. Not
  on a to-do's card: it is saved already, and running it again could leave two.
- "This" in apps that do not report the selection ([#359](https://github.com/AndresHG/hyperme/issues/359)); a Commands page row for
  edits ([#364](https://github.com/AndresHG/hyperme/issues/364)).
- The ask box's new placeholder, "Ask a question, or “Hyper, …” for a command", was
  shown to the owner by the General Coordinator on 8 December 2026 as default-and-veto; he has raised no objection so far. Follow-ups from its review are in
  [#722](https://github.com/AndresHG/hyperme/issues/722), moved to 0.3.1 when 0.3.0 was published on 9 December 2026, with his two answers given (his
  own button answers, 8 December 2026, in the General Coordinator session): "Yes, fall back to
  Chat" (typed text after the name that is a question goes to Chat when no command matches) and
  "Yes, both names" ("HyperMe, …" starts a command like "Hyper, …", typed or spoken).
- "Whats on today?" written without the apostrophe goes to Chat, typed or spoken, since the day
  rows fold "what's" to two words: known, not fixed
  ([#917](https://github.com/AndresHG/hyperme/issues/917)).
- Answer-slot follow-ups from the reviews of #596, none urgent: [#707](https://github.com/AndresHG/hyperme/issues/707) (0.3.1).
- Quick notes, "Hyper, note that …": where they go ([#74](https://github.com/AndresHG/hyperme/issues/74), PRD Q-15).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Key-down to recording with the router on | under 50 ms | spec 27, R-34 |
| Idle memory and CPU added by commands | none | spec 27, R-35 |
| The router, a pure function | under 1 ms | spec 27, R-6 |

The stage timings measured so far are in `docs/results/2026-11-29-command-stages.md` and
`docs/results/2026-12-07-command-bench-slice2.md`.

## Links

- Specs: [27 voice commands](../../specs/27-voice-commands/spec.md),
  [151 voice edits](../../specs/151-voice-edits/spec.md),
  [567 choices](../../specs/567-choices/spec.md).
- Design note: [the Commands page](../ux/commands-page.md).
- Research: [voice commands](../research/2026-11-27-voice-commands.md),
  [trackers](../research/2026-11-29-trackers.md),
  [OpenRouter models, #1074](../research/2026-12-19-openrouter-models.md),
  [Hyper as an agent](../research/2026-12-24-hyper-agent.md).
