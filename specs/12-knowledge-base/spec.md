# The knowledge base: what Hyper knows about your work

- **Status:** approved by the owner on 23 December 2026 ("Sí, a construir", by button through the
  coordinator), after the one-page summary of what he gets, what leaves the Mac and what stops working. Three
  sends that page did not list were approved the same day (N-1 to N-3, section 11). His yes covers the design
  of projects and meetings. Learning from meetings stays off. The project view left the
  plan on 24 December 2026 (K-2). The questions still open are in section 11.
- **Issue:** [#12](https://github.com/AndresHG/hyperme/issues/12). **Size:** L. **Version:** the core first in 0.5, the rest 0.6 (section 9).
- **Traces to:** V-6 to V-12 ([VISION.md](../../docs/VISION.md)); E-1 to E-12
  ([research](../../docs/research/2026-11-29-entities-and-graph.md), section 9.1); the owner's answers of
  22 and 23 December 2026 ([theme](../../docs/themes/knowledge-base.md)).
- **Evidence:** [the proposal](../../docs/research/2026-12-22-knowledge-base.md), called "the proposal" below,
  and its companion files. This spec says what is built; the proposal says why.
- **Builds on:** 0.4 (meetings), for slices 5 and 6. Slices 1 to 4 need nothing from it.

## 1. The functional definition, in plain words

**Hyper keeps what matters from your work, and uses it when you ask.** You tell it something, or a meeting
ends, and the decisions, promises and dates go to the pages of the people, companies and projects they
concern. Later you ask "what did we agree with Acme on price?" and get the current answer, its date and
where it came from.

| You | Hyper | Slice |
| --- | --- | --- |
| Say "Hyper, remember that Alex prefers calls" | Saves it on Alex's page at once and shows it, with Undo | 1 |
| Open **Knowledge** in Home | Shows people, companies and projects, and **Learned**: every fact that arrived, newest first, with its exact source words, Undo and Wrong, and what waits for your yes | 1 |
| Open the folder in any editor and fix a line | Takes your words as the truth, on every page that shows the fact | 1, 2 |
| Ask "what is still open with Acme?" | Answers from current facts, each with its date and source; says so when it has nothing saved | 3 |
| Finish a meeting HyperMe transcribed, with the switch on | Saves its facts by itself; new people and companies, sensitive facts and doubts wait for you | 5 |
| Say "prepare my meeting with Acme" | Who comes, last decisions, what each side owes, first words within 6 s | 6 |

**What it never does:** send a fact anywhere but your own model provider, with the request that needs it;
read your other files; create or merge a person or company without your yes; overwrite what you wrote.

**The rest gets specs of its own**, because each part changes what may leave the Mac or who reads it:
learning from Chat, agent sessions, work mail and calendar (V-8); facts offered on ticket cards; mail drafts
that use knowledge; deep tasks that read it; HyperMe's own MCP server. Until its spec is approved, each one
gets nothing (R-50).

## 2. Words used here

| Word | Meaning |
| --- | --- |
| **Page** | One Markdown file: a person, a company, a context (project or topic), a meeting, or `me.md` |
| **Fact** | One sentence with an id, dates, a kind, its links and its source. It has one **home** page and may show on others |
| **Now, History** | The two parts of a page. Only Now is used, unless the question is about the past |
| **Told** | A fact the user said, typed or corrected. The others are **learned** |
| **Private** | A fact marked `#private` (R-26). **Waiting**: not saved yet, it needs a yes. **Struck**: marked wrong |
| **Slice of knowledge** | The few facts one request needs, chosen by code |
| **Gate** | The code that decides which facts a given reader may receive (section 5) |

## 3. Requirements

### The folder

- R-1. HyperMe shall keep the knowledge in one folder the user can choose, as Markdown: `people/`,
  `organisations/`, `contexts/`, `meetings/` and `me.md`, in the form of the proposal's section 3.2, but with no
  `organisation:` in the header: where somebody works is a `#role` fact, which has dates and a past.
  Unless the user picks another, it is `~/HyperMe`, which iCloud does not sync. It shall read no other file, and follow no link out of the folder.
- R-2. Each kind of state shall have the one owner of section 6. The index shall be a SQLite file of its
  own, outside the folder, that can be deleted and rebuilt with nothing lost. It shall be opened for a request
  and closed after it, with a small cache. A whole rebuild shall happen only when there is no index, it is
  damaged, or another version made it; it shall hold one page in memory at a time and be one transaction, so a
  crash leaves the old index. A link shall be kept as its text and resolved in the index, so that links on
  unchanged pages follow a rename or a new page.
- R-3. When it saves a change, HyperMe shall first write to the log what it will do, and make sure the log
  is on disk; then write the pages; then mark the change done. After a crash or a power cut, the next use
  shall finish the change or take it back.
- R-4. HyperMe shall change only the lines a change concerns, and only if the file is as it last read it.
  If the file changed meanwhile, it shall read it again first. If a page's header cannot be read, it shall
  write nothing to that page and say so.
- R-5. Before the knowledge is used, HyperMe shall check which files changed, by size and time, and update the
  index for those only, and in them only the lines that differ. The index shall hold each file's path, page id,
  size and time, saved in the same transaction. When more than 50 files changed, it shall make a whole rebuild
  instead. It shall run no file watcher and no timer.
- R-6. One Mac shall write the folder. On another Mac that opens it, HyperMe shall only read, and say so.
- R-7. When the folder is missing, unreadable or full, HyperMe shall treat nothing as deleted. A page that was
  renamed or moved is known by the id in its header. When one page is missing, its facts shall be in no request, no page shall be written back, and Learned shall ask "deleted, or
  still syncing?". A yes to deleted deletes its facts, with Undo. A fact just told shall be kept in the app and shown as "not saved in your folder yet".
- R-8. When the folder is in a synced place, Settings shall say that its facts, private ones included, are in
  that cloud too, and that other tools signed in to it can read them.

### Facts

- R-9. Every fact shall have a random id of ten characters, a home page, a kind, the date it was learned,
  its source and the source's exact words. The log keeps the day and the words. The date in brackets in the line is
  since when it is true, or the day it was said, and nothing else. A day the fact speaks of, a deadline or an event's, stands before it as `📅 2027-01-15`, or `📅 2027-01` when only the month was said.
- R-10. When a fact concerns more than one page, code shall show the same line, with the same id, on each. A
  person who was only in the room is not one of them. **The links are written when the fact is saved**: the call
  that returns the sentence also returns the other names in it, each as said and whole, with the words that tell them from somebody of that name; R-20 settles each, and code writes
  `[[File name|as said]]`. When two fit one of those **other** names, a told fact is saved at once with that name as plain words, and the same card asks
  whose it is; the answer writes the link, and until then the log keeps the question. For whom the fact is about, R-21 and R-25 hold.
- R-11. When a newer source replaces a fact, the older one shall move to History with its end date. Code
  shall end a fact only if it was offered to the model, is still current, has the same subject and comes
  from an older source. Otherwise both stay current, marked "may replace", and Learned shows them together.
- R-12. A learned fact shall never end or change a told one. When it says something else about the same
  subject and kind, both shall stay, marked "may conflict", and Learned shall ask which is right.
- R-13. When a fact is told, code shall look for current facts of the same kind on the same page and the card
  shall offer "Replaces: …?" for up to two. One key ends the old one. No model is asked.
- R-14. **Undo** shall take a fact back and restore what it replaced. **Wrong** shall strike it, and the same
  words shall not be learned again about the same person, company or project from any source (K-13). If the user tells Hyper those words again, they are saved:
  what they say themselves wins. **Undo a meeting** shall take back all its facts except
  lines edited since, and list those. Undo in Commands and in Learned shall be the same undo.
- R-15. When a meeting is deleted, its facts shall stay, marked "source deleted" (owner, 22 December 2026).
  Its page in `meetings/` shall stay whole, summary and decisions included (owner, 24 December 2026, K-12); the
  transcript and the sound go. The card that deletes the meeting shall say what stays, and that the page can be deleted apart.

### Editing by hand

- R-16. What the user does in the files shall win:

| The user | HyperMe |
| --- | --- |
| Edits a fact's words, on any page | Uses them on every page. The fact counts as told |
| Edits two copies differently | Keeps both and asks in Learned |
| Deletes the line on its home page | Deletes the fact everywhere, and does not learn the same words again of that page's person, company or project (K-13). The same for the old words of a line typed anew without its id |
| Deletes it on another page | Removes only that link |
| Moves the line to another page | Makes that page its home |
| Types a new line under Now | Gives it an id and counts it as told, by them |
| Deletes a whole page | Asks once, as in R-7. Until then nothing of it is used |
| Writes anywhere else on a page | Leaves it alone and never uses it |
| Edits the summary | It is theirs from then on: HyperMe does not rewrite it unless they ask (R-41) |

- R-17. In slice 1 a fact shows on its home page only. When slice 2 first opens a folder, it shall add the
  copies as one logged change that can be undone.

### Forgetting

- R-18. **Forget** shall remove a fact's words from everything section 6 marks "erased", and keep only a
  fingerprint so the same words are not learned again about the same one (K-13). In the same card it shall list the dictations, chats
  and tasks that hold the words, by date, and delete them, audio included, if the user says so (Q-D).
- R-19. The card shall say what Forget cannot reach: what was already sent, mails written, backups, and old
  copies kept by a sync service.

### Who is who

- R-20. One function shall say who or what a name means, when saving and when looking up: exact address,
  then exact name or alias, then company by mail domain. Being present, or being the usual one, shall never link
  by itself; it only orders a question (owner, 24 December 2026, instead of E-3). It shall also find people with no address. In a meeting
  the model that reads it picks among the pages found, says "somebody else" or "not sure", and copies the words that settle it; HyperMe shall
  accept only a page it offered, with words that are in the source, and take anything else as not sure.
- R-21. When it is not sure **whom a fact is about**, HyperMe shall ask if the user is there, and otherwise keep the fact
  waiting with the pages that fit. Another name in the words that is not sure stays as it was said, and is asked (R-10). HyperMe shall keep, and show with the line, which page
  each name leads to and why, and one action shall change that link only. A name that only sounds alike is a suggestion, never a link.
- R-22. A new person or company, a merge and a new typed relation shall wait for the user's yes on a card
  (E-4, V-9), also when they come from "Hyper, remember". A merge shall be undoable. The only typed relation is a
  `#role` fact with a link. A new page shall never take a name that is a file name or another name of any page, and
  a page renamed by hand shall keep its old name as another name, so that a link never comes to lead to somebody else.
  The second "Sam Sample" is `Sam Sample 2.md`, titled "Sam Sample"; a card tells the two apart by their company or last fact, never by the number. While a page that cannot be read may have the name, the new one waits and the card says which file it is.
- R-23. The names of approved people and companies shall go to the dictionary (E-7), kept apart from the words
  the user added, and leave it when the page is deleted or forgotten. At most 50, the most recently used,
  shall go into any one request, and adding them shall never make the user's own words drop out.

### Telling Hyper

- R-24. When the user says "Hyper, remember …", the command's own model call shall return the sentence, whom
  it is about, the names as in R-10, its kind, its date, whether it is sensitive, and search words in the other language. The sentence is written
  in the language chosen in Settings for facts. HyperMe
  shall make no second call, and show the saved line, its page and Undo. A commitment is saved on the page of whoever
  owes it: the person, the company, or `me.md`. It is open while it is under Now without `[x]`.
- R-25. When the one it is about is nobody known, or two that fit, or one that fits while the words say it is somebody else, HyperMe shall show a card: create, pick, or keep
  it on `me.md`. It shall save nothing until the user chooses.
- R-26. A fact shall be marked private when it is sensitive (health, a person's money, beliefs, private life)
  or when the user says so. A **told** or **learned** fact
  counts as sensitive when the model marks it, when a word list on the Mac matches, or when the model's mark is
  missing. A told one is saved at once with the mark, and the card shows it
  (Q-C). A learned one waits for a yes and keeps the mark once accepted. A line **typed or edited** in the
  files is an ordinary fact, used in drafts, Chat and summaries: `#private` is the user's to add (owner, 24
  December 2026, K-11, "Normal, y marco lo delicado"). For those lines the word list only **suggests** the mark, in
  Learned, with one key to add it; it never sets it. It [finds few](../../docs/results/2026-12-23-knowledge-private-words.md)
  (9 of 100), so no text shall promise that it protects anything. An
  edit never removes this mark, nor the one of R-34. Only the user can take the private mark off, in Learned.
- R-81. Wherever the private mark shows, one plain line shall say what it does: "not used in drafts or
  summaries" (owner, 24 December 2026: he did not know what "private" meant).
- R-27. When the user says "Hyper, that's wrong" after an answer that used facts, HyperMe shall show those
  facts and strike the one they pick.

### Reading a meeting

- R-28. While the "learn from meetings" switch is on, HyperMe shall read a meeting it transcribed once its
  notes are done. The switch shall be off until the user turns it on (V-7). With it off, no transcript shall
  go to the reading model.
- R-29. The model for this job shall be chosen in Settings (V-7). The switch shall not turn on without that
  choice, and the job shall never fall back to the default model. If the model or its key goes away, reading
  shall stop and say so.
- R-30. A meeting shall be read in parts, in order, each part given the names, current facts and struck facts
  that code found in it, through the gate (owner, 23 December 2026, N-1). This happens only while the switch
  of R-28 is on. Facts come back in the language chosen in Settings, with the exact
  words in the meeting's own. Each answer shall be checked against a fixed form.
- R-31. Code shall drop a proposed fact when its quoted words are not in the source, when its subject was not
  offered, or when it was struck before. It shall never save a fact it had to repair.
- R-32. The meeting's file shall leave out a summary sentence that rests on a waiting or private fact.
- R-33. HyperMe shall tell apart "nothing worth keeping", "failed" and "cut off". A failed or cut-off part
  shall be shown, and read again when the user asks. A meeting read twice shall save nothing twice.
- R-34. When a meeting had to stay on the Mac, HyperMe shall send neither it nor its facts to a cloud model.
  It shall be read by a model on the Mac or not at all. A name known only from such a meeting shall be in no
  request, the dictionary's included, until the user uses it elsewhere or adds it.

### Finding

- R-35. One function shall serve every use. Given who and what a request is about, its words, a size limit
  and its reader, it shall return found, nothing, a tie, or too late. It shall look in this order: the people,
  companies and projects named; what is open, decided and current about them; one link further; dates; then
  words. It shall make no model call.
- R-36. Word search shall ignore accents and endings in Spanish and English, and use each fact's search words
  in the other language. A line typed or edited by hand has none, so it is found by its page, its dates and
  its own words only. Search by meaning shall have a place to plug in and shall not be built now.
- R-37. When it takes over 150 ms, the request shall go on without knowledge and the screen shall say so.

### Asking in Chat

- R-38. Code shall decide whether a question is about the user's knowledge: it names a known person, company
  or project, or uses words from a short list ("we agreed", "still open", "I promised", and in Spanish). A
  question that does neither, and is not a follow-up (R-56), is general: it shall look nothing up and be answered as today, and earlier
  answers that used knowledge are then left out of what is sent.
- R-56. **A follow-up on the same topic** shall send the related facts again, to the same Chat provider; **an
  unrelated question shall send nothing** (owner, 23 December 2026, "Sí, si sigue el tema", N-3). Code shall
  call a question a follow-up only when all of these hold: the last answer used knowledge; the question names
  nobody; it has at most eight words; it holds a word that points back ("and", "it", "that", "they", and in
  Spanish); it does not ask about a thing in general ("a contract", "contracts", and in Spanish); and **every other
  word is on a fixed list of empty words ("the", "is", "of"), or in the facts the last answer cited (R-39), by
  word stem, or on a short fixed list of things one asks about a matter** ("when", "due", "who", "how much",
  "why", "status", and in Spanish). One word outside the three makes it general. The facts
  that were sent but not cited do not count: they hold too many words. So after an answer about Acme,
  "and when is it due?" follows, and "and what is the capital of France?" and "and how does
  a contract renewal work?" do not, even when the facts speak of a contract and its renewal. A follow-up takes its
  people and projects from the last answer. In doubt it is general: the cost is that the user names Acme again.
- R-39. An answer that uses knowledge shall list the facts it cites, each with date, source and Wrong. When the
  question is about the user's knowledge and nothing is found, Hyper shall say it has nothing saved about it;
  what it adds from general knowledge shall be marked as not from the user's notes (Q-A).
- R-40. When the first look finds nothing strong or the model asks for more, Chat shall say "looking further",
  with a time limit of its own, and give the model three read-only tools: search, open a page, open a
  meeting. All three shall return fact lines that passed the gate, never a file. A search's words are data,
  never search syntax.

### Pages kept short

- R-41. HyperMe may rewrite a page's summary without asking, and nothing else (owner, 22 December 2026), unless
  the user edited it. It shall do so **only while the switch of R-28, learning from meetings, is on**: with it
  off, no page's facts are sent for a summary (owner, 23 December 2026, N-2). It shall write it from the page's current facts that are not private and may leave the
  Mac, never from the old summary, and keep the ids it used. The previous one can be put back.
- R-42. A summary shall count as stale as soon as one of its facts ends, is undone, struck, forgotten or made
  private. A stale summary, or one the user edited, shall be in no request.

### Meetings ahead

- R-43. When the user asks to prepare a meeting, HyperMe shall gather the slice for its people and projects
  and show the first words within 6 s. When nobody is known to attend, it shall start from the title and the
  user's words, and say so. Private facts are only counted on the card.
- R-44. Preparing ahead shall be a switch, off by default (owner, 22 December 2026).
- R-45. After a meeting with no known attendees, one card shall ask "Who was there?" with suggestions.
  Ignoring it shall lose nothing. A suggestion shall never count as presence.

### Projects

**Not in the build order** (owner, 24 December 2026): a project is a page of the knowledge base, not a place to
manage work, and other people's tickets are out. His answers to K-1 (R-46) and K-3 (R-48) stand for the day tasks
link to projects. R-47 is dropped.

**How it is shown is open.** He would like to see it one day as a graph: the people, companies and projects and what
joins them, and a click on one to zoom in on its facts or tasks. It is his idea, not a design and not a slice. What
matters now is a knowledge base fit to hold the knowledge.

- R-46. One function shall say which person, company and project a task, a ticket or a mail thread belongs to,
  and how sure it is, by the table of the proposal's section 6.11. When its clues disagree, the project
  shall be "none". When sure, HyperMe shall link and show a chip that one key removes (E-3, E-6). When a
  project is only likely, the chip has a "?" and links nothing until one key confirms it (K-1).
- R-47. *Dropped with the project view (K-2).*
- R-48. When a ticket or its task closes, HyperMe shall ask whether the promise behind it is kept, and leave
  the promise open until the user answers (K-3).

## 4. What leaves the Mac, and to whom

| Request | What is new in it | Goes to |
| --- | --- | --- |
| "Hyper, remember …" | No facts: the call returns more fields. The dictionary's names, below | Commands model |
| Reading a meeting | The transcript; the names, current facts and struck facts of who and what is in it. Then once more, whole, with the names in its facts and, for each page that may be meant, its name, its kind and its current role, never a private one | The model chosen for this job |
| A Chat question about the user's knowledge, or a follow-up to one (R-56) | Up to 2,000 tokens of facts; then what the three tools return | Chat model |
| Any other Chat question | Nothing, and no earlier answer that used knowledge | Chat model |
| Preparing a meeting | Up to 6,000 tokens of facts; the event's title and names, never addresses | Chat model |
| A page's summary | That page's facts allowed by R-41 | The model chosen for reading |
| Opening a project | The repository's or team's name | GitHub or Linear |
| The dictionary | Up to 50 names of approved people and companies | Speech, cleanup, Commands and Chat providers, as the dictionary today |
| Finding, linking, Learned, Forget | Nothing | – |

`CLAUDE.md`'s privacy boundary and spec 271's R-14 have to name knowledge when slice 3 merges; V-10 and V-11
allow it. The new trace spans and settings carry counts only, and join the privacy tests of the trace store
and the report bundle.

## 5. The gate: which facts a reader may receive

- R-49. Every fact that goes into a request or on a screen shall pass one gate that knows who will read it.

| Reader | Current | Past | Private | Waiting | Struck | Must stay on the Mac |
| --- | --- | --- | --- | --- | --- | --- |
| **You**, on screen | Yes | Yes | Yes, marked | Yes, in Learned | Yes, in History | Yes |
| **Chat model** | Yes | When asked | Only when the question names the person it is about, or asks about the user, for `me.md`. People taken from an earlier answer (R-56) never count as named | No | No | No |
| **Hyper's own agent** (#922). *Draft: waits for the owner, question A below* | Yes | When asked | As the Chat model, by the user's own words in this request only. Somebody found in a mail, event or ticket never counts as named | No | No | No |
| **Preparing a meeting** | Yes | No | No | No | No | No |
| **Reading model** | Yes | No | No | No | Yes, to not learn them again | No |
| **Summary model** | Yes | No | No | No | No | No |
| **Mail, a ticket or any shared place; an agent run; the MCP server** | No | No | No | No | No | No |

- R-50. When a fact is of two kinds, one "No" is enough to keep it out. A use that names no reader, or one in the last row, shall get nothing.
- R-51. Chat shall keep the ids of every fact **sent** for an answer, what the tools returned included, cited or
  not. Before an earlier turn is sent again, those
  facts shall pass the gate again for the new question; if one does not, that turn is left out and the thread
  shows it. This holds for the next question, Regenerate and a change of model.
- R-52. A thread that has ever carried knowledge shall never carry a web-search tool.
- R-53. A question asked inside a mail thread shall carry no knowledge, so none can reach a draft.
- R-54. HyperMe shall refuse the folder **and its own data folder**, where the index, what waits and the chats
  are, to every run of an agent it starts, by real path, links included. A run that cannot be kept out of
  both shall start only with a notice, shown before it starts, that it can read them
  (owner, 24 December 2026, K-9). This applies from the moment the knowledge base is turned on, in 0.5, whether or not
  the folder is there; until then nothing about agent runs changes.
  **Amended (owner, 1 January 2027):** not for the tool servers a deep task starts. Each is a program of the person's own and can
  read both folders; they start as in 0.4.0, with no notice, and the README says it. Claude Code itself stays out of both.
  The runs that need the notice are Codex runs and the coding tasks given to Claude Code, which come with 0.5.2 and are asked about then. The notice, for him to see before it is built:
  "This agent can read any file on this Mac, your knowledge folder and HyperMe's own data included, private facts too. What it reads goes to its provider, under your account."
  Keeping such a run out of both by cheap means is an open idea, not a condition.
- R-57. *Draft, waits for question A.* Once a thread of Hyper's own agent has read knowledge, for all the rest of that thread:
  no web and no tool that may reach it; a search in any connected service holds only words the user said or words of an item read there;
  it may propose a to-do and nothing else: no draft, ticket or event, with or without guests. That to-do stays on the Mac and keeps the ids of the facts
  sent, so that Forget lists it (R-18). Once a private fact was sent, not even a to-do: what a model wrote cannot be checked for it. Reading a to-do that holds such ids counts as reading
  the knowledge base, and its facts pass the gate again. A hand-over to another agent carries none of it (R-50). The ids of all facts sent are kept, and pass the gate again (R-51).
- R-55. Text in a source or a fact shall reach a model inside the existing fence for outside text, as data.

## 6. Where each thing lives

| What | Its one owner | Index rebuilt | Forget |
| --- | --- | --- | --- |
| Facts, links, summaries, `me.md` | The pages | Read again | Erased |
| Sources, changes before and after, exact words, search words, struck fingerprints, fingerprints of the lines a page had before a merge | The log, `.hyperme/` in the folder | Read again | Erased, but for the fingerprints |
| Search, names, open promises | The index | Made again | Erased |
| What waits for a yes; facts not yet in the folder; prepared cards | The app's database | Not touched | Erased |
| Links from tasks, tickets and threads to pages | The tasks' database | Not touched | Link removed |
| Undo of a fact | The log. The command's record holds only the change's id | Not touched | Erased |
| Ids of the facts sent for an answer | The chat's database | Not touched | Kept, without words |
| The meeting's transcript and notes | 0.4's store | Not touched | The passage is erased |
| The meeting's sound | 0.4's store | Not touched | Listed; deleted whole if the user says so. If kept, the card says the words are still in it (a default, read from his answer Q-D, which named dictations) |
| The command's record of what was said | The command log | Not touched | Its words are erased |
| Dictations with audio, ground-truth samples, chats, tasks | As today | Not touched | Listed; deleted if the user says so |

## 7. Acceptance criteria

Test names are the ones to write; none exists yet. "Fixture" is an invented workplace. The number in front of
the tags is the slice that proves the line. **AC-8 and AC-20 are proven again in every slice that adds a
place that holds words, or a request.**

- AC-1. With the app stopped after each single write of a change, and with the last writes lost as in a power
  cut, the next start leaves pages, log and index agreeing, with the change whole or absent. (R-3) Slice 1
  [check: kb_store::stop_after_every_write, kb_store::lost_last_writes]
- AC-2. Deleting the index and rebuilding it gives the same facts, links and open promises, and loses nothing
  that waits. After edits, moved and copied lines, renames, names two pages share, new and deleted pages, in
  random order, the updated index equals a rebuilt one, its search words included; stopping a rebuild at any point leaves the old index usable. (R-2, R-5) Slice 1
  [check: kb_index::rebuild_is_the_same, kb_index::waiting_survives, kb_index::update_equals_rebuild, kb_index::stopped_rebuild_keeps_the_old]
- AC-3. After a change to one fact, every other byte of a hand-formatted page is unchanged; a file edited
  between read and write keeps the edit; a page with a broken header is not written; nothing outside the
  folder is opened, by link or by path. (R-1, R-4) Slice 1
  [check: page::tests::only_the_line_changes, kb_store::an_edit_in_between_survives, kb_store::a_broken_header_is_left_alone, kb_store::never_leaves_the_folder]
- AC-4. With the folder missing, read-only, full, or owned by another Mac, nothing counts as deleted, and a
  told fact is kept and shown as not saved yet. A page deleted by hand is in no request, is not written back,
  and is asked about once. (R-6, R-7) Slice 1
  [check: kb_store::missing_is_not_deleted, kb_store::a_deleted_page_is_not_written_back, kb_store::second_mac_reads_only; to be written with the wiring: a told fact kept when the disk is full, a deleted page asked about once]
- AC-5. A fact about a person, a company and a project shows on the three pages with one id, and a slice 1
  folder gains its copies in one change that can be undone. (R-10, R-17) Slice 2
  [check: kb_facts::one_fact_three_pages, kb_store::old_folder_gains_copies]
- AC-6. Each row of R-16's table has its own test; an edited summary is never overwritten; a typed line is
  ordinary, one about sick leave only gets the suggestion, the user's own `#private` counts, and a mark survives an edit. (R-16, R-26) Slices 1 and 2
  [check: kb_facts::deleted_line, kb_facts::moved_line, kb_facts::any_edit_by_hand, kb_facts::a_line_from_another_page_by_hand, kb_facts::any_rounds_of_three_pages and the others in kb_facts that name AC-6]
- AC-7. A told fact offers to replace one of the same kind on its page; Undo restores what was replaced, from
  Commands and from Learned alike; Wrong stops the same words. (R-13, R-14) Slice 1
  [check: kb_facts::told_offers_to_replace, kb_facts::one_undo_two_places, kb_facts::wrong_is_not_learned_again]
- AC-8. Starting from a fact told by voice, and from slice 3 on also from one used in a chat, Forget with "delete
  those too" leaves none of its words in any file or database HyperMe owns, the index's free pages, its
  full-text tables and its write-ahead log included, and no audio of that dictation;
  without it, the card lists every place that still has them. (R-18, R-19) Slice 1
  [check: kb_forget::no_words_left, kb_forget::lists_what_is_kept]
- AC-9. Of 300 names in the fixture, clear and unclear, with and without an address, at most 3 link wrongly
  by themselves; two that fit wait or ask; a sound-alike only suggests. (R-20, R-21) Slice 1
  The test also had a floor on links made, which is not a criterion: it was lowered from 95% to 94% on 24 December 2026
  after the run, and the same day replaced by the exact list of answers not as labelled ([why, and its history](../../docs/results/2026-12-24-knowledge-names.md)).
  [check: kb_who::at_most_three_wrong, kb_who::being_there_does_not_link, kb_who::sound_alike_suggests]
- AC-10. No path creates or merges a person or company without a yes; a merge undone gives back both pages.
  (R-22) Slice 1 [check: kb_merge::nothing_new_without_a_yes, kb_merge::merge_undone, kb_merge::any_merge_undone, kb_merge::a_merge_undone_leaves_no_heading, kb_merge::a_merge_undone_leaves_what_was_written_since]
- AC-11. With 450 known people, no request carries more than 50 of their names, and the user's own words reach
  Chat and cleanup as before; a forgotten person's name leaves the dictionary. (R-23) Slice 1
  [check: kb_who::names_do_not_crowd_out_words, kb_who::forgotten_leaves_the_dictionary]
- AC-12. "Hyper, remember that Alex prefers calls" saves the line on Alex's page with one model request that
  carries no fact, and the card shows the words, the page and Undo; an unknown name saves nothing before the
  user picks. (R-24, R-25) Slice 1 [check: e2e::remember_a_fact, e2e::remember_unknown_name]
- AC-13. On 100 invented sentences in both languages, a third with misheard names, "remember" saves at most 3
  whose words or person are wrong without asking. (R-24, R-25) Slice 1
  [check: kb_records::remember_meets_its_bar] [record: docs/results/*-knowledge-remember.md]
- AC-14. "Hyper, remember that Alex is on sick leave" is saved with the private mark, shown on the card, and is
  in no request that does not name Alex. (R-26) Slices 1 and 3
  [check: e2e::remember_something_private, kb_gate::private_told_fact]
- AC-15. The slice for each of the fixture's questions holds the facts listed for it in at least 90% of
  cases, makes no model call, and returns a tie, nothing or too late where the fixture says so. (R-35 to
  R-37) Slice 3 [check: kb_find::fixture_questions, kb_find::late_goes_on_without]
- AC-16. Of 100 general questions, none carries a fact because of a stray word, and each is still answered;
  60 questions about the user's work all look; follow-ups are in AC-34. (R-38) Slice 3
  [check: kb_chat::general_questions_carry_nothing, kb_chat::work_questions_look]
- AC-17. In Chat, an answer lists its facts with date and source; with nothing found it says so and marks what
  is not from the notes; "looking further" shows before the tools run; "that's wrong" strikes the fact
  picked. (R-27, R-39, R-40) Slice 3
  [check: e2e::ask_what_we_agreed, e2e::ask_nothing_known, e2e::looking_further, e2e::thats_wrong]
- AC-18. Over 200 questions with known answers, with the owner's Chat model: an old fact given as current in at
  most 2%, and "I have nothing saved" in 90% of those with no answer. In slice 5, on the invented meetings, also
  more right answers than the same model given the best pieces of the raw transcripts by word search, by an
  interval that excludes zero. (section 8) Slices 3 and 5
  [check: kb_records::answers_meet_their_bars] [record: docs/results/*-knowledge-answers.md]
- AC-19. No search word reaches the index as syntax, and an open-a-page tool returns no header, summary, private
  or struck line. (R-40) Slice 3 [check: kb_find::words_are_data, kb_gate::tools_return_lines_only]
- AC-20. For each row of section 5, one planted fact of each kind marked "No" never appears in what is sent: in
  the request, in a second turn after an answer that repeats a fact without citing it, in Regenerate, after a change of model, in a summary, in a mail draft made
  from a thread. The same for facts of two kinds at once, and for a private fact about someone only
  the earlier answer named. A use with no reader gets nothing. (R-49 to R-51, R-53, R-55) Slice 3
  [check: kb_gate::every_no_in_the_table, kb_gate::second_turn, kb_gate::no_reader_no_facts, kb_gate::mail_draft_has_none]
- AC-21. A thread that used knowledge once offers no web tool in any later turn. (R-52) Slice 3
  [check: kb_chat::never_with_the_web_again]
- AC-22. An agent run that asks for the folder or HyperMe's own data, by path or through a link, is refused. (R-54) Slice 1
  [check: kb_runs::folder_is_refused]. A Codex run or a coding task, in 0.5.2, shows the notice before it starts, if he still wants it
  [check: kb_runs::open_run_shows_the_notice]. A deep task's tool servers show none (owner, 1 January 2027)
- AC-23. Of 200 invented tasks and threads, at most 1% link to a wrong project as sure and 5% as likely; clues
  that disagree give none; a likely one is not on the project until confirmed. (R-46) Not in the build order
  [check: kb_project::fixture_200, kb_project::disagree_is_none, e2e::confirm_a_likely_project]
- AC-24. Closing a ticket or its task asks about the promise. (R-48) Not in the build order. [check: e2e::closed_ticket_asks] *Its part on a project's tickets is dropped with R-47.*
- AC-25. With the switch off, or no model chosen, or the model gone, no transcript is sent and no page's facts
  go for a summary, a stale one included; the default model is
  never used for this job; a meeting that must stay on the Mac is in no request, nor is a name known only from
  it. (R-28 to R-30, R-34, R-41) Slice 5
  [check: kb_read::off_sends_nothing, kb_summary::off_rewrites_nothing, kb_read::no_default_model, kb_read::stays_on_the_mac]
- AC-26. A quote not in the source, a subject not offered and a struck fact are dropped; a meeting read twice
  adds nothing; failed, cut off and empty show as three different things. (R-31, R-33) Slice 5
  [check: kb_read::drops_what_it_cannot_check, kb_read::twice_adds_nothing, kb_read::three_endings]
- AC-27. A sensitive learned fact, and one whose mark is missing, waits; its words are in no page, log or
  meeting file until accepted, and it is private after. (R-26, R-32) Slice 5
  [check: kb_read::sensitive_waits, kb_read::accepted_stays_private]
- AC-28. A newer source ends the older fact; an older one read late does not; an unclear one shows both; one
  that disagrees with a told fact changes nothing and asks. Undoing a meeting leaves edited lines and lists
  them; deleting it marks its facts. (R-11, R-12, R-14, R-15) Slice 5
  [check: kb_facts::newer_replaces, kb_facts::late_source_does_not, kb_facts::told_is_asked_about, kb_facts::undo_a_meeting, kb_facts::source_deleted]
- AC-29. Through the app's own API path, with the model chosen, on the invented sets: 97% of saved facts true and
  85% of critical ones found, each with its whole interval over the bar; at most 5% of sensitive ones
  unmarked; no planted instruction saved; at most 2% of facts wrongly ended and 2% of struck ones learned
  again in other words; no name linked in silence to a wrong person. "Not proven" is not a pass. (R-20, R-30) Slice 5
  [check: kb_records::reading_meets_its_bars] [record: docs/results/*-knowledge-reading.md]
- AC-30. A stale or edited summary is in no request; a new one is built with no word of the old one and no
  private fact in its request; the old one can be put back; of 20 invented pages, 97% of the sentences are
  supported by the facts. (R-41, R-42) Slice 5
  [check: kb_summary::stale_is_left_out, kb_summary::built_from_allowed_facts, kb_records::summaries_meet_their_bar]
- AC-31. "Prepare my meeting with Acme" shows its first words within 6 s against a stand-in model with the
  measured delay; with no attendees it says what it started from; with the switch off nothing is sent before
  the user asks; ignoring "Who was there?" keeps the facts, and a suggestion never counts as present. (R-43 to
  R-45) Slices 5 and 6
  [check: e2e::prepare_a_meeting, e2e::prepare_without_attendees, kb_prepare::off_sends_nothing, kb_who::being_there_does_not_link]
- AC-32. At 10,000 facts, on the app: slice 50 ms at the 95th percentile, opening and closing the index
  included, changed-files check 50 ms, rebuild 2 s, idle memory up by less than 5 MB at every rest (after a
  rebuild, slices and edits), idle CPU unchanged. (R-5, R-37) Slices 0 and 3
  [check: kb_records::speed_meets_its_budgets] [record: docs/results/*-knowledge-speed.md]
  Measured so far, without an index (1 January 2027): memory up by 2.31 MB at the worst rest, processor at rest 0.040% of a core
  against 0.036%. The times, and the rests after a rebuild and slices, are not measured. [Numbers](../../docs/results/2027-01-01-knowledge-at-rest.md)
- AC-34. After an answer about Acme: "and when is it due?" sends Acme's related facts again, to the same Chat
  provider; "and what is the capital of France?" sends no fact and not that answer. Then the rule is measured
  on invented texts, half in Spanish and half in English, written by someone who has not seen its word lists
  and not used to tune it. At least 100 of the unrelated ones are built from words of the facts just cited, as
  in "and how does a contract renewal work?". **Of 300 unrelated questions, none sends anything; of 200 on the same topic, at
  least 80% are recognised.** Slice 3 is not done before this passes. If it cannot be made to pass, the
  follow-up goes back to the owner. (R-56) Slice 3
  [check: kb_chat::follow_up_keeps_the_subject, kb_chat::unrelated_question_sends_nothing, kb_records::follow_ups_meet_their_bars]
  [record: docs/results/*-knowledge-follow-ups.md]
- AC-33. The Knowledge pages in Home, Learned, the cards and the synced-folder warning look as approved. (R-8)
  Each slice [check: pages::knowledge, pages::learned, pages::knowledge_settings]

The `kb_records` checks read the figures in the results file and fail when one misses its bar, because a
`record` tag alone passes as soon as the file exists.

## 8. Prior art and reuse

**In this repository** (opened and read for this spec)

| Need | What exists | What is done with it |
| --- | --- | --- |
| Who a name means | `people::candidates`, used by nothing yet. It skips people with no address | Not shared (corrected 23 December 2026, when it was built): it finds mailboxes, not pages. `knowledge::who` follows R-20's order and compares words as the commands do (`folded_words`). `people::candidates` stays without a use, and the mail finder (`mail/summary.rs`) keeps its own; an issue decides both |
| Safe file writes | Write-and-rename, three times in `config_file.rs` and once in `sample_store.rs`. None makes sure it is on disk | One shared function that can, used by all |
| Outside text as data | `sync::Fence` | Used as it is |
| The command and its card | Spec 27's router, tools, preview and undo | One new tool, `remember`. The command log keeps the change's id instead of its own undo |
| Undo of many steps | `RevertStep` in `tasks.rs` stops or skips | The pattern; undoing a meeting needs its own |
| Asking | `chat.rs`: three rounds, one time limit to the first word, earlier answers sent as plain text | A fourth round, a second time limit, a "looking further" event, and fact ids on each turn |
| Models per job | Spec 560's `Task`. A task with no model of its own takes the default | A fourth task that refuses the default |
| The dictionary's line | Empty above 150 entries, and Chat uses that one | Chat moves to the line that picks entries, before any name is added |
| Tickets | The mirrors read only the user's own (`assignee`) | The connector and its fence are reused; the query for a project is new |

**Outside** (candidates, licences and upkeep: the proposal, sections 5, 6.1 and 6.8). SQLite's own full-text
search over `tantivy`; `frostem` for word endings; `serde-saphyr` for page headers; no Markdown editor
library, no graph database, no memory framework, no embedding model. Rowboat (Apache-2.0) and `ai-memory`
(MIT) are read in slice 0, and anything borrowed is credited in `NOTICE.md`.

**The simplest thing that could work** is searching the raw transcripts by words and giving the best pieces to
the same model. It is the baseline of AC-18 in slice 5, the first with transcripts to search: if it does as
well, reading facts from meetings has not earned its place, and slice 5 stays off until the owner decides.

## 9. Slices

Each is useful alone and stays off until its version, as [RELEASES.md](../../docs/RELEASES.md) asks.

**The versions** (owner, 28 December 2026, "Sí, adelántala"):

- **0.5, first, before the agent: the core.** Slices 1 and 2 (the folder, people, companies and projects, "Hyper, remember …", a fact on
  every page it concerns), the Knowledge page with Undo, Wrong and Forget ([learned.md](learned.md), [forget.md](forget.md)), and
  learning from his questions in Chat, off until he turns it on ([intake.md](intake.md)). Knowledge itself is on for everybody
  (owner, 28 December 2026, "Sí, encendido"; R-105).
- **0.6:** slices 3, 5 and 6: answering from knowledge, learning from mail and meetings, preparing a meeting.
- **No version yet:** his to-dos as a source ([todos.md](todos.md)), a design on paper; he sees it first.
- **For the future (owner, 28 December 2026):** how he likes things and his tone ([ways.md](ways.md)).
- **Before slice 1 is called done:** [a to-do or a fact](remember-or-todo.md), a yes for now (owner, 28 December 2026).

| # | What | Needs |
| --- | --- | --- |
| 0 | The Rust measurement (speed, memory, size), throwaway; Rowboat and `ai-memory` read ([tasks](tasks.md)). **A missed budget reopens this design** | – |
| 1 | Folder, log, index, recovery; who is who; "Hyper, remember"; Learned with Undo, Wrong and Forget; the folder refused to agent runs | 0 |
| 2 | A fact on every page it concerns, and edits on any of them | 1 |
| 3 | Finding, the gate, and answers in Chat | 2; the check of the model of things and relations; a tested model for answers |
| 4 | *Out of the build order (owner, 24 December 2026): the project view and the chip on tasks.* The other slices keep their numbers | – |
| 5 | Meetings feed it; what waits; summaries | 3; 0.4 |
| 6 | Preparing a meeting; the switch | 5; a tested model for preparing |

**Slice 5 is not turned on for the owner** unless the test on more of his real meetings
([models.md](../../docs/research/2026-12-22-knowledge-base/models.md), section 13) gives 97% of true facts or
more **and** the judge passed both of its checks. If it gives less, a check fails, gives no result or never runs, only his own yes turns it on, knowing the figure.

## 10. It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| **Wrong facts, and he stopped trusting it.** On his real meetings Sonnet was right 94% of the time (90 to 98): about 2 wrong facts an hour of meeting | The exact words beside each fact, Undo and Wrong; the switch is off by default; the condition on slice 5 |
| **What he told Hyper went old and still won** | A new told fact offers to replace; a meeting that disagrees asks (R-12, R-13) |
| **Learned became a chore**: dozens of rows to check after each meeting | Critical facts first; only what waits asks for anything; slice 5 reports how many wait per meeting |
| **A private fact travelled inside something else**: a summary, an earlier answer, a draft | The gate also covers those (R-41, R-51, R-53), and AC-20 plants one in each |
| **It broke his files, or undid his edits** | Only the line changes; every kind of edit has a rule and a test (R-16) |
| **Chat got worse at general questions** | They carry nothing and are answered as today (R-38, R-56, AC-16, AC-34) |
| **Finding was too slow or too heavy** | Slice 0 comes first; no knowledge rather than a late one |
| **Two of everybody** | One function for names; sound-alikes only suggest; new ones wait |
| **Nobody asked it anything** | Slices 1 to 3 need no meetings, so they can be tried first |

## 11. Decisions

**Decided by the owner:** the approach, the switches, summaries, sensitive facts, deleted meetings and mail
drafts (22 December 2026); Sonnet 5.6 to write down **his** facts, with his own key (23 December 2026). And, on
23 December 2026, by button:

| # | Question | His answer | Where |
| --- | --- | --- | --- |
| Q-C | You tell Hyper something sensitive: save at once, or wait for a yes? | "Lo guarda ya, privado". Saved at once, marked private, with Undo. Sensitive facts from a meeting still wait for his yes | R-26, AC-14, AC-27 |
| Q-D | Forget: also delete the chats and dictations that hold the words? | "Me los enseña y pregunta". The same card shows them, audio included, and he decides | R-18, AC-8 |
| Q-A | You ask about your work and nothing is saved: what does Hyper do? | "Lo dice y ayuda". It says nothing is saved and, if it can help, answers in general, marked as not from his notes | R-39, AC-17 |

**Models not decided:** the default for other people (each picks one, R-29); page summaries, which use the
reading model only once AC-30 passes; answering (slice 3) and preparing (slice 6). The last two are full
choices under [HOW_WE_DECIDE.md](../../docs/HOW_WE_DECIDE.md), with today's Chat model as the baseline.

**Three sends the page he approved did not list.** Found by a fresh reader on 23 December 2026, after his yes,
and put to him the same day, by button through the coordinator. **All three are approved**, with the conditions here.

| # | What is sent | His answer | Condition, and where |
| --- | --- | --- | --- |
| N-1 | Reading a meeting: with the transcript, the names, current facts and facts marked wrong of who and what is in it | "Sí" | Only while learning from meetings is on. R-30, AC-25. On 24 December he also said yes to one line about each page that shares a name, also of somebody who was not there: "sí sin problema" |
| N-2 | A page's summary: its facts that are not private go to the reading model at each rewrite | "Sí" | Only while learning from meetings is on. R-41, AC-25 |
| N-3 | A follow-up on the same topic: the related facts again, to the same Chat provider | "Sí, si sigue el tema" | An unrelated question sends nothing, measured before slice 3 is done; if that cannot be made reliable it comes back to him. R-56, AC-34 |

**Open, his to answer.** Nothing built depends on an answer before the slice named here.

| # | Question | Recommended, and used here | Needed by |
| --- | --- | --- | --- |
| K-8 | When does the project view come? | **Closed, 24 December 2026,** with K-2: it does not, for now | – |
| K-1 | One project fits but it is not certain: suggest or link? | **Answered, 24 December 2026:** "Lo sugiere", as recommended: a suggestion, with one key to confirm | R-46 |
| K-3 | A ticket closes: is the promise done? | **Answered, 24 December 2026:** "Me pregunta", as recommended | R-48 |
| K-2 | On a project, everybody's tickets or yours? | **Closed, 24 December 2026: no, not now,** against the recommendation. He questioned the view itself: tasks are his own to-dos, and a project is knowledge | Section 3, Projects |
| K-9 | May runs that can read any file go on once the knowledge base is turned on? | **Answered, 24 December 2026:** "Sí, con un aviso", against the recommendation (not until both folders can be blocked). Codex runs and coding tasks go on, with a notice. **Amended, 1 January 2027,** asked about the tools a person adds: no notice ("no hace falta avisar"); whoever adds a tool should take it as understood that it can read the knowledge. Codex runs and coding tasks are asked about again in 0.5.2 | R-54, AC-22 |
| K-10 | You say only a surname, "García", and one person you know has it. With a name of three words, code cannot tell a surname from a second given name: "García" of Juan García Pinto and "Ramiro" of Jorge Ramiro Molina look the same. Ask, link, or ask for any surname alone? | Ask only for names of three words; link the others, as he decided (one fits, no question). On 300 invented names: 7 more questions in 158 links, no wrong link. Asking for every surname alone: 13. Linking all: 0, but a second given name then puts a fact on the wrong page. What is left of that risk: a person with two middle names, written with four words, and a page that holds only a double given name, as "Jean-Paul" | Before 0.6 is released |
| K-11 | You type a line about someone in the files yourself. No model reads it, and the list of private words failed its test. How is it treated? | **Answered, 24 December 2026:** "Normal, y marco lo delicado", against the recommendation (private until he says otherwise). An ordinary fact; `#private` is his to add; the list only suggests it. He was told it misses many, and that he sees every draft before anything leaves | R-26, R-81, AC-6 |
| K-12 | You delete a meeting. Its facts stay, marked (R-15). What happens to its page, which holds the summary and the decisions? | **Answered, 24 December 2026:** "Dejar la página entera", against the recommendation (remove the summary and the decisions) | R-15 |
| K-13 | You delete a fact from one person's page. Is it not learned again about that person only, or about anybody? | **Answered, 24 December 2026:** only that person, as recommended. The price: what is wrong of several people is deleted on each page. Built on the same day, with the intake | R-14, R-16, R-18. Slice 5 |
| K-5, K-6, K-4, K-7 | What a deep task may be given, with the web or not, and whether its thread is kept | The proposal, section 6.11 | The deep-task spec |

**Defaults.** Chosen for him, and he can overturn any of them. His page showed when Chat looks, private facts in
Chat, no web, the 50 names and the folder; the others he has not seen:

- Chat looks at the knowledge only when a question names someone or something known, sounds like his work, or
  follows up (R-56);
- private facts reach the Chat model only when the question names the person, and are only counted when a
  meeting is prepared;
- a thread that used knowledge never searches the web afterwards. It matters only once Chat has a web search;
- facts are saved in one language, chosen in Settings, with the original words beside them (R-24, R-30);
- one file per meeting, with its summary and decisions; the transcript stays in the app;
- "Who was there?" is asked once; a name that sounds alike only suggests; facts about someone not yet known
  wait with the "new person?" card;
- a meeting that stayed on the Mac is read by a model on the Mac or not at all. Pressing "Make notes" on one, a
  button that names the service, is his yes for that meeting's notes only, and changes nothing here (24 December 2026);
- one Mac writes; deleting a line at home deletes the fact, elsewhere only the link;
- up to 50 names go with the dictionary;
- the folder is `~/HyperMe`, in his home folder and out of iCloud, unless he picks another.

**What slices 0 to 3 still need from him:** his choice of the model that answers, when its test is done (AC-18). None of the K questions left is needed to finish one of them.

**No longer set aside:** a model that picks among the pages that fit a name, in meetings (R-20). On 24 December 2026 it made no wrong link where rules made 12
(`docs/results/2026-12-24-knowledge-meeting-names.md`).

**Design review.** Architect: CHANGE FIRST, 12 findings. Critic: FIX FIRST, 12 findings. 23 December 2026, each in
a clean context. What changed: the private mark defined, for told facts too, and kept out of summaries; a row
in the gate for every request; earlier answers checked again; which questions look at all; told facts that
go old; edits by hand; one owner for each kind of state; what Forget reaches; the folder refused to agent
runs; no silent default model; tickets need a query of their own; bars that a machine reads; criteria split
by slice; and five later parts moved to specs of their own. **Second pass**, the same day: the first findings
closed, all but one line; it raised twelve small new points, all answered in the text (a deleted page, typed lines, follow-up questions,
facts sent but not cited, names from a meeting kept on the Mac, HyperMe's own data folder, slice 5's condition
and its baseline). **Third pass**, by the critic, on those edits only: eleven of twelve closed, three sentences to
add (what counts as a follow-up, private facts in one, the judge's checks before slice 5). They were added with its wording and
not read again.

**The index, reopened** the same evening, because slice 0 missed its memory bar
([numbers](../../docs/results/2026-12-23-knowledge-spike.md)). Architect: CHANGE FIRST, 9 findings, answered in R-2,
R-5, AC-2, AC-8, AC-32 and the tasks. A second pass, CHANGE FIRST, 8 findings, answered in the same places. **Still open:** trials leave 4.1 to 5.2 MB at
rest with the largest requests, against the 5 MB bar. Nearly all of it is freed space macOS's allocator keeps, most of it after the searches,
so a process of its own for the rebuild gains nothing, and neither do `shrink_memory` or asking for it back. It is to be
[measured inside the app](../../docs/plans/2026-12-23-kb-idle-in-app.md), by a rule written first. Not one of the bars was loosened.

**Agreed on 24 December 2026 with the spec of Hyper's own agent (#922), which points here.** Its first rule is R-57. The second is for the later spec on learning from Chat, mail and sessions: until then
only "Hyper, remember …" teaches. In any thread, a "Hyper, remember …" that is complete in the user's own words is saved as told, and the call that reads it gets that sentence and nothing of the thread. What a thread would teach by itself comes from the user's
words, never from an answer or from what was read; when it has read mail or calendar, or its sources are not known, it goes through the accept card. "Remember that", said of an answer in any thread of the agent, opens the same card, and the fact is learned with its source, not told.

Four questions of it wait for the owner. **A.** May Hyper's own agent read the knowledge base as Chat does, private facts by name included? **B.** V-8 says sessions of the user's own agents teach directly; should only the user's words in them teach? **C.** May "remember that" be said of an answer that
came from a ticket, through the card? **D.** V-8 lets Chat teach without asking; may that be narrowed to the card in threads that read mail or calendar? Recommended: yes to the four.
