# The knowledge base: how to build it

Research of 22 December 2026, asked for in the vision interview of the same day ([VISION.md](../VISION.md),
V-10). A proposal for the coordinator to review with the owner, before the knowledge base's
functional definition and spec for 0.6. No production code.

It builds on two earlier rounds and does not repeat them: [notes, memory and tags](2026-11-27-notes-memory-tags.md)
(decisions N-1 to N-5) and [people, companies and the graph](2026-11-29-entities-and-graph.md)
(decisions E-1 to E-12). What the owner decided on 22 December (V-7 to V-12) changes some of
those; section 2 lists which.

How sources were checked: links in section 3 and section 12 were opened on 22 December 2026 unless
marked **unverified**. Benchmark numbers are each vendor's own unless the text says otherwise.
Prices are the ones in HyperMe's own model catalogue (`crates/hyperme-core/src/config/default-providers.toml`
on master `610b924`), not checked again against the providers' pages.

## 1. In plain words

**Recommended: keep the Markdown folder as the truth and SQLite as its index, and add three
things the field has learned: a model that reads each source once and writes dated facts with a
quote, a log that makes every change undoable, and a "slice" that hands a prompt only what is
linked to the person or project at hand.** No graph database, no vector database, no embeddings in
the first version, no background process.

1. **Where it lives.** One Markdown file per person, company and context (project, topic), as
   decided in November, plus one file per meeting with its summary and decisions. The user can
   open the folder in Obsidian and read or edit everything. A SQLite index beside it (full-text
   search, names, links) is rebuilt from the files at any time.
