# Learning by itself: mail and the other sources

**Draft, 27 December 2026. Design only: nothing here is built.** Part of [the spec](spec.md). How a source becomes facts is in [intake.md](intake.md), and its rules hold here; this page says
what each source hands over, what stays out, and what the user sees. Why these sources: [learning from sources](../../docs/research/2026-12-24-learning-from-sources.md).

## 1. What waits for the owner

> **OPEN 1. May HyperMe read work mail to learn from it?** Answers put to him: yes, counting first (recommended) · yes, but show me each fact first · no, only when I ask.
>
> **OPEN 2 (K-7). May a fact, and the one sentence it came from, stay when the conversation it was said in is not kept?** Answers: yes (recommended) · only from the kept ones.

- R-91. **Before a yes to OPEN 1, HyperMe shall not look at mail for this in any way: it shall read none, list none and count none.** The count of R-99 is itself a look at his mailbox, so it comes after that yes and before
  the switch can be turned on. The mail HyperMe already reads for Today and for what the user asks does not change.

| His answer | What is built |
| --- | --- |
| 1: yes, counting first | All of section 3; *save directly* can be chosen |
| 1: yes, show me first | The same, and *save directly* does not exist for mail |
| 1: only when I ask | None of section 3 but R-97 and R-98, behind one command on one mail that is open: "Learn from this" |
| 2: yes | R-90 stays for what waits; a saved fact outlives its conversation, whichever way that ends |
| 2: only from the kept ones | As built: with *Keep chats* off nothing is read. A saved fact still stays when a kept chat is deleted later, marked "chat deleted", as a meeting's does (R-15) |

Nothing else on this page depends on OPEN 2: what is built today takes its narrow side.

## 2. The sources, in order

| | Source | What it hands over | State |
| --- | --- | --- | --- |
| 1 | His questions in Chat | Only his words (R-82 to R-90) | Built, off, no screen |
| 2 | Mail, written and received | Section 3 | This design; waits for OPEN 1 |
| 3 | Meetings | Section 4 | Waits for 0.4, and for his yes or the test of spec section 9 |
| 4 | Deep tasks | Section 5: mostly nothing of its own | With the first deep task that is not a mail |

**Learned comes before any of them is turned on**: the page where a fact shows its source and is accepted, undone or marked wrong. Without it what waits cannot be answered. So does the card of the first days (intake.md, section 5).

## 3. Mail

### What is looked at

- R-92. **Accounts by name.** Each account is chosen by the user, with the moment it was turned on. No other account is ever asked anything for this. A message older than that moment is never sent, not even to explain a newer one.
- R-93. **The search brings no words.** HyperMe asks Gmail for the threads since the last look, archived and sent ones included, in the view that has only who, when and labels: no subject and no text. It is a search of its own, since
  Today's sees only the inbox and has no recipients. From that list code decides (R-94). Only for a thread that passes is the text fetched.
- R-94. **What passes**, by `mail::filter::what` (R-72), the first that fits:

| The thread | Learning |
| --- | --- |
| Anybody excluded in it, or a label the user excluded; spam, trash, promotions, social | Never |
| He wrote in it | Read |
| Only no-reply addresses wrote in it | Never |
| Gmail files it under updates or forums, and he did not write in it | Never |
| From somebody he writes with | Read |
| From anybody else | Not read. If he answers one day, it is in the second row |

  The fourth row is new. It keeps out the notice or newsletter that comes from an address he once wrote to. What it costs is not measured; the count of R-99 shows it apart.
- R-95. **Decided twice.** A search gives five messages of a thread at most, so somebody excluded may be further back. When the text of a thread has been fetched, the filter runs again over all its messages, before anything else is done with it.
  If the answer is no, the text is dropped and nothing was sent.
- R-96. **An address is compared without its dots, its `+tag` and its capitals**, on both sides, in exclusions, in "writes with" and between the search and the thread: Google's search leaves out the dots before the @. An exclusion can then
  only catch more than was written, never less. For linking a person (R-20) the address is taken from the thread, whole.
