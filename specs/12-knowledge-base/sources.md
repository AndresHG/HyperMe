# Learning by itself: mail and the other sources

**Draft, 27 December 2026. Design only: nothing here is built.** Part of [the spec](spec.md). How a source becomes facts is in [intake.md](intake.md), and its rules hold here; this page says
what each source hands over, what stays out, and what the user sees. Why these sources: [learning from sources](../../docs/research/2026-12-24-learning-from-sources.md).

**An architect and a critic read it in clean contexts on 27 December 2026: CHANGE FIRST with ten findings, FIX FIRST with ten.** A second pass the same day closed them and asked for nine more lines, all here. This is the text after them; section 11 says what changed.

## 1. What waits for the owner

> **OPEN 1. May HyperMe learn from work mail by itself?** It is one question about one text, the privacy line drafted in the [research page](../../docs/research/2026-12-24-learning-from-sources.md), section 3. With a yes:
>
> - the text of the threads that pass the filter goes **to the model he chose for writing down facts, without being asked each time**, with the names and known facts of who is in them. A private matter written in that mail goes too. Today mail goes to a model only for something he asks (`CLAUDE.md`);
> - facts from mail may be **saved directly**, in place of the card that V-8 asks for;
> - to know who he writes with, HyperMe lists **who** is in his sent mail of the last 12 months, on his Mac, without reading it.
>
> Answers put to him: yes, counting first (recommended) · yes, but show me each fact first · no, only when I ask.
>
> **OPEN 2 (K-7). May a fact, and the one sentence it came from, stay when the conversation it was said in is not kept, or is deleted later?** Answers: yes (recommended) · only from the kept ones.

- R-91. **Before a yes to OPEN 1, HyperMe shall not look at mail for this in any way: it shall read none, list none and count none.** The count of R-99 is itself a look at his mailbox. What HyperMe already does with mail for Today and for what the user asks does not change.

| His answer | What is built |
| --- | --- |
| 1: yes, counting first | All of section 3. *Save directly* can be chosen, once AC-71 has passed |
| 1: yes, show me first | The same, and *save directly* does not exist for mail: V-8 stays |
| 1: only when I ask | Of section 3 only R-97 and R-98, behind one command on one open mail: "Learn from this" |
| 2: yes | Learning from chats that are not kept is designed then: today they are not in History, so there is nothing to read them from |
| 2: only from the kept ones | As built |

A saved fact stays when a kept chat is deleted later, marked as a meeting's is (*default, put to him inside OPEN 2; R-15 is his answer for meetings only*). The first step of slice C is to write his answer in `CLAUDE.md` and V-8.

## 2. The sources, in order

| | Source | What it hands over | State |
| --- | --- | --- | --- |
| 1 | His questions in Chat | Only his words (R-82 to R-90) | Built, off, no screen |
| 2 | Mail, written and received | Section 3 | This design; waits for OPEN 1 |
| 3 | Meetings | Section 4 | Waits for 0.4, and for his yes or the test of spec section 9 |
| 4 | Deep tasks | Section 5: mostly nothing of its own | With the first deep task that is not a mail |

**Learned comes before any of them is turned on**: the page where a fact shows its source and is accepted, undone or marked wrong. Without it what waits cannot be answered. So does the card of the first days (intake.md, section 5).

## 3. Mail

### Two states of an account

- R-92. An account is **chosen** or **on**. *Chosen*: named by the user in Settings; nothing is asked of Google until they press **Count**, and then only the count runs. *On*: it has the moment it was turned on **and** a finished count is noted in `knowledge.sqlite3`: a moment written by hand in the settings file turns nothing on. No other account is ever asked anything for this.
  **A message older than that moment is not sent**, and one whose date cannot be read counts as older. What a new mail repeats of an old one is cut by R-98; what it repeats with no mark at all may go along, and the words the user reads before turning it on say so.

### What is looked at

- R-93. **The search brings no words.** HyperMe asks Gmail for the threads of the last days, archived and sent ones included, in the view that has only who, when and labels: no subject and no text. It is a search of its own, since Today's sees only the inbox.
  A search reads 40 pages at most. Code decides from that list (R-94). The text is fetched only for a thread that passes **and** has a message that was not read before, by its id.
- R-94. **What passes**, by `mail::filter::what` (R-72), the first that fits:

