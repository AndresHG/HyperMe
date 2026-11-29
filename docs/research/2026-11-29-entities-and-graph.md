# People, companies and the graph: what exists, and a plan for HyperMe

Research of 29 November 2026 for issue [#349](https://github.com/AndresHG/HyperMe/issues/349).
Planning only: no code, nothing for 0.2 to 0.4 except the short list in section 8. It builds on
[the notes, memory and tags research](2026-11-27-notes-memory-tags.md) and does not repeat it.

The owner's ask: tasks are usually about a person or a company ("call my sister", "send the
offer to Acme"); one person has several names and roles; far ahead, a task shows who it is for,
and clicking the person or company opens a card, like a phone contact with more on it (their
tasks, facts, meetings). He wants to know what is out there, the state of the art, how it works as
a product, and a plan, so that what is built now does not block it.

How sources were checked: every link below was opened on 29 November 2026 unless the text says
"unverified" or "search result only". Vendor benchmark numbers are the vendor's own. Section 11
lists what was not checked.

## 1. Verdict

1. **The graph is the memory folder, not a new system.** One Markdown file per person, company or
   project, with links between files and a SQLite index beside them. This is what was already
   decided (N-3, N-5), and the field is moving the same way: Mem0 removed graph memory from
   its open-source version in April 2026, Letta moved its agents' memory to Markdown files in
   git, and Mem, the product built on fully automatic organisation, shuts down in January 2027.
   No graph database, no RDF, no model that extracts entities from everything said.
2. **Three kinds of thing, fixed: person, organisation, and context** (a project, a topic, an
   area: everything else). People and organisations earn a type because they behave differently:
   they have names, nicknames and relation words, they match calendar attendees and mail
   senders, and a
   person works at an organisation. Places and events are not entities. User-defined types are not
   offered: they cost settings and learning (reviews of Tana say so), and a voice command cannot
   guess a type the user invented.
3. **The contexts decision (N-3) should change in one point.** Keep contexts and the two-level
   list on screen. Stop making the group the file's folder and identity: one person is often in
   two groups (a sister who is also the landlord), and groups change. Each file gets a stable id
   and a
   type; groups and the relation to the user become properties. Section 4 has the detail and
   question E-2 asks the owner.
4. **Names resolve on the Mac first, with no extra model call, and never on "sounds similar".**
   When several people fit, the model call a command already makes ranks them and the user
   decides (5.3; owner, 29 November 2026). An exact
   match on a name, nickname or relation word ("my sister") links and shows a chip; when several
   fit and one is clearly the usual one, that one is linked and the chip makes a wrong pick one
   key away; a real tie asks with 1, 2, 3; no match stays plain text. Two people are never merged
   without the user's yes. The careful products never merge on a name alone (Mesh, folk; Zep
   prefers a duplicate to a wrong merge), Apple's guidance for Siri describes the same outcomes,
   and Omi refuses to name a person without a manual step.
5. **Product order: chip, then card, then graph.** First a chip on the task that filters the list
   to that person. Then the card in a side panel, filled only from what the user already does
   (tasks, facts, meetings), because hand-filled personal CRMs are what people abandon. The graph
   view is last and optional; the evidence that people use graph views for work is weak.

6. **The graph is in scope; a graph database and silent learning are not.** The entities, their
   links and the cards are the plan. What comes last is only the picture of the graph. And the
   graph should get better by itself: a regular tidy-up pass by a strong model proposes links,
   merges and clean-ups, and the user approves them (6.1; owner, 29 November 2026).

The owner's direction, given on 29 November 2026 after reading the summary: do as much as
possible with fixed rules, use a model where matching needs judgement, and let the system keep
learning over time. Links made only by hand, as in Obsidian, do not get made.

## 2. What exists

### 2.1 Comparison

| Product | Data model | How entities are made | Same name, nicknames, duplicates | Known to work badly |
| --- | --- | --- | --- | --- |
| Obsidian | A file per thing; untyped `[[links]]`; YAML properties (text, list, number, checkbox, date, tags); a link in a property is quoted text. **Bases** (public since 1.9.10, 18 August 2025): table, cards and list views over notes filtered by property; a `.base` file stores the view, never data | By hand | `aliases` list property; unlinked mentions match name and aliases; no merge | No typed links (request open since July 2020); no nested properties; aliases double-count unlinked mentions |
| Tana Outliner | Nodes with supertags (a type with a template of fields); a field can point at nodes of another supertag; "extend" inherits | By hand; its meeting agent turns calendar attendees into `#person` | `@#person` search; manual "Merge node" | Learning curve; users report stalled updates since the company's new meeting product (forum, August 2026) |
| Capacities | Every object has a type; Person, Organization, Meeting and Project are ready-made templates, not built in; a property links to one type | By hand | "Merge into object", same type only; unlinked mentions match the title only | A property cannot point at several types; two-way links only between custom types |
| Logseq (DB version, beta 2.0.2, October 2026) | Tags are classes with typed properties; page names unique per tag (`Apple #Company`, `Apple #Fruit`); SQLite file | By hand | Unique per tag; merging not documented | Beta: its README warns of data loss |
| Notion | A type is a database, an entity is a row; relation and rollup properties | By hand; AI autofill fills properties, does not create rows | Nothing on aliases or merge found | Relations export as plain URLs |
| Reflect | A person is a note; backlinks build its feed | Adding a calendar meeting creates a note per attendee; Google Contacts sync | Not documented | — |
| Mem | Notes and AI-filled collections; no entity model | Automatic, no approval | **People view removed**: users confused notes, collections and person pages | Shutting down 15 January 2027 |
| Monica (personal CRM, AGPL) | Contact with nickname, job and company as text; a relationship row between two contacts with a type | By hand, vCard | Merge announced in the 2026 preview | Being rebuilt from scratch a second time; its own post lists relationships as the hard part (below) |
| Mesh (was Clay) | Contact with timeline, notes, related people, sources | Automatic from mail, calendar, social | Auto-merge only at high confidence and never on a name alone; the rest go to a Duplicates tab; unmerge | — |
| folk | People and companies as records; groups | Mail sync, import | Auto-merge only on exact name plus an email, phone or profile link; near matches reviewed | Company matching by name alone |
| Dex | Contact with timeline, reminders, relation lists | Many imports | Merge; the oldest record survives | Merge not reversible (search result only) |
| Granola | People and Companies views (September 2025) | **Automatic** from calendar attendees; cannot add by hand | None documented | Its own help says names, companies and logos can be wrong; the fix is to contact support |
| Attio | Person and company records; tasks link records with `@` | Automatic, but "selective" by default: only people you have mailed or met; a company per non-public mail domain | Not documented | — |
| Wispr Flow Notetaker | `@` picker: people in the meeting first, then contacts; hover shows a contact card (changelog, 9 October 2026) | From the calendar invite and read-only Google Contacts | — | — |
| Limitless (bought by Meta, December 2025; being wound down) | "Saved voices", no people list | A voice is labelled by hand; then recognised | — | Its own help: labelling "is not perfect" |
| Omi (MIT) | Short facts linked to their conversation; voice profiles | Facts extracted, selective; "an unconfirmed profile never receives a name or creates a person" (its ADR-0008, November 2026) | Manual assignment only | — |
| Apple Siri | Related names on the user's own card ("X is my …"); nickname and phonetic fields | By voice or by hand | The developer guidance in 5.2 | Forum reports of a spoken relation picking the wrong contact (search result only) |
| Zep / Graphiti (Apache-2.0) | Episodes, entity nodes, facts as edges with four timestamps (valid from and until, recorded, expired) | **Always a model**, no approval; several model calls per message | Embedding and text search find candidates, a model decides; deliberately under-merges because a wrong merge is hard to undo | An open issue reports 626 s to ingest one sentence on a slow endpoint; needs a graph database |
| Mem0 (Apache-2.0) | Version 3 (April 2026): flat facts plus an entity list used for ranking; **graph memory removed** from the open-source version | A model, no approval | Co-occurrence only | Facts are only added, so stale ones pile up |
| Letta (Apache-2.0) | **Markdown files in a git repository** as the default memory | The model writes prose | No entities | — |
| Cognee (Apache-2.0) | Chunks, entities and relations over three stores; optional ontology | A model, or a local extractor | Fuzzy match on names at 0.8 | Weak resolver |
| Microsoft GraphRAG (MIT), LightRAG (MIT) | Entities and relations extracted from documents; default types "organization, person, geo, event" | A model, in batch | Exact name and type | Built for document sets, not personal memory; indexing is costly |
| MCP memory server (MIT) | Entities, relations, observations in one JSONL file | The model, through tool calls | Exact name | Returns the whole graph |