- **"Writes with"** is whoever is in a thread he wrote in during the last 12 months. The addresses are kept in `knowledge.sqlite3`, by account, so that a look does not read a year of sent mail again. They go to no model and no log, and are erased when the account
  is turned off, disconnected, or excluded one by one.

### What is sent

- R-97. **A thread is one source**: its id has the account in it, its people are all who are in it, and each message is a piece, *mine* when it has the label of sent mail. Its title is the subject. Before the request each message loses, in this order:
  what is already in an earlier message (R-74); **everything from the mark of a forwarded or quoted original on**, since somebody else wrote it (R-77) and it may be older than R-92 allows; then its secrets (R-76). Attachments are not fetched. How many messages were cut is counted, and Learned says "part of this mail was left out".
- R-98. The mark of an original is a line that says so (Gmail and Apple Mail write one), or two or more header lines in a row (*From, Sent, To, Subject* and their Spanish forms, as Outlook writes them). Somebody who answers between the lines of an original loses those answers: a known loss.
- **When.** One look an hour while an account is on, and one 10 minutes after the start. A thread is read when its last message is 4 hours old (R-69). A look asks for the days since the last whole look, 30 at most; reading a piece once (R-60) makes an overlap harmless.
  The loop, the busy check, the network check, the money and the three steps are the ones questions use (R-85, R-87, R-88). With no account on there is no timer and no request.
- **Asked again before the call and before saving** (R-59, R-87): the account is on, nobody in the thread was excluded meanwhile, the thread is still there. A person or label excluded, or an account turned off, also deletes what still waits from it (*default; row 3 of intake.md section 5*). What was saved stays (R-70).
- **No card in the background.** When Google holds a thread back until the user approves, or a tool is off in Settings, the thread is left out and Settings says so. HyperMe never asks for that approval by itself.

### What the user sees

- R-99. **To turn it on**, in Settings, in this order: the model and the month's limit; the accounts; "Leave out" (people, domains, labels), which is asked even if left empty; **the count**; the switch. The count runs R-93 and R-94 over the last 30 days on
  the Mac, with no text and no model, and says: "I would read 40 of 900 threads, about 2 dollars a month" *(invented figures)*, and under it one line for each reason a thread stays out. The switch cannot be turned on without it. A change in "Leave out" counts again.
  The money is threads times the mean of a read, said as "about"; the limit is what protects him.
- Under the switch: *show me first* (the default) or *save directly*. Private facts and new people wait in both.
- Each account shows its last look, what it read this month and what it cost. Text of this section is checked against [DESIGN.md](../../docs/DESIGN.md) with the screens, in their slice.

### One filter for Today too

