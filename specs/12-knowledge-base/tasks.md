# Slice 1: the order of work

For [spec 12](spec.md). Written 23 December 2026. **No code is written until slice 0 passes its rule**
([the rule](../../docs/results/2026-12-23-knowledge-spike.md)).

## Slice 0: what the two outside projects taught

Read on 23 December 2026; nothing is copied, so `NOTICE.md` needs no line.

- **Rowboat** (Apache-2.0, `b99a35b`, `apps/x/packages/core/src/knowledge`). It finds changed files by time first,
  then by a hash of the content (`graph_state.ts`), and undoes by keeping the whole folder in git
  (`version_history.ts`). It has no plan written before a change, so in what was read a crash between two pages
  leaves one changed. Taken: after size and time say "changed", compare the content before reading a page again.
  Not taken: git, which keeps forgotten words in its history (R-18).
- **ai-memory** (MIT, `4f4a1df`, `companions/ai-memory-wikisync/src/atomic.rs` and `page_file.rs`). It writes to a file with
  a random name, created new, in the same folder; syncs it; renames it; then syncs the folder. A fixed name such
  as `page.md.tmp`, which our code uses, can be a link planted by someone who shares the folder. Taken: that
  order, and the random name, through the `tempfile` crate (MIT or Apache-2.0, already in `Cargo.lock`).
  Its header reader refuses any key it does not know; ours must keep them (R-4).

## Where it lives

- `hyperme-core::knowledge`: pages, facts, names, the plan of a change. No files, no clock, no network.
- `hyperme-platform::knowledge_store`: the folder, the log, the index, recovery.
- The app: the command's card, Learned, the pages.
- Off by default, behind one switch read in one place, as the native quick panel is (`HYPERME_NATIVE_PANEL`).
  With it off no folder is made, `remember` is not in the tools the model is offered, and nothing shows.

## Steps

Each starts from its failing tests and is a commit that passes by itself.

| # | What | Proves | Reuses | New |
| --- | --- | --- | --- | --- |
| 1 | One write that is safe on disk; `config_file`, `sample_store` and `bubble_place` move to it | Their own tests | Their write-and-rename | `tempfile` as a dependency |
| 2 | Pages read and changed a line at a time; the log; recovery | AC-1, AC-3, AC-4 | – | `serde-saphyr`, to read headers |
| 3 | The index: rebuilt whole, or only the lines that changed | AC-2 | `rusqlite` as the app has it | `frostem`; its own SQLite file |
| 4 | Who a name means | AC-9, AC-10 | The commands' `folded_words`, `strsim` | – |
| 5 | Facts: tell, replace, Undo, Wrong, the private mark, edits by hand | AC-6 (its slice 1 rows), AC-7, AC-14 (first half) | `RevertStep`'s pattern | – |
| 6 | "Hyper, remember …" and its card | AC-12, AC-13 | The tools, keywords, preview and undo of commands | One tool |
| 7 | Learned, the pages in Home, Forget | AC-8, AC-33 | Home's lists and tokens | – |
| 8 | Names in the dictionary | AC-11 | The dictionary's line | Chat moves to the line that picks entries |
| 9 | The folder refused to agent runs | AC-22 | The deep runs of 0.4 | – |

**What the measurement taught** (step 3, 23 December 2026). The links table needs an index by fact as well, or SQLite
builds one for every search. On a changed page only the lines that differ are touched: erasing and writing back a
whole large page took 2.8 s, its changed line 14 ms. `secure_delete` and FTS5's `secure-delete` are both on, and Forget empties the
write-ahead log. The parts to write again, tests first, are in the throwaway program's `src/two.rs`; none of it is copied.
Text search must not `order by rank`: keep the best 40 while reading. A filter on linked facts needs `+rowid`, or a search
that took milliseconds takes minutes. A page is read a line at a time.
**What slice 1 may build before idle memory is settled** ([numbers](../../docs/results/2026-12-23-knowledge-spike.md),
[the measurement inside the app](../../docs/plans/2026-12-23-kb-idle-in-app.md); coordinator, 23 December 2026): steps 1, 2, 4 and 5,
and the parts of 6 and 8 that read no index. Step 3, and what reads the index (AC-2, AC-8, AC-33), waits. Step 1 is written.

