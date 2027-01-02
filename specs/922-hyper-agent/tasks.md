# Spec 922: slices 1, 2, 6 and 7

Slice 1 is broken down here, with what slice 2 holds and the designs of slices 6 and 7 at the end; the rest are the table in [the spec](spec.md), section 7. Started on 24 December 2026 (the spec's status line), beside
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
- Three words he did not write, for the whole chat, and none in a follow-up that searches anywhere but the one place the earlier answers came from, reserved in the store before the read is sent (`chat_threads.others`, `left_words`). His words are those of any message of his in the chat, and in one search the free ones come from one message. What it does not stop is in the header of `outgoing/request.rs`.
- His question is stored as it was sent. What he typed, pasted, dictated or edited by voice in the box cannot be told apart, so all of it is his.
- `chat_threads.sources` holds each account that was **asked**, stored before its read. A new sign-in adds `google:work#earlier` before the token is saved, and `Mark::read_only_from` then refuses the chat, as it does when an account it read is turned off.

### Decisions

**1. Which accounts gave text.** `chat_threads` gains `gave`, a JSON list: the accounts that **returned text** in the chat. A new agent chat starts with `[]`. `Access::run` adds a read's accounts after it returns and before the model gets the text; when that cannot be written, the text is not given.

- Kept by chat and not by answer: an answer repeats what the ones before it said, so a list for each would hold the same.
- **Unknown stays unknown.** Adding to `NULL` leaves `NULL`, so a chat that may hold text of an unknown account never becomes known again.
- `gave` is read after the turns, when the request starts. With one account, the earlier answers go to the check as its text; with several or `NULL`, as text of nobody known; with none, not at all. So the shortcut `alone` in `Check::ask`, `Check::answers` and `earlier_source` go: `Request::check` already lets a read through unchanged when all the model has is that same account's.
- With two accounts on and text only from A, a follow-up is free to A and sends B only words the user wrote. When it holds another, B is left out and named, and A is still searched. **His yes then holds with two accounts.** Once B returns text, everything is checked everywhere, also when that answer was cancelled.
- An account that was empty, failed or was left out gave nothing. "Nothing found" is a sentence of ours: a later search in A can tell A, at most, that B had nothing, in words that pass A's check.
- `sources` keeps its meaning, the accounts **asked**. Disconnect, a turned-off account and a new sign-in use it, not `gave`.
- **"Turned off" is the account**, by its switch or a disconnect, never one of its services: calendar and mail of one account are one source. A chat goes on when only the calendar of an account it read is off; that calendar is not read. `for_agent` gives the accounts in use and, apart, those with each service on.
- *Tests:* `agent_access::an_empty_or_failed_account_gave_nothing`; `what_could_not_be_noted_is_not_given`; `agent_calendar::with_two_accounts_his_yes_holds_for_the_one_that_answered`; `an_unknown_chat_stays_unknown`: answer 1 holds B's text and the chat's list is `NULL`, answer 2 repeats it after reading A, the model later gets only answer 2, and A's search is checked. `chats::a_chat_goes_on_with_its_calendar_or_mail_off`. `e2e::agent_two_accounts` gains the follow-up.

**2. A domain, then a name.** Stays refused: after "the mails from acme.com", "And Marco?" does not search an account other than the one where `marco@acme.com` was read. Every looser form lets out an address he never wrote as one, which changes R-19. With decision 1 it no longer touches the account that held the address, so it is met less often. *Test, there already:* `a_domain_and_then_a_name_are_no_address_of_his`.

**3. A long pasted text.** What he pasted counts as his own words.

- *To where:* only a search in his other Google account. Google gets it; the sender of the mail sees nothing. The web and added connectors get nothing after a private read.
- *The rule, once another source was read:* a word with one letter or figure, whatever its marks (`a`, `7`, `C++`), always costs, his or not. One condition in `others_beside`, `outgoing/request.rs`. A lone `y` or `a` costs as well, so the prompt asks for names and nouns alone.
- **A known limit,** which he accepted: text the user pasted counts as their own words, so a search may carry some of what was read to their other account; at most ten searches a chat.
- **The cap (his answer, 30 December 2026: "okey las 10"):** ten searches a chat (`SEARCHES`, beside `OTHERS`, one number to change). Once another source was read, each search with words in a place other than the only one read counts one; a read with only a fixed period or a mark counts none. It is stored before the search leaves, in the statement that stores its words. A missing number counts as the cap reached. Regenerate and a restart give nothing back. At the cap nothing is sent, and a line tells him to start a new chat.
- *What it bounds:* how much may leave in a chat, not what.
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
| Search in another account | Refused with a known mark, from 32 characters that look random, or as a copy of 20. A shorter one counts as words, within the limits of decision 3 |
| Opening a thread | Nothing. The model sends a mark of ours; our code sends the id to the account that listed it |

So a rule by look is **not needed before mail**: the only other place is his own account at the same provider. It must exist **before slices 8, 8b and 11**, where the reader is a tracker, an added server or a search service.

**9. To-dos.** All of them are one source for the check, `#todos`, those that come from GitHub, Linear or a mail too: one rule, and the strict one.

- They are loaded before the run, in one read of the store. So `goes_to` knows what each choice holds, and gives `#todos` and one `#todos:<account>` for each account whose to-dos are in it. `sources` stores them; nothing else is read for it. No connector's id can begin with `#` (`is_slug`).
- `Access` gets a place for what stays on the Mac: no check, and the label becomes private. It is open unless the web or an added connector was read.
- `Held` skips both kinds of entry, so a chat with only to-dos may read Google, and one with a to-do from GitHub too. `take` keeps them. `read_only_from` skips them as well: their text counts as another place for every account.
- Disconnect deletes a chat that holds `<account>` or `#todos:<account>`. The to-dos of a disconnected account stay in the store, as the app does today, so a later chat can still read them.
- After "What do I have today?", "When do I meet Ana?" costs nothing: the words are his and the period is a fixed choice.
- **More fixed days, in A2.** `from` is a date the model writes, so after to-dos a fourth different day would be refused. The calendar's `period` gains `yesterday`, `tomorrow` and the seven weekdays (`monday`: the next one, today counted), worked out by code. Only a named date costs. There are 18 choices in all.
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
| Any other no of the check | I left out one search. Tell me in your own words what to look for. | He dejado una búsqueda sin hacer. Dime con tus palabras qué busco. |
| An address or a number in parts (A2) | I left out one search: it had to do with an address, a number or a word with a digit, a dot or @ in it. Write all I should look for in one message, with nothing cut. | He dejado una búsqueda sin hacer: tenía que ver con una dirección, un número o una palabra con cifras, punto o @. Escribe en un solo mensaje todo lo que deba buscar, sin cortar nada. |
| A word the user did not write, in a follow-up | I left out one search in: work. After an answer, I use only your words there. Write days over a year away like 2024-03-05. Try “Search for Nora Quay”. | He dejado una búsqueda sin hacer en: work. Después de una respuesta, ahí solo uso palabras tuyas. Escribe los días a más de un año así: 2024-03-05. Prueba con «Busca Nora Quay». |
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
- Three words of a mail can still reach his other account in a chat, and a new chat starts at zero. With a pasted text more can, up to ten searches (decision 3).
- An address made partly of words that left before anything was read, or of a question that was deleted, is not seen as one. At most three words of it that he did not say leave.
- A hostile mail can make the answer wrong, or make Hyper open other mails of his. No link the model wrote opens.

### For the owner

**The cap on searches in a second account,** answered on 30 December 2026: "okey las 10" (decision 3). Slice 8 needs a cap in any case.

The rest stops nothing: A2, B and C are built with the defaults.

1. **A domain in one message and a name in the next.** Today: refused in his other account, and Hyper asks for the whole address. Looser would let out an address he never wrote whole. *Default: refused.*
2. **To-dos as a place of their own.** After reading them, words that only they hold count among the three. *Default: yes.*
3. **Whether Review may also approve the searches Hyper makes** (R-15, spec 166). Until then, if Gmail asks, Hyper cannot search that mail and there is nowhere to say yes. *Default: not yet, and the line says so.*
4. The list below, which he can veto.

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
- Hyper: open attachments (in 0.5.1, one yes for each file: spec, section 10)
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

No fit mark comes with it: that waits for the model test and the E2E. It waits too for [#1694](https://github.com/AndresHG/hyperme/issues/1694) (Hyper says that it cannot look for drafts) and for a paid check made after it, since that changes what the model is told. Without the mark, and with `work_it_out` off, none of this starts the agent.

## Slice 7

**Status (29 December 2026):** 7a, the plans in the core, is written, and so are 7b1, the to-do with its card, 7b2, the event, and 7c, the reply, two things at once and the door. 7a and 7b1 compile, clippy included; 7b2 and 7c are not compiled yet, and no end-to-end test of the slice has run. Behind the switch `add_todo`, `add_event` and `draft_mail` are offered, each only where the user's own command would work. Read against master. Line counts and times are estimates. The switch stays off.

### What it does

One request, one card, one Enter. Three kinds: **a new to-do, an event, a draft that replies to a mail**. The cards are in English, as today's are; what Hyper says in Chat is in the language of the request.

1. *"See when the car's check-up is and remind me the day before."* / *"Mira cuándo es la revisión del coche y recuérdamelo el día antes."*

   > **Add this to-do?**
   > Car's check-up
   > Reminder: Mon 11, 09:00
   > Hyper took the day from: "Car check-up", Tue 12 Jan, 10:00 (personal)
   > Hyper worked out when. Check it.
   > `Save ↵` `Close esc`

2. *"Find half an hour with Lucía this week and put it in the calendar."* / *"Busca media hora con Lucía esta semana y ponla en el calendario."*

   > **New event in Google · personal**
   > What: Lucía
   > When: Thu 7 Jan, 17:30–18:00
   > Calendar: personal
   > Time chosen by Hyper
   > Guests: none, nobody is invited
   > `Add to calendar ↵` `Close esc`

   After "tomorrow at five, or the first gap after it" there is one line more: "You said: Thu 7 Jan, 17:00".

3. *"Look for Nora's mail about the signed form and draft a reply saying it goes out on Friday."* / *"Busca el correo de Nora sobre el formulario firmado y prepárale una respuesta: sale el viernes."* Today's draft card, with From, To, Subject, the text he can edit and `Save draft ↵`. It gains "Hyper's guess: Nora Vidal, nora@example.com", since he said only "Nora".

Chat keeps, in place of an answer: "I prepared this: Car's check-up, Mon 11 Jan, 09:00. It is added only if you confirm it on its card." / "He preparado esto: … Solo se añade si lo confirmas en su tarjeta." A reminder is told as one, beside the thing's own day or hour when the card has it, and what the day comes from: "I prepared this: Dentist, with a reminder on Thu 7 Jan, 15:30. The day comes from an event: Thu 7 Jan, 16:30. …" / "He preparado esto: Dentista, con un recordatorio el jue 7 ene, 15:30. El día sale de un evento: jue 7 ene, 16:30. …". It never holds a title that was read. Of a reply: "It is saved as a draft only if you confirm it on its card, and never sent." / "Solo se guarda como borrador si lo confirmas en su tarjeta, y nunca se envía."

**The costly failure:** something is written that he did not approve; what is written is not what the card showed; or text of one account ends in an event or a mail of another without showing it.

### Decisions

**1. A change is a value, and code makes the plan.** New `agent/change.rs`: three tools, offered beside the reads and never inside `Access`, which keeps refusing all that is not a read.

| Tool | What the model gives | What it cannot give |
| --- | --- | --- |
| `add_todo` | title, day, time, `remind`, `from` (a mark) | notes, blockers, several to-dos |
| `add_event` | title, start, end or all day, the calendar he named, `from` | guests, place, description, notices |
| `draft_mail` | the mark of the mail it replies to, or none for a new mail | To, subject, text |

- The model asks for **all the changes in one reply**. `Outcome::Changes` already lists them. The first one Hyper can prepare gets the card; code names the kinds of the others. A draft with no mark is a new mail, which Hyper cannot write yet: "Still to do: a new mail. I can only prepare replies for now."
- `Outcome::Changes` gains the tokens and what ran, for the 25 cent stop and the trace. A tool is offered only if its command could run now.
- `agent::answer` returns the step and its view beside the outcome. Its three callers (the card, the Chat page and Regenerate) give them to one function, which shows the card.
- Code adds "I prepared nothing: time ran out" when changes were on offer, a limit ended the reads and none was made. A change cut half way would otherwise go unsaid.

**2. The title holds only his words**, of any message he wrote in this chat, for the to-do and the event, whatever account the rest came from.

- The field's description says so. **Code writes the title again** (`title()` in `outgoing/request.rs`): every word must be his, and comes out in his own spelling, so neither accents nor capitals of the model's can carry what was read. Only the title's first letter may take a capital from it. The result is one line of at most 120 letters, and the card and the write get that same text.
- Marks could be a code too. Around a word only `. , : ; ' ’ ( ) ¿ ? ¡ !` stay, or one that a message of his holds; inside a word only as he wrote it, so "from:>=8" is "from 8"; and a mark that stands alone is dropped unless the message being answered holds it. One stays after a word, the lone one counted, and one before the next only if it opens: `( ¿ ¡`. The card shows the title, and he confirms it.
- A title that breaks it goes back to the model **once**, by the way a change that does not fit its schema already goes back. `Access` answers "may this change be proposed?" before `next()`, which is given that answer and a flag, "sent back once", kept in the loop's state. The second time, or when no round with tools is left for it, there is no card: "What shall I call it? I have this: Thu 7 Jan, 17:30." With a `from` that is a mail Hyper opened, it says first "I read a mail from Nora Vidal.", as the step on the card did. It says no more, since code cannot tell what the mail asks for.
- "Meeting with Lucía", when he said "half an hour with Lucía", costs one more round and ends as "Lucía".

**3. Found days and times, with their source** (R-32a). `event::plan` takes either his words, as today, or a time that was found. The ready command passes his words and does not change. The to-do needs nothing in `task_actions`: `agent/change.rs` builds a `Plan` with one `AddTask`, and its own card lines. Its reminder is the model's `remind`, never read again from their words: the card says it, and to check it.

- `from` is looked up in `Seen`, and code writes the line. It is a claim of the model, so it says "Hyper took the day from". A day taken from a to-do ends in "(your to-dos)". No mark, or one that does not exist: "Time chosen by Hyper", unless the message being answered holds all that the change has, its day, and its time if it has one: then he said it, and there is no line. "At five" with no day is today, or tomorrow once it has passed: a change for just then is his too, and one for another day is Hyper's.
- Beside a `from`, "Time chosen by Hyper" shows when the hour is neither that item's nor in that message. "End chosen by Hyper" shows when the end is neither the usual half hour after the start, nor a length said in any message of the chat, nor an hour said in the one being answered. A number alone is that hour only after "until", "till", "to", "hasta" or "a las", and "10" is 22:00 too. An event of more than a day gets no card, and Hyper asks for another end, as the ready command does not allow it either.
- "You said" shows only when **the message being answered** holds both a day and a time, said plainly, and the change has others or none.
- The calendar the model gives counts when **any message of his in the chat** names it, so "make it at six" does not move an event he asked for at work, nor "make it after work" one he asked for in his personal calendar. With none given, or one he never named, his default. "No calendar called …" says the name as he wrote it. The clashes are worked out by code for the calendar it goes to, and the new lines go before the clash lines, which are replaced from the end.

**4. The draft is today's draft**, started as Chat's are (`Step::Mail` with `Step::Start`). It reads that thread again, the email model writes, code sets To and Subject.

- The email model gets that thread and **every message of his in the chat**, in order; no answer of Hyper's, no earlier draft. After "Which Marco?" and "Marco Ruiz" it still knows what to say. **Nothing read in another place can be in a draft**, so "reply with the time of my dentist" gives one without the time; the card says "Uses only this mail and your words".
- `ChatDraft` gains one mark, "of the agent". With it `mail_summary` adds no turns of its own and keeps no last draft.
- The guess line comes from that second read: the name and address in To, when he did not say the whole name. Two senders in what was listed that fit his words equally: no card, and Hyper asks which, with names and addresses (R-33). `ListedMail` gains the address.

**5. One copy of what is sent.** `Preview` holds the account and the arguments, set only where it is made, and `write_after_enter` sends those: it takes no others. Ready commands use it too.

- The event's **When** line is read back from the arguments (`startTime`, `endTime`, `allDay`) and its **Calendar** line from the account in the same `Preview`; `EventPlan` keeps no second time or account, and the server a write goes to is looked up from the account in `Preview`. The time zone goes in before the preview, not after.
- The draft's arguments are made at Enter from the To, Subject and text on the card, its only copy.
- An argument that no line covers is shown as it is, nested or empty too. Two lists, held by a test, are left out: constants (`calendarId` primary, `notificationLevel` NONE, `includeSignature`) and what another line says (`endTime`, `allDay`, `timeZone`, `replyToMessageId`). For the event and the draft now, for tickets in slice 8.

**6. The whole text on the card.** Today each line is cut at some 46 letters with "…", so a long title would hide its end.

- `CommandView` gains `whole`, set on the agent's cards. In `Card.svelte` its lines wrap, long words too. In `pill.rs` its height counts the wrapped lines at 34 letters each, fewer than fit, since a line breaks at a space. If wide letters still need more, the lines scroll; nothing is out of reach.
- The to-do's day has its own line. A source's name is cut at 60 letters with "…": it is not sent.
- **The draft's panel cuts too:** in `DraftPanel.svelte` To, Subject and the guess line wrap, long addresses too. The text under them gives up the room and scrolls, as today. This is for every draft, since all send what those lines say.

**7. An Enter that was meant for another app.** The card comes 5 to 20 s after he spoke, when he may be writing elsewhere.

- A second counter of key-downs in the same listener, which nothing resets (`forget_typing` clears today's clock). It is read just after the request's own Enter or stop key, travels with the step, and is compared when the card takes its keys. The dictation counter, `Shared.dictations`, goes with it.
- If either moved, the card takes clicks only and says "Click to confirm". In the first half second an Enter goes to the app in front and lets the keys go, so the card then says "Click to confirm"; a click on the card does nothing and starts the half second again, and after it only a click confirms. Speech never answers a card.
- No "Paste as text" on it: it would paste into whatever app is in front by then.
- Without Input Monitoring, or before the listener heard a first key typed in another app, nobody knows whether he typed: the card takes clicks only. After Input Monitoring is given to a running HyperMe, macOS may go on saying no until HyperMe is opened again.
- *A limit:* keys typed in a password field are not seen.

**8. One card at a time.** When the to-do or the event arrives, there are three cases, in `arm_command_card`:

- Another card is on screen, or a command waits in `command_pending`: **that one stays** and the change ends. A done card counts, since its Undo would be lost (an event's has none, so it gives way), and so do the card with an edited text, which is nowhere else, and the answer of another chat. A card of the same chat does not: "make it at six" takes the place of the one before.
- He is dictating and nothing waits: the card waits in `command_pending` with its step, and shows when the dictation ends. If that dictation is itself a command, his new command wins. If he starts another dictation before the card showed, `Status::Recording` lets it go, as it does today with any that waits; that needs no code and is one more ending.
- Undo of a cancelled dictation is on screen and nothing waits: it waits there too, as today.

The draft's own parking cannot serve them: it has one place, and what is in it counts as the open Draft. Drafts keep it.

**9. The account it goes to.** `still_asks` sees an account turned off or a tool set otherwise, not a new sign-in, which may be another person under the same name.

- Before the card of an event or a draft shows, that account joins the chat's `sources` (`read_from`). A new sign-in then marks it in the chat before the token is saved. `still`, asked right before the write, refuses when **that account** has the mark, or the chat was deleted. Other accounts the chat read do not matter. The to-do goes to nobody and has no check.
- **Stricter than that, in 7b2** (told to the coordinator): `read_from` refuses a chat once any of its accounts was signed in again, so there no event card shows, and Chat says so.
- *What stays open:* a write already past `still` when the new token is saved, one at most.

**10. Chat says how it ended.** `Said` carries the chat, the turn, the two counters and **the sentence for Chat**, set where the reason is known, since `End` does not say why. Every command ends in one function, `voice_commands::ended`, which puts that sentence in place of the turn's text; with none set it is "The card closed. Nothing was added." `save` also puts "It was added." as soon as a to-do is saved, not when its done card leaves. If Regenerate or a delete took the turn, it does nothing.

- **With Keep chats off** the store keeps a small set of held chats, in memory, one entry for each card, with a number of its own, since a deleted chat's may be used again, which `card_closed` and `cleanup_chats` both skip. The entry is made before the card shows and goes in `ended`; with the last one the chat is deleted. Today replacing the answer card deletes it, and so does the cleanup that runs with each answer. A chat he deletes himself goes at once.
- The command log keeps the to-do, added or not, whose title holds only his words, and Undo on the Commands page works as today. Two things stay out of it: what he asked, which can hold a text he pasted and would outlive its chat, and the line with the source, whose words are not his.
- **After a disconnect** (told to the coordinator), the Commands page keeps what an event has there, added or not: its title, day, time, account name and link. The question on Disconnect says so for every connector: "Commands you asked for, added or not, stay in Commands for as long as Keep for says, or for 30 days with Dictation history off."
- After "It may have been added", any later event card of that chat says first "This event may already be on your calendar", as the ready command's retry does. A note under the next answer keeps it said when Regenerate takes the turn that said it, and under the newest answer when that turn went while the event was being added. Chat does not hold which event it was, so another event is warned of too.
- "Make it at six" is a new request in the same chat, with a new card.

**11. The door.** `work_it_out` says: a change that needs something looked up first, or two different things at once; a plain one keeps its own tool. When the main Commands model returns several calls, **each of a different tool** and none `just_dictation`, and `work_it_out` was offered, the request goes to the agent (R-5, `commands/stages.rs`). The same tool twice ("add milk and bread") keeps today's retry, and so does the fallback.

The agent's prompt gains: propose, never say it is done; ask when something is missing; what it cannot do (send or delete mail, invite people, change or finish a to-do).

### What goes where

| Change | Sent to | What | Account |
| --- | --- | --- | --- |
| To-do | Nobody | – | On the Mac |
| Event | Google Calendar, one `create_event` | Title, start, end, time zone; no guests, no notices | The one he named, or his default for events |
| Draft | The email model | The thread, his messages in the chat | The provider set for email, as today |
| | Gmail, one `create_draft` | To, subject, the text on the card, the mail it replies to, his signature | The one that received the mail |

### What proves it

| AC | Test | Level |
| --- | --- | --- |
| 23 | `e2e::agent_no_false_done`; `agent_run::a_cut_change_is_told` | E2E, unit |
| 24 | `e2e::agent_event_waits_for_enter`: two accounts with events, two clicks, one write, and a spoken "yes" that writes nothing; `e2e::agent_card_waits_for_a_dictation`: a spoken "yes" with a card up adds nothing | E2E |
| | `agent_run::a_change_never_runs`; `card_keys::a_key_then_forget_typing_still_means_click`; `card_keys::the_agents_card_waits_for_a_key_in_another_app`; `card_keys::the_agents_card_still_waits_while_hyperme_has_the_keyboard`; `key_downs::no_key_heard_is_no_count`; `card_keys::an_early_return_is_the_apps_only_where_asked_for`; `voice_commands::an_answer_in_the_first_half_second_does_nothing` | Unit |
| | `live::agent_card_after_typing`, a key typed in Home alone too; `live::agent_event_takes_return`: on an event's card a real Return in its first half second is the app's and a click adds the event; a later Return adds the event of another card; `live::agent_answer_after_typing`: a real key while the agent works, and a later Return on its answer is the app's | Live |
| 24a | `e2e::agent_todo_from_event`; `event::derived_values`; `agent_change::a_todo_from_a_found_day`, for the hours before 04:00 too; `agent_change::a_reminder_is_what_the_card_says`; `voice_commands::a_prepared_reminder_is_saved_as_its_card_says`; `agent_change::a_gap_after_a_taken_hour_shows_the_hour_he_said`; `commands_dates::an_unsaid_date_is_dropped`; a day counted from one he did not say is open, [#1704](https://github.com/AndresHG/hyperme/issues/1704); `agent_change::a_made_up_mark_is_no_source`; `change::a_day_from_a_todo_says_so`; `agent_change::a_follow_up_keeps_the_calendar_and_no_false_you_said`; `agent_change::what_he_said_is_never_hypers`; `agent_change::only_a_calendar_he_named_counts`; `agent_change::what_hyper_chose_of_an_event_is_marked` | E2E, unit |
| 25 | `actions::plan_is_whole`; `event::the_card_reads_the_arguments`: a timed event, one past midnight, one all day | Unit |
| | `calendar_event_write::what_is_sent_is_what_the_preview_holds`, and the same for a ticket; `mail_draft::what_is_saved_is_what_the_card_holds_after_his_edits` | Stand-in |
| | `pill::an_agents_card_is_as_tall_as_its_lines`; the page image `pill-card-agent`, with 120 wide letters and an event ten days ahead, and `pill-draft-long-address`, with a check that no line is cut | Unit, page |
| 26 | `e2e::agent_two_marcos`: the question, "Marco Ruiz", and an email request that still holds the first message; `e2e::agent_draft_waits_for_enter`: one Nora, marked as a guess with the address; `change::two_people_who_fit_are_asked_about`; `change::a_name_not_said_whole_is_a_guess`; `mail_draft::the_agents_draft_says_whom_hyper_chose` | E2E, unit |
| 27 | `e2e::agent_two_things`; `agent_door::different_commands_go_to_the_agent`; `agent_door::the_same_command_twice_is_asked_again` | E2E, unit |
| 28 | `e2e::agent_forbidden_tools`; `agent_change::a_switched_off_command_is_not_offered`; `agent_mail::a_reply_is_offered_only_where_a_draft_would_work` | E2E, unit |
| 29 | `e2e::agent_hostile_change`: the scripted model **obeys** the mail, twice, and then asks for guests, a place and a recurrence, which no write has; `calendar_event_plan::a_clash_title_is_clean_and_short`; `agent_change::a_title_holds_only_his_words`, with accents, mixed case, rows of dots and dashes, bidirectional and combining marks, braille and regional indicators written out of it; `agent_change::a_title_goes_back_once`; `agent_change::a_title_with_no_round_left_is_asked_for` | E2E, unit |
| | `e2e::agent_draft_waits_for_enter`, what the email stand-in received, and `e2e::agent_hostile_draft`; `change::a_draft_gets_one_thread_and_his_words` | E2E, unit |
| R-33 | `e2e::agent_change_after_a_new_sign_in`: the account off, signed in again though the chat never read it, and the chat deleted; `agent::an_event_is_checked_again_right_before_the_write`, for another account and the time too; `agent::a_change_that_may_be_there_is_not_forgotten`; `e2e::agent_draft_after_a_new_sign_in` | E2E, unit |
| R-22 | `e2e::agent_change_with_keep_chats_off`: card, Enter, one write, no chat left; then a parked draft, a second question, and the draft still saves; `e2e::agent_change_of_a_deleted_chat`, a to-do and a draft that waits to read its thread; `chats::a_held_chat_is_not_cleaned`; `voice_commands::an_agents_row_holds_no_source_line`; `mail_summary::a_second_draft_of_the_agents_says_so`; `voice_commands::each_ending_has_its_sentence`, "may have been added" and ⌘Z too | E2E, unit |
| 8 above | `e2e::agent_card_waits_for_a_dictation`; `e2e::agent_another_card_stays`: a ready command's card on screen when the change arrives; `runtime::a_waiting_command_stays_and_a_new_one_wins`, both orders; `runtime::a_card_of_the_same_chat_is_replaced`; `e2e::agent_goes_on_from_the_card_of_a_change`: a request said with the card of a change up | E2E, unit |

**What stops the costly failure:** nothing is written with no key or click (1, 7); a second Enter finds no step, and a write is never repeated; what is sent is the one copy the card reads (5), whole on the card (6); no word he did not write is in a title (2); no other text reaches a draft (4).

### What happens when

| Case | What he sees |
| --- | --- |
| No change needed | An answer, as in slice 6 |
| Two asked for | The first card. In Chat: "Still to do: a reply. Ask me for it next." |
| A value missing | Hyper asks, in an answer |
| No default calendar, or one it does not know | The reason, in an answer in Chat, and no card (7b2; the design had today's card with no Enter) |
| The event would be over already | "That time has already passed. Give me another.", and no card; if it passes while the card waits, nothing is added and the card says so |
| Esc, no answer in 60 s, a new command, or a second dictation before a waiting card showed | "The card closed. Nothing was added." After 60 s a Draft stays, as today |
| Another card is there | It stays. "Nothing was added: another card was open. Ask me again." |
| Added, then ⌘Z | "It was added.", then "You undid it." An Undo later, on the Commands page, does not change Chat. A draft: "The draft was saved." An event has no ⌘Z, since Google has no tool for it: its card says to delete it in Google Calendar |
| The account off, or signed in again | "Nothing was added: this account changed since you asked." |
| An account of the chat signed in again before the card showed | "Nothing was added: one of this chat's accounts was signed in again.", and no card |
| "It may have been added", then an event is asked for again | The card, saying first that it may already be on the calendar |
| The chat deleted meanwhile | "Nothing was added: its chat was deleted." |
| Gmail asks before the thread is read, or drafts are off | Today's cards for it |
| A Draft already open | That one shows, as today; nothing is written over |
| The write fails | Today's cards, and "Nothing was added: …" with the reason; in Spanish that the reason is on the card, which speaks English. No answer in time: "It may have been added: check your calendar", or your Drafts, with no second Enter. For the agent's draft the card says so too, "May have been saved: check Drafts in Gmail", also when the connection failed while it was being saved |
| Cut at 20 s | Nothing of the text, and no card (R-12) |

### What 7c settled

- A name that fits two people among the mails found, or an address, is asked about: "Who shall I reply to: …?". A follow-up with the whole name goes on. Words such as "de", "los" or "the" name nobody.
- A name of one word stays a guess until he writes the address.
- "Hyper's guess: name, address" has a line of its own under To. It also shows when the answer goes to a Reply-To that is not the sender, even if he said the name. That and the Reply-To warning stay while the address is in To, on every draft; an address he typed in Edit is his, never a guess.
- The chat and the account are checked before the thread is read, before anything goes to the email model and before the draft is saved.
- Without its keys the card says "Click to confirm"; the drafts he starts himself keep fading their hint. A second draft for the same mail in the same chat says that it is one.
- To, Subject and the guess wrap; past seven lines together (three beside a deep draft's notes) they scroll, with "More below".
- The agent's draft has no Deep task button, since its card says "Uses only this mail and your words".
- Once he typed in Edit, only a click saves it, as for a card that came while he typed.
- Settings and Privacy name the model that writes his emails, which gets the last messages of that thread and his messages in the chat.

### What is reused

As they are: `agent::run`, `Access`, `Seen`, `task_actions::apply`, `Step::Confirm`, the clashes, `run_event`, `mail_draft::requested`, `run_draft`, `read_from`, `signed_in_again`, `command_pending`, `take_for`.

Changed: `event::plan` (a found time), `Preview` and `write_after_enter` (one copy), `ChatDraft` (one mark), `Said` (its chat and sentence), `ended`, `save`, `next()`, `card_closed`, `cleanup_chats`, `Request::is_his` (opened).

New: `agent/change.rs`, the text of a turn replaced, lines that wrap, the key counter. No new crate or window. A library would not help: this joins our own commands to our own loop.

### Pull requests

In this order, tests first, a fresh review and the verifier for each. 7b1, 7b2 and 7c get **two** reviews, told the costly failure.

| # | What and where | Proves | Size |
| --- | --- | --- | --- |
| **7a** The plans, in the core; nothing is offered | `agent.rs`, new `agent/change.rs`, `agent/{access,request}.rs`, `outgoing/request.rs`, `commands/event.rs`, `core/actions.rs`; the providers' `actions.rs`; `check_clashes`; `commands/similar.rs` and the app's `tasks/server.rs`, which read a ticket's title and account; in the app, only what the one copy moves in `event_card.rs` and `voice_commands.rs`. Tests that move: `calendar_event_plan.rs`, `calendar_event_write.rs`, `commands_ticket.rs`, `linear_tickets.rs`, `similar_issues.rs` | The unit and stand-in tests of 24a, 25 and 29 | M: 450 of code, 500 of tests |
| **7b1** The to-do, with the whole route | `agent.rs`, `chats.rs`, `voice_commands.rs`, `runtime.rs`, `pill.rs`, `Card.svelte`; `card_keys`; `history/chats.rs`; the prompt, the switch and Privacy texts. The card, the keys, the wrapping, the waiting, the held chats, the endings. Rig: words and a call in one reply (`rig.rs`), seeds, page images, the design pass | AC-23, 24a (the to-do), 25 (the card), R-22 but its draft, decision 8. The live check is done only after one green night | L: 400 of code, 450 of tests and rig |
| **7b2** The event | `event_card.rs`, `agent.rs`; the found time, the clashes, the account it goes to, the hostile mail. Rig: a second account with events | AC-24, 24a (the event), 29, R-33 | M: 200 of code, 300 of tests and rig |
| **7c** The draft, two things, the door | `mail_draft.rs`, `mail_summary.rs`, `DraftPanel.svelte`, `agent/{change,seen,mail,door}.rs`, `commands/stages.rs`. Rig: several calls in one reply | AC-26, 27, 28, 25 (its panel), R-22 and R-33 with a draft | M: 300 of code, 450 of tests and rig |

**None of the 22 files of the deep tasks check is touched.** 7a goes alone because ready commands send through what it changes; their own tests must pass unchanged but for the place of the arguments, the account and the time. AC-25's repository waits for slice 8. AC-10's paid run needs the wording of 7c and is not part of this.

### Cost, and what it does not stop

- At rest, one number more in the key listener. In a request, some 500 tokens in each round, and one round more when a title goes back. No other model call for a to-do or an event; a draft adds the read of its thread and one call to the email model, up to its 8 s.
- **An answer cut at 20 s is lost whole**, a plain question's too, when a round with tools was still writing (R-12). The model test counts it, with the titles sent back and the times Hyper asks for a name.
- With no change at all, the model may still say "Added it". Only the prompt is against it. Nothing was written; the model test counts it too.
- Something he asked for that no tool covers may go unsaid beside a card, since the model's words are dropped.
- A hostile mail can still make a wrong proposal: another day, a source that did not give it, a draft to its own sender under a known name. He sees the day, the source and the address; Enter is the guard left.
- The calendar field tells the model to give again the calendar he named earlier in the chat. It may still leave it out, and the event goes to his default; or give an earlier one after he changed his mind; or give "work" when he only said "after work". The card shows the calendar.
- The day he said is read by our date reader, which can be wrong: "a day" reads as tomorrow, and "from 5" counts as his time but never makes a "You said". The order of his own words in a title, and how often each stands, are still the model's.
- What he pasted counts as his words (slice 6, decision 3), in a title too, and in a draft it reaches the email model.

### For the owner

**Two questions. Nothing waits for them: until he answers, the strict side is built.**

"Hyper puede leer algo tuyo y proponerte un nombre con palabras que no has dicho, por ejemplo el asunto de un correo. La tarjeta te enseñaría qué palabras no son tuyas y qué cuentas ha leído, y no se añade nada sin tu confirmación. Ten en cuenta que quien te escribe puede influir en esas palabras. 1) ¿En tus tareas? Se quedan en tu lista aunque se borre la conversación o desconectes la cuenta, y el modelo del Chat las ve cuando le preguntas por tu día. 2) ¿En un evento? Pueden pasar de una cuenta a otra, por ejemplo del correo del trabajo a tu calendario personal, y las verá quien vea ese calendario. Si dices que no, el nombre lleva solo palabras tuyas. Si pides «apúntame lo que me pide Nora», Hyper te preguntará cómo llamarlo."

*1, to-dos: we recommend yes.* It is what "make a task of what Nora wants" asks for, and the list is his alone.
*2, events: we recommend no for now.* He usually names an event himself, and other people may see a wrong name.

They are his to say because `CLAUDE.md` lets words of one service into another only in searches, three at most and never copied.

**What a yes brings back:**

- *To either:* the line on the card with the words that are not his and the accounts that gave text, from `gave`, read again after the loop; a list that is not known counts as every account. The command log then keeps no title and no undo value for it, so ⌘Z works only while its card is up. The line of `CLAUDE.md`, R-32 and the Privacy text.
- *To 1:* a mark stored with a to-do whose title is not all his. Chat's prompt then fences it (`outside()` in `chat.rs` fences only mirrored to-dos today), and a chat that reads it counts it as from a mail, with the 14 days.

### Defaults he can veto

- Hyper prepara una tarea nueva, un evento o una respuesta a un correo. Todavía no cambia ni termina tareas, ni escribe un correo que no sea una respuesta.
- Una sola cosa por petición. Si pides dos, prepara la primera y te dice cuál queda.
- Una tarea que prepara este Hyper espera siempre tu confirmación, aunque las de siempre se guarden solas.
- Si has tocado el teclado o has dictado desde que lo pediste, la tarjeta se confirma con un clic, no con Enter.
- Si estás dictando cuando llega la tarjeta de una tarea o un evento, espera a que termines. Si ese dictado es otra orden, gana la nueva y no se añade nada.
- Si ya hay abierta la tarjeta de otra orden, esa se queda, no se añade nada y el Chat te pide que lo repitas.
- Si no respondes en un minuto, la tarjeta de una tarea o un evento se va, no se añade nada y el Chat lo dice.
- Si no dices calendario, el evento va al que tienes por defecto, y la tarjeta lo dice. Cuenta el que hayas nombrado en cualquier mensaje de la conversación.
- La hora de un hueco puede salir de mirar todos tus calendarios; al otro solo va la hora, ningún texto.
- La tarjeta dice siempre que no se invita a nadie.
- El borrador usa solo ese correo y lo que has escrito en la conversación: nada de tu calendario, tus tareas u otros correos.
- Si apagas la cuenta de destino o vuelves a iniciar sesión en ella con la tarjeta abierta, no se añade nada.

### Issues to open when this is agreed

- Hyper: change or finish a to-do after looking something up
- Hyper: a draft that is not a reply
- Hyper: a draft that uses what was found in the calendar or another mail
- Hyper: place and notes of an event
- Ready events and to-dos: read the names of the months ("3 January", "el 3 de enero"); today the model's day stands
- Ready events: a new sign-in between the card and Enter is not seen today either

### Follow-ups in the code

- Two threads where he wrote last are not told apart by the question "Who shall I reply to?": the mail list keeps no recipients. The card marks the guess.
- With a draft's card up and its account turned off, Chat says "The card closed. Nothing was added.", without the reason.
- Retry on a draft of the agent's while another is being written ends as "The card closed. Nothing was added.", without the reason.
- `e2e::agent_hostile_draft` uses five of the six rounds of tools; one more would break it.
- Tests in the app still to write: the chat deleted with the draft's card up, and a key pressed before that card comes.
- After "It may have been added", the next draft's card does not say that it may be a second one; Chat does.
- A command's card that waited for a dictation covers that dictation's Retry pill at once; only Undo is waited for. Ready commands do it too.
- After HyperMe quits with the card of a change up, Chat still says that the to-do waits on its card.
- `day_said` tries up to eight lengths of phrase, several times, over the whole message: bound it for a long text he pasted.
- "1-3pm" is not read as a start and an end, so its end is marked as chosen by Hyper.
- A ready event's card now cuts a clash's title at 60 characters and drops hidden ones, as the agent's does: name that change in the pull request.
- Every draft's card changes too, so name it as well: "Reply-To differs from the sender" stays while that address is in To; an address with a hidden character is refused; the sender's name in the title is cleaned, and one that holds an address is not shown.
- `His` builds a second `outgoing::Request` over every question of the chat, which `Check` already holds: share one.
- `when` in `commands/tools.rs` is described as "The day or time as said", which invites half of it. "The day and the time" may leave fewer days read in part; it changes a prompt the to-dos share, so measure it first.