- R-100. The function is one, the decision is two. For Today, *from anybody else* must still show, and updates and forums stay out as now. What Today changes is [#1367](https://github.com/AndresHG/HyperMe/issues/1367)'s to say; R-96 goes into the shared function, so it serves both. The list of who he writes with is learning's only.

## 4. Meetings

- R-101. A meeting becomes a source when its transcript is final and the user has not said "not this one". Its people are the ones marked in it and the guests of its event; a turn is *mine* when it came from the microphone; one source, read in parts (R-30, R-60). R-28, R-29, R-32 and R-34 hold: a meeting that must stay on the Mac is not read.
- Doubtful names are asked together at the end, not one by one (owner, 24 December 2026). Deleting the meeting deletes what waits from it; saved facts stay, marked (R-15).
- **Off for the owner until** the test of spec section 9 passes or he says yes knowing the figure: 94% true (90 to 98) on four meetings.
- The names of 0.4's store are taken from master when it is there. The slice starts by reading it, not from this page.

## 5. Deep tasks and Hyper's own agent

- R-102. **A reply that a deep task wrote is not a source.** Once he sends it, it is mail he wrote and arrives by section 3; if he does not, it taught nothing. It is the only deep task 0.4 has, so no adapter is built for it.
- R-103. The first deep task that ends in something else (an answer, a summary) hands over the user's own words and the result that he kept, as two kinds of piece. A fact from the result is marked "from a task", always waits, also with *save directly*, and has to name a source the result gives.
  When the task read mail, its result is used only while that account is on. This needs the store of its threads (K-4 to K-7 of the deep-task proposal), so it goes with that spec.
- Hyper's own agent (#922): only the user's own words teach, as from questions; when the thread read mail or calendar, or its sources are not known, through the card. Agreed already (spec, end of section 11).

## 6. Prior art and reuse

| Needed | Taken from | New |
| --- | --- | --- |
| The filter, the cut of repeated text | `core/src/mail/filter.rs` (built) | R-96's comparison; the mark of an original |
| Searching and reading mail | `sync.rs`'s `read_thread` and the Google preset, as data | One search in the preset with the view without words; all messages instead of three |
| Request, check, money, waiting, undo | `intake.rs`, `learning.rs`, `intake_store.rs` (built) | One table for "writes with" and the last look |
| The loop | `questions.rs` (built) | Its look and its next moment shared by two sources, instead of a second loop |
| Settings | `config/learning.rs` | `[[learning.mail]]`: account, since, leave out, show first |

No new crate and no model in the filter. **Not chosen:** a cheap model for the threads in the last row of R-94. In the pilot, 2 of 295 facts were there. If the count shows real loss it is looked at again, with [HOW_WE_DECIDE](../../docs/HOW_WE_DECIDE.md). A library that cuts quoted mail: none well kept in Rust was found on 24 December 2026.

**What it costs the Mac:** one request an hour for each account, 50 threads a page without text; one thread's text in memory at a time. To be measured in the slice against the idle budget, in memory and CPU.

## 7. To check before code

Google's own description of its two mail tools, read on 27 December 2026 (in this session's connector, and not yet through HyperMe's client), says: the view without words has recipients and labels; at most 5 messages a thread come with a search; the dots are left out; spam is taken out before the search.
**A live check on the test account**, not the owner's, confirms the four with HyperMe's own client (`examples/test_account.rs`), needs its own OK, and comes first in the slice: R-93, R-95 and R-96 rest on them.

## 8. Acceptance criteria

- AC-60. Without an account turned on, no request about mail is made for learning, by the start, an hour passing, a count or a waiting fact. (R-91, R-92) [check: kb_mail::nothing_before_a_yes]
- AC-61. The search asks for the view without words; no text is asked for of a thread that does not pass. Of invented threads, one for each row of R-94, only the two *Read* rows are fetched. (R-93, R-94) [check: kb_mail::only_what_passes]
- AC-62. Somebody excluded who is only in the sixth message from the end of a thread that passed: its text reaches no request to the model, no file and no log. (R-95) [check: kb_mail::excluded_further_back]
- AC-63. `alex.example@acme.test` excluded: a thread with `alexexample@acme.test`, `Alex.Example+x@ACME.test` or any of them in copy stays out. (R-96) [check: mail_filter::dots_and_tags]
- AC-64. In none of these does a planted word reach the request: a message before the switch, one that quotes it, one that forwards it, in the ways Gmail, Apple Mail and Outlook write them, in both languages; an attachment's name. The new words above them do. (R-92, R-97, R-98) [check: mail_filter::originals_are_cut, kb_mail::only_since_the_switch]
- AC-65. While the model answers: the account turned off, somebody of the thread excluded, or the thread deleted. Nothing is saved, and what waited from it is gone. (R-59) [check: kb_mail::excluded_meanwhile]
- AC-66. An account turned off or disconnected leaves none of its addresses, waiting facts or looks in `knowledge.sqlite3`, by a search of the file's bytes; those of another account stay. [check: kb_mail::nothing_is_left]
- AC-67. The count gives the figures of an invented mailbox of 200 threads, by reason, with no text asked and no model called; the switch cannot be turned on before it. (R-99) [check: kb_mail::the_count, e2e::learn_from_mail_counts_first]
- AC-68. A thread with a message 3 hours old is not read, at 4 hours it is; after 5 days off, those 5 days are looked at once and no piece is sent twice. [check: kb_mail::when_quiet]
- AC-69. A thread held back for approval shows no card, is not read, and Settings says it. [check: kb_mail::held_back]
- AC-70. In the app, on the test rig: a thread he wrote in gives a fact with its mail as source; a no-reply notice, an excluded sender and a newsletter from a known address send nothing to the model's stand-in. (R-94) [check: e2e::learn_from_mail]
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
