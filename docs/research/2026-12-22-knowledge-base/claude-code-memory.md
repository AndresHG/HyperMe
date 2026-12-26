# How Claude Code manages memory, and what a voice assistant should take from it

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

Research date: 22 December 2026. Current Claude Code version in the public changelog: 2.1.355.

**How to read the marks**

- **SOURCED**: read today on the linked page.
- **SOURCED (user report)**: a public GitHub issue or comment. The report exists; its numbers are one user's own and no one independent has checked them.
- **LOCAL**: measured earlier in this project; file named.
- **UNVERIFIED**: secondary source, or not confirmed.
- **INFERENCE**: my reasoning, not something a source says.

Memory systems such as Mem0 and Graphiti are in [systems-and-papers.md](systems-and-papers.md).

---

## 1. The answer in short

**Copy the shape, differ on who does the work.** (INFERENCE, argued in sections 6 to 8)

- Copy: plain Markdown the user can edit, one subject per file, a small always-present core with a hard limit, a date on every note, memory treated as information and not as orders.
- Differ: Claude Code lets the model choose which file to open and lets the model rewrite the files. A voice assistant with about one second, hundreds of people and thousands of facts needs **code** to find the person and gather the facts before the single call, and **code** to write the files, with ids, end dates, an origin and an undo log.
- Keep the Claude Code way (the model opens files over several turns) as the **slow lane**: Chat follow-ups and the agent version, where the user accepts waiting.

The nearest precedent is OpenClaw, which started from the same Markdown pattern and now runs two lanes: a default lane with no model call, and a slower search agent only when the first finds nothing strong (section 4).

---

## 2. What Claude Code does

### 2.1 Two kinds of memory

| | CLAUDE.md files | Auto memory |
|---|---|---|
| Who writes | The user | Claude |
| Holds | Instructions and rules | Learnings, preferences, corrections, project context |
| Scope | Project, user or organisation | One git repository, shared by its worktrees |
| Loaded | Every session | First 200 lines or 25 KB of `MEMORY.md` |

SOURCED: https://code.claude.com/docs/en/memory. Both are "context", not enforced configuration; to block an action you need a hook. SOURCED, same page.

### 2.2 CLAUDE.md: levels, order, imports, rules

All SOURCED from https://code.claude.com/docs/en/memory:

- **Load order, broad to specific**: managed policy, user (`~/.claude/CLAUDE.md`), project (`./CLAUDE.md` or `./.claude/CLAUDE.md`), local (`CLAUDE.local.md`). Files are joined together, not overridden. The closest to the working folder is read last.
- **Parent folders load at start; subfolders load on demand**, when Claude reads, writes or edits a file there.
- **Imports**: `@path/to/file`, relative to the importing file, up to four hops deep. Imports tidy a long file but save no context: they load with it.
- **Path-scoped rules**: `.claude/rules/*.md` with a `paths:` glob load only when Claude touches a matching file. Without `paths:` they load at start.
- **Size advice**: under 200 lines per file. "Longer files consume more context and reduce adherence."
- **Contradictions**: if two instructions conflict, "Claude may pick one arbitrarily."
- `AGENTS.md` can be read in place of, or with, CLAUDE.md (v2.1.277 and later).

### 2.3 Auto memory

All SOURCED from https://code.claude.com/docs/en/memory unless another link is given.

- **Where**: `~/.claude/projects/<project>/memory/`, one folder per git repository. `autoMemoryDirectory` moves it.
- **Layout**: `MEMORY.md` is the index, one line per memory. Each memory is its own topic file with frontmatter. Four types: `user`, `feedback`, `project`, `reference`.
- **Loaded at start**: the first **200 lines or 25 KB** of `MEMORY.md`, whichever comes first. Topic files are not loaded; Claude reads them on demand with its ordinary file tools.
- **Who decides to write**: Claude, when it judges that the note "would be useful in a future conversation". It skips what the code or CLAUDE.md already says. The user can also say "remember that ...".
- **Dates**: a `modified` timestamp is written in the frontmatter, so user and model can see how old a note is.
- **How the user sees it**: "Saved 2 memories" and "Recalled 2 memories" messages; `/memory` opens and edits the files or turns the feature off.
- **On by default** in local sessions.
- **When the index is too big**: the write succeeds, and Claude gets an error telling it to rewrite the index. The text says entries past the limit are "already invisible to readers" and asks for under 140 lines. SOURCED: https://code.claude.com/docs/en/errors#memory-index-is-over-its-read-limit

