# A line deleted by hand, and the synced folder

For [the spec](spec.md), R-7, R-8, R-16, AC-6 and AC-33. Issue #12. 1 January 2027. **Draft, fifth version, read by an architect (three times), a
critic and the design gate; what they found is in it. Shown to the owner on
1 January 2027 as default and veto; no veto yet.**

Today a line that the user deletes on its own page stays on the other pages that show it, may be proposed again, and its words stay in
HyperMe's log with no Forget to press for them. 0.5 is not released before this is right.

**The smallest thing that works:** only a fact that is gone from the files. Lines typed, reworded or moved by hand are read as they stand,
as today; the rest of R-16 stays in #1686.

## 1. What the user sees

- R-140. HyperMe looks when Knowledge is opened or clicked, at Forget, and when it learns. Not at "Hyper, remember …", which has somebody waiting and needs nothing of it. No watcher
  and no timer (R-5).
- R-141. **A fact whose line is gone from its own page, and is on no other as its own,** goes from the pages that show it too. If it was
  current, it is not proposed again for that page (K-13); one that was in History may come true again, so it may be learned again, as today. It stays in Knowledge, in its
  day, struck through: "Not on its page any more. HyperMe's log still has the words." It does not say who took it away, since a sync service can. A copy
  that the user reworded is theirs and stays, and the row says so: "Not on the page of Acme any more. Beta Studio still says it in other words.
  HyperMe's log has the words." It has two things to do, under the sentence, in this order:
  - **Put back** (not "Undo", which on the other rows takes a fact away): the line goes back to its page as HyperMe last wrote it, and private if HyperMe ever saw the mark there since, also when the user took it off in the file (R-26), and may be learned
    again. If the page cannot be written, the row stays, names it, and it can be pressed again. Words of the user's on another page stay, and do not stop it.
  - **Forget…**: its usual card.

  After the sentence the row says which of the two it will be, always: "If you put it back, it will be marked private." or "If you put it back, it will not be marked private."
  A mark that HyperMe never saw does not come back; nothing is made private just in case, and there is no button for it. The coordinator asked the owner on
  1 January 2027: "If Hyper never saw your private mark, how does it bring the fact back?"
  - "As it saw it", recommended: the fact comes back just as Hyper last saw it. Before the press the row says whether it will come back private or not. In this case it would come back without the
    mark, and they would have to put it on.
  - "Always private": with no mark noted, the fact comes back private just in case. It never fails to the bad side, but each ordinary fact brought back needs one more press to take the mark off.

  They were told before they answered that it need not be rare: HyperMe looks at the pages only when Knowledge is opened, searched or clicked, and, with learning on, which ships off, after Chat
  questions and at start. Days or weeks can pass between two looks. They answered **"Como lo vio"**.
  The opened fact says the same: "Was on the page of Acme", the very sentence of its row, the other page included, Put back and Forget….
- R-145. **It is told at the top of Knowledge, not only in its day,** which may be months down: "3 facts are gone from your pages, but HyperMe's log
  still has their words." and **Review**, which shows only those, under "Showing 3 facts gone from your pages" and **Show all facts**. It is the last of the lines at the top,
  after any fault. It goes when none is left, and Review goes back to the whole list then. Search in Review looks only in them. It does not count in Home's dot.
- R-146. **A line that comes back is a fact again, whole.** At home again on any page, its own or another, and in the same words or others: it may be learned
  again, the pages that showed it show it again from where it is now, and the line itself is not touched. A page whose line the user had taken off before
  stays without it, here and after Put back. A forgotten fact is never brought
  back so: R-128 alone tells it. This is how a line cut from one page and pasted on another a minute later ends.
- R-142. **A fact whose whole page is gone** stays in the list, also when another page still shows it, and is not struck through: "Its page is not in the folder. HyperMe's log
  still has the words." It has Forget… only. Nothing else is done to it, since the page may still be syncing (R-7); if it comes back, the fact is as before. This wins over R-141 when the
  line went first and its page after. It is not said while a page with a broken header is there that HyperMe cannot place, since that may be it. It is not counted in the line of R-145: the one about the missing page, which Knowledge has today, tells it.
- R-143. Nothing counts as deleted while the text of any page cannot be read, since the line may have been moved there, nor on a Mac that only reads
  (R-6). Knowledge then names the page: "The page of Acme cannot be read, so Hyper cannot tell if lines were deleted.", in place of "One page or fact cannot be read", with Show in Finder. A page whose header is broken can be read and is searched as the
  others; only the facts whose home it is are left alone, and it is not said to be missing. A note of the user's own, with no header of ours, stops nothing.