| The thread | Learning |
| --- | --- |
| Anybody excluded in it, or a label the user excluded; spam, trash, promotions, social | Never |
| He wrote in it | Read |
| Only no-reply addresses wrote in it | Never |
| Gmail files it under updates or forums | Never |
| From somebody he writes with | Read |
| From anybody else | Not read. If he answers one day, it is in the second row |

  **Message by message too:** in a thread that passes, a message from a no-reply address, or that Gmail files under updates, forums, promotions or social, is no piece and starts no read. Otherwise one answer to a ticket's thread would pay for every automatic notice after it.
- R-95. **Decided twice.** A search gives five messages of a thread at most, so somebody excluded may be further back. When the text has been fetched, the filter runs again over all its messages, before anything else is done with it. If the answer is no, the text is dropped and nothing was sent.
- R-96. **An address is compared without its dots, its `+tag` and its capitals**, on both sides, in exclusions, in "writes with" and between the search and the thread, since Google's search leaves out the dots before the @. An exclusion can then
  only catch more than was written, never less. For linking a person (R-20) the address is taken from the thread, whole.
- **"Writes with"** is whoever is in a thread he wrote in during the last 12 months. The first Count fills it with the same search over sent mail, 2,000 threads at most (40 requests), and the count itself has the same limit; if there are more, it says "from your last 2,000". Each look adds to it.

### What is sent

- R-97. **A thread is one source.** Its id has the account in it, its people are all who are in it, and each message is a piece, *mine* when it has the label of sent mail. **Its title is "Mail" and its day, never the subject**, because a title is sent and is kept in the log.
  The subject goes as the first line of the thread's first message, and only when that message is itself new. Attachments are not fetched.
- R-98. From each message is cut, in this order: **the original under it**, from its mark to the end; every line that starts with `>`; what is already in an earlier message, compared whole (R-74); secrets (R-76). The mark is found by its shape, in any language: three or more lines in a row of the form "label: value", one with an address or with a date and an hour, or a row of dashes with words in it. No list of words.
  What was forwarded was written by somebody else (R-77) and goes too. A message with nothing left is noted as read. Learned says "part of this mail was left out". Answers written between the lines of an original are lost: known.
- **When.** One look an hour while an account is on, and one 10 minutes after the start. A thread is read when its last message is 4 hours old (R-69). A look asks for the days since the last **whole** look and one more, 30 at most, so that a thread that was not quiet then is found now. A look is whole when every thread that passes was read, given up or is not yet quiet; a limit reached, 40 pages of the search included, or no connection leaves it unwhole. A thread that Google holds back does not. What falls out of the 30 days unread is counted in Settings.
  The loop, the busy check, the network check, the money and the three steps are the ones questions use (R-85, R-87, R-88). With no account on there is no timer and no request.
- **Asked again before the call and before saving** (R-59), from what is on the Mac and with no request, since the folder is held: the account is on, and nobody and no label of the thread is excluded. The text is fetched just before the call, outside that turn. A mail deleted in the minutes between is learned from, and can be undone: known.
- **No card in the background.** When Google holds a thread back until the user approves, or a tool is off, the thread is left out and Settings says so. HyperMe never asks for that approval by itself.

### What is kept, and when it goes

| In `knowledge.sqlite3` | Erased |
| --- | --- |
| Who he writes with, by account | The account is turned off or disconnected; or it was counted and not turned on when the user leaves that page of Settings, or at the next start |
| Of each thread with something waiting: its addresses and labels | Nothing waits from it any more |
| Ids of messages read, and the last look | With the account |

- R-104. **What waits goes with its cause.** Excluding a person, domain or label, or turning an account off, deletes what waits from it at once, and nothing waiting can be accepted against an exclusion (*default; the third row of intake.md, section 5*). A thread put in the trash loses what waits from it at the next look, by the search of the trash that Today has already, here back to the oldest thread that waits and with every page up to R-93's limit; it is made only when something of mail waits. If that list is not whole, Learned says beside what waits: "could not check whether its mail was deleted".
  What was saved stays (R-70), with Undo of the whole mail.
- No address, subject or word of a mail, nor the text of a connector's error, goes to a log or a trace: only counts and the kind of error (R-79).

### What the user sees

- R-99. **To turn it on**, in Settings, in this order: the model; the accounts; "Leave out" (people, domains, labels), asked even if left empty; **Count**; the month's limit; the switch. The switch cannot be turned on without the count. A change in "Leave out" counts again.
  - **Count** runs R-93 and R-94 over the last 30 days, with no text and no model, and says: "I would read 40 of 900 threads, about 2 dollars a month" *(invented figures)*, and a line for each reason a thread stays out. The money is threads times the mean of a read, so "about"; the limit is what protects him.
  - **Beside the switch, always in sight:** "The text of these mails goes to *(the provider)*, private matters in them included. What comes of those waits for your yes. An older mail copied into a new one with no mark may go too."
  - **Beside Count:** "Looks at who is in your sent mail of the last 12 months, not at what it says."