**What the names test taught** (step 4, 23 December 2026). 300 invented names, labelled by an agent that had not seen the
code, gave no wrong link, and a reviewer still found nine shapes that linked wrongly or not at all: they were not among the 300
(two given names in three words, an address two people share, a meeting page with a person's name). Two more reviews found
six more, two of them opened by the fix before. Each has its case now, and what is left is written in K-10.
**Before slice 1 is called done**: a way to say "this Mac writes the folder now", since losing `.hyperme/writer` leaves
the folder read-only.

**What slice 1 proves today, and what it does not** (the verifier, 24 December 2026, at `458b5b0`, and the fixes after it). Nothing is
wired to the app: these are the core and the store by themselves.

| Criterion | Proven | Not built yet, so not proven |
| --- | --- | --- |
| AC-1 | Pages and log whole or absent | The index agrees |
| AC-3 | All | |
| AC-4 | Folder missing, read-only or another Mac's; full, by a simulated error of the disk; a deleted page is not written back | A told fact is kept and shown as not saved; a deleted page is asked about once and is in no request |
| AC-6 | What is done to lines, and the private mark | Asking in Learned, asking once about a deleted page, and the suggestion about sick leave. A line deleted on another page is slice 2 |
| AC-7 | Replace, undo, strike | From Commands and Learned; learning refuses the struck words |
| AC-9 | All | |
| AC-10 | The merge, and its undo to the byte when nobody wrote on the page since. After edits no line of the user's is lost or joined to another, and every line of words that was not there before the merge is named | The card that shows which lines stayed. Whoever wires it asks for the yes: the store writes any new page it is given |
| AC-11 | The dictionary's list | A Chat and a cleanup request with names; Forget |
| AC-14, first half | The mark on the line | The card |
| AC-2, 8, 12, 13, 22, 33 | | All of it |

The verifier refused two things: a fact deleted while something else was typed on its page could be learned again, which the reviews had
taken for right, and an undone merge left an empty heading, which was on this list. Both are done. Seven of the 21 rules it broke had no
test. Five have one now. One is checked twice in the code. For the last, that the log is really synced to the disk, there is only a test of
what happens when the sync fails. **For step 1**: settings, samples and the bubble's place now reach the disk at each save (19 ms and not 0.3 on a busy
Mac), and a crash can leave a temporary file beside them that nothing cleans yet.

**What the review of 24 December 2026 found** (steps 2, 4, 5, 6 and 8, two readers in clean contexts): thirteen faults, each shown by
running it, each now with a test. Seven in the files: an undone merge cut short could leave its facts on no page; a line
in an unclosed block of code was taken for deleted; a retyped line end lost the private mark; and four more. Six in the names:
words in brackets, a surname with its particle, "Don" and "los", someone as likely left out of a tie, a near name at a
shared address, a company put before a person. Left for the steps that meet them:
- **Step 6 or 7, merges**: Undo of a merge is all or nothing. When one moved fact was edited since, it is refused and says so;
  whether to give back the rest is decided with its card.
- **Step 7, notes under a fact**: indented lines below a fact stay where they are when it is struck, replaced or merged.
- **Step 8, wiring**: the names are added each time the dictionary is read from the store and each time it changes
  (`current`, `update_dictionary`), or the first saved word drops them until the next start. 50 short names add about 890
  bytes to every cleanup, Chat and command request: their effect on time and on wrongly changed words is measured before
  the switch goes on.
- **Names, known and not wrong links**: "Van" alone finds nobody; "Tina Ruiz" finds nobody when the page is only "Tina";
  a misspelled surname at its owner's address is offered, not linked.
- **Not tried**: a folder on a disk that refuses a full sync (exFAT, some network disks). Before the user can choose a folder.
- **The second look** found nine more, five of them opened by the fixes, all with their tests now. Two tests try many shapes and not only
  the ones somebody thought of: random edits by hand, and every pair of alike people. Each found a fault at once.
- **The third look** found six more: a private fact's words without the mark when its id was lost and another line said the same, a line typed
  again under History, and four ways to a wrong link.
