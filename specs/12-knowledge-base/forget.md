# Forget: how it is done

For [the spec](spec.md), R-18, R-19 and AC-8, with R-14 and K-13. 25 December 2026. An architect and a critic read the first draft, each in a clean context; section 6 says what they changed. Nothing in the app calls Forget until both parts below are in.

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

- `history.sqlite3` (`secure_delete` on). Commands: known as the one that told it by the same heard words, since its Undo is cleared each midnight. Its dictation is found by `history_id` and offered like the others, also when the words are too short to look for; since the id of a deleted dictation is used again, only one that began before the command ended counts. Dictations: `transcript`, `first_text`, `instruction`, `original`, `message` and `text`, and the sound file. Chats: the question, the answer, `message` and the question's sound; a title goes only with its thread.
- The samples' folder, each by its name in any of its files, and a recording that a stop left without its text, since nobody knows what it says. The text goes first and the record last, so one that could not be deleted whole is offered again.
- The to-dos' database. That a deleted to-do stays in that file is a fault of today's app and is mended apart, in #1429. **Part 2 waits for it**, or the card would promise what is not so. A to-do that comes from GitHub, Linear or mail comes back with the next sync, so it is named and not offered. So are a mail's subject and first line, and an event's title. If something else is reading that file at that moment, the words leave it with the next delete or the next start, as #1434 has it, and Forget does not say so.

Never the words, by their design: the traces, the app's log, the crash notices, the dictionary. No test proves it yet, since the tests here write none of them. The check of the running app, with the card, has to search the real ones.

## 4. Reuse

`page::apply` takes a line away and `safe_write::replace_if` swaps a file. `fact::fingerprint` marks the words. `recover` finishes what a stop left. Nothing new from outside. A file that was swapped leaves its old blocks on the disk until they are used again, as any deleted file does; the card does not promise more than that. Cost: nothing at rest; one Forget reads every page and the whole log twice, and has the log in memory while it does.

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
