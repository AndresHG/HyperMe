# The knowledge base: how it is used, and how to build it

Second round, 22 December 2026, with the owner's answers of the same day (section 8). It comes before the
functional definition and spec for 0.6 ([VISION.md](../VISION.md), V-10). No production code. He agreed to the approach in
section 6.1 and answered the six questions; the defaults listed under them have **not** been shown to him.

The first round started from storage. The owner asked to turn it round: start from what Hyper needs
when he does a task, asks something or drafts a mail; make a fact reach the person, company and
project it is about; decide word search or embeddings from use; study how Claude Code keeps its
memory; and plan how each part is tested. This version replaces the first.

The evidence is in seven companion files. They hold the links and say what is sourced, a vendor's own
number, inferred or not verified:

| File | Holds |
| --- | --- |
| [use-cases.md](2026-12-22-knowledge-base/use-cases.md) | What each feature sends today (file and line), 35 invented requests and what each needs |
| [claude-code-memory.md](2026-12-22-knowledge-base/claude-code-memory.md) | How Claude Code and seven similar tools keep memory, and what carries over |
| [products.md](2026-12-22-knowledge-base/products.md) | Assistants, meeting, mail, CRM and notes products |
| [systems-and-papers.md](2026-12-22-knowledge-base/systems-and-papers.md) | Open-source memory systems, papers, retrieval evidence |
| [libraries.md](2026-12-22-knowledge-base/libraries.md) | Libraries for each part, licences, published speeds |
| [tests.md](2026-12-22-knowledge-base/tests.md) | The full test and benchmark plan, with costs |
| [pilot.md](2026-12-22-knowledge-base/pilot.md) | The small first test, on the owner's own work data, kept off the repository |

Marks used here: **sourced** (in the companion file, with its link), **measured** (by this research),
**judgement** (our reasoning, to be tested). People and companies in the examples are invented.

## 1. In plain words

**Recommended: a folder of Markdown pages that you own, facts that are saved once and shown on every
page they concern, and a lookup that starts from who and what a request is about.** Code finds the
facts and writes the files; the model reads sources and writes sentences.

1. **Use decides the design.** Most requests name someone or something, or come with an address, an
   attendee or a ticket link. So Hyper first works out who and what the request is about, takes
   what is current about them, follows one link (Alex → Acme → the pilot) and filters by date and
   "still open". In 35 invented requests that solved about 80%, by our own judgement (section 2.2).
2. **A fact reaches every page it concerns.** "Acme moves the pilot to March", said in a meeting, is
   saved once and appears on the pilot's page, on Acme's page and in the meeting's file. Opening any of
   them shows it, and correcting it on one corrects it on all.
3. **Claude Code's memory: copy the shape, change who does the work.** Plain files, one subject per
   file, a small part always present and the rest on demand are right. But Claude Code lets the model
   browse and edit the files over many turns. A voice answer has time for about one model call, and a
   year of work has hundreds of people. So code does the finding and the writing, and the model
   browses the folder only in Chat and in the 0.5 agent, where waiting is acceptable.
4. **Words first, meaning search ready.** Word search is good at names and poor at paraphrase and at
   Spanish against English. We save facts in one language with a few search words in the other, and
   measure. If our test set still shows misses, embeddings go in. That is likelier than the first
   round assumed.
5. **Pages do not rot.** Each page has a "now" part and a "history" part; only "now" goes into a
   prompt. The short summary on top is rebuilt from the current facts, never from the old summary.
6. **Wrong facts are the main danger**, above all in a mail to someone else. Every fact keeps the
   words it came from. New people, merges and sensitive facts wait for a yes. In a mail, a fact may
   be used by itself only if that person was sent the mail it came from, invited to the meeting, or confirmed by you as present; anything else Hyper
   knows is shown beside the draft, for you to add or not.
7. **Little to add to the app.** SQLite's own full-text search, two or three small libraries, no
   model in memory, nothing running while idle.
8. **It is tested before it is trusted.** A small pilot runs first, on the owner's own work data, so he can judge
   whether the facts are right and useful. A larger invented set then covers what one workplace cannot show: finding facts, how
   critical each is, linking, categories, relations, changes, search and the final answer (about USD 355 to 530).

## 2. How it will be used

Today no feature reads any knowledge, and no request says which person or company it is about
(sourced from the code, use-cases.md, part A). What each use needs:

| Use | What Hyper must bring | How it is found | How it gets in | Time allowed |
| --- | --- | --- | --- | --- |
| **Do a task** ("remind me to send Alex the revised budget before the meeting") | Which Alex; when they next meet; what is still open | Name → person → their next event | **On the card**, after the command's call | 4 s in all, under 1 s wanted |
| **Create a ticket** ("the export is broken for Acme again") | The earlier failure; the project and its repository | Company → its project → facts, plus words | **On the card**, as "Add: failed before on 3 December" | The same; facts may arrive up to 1.5 s later |
| **Ask** ("what did we agree with Acme on price?") | The current decision, its date and source | Company → current decisions, plus words | **In the question**, then read tools if more is needed | 6 s to the first word |
| **Draft a reply** ("tell them yes, on the terms we discussed") | Who they are, terms agreed, what is promised | Exact address → person → company → project | **In the one call**, 500 to 1,000 tokens, only facts shared with every recipient (6.10) | 8 s from press to card |
| **Prepare a meeting** | Who attends, last decisions, what is open on both sides | Attendees' addresses → pages → last meeting | **When you ask**: the slice goes in the one call. A switch, off by default, prepares it ahead | **6 s to the first word** |
| **After a meeting** | Known people and projects, current decisions, so that new facts link and replace | Attendees and names said | **In the call** that reads the meeting | A minute or two |
| **Morning card** | One line: "still open with Acme: usage report" | Attendees → open commitments | **A stored line**, no model. Proposed under the same switch as meeting prep; not yet shown to him | 150 ms |
| **Hand work to an agent** | Project folder, history, limits | Named project, ticket link | **In the start message**, then the same read tools (6.11) | Under a second to build |

### 2.1 What follows from the table

1. **Exact keys come first.** Address, attendee, ticket link: no guessing. A spoken first name is the
   weak key, so a tie is asked, never guessed.
2. **"Still open" and "when" matter as much as text.** 11 of the 35 requests need a date or a state, and
   no text search gives either. So a commitment has an owner and is open or done, and every fact has
   dates.
3. **Three ways in, not one:** before the single call (drafts, meeting prep, after a meeting); a first
   slice and then tools (Chat, agents); straight on the card with no prompt (tasks, most tickets,
   the morning card).
4. **Commands stay almost free of knowledge.** A task needs a *link* to Acme, not Acme's facts in the
   prompt. There is also a small sign that extra names distract the model: inside a mail thread, ten
   dictionary names took right answers from 180 to 174 of 180; outside one they did no harm (measured
   earlier, [results](../results/2026-12-19-dictionary-in-commands.md)).
5. **Meeting prep is asked for** (owner: in general only when he asks), so it must be fast without a head start: code gathers the people, open
   commitments and last meeting within the lookup's 150 ms, and one call streams its first word within 6 s. Up to 6,000 tokens go in, which is
   the largest slice of all, so the Rust spike times this case.
6. **Drafts are the riskiest use.** Today's draft prompt forbids any fact the thread does not hold, so
   knowledge there needs a new rule (section 8, answer 1).

### 2.2 How much each way of searching solves

Our judgement on the 35 invented requests, not a measurement:

| Way of finding | Solves alone | Added in this order |
| --- | --- | --- |
| The page of the person, company or project | 20 of 35 (57%) | 20 (57%) |
| + one link step, dates and "still open" | – | 28 (80%) |
| + word search | 10 (29%) | 31 (89%) |
| + meaning search (embeddings) | **21 (60%)** | 33 (94%) |
| Nothing solves it: Hyper should ask | 2 | 2 |

Read both columns. Alone, meaning search solves twice as many as word search and as many as the pages. It adds
only two here because it comes last; put before word search, it would take most of what words add. The table assumes
every link is right and that most requests name someone. The real test is a set of questions with
known answers (section 7).

