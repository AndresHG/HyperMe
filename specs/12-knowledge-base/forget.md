# Forget: how it is done

For [the spec](spec.md), R-18, R-19 and AC-8, with R-14 and K-13. 25 December 2026. An architect and a critic read the first draft, each in a clean context; section 6 says what they changed. Both parts are built (#1431, #1463), and nothing in the app calls Forget until its card, section 7, is.

It deletes for good, so two rules come before everything else:

1. **Exactly what was shown.** What the card lists is what goes: never more. If anything differs when the user says yes, nothing is deleted and the card is made again.
2. **No copy left.** After it, no file or database of HyperMe's holds the fact's words, but for what the card said would stay.

## 1. Two steps: look, then forget

`look(fact)` does all the searching. It gives a `Plan`: what goes, what may go too, and what stays. `forget(plan)` looks again, compares the two whole, and only then erases, by the ids and marks of the plan. **Nothing is searched for after the yes**, so a stop cannot make it erase more or less.

The look also makes the cut in memory and searches what is left. Whatever still has the words is on the card, under "Stays". So a place nobody thought of is said, and not passed over.

| On the card | What it is | Chosen by the user |
| --- | --- | --- |
| **Goes** | The fact's line on every page, each shown with what it says there, since the user may have written in one; and all the log has of it: each version of the line, its exact words, search words, names, source | No: it is what Forget means |
| **Goes** | The same fact when it was told or learned before and taken back since: it is on no page, and only the log has it | No, but counted |
| **Goes** | The source's exact words of another fact, saved or waiting, when they are the same passage or hold this fact's words; and its source's title, when that holds them. That fact stays, and shows "(forgotten)" in their place | No, but each fact is shown by its words |
| **Goes** | A fact that waits for a yes with the same words about the same one | No, but counted |
| **Goes** (part 2) | In the log of commands, the row of the command that told it: words, field, fields, steps, search text, link and Undo. The row stays, with its label and outcome | No, but shown |
| **May go too** (part 2) | Other commands, dictations with their sound, ground-truth samples, single chat questions with their answer, and to-dos that hold the words, each with its date and words | Yes, each one (Q-D) |
| **Stays, and is named** | The user's own text with the same words; another fact that says the same; what HyperMe's own log still has, a page's old text for one; anything else the search above finds; a page that had it and is not in the folder now | – |
| **Stays, and is said in one line** | What this fact replaced, which is another one and stays in History; files in the folder that are no pages of HyperMe's; the mail or meeting it came from; the threads of deep tasks that Claude Code keeps (`keep_thread`, on unless the project says no), which may hold that mail; what was already sent, mails written, backups, old copies of a sync service (R-19); the same thing said in other words, which is not looked for | – |

**What "holds the words" means.** The text, folded as a name is (case, accents and marks do not count, and a link counts as what it shows), has the fact's words, in any of its versions, or its source's exact words, as a run of whole words. **Fewer than three words are never looked for**, neither the fact's nor the source's: "is out" or "yes, agreed" would name half of everything. Below that, another fact's source words go only when they are the same passage of the same piece. The card says that short words were not looked for elsewhere.
No model is asked, so something said in other words is not found, and the card says it.

**What is kept.** The fingerprint of each version of the fact with the id of the page it is on now, so that it is not learned again of the same one (R-14, K-13). The ids. When it was forgotten.

**When it cannot be done.** A page that cannot be read may have the words. A line that is where no fact is read, or with the user's notes under it, cannot be taken away without harm. Then the look stops and names the page, and nothing is touched.

## 2. The knowledge's own files (part 1)

In the log it is a change with no edits: `Change { struck, forgot }`. `Forgot` has ids and marks and never words: the fact; the same one from before; its lines, each as its page's id and a hash of the exact line with its part of the page; and which other facts lose their source's words or title.

1. What a stop left on its way is finished, as at every start. Look again and compare.
2. What waits (`knowledge.sqlite3`, `secure_delete` on) is erased. The fact itself is still there, so after a stop here the same card can be made again.
3. The change goes into the log. From here `recover` finishes it.
4. The lines on other pages go. Then the line at home, **only if no other page has the fact any more**. A line edited in between has another mark: it stays, and so does the one at home, so that the fact is still in Learned and can be forgotten again.
5. If it is at home nowhere any more, the log is written anew, whole and swapped at once. Otherwise the log stays as it is. A line that came back on another page during a stop does not keep the log: the fact is not in Learned then, and could not be forgotten again.
6. It is marked done, with the pages that still have it.

**What is taken from the log.** The fact's details. Its edits stay in their place **without their lines**: a merge is known by its first edit, and the fact another one replaced by the edit before it, so none may go or move. Its line in the whole text of a page that a merge took away or made, by the same `page::apply` that takes it off a page. A line of the log that had nothing of it is copied byte for byte.

**After it.** The fact is not in Learned. What it replaced stays in History. Undo of the same meeting or mail takes back the rest. Forget has no Undo: the card says so before the yes, and the store refuses one.

## 3. The other places (part 2)

One look over all the places, this part's and the knowledge's, and one comparison. Then these are erased, the row of the command that told it last, and then the knowledge: until the fact itself is gone, a stop loses nothing.

Every text of every table of the two databases is read, not a list of columns: what is found in a row that can be offered is offered, and what is found anywhere else is named under "Stays". So a table added later is not passed over. An item is compared whole, not only the lines shown.

- `history.sqlite3` (`secure_delete` on). Commands: known as the one that told it by the same heard words, since its Undo is cleared each midnight. Its dictation is found by `history_id` and offered like the others, also when the words are too short to look for; since the id of a deleted dictation is used again, only one that began before the command ended counts. Dictations: `transcript`, `first_text`, `instruction`, `original`, `message` and `text`, and the sound file. Chats: the question, the answer, `message` and the question's sound; a title goes only with its thread. Of the agent's chats (spec 922) also `note`, what HyperMe says under an answer, and `used`, the title of each thing an answer used: both are on the turn's page, and go with it. And `left_words`, the words a chat sent to another account: kept one by one, so they are not offered as an item. With a yes, a chat where one of them is a word of the fact, as it is or as it ever was, or of what was said, loses its list, and so does one whose list cannot be read. It then sends no more words of its own; its counts stay.
- The samples' folder, each by its name in any of its files, and a recording that a stop left without its text, since nobody knows what it says. The text goes first and the record last, so one that could not be deleted whole is offered again.
- The to-dos' database. That a deleted to-do stays in that file is a fault of today's app and is mended apart, in #1429. **Part 2 waits for it**, or the card would promise what is not so. A to-do that comes from GitHub, Linear or mail comes back with the next sync, so it is named and not offered. So are a mail's subject and first line, and an event's title. If something else is reading that file at that moment, the words leave it with the next delete or the next start, as #1434 has it, and Forget does not say so.

Never the words, by their design: the traces, the app's log, the crash notices, the dictionary. No test proves it yet, since the tests here write none of them. The check of the running app, with the card, has to search the real ones.

## 4. Reuse

`page::apply` takes a line away and `safe_write::replace_if` swaps a file. `fact::fingerprint` marks the words. `recover` finishes what a stop left. Nothing new from outside. A file that was swapped leaves its old blocks on the disk until they are used again, as any deleted file does; the card does not promise more than that. Cost: nothing at rest; one Forget reads every page and the whole log several times, with one page or one change in memory at a time (section 8).

## 5. Acceptance criteria

Parts of AC-8, in `kb_forget`:

- AC-8a. After Forget, no file of the folder and no byte of `knowledge.sqlite3` holds the fact's words, after it was told, taken back, told again, replaced, edited by hand, merged into another page and called wrong.
- AC-8b. Everything else is byte for byte as it was: other facts, notes, headings, and the lines of the log that did not have it.
- AC-8c. A page edited, or a new place with the words, between the card and the yes: nothing is deleted. So with a date changed, whose words are the same.
- AC-8d. Stopped after any write and opened again, it ends the same. A line edited in between, or copied to another page, stays, and the fact can be forgotten again.
- AC-8e. The same words are not learned again of the same page, after a merge too, and are of another.
- AC-8f. Undo of another fact, of a merge or of the whole read still brings back the right ones, and a merge that moved only this fact still leads from one page to the other.
- AC-8g. A page that cannot be read, a hidden line or notes under it: nothing is deleted, and the page is named. A page that cannot be written: the fact stays at home and in the log.
- AC-8h. Short words of the fact or its source erase nothing of another passage. Whatever still has the words is under "Stays".
- AC-8i (part 2). The other places, as in the table: what was not chosen is untouched, and what was leaves no byte.

## 6. What the reviews changed

Architect: CHANGE FIRST, 9 findings. Critic: FIX FIRST, 5. All are answered above. The first draft searched again after the yes; cleared unrelated commands and facts by short source words; took a line whose date was edited for the one shown; let the home line go while a copy stayed, after which the fact could not be forgotten; left the words with a fact that waits, which wrote them back when accepted; and missed a fact told, undone and told again.

A critic of the code (FIX FIRST, 6) found that a line the user had written in went without its words being shown; that the same words of another, whose page was not there, were taken for this fact's; and that a line that came back after the one at home had gone left the words in the log for good.

**Before part 2 is wired:** the command that asks to forget says the words too, so its own row and its dictation must keep none of them, or Forget leaves the copy it came to erase. What a recovery could not take away has to be said to the user; today it is dropped. When a page cannot be read then, the log is kept whole, and that has to be said too.

A critic of part 2 (FIX FIRST, 5) found that a sample whose sound could not be deleted was offered no more; that words at the start of a line were missed in a file left half written; and that a to-do could change between the last look and its turn.

Its verifier found no failure, and seven things without a test. Four have one now: a line that was not on the card changes; another command that was not chosen; mail, calendar and an unknown table; told, taken back and told again.

**Left for later, as issues:** the fingerprint after a merge is undone; a log that can be added to and not replaced; forgetting a fact that is on no page and was not told again; fields of a newer version in a log line that is written anew.

## 7. The card

27 December 2026. **Design; no code before the owner has seen it.** [Mockup](../../docs/ux/learned-page.html), `#forget` and `#forgotten`, invented data.

**Where it opens.** From **Forget…** in the opened fact on the Learned page ([learned.md](learned.md), R-110), as a sheet over it, and from nowhere else. **There is no spoken "forget"**: the command would hold the words, in its row and in its dictation. So what section 6 asks of such a command is not needed.

- R-123. The card has these parts, in this order, and a part with nothing in it is not there. A long list scrolls, and the buttons stay in sight.

| Part | What it shows |
| --- | --- |
| "Forget this?" | The fact, its page, and "This cannot be undone" |
| **This goes** | Each page it is on, with what its line says there; how you told it, with the day; the words of the source that other facts lose, each by its own words; how many that wait say the same, and how often it was saved before; "and what HyperMe's own log has of it, with the source's exact words" |
| **These have the words too. Choose what else goes** | Each command, dictation, sample, chat question and to-do. **Its first line says all that goes with the tick:** "The whole dictation, 5 min, with its sound"; "The whole question and its answer"; then its day. Under it, the lines that hold the words, as an extract, and **Show all** when there is more. **None is ticked.** With more than three, "Choose all" |
| **This stays** | What `plan.stays`, `shown.stays` and `plan.missing` name, each with its words and "On the page of …" or its place, without saying whose text it is. What this fact replaced, by its words: "stays in History". The mail, chat or meeting it came from, by its day. A page that is not in the folder: "If this page comes back, so do the words". When the folder has files that are no pages of HyperMe's: "HyperMe did not look in …", by name |
| One line | "Not looked for: the same thing said in other words"; when `plan.short`, "words too short to look for elsewhere"; and until meetings are one of the places, "Nothing is deleted from your meetings". Their text is in a file that is read whole, so a meeting that has the words is named under "This stays"; its sound is not listened to |
| **HyperMe cannot reach** | "What was already sent, mails you wrote, what you copied or pasted elsewhere, backups, and old copies of a sync service", and the threads of R-124 |

- R-124. **The threads that Claude Code keeps.** When the settings have a project for deep tasks (`deep_runs.projects`, also with the switch off), the card says: "Threads of your deep tasks that Claude Code kept. HyperMe does not read or delete them: open Claude Code in the project's folder to find them." It says so whatever `keep_thread` is now, since it may have been on when a task ran, and does not claim that a thread holds the words, which it has not read. With no project there, the general line ends "and what a deep task of before may have left in Claude Code". HyperMe deletes nothing of another program.
- R-125. The buttons are **Cancel**, which has the focus and is what Esc does, and **Forget**, in red, which Return does not press. While it works both are off, and neither Esc nor a click outside closes the sheet.
- R-126. **The yes is for what was on the card.** The card's content is held in Rust under a number; the page sends that number and what was ticked, never words or ids of its own. It is dropped on Cancel, on closing and after the yes, since it holds words. When something changed since, nothing is deleted and the card is made again: "Something changed. Look again" at its top, nothing ticked, the focus on Cancel and **Forget off for one second**, so that a second click does not say yes to what nobody read.
- R-127. **After it, the sheet says what is true:**
  - Nothing of what the card named has the words any more: "Forgotten".
  - Something was not ticked, or stays: "Forgotten from your knowledge", and under it "The words are still in:" with each place: 1 chat, 1 dictation with its sound, the page of Website redesign.
  - **What is known and what is not are two groups.** A place that HyperMe could not look in, or does not look in, is never said to have the words, and never left out: a page or the log that cannot be read after the yes, something waiting that cannot be read, a temporary file (R-151), a recording of the ground truth whose text is gone or that was not written whole, and the chat, mail or meeting the fact came from, whether or not its words were found. Those are under "They may also be in:", or "The words may still be in:" when nothing is known to have them. A page that the card saw the words on, and that cannot be read now, is among the known ones, and so is a page "if it comes back". A place is said once, in the known group when it is in both. The files of the folder that are no pages are named on the card ("Files HyperMe did not look in") and not again here.
  - A page still has the fact: "Not all was forgotten", each page by its name, read again then, with what its line says now, then the same two groups, "The words are also in:" and "They may also be in:". When only a page that cannot be read may have it, the log is not cut (R-128), so the log is said to have the words. **Look again** while the fact is still in Learned; otherwise **Show in Finder**, since the user has to take the line away by hand.
  - An error in the middle: what is gone for good and what is not, each by its kind and day, and whether the fact is still in Learned, which is read again and not supposed.

  The Learned page is read again each time.
- R-128. **What a stop left is said.** The log keeps, with no word of the fact, its id and which pages were left (the latest line that says a Forget is done, which needs a reader). When Learned is read, each page that still has the id of a forgotten fact, and each of those left that cannot be read, is in the line of R-113: "Not all was forgotten: Acme's page still has it", with the button of R-127. **When no page has the id any more and all can be read, but the log still has the fact's words, the log is cut then**, with the `Forgot` it keeps, as in step 5 of section 2: so it is when the user took the last line away by hand. Only after that does the line go. It comes for a missing page that is back. Nothing new is stored.
- R-129. When Forget cannot be done (a page that cannot be read, notes under the line), the card shows only why, with the page's name and **Show in Finder**.
- R-130. **No copy in the running app.** With the yes, once the comparison has passed (a yes that is refused deletes nothing and takes none of these away; it may have stopped an answer that was being written):
  - every Undo that the Learned page holds (R-120) is dropped, a discarded fact's words too;
  - "Paste last dictation" forgets its text if that holds the words;
  - a dictation or a question leaves nothing that deleting it in History or in Chat would not leave: every answer still being written, in any chat, is stopped before the comparison, with the turn on the folder held and before the other locks of R-131 are taken, and none begins until Forget has ended: a typed question waits, as a spoken summary or draft of a mail does, and any other spoken one is refused at once, with the sentence below (on the pill only "Your knowledge is changing right now · Retry", where the whole does not fit), and its sound and the reason are kept in History, with Retry (shown to the owner on 2 January 2027, no veto yet). The number of a deleted chat or question is given to no other while the app runs, and a question typed in a chat that is gone, with or without a Forget, says "Its chat was deleted" and keeps its words; one that goes to the agent begins a new chat (shown to the owner on 2 January 2027, no veto yet). When an answer does not end in five seconds nothing is deleted: "Your knowledge is changing right now. Try again in a moment."; its trace, the mail summaries nobody uses any more and what learning keeps of that chat go after they are let go of, and then an open Chat, History or panel is read again. Those functions take History's lock themselves, so Forget does not call them while it holds it;
  - it is refused while a command's card is on screen or its row is being written, since a fact just told is written in the log of commands only when its card goes: "Close the card of your last command first". Nothing is deleted then.
- R-131. **Dictation never waits for it.** The knowledge is looked through first, without the lock of History. That lock is held only for the search in it, and at the yes for its comparison and its erasing. The locks are taken in one order: **the turn on the folder, the samples, History, the to-dos**, since *Correct* takes the samples before History. What the app's shared state says, a command on screen for one, is read before History is locked, as "Paste last dictation" does.

**How it is made.** What the card says, its order and the number of R-126 are in `hyperme-platform/src/forgetting/card.rs`, on `everywhere::{look, forget}`, and are tested on Linux; the app adds two commands, the turn on the folder and R-130; the page is `home/ForgetSheet.svelte`, with the shared `Sheet`, which gets a state "busy", `Button` and check box. The built part changes in this: `Found` says whether it has a sound, how long, and whether there is more than its extract; the errors have a kind and the page's path (changed, a page in the way, stopped in the middle with what is gone, a command in the way) and are no longer only words; the look has its two halves (R-131); and the log of a forgotten fact can be cut after its change was marked done (R-128). No new crate, nothing at rest. It goes in after deliveries A and B of the Learned page, as two: the changes to what is built with `card.rs`, then the sheet.

**Criteria**, besides AC-8a to AC-8i:

- AC-91. For one fact with something in every place, the card names each, with its words, its day, its sound and all that a tick deletes; a five-minute dictation with one line that fits says that all of it goes. What the fact replaced, its source and a file that is no page are named. Nothing is ticked, and what is left so is byte for byte as it was. (R-123) [check: kb_forget_card::names_every_place, pages::forget]
- AC-92. With a project for deep tasks the card names the threads that Claude Code keeps, with `keep_thread` and the switch on and off; without one, only the general line. No file outside HyperMe's own folders is opened. (R-124) [check: kb_forget_card::claude_code_threads]
- AC-93. Something changes between the card and the yes: nothing is deleted, the new card says so with no tick, and a double click on Forget deletes nothing. A number that is not of the last card does nothing; after Cancel there is no card held. (R-126) [check: kb_forget_card::only_what_was_shown, pages::forget]
- AC-94. Return does not forget; Esc and a click outside cancel; while it works the sheet stays. (R-125) [check: pages::forget]
- AC-95. Stopped in the middle with a page that cannot be written, and opened again: the Learned page says which page still has it, and once the page can be written and "Look again" is answered, or the line is taken away by hand and Learned is read, no word is left in any page or in the log, and the line is gone. (R-127, R-128) [check: kb_forget_card::what_a_stop_left]
- AC-96. In the app, on the test rig: a fact is told, dictated and used in a chat; Forget with everything ticked leaves none of its words in any file of HyperMe's data folder and of the knowledge folder, the app's own log and traces included, and "Paste last dictation" does not paste them. (AC-8, R-130) [check: e2e::forget_everywhere]
- AC-97. A waiting fact with the same words is discarded, the saved one forgotten, and Undo asked for the first: nothing comes back. Forget while the card of "remember" is on screen is refused and deletes nothing. (R-130) An answer that ends at that moment shows no card and leaves nothing behind, and a question asked while Forget is under way sends nothing of it. [check: kb_forget_card::no_way_back, kb_forget_card::an_answer_in_any_chat_stops, e2e::forget_everywhere, e2e::forget_while_chat_is_used]
- AC-98. With one box left empty the sheet does not say "Forgotten" alone, and names where the words still are. With three ticked and the second that cannot be deleted, it says that the first is gone and the other two are not. (R-127) [check: kb_forget_card::says_what_is_left]
- AC-99. While Forget reads 2,000 pages and a full History, a dictation starts within its 50 ms; and Forget, *Correct* and "Paste last dictation" asked for at once all end. The time that History's lock is held is measured on Linux first. **Not done: the start of a dictation is not measured yet; moved to 0.6, [#1706](https://github.com/AndresHG/hyperme/issues/1706).** (R-131) [check: kb_forget_card::history_is_free; live, with its turn]

**What the reviews changed** (27 December 2026). Architect: CHANGE FIRST, 11 findings, and on a second look the order of the locks, which could have hung the app. Critic: FIX FIRST, 7, and on a second look the words that stayed in the log when the last line was taken away by hand. All are answered above. The first draft showed one line of a long dictation and deleted all of it; let Undo, "Paste last dictation" and a command's late row bring the words back; said "Forgotten" with copies left; hid what was gone after an error; and held History's lock, and so dictation, through the whole search.

## 8. In little memory (1 January 2027, [#1689](https://github.com/AndresHG/hyperme/issues/1689))

The card added 22.5 MB to the app at rest, since the whole folder and its log were in memory. An architect and a critic read the design before the code.

- R-150. **The card, the yes and the page after it read the folder in passes,** with one page or one change of the log in memory. Every pass has to read the same bytes. When one does not, there is no plan, since a plan made of two folders could leave a copy: the card says "Your knowledge is changing right now. Try again in a moment.", and at the yes it is made again (R-126). The log is cut from one file into another, line by line.
- R-151. **What has the words and cannot be erased is said, in three more places** that the first version did not look at: the name of a page's file, and the names of pages in the log; what comes to a page or to the log while the yes is at work, for which the folder is searched once more after the erasing (a page that had the words and left the folder meanwhile is named too: "The page of Ana Ruiz, if it comes back"); and a temporary file of HyperMe's own that a stop left and that cannot be removed: "A temporary file of HyperMe’s that could not be removed. It may have these words." Nobody looks inside it, so after the yes it is among those that may have them (R-127). The two new sentences went to the owner as default and veto.

Criteria:

- AC-120. On a folder of 10,000 facts the card, the yes and the page after it each have under 1,024 KB more in memory at once, for a fact on its page, one that is gone from it and one that was saved before. (R-150) [check: kb_memory]
- AC-121. On a folder with every hard case, the plan for each of its facts is the one written down, field by field. A folder that changes between any two passes gives the plan of how it ended, or none. (R-150) [check: hyperme-platform, forgetting::tests]
- AC-122. Each of the three places of R-151 is named, and the sheet does not say "Forgotten" alone while one has the words or may have them; what may have them is never said to have them. (R-127, R-151) [check: forgetting::tests::known_and_not_known_are_apart, what_cannot_be_read_after_the_yes, kb_forget_card::its_source_may_have_the_words, recordings_that_nobody_can_read, the_log_stays_with_a_page_that_cannot_be_read, a_name_with_the_words, words_that_come_during_the_yes, a_page_that_leaves_during_the_yes, a_temporary_file_that_stays, pages::knowledge-forget-names, pages::knowledge-forget-may, pages::knowledge-forget-changing]