Sources for the table are in section 12, by product.

### 2.2 What the research field says

- **A personal knowledge graph is its own research topic**, and its two main papers match the
  owner's picture. Balog and Kenter (2019) define it as knowledge about things "of personal,
  rather than general, importance", shaped like a spider's web: **every node connects to the
  user**. Entities are sparse (often only a type and a relation to the user are known), relations
  can be short-lived, and linking is hard because mentions are not proper nouns ("my sister").
  The 2024 survey (Skjæveland, Balog and others) says filling the graph automatically and linking
  personal mentions are **unsolved**, and that the owner must stay in the loop.
- **No research system was found that resolves "my sister" against a stored graph.** The
  closest work
  (Joko and Hasibi, 2022) finds mentions that start with "my" by rule and links them to something
  said earlier in the same conversation, at modest accuracy. So a table of relation words the
  user has
  confirmed is not a shortcut: it is the available method.
- **The Semantic Desktop is the cautionary tale.** NEPOMUK (2006 to 2008) gave the desktop a full
  ontology of people, projects and roles. KDE removed it: its maintainer wrote in 2015 that the
  shared ontologies were complex and costly and each need was replaced by a plain purpose-built
  store. A 2018 study by one of the original labs found that users skipped specific relations and
  used the generic ones. Borrow the patterns, not the stack.
- **Patterns worth borrowing**, each from a standard:
  - *A role is a small record with dates*, not a bare link: "works at Acme as CFO since 2024"
    (W3C ORG's Membership, schema.org's Role).
  - *Old facts are ended, not deleted; wrong facts are marked wrong.* Wikidata keeps a former
    employer with an end date and reserves "deprecated" for errors.
  - *Aliases are first-class and per language*; nicknames are aliases, misspellings are not
    (Wikidata).
  - *Every fact keeps where it came from*: the sentence, the time, the source (the PKG papers).
- **Storage.** No source was found that recommends a graph database for a few thousand nodes.
  SQLite's own
  documentation shows graph walks with recursive queries. Kuzu, the embedded graph database
  several of these projects used, was archived in October 2025.
- **Does a graph answer better than files and search?** There is no reliable evidence either way.
  The benchmark fights are between vendors: Zep and Mem0 dispute each other's numbers on LoCoMo;
  Letta scored 74% on it with plain files, above Mem0's graph; Zep's own paper shows it below
  "give the model everything" on some question types; an audit by another vendor found 6.4% of
  LoCoMo's answer key wrong. The honest case for a graph in HyperMe is not recall. It is the card:
  one place per person, facts that change over time, and links from tasks.

### 2.3 What works badly, across the field

- **Automatic creation with no approval produces errors nobody sees.** Granola admits wrong names
  and companies with support as the only fix; Mem's users could not tell what the people pages
  were; Notion tells users to check its autofill.
- **Merging people on a name.** Every contact product ships merge and a review list because
  duplicates are certain; the careful ones never merge on a name alone.
- **Relationships are harder than they look.** Monica's own post: inverse labels depend on gender
  and language, one pair of people can have several relations at once, relations change, and
  related people may not be contacts at all.
- **Hand-kept cards are abandoned.** Three first-person accounts (2018, 2026) describe quitting a
  personal CRM within weeks because of data entry. These are anecdotes; no study was found.
- **Over-linking.** When every noun is a link, the useful links hide (Wikipedia's style manual
  says so of its own pages).
- **Heavy schemas.** Tana's learning curve, the Semantic Desktop, and Obsidian's six-year-old
  request for typed links all point the same way: users want few types and few relation words.

## 3. Which entity types

