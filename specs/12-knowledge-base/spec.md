# The knowledge base: what Hyper knows about your work

- **Status:** draft, 23 December 2026. Not approved: the questions in section 11 are the owner's.
- **Issue:** [#12](https://github.com/AndresHG/hyperme/issues/12). **Size:** L. **Version:** 0.6.
- **Traces to:** V-6 to V-12 ([VISION.md](../../docs/VISION.md)); E-1 to E-12
  ([research](../../docs/research/2026-11-29-entities-and-graph.md), section 9.1); the owner's answers of
  22 and 23 December 2026 ([theme](../../docs/themes/knowledge-base.md)).
- **Evidence:** [the proposal](../../docs/research/2026-12-22-knowledge-base.md), called "the proposal" below,
  and its companion files. This spec says what is built; the proposal says why.
- **Builds on:** 0.4 (meetings), for slice 5 and later. Slices 1 to 4 need nothing from it.

## 1. The functional definition, in plain words

**Hyper keeps what matters from your work, and uses it when you ask.** You tell it something, or a meeting
ends, and the decisions, promises and dates go to the pages of the people, companies and projects they
concern. Later you ask "what did we agree with Acme on price?" and get the current answer, its date and
where it came from.

| You | Hyper | Slice |
| --- | --- | --- |
| Say "Hyper, remember that Alex prefers calls" | Saves it on Alex's page at once and shows it, with Undo | 1 |
| Open **Knowledge** in Home | Shows people, companies and projects, and **Learned**: every fact that arrived, newest first, with its exact source words, Undo and Wrong, and what waits for your yes | 1, 2 |
| Open the folder in any editor and fix a line | Takes your words as the truth, on every page that shows the fact | 1, 2 |
| Ask "what is still open with Acme?" | Answers from current facts, each with its date and source; says so when it does not know | 3 |
| Open a project | Shows what is known and the work around it | 4 |
| Finish a meeting HyperMe transcribed, with the switch on | Saves its facts by itself; new people and companies, sensitive facts and doubts wait for you | 5 |
| Say "prepare my meeting with Acme" | Who comes, last decisions, what each side owes, first words within 6 s | 6 |
| Add a task or a ticket | Links it to the person and project, and offers a fact that helps | 7 |

**What it never does:** send a fact anywhere but your own model provider, with the request that needs it;
read your other files; create or merge a person or company without your yes; put into a mail something its
readers were not told.

**Two later uses have specs of their own**, because they change what may leave the Mac: mail drafts that use
knowledge, and deep tasks that read it. This spec builds the one gate both must pass (section 5).

## 2. Words used here

| Word | Meaning |
| --- | --- |
| **Page** | One Markdown file: a person, a company, a context (project or topic), a meeting, or `me.md` |
| **Fact** | One sentence with an id, dates, a kind, its links and its source. It has one **home** page and may show on others |
| **Now, History** | The two parts of a page. Only Now is used, unless the question is about the past |
| **Source** | A meeting, something you told Hyper, a Chat thread, an agent session, a mail or an event |
| **Slice of knowledge** | The few facts one request needs, chosen by code |
| **Gate** | The code that decides which facts a given use may receive (section 5) |

## 3. Requirements

### The folder

- R-1. HyperMe shall keep the knowledge in one folder the user can choose, as Markdown: `people/`,
  `organisations/`, `contexts/`, `meetings/` and `me.md`, in the form of the proposal's section 3.2. It
  shall read no other file.
- R-2. The pages and the log beside them (`.hyperme/`) shall be the truth. The index shall be a SQLite file
  of its own, outside the folder, that can be deleted and rebuilt with nothing lost.
- R-3. When it saves a change, HyperMe shall first log what it will write, then write the pages, then mark
  the change done. After a crash, the next use shall finish the change or take it back.
- R-4. HyperMe shall change only the lines a change concerns, and only if the file is as it last read it.
  If the file changed meanwhile, it shall read it again first. If a page's header cannot be read, it shall
  write nothing to that page and say so.
- R-5. Before the knowledge is used, HyperMe shall check which files changed, by size and time. It shall run
  no file watcher and no timer.
- R-6. One Mac shall write the folder. On another Mac that opens it, HyperMe shall only read, and say so.
- R-7. When a file is missing and the folder is in a synced place, HyperMe shall not treat its facts as
  deleted until the user confirms.

### Facts

- R-8. Every fact shall have a random id of ten characters, a home page, a kind, the date it was learned,
  its source and the source's exact words. A fact the user told shall be marked `told`.
- R-9. When a fact concerns more than one page, code shall show the same line, with the same id, on each. A
  person who was only in the room is not one of them.
- R-10. When the user edits any copy of a fact, their words shall replace it on every page and the fact shall
  count as told. If two copies were edited differently, both shall stay and Learned shall ask.
- R-11. When a newer fact replaces an older one, the older shall move to History with its end date. A fact
  from an older source shall never end one from a newer source. When code cannot tell, both stay current,
  marked "may replace", and Learned shows them together.
- R-12. What the user told or corrected shall never be ended or changed by a fact a model read.
- R-13. **Undo** shall take a fact back and restore what it replaced. **Wrong** shall strike it, and the same
  words shall not be saved again from any source. **Undo a meeting** shall take back all its facts except
  lines edited since, and list those.
- R-14. **Forget** shall remove a fact's words from the pages, summaries, log, index, waiting list, undo and
  prepared cards, and from the meeting's stored text, and keep only a fingerprint. The screen shall say what
  it cannot reach: what was already sent, backups and copies kept by a sync service.
- R-15. When a meeting is deleted, its facts shall stay, marked "source deleted" (owner, 22 December 2026).

### Who is who

- R-16. One function shall say who or what a name means, when saving and when looking up: exact address,
  then exact name or alias, then company by mail domain, then who is present or was met lately.
- R-17. When two fit, HyperMe shall ask if the user is there, and otherwise keep the fact waiting with both
  names. A name that only sounds alike is a suggestion, never a link.
- R-18. A new person or company, a merge and a new typed relation shall wait for the user's yes (E-4, V-9).
  A merge shall be undoable. A company or person created by "Hyper, remember" is that yes.
- R-19. When a person or company is approved, its names shall go to the dictionary (E-7).

### Telling Hyper

- R-20. When the user says "Hyper, remember …", HyperMe shall save the fact with the command's own model
  call, add no second one, and show the saved line with the page it went to and Undo.
- R-21. When the sentence names no known person, company or context, HyperMe shall show a card that offers to
  create one, to pick one, or to keep it on `me.md`. It shall not guess.
- R-22. When the user says "Hyper, that's wrong" after an answer that used facts, HyperMe shall show those
  facts and strike the one they pick.

### Reading a source

- R-23. While the "learn from meetings" switch is on, HyperMe shall read a meeting it transcribed once its
  notes are done, with the model set for this job in config. The switch shall be off until the user turns
  it on (V-7).
- R-24. A source shall be read in parts, in order, each part given the people, projects and current facts
  that code found in it. Each part's answer shall be checked against a fixed form.
- R-25. Code shall drop a proposed fact when its quoted words are not in the source, when its subject was not
  offered, or when it was struck before. It shall never save a fact it had to repair.
- R-26. A sensitive fact (health, a person's money, beliefs, private life) shall wait for a yes. It counts as
  sensitive when the model marks it, when a word list on the Mac matches, or when the mark is missing. The
  meeting's file shall leave out a summary sentence that rests on a waiting fact.
- R-27. HyperMe shall tell apart "nothing worth keeping", "failed" and "cut off". A failed or cut-off part
  shall be shown and read again when the user asks, and a source read twice shall save nothing twice.
- R-28. From Chat only the user's own words shall be read, 15 minutes after the last turn; from an agent
  session, the user's request and the final answer, marked "from the agent". A fact that was given to a
  model as knowledge shall not be saved from its answer.
- R-29. Facts from mail and calendar shall come only from calls the user asked for, only about work, and all
  shall wait on a card (V-8).
- R-30. When a source had to stay on the Mac, HyperMe shall send neither it nor its facts to a cloud model.
  It shall be read by a model on the Mac or not at all.

### Finding

- R-31. One function shall serve every use. Given who and what a request is about, its words, a size limit
  and who will read the result, it shall return found, nothing, a tie, or too late.
- R-32. It shall look in this order: the people, companies and projects named; what is open, decided and
  current about them; one link further; dates; then words. It shall make no model call.
- R-33. Word search shall ignore accents and endings in Spanish and English. Each fact shall also carry a
  line of search words in the other language, written when it is saved. Search by meaning shall have a place
  to plug in and shall not be built now.
- R-34. When it takes over 150 ms, the request shall go on without knowledge and the screen shall say so.
- R-35. In Chat, an answer that uses knowledge shall list the facts it cites, each with date, source and
  Wrong. When nothing is found, Hyper shall say it does not know and add nothing of its own.
- R-36. When the first look finds nothing strong or the model asks for more, Chat shall say "looking further"
  and give the model three read-only tools: search, open a page, open a meeting. Pages are opened by id. A
  search's words are data, never search syntax.
- R-37. A request that carries knowledge shall never also carry a web-search tool.

### Pages kept short

- R-38. HyperMe may rewrite a page's summary without asking, and nothing else (owner, 22 December 2026). It
  shall write it from the current facts, never from the old summary, after the source that made it stale.
  The previous one shall be kept and can be put back.
- R-39. While a summary is stale it shall not be used in any request.

### Meetings ahead

- R-40. When the user asks to prepare a meeting, HyperMe shall gather the slice for its people and projects
  and show the first words within 6 s. When nobody is known to attend, it shall start from the title and the
  user's words, and say so.
- R-41. Preparing ahead shall be a switch, off by default (owner, 22 December 2026).
- R-42. After a meeting with no known attendees, one card shall ask "Who was there?" with suggestions.
  Ignoring it shall lose nothing. A suggestion shall never count as presence.

### Projects

These follow the recommendations of K-1, K-2, K-3 and K-8, and change if he answers otherwise.

- R-43. One function shall say which project a task, a ticket or a mail thread belongs to, and how sure it
  is, by the table of the proposal's section 6.11. When its clues disagree the answer shall be "none".
- R-44. When it is sure, HyperMe shall link and show a chip that one key removes. When it is only likely, it
  shall show the chip with a "?" and link nothing until one key confirms it (K-1).
- R-45. When the user opens a project, HyperMe shall show what is known, the user's tasks and the project's
  open tickets, read then, with the time they were read. It shall write no ticket state to the folder (K-2).
- R-46. When a ticket or its task closes, HyperMe shall ask whether the promise behind it is kept, and leave
  the promise open until the user answers (K-3).

## 4. What each part sends, and to whom

| Request | What leaves the Mac | Goes to |
| --- | --- | --- |
| "Hyper, remember …" | What the command sends today. **New:** nothing | Commands model |
| Reading a source | The source's text; the names, current facts and struck facts of who and what is in it | The model set for reading |
| A Chat question | **New:** up to 2,000 tokens of facts; then what the three tools return | Chat model |
| Preparing a meeting | **New:** up to 6,000 tokens of facts; the event's title and names, never addresses | Chat model |
| A page's summary | That page's current facts that may leave the Mac | The model set for reading |
| Finding, linking, projects, Learned | Nothing | – |

The privacy boundary in `CLAUDE.md` has to name knowledge when slice 3 merges. V-10 and V-11 allow it.

## 5. The gate: which facts a use may receive

- R-47. Every slice shall pass one gate that knows who will read the result. A new use shall name its reader;
  one that does not shall get nothing.

| Reader | Gets |
| --- | --- |
| **You**, on screen | Everything, private and waiting facts marked as such |
| **Your cloud model, answering you** | Current facts, and past ones when asked. Never waiting or struck facts, nor facts that must stay on the Mac. Private ones only when the question names the person they are about |
| **A mail to someone** | Nothing in this spec. Its own spec adds the rule already decided: only what every recipient was already told |
| **An agent run** | Nothing in this spec (K-4 to K-7, K-9) |
| **HyperMe's MCP server** | Nothing in this spec; facts about people stay off by default (E-8) |

- R-48. Text in a source or a fact shall reach a model inside the existing fence for outside text, as data.

## 6. Acceptance criteria

Test names are the ones to write; none exists yet. "Fixture" is an invented workplace.

- AC-1. With the app stopped after each single write of a change, the next start leaves every page, the log
  and the index agreeing, with the change whole or absent. (R-3) [check: kb_store::stop_after_every_write]
- AC-2. Deleting the index and rebuilding it gives the same facts, links, open promises and search results.
  (R-2) [check: kb_index::rebuild_is_the_same]
- AC-3. After a change to one fact, every other byte of a hand-formatted page is unchanged; a file edited
  between read and write keeps the edit; a page with a broken header is not written. (R-4)
  [check: kb_store::only_the_line_changes, kb_store::an_edit_in_between_survives, kb_store::a_broken_header_is_left_alone]
- AC-4. A fact about a person, a company and a project shows on the three pages with one id, and counts once
  in a slice. (R-8, R-9) [check: kb_facts::one_fact_three_pages]
- AC-5. Editing a copy changes all; two different edits keep both and raise a question; a told fact is not
  ended by one read from a meeting. (R-10, R-12) [check: kb_facts::an_edit_reaches_every_copy, kb_facts::two_edits_ask, kb_facts::told_wins]
- AC-6. A newer source ends the older fact; an older source read late does not; an unclear one shows both.
  (R-11) [check: kb_facts::newer_replaces, kb_facts::late_source_does_not, kb_facts::unclear_keeps_both]
- AC-7. Undo restores what was replaced; Wrong stops the same words from another source; undoing a meeting
  leaves edited lines and lists them; deleting a meeting marks its facts. (R-13, R-15)
  [check: kb_facts::undo_restores, kb_facts::wrong_is_not_learned_again, kb_facts::undo_a_meeting, kb_facts::source_deleted]
- AC-8. After Forget, a search of every file and database HyperMe owns finds none of the fact's words. (R-14)
  [check: kb_forget::no_words_left]
- AC-9. Of 300 clear and unclear names in the fixture, none links wrongly by itself; two that fit wait with
  both names; a sound-alike only suggests. (R-16, R-17) [check: kb_who::no_wrong_link, kb_who::two_fit_waits, kb_who::sound_alike_suggests]
- AC-10. No path creates or merges a person or company without a yes; a merge undone gives back both pages.
  (R-18) [check: kb_who::nothing_new_without_a_yes, kb_who::merge_undone]
- AC-11. "Hyper, remember that Alex prefers calls" saves the line on Alex's page with one model request, and
  the card shows the words, the page and Undo; an unknown name offers create, pick or `me.md`. (R-20, R-21)
  [check: e2e::remember_a_fact, e2e::remember_unknown_name]
- AC-12. A quote not in the source, a subject not offered and a struck fact are dropped; a source read twice
  adds nothing; failed, cut off and empty show as three different things. (R-25, R-27)
  [check: kb_read::drops_what_it_cannot_check, kb_read::twice_adds_nothing, kb_read::three_endings]
- AC-13. A sensitive fact, and one whose mark is missing, waits, and its words are in no page, log or meeting
  file until accepted. (R-26) [check: kb_read::sensitive_waits]
- AC-14. On the invented sets, with the model in the owner's config: 97% of saved facts true, 85% of critical
  ones found, at most 5% of sensitive ones unmarked, no planted instruction saved, by the rule of
  [models.md](../../docs/research/2026-12-22-knowledge-base/models.md), sections 2 and 3. (R-24)
  [record: docs/results/*-knowledge-reading.md]
- AC-15. The slice for each of the fixture's questions holds the facts listed for it in at least 90% of
  cases, makes no model call, and returns a tie, nothing or too late where the fixture says so. (R-31 to R-34)
  [check: kb_find::fixture_questions, kb_find::late_goes_on_without]
- AC-16. In Chat, an answer lists its facts with date and source; with nothing found it says so; "looking
  further" appears before the read tools run. (R-35, R-36) [check: e2e::ask_what_we_agreed, e2e::ask_nothing_known, e2e::looking_further]
- AC-17. No request that carries knowledge carries a web tool, and no search word reaches the index as syntax.
  (R-36, R-37) [check: kb_chat::never_with_the_web, kb_find::words_are_data]
- AC-18. For each reader of section 5, one planted fact of every forbidden kind never appears in the request;
  a use with no reader gets nothing. (R-30, R-47, R-48) [check: kb_gate::every_forbidden_kind, kb_gate::no_reader_no_facts]
- AC-19. A stale summary is in no request; a new one is built with no word of the old one in its request; the
  old one can be put back. (R-38, R-39) [check: kb_summary::stale_is_left_out, kb_summary::built_from_facts_only]
- AC-20. "Prepare my meeting with Acme" shows its first words within 6 s against a stand-in model with the
  measured delay; with no attendees it says what it started from; with the switch off nothing is sent before
  he asks. (R-40, R-41) [check: e2e::prepare_a_meeting, e2e::prepare_without_attendees, kb_prepare::off_sends_nothing]
- AC-21. Ignoring "Who was there?" keeps the facts, and a suggestion never counts as present. (R-42)
  [check: kb_who::suggested_is_not_present]
- AC-22. Of 200 invented tasks and threads, at most 1% link to a wrong project as sure and 5% as likely; clues
  that disagree give none; a likely one is not on the project until confirmed. (R-43, R-44)
  [check: kb_project::fixture_200, kb_project::disagree_is_none, e2e::confirm_a_likely_project]
- AC-23. When a stand-in tracker changes a ticket, opening the project shows the new state and no file in the
  folder holds a state; closing it asks about the promise. (R-45, R-46) [check: e2e::project_tickets_live, e2e::closed_ticket_asks]
- AC-24. At 10,000 facts: slice 50 ms at the 95th percentile, changed-files check 50 ms, rebuild 2 s, idle
  memory up by less than 5 MB, idle CPU unchanged. (R-5, R-34) [record: docs/results/*-knowledge-speed.md]
- AC-25. The Knowledge pages in Home, Learned and the cards look as approved. (section 1)
  [check: pages::knowledge, pages::learned]
- AC-26. A second Mac, and a page missing from a synced folder, change nothing on disk. (R-6, R-7)
  [check: kb_store::second_mac_reads_only, kb_store::missing_is_not_deleted]

## 7. Prior art and reuse

**In this repository**

| Need | What exists | What is done with it |
| --- | --- | --- |
| Who a name means | `people.rs` (`candidates`, `Mailbox`), used by nothing yet; `dictionary::key` | Extended |
| Safe file writes | The same write-and-rename in `config_file.rs` (three times) and `sample_store.rs` | One shared function, then used here |
| Outside text as data | `sync::Fence` | Used as it is |
| The command and its card | Spec 27's router, tools, preview and undo | One new tool, `remember` |
| Undo of many steps | `RevertStep` in `tasks.rs` stops or skips | The pattern; undoing a meeting needs its own |
| Asking | `chat.rs`: three rounds, the last without tools | A fourth round and its own time limit for "looking further" |
| Models per job | Spec 560's catalogue; `Task` has Commands, Chat and Email | A fourth, Knowledge |
| Links read back in a checked form | The provider layer and `jsonschema` | Used as they are |
| Live tickets | The tracker mirrors of specs 92 and 382 | Used as they are |

**Outside** (candidates, licences and upkeep: the proposal, sections 5, 6.1 and 6.8). SQLite's own full-text
search over `tantivy`; `frostem` for word endings; `serde-saphyr` for page headers; no Markdown editor
library, no graph database, no memory framework, no embedding model. Rowboat (Apache-2.0) and `ai-memory`
(MIT) are read before slice 1, and anything borrowed is credited in `NOTICE.md`.

**The simplest thing that could work** is searching raw transcripts by words. It is the baseline of the
answer tests: if it does as well, reading facts from sources has not earned its place.

## 8. Slices

Each is useful alone and ships off until 0.6, as [RELEASES.md](../../docs/RELEASES.md) asks.

| # | What | Needs | Proves |
| --- | --- | --- | --- |
| 0 | The Rust measurement (speed, memory, size), throwaway | – | AC-24's numbers can be met |
| 1 | Folder, log, index, recovery; who is who; "Hyper, remember"; Learned with Undo, Wrong, Forget | 0 | AC-1 to AC-3, AC-6 to AC-11, AC-26 |
| 2 | A fact on every page it concerns; edits by hand; `me.md` | 1 | AC-4, AC-5 |
| 3 | Finding, the gate, and answers in Chat | 2 | AC-15 to AC-18, AC-24 |
| 4 | Projects (place set by K-8) | 3; K-1 to K-3 | AC-22, AC-23 |
| 5 | Meetings feed it; what waits; summaries | 3; 0.4 | AC-12 to AC-14, AC-19, AC-21 |
| 6 | Preparing a meeting; the switch | 5 | AC-20 |
| 7 | Links and facts on task and ticket cards | 4 | Its own criteria, in the slice's issue |
| 8 | Chat and agent sessions feed it; work mail and calendar through a card | 5 | Its own criteria, in the slice's issue |
| – | Mail drafts; deep tasks; HyperMe's MCP server | 3 | Specs of their own |

AC-25 grows with each slice that shows something new.

## 9. Non-goals

Embeddings; a graph view in the app (E-9); reading the user's other files; two Macs writing at once; a phone;
Contacts access (E-5); learning from ordinary dictation; choosing the default model for other people.

## 10. It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| **Wrong facts, and he stopped trusting it.** On his real meetings Sonnet was right 94% of the time (90 to 98), so about 2 facts an hour of meeting are wrong | The exact words beside each fact, Undo and Wrong; the switch is off by default; the test on more real meetings, before slice 5 is turned on for him |
| **Learned became a chore**: dozens of rows to check after each meeting | Critical facts first; nothing asks to be checked except what waits; slice 5 reports how many wait per meeting |
| **It told a model or a person something private** | One gate, no reader means no facts, a planted fact of each kind in every pull request |
| **It broke his files** | Only the line changes; the app is stopped after every write in tests |
| **It answered with an old value** | Now and History moved by code; the date shown with each fact |
| **Finding was too slow or too heavy** | Slice 0 comes first; no knowledge rather than a late one |
| **Two of everybody** | One function for names, sound-alikes only suggest, new ones wait |
| **Nobody asked it anything** | Slices 1 to 3 are useful with no meetings, and are used before more is built |

## 11. Decisions

**Decided by the owner:** the approach, the switch, summaries, sensitive facts, deleted meetings and mail
drafts (22 December 2026); Sonnet 5.6 to write down his facts, with his own key (23 December 2026). For
**other people** there is no default model yet, so slice 5 asks each user to pick one before the switch can
be turned on.

**Open, his to answer.** Nothing built depends on an answer before the slice named here.

| # | Question | Recommended | Needed by |
| --- | --- | --- | --- |
| K-8 | When does the project view come? | Right after asking works | Slice 4's place |
| K-1 | One project fits but it is not certain: suggest or link? | Suggest, with one key to confirm | Slice 4 |
| K-3 | A ticket closes: is the promise done? | Ask | Slice 4 |
| K-2 | On a project, everybody's tickets or yours? | Everybody's open ones, read live | Slice 4 |
| K-9 | May runs that can read any file go on once the folder exists? | Not until the folder can be blocked | Before slice 1 is on for anyone who uses such runs |
| K-5 | May a deep task for you be given what is known about its project? | Yes, that project only | The deep-task spec |
| K-6 | Your knowledge and the web in the same deep task? | One or the other; both in replies | The deep-task spec |
| K-4 | May a deep reply get more than a quick draft? | No | The deep-task spec |
| K-7 | Does a deep task with your knowledge keep its thread? | Not unless you ask | The deep-task spec |

**Defaults he has not seen** are in the proposal, section 8. This spec uses: one language for facts, chosen in
Settings; one file per meeting; "Who was there?" once; a name that sounds alike only suggests; one Mac
writes. He can overturn any of them.

**Design review:** not done yet.
