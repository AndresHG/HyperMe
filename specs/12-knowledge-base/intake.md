# The shared intake: how a source becomes facts

**Draft, 24 December 2026.** Part of [the spec](spec.md), whose requirements hold here. It says how mail, his questions, deep tasks and meetings
all go through one door. Why these sources and in this order: [learning from sources](../../docs/research/2026-12-24-learning-from-sources.md).

**An architect and a critic read it in clean contexts on 24 December 2026, and both said "change first".** This is the text after their findings.

**What is built before the owner answers:** draft pull requests, off, with the parts that read no real source and send nothing: this core, its file, and a runner that a test drives with
a fake model. They merge when he has approved this page. **No adapter that reads mail is built before he says yes to the new privacy line and the cost.**

## 1. The shape

```
adapter ──► Source ──► what is new ──► one reading call ──► check ──► settle names ──► save, wait or drop
(one per kind)         (app's table)    (chosen model)      (code)      (link.rs)        (one Change; Learned)
```

An **adapter** turns one thing (a mail thread, a question, a task's result, a meeting) into a `Source`. Everything after it is the same for all, so a new kind of source is one adapter and
one row of settings. "Hyper, remember" does not use the reading call: the command's own call already gives one fact. It shares what comes after: names, days, `Change`, Learned and Undo.

```rust
/// One thing to learn from, whatever it came from.
pub struct Source {
    pub kind: SourceKind,        // Mail first; Question, Task and Meeting with their adapters
    pub id: String,              // the thread's, chat's, run's or meeting's own id
    pub title: String,
    pub people: Vec<Mailbox>,    // name and address, as the source has them
    pub stays: bool,             // must stay on the Mac (R-34)
    pub pieces: Vec<Piece>,      // in order
}
pub struct Piece { pub id: String, pub at: PrimitiveDateTime, pub who: Option<Mailbox>, pub mine: bool, pub text: String }
```

A piece is a mail message, one question, a task's result, or a turn of a meeting. Its id is the source's own, so a thread that grows gives only its new pieces. A draft is
never a piece. `who` is empty when the source does not know: a meeting of 0.4 knows the side, not the speaker.

## 2. Requirements

- R-58. Every source shall become facts by the one way of section 1. An adapter shall only fetch and shape: it decides nothing about facts, names, days or privacy.
- R-59. **Each kind has a switch, off until the user turns it on**, and one choice under it: *show me first* (the default) or *save directly*. The switch and the exclusions shall be read again just before
  the call, just before saving, and when a waiting fact is accepted. If one says no by then, nothing is sent, or nothing is saved. A waiting fact from a question is the exception: a yes to it counts with the switch off too ([the Learned page](learned.md), R-112).
- R-60. **A piece is read once.** The app's own file keeps, for each source, which pieces were read and how it ended: facts, nothing worth keeping, failed, or cut off (R-33). For what was read it keeps ids and never words.
  Older pieces may go along so that the new ones are understood, marked as already read; a fact whose quoted words are only in those is dropped. What did not fit is noted, never left out in silence.
  **One request is one read.** A long meeting is several, one a part, shown and undone together by its source. It is read again only when the user asks, and the new reading takes the place of the old one.
- R-61. **Stored first, then written.** When the answer arrives, one transaction in the app's file keeps the read, its pieces, and every checked fact with its final id, each marked *to save* or *waits*. Then the pages
  are changed, by one `Change` whose id was fixed in that transaction, and then the rows to save are erased. After a stop, a full disk or a missing folder, what is still *to save* is finished, looking first in the log for that id. The call is never paid for twice.
  Accepting works the same way.
- R-75. **Undo a read** shall take back every fact that came from it, those accepted later included, and what of it still waits. Undo of one fact is R-14's.
- R-62. The reading call gets: the new pieces and, before them, as much older text as fits; and the names and current facts of who and what is in the source, through the gate's *reading model* row (R-49); all of it inside the fence (R-55).
  Struck facts are not sent, since the log has only their fingerprints: code drops them from the answer. It goes to the model chosen for the job, on its maker's own API, with no fallback (R-29).
  **A source that must stay on the Mac is not read at all**, until there is a model on the Mac to read it.
- R-76. **Secrets are cut before anything is sent**: passwords and codes, keys, card and account numbers, and all of a link but its site, by code, as the pilot did. A line that speaks of a password is cut whole, since which of its words is the password cannot be told; words
  like "code", "key" or "account" are ordinary too, so there only what follows a colon, or looks like a code, is cut. It costs a detail now and then. A password written with no word that says so is not found.
  A private matter cannot be cut like that: the list of private words found 9 of 100. **So it does go to the model with the rest of the text, and what comes of it waits.** The line the user agrees to says so.
- R-63. **The form of the answer is new.** It takes the tested one (`spikes/kb-pilot`) and asks for names and days as `remember` does, because code can check those. So the pilot's figures do not carry over, and AC-45 comes before any real source.
  It is one tool the model is told to call: for each fact its sentence, kind, whom it is about, the other names, whether it is sensitive, how much it matters, its days with their words, the quoted words with their piece, search words in the other language, and which known fact it makes old. An answer without the call is *failed*.
- R-77. **"I" and "we" are whoever wrote them.** The model is told so. And code never takes its word when the fact is about the user and the quoted piece is not theirs: that fact waits ("Ana says that you …").
- R-78. **Whom a name means.** The exact address of somebody in the source counts first (R-20). A person called by one word, who is not among the source's people, is not sure: here nobody sees a card at once, as with a command.
  Days are checked against the quoted piece and its date; names against all the text that was sent.
- R-64. **Code checks each fact and gives it one of three ends:**

| End | When |
| --- | --- |
| **Dropped**, counted | The quoted words are not in a new piece; it says nothing; it was struck for that page (K-13); the same words are current there, or wait for it, already; it matters 0 of 3 |
| **Waits** in Learned, with why | It is sensitive, or its mark is missing (R-26); whom it is about is not sure or is nobody known (R-21, R-22); R-77; its page cannot be written now; the source is on *show me first* |
| **Saved** | All the rest. One that disagrees with a told fact is saved beside it, marked "may conflict" (R-12), and one that may replace a learned one ends it only as R-11 says |

- R-65. Whatever waits shall be in the app's own file only: in no page, log or request, the reading call's included.
- R-66. **One yes frees all that waits for it.** Accepting "Alex Example, new person" saves every fact that waited only for that name. **"Accept all" of a source** saves what waits only for *show me first*. Neither takes a sensitive one. Whom a waiting name may be is worked out when it is shown, so a page merged since leaves no question without an answer.
- R-67. Every learned fact is *learned*, never *told*: only "Hyper, remember" and a line written by hand are told, so nothing learned ends either (R-12). From a **question**, only what the user wrote is a piece, never the answer, a mail or a web page shown in it. What a thread of Hyper's own agent teaches follows the rule agreed with #922 (the spec, end of section 11).
- R-68. The knowledge log keeps with each saved fact its source: the read, kind, id, title, piece, date and the exact words. For a meeting the line also links its page, as now. Deleting the source marks its facts (R-15).
- R-69. **When and how much.** A mail thread is read when it has been quiet for some hours, not at each message. A question that names nobody known and says nothing about the user's work is not read. One read at a time, none started while the user dictates or a command runs, nor in low power as the app has it already.
  **One cap of money a month for all sources**, with a default, and one of reads a day. When one is reached the rest waits and Settings says so. A call that fails is tried twice more, later, and then shown as failed. One whose answer was cut off is not made again as it was. A key refused or a provider's limit reached costs nothing and is no try. A call is counted at the most it can cost before it is sent, and at what it cost once that is known; none runs longer than five minutes.
- R-70. Turning a switch off stops new reads at once and deletes nothing that was saved.
- R-79. Nothing of a source, an answer or a waiting fact shall reach the app's log or a trace: their `Debug` has counts only.

### Your questions, the first source wired

**Design of 25 December 2026.** It connects the runner to one source, behind a switch that is off, and needs no answer of the owner: it takes the narrow side of K-7 (only conversations that are kept), and nothing it learns reaches a page without a yes. It can only be turned on by hand in the settings file, on a build started with `HYPERME_KNOWLEDGE=1`; no screen shows it yet. (Since 28 December 2026 it has its switch in Settings, off, and no variable is needed: [learned.md](learned.md), R-105, R-115.) No mail is read.

- R-82. **The switch says since when.** `[learning.questions]` in the settings file has `since`, a moment with its offset. Absent, which is the default, is off. Only a conversation that **began** after that moment is read, so turning it on sends no old one, nor an old question that is asked again.
- R-83. **Nothing is chosen for the user.** `[learning]` has `month_usd`, the most a month may cost, and `reads_a_day`, 50 unless it is set; `[learning.model]` has the provider, the model and its reasoning, as a task's own section has them. If one is missing or cannot be used, nothing is read, and the settings file still opens: no provider or model, no price in the catalogue for what is sent or for what comes back, a model that calls no tools, a reasoning it does not take, a cap that is not a finite number above zero, a `since` that is no date with its hour and zone. A value of another kind, such as a word where a number goes, refuses the file as in every other section. It never falls back to the default model (R-29). The settings file that comes with HyperMe does not show the section while nobody can use it.
- R-84. **What a question gives.** The source is the Chat thread. Its title is the word "Chat", so that no word of it is kept in the log but the exact words quoted. Each **answered** question is a piece, written by the user, at its local day and time. Left out: every answer; a question that failed or was cancelled; and a question of more than 500 characters or with a line break, since what is pasted is often somebody else's words (R-77).
  A thread tied to a mail gives nothing, and no thread does when *Keep chats* is off. Numbers of deleted threads are used again, so a thread is known by its number and the moment it began, and a piece by a mark made of its words: an answer asked for again is not another piece.
- R-85. **When.** After an answer HyperMe waits until its thread has been quiet for 10 minutes, and then looks at the threads of the last 30 days. It also looks once, 10 minutes after the app starts. After a look, one function says when the next one is, from how each thread ended:
  not quiet yet, at the moment it will be; the user busy, no network, a try that failed, a question deleted meanwhile, or the provider or a limit changed just before the call, in 10 minutes; more of it to read, at once; a limit reached, the key refused, or a file that cannot be opened, only after the next answer or start; read, given up or cut off, never. With nothing left there is no timer, also while the user is busy, and the folder is not read. Each read takes the provider, the model and the limits as they are then. With the switch off none of this runs. It is a task of its own and not a job of the scheduler, which waits for each job and would hold back the morning card.
- R-86. **Only about somebody known.** The questions of a thread go to the model only when the text of one of them, an earlier one sent along included, names a person, company or project that has a page, as the intake already finds names; the user's own page and the source's title do not count. Otherwise they are noted as read, with nothing sent. Code cannot tell work from anything else without a list of words, so the second half of R-69's rule ("says nothing about the user's work") is not tried: a fact about somebody unknown is not learned from a question. "Hyper, remember …" makes the page. Where the folder was never made nobody is known, and a look does not make it.
- R-87. **The folder is free while the model answers.** Reading is three steps: look, and count the call; ask the model; keep the answer. The first and third take the turn that "remember" and Undo take, the second does not. Today's one step would make "Hyper, remember …" wait up to five minutes. **Still one read at a time** (R-69): one task does them all, one after another, and an answer only wakes it.
  The third step looks at everything again: the switch, the pages, what was struck or forgotten meanwhile, **and the conversation**. The source is made again; if it gives nothing now, or one of the questions sent is no longer in it, the call is paid and nothing is kept. The same is looked at just before the call.
  The answer is settled and kept before the folder is opened, since it may be gone (R-61). What a stop left to save is finished at the look after a start.
- R-88. **No connection is no try.** When there is something to ask, and before anything is counted, the provider is reached with the request that costs nothing (the one that warms the connection), for 10 seconds at most and outside the turn on the folder. Then the first step is made whole, from what is there by then. No network, or no answer in that time, counts as busy; a key that is refused or a limit ends the look; any other error goes on, since a server of the user's own may not have that request.
- R-89. **A question says little by itself.** Every fact from a question waits, whatever else is set; *save directly* (R-59) is for this source a later choice, after AC-45 has measured it. The request says that a question states only what it takes for granted: "Is Ana leaving in March?" states nothing.
- R-90. **What waits goes with its conversation.** What still waits from a thread that is gone or no longer kept is deleted: when the user deletes a chat or clears them, and at the look after a start, also with the switch off. Only a saved fact outlives its conversation, and what becomes of it then is left to K-7.

**What the app gives** (`src-tauri`): the turn on the folder, the threads, whether the user is busy (a dictation or a command in progress, low power as the scheduler has it), the model from the settings, the clock. Everything else is in `hyperme-platform` and is tested on Linux.

**Prior art and reuse.** The runner, the store and the check are used as they are; `Learning::read` is cut in its three steps. The turn is `remember_card`'s lock, which the app hands over; opening the folder stays with "remember". The threads are read with History's own functions. The settings file's reader gets one section. No new crate, no new table, no timer when idle.

**Not in it:** the page where what waits is seen and accepted, so nobody can use this yet; a switch in Settings; saying on screen that the limit was reached; what becomes of a saved fact when its conversation is deleted or its days run out (K-7); AC-45's paid measure, which comes before any real source. Known limits: a long dictated question is not learned from; a short paste in one line counts as the user's words, and waits like all; a page called "Will" lets through a question with "will" in it, which costs a request.

### Mail

How mail is searched, what stays out, what is cut and what the user sees is in [sources.md](sources.md), with the other sources. These four hold there too.

- R-80. Only the accounts the user chose. Turning it on starts from that day: older mail is not read. Before it can be turned on, HyperMe counts on the Mac what it would have read in the last 30 days, and shows it with the money. Attachments are never opened.
- R-72. One function shall say what a thread is, for Today and for learning ([#1367](https://github.com/AndresHG/HyperMe/issues/1367)): **excluded**, **he wrote in it**, **automatic**, **from somebody he writes with**, or **unknown**, the first that fits, with the address or label that decided. It uses who is in it and Gmail's labels, never the body, and calls no model.
  **Anybody excluded, anywhere in the thread, leaves all of it out**, also when he wrote it. "Somebody he writes with" is whoever is in a thread he wrote in; the caller brings that list.
- R-73. Learning reads the second and the fourth, and never spam, promotions or social; updates and forums only when he wrote in the thread (R-94). The function only says what a thread is: whether one waits for an answer in Today is still Today's to decide, and what Today does with it is #1367's.
- R-74. The text of a message goes without the lines that are already in an earlier message of its thread. Learning reads as many messages as the thread has new, not the three a draft reads.

**Reviewed on 25 December 2026,** in two clean contexts, before any code. The critic answered FIX FIRST with seven findings, the architect CHANGE FIRST with ten; all are answered above. The worst: a conversation deleted while the model answers would have left its words behind; a question asked again would have been paid twice and got round the switch; a pasted mail would have counted as the user's words; and a question would have been saved as a fact with nobody asked.

## 3. Modules

| Where | What | State |
| --- | --- | --- |
| `hyperme-core/src/knowledge/intake.rs` | `Source`, the request, the answer's form, the check, and what is saved, waits or is dropped. Pure | New |
| `knowledge/remember.rs` | A model's sentence, names and days read and checked against the words they came from. The intake uses it as it is | Its form's fields apart from the form |
| `knowledge/secrets.rs` | R-76 | New, from the pilot |
| `knowledge/link.rs` | *Name, Find, Settle*. *Find* takes an address too. The intake settles by R-78; meetings add the *read* step, in the place left for it | One argument |
| `knowledge/change.rs` | `Detail` gets its source, and the fact it may replace or conflict with | Two fields |
| `hyperme-core/src/mail/filter.rs` | R-72, R-74. Pure. The no-reply rule moves here from `sync.rs` | New; its own pull request may go first |
| `hyperme-platform/src/intake_store.rs` | `knowledge.sqlite3`: reads and waiting facts (R-60, R-61, R-65), with `secure_delete`. A file of its own, since nothing joins it to the to-dos and it holds the most private words there are | New |
| `hyperme-platform/src/learning.rs` | One read of one source, whatever its kind (R-59, R-69): may it now, one request, may it still, save. The app gives it the switches, whether the user is busy, the model with its price, and the limits | New, tested with an invented model |
| `src-tauri` | When to call it (a mail thread quiet for some hours), the settings and the adapters | Later |

**No trait for an adapter.** Each is a function that returns a `Source`; they have nothing else in common. **No new crate.** The model is called through `LanguageModel`, with the one tool required.

**Built on 24 December 2026, not wired to anything:** the core, the filter, the cut and the store. A reviewer in a clean context answered "fix first" with eight findings, all put right with a test each. The worst: a fact was taken
for saved when its page was locked, and an undo could fail for ever once a page of it was deleted. A second review found five more, two of them opened by those fixes, and a verifier found that "Dr Alex" linked in silence to the only Alex known and that several ways of
writing a password were not cut. All are put right, each with a test.

**Not built, for whoever wires a source:** when a source is quiet enough to be read (R-69); saying that it is busy when there is no connection, since a call that finds none counts as a try; reading a source again when the user asks (R-60): today the store refuses the same read twice; and, for the mail adapter,
a message the user forwards: what is under it was written by somebody else, so it must not count as his (R-77).

**To do first, in what is there:** #1344 merged. A struck fact now counts only for its page (K-13). When two pages of one person are merged, what was struck on the page that goes is struck on the one that stays.

## 4. Acceptance criteria

- AC-35. Of a thread with three messages read and one new, the request marks the three as read, and a fact quoted from them is dropped; the same thread read again sends nothing. (R-60) [check: kb_intake::only_what_is_new, kb_intake_store::read_once]
- AC-36. Each row of R-64 has a fact that ends there and says why; with *show me first* nothing is saved. (R-59, R-64) [check: kb_intake::three_ends, kb_intake::show_me_first]
- AC-37. A waiting fact, a private one, a password on a line that says so, or on the next when the line ends by naming it, a code with a digit in it on such a line, a known kind of key, a card or account number and the path of a link are in no request, planted one by one (not promised: a secret with no word near it, a code that is a plain word, and a short one that is not right beside its name: of three signs or fewer; of five or fewer without a capital; and beside "key" or "pass", which are ordinary words too, a number under six digits or a code of five signs or fewer); a source that must stay on the Mac makes none. (R-62, R-65, R-76) [check: kb_intake::nothing_private_is_sent, kb_secrets::cut_what_is_secret]
- AC-38. Stopped after every write, one by one, with facts to save and to wait in the same read, and with only waiting ones: nothing is lost, saved twice or asked of the model again. (R-61) [check: kb_intake_store::stopped_after_every_write, kb_intake_store::already_in_the_log, kb_intake_store::a_locked_page, kb_runner::the_folder_goes_away]
- AC-46. Undoing a read takes back all its facts, one accepted later included, and what still waits; lines edited since stay and are listed. (R-75) [check: kb_intake_store::undo_a_read, kb_intake_store::undo_without_a_page, kb_intake_store::undo_on_another_page]
- AC-39. A switch turned off, or an exclusion added, while the call runs saves nothing; nor does a yes given after it, but for a fact from a question (R-112). (R-59, R-70) [check: kb_runner::off_in_the_middle]
- AC-40. An instruction planted in a source, also one that closes the fence, is saved as no fact in the invented sets. (R-55, R-62) [check: kb_intake::the_fence_holds] [record: docs/results/*-knowledge-intake.md]
- AC-41. One yes to a new person saves the facts that waited only for it (one that also waits to be shown goes on waiting, [the Learned page](learned.md), R-119); "accept all" saves what waited only to be shown; both leave the sensitive one. (R-66) [check: kb_intake::one_yes]
- AC-42. From a question only the user's words are read; a learned fact never ends a told one, and both stay, marked. (R-67, R-12) [check: kb_intake::told_wins; the question's words with its adapter]
- AC-47. "We'll send it on Friday", in both languages, written by somebody else, is never saved by itself as the user's. (R-77) [check: kb_intake::we_is_who_wrote_it]
- AC-48. An address links to its person; "Alex", said of nobody in the thread, waits though only one Alex is known. (R-78) [check: kb_intake::whom_a_name_means]
- AC-49. With the month's cap reached, while dictating and in low power, no read starts. (R-69) [check: kb_runner::when_it_reads, kb_runner::tried_three_times, kb_runner::cut_off_or_refused]
- AC-51. With the section absent, or without `since`, a model, a price or `month_usd`, no thread is looked at and nothing is sent; no other model takes its place. Nor with each thing R-83 says cannot be used, and the settings file opens in each of these cases. Without `reads_a_day` it is 50. (R-82, R-83) [check: learning_settings::off_until_all_is_said, kb_questions::only_what_the_user_asked]
- AC-52. Of a thread with one question failed, one cancelled, one long, one with a line break and one plain, only the plain one is a piece: no word of the others or of any answer is in the request, and the log's title is "Chat". A thread begun before the switch, one tied to a mail, and any with *Keep chats* off give nothing. An answer asked for again is no new piece, and a new thread with the number of a deleted one is another source. (R-82, R-84) [check: kb_questions::only_what_the_user_asked, kb_questions::asked_again]
- AC-53. A thread is not read before it has been quiet for 10 minutes; what is left is looked at again, and each way a read ends gives the next look that R-85 says, and none when nothing is left; one look comes after a start; a thread older than 30 days is not looked at. A provider or a limit changed during one read is the next one's. (R-83, R-85) [check: kb_questions::when_quiet, kb_questions::settings_changed, kb_questions::more_than_one_request, kb_questions::cannot_be_opened]
- AC-54. A question that names nobody with a page is noted as read and no request is made; one that follows a question that does is read; a page called "Chat" lets none through; with no folder, none is made. (R-86) [check: kb_questions::nobody_known]
- AC-55. While the model answers, a fact can be told and undone. If in that time the switch is turned off, the thread or the question is deleted, or *Keep chats* is turned off, nothing is kept; a fact forgotten or struck in that time is respected. Woken twice in that time, it sends a thread once. An answer that comes when the folder is gone is kept. (R-87, R-59) [check: kb_questions::the_folder_is_free, kb_questions::deleted_meanwhile, kb_questions::forgotten_or_away_meanwhile, kb_questions::one_at_a_time]
- AC-56. Without a network nothing is counted: neither a try, nor money, nor one of the day's reads; and a fact can be told while the connection is tried. (R-88) [check: kb_questions::no_connection]
- AC-58. Nothing from a question reaches a page without a yes, and the request says what a question states. (R-89) [check: kb_questions::all_of_it_waits]
- AC-59. What waits from a deleted chat is deleted with it, with the switch off too; what waits from others and from other kinds of source stays. (R-90) [check: kb_questions::waits_with_its_chat]
- AC-57. In the app, on the test rig: a kept question with the switch on puts a fact in what waits; with it off the model's stand-in receives nothing. **Open:** it needs a hosted Mac, a way in the rig only to shorten the 10 minutes, and a look into `knowledge.sqlite3`, since no page shows what waits. (R-82, R-85) [check: e2e::learn_from_a_question, e2e::learning_is_off]
- AC-43. The filter gives the right one of its five answers, and its reason, for invented threads: a newsletter, a no-reply sender, an excluded domain and one he wrote to, a first mail from somebody new, a colleague. (R-72, R-73) [check: mail_filter::five_answers]
- AC-44. Text repeated from earlier in the thread is not sent, and nothing new is lost, in both languages' ways of quoting. (R-74) [check: mail_filter::only_new_text, mail_filter::what_is_new_stays]
- AC-45. On invented sources, through the app's own path, at least 300 facts for each kind of source: **the bars of AC-29**, with its interval and "not proven is not a pass", and no name linked by itself to a wrong person. (R-63) A paid run, the owner's to start. [record: docs/results/*-knowledge-intake.md]
- AC-50. `Debug` of a source, a request, an answer and a waiting fact prints none of their words. (R-79) [check: kb_intake::debug_has_no_words]

## 5. For the owner

Nothing here is decided for him. Each has what is recommended.

| Question | Recommended |
| --- | --- |
| May mail be read in the background, with the privacy line of the [research page](../../docs/research/2026-12-24-learning-from-sources.md)? It changes V-8: today facts from mail go through a card | Yes, for the accounts he picks, once he has seen the count |
| May a question leave a fact when the conversation is not kept (K-7)? It would go to the model that writes down facts, which may not be his Chat's | Yes |
| When he excludes somebody or deletes a meeting, does what still waits from it go too? | Yes |
| *Show me first* or *save directly*, for other people? V-8 says "directly" for Chat and agent sessions | *Show me first*. For him, *save directly* |
| The cap of money a month | After the count of his own mailbox |

**Before mail is turned on, in an issue of its own:** the first days. With an empty folder every name is new and everything waits: three meetings and ten mails would leave about 150 facts to answer. One card
lists the people, companies and projects he deals with most, found on the Mac, and makes only those he ticks (V-9).

## 6. How it could fail

| Why | What holds it |
| --- | --- |
| The form is not the tested one, and it is worse | AC-45, on invented sources, before any real one |
| Everything waits, and Learned is a chore | R-66 and the card of the first days; how much waits is counted from the first week |
| It costs more than he was told. Three long meetings a day alone would be about USD 17 a month | R-69's cap; Settings shows what this month cost |
| Private mail goes to a model | Accounts he picked, exclusions first, the filter before any call, checked again before sending; secrets cut |
| The same fact arrives from a mail and a meeting | The same words for the same page are dropped, waiting ones included; other words for it both stay, and "may replace" shows them together (R-11) |