- **A private line cut from one page and typed in other words on another**, without its id, is an ordinary fact, and the old words
  count as deleted. Code cannot tell it from one deleted and another typed. Learned could ask: the owner's to decide.
- **Names turned round without a comma**: "Martín Alonso Vega" is linked to Alonso Vega Martín when only he is known, and "Carlos Juan
  Pérez" to Juan Pérez Carlos when he is in the meeting or the usual one, though Carlos Juan Pérez Gil fits better.
- **Before the names are wired to the app** (the names reviewer's condition): titles and endings the list does not have, in what is said
  and in a page's own name: "D.", "Dña.", "Ing.", "Lic.", "Arq.", "Sir", and what follows a dash, or a comma when it is a firm or a degree. With "Ing.
  Juan Carlos Pérez" as a page, "Carlos" is linked and not only suggested. Best cleaned once, when the page is made.
- **With them**: "Vega, Alonso" and "Alonso (Nick) Vega" say which word is the first name, so they should never match two surnames. The pair
  test compares with the other's given names only, with a list of the exceptions, and its comment says so. And a check that runs every pair
  whenever `who.rs` changes: the everyday sample (90 of 65,262) had missed 51.
- **The last look at the files** (MERGE) left four small ones. No matching by place under History
  (done since). A lone `^` at the end of a new line is dropped. A comment after
  `- Lexi, 'n co # keep` is lost in a merge, though Undo has it. A copy of a private line without its id under History has no mark:
  whatever sends the text of a page, and not its facts, has to check that.
- **For the card that undoes a merge** (steps 6 and 7). **The card shows what stayed** (`Done::stayed`). A merge logs a mark of the words
  of each line the kept page had, without the id, dates and marks HyperMe adds to a fact. After the undo the page as it is now is compared
  with those marks, and every line of words that is not among them is named, whatever was done to it. Each says whether it has words or an id
  that came with the merge. The others were typed, learned or changed since, by the user or by another change, a second merge included; a
  merged line whose words were changed is among them, unless it still has its merged id, since it cannot be told from one the user typed. So the
  card shows the two apart. Of two lines with the same words, either may be the one named. Not named: a line of signs only (`---`); a line
  that differs from one the page had only in capitals, accents, punctuation, id, dates, source, kind, told or private; and the headings Now
  and History. `stayed` only reads, so the card can ask again after a stop. When the page cannot be read it says so, and not that nothing
  stayed, but for a page that was renamed as well, which it takes for a deleted one: to be closed before the card.
  **The whole undo is refused, and nothing is written,** when a page is no longer as the undo needs it. Seen so far: a merged line under Now
  or History was edited with its id still on it, or moved from one to the other, `## History` was typed above one of Now, the page's aliases changed (of two merges into
  one page, the second is undone first), the kept page was deleted or its header is broken, or another page has taken the old page's file
  name. The store's answer names only the page, so the card has to say why. Many refusals were also seen when all the line ends of a page
  with two kinds of them were rewritten; the cause was not looked for. The marks stay in the log after Forget, as the struck ones do.
  A line typed below the other page's text ("From …") falls under Now or History when that
  text goes: no word is lost, but under Now a plain note would then become a fact. Leaving the "From …" heading when something of the user's
  follows it would avoid that; it is a choice about behaviour, still to be made. An empty heading can stay when the user typed the same one.
- **Before learning is wired: whose words are struck.** A fingerprint holds the words and not the page. Deleting "is on leave" from one
  person's page stops it being learned about anybody. Since deleting a line now always strikes its words, this happens more. It has to say
  whose page it was, which changes what R-14 and R-18 keep. Answered on 24 December 2026 (K-13): only for that one. To change before slice 5.
- **Words still on the page but not on a line of Now or History** (under Notes, or with `*`) can be struck when their id is gone. He loses
  nothing, but learning does not bring them back as a fact.
- **Two lines typed again at once**, one of them private: both are private afterwards, since which was which cannot be told.