| Option | For | Against |
| --- | --- | --- |
| No types: tagged notes only (Obsidian, Reflect) | Nothing to design | "Call my sister" needs to know a person from a project: only people have kin words, nicknames, an employer and a mail address |
| Open, user-defined types (Tana, Capacities, Logseq DB) | Fits anything | Settings and learning cost; voice cannot guess a type the user invented; the Semantic Desktop evidence |
| **A small fixed set (recommended)** | Predictable by voice; the card layout can be designed per type | A thing that fits no type needs a catch-all |

What the standards offer: schema.org puts Person and Organization directly under Thing, with
Place, Event and CreativeWork beside them; vCard has four kinds (individual, group, org,
location); FOAF has Agent, Person, Organization, Group; GraphRAG's default is organization,
person, geo, event; the old PIMO ontology added Project, Task, Meeting, Topic.

**Recommended set: person, organisation, context.**

- **Person**: a name, other names, the relation to the user, an organisation with a title, ways to
  reach them.
- **Organisation**: a company, a team or an institution: a name, other names, a mail domain, its
  people. ("Family" is a group, a label on people, not an organisation.)
- **Context**: everything else the owner already calls a context: a project, a topic, an area.
  It has a name, aliases and facts, and nothing more.

Left out on purpose: **place** (an address is a property; no task flow needs a place card),
**event** (a meeting is already its own record and links to people; making it an entity too
doubles it), **task** and **fact** (records about entities, not entities). A new type is added
only when a card needs fields that no existing type has.

Fields to borrow, so import and export stay easy later: vCard and JSContact for people (full
name, name parts, nicknames, organisation, title, related), schema.org's `worksFor` and `jobTitle`
for the words, and vCard's list of relation kinds (parent, child, sibling, spouse, friend,
colleague and so on) as the checklist for HyperMe's own list of relation words.

## 4. Relations, files and the index

### 4.1 Three kinds of relation, three ways to store them

| Relation | Example | Where it lives |
| --- | --- | --- |
| Person to the user | sister, landlord | A list property on the person's file. Because the graph is a web around the user, only this direction is stored: no inverse labels, which is the part Monica could not get right |
| Entity to entity | works at Acme as CFO; advises Acme | A dated fact line in the body, which also keeps the history. The current employer may be repeated as a property with a quoted link, so Obsidian's Bases can show a People table; the spec picks one of the two as the truth |
| Entity to a task, fact or meeting | "send the offer to Acme" | Facts: the link in the fact's own line. Tasks and meetings live in SQLite, so a join table there, by the entity's id |

### 4.2 The file

A person's file, readable and editable in Obsidian. Names are invented.

```markdown
---
id: 7f3k2m9q
type: person
aliases: [Alex, Lexi]
relation: [sister, landlord]
groups: [Family, Home]
organisation: "[[Acme]]"
title: CFO
email: alex@acme.example
---
# Alex Example

- works at [[Acme]] as CFO (2024-03 →)
- worked at [[Initech]] (2019 → 2024-02)
- prefers a call to email (2026-11-12)
```

- `id` is the identity for everything in SQLite (task links, the index): short, random, never
  reused, and not derived from the name, the type or the path. `[[links]]` between files go by
  file name, as Obsidian requires; Obsidian rewrites them when a file is renamed, and HyperMe
  must do the same when it renames one.
- `aliases` is Obsidian's own property, so its link picker and unlinked mentions work. It holds
  names and nicknames.
- `relation` holds the relation to the user, one word or phrase each, and is what "my sister"
  looks up (section 5).
- A fact line is the format already adopted (one fact, its date, links). An arrow with an end
  date closes a fact; a fact found wrong is struck, not deleted. That is the whole time model:
  "from", "until", and "wrong". Full history of who recorded what when is not needed.
- Properties stay flat, because Obsidian does not support nested ones.
- Basic Memory's syntax (`- relation [[Target]]`) is a reference for the idea only. Its code is
  AGPL-3.0 and cannot be borrowed under this project's licence rule.

### 4.3 The index

SQLite, small, no idle cost. The first three tables are rebuilt from the files at any time:

- `entity`: id, type, name, file path, groups, mail address or domain.
- `entity_alias`: entity id, the words folded for matching (lower case, no accents), and their
  kind: a name (from the title and `aliases`) or a relation word (from `relation`).
- `entity_fact`: subject, relation word, the other entity or text, from, until, wrong, the source
  line.
- `item_entity`: which task or meeting is about which entity, and how the link was made (said,
  matched, by hand). **This one is not rebuilt from files.** Tasks already live only in SQLite, so
  their links do too, keyed by the entity's id. Two consequences the spec must cover: a copy of
  the memory folder alone does not carry task links (a backup needs the database too), and a link
  whose entity file is gone or has lost its id is kept and shown as unlinked, never dropped
  silently. PRD 7.5 says SQLite is "only a search index" over the memory files; that stays true
  for memory, and this table belongs to the task list.

The few graph questions the card needs ("people at Acme", "everything for my sister") are one
join; a walk of two steps is a recursive query.

### 4.4 Does this replace the two-level contexts?

No, it extends them, with one change. Said plainly:

- **Stays:** the word "context", the two-level list on screen (Family, then the people in it),
  one file per context with facts and aliases, tasks and meetings carrying context ids, matching
  by name and alias with no model.
- **Changes:** N-3 says "groups are folders" (`family/…`, `customers/…`). That makes the group
  part of the identity and allows only one group per file. A sister who is also the landlord
  needs two; a customer who becomes a supplier would move folder and break links.
  **Recommended:** folders by type (`people/`, `organisations/`, `contexts/`), which never
  changes; groups as a list property; identity from `id`. The screen still shows two levels, and
  one person may show under two groups.
- **Adds:** a `type` on each file, and the relation properties above.

This is a change to an owner decision, so it is question E-2 in section 9, not a done deal.

### 4.5 Left for the memory spec

Known holes in this sketch, to settle in the spec and not before:

- File names when two people share a name, and who gives an id to a file the user creates in
  Obsidian (HyperMe on its next index pass, writing it into the file) or copies (a duplicate id).
- Merging: the merged file is kept and marked as merged into the other, and the task links that
  moved are recorded, so the merge can be undone. Obsidian will still show two notes.
- More than one employer at once.
- Whether the dictionary's folding (Spanish accents) is enough for names from other languages.

## 5. Resolving a spoken name

### 5.1 The rules