- R-144. When the folder is in a place that a service syncs, the row **Folder** in Settings → Knowledge says: "This folder is in
  iCloud Drive, so your facts may be copied there, private ones and HyperMe's log included. Anyone or any app with access to that account can read them." The same
  with Dropbox, Google Drive, OneDrive or Box, and "This folder is in a place that a cloud service syncs, so…" for another one in the folder macOS has for them. Where it does not know, it says
  nothing; it never says that the folder is not synced. Desktop and Documents are in iCloud Drive when the user has them there. The folder is always `~/HyperMe`, so this is for who made it, or a folder above it, a link.

**Why the log is not cut by itself.** A line can go by a slip in an editor, or when a service keeps an older copy. Words cut from the log
cannot come back, and they may also be in chats and dictations, which only Forget's card shows. For the same reason there is Put back.

## 2. How it works

**Where each fact should be is read from the log.** For each fact, its last place at home (not "From other pages"): the last edit's `to`,
or a page made or brought back by a change that has it; within one change, those pages
count after its edits, as when a merge is undone. A fact is *expected* there when that edit has a `to`. It is **not** expected when:

- the last edit took it away (Undo, a merge);
- it is named in a `forgot` change, `before` included: R-128 alone looks after those;
- that change says it left that page as it was (`left`). Which of its edits were not made is not known, so nothing is said of any.

**It is gone** when its page is there and can be read, every page can be read, and its id is on no line of any page outside "From other
pages" (`names_fact`, so a line in a block of code, under a renamed heading or on another page is not gone), and no line without an id under Now or History of
**its own page** has its words (an editor that drops ids). Not on other pages: the same words there, or a copy that lost its id, would hide a real deletion for good.

**What is done is an ordinary change, one for each fact, with a mark, `by_hand`, that tells it from an Undo of the user's:** an edit at home from that line to nothing, which the page already says
(`Applied::Already`), what `spread` adds to take it off the other pages, and `struck` when the line was current. So Forget
already cuts it, `not_gone` already counts it, `store.undo` already puts the line back and lifts the strike, and the next look finds the fact not expected.

**Its edit at home never writes.** When the line is on the page after all, put back between the look and the write or during a stop, `commit`
refuses the change, and `recover` leaves home and the other pages alone and marks it done with that page in `left`, so it does not count. A fact whose change is refused waits for the next look; the work that looked goes on.

**One function,** `deleted::look`, called after `recover` in `IntakeStore::finish`, and before `struck` is read
in learning, so that a line deleted while the model answered is not learned again. With nothing gone it writes nothing. It gathers the ids
at home once, page by page, and uses `names_fact` only for the few that are not found. The count for
Home does not call it (R-122). If it fails, the work that called it says why, as when the folder cannot be read.