**The pass mark for the private words** (step 5), written on 23 December 2026 before anyone here opened the test: 200
invented notes, 100 private and 100 ordinary, by an agent that has not seen the list. The list is the only guard for
lines typed by hand, and a second one behind the model for the rest, so the two mistakes are judged apart.
- **Misses**: at least 60 of the 100 private notes marked. Below that, typed lines need another guard, and the
  design is looked at again instead of adding words until it passes.
- **False alarms**: at most 5 of the 100 ordinary notes marked. A mark too many keeps a fact out of drafts and answers.
- **Result, the same day: failed, 9 and 15** ([numbers](../../docs/results/2026-12-23-knowledge-private-words.md)). The owner's answer
  (K-11, 24 December 2026) needs no new guard: a typed line is ordinary, and the list only suggests the mark.
- One run counts. If the list is changed afterwards, these 200 no longer judge it: new ones are written.

**One id in two places** (step 3, found by the speed measurement, 23 December 2026). R-16 says what happens when a
line is moved, not when it is copied to another page or a page file is duplicated by hand. The index must not fail
on it: a failing test first, for a copied line and for a duplicated page. The rebuild finishes, no line is changed
or lost, the fact counts once, and its home stays the page the log gives. Copies whose words differ follow R-16's
"edits two copies differently".

## Slice 2: a fact on every page it concerns

Started on 24 December 2026, on top of slice 1's branch: it reads no index and waits for no answer of the owner's. Core and folder
only, like slice 1: nothing is wired to the app. For AC-5 and the rows of AC-6 on other pages (R-10, R-16, R-17). Prior art: slice 1's
reading of pages, plan of a change, log and recovery, used as they are. No new crate.

- **One home, and lines elsewhere.** The line under Now or History is the fact. The pages its words link to have the same line,
  with the same id, under `### From other pages` at the end of Now. Which one is home is read from the page itself, so a file
  copied or edited by hand always says it, and those lines count as no fact there.
- **Which pages**: the links in the line, `[[Acme]]`, `[[Acme|them]]`, `[[organisations/Acme]]`, by the file's name or, if no file has
  it, by another name of the page. A link that leads to two pages, to none or to a meeting adds no line. A page that cannot be read
  keeps its name, so a link to it never falls to somebody else, and while a header is broken, other names link nothing, and what
  the user does to such a link asks. A note of theirs with no header counts for its file's name only. A meeting's page is
  written by the slice that reads meetings.
- **A line is written over only when it says what the fact said.** One that says something else holds words of the user's: it stays, and
  Learned asks (`differ`). Only its private mark is put right.
  Two lines at home that say different things are both kept, whatever is edited elsewhere, until the user settles it.
- **A line under History is the past.** It never takes words from another line and never gives any, whatever was there before, and it does not stand for the fact while there is a
  line under Now. What the user writes on it stays. If another line of the fact says something else, Learned asks. A private mark goes on both.
- **A private mark** made on any line goes on every line of the fact, also later on a page that was away or hidden when it was made. Until the home has it,
  Learned asks. A line left behind by a fact that was deleted (it had a note under it) is no fact and may lack the mark. If the user later types a
  line with its id again, that is a new fact with the mark they give it, and it asks.
- **A line deleted on another page** takes away that link: in the fact's line, `[[Acme]]` becomes `Acme`. The files say
  it, so it needs no list of its own and the line does not come back. The words are the same but for the brackets. A line that is only hidden (a block of code left open, a heading
  renamed, indented) is not deleted: nothing changes on any page, and the fact is `held`.
- **A `held` fact** is known until its line is back or gone, also while an older wording of it can be read under History. Until then the caller gives, each time, the pages where it was and every other with
  its id as read, changed or not, and keeps the lines that come back in `keep`: after each reading, what it knows of a page is the lines read there and those. Whoever wires this must do that: given as "did not change", an edit of that fact elsewhere is refused for ever.
  A page that cannot be read for a while does not end it: the fact stays held until that page has been read.
- **A page that cannot take its line** (deleted, broken header, a block of code left open) does not stop the fact: it is
  saved at home and on the others, and that page is named in `left`. Its home page is still all or nothing. The line comes to that
  page the next time the fact changes. The same for a line with the user's notes under it, indented or right on the next line: taken away, they
  would be under another fact. If the fact is gone by then, it does not change again: the line that stayed asks each time that page is read,
  since its fact is at home nowhere.