How it has changed (SOURCED: https://code.claude.com/docs/en/changelog):

| Version | Change | What it suggests (INFERENCE) |
|---|---|---|
| 2.1.32 | Claude records and recalls memories as it works | |
| 2.1.75 | Last-modified dates on memory files | Stale notes were misleading the model |
| 2.1.83 | Index cut at 25 KB as well as 200 lines | Long lines were getting round the line limit |
| 2.1.210 | Error instead of silent cutting | Lost entries were going unnoticed |
| 2.1.284 | Text in memory that imitates Claude Code's own markup is neutralised | Memory is a route for injected instructions |
| 2.1.347 | Fixed Claude overwriting memories it had not read, or lines another session added | Whole-file writes by a model lose data |
| 2.1.348 | `MEMORY.md` no longer presented as instructions to follow exactly | Memory is information, not orders |
| 2.1.354 | Start-up warning to the **user** when the index is over the limit | |

**There also seems to be a separate recall step and a separate extraction step.** The changelog speaks of "memory recall" failing on gateways that reject structured outputs (2.1.288), of recall depending on a default Sonnet model (an entry for Claude Tag, the Slack product), and of "memory extraction" as its own job (2.1.273, 2.1.323). SOURCED: changelog. That a second, smaller model picks files is my INFERENCE; the memory page describes only on-demand reading. I did not use leaked source code.

### 2.4 Background tidying ("dream")

- **Claude Code**: a setting called `autoDreamEnabled` exists according to users, gated by a server flag, so for many accounts it does nothing. SOURCED (user report): https://github.com/anthropics/claude-code/issues/112310. The twelve documentation pages I searched, changelog included, never mention "dream", so for Claude Code treat it as **UNVERIFIED and not a documented feature**.
- One user says it deleted 23 memory files in a day, with no log and no question. SOURCED (user report): https://github.com/anthropics/claude-code/issues/47959
- **Claude Managed Agents** (the hosted API product) documents it officially as a research preview. Reason given: incremental writes pile up "duplicates, contradictions, and stale entries". A dream reads the store and 1 to 100 past sessions and writes a **new** store. "The input store is never modified", so the result can be reviewed and thrown away. SOURCED: https://platform.claude.com/docs/en/managed-agents/dreams

### 2.5 Skills, subagents, compaction

- **Skills (progressive disclosure)**. Level 1: name and description of every skill, always loaded. Level 2: the body, when the skill is used. Level 3: linked files, only as needed. SOURCED: https://www.anthropic.com/engineering/equipping-agents-for-the-real-world-with-agent-skills
  - The listing has a budget of 1% of the context window, each description is cut at 1,536 characters, and `SKILL.md` should stay under 500 lines. When the list overflows, the descriptions of the least-used skills go first. SOURCED: https://code.claude.com/docs/en/skills
- **Subagent memory**: a `memory:` field gives a subagent its own folder at user, project or local scope, with the same 200 lines or 25 KB rule. SOURCED: https://code.claude.com/docs/en/sub-agents#enable-persistent-memory
- **Compaction** summarises a long conversation. The project CLAUDE.md and auto memory are re-read from disk afterwards; path-scoped rules and nested files return only when triggered again. SOURCED: https://code.claude.com/docs/en/context-window. So what must survive has to live in a file, not in the chat.

### 2.6 Searching with grep instead of a vector index

Boris Cherny, who leads Claude Code, on the Latent Space podcast (2025). SOURCED: https://www.latent.space/p/claude-code

- Very early versions used retrieval over an index with off-the-shelf Voyage embeddings, "and that worked pretty well".
- Letting the model search with glob and grep, for as many rounds as it needs, "outperformed everything. By a lot."
- The evidence: "This was just vibes, so internal vibes. There's some internal benchmarks also, but mostly vibes."
- Other reasons: an index drifts out of sync with the code, and it must live somewhere, which is a security risk.
- The price: "at the cost of latency and tokens".

Anthropic's later statements:

- An index of a busy codebase returns renamed or deleted things "with no indication that either is out of date". The trade-off: agentic search "works best when Claude has enough starting context to know where to look". SOURCED: https://claude.com/blog/how-claude-code-works-in-large-codebases-best-practices-and-where-to-start
- "Runtime exploration is slower than retrieving pre-computed data." Claude Code is itself a **hybrid**: CLAUDE.md up front, the rest on demand. The hybrid "might be better suited for contexts with less dynamic content, such as legal or finance work". SOURCED: https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents
- Under 200,000 tokens, you can put the whole knowledge base in the prompt. For larger ones, exact-word search (BM25) catches names and codes that embeddings miss. SOURCED: https://www.anthropic.com/engineering/contextual-retrieval

**Counter-evidence.** Cursor reports 12.5% higher accuracy on average (6.5% to 23.5% by model) when semantic search is added to grep, and says the combination is best. It is a vendor measuring its own feature. SOURCED: https://cursor.com/blog/semsearch

### 2.7 The API's memory tool

- Claude asks for file operations under `/memories` (`view`, `create`, `str_replace`, `insert`, `delete`, `rename`); the application runs them on storage it controls. SOURCED: https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool
- The API adds this to the prompt: "ALWAYS VIEW YOUR MEMORY DIRECTORY BEFORE DOING ANYTHING ELSE." SOURCED, same page. So every task starts with at least one extra round trip (INFERENCE).
- The application must cap file sizes, expire old files, strip sensitive data and block path tricks. SOURCED, same page.
- Anthropic's own test: memory tool plus context editing improved an internal agentic search set by 39%; context editing alone by 29%. SOURCED: https://claude.com/blog/context-management. These were long multi-step tasks, not quick questions, so the numbers do not transfer (INFERENCE).
- **The hosted version adds what the files lack**: every change makes an immutable version with audit and rollback; an update can require that the file has not changed since it was read; stores can be read-only; at most 10,000 memories of 100 kB each; advice to use "many small focused files". It warns that a prompt injection can write memory that later sessions trust. SOURCED: https://platform.claude.com/docs/en/managed-agents/memory

---

## 3. The mechanism, step by step

**Write path**

1. Claude works and notices a correction, a preference or a decision, or the user says "remember".
2. It judges whether the note is worth keeping.
3. It writes or edits one topic file; the timestamp is added.
4. It adds or edits one line in `MEMORY.md`.
5. The program measures the index and complains if it is near or over the limit.

**Read path**

1. Session start: the instruction files and the start of `MEMORY.md` go into the context.
2. A request arrives. Claude sees the one-line entries.
3. If a line looks relevant, it opens that file, a tool call and so another model turn.
4. If the file points elsewhere, it opens that too, or greps the folder.
5. It answers or acts.

**Upkeep**

- During work: Claude merges and trims when told the index is full.
- By the user: `/memory`, any editor, deleting files.
- `/doctor prompt-audit` can also check saved memories (changelog).
- In the background: nothing documented for Claude Code (section 2.4).

---

## 4. The same idea elsewhere

| Product | What is always loaded | How the rest is found | Who writes, and when | Safety |
|---|---|---|---|---|
| **Claude Code** | CLAUDE.md, index up to 200 lines or 25 KB | Model opens files | Model, during work | User edits files |
| **Codex** [1] | AGENTS.md, joined from root down, 32 KiB in total by default | Local memory files: summaries plus supporting evidence | **Background**, after a chat has gone idle; separate extraction and consolidation models | Off by default; redacts secrets; can skip chats that used web or MCP; "treat these files as generated state" |
| **Gemini CLI** [2] | GEMINI.md hierarchy | Just-in-time context files | Agent on request; experimental Auto Memory after 3 idle hours | Auto Memory writes **patches to an inbox**; nothing applies without approval |
| **GitHub Copilot** [3] | Selected memories | Service picks; upvoted ones more likely | Agent, automatically | Facts carry **citations**, checked before use; expire after 90 days without reinforcement |
| **Cursor** [4] | "Always apply" rules | By description, by file glob, by hand | The user | Automatic Memories **removed** from 2.1.x; staff said to export them to rules |
| **Windsurf** [5] | Always-on rules | Retrieved "when it believes that they are relevant" | Cascade, automatically or on request | Editable in settings; per workspace |
| **Letta** [6] | Files at the memory root, every turn | Folder indexes as signposts, then file tools; no vector index by default, search is an add-on | Agent, plus background "dreaming" | **Every edit is a git commit** |
| **OpenClaw** [7] | `MEMORY.md`, and `USER.md` (4,000 characters) | Two lanes, below | Agent during work, and a silent save before compaction | Origin stored where the model cannot write it |

Sources, all SOURCED:
[1] https://developers.openai.com/codex/memories and https://developers.openai.com/codex/guides/agents-md
[2] https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/auto-memory.md and https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/gemini-md.md
[3] https://docs.github.com/en/copilot/concepts/agents/copilot-memory
[4] https://cursor.com/docs/rules and https://forum.cursor.com/t/are-my-memories-gone/144057/3 (other staff replies on the forum are reported to say only the settings page went; UNVERIFIED)
[5] https://docs.windsurf.com/plugins/cascade/memories
[6] https://docs.letta.com/concepts/memfs and https://docs.letta.com/configuration/memory
[7] https://docs.openclaw.ai/concepts/memory, https://docs.openclaw.ai/concepts/memory-architecture, https://docs.openclaw.ai/concepts/user-model

**OpenClaw is the closest case**: a personal assistant, Markdown files, SQLite index. SOURCED [7]:

- **Lane 1, no model call**: loads the core files; ranks search by words, meaning, recency (30-day half-life) and importance; injects at most three core entries whose trigger phrases match the message.
- **Lane 2, a search agent**: by default only when the message asks about the past **and** lane 1 found nothing strong. Suggested time limits start at 3 to 5 seconds and reach 15 or more. SOURCED: https://docs.openclaw.ai/concepts/active-memory/tuning
- Automatic project recall has a **one-second budget**; if it runs out, the turn goes on without it.
- Each entry has an origin (owner, agent, untrusted, system) and a key so that newer facts replace older ones.
- It **removed Dreaming** after stable version 2026.12.15. The page gives no reason. SOURCED: https://docs.openclaw.ai/concepts/memory

**Copilot's result**: with memory, its coding agent's pull requests were merged 90% of the time against 83% without. GitHub chose to check facts when used rather than tidy them offline. Vendor's own A/B test. SOURCED: https://github.blog/ai-and-ml/github-copilot/building-an-agentic-memory-system-for-github-copilot/

**What the field agrees on** (INFERENCE from the table): plain files, a small capped core, detail on demand. **Where it splits**: whether the model may change memory unsupervised. Gemini, Letta, Copilot and Anthropic's hosted store each added a guard: approval, git, citations, versions.

---

## 5. Why it works well for coding, and where it breaks

### 5.1 What makes it work (INFERENCE, resting on section 2)

1. **The index is small and always there.** The model knows what it could look up. Nothing else has to guess.
2. **The reader understands the request.** A model choosing from one-line descriptions handles paraphrase that word search would miss.
3. **Many turns are allowed.** A wrong file costs one more turn in a task that already takes minutes.
4. **The code is the truth.** Memory holds only what the code cannot say, so it stays small, and a wrong note is often exposed by the files themselves.
5. **One user, one project, few subjects.** Tens of notes, not thousands.
6. **Plain text.** The user can read, fix, copy and delete it. No format to migrate, no service to run.
7. **A strong model does the filing.**

Points 2, 3, 4, 5 and 7 are properties of the **setting**, not of the file format. That is the key to the next section.

### 5.2 Known limits

| Limit | Evidence |
|---|---|
| **Index growth** | One project with 1,200+ memory files had its index stuck at the limit for weeks, so each new note meant trimming in the middle of a task. SOURCED (user report): https://github.com/anthropics/claude-code/issues/83114. Others hit it at 146 and 357 files: https://github.com/anthropics/claude-code/issues/79217 |
| **Missed recall** | A user with 449 notes ranks "the index was in context; the agent acted without reading the entry" as the most harmful failure. SOURCED (user report): https://github.com/anthropics/claude-code/issues/117538 |
| **The one-line summary is not enough** | A saved rule was followed in 72% of replies (279/385) with only its index line in context, 95% (41/43) with the full text. SOURCED (user report): https://github.com/anthropics/claude-code/issues/105867 |
| **Two languages** | In 3 of 19 misses the right note shared **no words** with the request (English notes, Chinese requests). SOURCED (user report): issue 117538 |
| **Stale notes** | 50 of 428 notes described an environment gone two weeks earlier (117538). A three-month-old index described a project that no longer existed in that form. SOURCED (user report): https://github.com/anthropics/claude-code/issues/85075 |
| **Contradictions** | No documented way to mark a note as replaced (117538). In another assistant's store, 1 of 10,308 notes was marked as replaced, and a rule reversed in September was still recalled in December (comment there). Docs on instructions: Claude "may pick one arbitrarily" |
| **Errors that feed themselves** | One session saves a partial summary; the next trusts it. SOURCED (user report): https://github.com/anthropics/claude-code/issues/23769 |
| **Lost writes** | An index of about 130 lines reduced to one by a full rewrite. SOURCED (user report): https://github.com/anthropics/claude-code/issues/112411. Version 2.1.347 fixed a problem of this kind (changelog) |
| **No identity** | A memory is a file name plus text. The docs describe no ids, aliases or links between notes. SOURCED by absence: memory page. "Alex" in three notes may be three people (INFERENCE) |
| **Token and time cost** | The index is sent in every session, and each file opened is another turn. Cherny: "at the cost of latency and tokens" (2.6) |
| **No memory history** | The memory page describes none. `/rewind` can undo Claude's file edits in a session, but is "not a replacement for version control", and its snapshots are deleted after about 30 days. SOURCED: https://code.claude.com/docs/en/checkpointing. Whether it covers memory files is UNVERIFIED |
| **Hard for a user to evaluate** | A home-made retrieval fix seemed 25% better; a blind test on 40 questions found nothing recovered and one regression (117538) |

---

## 6. The other setting: one call, one second, hundreds of people

### 6.1 The time does not allow browsing

LOCAL, measured on the target Mac:

- One tool call that fills a command's fields: 914 ms median on `gpt-6-luna`, 356 ms on Groq `gpt-oss-20b` (29 November; `docs/results/2026-11-29-command-stages.md` and `-command-path-engine.md`); 1,182 to 1,345 ms on Claude Haiku 5.5 at low effort (7 December, `docs/results/2026-12-07-command-bench-slice2.md`).
- Spoken question to the model's first word: 329 ms median, 1,124 ms slowest, only 7 questions (`docs/results/2026-12-08-chat-live-check.md`).

INFERENCE: the Claude Code read path needs at least two calls (choose the file, then answer), and three if the first file points to another. With Haiku that is roughly 2.4 s for two calls and 3.6 s for three, before speech. A fast Groq model might fit two calls in about 0.7 s, but the choice then rests on a small model that returned invalid tool calls on 2 of 44 commands in the same test. A local SQLite lookup should cost a few milliseconds (not measured).

### 6.2 The index does not fit

INFERENCE, arithmetic on assumed sizes:

- 300 people, 100 companies and 50 projects are 450 entries. At one line each that is **more than twice** Claude Code's 200-line limit, before any fact.
- At about 25 tokens a line, the list is about 11,000 tokens on every call.
- 5,000 facts at about 30 tokens are about 150,000 tokens. That is under Anthropic's 200,000-token "just include it" line, but it would go out with every spoken question: slow, costly, and more personal data sent than the question needs.

### 6.3 The failure is worse

INFERENCE. A coding agent that recalls wrongly meets a failing test. An assistant that puts a fact on the wrong person writes it in a mail draft. Nothing in the workday plays the part of the compiler, so identity, dates and sources must be right in the store itself.

### 6.4 The query is easier

INFERENCE. Most questions name someone or something: "what did we agree with Acme?" That is a lookup by name, which code does well. The hard parts are vague questions, time questions and a question in a different language from the fact.

---

## 7. What carries over

| Property | Carries over? | Why |
|---|---|---|
| Plain Markdown the user owns | **Yes** | Trust, repair, portability; no cost at answer time if SQLite does the finding |
| One subject per file | **Yes, more so** | A person or company is a more natural file than a topic |
| Small capped core, always loaded | **Yes**, for the user, not for all people | A few hundred tokens: name, role, preferences, current projects |
| A hard limit with a visible warning | **Yes** | Silent cutting was a real fault |
| Dates on notes | **Yes, per fact** | One date per file is too coarse when a file holds thirty facts |
| Memory is data, not orders | **Yes** | Meetings and mail are written by other people |
| Skip what can be derived | **Yes** | Do not copy the calendar or the mailbox |
| No vector index at first | **Yes, for a different reason** | Cherny's main reasons (code changes constantly, index stored elsewhere) do not apply to a local SQLite index over files the app itself writes. The reason here is that names suit word search. Two languages is the case that could change it |
| Model chooses what to open | **Only in the slow lane** | Needs several turns |
| Index of everything in the prompt | **No** | Too many entries; SQLite is the index |
| Model edits files freely | **No** | Lost writes, no identity, no undo |
| Model tidies the index during work | **No** | No room in a one-second call |
| Silent background tidying | **No** | Deletion reports; OpenClaw removed its version; needs review |
| Forgetting by overwriting | **No** | "Where did Alex work before?" is a real question |

---

## 8. Opinion, piece by piece

All of this section is INFERENCE.

| Piece | Verdict | What to build |
|---|---|---|
| **Folder of Markdown** | **Copy** | Files are the truth; SQLite can be rebuilt from them |
| **File layout** | **Adapt** | One file per person, company and context, with a stable id, aliases and a two-sentence summary on top. The summary plays the part of the index line; the facts below, the topic file |
| **Always-loaded core** | **Adapt** | One short file about the user, capped (OpenClaw's 4,000 characters is a fair start). Never the list of people |
| **Index** | **Differ** | SQLite with names, aliases and full-text search. No `MEMORY.md` that a model maintains. An index file for people to browse is fine if code generates it |
| **Read path, fast lane** | **Differ** | Code resolves the names, takes the summary, current facts, one-line neighbours and search hits, cuts to a token budget, then makes the one call. Put the **facts themselves** in the prompt, not pointers: 72% against 95% is one user's number, but it points the right way |
| **Read path, slow lane** | **Copy** | In Chat and the agent version, give the model `search`, `open entity` and `open meeting` tools and let it take turns |
| **When to use the slow lane** | **Adapt from OpenClaw** | When the question is about the past and the fast lane found nothing strong. Say "looking further" on screen. If the fast lane has nothing, say so rather than guess |
| **Write decision** | **Adapt** | The model proposes facts, after the event, one call per source, as Codex does with idle chats. "Remember ..." saves at once |
| **Write act** | **Differ** | Code writes the line: id, dates, source, quote. The model never holds a file. This removes the lost-write class of fault |
| **Replacing facts** | **Differ** | End date plus a pointer to the new fact. Keep apart "it changed" and "it was wrong". Show old facts only as past |
| **Identity** | **Differ** | Nothing in Claude Code helps. Ids, aliases, email as the strong key, a yes from the user for new people and merges |
| **Undo and history** | **Differ** | An append-only change log. Letta (git) and Anthropic's hosted store (versions) both support the need. A log suits undoing one fact better than git, and adds no dependency |
| **Origin of a fact** | **Adapt from OpenClaw and Copilot** | Store who said it, in a column the model cannot write, and the quote as the citation |
| **Tidying** | **Adapt** | A button, not a schedule. It proposes changes and the user accepts, as Gemini's inbox and Anthropic's "input is never modified" do |
| **Expiry** | **Differ from Copilot** | Do not delete after 90 days: a person met twice a year still matters. Lower the rank with age instead |
| **Rules the assistant must always follow** | **Copy** | Keep them apart from facts, short and always loaded, as CLAUDE.md is |
| **Skills-style levels** | **Copy the idea** | Summary, then facts, then source meeting: three levels, opened by code in the fast lane and by the model in the slow one |

### What this changed in the first round of the proposal (commit `08154fe`)

The draft already has files as truth, code as the writer, a change log with undo, ids and an entity slice. This research **supports** all of them. It adds:

1. **A named slow lane with a rule for entering it.** The draft leaves deeper search to the 0.5 agent; Chat could use the same tools earlier.
2. **A time limit on building the slice.** If it is not ready, answer without it and show that. OpenClaw allows one second; ours should be far less.
3. **A short always-loaded file about the user.** A keyword search of the draft finds none; it only mentions the idea in the Letta row.
4. **"It changed" against "it was wrong"** is confirmed as worth keeping apart.
5. **Test Spanish against English early.** The 3-in-19 report is the best public hint that word search alone will miss. Try facts in one language plus search words in both; add embeddings only if the test set still shows misses.
6. **Measure with blind questions.** Two users thought they had improved recall, and a stricter test took most or all of it away.

### What would change my mind

- If a fast model reliably picks files in under about 300 ms, a two-call read path becomes possible and the resolver can be simpler.
- If the real knowledge base stays under about 200 entries, a generated index in the prompt would work, and Claude Code's design could be used almost as it is.
- If misses on the test set are mostly paraphrase or language, embeddings earn their place.

---

## 9. Not checked

- Letta's two blog posts (file-system benchmark, context repositories) refused automated reading today. Its docs were read instead; the 74.0% LoCoMo figure is in the earlier survey.
- No statement by the Claude Code team about why auto memory uses an index plus files was found. Section 5.1 is my reading.
- How Claude Code's recall step picks files is not documented.
- I read the GitHub issues, not their data. They come from heavy users with problems, so they show what can fail, not how often.
- The token counts per entry and per fact are assumptions.
- No knowledge-base lookup was timed.