Only commands resolve names (a task, a reminder, "remember …", later a draft). Plain dictation
does not: its hot path stays as it is. The work is a few lookups in memory, with no model call
of its own; 5.3 covers the case where several people fit.

1. **Fold** what was said the way the dictionary already does (lower case, accents removed).
2. **Relation words.** "My X" or "mi X" looks X up among the relation words on the user's
   people: "my sister", "mi hermana", "my accountant". HyperMe ships a short list of family and
   work words written by us, each in English and Spanish (sister and hermana are one entry), so
   a relation saved in one language is found in the other. A word outside the list ("my
   landlord") is stored as said and matches only as said.
3. **Names.** Exact match on a full name, a first name or an alias.
4. **Nicknames.** A small table of standard short forms (Bill for William, Paco for Francisco).
   English has an Apache-2.0 list; no open Spanish list was found, so a short hand-written one.
   A nickname match counts only when the user has no entity with that exact name.
5. **Nothing fuzzy.** A near-miss in spelling is the dictionary's job, before this step. The
   resolver never links on "sounds similar".

### 5.2 What happens with the result

Apple's guidance for Siri names the outcomes (resolved, confirm, choose), and HyperMe's cards
already have the pieces:

| Result | What the user sees |
| --- | --- |
| One match | Linked at once. The chip on the done card is the notice; one key removes it |
| Several, one clearly likelier (used far more, or named together with a company or meeting it belongs to) | The likelier one is linked, and the chip shows it so a wrong pick is one key away. Apple: pick the favourite and let the user confirm, and do not keep asking about the same thing. "Clearly" needs a rule in the spec; without one this row is a guess |
| Several, none likelier | The card lists them with 1, 2, 3 (spec 27, R-24 already asks for this). The pick counts as a use, so with two sisters the one named more often becomes the usual one and the other is said by name |
| None | The words stay as plain text. Later, an unlinked name that keeps coming back becomes a proposal (section 6), never a silent new person |

### 5.3 When several fit: the model ranks, the user decides

Asked by the owner on 29 November 2026: when a first name has several candidates and none is
clearly right, could a very cheap model evaluate and propose?

Yes, and without a second call. A command already goes to the small Commands model to fill in
the task (spec 27). The local rules find the candidates; the app adds them to that same request,
each as a name and one line ("sister", "works at Acme"), and the model returns its pick and how
sure it is. That costs a few dozen tokens.

- **The model proposes, the user decides.** The card lists the candidates with the model's pick
  first, and Enter takes it. Whether a confident pick may link without the card is question E-10.
- **It covers what a list cannot.** "The one from the bank" or "Alex from the Acme deal" are
  descriptions, not names, and only a model can match them.
- **Every answer teaches the local rules.** The pick becomes a nickname, or a note that this name
  beside Acme means this person. Next time the match is clear on the Mac and the model has
  nothing to rank, so the tokens spent fall as the graph grows.
- **Cost of privacy:** the candidates' names and one line about each go to the user's own model
  provider for that command. The dictionary already goes there, but this is about other people,
  so it is the owner's call (E-10).
- **Offline or model down:** the card lists the candidates in order of use, as in 5.2.

### 5.4 The dictionary and people

The dictionary (spec 93) makes a name come out spelled right; people entries say who the name
means. They meet in two places and stay two stores:

- A person's or company's name is offered to the dictionary when the entity is approved, so
  dictation spells it right everywhere. The dictionary's "heard as" forms then serve the resolver
  for free, since it runs after the dictionary has fixed the transcript.
- A name the dictionary learned from corrections, used in several tasks, is the natural first
  proposal for a person ("Is Alex a person? Who?").

One thing to settle in the memory spec, not now: the dictionary holds at most 1,000 entries, puts
up to 150 in the cleanup prompt and refuses common words. A few hundred people's names would
compete for that room, and a name that is also a common word would be refused.

## 6. Learning

| Way | How | Cost and risk | Recommendation |
| --- | --- | --- | --- |
| By voice or hand | "Hyper, Alex is my sister"; "remember that Alex works at Acme"; editing the file or the card | None. It is Siri's proven pattern | First, and always available |
| Proposed from use | A name in several tasks or facts with no entity; a relation word with no match ("my accountant": "Who is your accountant?"); two entries that look like one | No extra model call: counted locally. The risk is asking too often | Through the approval list already planned in PRD 7.5, never as a card that interrupts |
| Calendar attendees | A meeting's attendees matched to people by mail address; an unknown attendee of a meeting the user transcribes or tags may be proposed | Uses the Google sign-in the user already gave. Attendees are not stored today (section 8) | Second, with meetings. Attio's "selective" rule: only people the user actually deals with |
| Mail senders | A sender the user answers often | Same sign-in; mail content must not feed facts without approval | Proposals only, later |
| Apple Contacts | Look a name up when the user asks | On the Mac the permission is all or nothing: one system prompt gives the whole address book; reading contact notes needs a special entitlement from Apple | Not a bulk import. At most a look-up when the user says a name HyperMe does not know, and only if the owner wants the prompt |
| Google Contacts | Same | One more permission on the Google sign-in; whether it needs Google's review is unverified | Same as Apple Contacts |
| A model reading everything said, as it is said | What Zep and Mem0 do | A model call per dictation, wrong links nobody sees, against "nothing learned silently" | No. Stays in "evaluate again" (N-5) |
| A strong model tidying what is already stored | The tidy-up pass (6.1) | One larger model call now and then; proposals only | Yes, after the card exists (owner, 29 November 2026) |

### 6.1 The tidy-up pass

The owner's idea (29 November 2026): the graph should keep improving day by day, by the system
itself, the way one would open a session with a strong model and ask it to put things in order.

This is the middle way between links made only by hand and a model reading everything said. It
is not on the path of any dictation or command, so it can use a strong, slow model:

- **What it reads:** the memory folder and the names in open tasks. Nothing new leaves the Mac
  that memory does not already allow, but it is the largest single send, so the spec must say
  what goes.
- **What it proposes:** two entries that are one person; a name in tasks or facts with no entry;
  a missing nickname or relation word; a fact that a newer one replaces; a person without a
  company the facts already name; files that drifted from the format.
- **Where it goes:** the approval list, in one batch the user can accept item by item or all at
  once. Tana's new product and Letta work this way (proposals to review; changes kept so they can
  be undone). Whether format-only fixes may apply without a yes is question E-11.