- **Undo** goes through `KnowledgeStore::undo`, which also takes back the lines that came to other pages after the change, and names in `left`
  every page where the fact still stands and every page that cannot be read.
- **An old folder** gets its lines as one change, `first-copies`, once. Its Undo gives the pages back, and it does not run again.
  When some of those lines were edited since, `undo_what_stands` undoes the rest and gives back the facts left.
- **What its review found** (24 December 2026, a reader in a clean context, by running it): five faults, all fixed with a test that fails
  without the fix. A block of code left open on one page took the links from facts on pages nobody had touched; an Undo cut the user's
  `## History` heading in two; a link to a page with a broken header went to another person's; an Undo left the fact on pages that got it later; a note was left under
  another fact. The random test could not have seen the first: it now hides lines too, and checks that the links stay.
- **Its second look** found five more, two of them opened by those fixes, all fixed in the same way: an Undo that left the fact on a page and did not say so; a hidden
  line that made every later edit of that fact be refused; one page with a broken header that brought deleted lines back; words typed after the id that were
  never put right; a line put among the user's notes that was taken as deleted elsewhere. A second random test now makes five rounds of edits in a row, hiding and showing lines
  between them (`any_rounds_of_three_pages`).
- **A third look**, by another reader, found two more: a line written anew on a page that still had the old one was written over, and a private mark made while another page was
  away never reached it. The random test, made wider for them (marks, second lines, pages away), found three others by itself: two lines at home that already differed, where an edit of
  one went over the other; a mark forgotten when the line it was on was hidden; a mark not put on a line that stays after a deletion.
  Its check of those fixes found that an old wording kept under History was written over. With such lines in the random test, that one found two more, fixed too: a second line
  beside one marked private in the same go, and a past line taken for the fact beside a new one.
  A fourth look found the same loss one round later: with the line under Now hidden and an old wording under History, the fact was not held, so the line was forgotten. It is
  held now, and the lines to remember are given back (`keep`), so the caller has no rule of its own to get wrong. The random test found one more: the line under Now deleted and a copy
  reworded in the same go gave the past the new words. Its check found the same rounds after a move to History, from a copy that had stayed for its note or on a page away. The rule had
  conditions about what was there before; now it has none, and the random test moves lines to History and checks every past line.
- **A quote that holds the fact's id** in the middle of a line (`as said: … ^id`) keeps a fact moved to History `held`, with its lines on other pages, until the quote goes. Nothing is lost.
- **After a move to History**, deleting the copy that had stayed for its note asks once with nothing left to settle. Nothing is lost.
- **To settle before it is wired**: a page's file that is missing for a while (still syncing) frees its name, so a link by that name can go to a page that has it as another name.
  The folder's names have to come from the index or the log too, not only from the files there now. An Undo is refused whole when a line the change itself wrote on another page
  was edited since, though it could undo the rest and name that page.
  And before the app ever marks an existing fact private: the Undo of that, with a page away, gets the mark back from that page.
- **Known, nothing lost**: what the user types without an id among the lines from other pages is left as it is and is not learned, and since those
  are at the end of Now, a line typed at the bottom of a page falls there: Learned has to show it, or it is moved up (to decide with Learned). If such a line is there, one deleted
  beside it asks and does not remove the link. With the heading renamed to another of the third level, the lines become facts at home there too, and deleting the
  first home then leaves them. A private line cut and typed again under Now without its id has no mark, as in slice 1.
- **Not measured**: the first change holds every page in memory at once, one time only, and an Undo reads every page. After the first change is
  undone, a fact that is edited gets its lines again.
- **Slice 1 still does this at home**: indented notes under a fact stay when it is struck, and are then under the one above (its step 7).

## Before slice 3: does it hold as things and relations?

The architect's check of 24 December 2026, in a clean context: **the model holds, with four rules to add first.** Person, organisation, context and
meeting are enough. A fact's home page is its subject, its words say the relation, its links are the other ends. No graph database, no embeddings, no new
kinds. The source is the files **and the log**: the day a fact was learned and its exact words are only in the log.