2. **How it learns.** After a source ends (a transcribed meeting, a Chat thread left idle, an
   agent session that finished, a "Hyper, remember …"), **one** model call reads it together with
   what is already known about the people and projects in it, and returns facts, decisions and
   proposals as structured data. Each fact must carry the exact words it came from; a fact whose
   quote is not in the source is dropped. Graphiti and Mem0 spend several calls per message; one
   call per source is cheaper and enough for a personal tool. A one-hour meeting costs about
   USD 0.06 on a Sonnet-class model (Anthropic's mid-size model) or a third of a cent on a
   Haiku-class one (its small model), before any reasoning tokens (section 5.3).
3. **What saves itself and what waits.** Facts about people, companies and contexts the user
   already has are saved at once and shown in a "Learned" list with Undo, as the owner decided
   (V-8, V-9). A new person or company, a merge, anything from mail or calendar, and (recommended)
   anything about health, money or private life wait for a yes.
4. **How it stays right.** A new fact that replaces an old one ends the old one with a date
   instead of deleting it (the idea that made Zep's Graphiti stand out). "Wrong" strikes a fact
   and keeps it struck, so the model never learns it again. Every change is in a log, so one key
   undoes a fact, or a whole meeting's worth.
5. **How it is used.** One function builds the slice: given a question, a meeting or a draft, it
   finds the people and projects involved, takes their summary and current facts, their direct
   links, and full-text hits, and cuts it to a token budget (about 2,000 tokens for a draft, 6,000
   for meeting prep or a question). The same function is a tool of HyperMe's MCP server, so Claude
   Code or Cursor read the same slice.
6. **Within the budgets.** Nothing runs while the app is idle: no watcher, no schedule, no model
   in memory. The index is a few tables in a SQLite file.
7. **What to keep in 0.4 so 0.6 can be built.** Eleven hooks in section 6, among them: stable
   meeting ids, attendees by address, the calendar event id and language, segment times in
   transcripts, the post-meeting pipeline as steps, one structured summary schema, a "proposed"
   state for tasks, and a model task of its own; and no pruning of a transcript before its steps ran.

Embeddings (meaning search) stay out until a test set shows full-text search missing answers.
The likely gap is a question in Spanish about facts saved in English; a cheaper fix is tried first
(section 5.6).

## 2. What the owner decided, and what it changes

From the vision interview of 22 December 2026 ([VISION.md](../VISION.md), section 3 and "The
knowledge base"):

| ID | Decision | What it changes |
| --- | --- | --- |
| V-7 | Meetings transcribed by HyperMe feed the knowledge base after the meeting, behind a switch, with a model chosen in Settings for cost and quality. Pending tasks arrive as proposals shown apart | E-research section 6.1 "never without yes: any fact taken from meeting content". Now facts from meetings save themselves when the switch is on |
| V-8 | What the user tells Hyper, Chat, and agent sessions Hyper starts: learned with no confirmation. Mail and calendar: only work matters, through a card the user accepts | PRD 7.5 and M-1 ("nothing learned without approval"); E-research table 6 row "a model reading everything said: No" |
| V-9 | Facts about people and companies save themselves, visible and undoable. A new person or company, or a merge, waits for a yes | Keeps E-4 (new entities only with a yes) and adds auto-saved facts |
| V-10 | A Markdown folder on the Mac in principle; research the best build | This document |
| V-11 | First use: asking Hyper; then drafts, tickets and meeting prep with only the relevant knowledge | Section 5.6 (the slice) |
| V-12 | 0.6, before 1.0 | Moves memory out of "Later" |

Still in force and used below: E-1 (person, organisation, context), E-2 (folders by kind, groups as
labels), E-3 (a known name links without asking when one fits), E-4, E-7 (approved names go to the
dictionary), E-8 (facts about people not exposed over MCP by default), E-10 (the commands model
ranks candidates), E-11 and E-12 (the tidy-up pass, on a button, format fixes only without a yes),
N-5 (files plus SQLite; embeddings "to evaluate again"). N-2 (facts link to meetings only through
contexts) is touched by one recommendation: a fact keeps a link to the meeting it came from as its
source (section 5.1). That is provenance, not a second way of filing; question K-6 asks.

Also still in force: N-3 as amended by E-2 (contexts shown in two levels, groups as labels), and
the PRD 7.5 rows "contexts on tasks" and "Hyper notices things" (a name corrected twice becomes a
proposal); section 9 places them. E-4 counts a person or company **said by the user** as a yes:
"Hyper, remember that Ana from Acme runs the pilot" creates Ana, shown in the list with Undo, while
a name the model only found in a meeting waits as a proposal. The "Learned" list in this document is
part of the approval list on Home that PRD 7.5 already plans: one place for what was learned (with
Undo) and what waits (with a yes).

Ordinary dictation is not a source (VISION.md, section 3).

## 3. The field

The November research covered products (Obsidian, Tana, Granola, CRMs) and how people and
companies are modelled. This round looks at **how memory systems are built**: where they store
things, how they extract facts, how they handle a fact that changes, and how they pick what goes
into a prompt. Full notes, with every link, are in the survey kept beside this thread; the parts
that matter are below.

### 3.1 The systems

| System | Storage | How facts get in | When a fact changes | How it retrieves | Runs as | Licence | What to take |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Mem0**, 2025 paper | Vector store; graph variant on Neo4j | One call extracts candidate facts, a second decides add, update, delete or nothing for each | The graph variant marks contradicted links invalid | Vector search | Python server or SDK | Apache-2.0 | That a second "update" call per fact is avoidable (below) |
| **Mem0**, new algorithm (April 2026) | Vector store plus an entity lookup layer | **One call, add only**: a changed fact sits beside the old one | Nothing is overwritten; no validity dates | Meaning, keyword and entity scores fused by rank | Python | Apache-2.0 | One call per source; boosting facts about the entities in the question |
| **Zep / Graphiti** | Graph database (Neo4j, FalkorDB, Neptune) | Several calls per episode: entities, duplicates, facts, contradictions | **Bi-temporal**: each fact has "valid from / until" and "learned / retired"; contradicted facts are ended, never deleted | Meaning, full text and graph walks, reranked; facts formatted with their dates | Python 3.11+ and a graph database | Apache-2.0 | The time model; the cheap duplicate check before the model (below); a summary per entity |
| **Letta** (was MemGPT) | Postgres or SQLite behind its server | The agent edits its own memory blocks; "sleep-time" agents tidy them in the background | The agent rewrites blocks | Pinned blocks always in the prompt, plus search | Python server | Apache-2.0 | A short always-present profile; tidying away from the hot path |
| **Basic Memory** | **Markdown files are the truth, SQLite a rebuildable index**; full text plus vectors | None automatic: the calling model writes notes through MCP tools | By hand | Full text, vectors, graph neighbourhood | Python, local, MCP server | **AGPL-3.0** | The closest design to HyperMe's; its line format as an idea only (no code: licence) |
| **Anthropic memory tool** | The application's own files under `/memories` | Claude creates and edits files with `view`, `create`, `str_replace` and the like | Claude edits | Claude browses the folder | Client side, any language | API feature | HyperMe's folder could be handed to Claude as is, if the files stay readable by a model browsing them |
| **MCP reference memory server** | One JSONL file of entities, relations and observations | The model calls tools | Delete and add observations | Substring match; `read_graph` returns everything | Node, local | MIT, moving to Apache-2.0 | Tool names many clients already know |
| **Microsoft GraphRAG** | Parquet and vectors | A model over every chunk, then community reports | Re-index | Global, local and DRIFT queries | Python; README says "largely in maintenance mode" and indexing "can be an expensive operation" | MIT | Nothing for a personal store; LazyGraphRAG's idea of summarising at question time |
| **LightRAG** | JSON, NetworkX and a small vector store, or Postgres and Neo4j | A model over every chunk | Delete and rebuild from cache | Local, global, hybrid | Python | MIT | Nothing to adopt |
| **Cognee** | SQLite, LanceDB and a graph store (Kuzu in earlier versions; the current one unverified) | A model, or a small local extractor | An "improve" step | Graph plus vectors | Python | Apache-2.0 | Ideas only |
| **HippoRAG 2**, **A-MEM** | Graph of triples; linked notes | A model per passage or note | Not addressed; A-MEM rewrites old notes | Personalised PageRank from seed nodes; links | Python research code | MIT (HippoRAG) | Little: A-MEM scored lowest in the Mem0 paper's run |

### 3.2 What the evidence says

- **Files and search hold their own.** Letta gave an agent the LoCoMo conversations as files with
  grep and open tools: 74.0% with gpt-4o-mini, above the 68.4% the Mem0 paper reported for its
  graph variant. In the Mem0 paper itself, giving the model the whole conversation (72.9%) beat
  every memory system on LoCoMo. A graph does not, on this evidence, answer better; its value for
  HyperMe is the card and the time model, as the November research concluded.
- **Small slices can beat everything.** On LongMemEval, which tests changing facts and time, Zep's
  paper reports 71.2% with gpt-4o from a context of about 1,600 tokens, against 60.2% when the model
  got the full 115,000-token history, and ten times faster. That is the case for the slice
  (section 5.6): picking what matters beats sending everything.
- **The field is simplifying.** Mem0 dropped typed relations for entity co-occurrence (documented
  for its hosted platform; the same for its open-source version is unverified) and moved to
  one add-only call (April 2026); Zep deprecated its community edition and kept Graphiti; Microsoft
  put GraphRAG in maintenance; Kuzu, the embedded graph database several projects used, was archived
  on 10 October 2025 after Apple agreed to buy its company, and Graphiti deprecated its Kuzu driver.
- **Changing facts are the hard part, and Graphiti solved it best.** Its facts carry when they were
  true and when the system learned and retired them; a contradicted fact is ended by a model call
  that compares it with related facts, and nothing is deleted. LongMemEval's own authors recommend
  indexing extracted facts beside the raw text and expanding questions with time.
- **A cheap duplicate check comes before any model.** Graphiti folds names and resolves a single
  exact match at once; short or low-variety names skip fuzzy matching; others are compared by
  3-gram MinHash with a 0.9 similarity bar; only what is left goes to a model. That ladder (address,
  alias, fuzzy candidates, model, person) is the same one HyperMe decided in November, with the
  user's yes at the end.
- **Benchmarks do not rank vendors.** Zep and Mem0 dispute each other's LoCoMo runs (Zep: 75.1%
  when run its way, 66.0% as Mem0 ran it); LoCoMo fits in a context window and has no
  questions about facts that change; 2026 claims of 92% to 96% use different answer models, judges
  and question sets, and are the vendors' own. The useful test is one built for this product
  (section 7).

### 3.3 Building blocks that fit the rules

| Block | Licence | State | Use here |
| --- | --- | --- | --- |
| SQLite FTS5 | Public domain | Already compiled into HyperMe's SQLite | Full-text search with BM25 ranking; the `unicode61` tokenizer removes accents, which suits Spanish |
| `strsim` | MIT | Already in the tree | Jaro-Winkler and others, to find merge candidates |
| `pulldown-cmark` / `comrak` | MIT / BSD-2-Clause | Mature | Reading the files; `comrak` has wikilink and front-matter options and an AST for rewriting |
| `sqlite-vec` | MIT or Apache-2.0 | Before 1.0, "expect breaking changes" | Only if embeddings are added (K-3) |
| `fastembed-rs` | Apache-2.0 | Maintained | Local embedding models on demand; multilingual-e5-small is about 118M parameters, a few hundred MB loaded (unverified sizes), so it could not stay resident within the 100 MB budget |
| Apple `NLContextualEmbedding` | System | macOS 14 and later | No download to ship; quality for search unverified; worth a measured trial if embeddings are ever needed |
| Kuzu and forks (LadybugDB) | MIT | Kuzu archived; forks young | Not used |
| FalkorDB | SSPL (unverified) | — | Not allowed |

## 4. Four ways to build it

Each option is a whole design, judged against HyperMe's rules (CLAUDE.md, "Decisions already
made", and the budgets) and against what the owner asked the knowledge base to do.

- **A. Folder and index.** Markdown files are the truth; SQLite (FTS5, names, links) is an index
  rebuilt from them. One extraction call per source writes dated fact lines; code checks them
  first. The slice is built from entity cards and full-text search.
- **B. A, plus meaning search.** The same, with an embedding per fact in SQLite (`sqlite-vec` or a
  plain scan) and a local model loaded when needed, or an embedding API on the user's key; search
  fuses full text and meaning.
- **C. A temporal knowledge graph** in the style of Graphiti: the graph (entities, facts as edges
  with four times, episodes) is the truth, kept in SQLite tables or an embedded graph database;
  Markdown files are an export for reading. Several model calls per source.
- **D. A folder the model keeps.** As Letta's file memory or Anthropic's memory tool: the model
  reads and edits Markdown files through file tools, and finds things by listing and searching. No
  structured index.

| | A. Folder and index | B. A + meaning search | C. Temporal graph | D. Model keeps the folder |
| --- | --- | --- | --- | --- |
| Local only | Yes | Yes with a local model; an API sends every fact out | Yes | Yes |
| Markdown the user reads is the truth | Yes | Yes | No: files are an export, and an edit in Obsidian needs importing back | Yes, but its shape is whatever the model wrote |
| SQLite | Yes | Yes, plus vectors | Yes as tables, or a second database | Not needed |
| MCP for other tools | Same functions | Same functions | Same functions | The folder only, or the memory tool |
| Idle under 100 MB, near 0% CPU | Yes | Only if the model is loaded on demand and unloaded; a few hundred MB while it runs | Yes in SQLite tables | Yes |
| No telemetry, permissive licences | Yes, no new crate for search | `sqlite-vec` is before 1.0; model files to ship or download | Yes in SQLite; graph databases are archived (Kuzu) or not allowed (FalkorDB) | Yes |
| Model calls per source | One | One, plus embeddings | Three to six | One per change, during the conversation, at the model's discretion |
| People kept apart (V-9: a yes for new people and merges) | Code holds ids; the model may only pick given ids | Same as A | Strongest resolution, but its model merges without asking unless reworked | Weak: identity depends on the model's file names and care |
| Facts that change, undo | End dates and a change log | Same as A | Best: four times per fact | Whatever the model writes; undo needs a file history |
| The slice for a person or project | Entity card, neighbours, full text | Same, plus meaning matches across words and languages | Graph walk and reranking: richest | The model browses; costly in tokens and time per question |
| Effort to build | Smallest | A plus a model to ship or a key, and measurement | Largest: resolution, invalidation, export and import | Small, but much of it moves into prompts |
| Main risk | Misses a question phrased differently from the fact (Spanish against English) | Footprint and a dependency before 1.0, for a gain not yet shown | Cost and complexity for a recall gain the evidence does not show | Silent drift: wrong people, lost facts, no reliable undo |

**Recommended: A**, with three borrowings: Graphiti's time model, reduced to from, until and
wrong in the files with the learned and retired times in the change log (5.5); its duplicate
ladder (5.4); and Mem0's single add-or-replace call (5.3). **B** stays open behind a trait, to be
added only when the test set (section 7) shows full-text search missing answers that meaning search
finds (K-3). **C** costs the most and gives the user's readable files up as the truth. **D** is how
Claude Code already works with files; it suits the agent of 0.5 reading the folder, not keeping it.

## 5. The recommendation in detail

### 5.1 The folder

```
Knowledge/                     (the folder; its place is a setting)
  people/Alex Example.md
  organisations/Acme.md
  contexts/Pricing 2027.md
  meetings/2026-12-22 Acme weekly.md
```

Folders by kind, as E-2 decided. A person's file keeps the shape of the November research, with
two additions: a generated summary at the top and an id at the end of each fact line.

```markdown
---
id: 7f3k2m9q
type: person
aliases: [Alex, Lexi]
relation: [client contact]
groups: [Customers]
organisation: "[[Acme]]"
email: alex@acme.example
summary_of: [f3k9p2, f8d1x0, f0q7r4]
---
# Alex Example

Head of purchasing at Acme since 2024. Leads the 2027 pricing talks; prefers a call to mail.

- works at [[Acme]] as head of purchasing (2024-03 →) ^f3k9p2
- prefers a call to email (2026-11-12) ^f8d1x0
- agreed to move the pilot to March #decision (2026-12-22) [[2026-12-22 Acme weekly]] ^f0q7r4
- ~~is based in Lisbon~~ (wrong, 2026-12-23) ^f2m5c8
```

- **A fact is one line**: the statement with `[[links]]`, an optional kind tag (`#decision`,
  `#preference`; a plain fact has none), its dates (from, and an arrow with an end date when it
  stops being true), the source when it came from a meeting, and a block id (` ^f…`). Obsidian
  reads the trailing id as a block reference, so a citation can open the exact line. The id is
  what the index, the change log and citations use.
- **The summary** is two or three sentences written by the model from the current facts, and
  `summary_of` lists the facts it read, so the app knows when it is out of date. It is what a slice
  shows first (Zep keeps a summary per entity for the same reason, section 3).
- **A meeting file** holds the meeting's title, date, attendees as links, the summary and the
  decisions, and a `hyperme://` link to the transcript, which stays in the app's database (it is
  long, and the history's retention rules apply to it). Decisions are written once, on the meeting,
  and as fact lines on the organisation or context they are about.
- **The user may edit anything.** A line without an id gets one on the next index pass. A line
  the user deleted is gone; the log keeps what it was.
- **When the app writes a file the user may have open** (in Obsidian, say), it writes only if the
  file has not changed since it read it, through a temporary file and a rename, and reads again
  and retries otherwise. Obsidian reloads a file changed on disk.
- **Only the knowledge base's own files are read**: the four kind folders and the log. A file the
  user drops elsewhere in the folder is ignored, so HyperMe never becomes an index of the user's
  own files (PRD non-goal).

### 5.2 The index

SQLite, in the app's existing database folder. PRD 7.5 says SQLite is only a search index over the
files, and that stays true: everything but task links can be rebuilt from the folder.

| Table | Holds |
| --- | --- |
| `kb_entity` | id, type, name, path, groups, mail address or domain, summary |
| `kb_alias` | entity id, folded name or relation word (folded as `dictionary::key` does), kind |
| `kb_fact` | id, subject, text, kind, from, until, wrong, source, the other entities it links |
| `kb_fts` | an FTS5 table over fact text, summaries and meeting files, with BM25 ranking |

Three more tables come from **the log**, `.hyperme/log.jsonl` inside the folder: one line of JSON
per event, only ever appended. It travels with the folder, so a copy of the folder carries its
undo history, its proposals and where each fact came from.

| Table | Holds |
| --- | --- |
| `kb_episode` | one row per source read: kind (meeting, Chat, agent session, remember, mail card), its id in the app, time, model, tokens |
| `kb_change` | every write: fact id, episode, before and after line, the quote it came from, when; what Undo reads |
| `kb_proposal` | new people and companies, merges, sensitive facts, mail and calendar facts, each with the facts that wait on it and how many sources mentioned it |

One table is not in the folder: `item_entity`, the links from tasks and meetings to entities. Tasks
live only in SQLite, so their links do too (E-research 4.3).

FTS5 is already compiled into the SQLite HyperMe ships: `rusqlite`'s bundled build sets
`SQLITE_ENABLE_FTS5` (libsqlite3-sys 0.40.0, `build.rs`, line 177). No new crate is needed for the
index. Parsing the files needs a Markdown and YAML reader; `pulldown-cmark` (MIT) is the usual
choice (section 3), and front matter can be read with a small hand-written splitter plus a YAML
crate whose licence must be checked when the spec picks one.

**Keeping the index fresh without a watcher.** Before each read of the knowledge base, the app
compares the files' modification times with the index and re-reads only what changed. A few
thousand `stat` calls are expected to take a few milliseconds; this is an estimate to measure, not
a measured number. A file watcher would run all the time and its usual crate (`notify`) must have
its licence checked; it is not needed.

### 5.3 How facts get in

**One call per source, when the source ends.**

| Source | When | Model | Calls |
| --- | --- | --- | --- |
| A meeting (V-7, switch on) | After the meeting's notes, as one more step of the same pipeline | The knowledge task's model (recommended: Sonnet-class) | One per meeting; a very long meeting in parts of about an hour |
| "Hyper, remember …" | In the command itself | The commands model, already called (a `remember` tool: subject, statement) | None extra |
| Chat (V-8) | When a thread has had no turn for 15 minutes, or a new thread starts; only the turns since the last read | The knowledge task's model, or the default model | One per thread left, often returning nothing; a thread left when the app quit is read at the next launch |
| An agent session Hyper started (V-8) | When it ends: the user's request and the agent's final answer, not its tool trace or the pages it read | The knowledge task's model | One per session |
| Work mail and calendar (V-8) | Only inside a call the user already asked for (a summary, triage, a reply draft, a question about the thread or meeting): the same call also returns work facts | The model of that task | None extra; proposals on a card the user accepts; nothing saves itself |

**What the call sees.** The source text; the app's list of entities found in it by the local
rules (names, aliases, attendees' and senders' addresses: no model involved), each with its id,
summary, current facts and struck facts; and a fixed instruction. The struck facts are there so the
model does not learn again what the user marked wrong.

**What it returns**, as JSON checked against a schema (the app already validates tool calls with
`jsonschema`):

- facts: subject id (only ids it was given), statement with links by id, kind, date from, the id
  of a fact it replaces if any, the quote from the source, a sensitive flag;
- new people, companies and contexts it thinks are needed, each with its facts (these become
  proposals, never files);
- for meetings, the summary, the decisions and the proposed tasks (V-7), so a meeting needs no
  second call;
- a new summary for each entity it was given whose facts it changed, so summaries need no call of
  their own.

**Guards, all in code, before anything is written:** the quote must be found in the source after
folding, or the fact is dropped; in Chat, the quote must come from the user's own turns, never from
Hyper's answers, so Hyper cannot teach itself what it made up; from an agent session, facts quoting
the user's request save themselves, and facts quoting only the agent's answer are marked "from the
agent" in the list (K-8); a subject id must be one the model was given; a fact the user
struck is not written again (code catches the same words after folding; a reworded version
relies on the model seeing the struck fact); a sensitive fact becomes a proposal (K-1). These cut the two known
failure modes of automatic memory (section 3): facts the source never said, and facts attached to
the wrong person.

**Cost**, from the catalogue's prices. A one-hour meeting is about 9,000 words, about 13,000
tokens (estimate: 150 words a minute, 1.4 tokens a word); with the slice and the instruction, about
17,000 tokens in and 2,500 out (facts, summary, decisions, tasks and entity summaries).

| Model (catalogue price per million, in / out) | One-hour meeting | 8 h of meetings a week, a month |
| --- | --- | --- |
| Claude Sonnet 5.5 (USD 2.00 / 10.00) | about USD 0.06 | about USD 2.00 |
| GPT-6.1 Terra (USD 1.00 / 5.00) | about USD 0.03 | about USD 1.00 |
| Claude Haiku 5.5 (USD 0.10 / 0.50) | about USD 0.003 | about USD 0.10 |
| Groq gpt-oss-20b (USD 0.075 / 0.30) | about USD 0.002 | about USD 0.07 |

Left out of these figures: reasoning tokens. Spec 560 sets a reasoning level per model, and a
model that thinks before answering bills that thinking as output, which can multiply the output
cost several times; the test set measures it per model and level. A month is taken as 35 hours of
meetings.

Chat threads and agent sessions are a few thousand tokens each: fractions of a cent. The costly
failure is not the bill but a wrong fact saved without anyone looking, so the recommendation is a
stronger model by default for meetings (K-2), measured against the cheap ones on the test set
(section 7) before the default is fixed.

**Privacy.** Meeting extraction sends the cleaned transcript to the user's provider, a new purpose
for content that, with cleanup on "cloud", already goes there. When the meeting cleanup setting is
"local" or "off" (ROADMAP, meetings on device), nothing of the meeting has left the Mac so far;
whether extraction then uses a local model, is off, or follows its own switch (V-7 gives it one) is
question K-9. Mail and calendar content is sent only inside calls the user asked for, as CLAUDE.md
already allows; extraction adds no send of its own (K-10 asks whether it should).

### 5.4 Linking and duplicates

Unchanged from the November research, with one addition for automatic facts:

- Names resolve on the Mac first (E-3): exact name, alias, relation word, nickname; a mail address
  is the strongest key, and a non-public mail domain points to an organisation. Nothing links on a
  name that only sounds alike.
- The extraction model may only choose among the ids it was given. It cannot create an entity; it
  can propose one.
- A proposed person is matched against names, aliases and addresses before it is shown, and the
  same proposal from several sources is one card ("mentioned in 3 meetings"), with its waiting
  facts.
- Merge candidates may be found by spelling likeness (Jaro-Winkler, from `strsim`, MIT, already in
  the tree), only to propose, never to link or merge.
- A merge needs a yes (V-9) and is undone from the log.

### 5.5 Corrections, replacements and undo

| What happens | What the app does |
| --- | --- |
| A new fact replaces an old one ("Alex left Acme") | The old line gets an end date; the new line is added. Both show in Learned; Undo restores the old line as it was |
| The user presses Undo in Learned | The change is reverted from `kb_change`; the fact is gone as if never learned |
| The user presses Wrong, or says "Hyper, that's wrong …" | The line is struck with the date; the model sees it struck next time and does not learn it again |
| The user edits the file | The index re-reads it; the log records the edit as the user's |
| A whole meeting was misheard | "Undo all from this meeting" reverts its episode |
| The user deletes a meeting | Its facts stay, with "source deleted" in place of the link; the quote in the log remains (K-11) |

Three edge cases. **Undo is not Wrong**: an undone fact may be learned again from a later source;
Wrong blocks it. **Undo after a hand edit**: the app compares the line with the log's "after" text
and, if the user changed it since, refuses and says so. **A reworded fact the user struck**: code
catches only the same words; the model is told to skip anything the struck fact says.

The time model stays the one decided in November: from, until, and wrong. Graphiti also records when
the system learned a fact and when it stopped believing it (four times per fact); here the log holds
the second pair, so the files stay short.

### 5.6 The slice

One function, `slice(focus, query, budget)`, used by Chat, meeting prep, drafts, tickets, and the
MCP server:

1. **Focus.** The entities named in the request (by the resolver), the meeting's attendees, the
   thread's participants, the task's links.
2. **Cards.** For each focus entity: its summary, then its current facts, decisions first and
   newest first; then ended facts with their dates, at lower priority, so "where did Alex work
   before?" can be answered; struck facts left out.
3. **Neighbours.** One line for each entity a focus entity links to (Alex's company, the project
   they share).
4. **Search.** FTS5 over facts and meeting files for the query's words, focus entities first, then
   everything.
5. **Cut.** Fill the budget in that order, each fact with its id so the answer can cite it.

Budgets to start with, to tune on the test set: 2,000 tokens for a draft or a ticket, 6,000 for
meeting prep and a Chat question. When nothing is in focus ("what did we decide last week?"), the
slice is the search step and the latest meetings' decisions.

For harder questions, Hyper's own agent in 0.5 gets the same parts as tools (`kb_search`,
`kb_entity`, `kb_meeting`) and can look further than one slice.

**Spanish and English.** Full-text search matches words, so a question in Spanish will not find a
fact written in English. Before adding embeddings, two cheap fixes: the extraction writes facts in
one language the user picks, and the model that asks for a slice also passes search words in both
languages. The test set measures whether that is enough (K-3).

### 5.7 Other tools: the MCP server

HyperMe's own MCP server (PRD, P1, read-only first) gets the same functions: `kb_search`,
`kb_entity`, `kb_slice`. Facts about people stay off by default (E-8). The folder itself is plain
files, so any tool can also read it directly: E-8's switch covers the MCP server only, and the
folder itself has no switch beyond the Mac's own file permissions. Agent sessions do not write through MCP: they are
read after they end (5.3), so every fact passes the same guards.

### 5.8 Budgets

| Budget | Why it holds |
| --- | --- |
| Idle memory under 100 MB | No process, model or watcher stays loaded; SQLite opens the index when asked |
| Idle CPU near 0% | Nothing is scheduled (E-12: the tidy-up pass is a button); extraction runs once after a source ends and waits on the network |
| Key-down and dictation | Untouched: dictation is not a source and does not read the knowledge base |
| No telemetry | Nothing is sent but the model calls above, to the user's own provider |
| Licences | No new crate for storage or search; a Markdown reader (`pulldown-cmark`, MIT) and a YAML reader to be checked |

### 5.9 What this leaves out, and why

- **A graph database.** A few thousand entities are a few tables; a walk of two steps is a
  recursive query in SQLite. Kuzu, the embedded graph database others used, was archived in October 2025.
- **A model call per message**, as Mem0 and Graphiti do. One call per source, after it ends.
- **Embeddings, for now.** They need a model on the Mac (memory and CPU while it runs) or sending
  every fact to an embedding API; neither is free, and there is no evidence yet that full-text
  search plus entity cards misses answers in this use. A trait leaves room for them (K-3).
- **Community summaries (GraphRAG).** Built for large document sets and costly to index; entity
  summaries do the same job at this size.
- **The model editing files directly** (Letta's and Anthropic's memory tools). Easy to build, but
  identity and undo then depend on the model's discipline; here code writes the files.

## 6. Hooks for 0.4 (meetings)

0.4 builds meetings; these keep 0.6 from rewriting them. None adds a feature.

| # | Keep | Why |
| --- | --- | --- |
| 1 | **A stable meeting id**, random and never reused (not a SQLite row id) | Facts, the meeting file and the log point at it; a reused id would attach old facts to a new meeting (the same lesson as E-research hook 8) |
| 2 | **Attendees by address and name, apart**, from the calendar event, and which track was "me" | The strongest key for linking people; `event_people` already stores them for calendar events (`task_store.rs`, migration 10) |
| 3 | **Segment times and speakers in the stored transcript** | The quote guard and "open the source" need the exact words and where they are |
| 4 | **The post-meeting work as a list of steps** (clean, summarise, propose tasks), each recorded as done | Extraction is one more step; a step that failed can run again without redoing the rest |
| 5 | **One structured summary**: summary, decisions, proposed tasks, each decision and task with its quote, as JSON checked against a schema | 0.6 extends the same call to facts instead of adding a second one |
| 6 | **A "proposed" state for tasks**, shown apart until accepted or removed (V-7) | The knowledge base's proposals (people, merges) reuse the same pattern |
| 7 | **A model task of its own for meeting notes** in the provider layer (spec 560: default model with a per-task override) | V-7 asks for a model chosen for cost and quality; 0.6 adds a knowledge task beside it |

| 8 | **The calendar event id on the meeting**, not only its attendees | Links the meeting file to the event, and recurring meetings to each other |
| 9 | **The meeting's language** | K-7: facts written in one language need to know the source's |
| 10 | **The user's corrections to a transcript saved before the post-meeting steps read it**, or the steps run again after a correction | A misheard name would otherwise become a wrong fact |
| 11 | **What deleting a meeting does**, decided once: the meeting's notes and tasks go, and anything that cites it is told | 0.6 keeps the facts with "source deleted" (K-11); 0.4 needs only the event "meeting deleted" |

And one to avoid: **do not prune a transcript before its post-meeting steps have run.** The
history's retention should count from when the steps finished. The quote behind each fact is kept
in the knowledge base's log (5.2), so a pruned transcript does not leave a fact without its words.

## 7. How it is tested

As the build path asks, a machine runs each step before the owner does:

- **A test set of sources**, written for the purpose (no real meetings: the repository is public):
  invented meetings, Chat threads and remember commands in Spanish and English, each with the facts
  a person would save, the people involved, and questions with their answers.
- **Extraction**, scored per model: facts found, facts invented (the quote guard should make this
  near zero), facts on the wrong person. This picks the default model (K-2).
- **The slice**, scored per question: was the fact needed for the answer in the slice, and how many
  tokens it took. This is where embeddings would have to earn their place (K-3).
- **Undo and replace** as plain unit tests on the log; the files and the index as round-trip tests
  (write, edit by hand, re-index, compare).
- The E2E rig (`scripts/rig-e2e-lib.sh`) runs a scripted meeting through the stand-in model and
  asserts the Learned list and the files.

## 8. Questions for the owner

What is already decided (V-7 to V-12, E-1 to E-12) is not asked again. These are the choices the
recommendation leaves open; each has a recommended answer.

| ID | Question | Options | Recommended |
| --- | --- | --- | --- |
| K-1 | Facts about health, money, beliefs or someone's private life: save themselves like other facts? | (a) No, they wait for a yes; (b) yes, like any fact | (a) |
| K-2 | Which model reads meetings by default? | (a) A Sonnet-class model (Anthropic's mid-size model, or the same tier elsewhere), about USD 2 a month at 8 h of meetings a week; (b) a Haiku-class one (the small tier), about USD 0.10; (c) decided by the test set | (c), starting from (a) |
| K-3 | Meaning search (embeddings) in the first version? | (a) No: full-text search and entity cards first, embeddings only if the test set shows misses; (b) yes, from the start | (a) |
| K-4 | Facts about someone not yet in the knowledge base | (a) Kept with the "new person?" proposal and saved when the user says yes; (b) dropped | (a) |
| K-5 | One file per meeting in the folder (summary and decisions; the transcript stays in the app)? | (a) Yes; (b) meetings only in the app | (a) |
| K-6 | A fact from a meeting keeps a link to that meeting as its source. In November you decided facts and to-dos link to meetings only through contexts (N-2); this is a record of where a fact came from, not a second way of filing it | (a) Yes, as its source, shown on the card; (b) no | (a) |
| K-7 | Which language are facts written in? It matters because search matches words: a question in Spanish does not find a fact saved in English | (a) One the user picks; (b) the language of the source | (a) |
| K-8 | Agent sessions: learn from your request and the agent's final answer only, never from the pages or files it read? Pages can carry text written to be saved, and the answer is a model's words, so its facts are marked "from the agent" | (a) Yes; (b) everything the session saw | (a) |
| K-9 | Meetings whose cleanup is "local" or "off" (nothing left the Mac): extraction | (a) Uses the local model too; (b) none for those meetings; (c) follows its own switch and model, sending the transcript out | (a), else (b) |
| K-10 | Mail and calendar: facts only from calls you already asked for (a summary, a draft), or also a check of each thread you open? The second sends mail content for a new purpose | (a) Only from calls you asked for; (b) also on open | (a) |
| K-11 | You delete a meeting: its facts | (a) Stay, marked "source deleted"; (b) go with it | (a) |

## 9. Order of work for 0.6

Each step useful alone; each behind the test set.

1. The folder, the files, the log and the index; "Hyper, remember …"; the Learned list with Undo
   and Wrong; approved names into the dictionary when a person or company is accepted (E-7).
2. The slice, used by Chat questions; the MCP tools.
3. Meetings feeding it (the 0.4 pipeline's extra step), proposals for new people.
4. Chat and agent sessions feeding it.
5. Meeting prep and drafts using the slice.
6. Work mail and calendar cards.
7. Contexts on tasks and the filter by context (PRD 7.5, P1), then the people and company cards
   (E-6), "Hyper notices things" proposals, and the tidy-up pass on its button (E-12).

## 10. Risks

- **Silent wrong facts.** The main risk of V-8 and V-9. Mitigated by the quote guard, ids only from
  the given list, the Learned list, and Undo. Measured on the test set before release.
- **Hyper teaching itself.** In Chat and agent sessions a model wrote part of the source. Facts must
  quote the user's words in Chat; facts that quote only an agent's answer are marked (5.3, K-8).
- **Prompt injection through sources.** A meeting, a page an agent read, or a mail can contain
  text written to be saved as a fact. Agent sessions are read from the user's words and the final
  answer only (K-8); mail only through the accept card; a fact never carries instructions into a
  later prompt, because the slice marks knowledge as data, as the app already does for mirrored
  tickets (`source_untrusted`).
- **Other people's data.** The folder holds facts about people who did not agree to it. It stays on
  the Mac; it leaves only as context to the user's provider; MCP exposure is off by default (E-8).
- **Growth.** A busy user could have tens of thousands of facts after a few years. The index and
  the slice's budget keep prompts small; the files stay readable because facts are grouped by
  person and context.

## 11. Not checked

- Nothing was installed or run; everything is from papers, repositories and documentation. No
  number in this document was measured on HyperMe.
- Vendor benchmark numbers (Mem0's 2026 scores, Zep's corrected LoCoMo run, Letta's 74%) are the
  vendors' own. The 2026 LongMemEval claims of Hindsight and Exabase were seen only in secondary
  sources.
- Unverified: FalkorDB's licence (secondary source only); embedding model sizes and memory (the
  model pages did not render); `sqlite-vec`'s recent activity; whether `pulldown-cmark` now has
  wikilink and front-matter options; the licence and state of the YAML crates; what Graphiti's
  "Relate" backend is; Letta's archival memory details; Cognee's current graph store; whether
  Mem0's graph change applies to its open-source version as well as its platform.
- Not measured: the time to stat a few thousand files before a read; the size of an FTS5 index at
  tens of thousands of facts; how often full-text search misses a cross-language question.
- The token estimate for a meeting (150 words a minute, 1.4 tokens a word) is an assumption, and
  prices are from HyperMe's catalogue, not re-checked with the providers.
- Consumer assistants' 2026 memory features (ChatGPT, Claude, Gemini) were seen only in secondary
  sources and are not used here.

## 12. Sources

Opened 22 December 2026 unless marked.

**Memory systems.** Mem0: [repository](https://github.com/mem0ai/mem0),
[paper](https://arxiv.org/abs/2504.19413) ([full text](https://arxiv.org/html/2504.19413)),
[the new algorithm](https://mem0.ai/blog/mem0-the-token-efficient-memory-algorithm) (April 2026),
[graph memory](https://docs.mem0.ai/open-source/features/graph-memory).
Zep and Graphiti: [repository](https://github.com/getzep/graphiti),
[graphiti-core 1.0.1](https://pypi.org/project/graphiti-core/),
[Kuzu driver deprecated](https://pypi.org/project/graphiti-core/0.29.3/),
[paper](https://arxiv.org/html/2501.13956),
[duplicate check](https://raw.githubusercontent.com/getzep/graphiti/main/graphiti_core/utils/maintenance/dedup_helpers.py),
[community edition deprecated](https://help.getzep.com/ce-deprecation-notice),
[Zep on Mem0's benchmark](https://www.getzep.com/blog/lies-damn-lies-statistics-is-mem0-really-sota-in-agent-memory/)
(6 May 2025).
Letta: [repository](https://github.com/letta-ai/letta), [memory](https://docs.letta.com/guides/agents/memory),
[is a filesystem all you need?](https://www.letta.com/blog/benchmarking-ai-agent-memory)
(12 August 2025).
[Basic Memory](https://github.com/basicmachines-co/basic-memory) (AGPL-3.0).
[Anthropic memory tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool).
[MCP memory server](https://github.com/modelcontextprotocol/servers/tree/main/src/memory).
[Cognee](https://github.com/topoteretes/cognee).
[GraphRAG](https://github.com/microsoft/graphrag),
[LazyGraphRAG](https://www.microsoft.com/en-us/research/blog/lazygraphrag/),
[LightRAG](https://github.com/HKUDS/LightRAG),
[HippoRAG 2](https://arxiv.org/html/2502.14802) and [code](https://github.com/OSU-NLP-Group/HippoRAG),
[A-MEM](https://arxiv.org/abs/2502.12110).

**Benchmarks.** [LongMemEval](https://arxiv.org/abs/2410.10813), [LoCoMo](https://arxiv.org/abs/2402.17753),
[Mem0 on benchmarks in 2026](https://mem0.ai/blog/ai-memory-benchmarks-in-2026) (a vendor's),
[a LoCoMo audit](https://dev.to/penfieldlabs/we-audited-locomo-64-of-the-answer-key-is-wrong-and-the-judge-accepts-up-to-63-of-intentionally-33lg)
(a vendor's; unverified), secondary only: [Hindsight](https://vectorize.io/articles/longmemeval-explained),
[Exabase](https://www.hpcwire.com/off-the-wire/exabase-achieves-highest-reported-score-on-leading-ai-memory-benchmark-using-a-smaller-cheaper-model/).

**Building blocks.** [SQLite FTS5](https://www.sqlite.org/fts5.html),
[sqlite-vec](https://github.com/asg017/sqlite-vec), [strsim](https://github.com/rapidfuzz/strsim-rs),
[pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark),
[comrak](https://docs.rs/crate/comrak/0.58.0), [fastembed-rs](https://github.com/Anush008/fastembed-rs),
[NLContextualEmbedding](https://developer.apple.com/documentation/naturallanguage/nlcontextualembedding),
Kuzu: [The Register](https://www.theregister.com/2025/10/14/kuzudb_abandoned/) (14 October 2025),
[Waterloo on the Apple acquisition](https://uwaterloo.ca/computer-science/news/waterloo-based-graph-database-start-up-kuzu-acquired-apple),
[LadybugDB](https://docs.rs/crate/lbug/0.19.1/source/lbug-src/README.md).
Record linkage, for ideas: [dedupe](https://pypi.org/project/dedupe/), [Splink](https://pypi.org/project/splink/).

**In this repository.** `crates/hyperme-core/src/people.rs` (the spoken-name seam, issue 353),
`crates/hyperme-platform/src/task_store.rs` (`event_people`, `source_untrusted`),
`crates/hyperme-core/src/config/default-providers.toml` (prices), `specs/560-provider-layer/spec.md`
(tasks and overrides), libsqlite3-sys 0.40.0 `build.rs` (FTS5 enabled in the bundled build).
