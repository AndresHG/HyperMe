# Spec 922: slices 1, 2 and 6

Slice 1 is broken down here, with what slice 2 holds and the design of slice 6 at the end; the rest are the table in [the spec](spec.md), section 7. Started on 24 December 2026 (the spec's status line), beside
slices C and S, off for everyone. It needs no paid run, no key and no other slice.

## What it does

"Hyper, ¿cuándo quedé con Lucía Prado por última vez?", spoken or typed. Hyper shows "Looking at your calendar", finds the event, and the card
gives the date with a link to it. The answer is kept in Chat, and a follow-up works.

It is the smallest task that crosses every part: the door, the loop, a read of his things, the card and the thread. It changes nothing outside, so the
costly failure here is narrower: **a command that works today is taken by the agent, or calendar text reaches somebody other than the model set for it.**

## Reused, and what is new

Checked on `master` at 2f28a8c.

| Need | What exists | What is done |
| --- | --- | --- |
| The loop | `Answers::run` in `crates/hyperme-core/src/chat.rs`: rounds, deadline, idle limit, calls checked against their schema | Moved to `agent::run` with parameters; Chat calls it |
| The model | `AnswerModel`, and its client over the provider layer | Used as it is, with a task of its own, `[models.agent]` |
| The door | `Stages` in `commands/stages.rs`: a keyword hit, a joined call, a rescue | One more tool, `work_it_out`, and one more outcome |
| A spoken question | `dictation.rs` and `commands/questions.rs` send it straight to Chat, before the router | With the door open, the router first (R-2a) |
| From the router to a card | `voice_commands.rs`: `answer` and `today` leave as `Handed::Question` | A second way out beside it |
| Keeping and streaming a turn | `run_turn` in `app/src-tauri/src/chats.rs`, which mail turns already share | One more kind of turn |
| Reading the calendar | The preset's `list_events`, whose `fullText` and `pageToken` were seen live (`docs/results/2026-11-27-google-live-check.md`), and the paging inside `sync.rs` | One read tool for the model over it: words and dates in, every page read, ending now for "last time". What `fullText` searches is checked in Google's reference first. Not `search_events`: the stand-in has no recorded shape for it |
| Text from outside | `sync::Fence` | Used as it is |
| A model marked as fit | `CommandScore` in `config/providers.rs` | The same shape for the agent; the rig's config marks its stand-in |

No new crate. New: the module `agent` in `hyperme-core`, the tool, the switch, the "set a model" card, three columns of `chat_threads` (mark, label, sources) and two of `chat_turns` (the ids of the items an answer used, so its
links survive a restart, and HyperMe's own note under it, which no model gets).

## Three pull requests

Each has its tests first, leaves the app working, and gets a clean-context review and a verifier.

### 1a. One loop for Chat and the agent (M)

- R-8. A pure move. Parameters: rounds, deadlines, what a call that was not offered does, and whether text shows before its round is final. Chat keeps today's values.
- Tests: AC-1. Every test in `chat_answers.rs` and `mail_summary.rs` passes without an edit.
- The user sees nothing. Mail summaries run on this loop too, so the review looks at both.

### 1b. The agent's limits and its reads (M, core only)

- R-9 to R-13, R-17, R-20, R-31, R-47: 6 rounds, 15 s and 20 s, the cost stop, reads of one reply together, a third equal call, only real reads. A change the
  model asks for comes back as a value (R-34).
- `agent::access` with one source. The web and unlabelled tools are slice 2: until then neither is ever offered, and a test says so.
- Tests: AC-2 to AC-5, in paused time, with a scripted model.

### 1c. The door, the calendar and the card (L, user-visible)

- R-1 to R-7 (R-2a too), R-14, R-16, R-18, R-21 to R-23, R-25, R-30, R-45, R-48.
- `work_it_out` is offered after a keyword hit and in the joined call, and its description names only questions about his calendar on other days (R-3). A
  ticket, a to-do or a draft goes to its command as today, and a reply with several calls keeps today's retry (R-5). It is never offered on the rescue, the
  fallback's retry or the split path.
- With the switch off, or no fit model, the tools offered are exactly today's. With the switch on and no fit model, only the card that says "Didn't understand" today
  changes: it also names the setting (R-7).
- The mark, the label and the source are stored before the first read. A follow-up runs on the agent's model; there is no Switch model.
- If a request also needs what it cannot reach yet (mail, tickets, the web, a change), it says so in one sentence and offers nothing.
- Until slice 7 only reads are offered, so the model cannot ask for a change; its instructions tell it to say what it cannot do yet. A request a limit stopped says so, and
  names what was read and what failed (R-9).
- An account that fails is named in the answer. A second "Hyper, …" replaces the card; the first answer is in Chat.
- Rig pieces: several scripted replies in a row for one request; `fullText` honoured by the Google stand-in's `list_events`.
- Tests: AC-9, 11 to 16, 18, 22, and a unit test that a thread from before counts as private (AC-17 itself is slice 6). `live-connectors`: a `list_events` with `fullText` added to `examples/test_account.rs check`.
- It changes where a spoken question goes, on the dictation path, so it gets **two** independent reviews, and the design pass on machine images of the card and the switch.

**Cut in three** (24 December 2026), because the whole passes 1,500 lines apart from tests:

- 1c-1: the door, the calendar read, the three columns and the two of the turns, and the app wiring: spoken, typed in the box, a follow-up, Regenerate. Steps show as lines
  of the answer card. The switch is in the config file only.
- 1c-2: the card (the steps, what was used with its links, "Didn't understand" with the setting's name) and the switch in Settings. Tests by name:
  `pages::agent_answer_is_plain` (AC-15; a step line and an answer with a URL, in a new thread too), `tauri_conf::csp_is_closed` (AC-15), and
  `agent_follow_up_refused_when_off` and `agent_switch_model_refused`, through the app's own commands.
  The question before Disconnect (`ConnectorPage.svelte`) also says that chats where Hyper read this account go too.
- 1c-3: the two rig pieces, the E2E tests, the page's image, the live check, and the `fullText` and `orderBy` lines of `test_account.rs`. Tests by name:
  `e2e::agent_whole_day_question_asks_no_model` (door open), `agent_slow_account_is_named` (8 s for each account, paused time) and
  `e2e::agent_first_answer_kept_when_replaced`. The rig gets its fit model from its own config, written by the script (`agent_config`). Nothing shipped sets the mark; a person can write it by hand in their own `config.toml`, in any build.
  The calendar's part of AC-19 is `e2e::agent_partial_list`; slice 6 adds the mail's to it. **No model gets the fit mark before 1c-3 is
  green**, so the switch alone opens nothing until a machine has run it.

## Not in slice 1

Mail, to-dos, tickets, changes, handing over, the web, and the check on words between services (with one source there is nothing to check). Rare cases:
[#1358](https://github.com/AndresHG/hyperme/issues/1358).

## After it

He cannot use it on his own Mac until a model has passed. With slice 1, slice C and a small bench, stages A and B of the paid run can start, if he has said yes to who
is paid. Memory at rest does not change; what a command costs in time is measured in stage A. That Hyper says in one sentence what it cannot
do yet (mail, tickets, a change) is only text of its prompt, so stage A measures it: at least one of its requests also needs something Hyper cannot reach, and it passes
only if the answer says so and offers nothing.

## Slice 2

Core only: no screen, and nothing in the app calls it.

- **The label** (R-24 to R-26; AC-6, `agent_access`). `Label` gains `web` and `both`; an older build reads either as private. `agent::access` holds it during the request.
  `ToolRunner` gains two methods that do nothing for Chat: one takes a tool out of the next requests, the other hears the reads of one reply before any runs.
  Left for the slices that open them: storing `web` and `both` with the thread and the limits of `web_search` (11), and the setting that says "only looks" (8b, AC-5a).
- **The hand-over decision** (R-36 to R-39, R-44; AC-8, `agent_handoff`). `agent::handoff` is pure. Slice 9 gives it its signals, says what counts as "a form" or
  "many items", and reads his rules and the projects from the config: this slice has only the shape of a rule's line, and takes the projects' names as a list.

## Slice 6

**Status (27 December 2026):** A, the check in use with several accounts, is built and waits for its merge; A2, the to-dos, and B, mail in the core, are on top of it, green on Linux; C, mail in the app, is written on top of them, not compiled yet and run by no machine. The switch stays off by default. This is their design and that of mail (B, C). Read against master at 59f7b43 and Google's
[`search_threads`](https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads) and [`get_thread`](https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/get_thread) references, read that day. Line counts are estimates.

### What it does

- "Hyper, what did Lucía Prado say about the delivery?" The card shows "Searching mail: Lucía Prado delivery", then "Reading a mail from Lucía Prado", then the answer with the mail it used, opening in Gmail.
- "Hyper, what do I have overdue?" is answered from HyperMe's own list. One request may use calendar, mail and to-dos. It changes nothing.

**The costly failure:** text of a mail leaves to a second service, over one message or several; a hostile mail makes Hyper do something; or a mail seen in part is told as whole.

### Built in A, and kept

- `Access` is the only `ToolRunner`. Each thing Hyper reads is a `Source`; a read that skipped the check does not compile. A read goes to each account whose own check passes, and the others are named.
- A piece is text that was read, with its source, or a sentence of ours, which has none. What a service says in an error never reaches the model.
- Three words he did not write, for the whole chat, reserved in the store before the read is sent (`chat_threads.others`, `left_words`). His words are those of any message of his in the chat, and in one search the free ones come from one message. What it does not stop is in the header of `outgoing/request.rs`.
- His question is stored as it was sent. What he typed, pasted, dictated or edited by voice in the box cannot be told apart, so all of it is his.
- `chat_threads.sources` holds each account that was **asked**, stored before its read. A new sign-in adds `google:work#earlier` before the token is saved, and `Mark::read_only_from` then refuses the chat, as it does when an account it read is turned off.

### Decisions

**1. Which accounts gave text.** `chat_threads` gains `gave`, a JSON list: the accounts that **returned text** in the chat. A new agent chat starts with `[]`. `Access::run` adds a read's accounts after it returns and before the model gets the text; when that cannot be written, the text is not given.

- Kept by chat and not by answer: an answer repeats what the ones before it said, so a list for each would hold the same.
- **Unknown stays unknown.** Adding to `NULL` leaves `NULL`, so a chat that may hold text of an unknown account never becomes known again.
- `gave` is read after the turns, when the request starts. With one account, the earlier answers go to the check as its text; with several or `NULL`, as text of nobody known; with none, not at all. So the shortcut `alone` in `Check::ask`, `Check::answers` and `earlier_source` go: `Request::check` already lets a read through unchanged when all the model has is that same account's.
- With two accounts on and text only from A, a follow-up is free to A and counted to B. When the three words are spent B is left out and named, and A is still searched. **His yes then holds with two accounts.** Once B returns text, everything counts everywhere, also when that answer was cancelled.
- An account that was empty, failed or was left out gave nothing. "Nothing found" is a sentence of ours: a later search in A can tell A, at most, that B had nothing, in words that pass A's check.
- `sources` keeps its meaning, the accounts **asked**. Disconnect, a turned-off account and a new sign-in use it, not `gave`.
- **"Turned off" is the account**, by its switch or a disconnect, never one of its services: calendar and mail of one account are one source. A chat goes on when only the calendar of an account it read is off; that calendar is not read. `for_agent` gives the accounts in use and, apart, those with each service on.
- *Tests:* `agent_access::an_empty_or_failed_account_gave_nothing`; `what_could_not_be_noted_is_not_given`; `agent_calendar::with_two_accounts_his_yes_holds_for_the_one_that_answered`; `an_unknown_chat_stays_unknown`: answer 1 holds B's text and the chat's list is `NULL`, answer 2 repeats it after reading A, the model later gets only answer 2, and A's search is checked. `chats::a_chat_goes_on_with_its_calendar_or_mail_off`. `e2e::agent_two_accounts` gains the follow-up.

**2. A domain, then a name.** Stays refused: after "the mails from acme.com", "And Marco?" does not search an account other than the one where `marco@acme.com` was read. Every looser form lets out an address he never wrote as one, which changes R-19. With decision 1 it no longer touches the account that held the address, so it is met less often. *Test, there already:* `a_domain_and_then_a_name_are_no_address_of_his`.

**3. A long pasted text.** He pastes a hostile mail. Its words are his, so they are free, and the model can write with them what it read in another account. It needs no list: any long mail gives many free words, and a list of syllables gives more.

- *To where:* only a search in his other Google account. Google gets it; the sender of the mail sees nothing. The web and added connectors get nothing after a private read. An employer's administrator may be able to see the searches made in a work account; nobody has checked.
- *The rule, once another source was read:* a word with one letter or figure, whatever its marks (`a`, `7`, `C++`), always costs, his or not. One condition in `others_beside`, `outgoing/request.rs`. A lone `y` or `a` costs as well, so the prompt asks for names and nouns alone.
- **A known limit.** With a long text or a list he pasted, a search can carry to his other Google account what was read in the first, an address or a password too, up to the cap below. Nobody else receives it. It needs that text, a model that obeys it and a second account. **He is asked about it before the switch opens on his real accounts** ("For the owner").
- **The cap, built in A2 until he answers:** ten searches a chat (`SEARCHES`, beside `OTHERS`, one number to change). Once another source was read, each search with words in a place other than the only one read counts one; a read with only a fixed period or a mark counts none. It is stored before the search leaves, in the statement that stores its words. A missing number counts as the cap reached. Regenerate and a restart give nothing back. At the cap nothing is sent, and a line tells him to start a new chat.
- *What it bounds, in letters:* some 300 to 600 letters of what was read in a chat (estimate), and never more than about 1,000 characters, since a search holds 100. **An address or a password still fits:** the cap bounds the amount, it does not stop one. A new chat starts at zero.
- The rule for keys by their look (decision 8) must still exist **before any second kind of place can receive a search** (slices 8, 8b and 11).
- *Tests:* `one_letter_or_figure_always_costs`, `a_chat_makes_ten_searches_in_another_place`, `the_only_account_read_is_searched_without_end`; `chats::the_searches_of_a_chat_are_counted`. `C++` in a message of his now costs one, which `an_ordinary_search_keeps_its_marks` allows.

**4. A read during a new sign-in.** Closed in the store: `read_from` refuses, in the statement that would add the account, a chat that holds any entry ending in `#earlier`.

- *What stays open:* a read already past `read_from` when the new token is saved. The sign-in cancels the agent's answers before it writes, so it is that one read or none more. It carries words that passed the check, or, when the chat had read that account alone, words of the old account. Nothing it returns is kept: its answer is dropped. The same holds for mail: opening one sends an id the new account does not have.
- Closing that too would need a lock between the sign-in and every read. Not done for one search under a name he is reusing.
- *Test* (`hyperme-platform`, `chats`): `a_new_sign_in_closes_its_chats`.

**5. The line after "And Marco?"** "Tell me in your own words" is wrong there: they were his. `Unsent` gets `contact`, set for `Stopped::Contact` also when another account passed, and it replaces that line. Texts below. *Test:* `agent_access::an_address_in_parts_asks_for_it_whole`; `e2e::agent_two_accounts`.

**6. One result with its text.** No. A search lists; `read_mail` opens. Returning the text too opens a mail nobody asked for, asks Gmail for a second permission inside a search, and makes "only the first lines" harder to tell. *What the timing would change:* if AC-42 misses and searches with one result are the common case, it is the first remedy, about 25 lines, and nothing stored changes.

- **If AC-42's 8 s is missed:** mail still merges, because the switch is off and no model is fit. The number goes to `docs/results/`. Then, in order: the text of a single result, fewer and shorter lines for each mail, and if it is still over, the real figure goes to the owner before the switch opens. The limit is not moved to fit.

**7. A chat's id used again.** Deleting any chat already stops the agent's answers. What is left is an answer that checks a read before it stops. `work_out` gets the message being answered and sends nothing when it is not among the stored questions. Not "the known questions come first": Regenerate deletes one. *Test:* `agent_access::another_chat_with_the_same_id_sends_nothing`, with no word left before.

**8. Keys with no known format.** The shared check knows some keys by their maker's mark, and any other by its look only from 32 characters.

| Way out | What could leave of a key that was read |
| --- | --- |
| Search in the account that holds it, nothing else read | All of it, back to who has it |
| Search in another account | Refused with a known mark, from 32 characters that look random, or as a copy of 20. A shorter one counts as words, a new one at each change between letters and figures, past 16 letters or past 4 figures: three such pieces in the chat, besides any that are also words of his. With a long pasted text (decision 3), all of it, within its ten searches |
| Opening a thread | Nothing. The model sends a mark of ours; our code sends the id to the account that listed it |

So a rule by look is **not needed before mail**: the only other place is his own account at the same provider. It must exist **before slices 8, 8b and 11**, where the reader is a tracker, an added server or a search service.

**9. To-dos.** All of them are one source for the check, `#todos`, those that come from GitHub, Linear or a mail too: one rule, and the strict one.

- They are loaded before the run, in one read of the store. So `goes_to` knows what each choice holds, and gives `#todos` and one `#todos:<account>` for each account whose to-dos are in it. `sources` stores them; nothing else is read for it. No connector's id can begin with `#` (`is_slug`).
- `Access` gets a place for what stays on the Mac: no check, and the label becomes private. It is open unless the web or an added connector was read.
- `Held` skips both kinds of entry, so a chat with only to-dos may read Google, and one with a to-do from GitHub too. `take` keeps them. `read_only_from` skips them as well: their text counts as another place for every account.
- Disconnect deletes a chat that holds `<account>` or `#todos:<account>`. The to-dos of a disconnected account stay in the store, as the app does today, so a later chat can still read them.
- After "What do I have today?", "When do I meet Ana?" costs nothing: the words are his and the period is a fixed choice.
- **More fixed days, in A2.** `from` is a date the model writes, so after to-dos a fourth different day would be refused. The calendar's `period` gains `yesterday`, `tomorrow` and the seven weekdays (`monday`: the next one, today counted), worked out by code. Only a named date costs. A fixed choice can carry about four bits a call, 18 choices in all.
- A word only a to-do holds costs one of the three.
- His yes was for searching an account again for what it held. The to-dos are another place, so it is kept as he gave it; he sees a difference only at the fourth such word, with the line of the limit. It is in the list for him.
- *Tests:* `agent_calendar::todos_count_as_read`, `todos_do_not_close_the_calendar` (alone, and with one from GitHub), `five_days_after_the_todos_cost_nothing`: today's to-dos, then the calendar of five different days; `agent_access::todos_and_what_leaves_the_mac_never_go_together`.

**10. One list of marks.** Events, mails and to-dos share one numbered list, `[e1]`, `[m2]`, `[t3]`, in a new `agent/seen.rs` taken out of `calendar.rs`; `Seen::used` and `without_cut_mark` read the three letters. A mail's mark is registered as an id of its account, so giving it back costs nothing. *Test:* `agent_mail::three_mails_open_with_the_words_spent`, two accounts read.

**11. What is not connected.** To-dos are read with no Google account, and mail with the calendar off. `work_it_out` gets the sources there are; "Connect a calendar first" and "switched off in Settings" stop being the end of a request, and the prompt names only what is offered. *Tests:* `agent_calendar::todos_need_no_account` (A2), `mail_needs_no_calendar` (C).

### The reads

**`search_mail`**: `words` (1 to 100 characters), `from` (a name or an address; both together 100 characters at most), `period` (the past week, month, 3 months, year). At least `words` or `from`.

- Our code writes the query from the preset. `"` is taken out of what the model wrote and the rest goes in small letters, so `OR` and `AROUND` are words; then a word with any other mark (`in:trash`, `INV-12345`) goes between quotes of ours, so it is never an operator. A name in `from` goes between quotes too.
- With no `period`, mail of any date; the tool's text says so.
- Received, sent and archived mail; Google leaves spam and trash out. **One page of 25 and one call for each account.** An empty page that says more follow is told as mails it did not see, and never as "nothing found"; so are mails Gmail held back.
- For each thread: a mark, date, sender, subject and Gmail's snippet, 200 characters each at most. The accounts share the 16,000 characters of a read in equal parts; whole threads that do not fit are left out, and that sets "more mails".

**`read_mail`**: a mark from a search of this request. The newest message first, then older ones while they fit in 16,000 characters; what is cut or left out is counted. Attachments: names only. Square brackets become round, so no mail writes a mark.

**`read_todos`**: `today` or `open`: title, state, dates and where it comes from. Never notes.

- `today` is `order_today`, so a to-do put off is not in it until it is back; one that waits on another says so. `open` also holds `order_later`'s, with the day each comes back.
- The agent writes its own line for each: its title, the day, the due date, "overdue", whether it waits, and the service it comes from ("from github", "from a mail"), never the account's name. Nothing is shared with `chat::day_context`: a read is fenced whole and holds only open to-dos, so there was no code in common to take out.

What B built differently (27 December 2026):

- `sync::read_messages` gives the whole thread, each message with its attachments' names, and `read_thread` keeps its last three: no number is passed. `ThreadMessage` has no place for attachments, so a draft, a summary and a deep task cannot get them.
- Of an opened thread only the newest message is cut; an older one that does not fit whole is left out, and so are those before it.
- Each line of a mail's own text starts with `>`, and each header is one line, so no mail writes a line of ours.
- "More mails", held back, cut, no text, attachments, failed and approval are in `Seen::mail`, for HyperMe's lines in C. So is the link of a used mail: until then it has none.
- Google's reference (the pages of `get_thread` and `search_threads`, read 27 December 2026) says that `sender` is an address, and that `addressDisplayNames` has the names. The agent alone reads them; a draft, a summary and a deep task get the sender as it comes. The live check says whether `sender` holds a name.
- An id is free only in the field it goes back in: `m2` is free as a mark, and costs as a word or a sender.
- `google.toml` gets `look` and three names in the thread's `fields`. A deep task reads none: of a preset it takes the connector's id, `forbidden_tools`, `[tools]` and the tools of `[[actions]]` (`deep::policy::no_pull_of_a_preset_changes_a_deep_task`, which takes every pull away and compares). The bytes of both files are in the contract check, which runs again.

What C built differently, and what it leaves out (27 December 2026, not compiled yet):

- The door's words, the switch and Privacy also name the attachments' names, which the model gets. The question before Disconnect named mail already.
- The rules the model gets are put together from what is offered, the calendar, mail and to-dos in any mix. With `get_thread` taken away in Settings, they say that it sees first lines only.
- A used mail opens in its own account only when its address is known, which is when the account's cached mail holds one it sent (`mail::account_address`, as Reply does). Until then it opens in the browser's first account.
- The steps on the card are in English alone, as the calendar's and the to-dos' are. The Spanish of the table above waits for all of them.
- Held-back mails are shown by `agent_read_approval`, not by `agent_partial_list`: the stand-in holds them back in every search of an account. A mailbox that fails has unit tests, no E2E case.
- With `search_threads` taken away in Settings and `get_thread` left, `read_mail` is offered and opens nothing, since no mail has a mark; the rules say that mail cannot be read.
- In the scenario, the words of a reply are looked for in the whole request, the tools' descriptions too, so "overdue" and "tomorrow" gave their answers to every question. They are longer now, and `scripts/test-rig-e2e.sh` refuses such words.

**14 days**, from A2 on. `read_from` gets a flag, *from mail*. It comes from `Source`, by a method beside `goes_to` that says it for each place, false unless a source has mail: `#todos:google:work` does not tell a mail from an event. `Cleared` carries it, and `read_from` in the same statement sets `expires_ms` to 14 days from then when it is empty. The flag is set for a search of mail, before it is sent and whatever it finds, for an opened mail, and for a to-do that came from a mail. `tie_mail` counts from the start of the chat, which would shorten an old one, so it is not used. *Tests:* `chats::a_read_of_mail_starts_the_14_days` (a later read does not move them, his own to-do starts none), `agent_calendar::a_todo_from_a_mail_starts_the_14_days`; for a search of mail, in B.

**Approval (R-15).** The read fails, nothing is approved, and one line says so for a search and for opening. It names the one place that asks today, a summary, which asks only for opening. Review runs only the inbox search of the last 14 days, so no line sends him there.

### What is reused, and what master changed

| Piece on master (59f7b43) | Use |
| --- | --- |
| `sync::more_follows` | Whether more mails follow |
| `sync::held_back`, public | The count of held-back mails |
| `sync::mail_meta`, private | Each result |
| `sync::search_mail` | **Not reused:** inbox of 14 days, one page, says neither that more follow nor what was held back. The summary keeps it |
| `sync::read_thread` | Keeps the last 3 messages in silence. It gets the number to keep and returns how many it left out; its callers pass 3 |
| `mail::message_text`, private; `mail::thread_link`, `account_address` | The text of a message; the link in the right account |
| `mail_draft::place`, `mail_caller`, `draft::read_check` | The account's caller in the app, with a tool he turned off respected. Its approver shows a card, so the agent passes none: the caller's own is `Unattended` |
| `TaskStore::open_now`; `tasks::order_today`, `order_later` | To-dos. New on master: `remind`, and `order_today` takes the time now (spec 1291) |
| `chats::delete_mail_threads` | On the branch it is `delete_account_threads` and also deletes the agent's; the merge of the stack keeps the branch's |
| `outgoing.rs` | New on master: keys inside a longer name, more marks, a faster comparison. Not touched here; `request.rs` is ours |

No new crate.

**The contract check of the deep runs** covers 22 files. Mail needs two of them, both in B, so it runs once more after B merges and before a version that ships deep tasks; the coordinator arranges it.

- `presets/google.toml`: the mail pull gains `look` (its query, `from`, the days, a page of 25) and the thread read gains the attachments' names.
- `registry.rs`: the type of `look`; a preset with a key it does not know is refused.
- *Why no other way:* the query is Gmail's own language, and no code is written for one service (`CLAUDE.md`). The queries the preset has are of the inbox alone, and the summary and the sync use them as they are.

A2 and C touch none of the 22. The stack with the calendar already changes both files.

### HyperMe's own lines

Under the answer, in its language, stored apart and never sent to a model. Each new one has an E2E case; the first, second and fourth are there already.

| When | English | Spanish |
| --- | --- | --- |
| The limit | I have reached the limit of words of my own that I can search for in this chat. Say all the words to look for in one message. | He llegado al límite de palabras mías que puedo buscar en este chat. Dime en un solo mensaje todas las palabras que busco. |
| Ten searches (A2) | I have reached the limit of searches of this chat. Start a new one to search for more. | He llegado al límite de búsquedas de este chat. Empieza uno nuevo para buscar más. |
| Any other no of the check | I did not make one search. Tell me in your own words what to look for. | No he hecho una búsqueda. Dime con tus palabras qué busco. |
| An address or a phone in parts (A2) | I did not search for an address or phone number you had not written. Write it whole and I will look for it. | No he buscado una dirección o un teléfono que tú no habías escrito. Escríbelo entero y lo busco. |
| An account left out | I did not search in: work. | No he buscado en: work. |
| More to-dos (A2) | You have more to-dos than I saw. | Tienes más tareas de las que he visto. |
| Mails were listed and the answer uses one that was not opened, or none was opened and it has no mark. Code decides it | I saw only the first lines of some mails, not their whole text. | De algunos correos solo he visto las primeras líneas, no el texto entero. |
| No text (a picture, an invitation) | A mail I opened has no text I can read. | Un correo que he abierto no tiene texto que pueda leer. |
| Held back | Gmail held back mails I did not see. | Gmail ha retenido correos que no he visto. |
| A thread cut | I did not read a whole thread. | No he leído un hilo entero. |
| More mails | There were more mails than I saw. | Había más correos de los que he visto. |
| Attachments | I cannot read attachments. | No puedo leer los adjuntos. |
| An account failed | I could not read the mail of: work. | No he podido leer el correo de: work. |
| Gmail asks for approval | Gmail wants your OK to read the mail of work, and Hyper cannot ask you for it yet. To open mails, ask me to summarize one: it will ask you. | Gmail pide tu permiso para leer el correo de work, y Hyper aún no puede pedírtelo. Para abrir correos, pídeme el resumen de uno: ahí te preguntará. |

| Step on the card | English | Spanish |
| --- | --- | --- |
| Search | Searching mail: Lucía Prado delivery | Buscando en el correo: Lucía Prado entrega |
| Open | Reading a mail from Lucía Prado | Leyendo un correo de Lucía Prado |
| To-dos | Looking at your to-dos | Mirando tus tareas |

The texts of the switch, Privacy, Disconnect and the door name the same data: who wrote, to whom, date, subject, text and attachment names of mails; titles, state and dates of to-dos, those from GitHub, Linear and mail included; words searched go to Google. Each changes in the pull request that starts reading it.

### Pull requests

In this order, each on the one before, tests first, a fresh review and the verifier. A2 and C get **two** reviews, told the costly failure.

| # | What and where | Proves | Size |
| --- | --- | --- | --- |
| Before A merges | `a_check_at_the_full_size` in a release build on the Mac, arranged by the coordinator, with a long chat that holds pasted text. Marks: 100 ms a check, 500 ms for ten reads. If it misses, the check changes first | Numbers in `docs/results/` | – |
| **A2** To-dos, and decisions 1 to 5, 7 and 9 to 11 | Core: `agent/check.rs`, `access.rs`, `request.rs`, `calendar.rs`, new `agent/seen.rs` and `todos.rs`, `outgoing/request.rs`. Platform: `history/chats.rs` (the column, `read_from`, the 14 days). App: `agent.rs`, the door and the texts for to-dos. Rig: the to-dos of the `agent` start, one of them mirrored, and their calls in `agent_script` | The tests named above; `chats::spec381_disconnect_deletes_that_accounts_mail_threads`; `e2e::agent_answers_from_todos`: "What's overdue?", then "And what do I have tomorrow?", which reads the calendar, with a mirrored to-do in the list; `agent_two_accounts` | L: 500 of code, 500 of tests |
| **B** Mail in the core, not offered | New `agent/mail.rs`; `sync.rs`, `mail.rs`, `registry.rs`, `presets/google.toml`. Stand-in `google.rs`: words, `from:`, days, quotes, pages (`threads_a_page`), held-back mails, an empty page with more to follow, attachments, a body with no text. `test_account.rs check`: both tools with the new arguments, timed | `words_are_never_operators` (`OR` too), `a_mail_writes_no_mark`, `says_it_is_part`, `an_empty_page_with_more_is_not_nothing`, `accounts_share_the_room`, `a_mark_opens_only_in_its_account`, `three_mails_open_with_the_words_spent`; the timings | M: 400 of code, 350 of tests |
| **C** Mail in the app | `app/src-tauri/src/agent.rs`, links, lines, texts, the door. Rig: mails in `rig/google/agent.toml`, one hostile, other mails for the second account of `agenttwo`; a model scripted to **obey** the hostile mail and search the second account for what it says; the approval form the stand-in can already send. Page images and the design pass | `e2e::agent_answers_from_mail`, `agent_partial_list` (AC-19, a case for each mail line), `agent_read_approval` (AC-20), `agent_hostile_read`, `agent_label_survives`, `agent_data_path` (AC-16) | L: 350 of code, 500 of tests and rig |

**Why three and not fewer.** A2 changes the privacy rule and must be in before mail, and to-dos are its smallest real use. B and C together would be over 1,500 lines under two security reviews; apart, B gives the timings first and is the only one that touches the contract check.

`agent_hostile_read` and `agent_label_survives` use two Google accounts. They prove AC-21 and AC-17 for accounts only: **both stay open until tickets come in slice 8, and AC-17's web until slice 11**, since with no web tool that part cannot fail. In the first, the stand-in must have been asked for the search the mail orders, or the case proves nothing.

### Cost, and what it does not stop

- At rest, nothing. In a request, at most 160,000 characters read, in the forms the check keeps.
- About 15,000 input tokens for a usual mail request (estimate). Search, read and answer come near 8 to 9 s (estimate; `get_thread` was never timed), so **AC-42's median of 8 s is at risk**: decision 6 says what follows.
- Three words of a mail can still reach his other account in a chat, and a new chat starts at zero. With a long text or a list he pasted much more can, an address or a password too, up to ten searches (decision 3).
- An address made partly of words that left before anything was read, or of a question that was deleted, is not seen as one. At most three words of it that he did not say leave.
- A hostile mail can make the answer wrong, or make Hyper open other mails of his. No link the model wrote opens.

### For the owner

**A question, to be answered before the switch opens on his real accounts:**

"Si pegas un texto largo o una lista de palabras, una búsqueda podría llevar a tu otra cuenta de Google lo que Hyper leyó en la primera, también una dirección o una contraseña; nadie más lo recibe. Hemos puesto un tope de 10 búsquedas por conversación: limita cuánto puede salir, pero una dirección o una contraseña siguen cabiendo. Al llegar al tope, Hyper te pide que empieces otra conversación." ¿Quieres el tope, y en qué número?

*We recommend keeping it at ten:* it stays between his own two accounts, and few honest chats search ten times in the second one after reading the first. If one is a work account, its administrator may be able to see those searches (not checked). Slice 8 needs a cap in any case.

The rest stops nothing: A2, B and C are built with the defaults.

1. **A domain in one message and a name in the next.** Today: refused in his other account, and Hyper asks for the whole address. Looser would let out an address he never wrote whole. *Default: refused.*
2. **To-dos as a place of their own.** After reading them, words that only they hold count among the three. *Default: yes.*
3. **Whether Review may also approve the searches Hyper makes** (R-15, spec 166). Until then, if Gmail asks, Hyper cannot search that mail and there is nowhere to say yes. *Default: not yet, and the line says so.*
4. **For him to know:** an employer's administrator may be able to see the searches Hyper makes in a work account. Not checked.
5. The list below, which he can veto.

### Defaults he can veto

- En cada conversación, después de leer algo tuyo, Hyper puede buscar en tus cuentas como mucho tres palabras que no hayas dicho tú en esa conversación (una letra o una cifra suelta cuenta siempre). Volver a buscar en una cuenta es gratis mientras todo lo que Hyper ha leído allí venga de esa cuenta. Al llegar al límite no busca más y te pide que las digas tú. En cada búsqueda son gratis las palabras de uno solo de tus mensajes; si mezcla las de dos, las del otro también gastan.
- En cada conversación, después de leer algo tuyo, Hyper hace como mucho diez búsquedas con palabras en un sitio distinto del único que ha leído. Mirar un día o un periodo no cuenta. Al llegar al límite te pide que empieces otra.
- Una letra o una cifra suelta gasta una de las tres palabras aunque la hayas dicho tú.
- Si en un mismo mensaje das todas las partes de una dirección ("¿Escribió Marco, de acme.com?"), Hyper puede buscarla. Si las das en mensajes distintos, no.
- Lo que pegas, dictas o corriges con la voz en la caja y luego envías cuenta como dicho por ti, aunque sea el texto de un correo, salvo las letras y cifras sueltas.
- Dos cuentas de Google cuentan como dos sitios distintos.
- El correo y el calendario de una misma cuenta de Google cuentan como un solo sitio.
- Hyper busca en el correo recibido, enviado y archivado; nunca en spam ni en la papelera.
- De un correo, al modelo le llega quién escribe, a quién, la fecha, el asunto y el texto; de los adjuntos, solo el nombre.
- De tus tareas le llegan el título, el estado y las fechas, también de las que vienen de GitHub, Linear o el correo; nunca las notas.
- Después de leer tus tareas, esa conversación ya no puede buscar en la web.
- Las conversaciones en las que Hyper leyó correo, o tareas que salieron de un correo, se borran a los 14 días de la primera lectura, aunque una búsqueda no encontrara nada.
- Si Gmail pide permiso, Hyper no te lo pregunta en ese momento: te dice que no ha podido leerlo.
- Si apagas solo el calendario de una cuenta, sus conversaciones siguen; si apagas la cuenta, no.
- Al desconectar una cuenta se borran también las conversaciones que usaron tareas de esa cuenta.
- Si vuelves a iniciar sesión en una cuenta, las conversaciones de Hyper que la leyeron se pueden leer, pero no continuar.
- Al pulsar una tarea que Hyper usó, se abre tu lista de tareas.

### Issues to open when this is agreed

- Hyper: search mail by who received it and between two dates
- Hyper: more than one page of a mail search
- Hyper: to-dos finished in the past week
- Hyper: read the rest of a cut thread
- Hyper: open attachments
- Review: approve searching all mail and opening one, not only the inbox search
- Hyper: approve opening a mail from the answer (with [#1358](https://github.com/AndresHG/hyperme/issues/1358))
- Hyper: open a mail of an earlier answer without searching again
- Hyper: leave out quoted text that repeats in a long thread
- The shared check: know a key by its look below 32 characters (before slices 8, 8b and 11)

### For later, one task: the agent's default model

Claude Sonnet 5.6 (`claude-sonnet-5-6`) on the user's own Anthropic key, named in config, never in code (25 December 2026). Not coded. It needs three things, in one change:

1. **An entry in `config/default-providers.toml`**, which ends at `claude-sonnet-5-5`. 5.6 refuses `thinking: between_tools` and cannot turn thinking off, so no `off` among its levels and no `reasoning_off` ([what's new](https://platform.claude.com/docs/en/models/sonnet-5-6/whats-new-sonnet-5-6), read on
   25 December 2026); its prices, cached ones included, are to be checked. **Side effect:** the entry puts 5.6 in the model menus of the other tasks too, for everybody, and there its thinking counts toward `max_tokens`.
2. **A reasoning level.** Open: the research looks at it.
3. **A way to reach a `config.toml` that exists.** `[models.agent]` in `config/default-config.toml` is only what a new install starts from; the others need it from Settings or a migration. Once the section is there, its provider and endpoint are checked at every start, switch on or off
   (`config/validate.rs`), and the tests of `agent_door.rs` that add the section to the default file would have it twice.

No fit mark comes with it: that waits for the model test and the E2E. Without the mark, and with `work_it_out` off, none of this starts the agent.