| Question it must answer fast | What answers it |
| --- | --- |
| Current facts of X; what X and Y share | Home page and links, under Now. Needs rule 1 |
| What is open with X, and who owes it; what is due | Commitments under Now without `[x]`; the home page owes. Needs rules 2 and 3 |
| Who is or was on Y | `#role` facts that link Y, with their dates |
| What changed since a day; what we believed in October | The log's days and the dates in the line |
| Where it came from | The link of a meeting, `told`, the log. Mail needs a field in the log |

**A graph can be drawn later from the index with no change to the files**: pages are the points, facts the lines. Role, "owes" and "came from" have a name; the
others show the fact's own sentence. An untyped link is enough.

**To do before slice 3**, since a fact saved without them cannot be put right later without guessing:

1. **Links are written when a fact is saved.** Today "remember that Alex runs the Acme pilot" is saved with no `[[ ]]`, so it is on Alex's page only and slice 2 has nothing to follow.
   The same call also returns the other names; `who` settles them; code writes `[[File name|as said]]`; a tie asks.
2. **The date in brackets means one thing: since when, or said on.** A day the fact speaks of, such as a deadline, gets a mark of its own, the same in both languages.
   Today `remember` puts a deadline in the brackets, and it reads as true from that day on.
3. **A commitment is at home with whoever owes it**: the person, the company or the user. It is open while it is under Now without `[x]`.
4. **A name keeps leading to the same page.** A new page never takes a name that is a file name or another name of any page, and a page renamed by hand keeps its old name as another name.

**How they are built** (one piece, on top of slice 2; core only, wired to nothing; no new crate). Prior art: `who`, `Names`, `remember`, `new_page` and the parts of a header, all in use here, and the date check
of the commands (`check_one`, `said_in`). An architect and a critic read it before any code: 13 findings, answered here.

- **Rule 1, links** (`knowledge/link.rs`, one function for told and learned facts). `remember` also asks for `names`: the other people, companies and projects in the sentence, as written there, at most 8. A name that is not in the words is dropped.
  - The longest name goes first, and nothing is looked for inside a place that is taken, also when the longer name is nobody's. Where a longer name of a known page stands, that one counts: "the Acme pilot" is never Acme. A name with a capital word beside it, also past a "de la" or a "van" ("Ana García", "Ana de la Fuente", "Juan Vega" said only as "Vega"), may be a longer one, so it is asked; "Diego de Acme", both given as names and one of them a company or a project, is two. The price is a needless question for "Ayer Ana firmó", so the model is told to begin in lower case.
  - **Any doubt beside a name asks** (coordinator, 24 December). A surname in capitals of any length ("Ana GIL"), a short form or an initial before it ("Fco. Vega", "Mª Vega", "fco Vega"), and, after a person's name, whole or not, any word in small letters that is not in a list of ordinary English and Spanish words ("Ana garcía", "Ana Ruiz garcía"). A name that is itself in small letters asks on both sides. A word missing from the list costs a needless question (19 of 56 names in sentences the list had not seen: too many. The lists are frozen at `b10646b`, as the baseline; the [names test](../../docs/research/2026-12-24-who-a-name-means.md) compares them with a model that reads the whole source); words that people are also called ("may", "domingo") stay out of it.
  - **History: a verifier answered FAILED on `b10646b`** (24 December), which is why the item below replaces this. Words before a name are hardly read ("another Pablo", "my cousin Rosa", "doña Rosa" link to the known one), and a denied or corrected day can be saved ("la reunión no es el martes"; "el lunes, perdón, el martes" when the model gives Monday). No words are added for it: the names and days test decides how the model helps, and slice 3 waits for that.
  - Known limits, linked in silence: a number, "Apollo 11" as Apollo (accepted); a first name in small letters before a surname with its capital ("juan Vega"), which looks the same as "saw Vega"; a surname that is nearly always another word ("Ana said", "Ana le"); and a name turned round or split by a mark ("García, Ana", "Ana - García"), or with a "y" ("Ana Ruiz y Gasset"); and "Baker & Sons" when the model gives only "Baker".
  - A letter or digit joined by `-`, `@`, `.`, `/` or `'` is inside the word, but for `'s`. Case and accents do not count. Only one place of a name is linked: the first that is free and has no more of a name beside it.
  - `who` says whose it is. One: `[[Alex Example|Alex]]`, or `[[Acme]]` when it is said as the file is named. Two or more, or one only close: plain words, and what is open is given back with its pages, for the card and for the log (`Detail`). The answer goes through the same function. Nobody: plain words.
  - The fact's own page gets no link, nor does "me" or "yo". When two folders have a file of that name the link has its folder. A link is written only when it leads to that page and shows the words as said.
  - A page that cannot be read still counts by the name of its file: if it fits, it is asked. What `who` knows of a page is read in one place, beside `Names`, with the title among its names.
  - Links and marks that the model writes into the sentence itself are taken out first.