- **When:** on a schedule (the scheduler already runs prompt jobs, `scheduler.rs`), only when
  something changed since the last pass, or from a button on the People page.
- **Who pays:** the user's model key; or, later, the pass is handed to Claude Code on the user's
  own login, so it uses the plan instead of API tokens. That fits the decision already made that
  a Claude Code task runs through its own command line, and the memory folder is plain files it
  can read. Question E-12.

Evidence for the shape: Letta gives memory to a second agent that rewrites it in idle time, and
Zep's graph needs a periodic refresh. Evidence for the limit: every system that applied such
changes silently (Mem, Granola) left errors nobody saw. So the pass proposes; it does not write.

**Never without the user's yes:** creating a person or company; merging two; a relation to the
user (family, a couple); anything about health, money, beliefs or private life; any fact taken from
mail or meeting content; a voice profile of anyone. A merge must be undoable (4.5).

**Other people's data.** The card holds facts about people who never agreed to it. It stays in the
memory folder on the Mac, goes to the user's own model provider only when a request needs it, and
is exposed through HyperMe's MCP server only if the user turns that on. The memory spec should say
so explicitly.

## 7. The product, far ahead

How products do it today, from their own help pages:

- **Chips.** Notion, Linear, Attio and Google Docs show a linked entity as a small chip and a click
  opens it; in Google Docs, Slack and Microsoft 365 a hover shows a small card. Things and Todoist
  answer "who is this about" with a tag and a
  filter and nothing else. Todoist highlights what it recognised while you type, and one click on
  the highlight turns it back into text.
- **Cards.** The common layout across Capacities, Attio, Mesh, folk, Microsoft 365 and Slack:
  a top line (name, one line of role or company, two to four actions), then, most common first:
  activity (meetings and mentions), open tasks, details with empty ones hidden, notes or facts,
  related people. Notion and folk open it as a side panel so the list stays in view.
- **Creating and fixing links.** Typing `@` with autocomplete is universal. The trusted pattern
  for suggestions is "suggest, never apply": Obsidian, Tana and Capacities list unlinked mentions
  with a Link button and ignoring them costs nothing. Linear lets the user choose, per kind of
  suggestion, between show, apply and hide.
- **Graph views.** Obsidian and Capacities have a whole-vault graph and a local one around the
  open note. Only opinion exists on their use: forum threads where many say they never open the
  global graph, and a known writer who defends it for checking vault health, not for navigating.
  Every tool ships the "related" list; only some ship a graph.

**For HyperMe, in order of cost:**

1. **A chip on the task.** "Call my sister" shows a chip with her name on the done card and in
   Today. A click filters the list to that person; one key on the done card removes a wrong chip.
   By voice: "Hyper, what do I have for Acme?". This needs entities and resolution, no card.
2. **The card, in a side panel of Home.** Name, relation and company on one line; open tasks;
   facts; meetings (from 0.4); related people. Everything on it comes from what the user already
   did. Empty sections are hidden. Rename, add alias, merge and unlink are there from the first
   version, because duplicates are certain. "Open in Obsidian" covers editing at length.
3. **A People and Companies list**, grouped the two-level way.
4. **The graph.** First by opening the folder in Obsidian, which costs nothing. An in-app graph
   only if the owner still wants it after using the card; a "related" list does the same job.

In typed places (Chat, the task editor) `@` picks an entity. A chip is only ever a person, a
company or a context the user has, never any noun.

## 8. Hooks for now (0.2 to 0.4)

Checked against master at `c8dddee`. Nothing here adds a feature.

| # | Do, or avoid | Why | Where |
| --- | --- | --- | --- |
| 1 | **Keep the task title in the user's words.** Do not let the commands model rewrite or drop a name | Later, people are linked to old tasks by finding their names in titles. The tool already says "The task, in the user's words"; keep that through prompt changes | `crates/hyperme-core/src/commands/tools.rs:164` |
| 2 | **Avoid a free-text "person", "tag" or "context" column on tasks** in 0.2 to 0.4 | A name stored as text has to be migrated and deduplicated later. When contexts reach tasks, the link is a join table by entity id. The task table needs no change today | `crates/hyperme-platform/src/task_store.rs:30` |
| 3 | **When attendees or recipients are first stored (0.3 mail, 0.4 meetings), store the address and the display name as given, as separate values** | The mail address is the most reliable identity for matching a person later; the tools that build people automatically start from calendar attendees or mail (Granola, Attio, Reflect). Today `events` has no attendees and `mail_meta.sender` is one text field, which is fine until something needs to match on it | `task_store.rs:88`, `task_store.rs:103`, `crates/hyperme-core/src/sync.rs:462` |
| 4 | **One way to fold text for matching.** New matching code reuses `dictionary::key` | The name resolver must compare names exactly as the dictionary does, or "José" matches in one place and not the other. The day keywords already reuse it | `crates/hyperme-core/src/dictionary.rs:144`, `commands/day.rs` |
| 5 | **Build the "which one?" card (spec 27, R-24) over a list of labelled choices, not over tasks** | R-24 already names "two contacts" beside "two open tasks". The same card will ask "which Alex?" | `specs/27-voice-commands/spec.md:147` (R-24; the card itself is not built on master yet) |
| 6 | **In 0.3, resolve a recipient name behind one small function** (said words in, candidates out) | "Send the offer to Acme" is the first place a name must become an address. It will ask the mail connector then and the people index later; one seam avoids rewriting the draft flow | The 0.3 email spec, when written |
| 7 | **Avoid a people table, a contacts import or a Contacts permission before the memory spec** | Each would fix the shape of people before the owner's interview, and Contacts access on the Mac is all or nothing | — |

| 8 | **When a table first links tasks to anything by id, delete its rows with the task** (as `task_block` does) | A task id can be reused: the id is a plain SQLite key and ⌘Z deletes the row. A link left behind would attach to the next task that gets the id | `task_store.rs:31`, `task_store.rs:48` |