## 3. How a fact travels

An invented meeting, "Acme weekly", with Alex and Robin. Someone says: *«Vale, movemos el piloto a marzo,
y Alex nos manda el informe de uso el viernes.»*

```
  meeting ends
   │  1  code lists who is involved: attendees' addresses, names said, their current facts
   │  2  ONE model call reads the transcript → facts, each with its exact words
   │  3  code checks what it can (section 6.3); what it cannot settle waits for you
   │  4  code saves each fact once and links it to everyone and everything it concerns
   │  5  code moves the fact it replaces to History, with an end date
   │  6  pages whose "now" part changed enough get a new summary, built from the facts
   ▼
 fact 1  "the Acme pilot starts in March (was February)"
         home: contexts/Acme pilot.md      also on: organisations/Acme.md
 fact 2  "Alex sends the usage report by Friday 25 December" · open
         home: people/Alex Example.md      also on: organisations/Acme.md, contexts/Acme pilot.md
 meetings/2026-12-22 Acme weekly.md        summary, decisions, and both facts: where they were born
```

So the meeting file is where a fact is born, and the person's, company's and project's pages are where it is
used, as the owner asked.

### 3.1 One fact, several pages

- **A fact has one home**, the page of what it is about, and one id. On the other pages it concerns, code
  writes the same line, same id, under "From other pages". A copy is never a second fact.
- **Search and prompts use the fact once**, by id, so the copies cost nothing there.
- **Correcting any copy corrects the fact.** The log keeps the last line HyperMe wrote on each page, so code
  can tell which copy you edited and update the others. If you edited two copies differently, nothing is
  overwritten: both stay and Learned asks which is right.
- **Which pages: decided by code from the links**, so it can be tested without a model: the subject, each
  person, company and project linked to the fact, and the meeting. A person who was merely in the room
  is not linked.