- **Who a name means, from now on** (chosen by `docs/results/2026-12-24-knowledge-meeting-names.md`; read by an architect, whose eight findings are in). Rule 1 above is history where it reads the words beside a name.
  - **Three steps that hand a list to the next**, so that one can be changed without the others. No trait.
    1. *Name*: the call that writes a fact gives each name in it, **and whom it is about**, as `said`, `whole` (the longest form said of the same one) and `other` (the words said that tell them from somebody of that name; empty when none).
    2. *Find*: `who` gives, from names, aliases and addresses only, the pages that surely fit and, apart, those that are only close. No link by presence or by use. The three names a card offers are the card's limit.
    3. *Settle*: a list of names with their pages goes in, a list of answers comes out: a page, somebody else, or not sure, each with how (plain, read, the user) and the words that settled it. An answer holds for that fact or that meeting only.
       **Plain**, for a spoken command, no second call: one page that surely fits, nothing else that does and nothing in `other`. Anything else is not sure. **Read**, for a meeting: one call for all its names.
    Then the links are written from the answers.
  - **Code checks what a model gives.** `whole` counts only if it was said and holds the words of `said`; `other` only if it was said; if not, or when either is missing, not sure. A page only if it was offered for that name, with words that are in the source.
  - | A name | A page | Somebody else | Not sure |
    | --- | --- | --- | --- |
    | Another name in the sentence | linked | plain words, not asked | plain words, asked |
    | Whom it is about, in a command | saved there | the card; nothing is saved | the card; nothing is saved |
    | Whom it is about, in a meeting | saved there | waits, "new person?" | waits with its pages |
  - **A wrong link can be seen and changed.** The log keeps for each name what was said, the page, how and why. The card and Learned show the whole name of the page of each link, and "not this one" changes that link only.
  - **Read, when its slice comes.** The model chosen for reading, only while learning is on, no fallback. One call after all the parts of a meeting; if the meeting does not fit, or the call fails, its names are not sure. The facts wait in the app's database until then, so none is lost. It sends the meeting once more, which costs that much input again.
    For each page: its name, its kind and its current `#role`, through the gate of R-49; without a role, only name and kind. Never a private fact, never a page known only from a meeting that must stay on the Mac. All of it inside the fence of R-55. The test had a good line for every page, so a page without one may be asked more.
  - Goes: the lists of ordinary words, short forms and roles, the guess whether a word beside a name is more of it, and the links by presence and use. Stays: where a name stands in the sentence, a longer known name over a shorter one, the reading of the name itself, no link to the fact's own page, one link for each page.
  - Known limit: Plain was not measured by itself. The user is there and sees its card; AC-13 is its proof.