Hooks 3 and 6 are filed for 0.3 as issue
[#353](https://github.com/AndresHG/HyperMe/issues/353).

Already fine, no action: Chat's `day_context` sends titles and times only, never attendees
(`chat.rs:354`). One limit to know: History and Chat are pruned by age and size, so linking people
to old items later can rely on task titles only, which is why hook 1 matters.

## 9. Questions for the owner

Asked and answered on 29 November 2026; the decisions are in 9.1. Each question had a
recommendation. E-10 to E-12 were added that day after the owner read the summary.

| ID | Question | Options | Recommended |
| --- | --- | --- | --- |
| E-1 | What kinds of thing does Hyper know? | (a) People, companies, and "contexts" for everything else; (b) also places and events; (c) any kind you define | (a) |
| E-2 | A person can be in two groups (family and work). Today's decision files each context under one group's folder. Change it? | (a) Yes: folders by kind (people, companies, contexts), groups as a label, a person can show under two groups; (b) keep one group per person | (a) |
| E-3 | When Hyper hears a name it knows, may it link the task without asking? | (a) Yes when only one person fits, or one is clearly the usual one, shown as a chip you can remove; ask only on a real tie; (b) always ask; (c) never link by itself | (a) |
| E-4 | How does Hyper learn a new person? | (a) Only when you say so or approve a proposal in the list; (b) also create people silently from meetings and mail, as Granola does | (a) |
| E-5 | May Hyper read your Mac's Contacts? macOS gives all of them or none | (a) No, not at first: calendar attendees and what you say are enough; (b) yes, to look a name up when you say one it does not know; (c) import them all | (a) |
| E-6 | What comes first when this is built? | (a) The chip on tasks and "what do I have for X?"; (b) the full card; (c) the graph view | (a), then (b) |
| E-7 | Should dictation use people too (spell a known name right), or only commands? | (a) Names of approved people go to the dictionary, so dictation spells them right; linking stays in commands; (b) commands only | (a) |
| E-8 | Facts about other people: may other tools read them through HyperMe's MCP server? | (a) Off by default, a switch per kind of data; (b) on, like the rest of memory | (a) |
| E-9 | The graph view | (a) Open the folder in Obsidian for now; decide on an in-app graph after using the card; (b) build an in-app graph with the card | (a) |
| E-10 | When a name has several candidates, the small Commands model can rank them inside the call a command already makes (5.3). May it? | (a) Yes, and the card always shows the options with its pick first; (b) yes, and a confident pick links without the card, shown as a chip; (c) no model: list them by use | (a), relaxed to (b) once it proves right. Sending the candidates' names and one line each to your model provider is part of the yes |
| E-11 | The tidy-up pass (6.1): what may it change without asking? | (a) Nothing: everything is a proposal; (b) format-only fixes apply, the rest is proposed; (c) it applies what it is sure of | (b) |
| E-12 | The tidy-up pass: how often, and who runs it? | (a) Weekly and on a button, with your model key; (b) daily; (c) handed to Claude Code on your login, when that hand-off exists, so it uses your plan | (a) first, (c) when the hand-off exists |

### 9.1 Decided by the owner, 29 November 2026

| ID | Decision |
| --- | --- |
| E-1 | People, companies and contexts. Events are not a fourth kind: a calendar event or meeting is its own record, linked to its people and companies, so a card lists its meetings. An event that deserves a page (a conference, a trip, a recurring meeting) becomes a context |
| E-2 | Groups become labels; files are kept by kind; a person can be in two groups. This amends N-3 ("groups are folders") |
| E-3 | A known name links without asking when one person fits or one is clearly the usual one, shown as a chip that one key removes; ask only on a real tie |
| E-4 | A new person or company only with the user's yes: said by the user, or approved from a proposal. Nothing is created silently |
| E-5 | No Contacts access at first. Later, to consider when the card is built: a photo on the card, more likely from Google (already signed in; it needs one more permission) than from the Mac's Contacts |
| E-6 | The chip on tasks first, then the card |
| E-7 | Names of approved people and companies go to the dictionary, so dictation spells them right; linking happens only in commands |
| E-8 | Facts about other people are not exposed through the MCP server by default; a switch per kind of data |
| E-9 | The graph view through Obsidian first; an in-app graph is decided after the cards have been used |
| E-10 | The Commands model may rank candidates inside the call a command already makes, seeing each candidate's name and one line. The card always shows the options with its pick first. To relax later, if it proves right |
| E-11 | The tidy-up pass may apply format-only fixes; everything else is a proposal |
| E-12 | The tidy-up pass runs only on a button, not on a schedule. Running it through Claude Code on the user's login stays an option for when that hand-off exists |

Where sections 1 to 8 and 10 say "recommended" or "proposes", read them with these decisions.
One differs from the recommendation: E-12 (a button only; no weekly run), so in section 10 the
tidy-up pass has no schedule step.

## 10. Order of work, when memory is scheduled

After 1.0, with the memory spec ([PRD](../PRD.md) Q-16). Each step is useful alone.

1. Entity files, ids and types in the memory folder; the index; "Hyper, X is my sister" and
   "remember that X works at Acme"; the resolver and its outcomes.
2. Links from tasks, the chip, the filter, "what do I have for X?"; names into the dictionary.
3. The card and the People and Companies list; rename, alias, merge, unlink.
4. Proposals from use; attendee matching for meetings; the Commands model ranking candidates
   (5.3).
5. The tidy-up pass (6.1), on a button (E-12).
6. Evaluate again, as N-5 already says: embeddings for fuzzy recall, and a model that proposes
   (never writes) entities and facts.

## 11. Not checked

- No product was installed or used; everything is from documentation, changelogs, papers and
  posts. Granola's use of mail domains for companies, Mesh's field-level model, and merge in
  Notion, Reflect and Attio were not found in their docs.
- Seen only as search results: Dex's merge limits, forum complaints about Siri relationships,
  Gemini's personal context, Alexa's relationships, Superhuman's contact pane (its page refused
  the fetch), Monica's default relationship types, the Apple acquisition of Kuzu.
- Whether Google's contacts permission needs Google's app review: unverified.
- Phonetic matching for Spanish names: no source found; not proposed.
- A Spanish nickname list with a usable licence: not found (one university dataset refused the
  fetch).
- No controlled comparison of fixed against open type systems, and no neutral benchmark of a
  graph against files and search, was found. No usability study of graph views was found.