**Little is in memory at once (#1689).** The look reads the pages and the log one text at a time. Of a fact that is at home on no page it
keeps numbers only: its page, the place in the log of its last line, and whether it was seen as deleted. Then it reads again the log lines of the few
that are not as the log says, and the pages once more, so a line counts as gone only when it is absent in both looks. The list uses the same table
(`knowledge::deleted::Places`) and reads the words of the rows it shows. Opening Knowledge therefore reads the log and the pages once more than without this, with nothing gone too; AC-110 says what that costs.

**A line that is back:** a fact whose last change saw it deleted (`by_hand: deleted`) and that is at home on a page. The look writes a change of its own (`by_hand: back`) whose `undoes` names the
one that saw it go, which lifts the strike, with an edit at home from nothing to the line as it stands, and what `spread` adds to the other pages. That edit never writes either: anything but
`Already` is refused, and a stop leaves it in `left` with the other pages untouched. A fact named in a `forgot` change, `before` included, is skipped. With two lines at home, on two pages or in two wordings, nothing is
spread, since it would mark a line of the user's: only the strike is lifted. The id of a change has its time, so a line that goes and comes back with a sync service only makes the log longer.

**In the list,** a fact that is at home on no page has a row when its last change saw it deleted (R-141) or its page is missing (R-142), with the words of its last line. A later
change that left its home page as it was does not count, so a Put back that could not write hides nothing. The row's Put back is
`store.undo` of that change, not `undo_fact`, which is for what a read brought.
`forgetting::look` takes its page and words from there when no page has it.

## 3. What can go wrong

| Fault | What holds it |
| --- | --- |
| A fact counts as deleted when the user did not delete it | The rules above all lean to "not gone". A random test: after any run of remember, replace, Undo, Wrong, merge, relink, private mark, Forget and learning, with pages locked and a stop after any write, and no edit by hand, nothing is ever gone. And there is Put back |
| A service keeps an older copy, and lines go by it | They count as deleted: no rule can tell. Each has Put back, and is whole again by itself when the newer copy comes (R-146) |
| A file of iCloud that is not on the Mac yet | If it cannot be read, nothing counts as deleted. How long a read may wait for it is tried on a hosted Mac first |
| Many lines deleted at once | One change each, so each has its Put back, written in one turn and timed (AC-110): about 3 s for 200 on a Mac of our own, and under 1 s on a hosted one, once. It runs off the app's own threads. The Knowledge page, and a card of "remember" being saved, wait for it; a dictation takes no lock of it |
| More facts than AC-110 and the memory test have | **Known limit.** With 10,000 facts the page needs 979 KB at once, under the 1,024 KB the test allows; with 20,000 it needs 1,500 KB, which is over it. The list of 24 bytes a fact doubles its room when it is full, at about 16,000 facts, and holds the old and the new one while it does. It is freed after each reading |
| The user typed `#private` on a line in the file, deletes the line and presses Put back | Each look says in the log which facts the user marked, by their ids, and the line comes back with the mark. Marked and deleted between two looks, HyperMe never saw the mark: the line comes back without it, and its row says so before the press (owner, 1 January 2027) |
| A copy on another page cannot be written | `left`, as for any change: the row names the page |
| HyperMe stops between the log and the other page, and before it opens again the user puts the line back and takes the other page's off | The other page gets its line again: the log cannot tell who took it |
| Another page could not be written when the line was deleted, its row says so, and the user takes that copy off by hand; later the line comes back | The copy comes back with it, for the same reason (#1686) |
| A card of "remember" says "Replaces: …" of a fact that is now gone | The key checks that both are still there, and says it changed |
| Forget of a fact on a missing page, and the page comes back | R-128, as today |

## 4. Not here (#1686)

An id for a typed line, other pages that still show a line as it was before it was reworded, two copies edited in different ways,
"deleted, or still syncing?", the suggestion to mark a typed line private, summaries, "Forget all of these". Choosing another folder.

## 5. Acceptance criteria

- AC-104. In the app: a fact that two pages show, its line deleted by hand. When Knowledge is opened the other page has lost it, and the row says
  so. Put back puts it on both again. A fact taken back with the ordinary Undo has no such row. Deleted again, and Forget: no file of the folder and no log has its words. (R-140, R-141) [check: e2e::deleted_by_hand]
- AC-105. The same words of a current fact, from a question, are not proposed for that page again, also when the line goes while the model answers; after
  Put back they may be. (R-141) [check: kb_deleted::not_proposed_again]
- AC-106. With one line truly deleted beside each, which is seen, except in the two that hold all back. Not gone: moved to another page, in a block of code, under a renamed heading, reworded, its id dropped, a page that cannot be
  read, a Mac that only reads, an Undo or a merge that took it away, and a forgotten one whose page comes back. Nothing is written. (R-143) [check: kb_deleted::not_gone, kb_deleted::not_gone_by_our_own, kb_deleted::all_held_back, kb_deleted::forgotten_while_its_page_is_away]
- AC-112. A line that comes back after it was seen as gone: on its page, on another one, and reworded. It is at home there untouched, the other pages show it, its words may be learned again, and the
  row is an ordinary one: its Undo takes it from where it is, but one that came back with anything in it changed, its day or its mark included, is the user's, and Undo says "Edited since" and changes nothing. It comes on two pages: neither line is touched. It goes again before the write, or in a stop: it is not written. It was forgotten: nothing is written. (R-146) [check: kb_deleted::comes_back, kb_deleted::comes_back_with_a_small_edit, kb_deleted::a_copy_taken_off_stays_off, kb_deleted::a_mark_on_the_other_page_comes_back, kb_deleted::back_without_its_mark, kb_deleted::comes_back_twice, kb_deleted::goes_again_meanwhile, kb_deleted::forgotten_and_back]
- AC-116. A `#private` typed on a line in the file is known once Knowledge was opened: the line, deleted and put back, has it, and its row says Private. So does the line on the other pages. It is said once in the log, with no words, also while another page cannot be read. Put back keeps it also when the user took it off in the file before they deleted the line: no edit takes it off (R-26). While the line is there, it is read as it stands (#1686). Undo still says "Edited since", and after Put back too. The row says before the press whether the line comes back marked private, in both cases, and so it does; also when HyperMe never saw the mark. It is said of the fact's own page: a mark that only another page's line had comes back there. A press on a row that said otherwise than what would be written changes nothing: the row says "It changed meanwhile" and shows what is so now. (R-141, R-26) [check: kb_deleted::a_mark_by_hand_comes_back, kb_deleted::each_mark_by_hand_is_known, kb_deleted::a_mark_beside_their_own_words, kb_deleted::no_undo_of_their_mark, kb_deleted::a_mark_never_seen, kb_deleted::a_row_that_said_otherwise, kb_deleted::a_mark_only_on_the_other_page, pages::knowledge-gone, e2e::deleted_by_hand]
- AC-113. A fact older than 60 newer ones is deleted: the top line counts it and Review shows it. (R-145) [check: kb_deleted::told_at_the_top, pages::knowledge-gone]
- AC-114. A copy that the user reworded is byte for byte as it was, except for the private mark that HyperMe keeps equal, and the row names its page. A note with no header of ours stops nothing; a broken header at home says neither "gone" nor "not in your files"; a page that cannot be read is named. (R-141, R-143) [check: kb_deleted::their_own_words, kb_deleted::what_holds_it_back]
- AC-115. Each button says its fact ("Forget: Pays in 30 days"), a press on it does not open the fact, and when its row goes the keyboard goes to the next one, or to Show all facts. The top line is
  told to a screen reader. The sentence has the full text colour. Pictures in light and dark, at 720 × 480, with one fact and with every line at the top at once. (R-141, R-145) [check: pages::knowledge-gone]
- AC-107. After any run of HyperMe's own changes, and a stop after any write, nothing is gone; and after a merge is undone, a line deleted by hand is still seen. [check: kb_deleted::any_run, kb_deleted::stopped_after_every_write, kb_deleted::any_change_stopped, kb_intake_store::stopped_after_every_write, kb_deleted::after_a_merge, kb_deleted::deleted_before_its_page_went]
- AC-108. A page deleted whole: its facts say so and can be forgotten, another page that shows one of them still does, another page's deleted line is still seen, and when the page comes back they are as before. (R-142) [check: kb_deleted::a_whole_page, kb_deleted::forgotten_while_its_page_is_away]
- AC-111. The line is put back by hand between the look and the write, and during a stop: it stays, on the other pages too. Put back on a page that cannot
  be written: the row stays, its words can be forgotten, and a second press works once it can. (R-141) [check: kb_deleted::put_back_meanwhile, kb_deleted::changed_over_a_stop, kb_deleted::put_back_beside_their_own_words, kb_deleted::undo_cannot_write, kb_deleted::forgotten_after_it_could_not_be_put_back]
- AC-109. A folder that is a link into iCloud Drive, and into each service's own place, shows the warning with its name; the usual folder
  shows none. (R-144) [check: kb_page::a_synced_folder, pages::knowledge-settings-synced, e2e::a_synced_folder]
- AC-110. The look takes under 100 ms with 10,000 facts in 300 pages and nothing gone, and under 5 s with 200 lines gone at once, on a hosted runner; "Hyper, remember …" said meanwhile waits and is done. [record: docs/results]
  **Not passed, accepted by the owner for 0.5 on 2 January 2027: one time is over** (1 January 2027, a hosted Mac). With nothing gone, the first look took 126, 143 and 223 ms; the next ones 50 to 57 ms. With 204 lines
  gone, 0.63 to 0.82 s. Why the first one takes longer is not known, and the limit stays ([#1719](https://github.com/AndresHG/hyperme/issues/1719)). Nobody has measured the first look after the Mac starts. [Numbers](../../docs/results/2027-01-01-knowledge-at-rest.md)

## 6. Prior art and reuse

The log, `spread`, `commit`, `undo`, Forget and the list, unchanged or with one more case. `copies::by_hand` stays for #1686: using it now would need
a full record of what each page had, and the architect found seven ways for that record to be wrong. No new crate. For the synced place: the folder's real path, compared with the
folders macOS gives those services (`~/Library/Mobile Documents`, `~/Library/CloudStorage`) and the older ones (`~/Dropbox`, `~/Google Drive`, `~/OneDrive`, `~/Box`).