- **Rule 2, days.** `date` is "since when it is true" and `due` is "the day it speaks of", both only when their words were said. **The model's day stands unless its words plainly say another** (measured on 24 December, `docs/results/2026-12-24-knowledge-days.md`). The model copies the whole phrase the day rests on. Code checks that the phrase was said, and that a weekday, a month, its number or a year in it is not another day's. "Next Friday", "el viernes próximo" and "el viernes que viene" are two days for two people, and give none. When only a month or a year was said, no day is saved. The words of the day always stay: they go to the end of the sentence if it does not have them. The hand-made lists of words around a day are gone: they lost 25 to 44 clear days in 100, and the model read all of them well.
  - Known limits: a slip of the model that the words do not show ("tomorrow" given as the day after, "on Monday" a week off) is saved, with the words beside it for him to see; and words of the day that the model did not copy as said are not added (the log keeps what was heard). An end ("until June") and a start are no `due`: the model is told so, and code does not check it.
  - No library for this. Looked at on crates.io and in their sources' notes, 24 December: `duckling` (Rust port, Spanish rules, BSD-3-Clause, 10 stars, one author, last change in April), `dateoxide-core` (Spanish, one month old, one author, 41 downloads), `rosetta-date` and `whichtime` (one release each), `chrono-node-rs` (one release, 24 downloads). Facebook's own Duckling is widely used, and is Haskell. None is both kept by more than one person and widely used, and the model reads the days well by itself.
  - It stands on the line before the brackets: `- signs the contract #commitment 📅 2027-01-15 (2026-12-24) · told ^…`. It is read in any order among the marks at the end. "What is due" reads only commitments; on any other kind it is the day of an event.
  - What a line says includes its due day: two lines with other days differ, and it stays when the fact ends or is struck. The fingerprint of a fact is of the words **as shown**, without where a link leads, and its due day: a struck fact does not come back because its link is written another way, and the right day can be learned after a wrong one.
- **Rule 3, whose it is.** The model is told that a commitment is about whoever owes it; code cannot check that. A project or a meeting owes nothing: there, code says that the card must ask. When the fact goes to another page than the one it was about, that name is always put back in front ("the Apollo pilot: delivers the report"), but for the user's own. Open: a commitment, under Now, not starting with `[x]` or `[X]`.
- **Rule 4, one name one page.** A new page's file never has a name that is a file's or another name of any page, in any folder, nor one of a page that is missing or gone, which the caller gives. The second "Sam Sample" is `Sam Sample 2.md`, titled `# Sam Sample`, without the name in `aliases`: old links stay where they led, and "Sam" said fits both and is asked.
  - While a page's header cannot be read, a new page waits only if that page has the new name in its text, or cannot be read at all; the answer names the file, for the card.
  - For a page known under another file name, code always adds the old name to `aliases`, unless only case or accents changed. If another page has it too, the link is nobody's, which is safe. If another **file** has it by now, nothing helps: that is given back for Learned to ask. The old path is added as well when anybody else has the name, or when only the folder changed, for the links that had their folder. When a new file takes that path later, those links are nobody's, and a name that only leads there stays open. The caller says what the old path was (the index will).

**Choices the user sees**, taken with the critic's advice and told to the coordinator: a tie on another name saves the fact at once with plain words and asks on the same card; the card tells two of the same name apart by their company or last fact, never by "2"; the full name of one of them is asked nearly every time.

**Not taken:** leaving a gone page's title out when it is merged and somebody else has it. The user did call that person so: with it, the name said is asked; without it, it would lead to the other one in silence.

**For later steps:** a name nobody has could be offered as a new page (step 6); a fact sent or shown needs its home's name, which its words leave out (slice 3); a renamed page's old name goes in before its links are read (index); links to a page deleted for good become plain words.

Not here: who is "the usual one" (the names note), the card, the index, and which day a repeated event has.

**Later, with no change to folders:** the index keeps home, mention and source apart. Before slice 5 the log gains the kind and id of the source, what a fact replaced, and why a
name was linked; the form of a meeting's page is written then. Run by the architect on six invented pages with a small copy of the rules in Python, not with the Rust code.

## What can stop it

- **AC-13 needs a real model** (100 invented sentences). It is a paid run, so it waits for the owner's word. Until
  then the harness is written and tested against a stand-in, and AC-13 is reported as not run.
- **AC-22 needs the code that starts agent runs**, which is not on `master` yet. Step 9 comes after it.
- **AC-12's, AC-14's and AC-33's checks run the app**, on a hosted Mac. They are written with their step and run once 0.3.4 is cut.
- **Key release to text**: step 8 is the only one that touches a dictation. It is timed before and after.