- Fireflies, Fathom, Day.ai, Affinity, HubSpot, Salesforce, Heptabase, Shortwave, Missive, the
  Haystack retrospective and the NEPOMUK contact ontology were not checked.
- Notion's hover previews, Tana's agent matching and Capacities' inline creation: unverified.

## 12. Sources

Opened 29 November 2026; the date shown on the page is given where there was one.

**Note tools.** Obsidian: [Bases](https://obsidian.md/help/bases),
[properties](https://obsidian.md/help/properties), [aliases](https://obsidian.md/help/aliases),
[backlinks](https://obsidian.md/help/plugins/backlinks),
[graph](https://obsidian.md/help/plugins/graph),
[1.9.10 changelog](https://obsidian.md/changelog/2025-08-18-desktop-v1.9.10) (18 August 2025),
[link types request](https://forum.obsidian.md/t/add-support-for-link-types-link-info-link-metadata/6994)
(3 July 2020),
[alias duplicates](https://forum.obsidian.md/t/handling-of-duplicate-results-in-unlinked-mentions-due-to-aliases/15379).
Tana: [supertags](https://outliner.tana.inc/learn/features/supertags),
[fields](https://outliner.tana.inc/learn/features/fields),
[meeting agent](https://outliner.tana.inc/learn/features/meeting-agent),
[nodes and references](https://outliner.tana.inc/docs/nodes-and-references),
[forum thread](https://www.outlinersoftware.com/topics/viewt/12697) (August 2026).
Capacities: [object types](https://docs.capacities.io/reference/object-types),
[person](https://docs.capacities.io/reference/object-types/person),
[properties](https://docs.capacities.io/reference/object-properties),
[backlinks](https://docs.capacities.io/reference/backlinks),
[unlinked mentions](https://docs.capacities.io/reference/unlinked-mentions),
[graph](https://docs.capacities.io/reference/graph-view).
Logseq: [releases](https://github.com/logseq/logseq/releases),
[DB version](https://github.com/logseq/docs/blob/master/db-version.md).
Notion: [relations and rollups](https://www.notion.com/help/relations-and-rollups),
[autofill](https://www.notion.com/help/autofill),
[mentions](https://www.notion.com/help/comments-mentions-and-reminders),
[views](https://www.notion.com/help/views-filters-and-sorts).
Reflect: [calendar and contacts](https://reflect.academy/calendar-and-contacts),
[backlinks and tags](https://reflect.academy/using-backlinks-and-tags).
Mem: [site banner](https://get.mem.ai/),
[2.0 transition guide](https://get.mem.ai/blog/mem-2-dot-0-transition-guide) (17 February 2025).

**CRMs and contacts.** Monica: [repository](https://github.com/monicahq/monica),
[modelling relationships](https://monicahq.com/en/blog/modeling-relationships/),
[rebuilding](https://monicahq.com/en/blog/we-are-rebuilding-monica) (30 August 2026),
[v6 preview](https://github.com/monicahq/monica/releases/tag/v6.0.0-preview.1) (24 November 2026).
Mesh: [rename](https://me.sh/stories/mesh) (26 March 2026),
[duplicates](https://library.me.sh/hc/en-us/articles/35206818424475) (19 November 2026),
[contact page](https://library.me.sh/hc/en-us/articles/6821293867675),
[Automattic](https://automattic.com/2025/06/12/automattic-welcomes-clay) (12 June 2025).
folk: [data model](https://help.folk.app/en/articles/9790806-folk-data-model),
[duplicates](https://help.folk.app/en/articles/5007403-manage-duplicates),
[profile](https://help.folk.app/en/articles/5007276-contact-profile).
Dex: [merge API](https://getdex.com/docs/api-reference/reference/v2/contacts/merge-duplicate-contacts).
Attio: [syncing people and companies](https://attio.com/help/reference/attio-101/syncing-people-and-companies.md),
[tasks](https://attio.com/help/reference/productivity-collaborating/tasks.md),
[timeline](https://attio.com/changelog/2026/new-activity-timeline).
Linear: [customers](https://linear.app/docs/customer-requests),
[triage intelligence](https://linear.app/docs/triage-intelligence).
Others: [Todoist quick add](https://www.todoist.com/help/articles/use-task-quick-add-in-todoist-va4Lhpzz),
[Things tags](https://culturedcode.com/things/support/articles/2803581/),
[Apple Reminders](https://support.apple.com/102484) (9 October 2026),
[Google smart chips](https://support.google.com/docs/answer/10710316),
[Microsoft 365 profile cards](https://support.microsoft.com/en-us/office/profile-cards-in-microsoft-365-e80f931f-5fc4-4a59-ba6e-c1e35a85b501),
[Slack profiles](https://slack.com/blog/news/profile-updates-hybrid-work-teams),
[Google Contacts merge](https://support.google.com/contacts/answer/7078226),
[Apple Contacts on Mac](https://support.apple.com/guide/contacts/add-people-and-companies-adrbk1080/mac).

**Standards.** [vCard, RFC 6350](https://www.rfc-editor.org/rfc/rfc6350.html),
[JSContact, RFC 9553](https://www.rfc-editor.org/rfc/rfc9553.html),
[schema.org Person](https://schema.org/Person), [Organization](https://schema.org/Organization),
[Role](https://schema.org/Role), [FOAF](http://xmlns.com/foaf/spec/),
[Relationship vocabulary](https://vocab.org/relationship/),
[W3C ORG](https://www.w3.org/TR/vocab-org/), [PROV-O](https://www.w3.org/TR/prov-o/),
[PIMO](https://oscaf.sourceforge.net/pimo.html),
Wikidata [qualifiers](https://www.wikidata.org/wiki/Help:Qualifiers),
[ranking](https://www.wikidata.org/wiki/Help:Ranking),
[aliases](https://www.wikidata.org/wiki/Help:Aliases).
Apple: [CNContact](https://developer.apple.com/documentation/contacts/cncontact),
[CNContactRelation](https://developer.apple.com/documentation/contacts/cncontactrelation),
[limited access](https://developer.apple.com/documentation/contacts/cnauthorizationstatus/limited),
[accessing the contact store](https://developer.apple.com/documentation/contacts/accessing-the-contact-store).
Google: [People API](https://developers.google.com/people/api/rest/v1/people),
[other contacts](https://developers.google.com/people/api/rest/v1/otherContacts/list),
[Calendar events](https://developers.google.com/calendar/api/v3/reference/events).

**Assistants and meetings.** Granola: [people and companies](https://docs.granola.ai/help-center/people-and-companies.md),
[launch post](https://www.granola.ai/blog/three-new-features-customer-relationships).
Limitless: [Meta acquisition](https://www.techcrunch.com/2025/12/05/meta-acquires-ai-device-startup-limitless/)
(5 December 2025),
[saved voices](https://help.limitless.ai/en/articles/11501491-troubleshoot-improve-transcripts-summaries-saved-voices).
Omi: [ADR-0008](https://github.com/BasedHardware/omi/blob/main/backend/docs/adr/0008-recurring-batch-voices.md),
[storing conversations](https://docs.omi.me/doc/developer/backend/StoringConversations).
Wispr Flow: [changelog](https://wisprflow.ai/whats-new),
[dictionary](https://docs.wisprflow.ai/articles/4052411709-teach-flow-your-words-with-the-dictionary),
[privacy policy](https://wisprflow.ai/privacy-policy).
Apple: [tell Siri about yourself](https://support.apple.com/guide/iphone/tell-siri-about-yourself-iphfaf30bdbd/15.0/ios),
[resolving the parameters of an intent](https://developer.apple.com/documentation/sirikit/resolving-the-parameters-of-an-intent),
[INPersonResolutionResult](https://developer.apple.com/documentation/intents/inpersonresolutionresult),
[TidBITS on relationships](https://tidbits.com/2018/07/31/socializing-siri-add-relationships-teach-pronunciations-and-more/).
Google: [your people](https://support.google.com/websearch/answer/4584610?hl=en).
Memory screens: [ChatGPT memory FAQ](https://help.openai.com/en/articles/8590148-memory-faq),
[Claude memory](https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context.md),
[what users want from memory](https://arxiv.org/html/2508.07664v1) (18 interviews, August 2025).

**AI memory graphs.** [Graphiti](https://github.com/getzep/graphiti),
[issue 1516](https://github.com/getzep/graphiti/issues/1516) (28 May 2026),
[Zep paper](https://arxiv.org/abs/2501.13956),
[how graph creation works](https://help.getzep.com/how-graph-creation-works),
[Zep on Mem0's benchmark](https://www.getzep.com/blog/lies-damn-lies-statistics-is-mem0-really-sota-in-agent-memory/)
(6 May 2025), [the dispute](https://github.com/getzep/zep-papers/issues/5).
[Mem0](https://github.com/mem0ai/mem0), [paper](https://arxiv.org/abs/2504.19413),
[version 3 migration](https://docs.mem0.ai/migration/oss-v2-to-v3).
Letta: [benchmark post](https://www.letta.com/blog/benchmarking-ai-agent-memory) (12 August 2025),
[memory as files](https://docs.letta.com/letta-code/memfs).
[Cognee](https://github.com/topoteretes/cognee),
[ontologies](https://docs.cognee.ai/core-concepts/further-concepts/ontologies).
[GraphRAG](https://github.com/microsoft/graphrag),
[LazyGraphRAG](https://www.microsoft.com/en-us/research/blog/lazygraphrag-setting-a-new-standard-for-quality-and-cost/).
[LightRAG](https://github.com/HKUDS/LightRAG).
[MCP memory server](https://github.com/modelcontextprotocol/servers/tree/main/src/memory).
[Kuzu archived](https://github.com/kuzudb/kuzu),
[The Register](https://www.theregister.com/2025/10/14/kuzudb_abandoned/) (14 October 2025).
[LoCoMo audit](https://dev.to/penfieldlabs/we-audited-locomo-64-of-the-answer-key-is-wrong-and-the-judge-accepts-up-to-63-of-intentionally-33lg)
(a vendor's), [LongMemEval](https://arxiv.org/abs/2410.10813).

**Research.** [Balog and Kenter 2019](https://storage.googleapis.com/gweb-research2023-media/pubtools/6358.pdf),
[PKG survey](https://arxiv.org/abs/2304.09572), [PKG API](https://arxiv.org/abs/2402.07540),
[conversational entity linking](https://arxiv.org/abs/2206.07836),
[KDE and the Semantic Desktop](https://vhanda.in/blog/2015/03/kde-and-the-semantic-desktop)
(13 March 2015), [DFKI study](https://arxiv.org/html/1805.02181),
[NEPOMUK](https://en.wikipedia.org/wiki/NEPOMUK_(software)),
[Ontology is Overrated](https://shirky.com/writings/ontology_overrated.html),
[SQLite recursive queries](https://sqlite.org/lang_with.html),
[simple-graph](https://github.com/dpapathanasiou/simple-graph),
[Fowler on bitemporal history](https://martinfowler.com/articles/bitemporal-history.html),
[entity matching with LLMs](https://arxiv.org/abs/2310.11244),
[Neo4j on resolution](https://neo4j.com/labs/agent-memory/explanation/resolution-deduplication/),
[English nicknames, Apache-2.0](https://github.com/carltonnorthern/nicknames),
[Basic Memory format](https://docs.basicmemory.com/concepts/knowledge-format) and
[repository, AGPL-3.0](https://github.com/basicmachines-co/basic-memory),
[RDF 1.2, still a draft](https://www.w3.org/TR/rdf12-concepts/).

**Use and abandonment.** [Graph view thread](https://forum.obsidian.md/t/whats-the-point-of-the-graph-view-how-are-you-using-it/71316),
[in defence of the graph view](https://www.eleanorkonik.com/its-not-just-a-pretty-gimmick-in-defense-of-obsidians-graph-view)
(10 September 2021),
[a personal CRM diary](https://ellemorrill.substack.com/p/prototyping-a-personal-crm-lessons-learned-so-far),
[a maker's account](https://www.producthunt.com/p/vellaci/vellaci),
[an abandoned AI-built CRM](https://thepaperlessagent.com/blog/i-used-claude-to-build-a-personalized-crm-then-i-tried-using-it)
(28 August 2026),
[Wikipedia on linking](https://en.wikipedia.org/wiki/Wikipedia:Manual_of_Style/Linking).