- Under the switch: *show me first* (the default) or *save directly*, as OPEN 1 allows. Private facts and new people wait in both.
- Each account shows its last look, what it read this month and what it cost. Words and look are checked against [DESIGN.md](../../docs/DESIGN.md) with the screens, in their slice.

### One filter for Today too

- R-100. The function is one, the decision is two. For Today, *from anybody else* must still show, and updates and forums stay out as now. What Today changes is [#1367](https://github.com/AndresHG/HyperMe/issues/1367)'s to say; R-96 goes into the shared function, so it serves both. The list of who he writes with is learning's only.

## 4. Meetings

- R-101. A meeting becomes a source when its transcript is final and the user has not said "not this one". Its people are the ones marked in it and the guests of its event; a turn is *mine* when it came from the microphone; one source, read in parts (R-30, R-60). R-28, R-29, R-32 and R-34 hold: a meeting that must stay on the Mac is not read.
- Doubtful names are asked together at the end, not one by one (owner, 24 December 2026). Deleting the meeting deletes what waits from it; saved facts stay, marked (R-15).
- **Off for the owner until** the test of spec section 9 passes or he says yes knowing the figure: 94% true (90 to 98) on four meetings.
- The names of 0.4's store are taken from master when it is there. The slice starts by reading it, not from this page.

## 5. Deep tasks and Hyper's own agent

- R-102. **A reply that a deep task wrote is not a source.** Once he sends it, it is mail he wrote and arrives by section 3; if he does not, it taught nothing. It is the only deep task 0.4 has, so no adapter is built for it.
- R-103. A deep task that ends in something else is designed with that task's spec. Fixed here: a fact from its result always waits, and mail it read counts only while that account is on.
- Hyper's own agent (#922): only the user's own words teach, as from questions; when the thread read mail or calendar, or its sources are not known, through the card. Agreed already (spec, end of section 11).

## 6. Prior art and reuse

| Needed | Taken from | New |
| --- | --- | --- |
| The filter, the cut of repeated text | `core/src/mail/filter.rs` (built) | R-96's comparison; the mark of an original by its shape; every `>` line; the answer message by message |
| Searching and reading mail | `sync.rs`: `allowed_pull`, the approver that never asks, and `read_thread`, whose reading of a message is taken out so that a search's answer uses it too | A sub-table `learn` of the mail pull in the preset, as `recheck` is, so that it is no new job of Today's; its own limit of pages; all messages instead of three |
| Request, check, money, waiting, undo | `intake.rs`, `learning.rs`, `intake_store.rs` (built) | The three rows of "What is kept" |
| The loop | `questions.rs` (built) | Its look and its next moment shared by two sources, instead of a second loop |
| Settings | `config/learning.rs` | `[[learning.mail]]`: account, since, leave out, show first |

No new crate and no model in the filter. **Not chosen:** a cheap model for the threads in the last row of R-94. In the pilot, 2 of 295 facts were there. If the count shows real loss it is looked at again, with [HOW_WE_DECIDE](../../docs/HOW_WE_DECIDE.md). A library that cuts quoted mail: none well kept in Rust was found on 24 December 2026.

**What it costs the Mac:** one request an hour for each account and one for each thread read, 50 threads a page without text; 60 or so once, for the count; one thread's text in memory at a time. To be measured in the slice against the idle budget, in memory and CPU.

## 7. To check before code

Google's own description of its two mail tools, read on 27 December 2026 (in this session's connector, and not yet through HyperMe's client), says: the view without words has recipients and labels; at most 5 messages a thread come with a search; the dots are left out; spam is taken out before the search.
**A live check on the test account**, not the owner's, confirms the four with HyperMe's own client (`examples/test_account.rs`), needs its own OK, and comes first in the slice: R-93, R-95 and R-96 rest on them.

## 8. Acceptance criteria

- AC-60. No request about mail is made for learning before the user presses Count for a named account: not at the start, nor when an hour passes, nor with an account only chosen. (R-91, R-92) [check: kb_mail::nothing_before_a_yes]
- AC-61. The search asks for the view without words; no text is asked for of a thread that does not pass, nor again when it has no new message. Of invented threads, one for each row of R-94, only the two *Read* rows are fetched. (R-93, R-94) [check: kb_mail::only_what_passes]
- AC-62. Somebody excluded who is only in the sixth message from the end of a thread that passed: its text reaches no request to the model, no file and no log. (R-95) [check: kb_mail::excluded_further_back]
- AC-63. `alex.example@acme.test` excluded: a thread with `alexexample@acme.test`, `Alex.Example+x@ACME.test` or any of them in copy stays out. (R-96) [check: mail_filter::dots_and_tags]
- AC-64. In none of these does a planted word reach the request, or the log after a fact is saved: a message before the switch or with no date, its subject, one that quotes it, one that forwards it, as Gmail, Apple Mail and Outlook write them, with names only and no address too, in English, Spanish and German; an attachment's name. The new words above them do. (R-92, R-97, R-98) [check: mail_filter::originals_are_cut, kb_mail::only_since_the_switch]
- AC-65. While the model answers, the account is turned off or somebody of the thread is excluded: nothing is saved. "Remember" works meanwhile, and no request to Google is made while the folder is held. (R-59, R-87) [check: kb_mail::excluded_meanwhile]
- AC-72. A fact waits; then its sender, or its label, is excluded, or its thread is in the trash at the next look, the last of 51 there: the fact is gone and no "accept all" saves it; what waits from other threads stays. (R-104) [check: kb_mail::what_waits_goes_with_its_cause]
- AC-66. An account turned off, disconnected, or counted and not turned on leaves none of its addresses, labels, ids or waiting facts in `knowledge.sqlite3`, by a search of the file's bytes; those of another account stay. [check: kb_mail::nothing_is_left]
- AC-67. The count gives the figures of an invented mailbox of 900 threads, by reason, with no text asked and no model called; the switch cannot be turned on before it, the line beside the switch and the one beside Count are there, and the first names the provider. (R-99) [check: kb_mail::the_count, e2e::learn_from_mail_counts_first]
- AC-68. A thread with a message 3 hours old is not read, at 4 hours it is. After 5 days off, or 5 with the month's limit reached, those days are looked at and no piece is sent twice; a message left empty is not fetched again. [check: kb_mail::when_quiet]
- AC-69. A thread held back for approval shows no card, is not read, and Settings says it. An error that quotes a mail leaves none of it in the log. [check: kb_mail::held_back]
- AC-70. In the app, on the test rig: a thread he wrote in gives a fact with its mail as source. A no-reply notice, an excluded sender, a newsletter from a known address, and three automatic notices in a thread he once answered send nothing to the model's stand-in. (R-94) [check: e2e::learn_from_mail]
- AC-71. AC-45's paid measure, on invented mail, passes before *save directly* can be chosen. The owner's to start.

The criteria of meetings and deep tasks come with their slices, from sections 4 and 5.

## 9. Slices

| | What | Size | Needs |
| --- | --- | --- | --- |
| A | Learned: what waits, accept, Undo, Wrong; the switch for questions | L | The stack merged |
| B | R-96 and R-98 in the filter; the live check of section 7 | S | An OK for the live check. Touches no mail of his |
| C | The mail adapter, the count, the shared loop | M | B and **his yes to OPEN 1** |
| D | Mail in Settings, with the count and "Leave out"; the card of the first days | M | A, C |
| E | Meetings | L | A, 0.4 out, his yes or the test |

## 10. How it could fail

| Why | What holds it |
| --- | --- |
| Mail he wanted out goes to a model | Accounts by name, exclusions asked first, compared loosely, checked over the whole thread, and again at the call |
| Money spent on notices | R-94 uses no model; AC-70 plants them |
| It learns little, since it only reads people he answers | The count shows how much stays out and why; #1367's rule by sender can let one in |
| A mail plants a false fact | From strangers nothing is read. From somebody known it is one fact, with its mail beside it and Undo; instructions are data (R-55, AC-40) |
| He never turns it on | The count is the first thing he sees, before any promise |

## 11. What the reviews changed

OPEN 1 now says all that he would agree to. The subject is not a title any more: it would have been sent and logged even when older than the switch. What waits can be found again by person and label. Google is never asked while the folder is held. Automatic notices inside a thread he answered cost nothing.
Marks of an original are found by shape and not by words of two languages. The account has two states, so the count is before the switch and after the yes. The first fill of "writes with", the whole look and the order in Settings were not said.

**Follow-ups, not blocking:** `googlemail.com` and `gmail.com` are the same address; excluding one's own address leaves out everything, which the count should say; a saved fact does not show that its mail was deleted since; mail deleted for good is not in the trash, so what waits from it stays, in sight and refusable.