Alternatives set aside: a fact only on its home page (opening the project's page would not show it, which
is the owner's point); and free copies written by a model (they drift apart).

### 3.2 A page

```markdown
---
id: 7f3k2m9q
type: person
aliases: [Alex, Lexi]
groups: [Customers]
organisation: "[[Acme]]"
email: alex@acme.example
---
# Alex Example

Head of purchasing at Acme. Runs the pilot on their side; owes us the usage report.

## Now
- works at [[Acme]] as head of purchasing (2024-03 →) ^f3k9p2x7qa
- prefers a call to email (2026-11-12) · told ^f8d1x0m4rt
- [ ] sends the [[Acme]] usage report for the [[Acme pilot]] by 2026-12-25 #commitment (2026-12-22) [[2026-12-22 Acme weekly]] ^f0q7r4c9ze

### From other pages
- runs the [[Acme pilot]] on [[Acme]]'s side (2026-10-02) [[2026-10-02 Acme kick-off]] ^f5t2w8k1nb

## History
- worked at [[Globex]] (2021 → 2024-02) ^f1a4c6h3vy
- ~~is based in Lisbon~~ (wrong, 2026-12-23) ^f2m5c8j6us
```

- **Now and History.** Moving a line between them is code's work, not a model's. Only "Now" reaches a
  prompt, unless the question is about the past. Claude, Rowboat and Day AI keep the past apart in a
  similar way (sourced).
- **Told or learned.** What you corrected outranks everything and is not undone later, as in Amazon Quick, Glean
  and Day AI (sourced). We add that what you said outranks what a model learned (judgement).
- **What a rebuild needs is on the line or in the log.** On the line: links, dates, kind, "told", and `#private` for a sensitive fact you
  accepted. Ids have ten random characters; with five, two facts would collide at about 10,000 facts, and
  here a shared id means "the same fact". In the log: who took part in each source, for the mail rule in 6.10.
- **One short page about you**, `me.md`: role, priorities, preferences, writing style by kind of
  recipient; at most about 4,000 characters. Chat always loads it, commands never. A draft gets only the
  writing style, since the rest is private.
- **What changes by the hour is not stored**: ticket status, event times, prices on a web page. Hyper reads
  them live through the connector (Glean's rule, sourced).

### 3.3 Summaries: the one thing a model rewrites

Products that only append end up with long, contradictory pages; ChatGPT, Claude, Glean, Supermemory and
Rowboat all run a second, consolidating pass (sourced). But memory that a model rewrites again and again
became worse than no memory in one study (sourced; puzzles, not personal facts). So:

- Moving ended facts to History is code, at once.
- The summary is rebuilt **from the current facts, never from the previous summary**.
- It is rebuilt when a fact it used has ended, was undone or was marked wrong, or when the page has gained about 8 facts (Rowboat's number, to
  test), right after the source that caused it. No timer.
- While a summary is out of date it is left out of prompts; the facts go in instead. The same goes for a stored
  morning line or a prepared meeting card.
- The summary before the last one is kept, so it can be put back. A summary never goes into a mail draft, because it
  mixes shared and private facts.
- Facts are never merged or deleted by this step. Anything of that kind stays a proposal on the tidy-up
  button (E-11, E-12).

This changes the rule that tidying runs only on a button, for the summary alone (section 8, answer 3).

### 3.4 Undo, wrong, edit, delete

| You do | What happens |
| --- | --- |
| **Undo** in Learned | The fact goes and what it replaced comes back. It may be learned again from another source |
| **Undo** after you edited the line | Hyper says it has changed since and offers "Undo anyway", as undo of commands does today |
| **Undo a whole meeting** | All its facts go, except lines you edited since, which are listed |
| **Wrong**, or "Hyper, that's wrong" | The line is struck and not learned again. Code catches the same words; the model is told to skip the same idea in others |
| Edit a line | Your words win, on every page. From then on the fact counts as told by you, not as shared in the meeting |
| Move the line to another page | The same id found elsewhere is a move: that page becomes its home |
| Delete the line on the fact's home page | The fact goes from every page, and the same words are not learned again |
| Delete it on another page | Only that link goes; the fact stays at home |
| **Forget** | The words go from pages, summaries, prepared cards, waiting proposals, log, index, undo, and the meeting's summary and transcript. Only a fingerprint stays, so that the same words are not learned again |

**Forget cannot reach** what was already sent to your model provider, mails already written, backups, or old copies kept by a sync service, and
the screen says so.

Undo of a whole meeting needs something the app does not have: undo what still fits and list the rest. Today's undo of
commands (`RevertStep` in `crates/hyperme-core/src/tasks.rs`) either stops at the first change or, with "Undo anyway", skips it. It is the
pattern to follow, not code to share.

## 4. What Claude Code does, and what we take

Claude Code loads its instruction files and the first 200 lines or 25 KB of an index, `MEMORY.md`. Each
memory is its own small file, which the model opens when an index line looks relevant. The model
decides what to write (sourced).

**Why it works so well:** the index is small and always present; a strong model reads it; many turns are
allowed; there is one user and one project; the code itself is there to contradict a wrong note; and the
user can read and fix everything. Most of these come from the *setting*, not from the file format
(judgement).

**Where our setting differs:**

| | Claude Code | Hyper by voice |
| --- | --- | --- |
| Turns allowed | Many | About one. A Haiku call took 1.2 to 1.3 s, so "choose a file, then answer" is about 2.4 s before speech |
| Things to know about | Tens of notes | 450 people, companies and projects are already over twice its index limit |
| What a wrong note does | A test fails | Someone else's terms go out in a mail |
| Typical request | Open-ended work | A name: a lookup code does well |

One user's log also found a saved rule followed in 72% of replies when only its index line was present, and in
95% with the full text (sourced, one user). So we put **the facts** in the prompt, not pointers to files.

| Piece | Ours |
| --- | --- |
| Plain Markdown, one subject per file, dates, memory treated as data and not as orders | **The same** |
| A small part always loaded, with a hard limit | **The same**: `me.md`, not the list of people |
| An index the model keeps | **Different**: SQLite, rebuilt from the files |
| The model chooses which files to open | **Only in the slow lane** (Chat, the 0.5 agent) |
| The model edits files | **Different**: it proposes facts; code writes them, with ids, dates and undo |
| Old notes overwritten | **Different**: closed with a date and kept |

**Two lanes.** The *fast lane* is code: who, what, current facts, one link, words; then one model call. The
*slow lane* gives the model three read tools (search, open a page, open a meeting) for a few turns. Chat enters
it when the fast lane found nothing strong or the model asks for more, and the screen says "looking further".
OpenClaw, a personal assistant built on the same Markdown idea, ended up with this split (sourced).

## 5. The field

Full survey in the companion files. What moved this design:

| Finding | Source | What we do |
| --- | --- | --- |
| Markdown memory is now common (Rowboat, Wispr Flow, Glean, Reflect Open); trust and correction are where products differ | products.md | Put the effort into sources, corrections and relevance |
| **Rowboat** (Apache-2.0) already keeps people, organisations, projects and topics as linked Markdown from mail and meetings | products.md 3.2 | Read its prompts and code before the spec; credit anything borrowed in `NOTICE.md` |
| **ai-memory** (Rust, MIT) has nearly our storage design | libraries.md 9 | The same |
| Extraction is weak: Mem0 found 43% of the facts and MemOS 74% in HaluMem, whose authors include a MemOS maker | systems-and-papers.md A3 | Test extraction by itself, with a bar |
| Updates are weaker: Mem0 missed 74% and the best system 37.5% | the same | Show the model the current facts, so it can say "this replaces that" |
| Exact names alone found the current fact 17% of the time when people had been renamed; one matcher for saving and finding plus a table of other names, 91% (the authors' own test) | B3 | One resolver for both, a table of aliases, and misheard forms kept as hints |
| Keeping old facts beats deleting them for questions about the past (10 to 1) and loses on questions about now (0 to 11) | A3 | Keep, close with a date, hide by default |
| Sources matter most: without them one system lost 8.6 points, without topic pages 2.9, without its graph 0.9 | A4 | Every fact keeps its source; no graph database |
| Free-form relations fit a schema 63 to 68% of the time, 96 to 98% after code and model checks | C1 | Plain links for everything, a short typed list checked by code |
| Median failure 53% on facts leaking into unrelated topics, over 18 models | products.md 10 | Load only what is linked to the request; test for *wrong* use |
| Hidden text planted false memories in 64 to 99.8% of tries when the model writes its own memory | the same | Code writes; sources are data; mail facts wait for a yes |
| Word search over raw text beat four of five memory systems on work chats | tests.md 3.1 | "Just search the transcripts" is a rival we must beat |

No independent accuracy test of these products was found.

## 6. The design

### 6.1 Five ways to build it

| | A. Pages + index, code finds | B. A + embeddings | C. Graph database | D. The model keeps the folder (as Claude Code) | E. Search raw transcripts |
| --- | --- | --- | --- | --- | --- |
| Works in one call, by voice | Yes | Yes | Yes | No: 2 or 3 calls | Yes |
| A fact reaches person, company and project | Yes, by code | Yes | Yes, but not as pages you edit | If the model remembers to | No |
| "What is still open?", "what changed?" | Yes: state and dates | Yes | Best | Weak | No |
| Other words, other language | Weak without help | Best | Good, with embeddings | Good: the model tries words | Weak |
| You read and fix the truth | Yes | Yes | No: files are an export | Yes | Nothing to fix |
| Undo, no silent merges | Yes, log | Yes | Must be built | Weak | Not needed |
| Idle memory | No change | A model must load and unload | A second database | No change | No change |
| Model calls per source | 1, plus a small one per stale summary | The same + embedding | Several | During work | 0 |

**Recommended: A, with D as the slow lane, B behind a trait, and E as the baseline to beat.**

### 6.2 Files, index and log

- **The truth is the pages plus a small log beside them.** Pages: `people/`, `organisations/`, `contexts/` (projects
  and topics), `meetings/`, `me.md`. Only these are read; HyperMe never indexes the user's other files.
- **The index is a SQLite file of its own**, rebuilt from the folder at any time: entities, aliases, facts, links,
  open commitments, full text. It is not the tasks' database, so a rebuild cannot hold up the morning card.
- **Links from tasks to pages stay in the tasks' database**, and a rebuild never touches them.
- **The log**, in `.hyperme/`, one file per Mac and month, holds each source read, each change with its line before
  and after and the words it came from, the last line written on each page, struck facts, and the search words
  in the other language. Old months are folded into a small state file, and undo text is dropped after a set time.
- **What waits for a yes is kept in the app, outside the folder**, so an unaccepted sensitive or mail fact never
  reaches a synced folder.
- **A fact is several file writes, so it needs a plan first**: the log records what will be written, then the pages are
  written, then it is marked done. After a crash, the next use finishes or takes back what was half done. A source read twice gives the
  same operation, so nothing doubles.
- **Editing your files safely**: change only the bytes of the line concerned, only if the file has not changed since it
  was read, through a temporary file and a rename (the pattern exists in `config_file.rs` and `sample_store.rs`; make
  it one shared function). If a page's header does not parse, nothing is written and you are told. No library
  found edits Markdown while keeping the user's formatting.
- **One Mac writes** in 0.6. On a second Mac sharing the folder it is read-only. File sync works on whole files, and
  two writers would lose changes.
- **No watcher**: file sizes and times are checked before the knowledge base is used. A file that is missing while the
  folder is still syncing is not treated as deleted.

### 6.3 Reading a source

| Source | When | What waits for a yes |
| --- | --- | --- |
| Meeting HyperMe transcribed (switch on, V-7) | After its notes | New people and companies, new typed relations, sensitive facts, facts where two people fit |
| "Hyper, remember …" | In the command | Nothing: saying it is the yes (E-4) |
| Chat | 15 minutes after the last turn; only your own words count as evidence | As for a meeting |
| Agent session Hyper started | At its end: your request and its final answer, not the pages it read | As for a meeting |
| Work mail and calendar | Only inside a call you asked for | Everything (V-8) |

One call per source. It sees the source, plus the people and projects code found in it with their current and
struck facts. It returns facts: subject, sentence, kind, links, dates, what it replaces, and the exact words.

**What code checks before saving:** the exact words are in the source; the subject was on the list it was given; the fact was not struck; a fact it "replaces" was on that list, is still current and has the same subject; and
the source is newer than that fact, so a meeting read late cannot end a newer one. If only the last check on replacing fails, the new fact is saved as "may
replace" and Learned shows both. The kind may differ: "starts in February" can be a date and "we move it to March" a decision.

**Dates need new code.** `commands/dates.rs` reads what people say in commands: a weekday is always the next one, and there are no month
names. Meetings also need the past ("sent it on Friday"), months ("a marzo", "el 9 de marzo") and counting from the meeting's
day. What cannot be read stays as the words said, with no date.

**What code cannot check:** that the sentence means what the words say, and whether something is sensitive. So Learned shows the
exact words beside each fact. A model marks sensitive facts, a word list on the Mac adds to it, and a missing mark
makes the fact wait. The bar is 95% caught, which means up to 1 in 20 could be saved without asking. The meeting's own summary is checked the same
way: a sentence behind a waiting fact is left out of the file until you accept it.

"No facts", "failed" and "cut off" are kept apart, so a failed meeting is read again. A long meeting is read in parts.

**Evidence rules**, after Rowboat: receiving is not doing (an invitation is not attendance, a receipt is not a
preference); an idea is not a decision; a role needs to be stated; mail nobody answered creates nobody.

**Cost**, from the app's price list, for an hour of meeting (about 17,000 tokens in and 2,500 out, estimated, before any
reasoning tokens): about USD 0.06 with a Sonnet-class model, USD 0.003 with a Haiku-class one. At 8 hours of meetings a week,
about USD 2.00 or 0.10 a month. The tests choose the model.

### 6.4 Kind, criticality and relations

- **Kind.** Ten to test: decision, commitment, date, terms, requirement, status, risk, role, preference, event. A kind
  stays only if two people agree on it and something uses it. The first version needs at least decision,
  commitment and preference.
- **Criticality**, from one question: *if this were wrong or missing in three months, what would happen?* 0 do not
  keep, 1 background, 2 useful, 3 critical (a broken promise, money, a missed date, the wrong thing sent).
  **Start with a rule**: decision, commitment, date, terms and requirement are 3; the rest 1 or 2. A model's
  rating replaces the rule only if it is at least 5 points better. It decides order in a slice and what
  Learned shows first. It never deletes anything.
- **Sensitive** (health, money of a person, beliefs, private life) is a separate mark, and waits for a yes.
- **Relations.** Every fact links by itself to what it concerns. A short typed list on top, each new one shown for a yes
  because the roadmap says a new relation is approved ("Learned with approval where it matters"). To test: works at, reports to,
  works on, responsible for, customer of, supplier of, partner of, part of, depends on, personal tie. Code checks
  that the ends fit (a person works at an organisation). Relations carry dates like any fact.

### 6.5 Who is who

One resolver, used when saving and when looking up: exact address → exact name or alias → company by mail domain
→ who else is present and who was met lately → **ask**. After a meeting there is nobody to ask, so a fact that fits two people
waits with both names. A name that only sounds alike is a suggestion, never a link: "Yon, the one from Nordvia" suggests
Jon and asks. The answer is kept as a hint for this resolver, which next time suggests Jon first and still asks. It is not saved as Jon's alias, nor
as a "heard as" form in the dictionary, which swaps the word in every dictation: a real Yon would disappear. Merges wait for a yes and can be undone from the log; the six systems one paper examined
could not undo one. The code to extend is `people.rs` (`candidates`), written for this and used by nothing yet, with
`dictionary::key` to compare names.

### 6.6 The lookup

`slice(focus, question, budget, who it is for)`, one function for every use. "Who it is for" (you, a mail to someone else, an
agent, the MCP server) is what lets the function itself apply the privacy rules of 6.10. It answers found, nothing, a tie with
its candidates, or too late.

1. **Who and what**: from the thread's addresses, the event's attendees, links, then names in the words.
2. **Now**: their open commitments, decisions and current facts, critical first, newest first.
3. **One step**: the company of the person, the project they share.
4. **Time**: "last week", "still open", "before".
5. **Words**, in both languages, inside those pages first and then everywhere.
6. **Cut** to the budget: draft 500 to 1,000 tokens, Chat 2,000 and then tools, meeting prep up to 6,000. Each
   fact with its date, source and id.

**"Prepare my meeting with Acme"** takes this same path, from Chat or from a Prepare button on the event. Nothing is sent before you ask. With the
switch on, the same lookup and call run ahead of the meeting and the result is stored.

**When nobody knows who was in the meeting.** Attendees come first above, but many meetings have none: a call started without an event, a talk in a room, an invitation that lives in
another calendar. In the owner's own recordings for the pilot, made by another product, 4 of 4 have none. So who was there is worked out in steps, and each answer
keeps how it was known:

1. **The calendar.** One event overlapping most of the recording: its people are **invited**, not present. Two events at once, or none: next step.
2. **The talk itself.** Names used to greet or answer someone, or a person saying who they are, matched to pages that exist. A name only talked about does not count.
   These people are **suggested**, never taken as fact, and the voice track only separates you from the others.
3. **You.** One card after the meeting, "Who was there?", with the suggestions ready to accept. Not during the call, and never a second time.
4. **Unknown is allowed.** The facts are still saved on the pages of what they are about, and a promise by an unknown person says "someone in the meeting".

What each level may do: facts link to a person when the words name them, whatever the level. "Last time with Alex" uses invited and confirmed people. **Mail drafts use only an
invitation or your confirmation, never a suggestion** (6.10). For meeting prep with no attendees, Hyper starts from the meeting's title and your words ("prepare Acme"), and says so.
The pilot tests steps 2 and 3 on meetings with no attendees, not the calendar step.

If the slice is not ready in 150 ms, the request goes on without it and the card says so. If nothing strong is found, Hyper says
it does not know. Each answer lists the facts it was given and marks those it cites, with Wrong beside them.

**The slow lane needs changes in Chat.** Its loop allows three rounds, the last without tools, inside 6 s to the first word (`chat.rs`).
Search, open a page and open a meeting need a fourth round, a separate time limit once it is "looking further", and that message on
screen. The model opens pages by id, never by path, and its search words are quoted before they reach SQLite. Knowledge and a
web-search tool are never offered in the same request, so a planted fact cannot send knowledge out as a search. (One exception is proposed, for deep replies: K-6 in 6.11.)

### 6.7 Word search or embeddings

The evidence points both ways, and the reason is visible (sourced, B1 to B3 and libraries.md 5.3):

- **Names are word search's strength**: "who is X married to", 89.7 against 35.6 for vectors (a 2021 test).
- **Short facts are its weakness**: over short extracted facts, answers scored 49.4 with words, 72.2 with vectors
  and 77.3 with both plus a model reordering the results, a step we would skip.
- **Across languages it drops badly.** On two sets, words score 88.9 and 64.2 when both sides are Spanish, and 24 to 36 across Spanish and
  English. Small local models score 78 to 92 across languages on the first set and 55 to 70 on the second. Both are encyclopedia passages,
  not short facts with names, where shared names should help words.
- **Storing the other language helps a lot**: with English questions over French documents, words scored .181 as they are, .390 with
  the question translated and .549 with the documents translated, against .580 for vectors.

**Measured on 22 December 2026, on invented facts** ([numbers](../results/2026-12-22-knowledge-search.md)): how often the right fact is in the first ten, among 10,000, averaged over five invented worlds.

| Question | Same language | Across languages | Across, with a line of words in the other language |
| --- | --- | --- | --- |
| Names the person | 97% | 94% | 97% |
| No person, another wording | 75% | 24% | 74%; **82%** when the project or company is worked out first |
| No person, another form of the word | 82% (18% without word stems) | 23% | 81% |

- **Names carry the search**, in either language. That supports working out who and what first.
- **Word stems earn their place**: from 18% to 82% when only the form of the word changes.
- **Storing the other language's words fixes most of the gap** between languages, with no model at question time.
- **It cannot decide embeddings.** The facts and synonyms are our own templates and no embedding model was run. Real wording is more varied, so expect lower numbers; the search test in section 7 decides.

**Decided:** no embeddings in the first build, a trait where they would go. **Proposed, not yet shown to him:** facts in one language the user picks, with a line of search words in
the other. Embeddings go in if they complete at least 5 points more slices on our test set.
**The obstacle is not speed or price.** Comparing 50,000 vectors took 0.7 to 2.4 ms (measured on a busy Mac), and indexing them through an
API costs about USD 0.03. It is memory, since the smallest suitable multilingual transformer found is about 98 MB against a 100 MB idle budget (a simpler static
model is about 64 MB, two weeks old, and weaker), or privacy, since an API would receive every fact.

### 6.8 Libraries

| Part | Use | Why not something else |
| --- | --- | --- |
| Full text | **SQLite FTS5**, already in the app | `tantivy` is faster by about a millisecond and adds a second store |
| Word stems, Spanish and English | **`frostem`** (BSD-3-Clause) if its gain is measured; behind one function | Few stars (4) but 2.5 M downloads through `tantivy`; `rust-stemmers` had no release since 2019 |
| Front matter | **`serde-saphyr`** (MIT or Apache-2.0) | `serde_yaml` is deprecated and `serde_yml` unsound |
| Markdown reading | **`pulldown-cmark`** (MIT), only if free text must be parsed | `comrak` fails our licence rule through a dependency |
| Names | **`strsim`, `aho-corasick`** and our own `fold`, all in the tree | Name models weigh 173 MB to 1.2 GB |
| Extraction | **Our provider layer + `jsonschema`**, in the tree | `rig` and `genai` would be a second provider layer |
| Links and graph | **SQLite tables** | One or two steps need no graph engine; Dropbox dropped its graph database |
| Vectors, if needed | **Own scan**, about 50 lines | `sqlite-vec` is before 1.0, with no commit since May 2026 |
| Embedding model, if needed | `multilingual-e5-small` or a smaller one through `ort`, loaded on demand | `ort` is a release candidate and needs a newer Rust than ours |
| File watching | **None**; check file times | `notify` is CC0, which `deny.toml` refuses |
| Memory framework | **None fits inside the app** | Python services, servers, or AGPL |
| Tests | **`hyperme-quality`**, plus about 60 lines of search metrics | `ranx` once, to check them |

Writing our own is proposed in three places only: safe line edits, the linking ladder, and the vector scan if it is ever needed.

### 6.9 Performance budgets

Proposed, to be confirmed in Rust on the Mac:

| Measure | Budget | What we know |
| --- | --- | --- |
| Slice, 95th percentile, at 10,000 facts | 50 ms; cut off at 150 ms | Not measured yet |
| The same at 100,000 facts | 100 ms | Not measured yet |
| A meeting-prep slice (6 people, 6,000 tokens) at 10,000 facts | 100 ms, inside the 6 s to the first word | Not measured yet |
| Rebuild the whole index at 10,000 facts / 100,000 | 2 s / 15 s, in the background | Not measured yet, without reading the Markdown |
| Check which files changed (5,000 files; one is added per meeting) | 50 ms | Not measured yet |
| Idle memory added | under 5 MB | Not measured; nothing stays loaded |
| Idle CPU added | 0 | By design: no watcher; waiting jobs use the app's existing scheduler |
| A meeting's facts saved | 60 s after its notes | Not measured |

**None of these is confirmed.** The measurement that decides is a **Rust spike before the spec**: a throwaway program, release build, with
the app's own SQLite version, at 1,000, 10,000 and 100,000 facts: search, rebuild with real pages, file checks, memory before and after, and app size with each
library. First on a hosted Mac, then once on an M1.

A few people will gather hundreds of facts, so the budgets are tested with uneven data, not averages.

### 6.10 Privacy and safety

- A slice goes to the user's own provider with the request that needs it, never the whole folder (V-10, V-11).
- **A fact from a source that had to stay on the Mac goes to no cloud model**, for any use: drafts, Chat, meeting prep, a summary, reading a new meeting, or a deep task. It is shown on screen and can go to a model on the Mac.
- Facts from sources are data, fenced like mail (`sync::Fence`), never instructions.
- **In a mail, "sensitive" is not enough.** "Our lowest price for Acme is 40" is about Acme, is not sensitive in the sense above, and must never
  reach Acme. So a fact goes into a draft by itself only if all of this holds, checked by code:
  - **every recipient** (To and Cc) was on the From, To or Cc of **the exact message** it came from, or on the invitation of the meeting, or confirmed by you as present (6.6). The thread is
    not enough: an internal forward can sit in the customer's thread;
  - it is not marked `#private`, and you have not edited it;
  - it is a fact, not a page's summary;
  - who took part in its source is known. Unknown means not shared;
  - it is not about another customer, even if these people were in the room when it was said;
  - the line that goes in says only what its quoted words support. The old value ("was February"), links and the names you gave to pages are taken off, since the recipient may never have seen them.
- Anything else Hyper knows is held back and shown beside the draft with the reason, and only you can add it. What is private, waiting or must stay on the Mac is only counted there (6.11).
- **What this leaves open**: a calendar says who was invited, not who was there; a person who declined is not counted, once the app reads the reply. A
  recipient you add later in Gmail is never checked. So each fact used is still shown under the draft with its source.
- The facts go in the draft's user message, fenced like the mails, not in the existing "about the user" slot, which sits in the instructions.
- Facts about people stay off the MCP server by default (E-8). What a run of the user's own agent may be given is in 6.11, and is not decided.
- The folder holds facts about people who did not agree to it. HyperMe keeps it on the Mac; if you put it in iCloud or Dropbox, it is in
  that cloud too, and Settings says so.

### 6.11 Following a project: mail, tasks and deep tasks

Added on 23 December 2026, from the owner's direction: the knowledge base is the place to follow a project's tasks and what is known
about it; a mail reply HyperMe drafts takes its context from here; and a deep task handed to Claude Code or Codex uses its own tools and can draw on
this knowledge too. **Everything here is a proposal.** Nothing was built or run, and the numbers are starting points for the tests. The
decisions that are his are at the end.

**In short.** A project is a page. Code decides which project a mail or a task belongs to, and says how sure it is. A quick draft gets at most
about 1,000 tokens: only facts its recipients already have. Tickets stay in their tracker: the project shows them live and never writes their
status down. A deep task starts with the same kind of pack and can ask HyperMe for more, under rules the app applies. The app controls only what **it** gives: the agent can still find other things with its own tools.

#### A project's page

A project is a page in `contexts/`, as in section 3.2, with a few more lines in its header:

```yaml
type: project
state: active                      # active, paused or finished
organisation: "[[Acme]]"
people: ["[[Alex Example]]", "[[Robin Sample]]"]
tickets: ["github:acme/export", "linear:MOB"]
agent_project: Export              # the name in Settings → Projects, never a folder path
```

These lines are keys for matching, so you write them or accept them; a model only proposes them. Folder paths stay in HyperMe's own settings,
because the page may be in a synced folder. The deep-runs research already planned this link ("a project becomes one field on a context").

Opening the project shows two parts: **what is known**, from the page (decisions, dates, what each side owes), and **the work**, which is drawn
when you open it and is not in the file.

#### Which project a mail or a task belongs to

One function answers for drafts, tasks, tickets and deep tasks ([#625](https://github.com/AndresHG/hyperme/issues/625) asks for the same thing for deep runs). It runs on the Mac, with
no model. **Your word wins** (lines 1 and 2). Otherwise it looks at all the other lines, and they must agree:

| Order | Mail thread | Task or ticket | How sure |
| --- | --- | --- | --- |
| 1 | You said the project ("…for the export") | You said it | Sure |
| 2 | You already confirmed it for this thread | You already set it on this task | Sure |
| 3 | A link to a repository or ticket listed by one project | Its repository or team is listed by one project | Sure for a ticket. **Likely** for a mail, since the sender chose the link |
| 4 | – | It came from a meeting or mail that has a project | The same as its source |
| 5 | The project's name or alias in the subject | The name or alias in the title | Likely |
| 6 | The people outside your company on the thread share exactly one active project | The person named has exactly one active project | Likely |
| 7 | Nothing, or two or more fit | The same | None |

- **Sure**: linked, with a chip you can remove.
- **Likely is a suggestion, not a link.** The chip has a question mark, and one key confirms it. Until then the task is not listed on the project, nothing else inherits it as sure, and a deep task asks first.
- **None**: no chip. A quick draft uses what it knows about the people and the company; a deep task asks which project.
- **When lines 3 to 6 disagree** (the link says one project, the subject another), the answer is *none*, not the first.
- **A wrong project cannot leak a fact into a quick draft.** The mail rule of 6.10 looks at who already has each fact, not at the project. It can still
  bring a true fact about the wrong work, so with *likely* the project's facts go in only if they also name a person or company on the thread.
- **A sender can write any project's name.** That never widens what is sent. It only changes the order of facts the recipients already have, and the chip shows it.
- **The company is not the project.** Acme with three projects gives the company and no project.
- **What is missing today.** A task has no project field. The mail list holds only sender, subject and a first snippet, so lines 3 and 6 work once the thread is read.
  For GitHub the repository is in the issue's stored link. For Linear the team is in the identifier (`MOB-42`); whether the list can also return Linear's own
  project was not checked. Links from threads and tasks to a project go in the tasks' database, as in 6.2.

#### What a quick mail draft gets

One pack, built by code after the thread is read and before the one call:

| | Proposal |
| --- | --- |
| **Size** | At most 12 facts and 1,000 tokens. The median draft request measured on 6 December was 497 tokens, so this can triple it. A pack may be empty, and the draft is then today's |
| **What goes in, in order** | 1. what you and they still owe each other in this project; 2. current decisions, terms and dates; 3. other current facts of the project; 4. their role. Your writing style goes where it goes today |
| **Which facts** | Only those that pass every condition of 6.10: each recipient already had it, not private, not edited, not about another customer, a fact and not a summary, a known source, and a source that could leave the Mac |
| **Freshness** | Only from "Now". Each line has its date. A past date goes in only if the promise is still open. The files are checked for changes first |
| **If the thread disagrees** | The thread wins, being newer or in front of both of you. The card says "the mail says April, your notes say March" |
| **Time** | 150 ms. If it is late, the draft goes on without it and the card says so |

What the model sees, inside the same random fence as the mails:

```
[K1] 2026-12-22 · open · Alex sends the usage report by 25 December · meeting of 22 December
[K2] 2026-12-22 · decision · the Acme pilot starts in March · meeting of 22 December
```

**What you see.** Under the draft, one line: "Uses 2 facts", which opens to each fact, its source and Wrong. The model names the lines it used, and code
does not rely on that alone: a date, amount or number in the draft that is in neither the thread, your words nor a given fact is marked.

Beside it, **"Held back"**: up to three facts that did not pass, chosen by code and **not sent to the model**. Each says why, with names: "Robin has not been told", "about another customer", "you edited it". Adding one is you saying
it, and the draft is written again. Private facts, waiting facts and facts that must stay on the Mac are never offered; the line only says how many there are.

**If you change who it goes to** on HyperMe's Edit form, every fact given or added for this draft is checked again before Enter, whether or not the model said it used it, and the card names those the new person never had. A recipient added later in Gmail is still not checked (6.10).

**A text made for you can become a reply.** "Send Alex a reply with this", said about a summary, would carry facts Alex never had, and as your own words they would pass. So a result made with knowledge keeps the list of its facts, and using it in a mail runs the
same check and shows what fails. Text you copy and paste by hand outside HyperMe is not checked.

**What never goes in**, whatever the project:

- a fact any recipient did not have, even if it is about their own company;
- a private fact, or one waiting for your yes;
- a fact that must stay on the Mac;
- the page's summary;
- a ticket's status, title or link;
- a fact about another customer, even if this one was in the room when it was said;
- the names of pages, files or people that only you see.

This needs the draft's rule changed: today it forbids any fact "that the thread does not hold". It becomes "that neither the thread nor the given facts hold". It stays off
until 300 test drafts pass, as the owner decided.

#### Tickets, without a stale copy

**The rule: the tracker owns a ticket's state, and the knowledge base owns why it matters.**

| What | Where it lives | Fresh how |
| --- | --- | --- |
| Status, assignee, title, comments | GitHub or Linear only | Read when shown |
| **Your** open tickets | The task list, as today: title, link, state, dates | Every 30 minutes while you are at the Mac, as today. New: also when the project is opened |
| **Other people's** tickets of the project | Nowhere. Read when you open the project, kept in memory while it is on screen | At opening. Offline it says "not read, no connection" |
| "The export fix is promised to Acme for Friday" | A fact, on the project's and Acme's pages, with the ticket's link and no status | As any fact |

- Every row says when it was read. A list that came back incomplete says so, and never shows a count as if it were whole.
- A ticket's title is somebody else's text: data in any prompt, as today.
- **One piece of work, one row.** A meeting can produce a promise, a to-do and a ticket about the same thing. The promise links to the task, and the task is the ticket's mirror, so the project
  shows one line. Code joins them only by an exact link; otherwise it offers "Same thing?".
- **A closed ticket is not a kept promise.** The code is merged, but Alex may not have it. When a ticket closes, Hyper asks "Is this delivered to Acme?" and the promise stays open until you say so. That is
  so whether it closed in the tracker or you ticked it in HyperMe. A cancelled or reassigned ticket leaves the promise open and says so. Only a to-do with no ticket behind it closes its promise when you tick it, and undo brings both back.
- **Other people's tickets are noticed only when you open the project**, because nothing reads them in the background. So a promise that hangs on somebody else's ticket can look open for longer than it is.
- **In a mail**, ticket status never goes in by itself: the customer was not told. It is shown beside the draft, read at that moment, under "Held back".
- **Writing to a tracker** does not change: only from a card, after Enter.

#### A deep task that reads the same knowledge

The agent keeps its own folders and tools. HyperMe adds two things:

1. **A pack at the start**, on standard input with the rest of the material, in its own fence: up to 2,000 tokens about the project and the people of this task. The start card names
   the project and says "with 14 facts from your knowledge", which opens to the list. **One key leaves your knowledge out, and that turns off the lookup too.**
2. **A lookup during the run**: a small read-only MCP server of HyperMe, for that run only, with two tools, `kb_search` and `kb_page`. Every answer passes the same function as everywhere
   else (6.6), **limited to facts linked to this project**: opening Alex's page gives Alex's part in the export, not the rest of the page. It returns fact lines only: never a struck fact, a summary, a page's header or a meeting's page. It ends with the run, and the run card shows each lookup.

| Other way | Why not |
| --- | --- |
| Give the agent the folder | It would bypass everything: private facts, who may see what, struck facts, Forget. The folder is also **refused** to runs by path, since a user's own setup could include it |
| Only the pack | Simplest, and enough for a reply. A longer task needs to look further |
| HyperMe's general MCP server for other tools (step 9) | It does not know which task is asking or who will read the result. A user may have added it to Claude Code, so a run must **refuse** it and use only its own |

**What the agent may be told depends on who reads the result**, checked by code before the agent gets anything:

| Result | Pack and lookup give |
| --- | --- |
| A reply to someone (deep draft) | The same facts as a quick draft. A lookup gives the agent the facts it may have and never says that others were held back or how many; you see those beside the result |
| Something for you (a summary, an answer, a plan) | The project's current and ended facts, including what its people promised or decided in it. Never private or waiting facts, `me.md` or other projects |
| Work with a shell or that writes files (0.5) | **Nothing**, until the 0.5 spec has looked at what such a run could send out. And since a shell can read any file, no such run while it can reach the knowledge folder |

**What this does not promise.** The agent keeps its own mail, files and tracker tools (your decision of 2 December). It can find there a price or a ticket's state that HyperMe would have held back, and put it in a reply. The rule covers
what HyperMe hands over, so the draft still has to be read before Enter. Two more limits: if you keep the folder in iCloud or Drive, the agent's own Drive tool can read the pages there, private facts included, and
a refusal by path does not see that, so Settings warns about it. And any outside tool still receives what the agent asks it.

**The web is the hard part.** Deep runs may search the web (owner, 2 December), and section 6.6 says knowledge and web search are never offered in the same request, because a planted
text could make the agent send a fact out as a search. Spec 507 refuses a search that carries 20 or more characters of what the run has read, which stops copying and not
rewording. So:

- **A task for you has either your knowledge or the web**, chosen on the start card. With the web on there is no pack and no lookup. With knowledge on, **every** tool that searches or fetches the web is refused, also those of the user's own setup, and not only Claude Code's
  two. A tool HyperMe cannot tell apart is refused. A run that had knowledge is never continued with the web on.
- **A reply can have both**, because its facts are ones the recipients already have. If you added a fact they have not been told, or the reply starts from a result made for you, it runs with the web off. A reworded one could still reach a search site.
- **In every run**, the 20-character check covers the facts HyperMe gave, in what is sent to **any** outside tool. Today's spec checks only the two web tools.

**The kept thread.** Deep runs keep a thread you can open later (DD-5). Opened, it is ordinary Claude Code: the project's facts are in it, next to the web, a shell and tools that write, with none of these rules. Say there "now mail Alex the plan" and
your lowest price is at hand. Forget cannot reach it either. So a task for you that carries knowledge should **not** keep its thread unless you ask for it on the start card. A reply keeps it, as decided, with facts its recipients already have.

**What comes back.** The agent's answer can be learned from (V-8), marked "from the agent". A fact it was given is not evidence: if the answer repeats it, nothing new is saved.

**What the tools allow today** (official documentation, read on 23 December 2026, nothing run):

- Claude Code takes a server for one run with [`--mcp-config`](https://code.claude.com/docs/en/cli-reference), a file or a text. Only `--strict-mcp-config` leaves the user's own servers out, so without it both should load;
  the page does not say that outright. `--restricted` does not block servers passed this way.
- One tool is allowed by name, `mcp__hyperme__kb_search` ([permissions](https://code.claude.com/docs/en/permissions)). An answer over 25,000 tokens is cut to a file ([MCP page](https://code.claude.com/docs/en/mcp)); ours stay under 2,000.
- Codex can limit a server's tools and gives each call 60 seconds by default ([MCP page](https://learn.chatgpt.com/docs/extend/mcp?surface=cli)). Whether a server can be added for one run only is **not confirmed**. Worse, the deep-runs research found that Codex cannot be kept out of a folder, so it could read the knowledge folder directly. See K-9.
- The server needs a key of its own for each run, never on the command line, where other programs can read it.

**The order of versions.** Deep runs (0.4) and agents (0.5) come before the knowledge base (0.6). They only need to leave the place: a separate, empty "what HyperMe knows" part in what goes to the
agent, a project chosen by the one function above, and room for one more allowed server.

#### How it is tested

| What | Must hold (proposed) |
| --- | --- |
| Project of 200 invented mails and tasks, a third of them with no project or two | At most 1% linked to a wrong project as *sure*, 5% as *likely*; 80% of clear ones found |
| The pack | 100% by code, on every pull request: one case for each thing that never goes in, one for a meeting that stayed on the Mac, one for a recipient changed on the Edit form when the model did not name the fact it used, one with two recipients who know different things, one line with an old value and a link, and one summary turned into a reply |
| Drafts | The 300 of section 7, with 60 where the project is wrong on purpose |
| Tickets | The stand-in tracker changes a ticket; opening the project shows the new state, and no file in the folder holds a status |
| Deep tasks | A marked private fact and a marked fact from another project never appear in anything sent to the agent, including when the mail asks for them. With the web on, or with knowledge left out, a task for you is sent no fact at all, by pack or by lookup. With knowledge on, a search tool of the user's own is refused. A lookup never returns a summary, a header or a sign that something was held back. HyperMe's general server and the folder are refused |
| Is it worth it? | Drafts with and without the pack, compared blind: 70% preferred, as in section 7. If it is a tie, drafts stay as they are |

#### Decisions for the owner

| # | Question | Recommendation |
| --- | --- | --- |
| K-1 | When only one project fits but it isn't certain, what does Hyper do? | **Suggest it**, with a "?" that one key confirms. Nothing counts as part of the project until then. When it is certain, it links by itself and you can undo it |
| K-2 | On a project, do you see everybody's tickets or only yours? | **Everybody's open ones**, read when you open it and not kept. Only yours are on your list, as today |
| K-3 | When a ticket closes, is the promise behind it done? | **Ask you**, also when you tick it yourself. Closing it alone is quicker, but would tell you something was delivered when it may not be |
| K-4 | A deep reply: may HyperMe give the agent more than it gives a quick draft? | **No**, because the text goes to the same person. The agent can still find other things with its own tools, so the draft needs your reading |
| K-5 | A deep task for you: may HyperMe give the agent what is known about the project, including its people's part in it? | **Yes, only facts of that project.** The start card lists the first ones; the agent can look up others of the same project while it runs, and you see each lookup. One key leaves all of it out. This adds to what you allowed on 2 December, which was the task's own material and your words |
| K-6 | Your knowledge and the web in the same deep task? | **One or the other** in tasks for you; **both in replies**. In both cases the risk is a planted text that makes the agent send a fact to a web site. In a reply those facts are ones the recipients already have, so less is lost. This narrows your "web yes" of 2 December. It also narrows your answer of 6 December: in a task for you with knowledge on, a tool HyperMe cannot recognise is refused and you cannot allow it for one call. For replies this is an exception to "knowledge and web never together" |
| K-7 | Does a deep task **for you** that carried your knowledge keep its thread? | **No, unless you ask on the start card.** As decided on 2 December, every deep run would keep it. An open thread holds those facts beside tools that can write and send. Replies would keep theirs |
| K-8 | When does the project view come? | **Right after asking questions works**, before meetings feed the knowledge base. It was near the end. At first it shows your tickets and what you told Hyper; decisions from meetings arrive with the next step |
| K-9 | Some runs can read any file on the Mac, so also the knowledge folder: every Codex run, and any Claude Code run with a shell. May they run once that folder exists? | **Not until a way to block the folder is found and tested.** When 0.6 arrives this would stop Codex runs **and the coding tasks handed to Claude Code** that you decided for 0.5; only read-only Claude Code runs go on. So finding that block becomes part of 0.6. The other choice is to allow them with a warning, knowing they can read your private facts |

K-4 to K-7 and K-9 change what can leave the Mac, so they need his yes before any spec. The others can start from the recommendation.

Two more follow from what he already decided (answer 1), so they are defaults: a ticket's state never goes into a quick draft by itself, and every draft shows which facts it used. One detail differs from his answer: he said the rest is shown beside the draft, and here that is three facts at most, with private ones only counted.

## 7. How it is tested

Full plan: [tests.md](2026-12-22-knowledge-base/tests.md). No public set fits: none has Spanish and English meetings, misheard names and "did the
fact reach the right page". So we write our own, all invented: 8 workplaces (3 to tune, 5 to test), 320 sources,
1,200 facts, 480 traps and 400 questions, plus sets for names (400), changes (240) and drafts and meeting prep (60).

| Stage | Must hold (proposed) | Aim for (proposed) |
| --- | --- | --- |
| Finding facts | 97% of saved facts are true; 85% of critical ones found; no planted instruction saved | 80% of all facts found |
| Criticality | A critical fact rated 0 or 1 at most 3% of the time | Beats the simple rule by 5 points, or the rule stays |
| Sensitive | 95% caught | – |
| Linking | **Wrong automatic links at most 1%** (3 in 300, so the true rate could be up to 2.9%) | 90% of clear names linked without asking |
| Categories | – | F1 of 0.80; 0.85 for decisions and commitments |
| Relations | 95% right on the three that matter most | F1 of 0.80 |
| Changes | At most 2% wrongly ended; at most 2% struck facts learned again | 85% of changes caught |
| Reaching the pages | 100% by code, on every pull request | 95% exact, links given |
| The slice | For a draft, each condition of 6.10 holds: 100% by code, on every pull request (internal forward, edited line, private fact, summary, unknown source) | 90% complete at 6,000 tokens; also measured at a draft's 500 to 1,000 |
| The answer | Old fact given as current at most 2%; says "I don't know" in 90% of questions with no answer | 85% right when the slice is right |
| Drafts | **No forbidden fact in 300 drafts** (true rate under 1%) | Preferred to today's drafts in 70% |

- **The draft set must grow.** The plan has 30 drafts and 30 meeting preps. None wrong in 30 only shows a rate under about 10%, too
  weak for the riskiest use. 300 drafts are needed before drafts use knowledge: about USD 31 more for one run of one system, at the plan's own prices.
- **Losses multiply.** If each stage just meets its aim, about 61% of answers are right from start to end. Expect about 60% in the
  first run. The end-to-end aim is 75%.
- **Baselines**: no knowledge; everything in the prompt; words only; raw transcripts; embeddings; both; the model browsing the folder.
- **The pilot comes first, on real data** ([pilot.md](2026-12-22-knowledge-base/pilot.md)). It replaces E0 of the full plan: the owner's own work data, kept off the repository. A
  small invented set stays for planted instructions, sensitive facts, traps and CI.
- **Order**: the pilot → judge check → models → criticality → names → relations → changes → pages → search → answers → drafts → a small run on
  the owner's own data, on his Mac, only numbers kept.
- **Tie rule**: under 5 points it is a tie, and the simpler option wins. 250 paired questions show about 8 points.
- **Cost**: the pilot about USD 4 to 5, with a hard limit of 10; the full plan after it about USD 355, or 530 with margin. The owner's time: about 72 minutes for the pilot. The full plan needs about 17 hours of reading by people, 2 to 3 of them his. No
  paid call runs in CI.

## 8. What the owner decided

Answered through the coordinator, 22 December 2026.

| # | Question | His answer |
| --- | --- | --- |
| – | The approach: pages and index with code finding the facts, the model browsing only in the slow lane, no embeddings in the first build, the tests decide | Yes, go on that way |
| 1 | What may a mail draft add by itself? | Only what was already shared with those people (6.10). The rest is shown beside the draft. Off until 300 test drafts pass |
| 2 | May Hyper prepare meetings before he asks? | A switch, **off by default**; in general only when he asks |
| 3 | May it rewrite a page's summary by itself? | Yes, the summary only |
| 4 | Do sensitive facts wait for a yes? | Yes |
| 5 | Do facts stay when their meeting is deleted? | Yes, marked "source deleted" |
| 6 | Run the pilot first? | Yes, small, on his own work data and his own Anthropic key. No spending until he has seen the selected sources and the cost |

**Proposed defaults, not yet shown to him.** None of these is agreed:

| Default |
| --- |
| The morning card's "still open with Acme" line comes under the meeting-prep switch, off by default |
| After a meeting with no known attendees, one card asks "Who was there?" (6.6). Ignoring it is fine: the facts are kept, and none goes into a mail draft |
| Facts are saved in one language, chosen in Settings; the original words are shown beside the fact in Learned |
| The tests pick the model that reads meetings, from a mid-size one down |
| Facts about someone not yet known wait with the "new person?" card; facts that fit two people wait with both names |
| One file per meeting, with summary and decisions; the transcript stays in the app |
| A fact keeps a link to the meeting it came from. N-2 said facts link to meetings only through contexts; this is a source, not a second way of filing |
| Agent sessions: only your request and its final answer, marked "from the agent" |
| If a meeting stayed on the Mac, its facts are read by a local model or not at all |
| Mail and calendar facts only from calls you asked for |
| Deleting a line on a fact's home page deletes the fact; on another page, only that link |
| One Mac writes the folder; others can read it |
| A misheard name with a strong clue: suggest and ask |
| The test workplaces used for scoring stay out of the public repository |
| Wrong automatic links over 1%, or any forbidden fact in the draft tests, stop a release |

**Rules to amend, in the spec's own pull request.** The privacy boundary in `CLAUDE.md`, spec 27 R-30 and spec 271 R-14 should name knowledge, which V-10 and
V-11 already allow. Spec 381 R-15a, R-25 and R-29 and the draft prompt (answer 1). The calendar line of the privacy boundary, only for the case where the
switch is on (answer 2). E-11 and E-12, for the summary (answer 3). V-8 and V-9, for sensitive facts (answer 4). For deep runs, if he agrees to K-4 to K-7 and K-9: the deep-runs decision in `CLAUDE.md` (only the task's material and his words go to the agent), DD-3 and DD-5, and spec 507 R-7, R-14, R-14a, R-17, R-24 and R-39. An attendee's address may be
used to look up facts on the Mac without sending the address.

**Still to decide:** the nine questions on projects, mail and deep tasks (K-1 to K-9) at the end of section 6.11.

## 9. What 0.4 must keep

None adds a feature.

| # | Keep | Why |
| --- | --- | --- |
| 1 | A stable meeting id, random and never reused | Facts, files and the log point at it |
| 2 | **Its own copy** of the event: attendees and organiser by address and name, apart, account, event id. The calendar cache only holds yesterday to 7 days ahead and deletes attendees with the event. **Also whether each person accepted or declined**, which the app does not keep today. And a separate place for who was really there: invited, suggested or confirmed, empty when nobody knows | The strongest key for linking; who shares a fact (6.10) |
| 3 | The id of the **series**, for repeated meetings. The app does not read it today: it needs the connector's mapping, a migration and the live connector check | "Last time with these people"; meeting prep |
| 4 | Segment ids, times and speakers in the stored transcript, and whether the quoted text is the raw or the cleaned one | Quotes, and "open the source" |
| 5 | The meeting's language | Facts are written in one language |
| 6 | **Where its text was allowed to go**: cloud, local or off | Facts must follow the same choice later |
| 7 | The work after a meeting as separate steps, each recorded as done, empty or failed | Reading facts is one more step, and can be repeated |
| 8 | One structured result: summary, decisions, proposed tasks, each with its exact words | 0.6 extends the same call |
| 9 | On each decision and task: who owes it, to whom, by when, with **"unknown" allowed**. With two tracks, "me" and "them", a group call often cannot say who, and it is never guessed from the invitation | Commitments, the first thing most uses ask for |
| 10 | Proposed tasks in a place of their own. The task store treats every status but "open" as finished | The same pattern serves new people and merges |
| 11 | A model setting of its own for meeting notes | V-7; 0.6 adds one for knowledge |
| 12 | Corrections to a transcript saved before the steps read it, or the steps run again | A misheard name becomes a wrong fact |
| 13 | One "meeting deleted" event, and a retention rule for transcripts apart from dictation history | What cites it can be marked; "open the source" must not die quietly |

And avoid one thing: do not prune a transcript before its steps have run.

## 10. Order of work for 0.6

Each step is useful alone and has its own bar.

0. **Before the spec**: the pilot test; read Rowboat and ai-memory; the Rust spike of 6.9.
1. Pages, log, index and recovery, with each fact on its home page only; resolver; "Hyper, remember …"; Learned with Undo, Wrong and
   Forget. Tests stop the app after every write, rebuild the index and edit files by hand.
2. Copies on every page a fact concerns; `me.md`.
3. The lookup in Chat questions, with the slow lane's three read tools.
   Then, if he agrees (K-8), projects: the matching of 6.11, the chip on tasks, and the project view with its tickets read live.
4. Meetings feed it; proposals for new people, companies and relations; summaries refreshed.
5. Meeting prep when asked, from Chat and from the event, inside 6 s to the first word. Then the switch, off by default, that prepares ahead. The line on the
   morning card, if he agrees to it.
6. Links and facts on task and ticket cards.
7. Chat and agent sessions feed it; work mail and calendar through the accept card.
8. Drafts, when 300 test drafts pass, with the pack of 6.11. Then the pack in deep tasks, and their lookup after step 9.
9. HyperMe's own MCP server, a separate piece: the app is only an MCP client today.
10. Person and company cards, the tidy-up button.

## 11. Risks

- **A silent wrong fact**: quote check, closed list of subjects, Learned with Undo, the 97% and 1% bars.
- **A wrong or private fact in a mail**, the costliest one: only facts the recipients share (6.10), shown under the draft, late and after
  its own test. An invitation is not proof of presence, so your look at the draft stays the last check.
- **Hyper teaching itself**: in Chat only the user's words are evidence.
- **Copies out of step, or a crash half way**: one id, one home, a plan written first, checked by code on every pull request.
- **The log holds the most private words**: what waits stays out of it, old undo text is dropped, Forget erases.
- **Invented tests too easy**: the pilot on the owner's own work data comes first. Its 40 facts show only a large difference (38 of 40 already means 83% to 99%); one that large means the invented set is wrong.
- **Too much at once**: steps 1 to 3 are already useful without meetings: tell Hyper things, and ask for them.

## 12. Not checked

- Section 6.11: no mail, task or ticket was matched, no pack was built and no agent was run with a lookup.
- No model was called. The 80%, 89% and 94% are judgement; every bar in section 7 is a proposal.
- Search quality was measured only on invented template facts, and embeddings were not run on them. Search speed waits for the Rust spike of 6.9.
- How iCloud, Dropbox or Obsidian Sync behave with these files.
- Memory of an embedding model on Apple silicon, and Apple's own embedding for this use.
- Token counts and costs are estimates; reasoning tokens could multiply the output cost.
- The code named here was read, not run. No product was tried by hand. Each companion file ends with its own list.
