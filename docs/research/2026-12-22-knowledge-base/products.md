# How companies build memory and knowledge bases for assistants (2025 to 2026)

Web research, 22 December 2026. It extends `docs/research/2026-11-29-entities-and-graph.md`
(sections 2 and 7) and does not repeat its card comparison, merge rules or graph-versus-files
argument.

**How to read the marks.** SOURCED (URL) means the page or file says it. Most of it is the vendor
describing itself, so SOURCED is not the same as "works". "Search summary only" means the page itself
was not opened. UNVERIFIED means no public source was found, or it is my inference. Web pages were
read through a summarising fetch tool, so check the page before quoting it. The Rowboat code and
the Google paper were read directly.

## 1. What matters most

1. **The Markdown-files design is no longer unusual.** Rowboat, Wispr Flow, Glean's memory and
   Reflect now store Markdown. Wispr Flow, the direct competitor, keeps preference documents in Markdown (section 3.1). The format is not a differentiator. Trust,
   correction and "only what is relevant" can be.
2. **Rowboat is the closest existing build, and it is Apache-2.0.** It keeps people, organisations,
   projects and topics as linked Markdown from mail and meetings, and its rules are public. Read it
   before writing the spec (section 3.2).
3. **Append-only pages rot.** ChatGPT, Claude, Glean, Supermemory and Rowboat all run a second,
   consolidating pass. This is the strongest recurring pattern and the one that questions the
   current plan ("one call per source, no background process").
4. **Precision at use is the unsolved half.** Google lists its own failures: tunnel vision, mixing up
   people, reading a receipt as a fact about you. Benchmarks find that models over-use memory.
5. **Memory is an attack surface.** A single poisoned email or page can write a lasting false fact.
   Anything from mail needs a provenance mark, not only an accept card.

## 2. Assistants

### ChatGPT memory
- **Shape.** Two systems. Legacy: a list of explicit items. Improved memory: a broader summary kept up
  to date, fed by past chats, saved items, custom instructions, files and connected apps such as Gmail,
  depending on plan and region. SOURCED (https://help.openai.com/en/articles/8590148-memory-faq)
- **When.** Background "dreaming" across many chats, not only on "remember". V0 in April 2025; V3 in
  June 2026. SOURCED (https://openai.com/index/chatgpt-memory-dreaming)
- **Staleness.** Time-aware rewriting: "You're going to Singapore in July" becomes "You went to
  Singapore in July 2026". SOURCED (https://openai.com/index/chatgpt-memory-dreaming)
- **Retrieval.** It looks for context only when likely to help. SOURCED (https://help.openai.com/en/articles/8590148-memory-faq) The mechanism is not public:
  UNVERIFIED.
- **Correct and delete.** Edit the summary, or "Don't mention this again". Sources under an answer can
  be marked Relevant or Not relevant. Full removal means deleting the item, the chat it came from
  and any copies. SOURCED (https://help.openai.com/en/articles/8590148-memory-faq)
- **Reported results.** Factual recall 41.5% (2024) to 82.8% (2026); staying current 75.1%. These are
  OpenAI's internal evaluations, reported by the press; the numbers did not appear in the text
  I could read of OpenAI's own page. SOURCED (https://gigazine.net/gsc_news/en/20260605-chatgpt-memory-dreaming-v3)
- **Failure.** The 2025 version put a location from an old chat into an unrelated image. The critic's
  main point was loss of control over what enters the context. SOURCED (https://simonwillison.net/2025/May/21/chatgpt-new-memory/)
- **Entity pages.** None documented: UNVERIFIED.

### Claude memory
- **Shape and timing.** Separate topics saved while you chat. It replaced a summary regenerated about
  every 24 hours, which legacy users still have. SOURCED (https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- **Upkeep.** On paid plans a periodic background review links related notes, merges duplicates and
  moves outdated lines under a "History" heading. SOURCED (https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- **Retrieval.** Relevant topics are looked up per message (rolling out); a separate tool searches past
  chats and cites them. SOURCED (https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- **Scope.** Each project has its own memory and can be cut off from account memory. SOURCED (https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- **Correct and delete.** Read, edit or delete a topic, or say it in chat. Sensitive topics are off by
  default; some data (government IDs, financial accounts) is never saved, even on request. SOURCED (https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context; https://techcrunch.com/2026/08/25/claude-cowork-finally-remembers-what-you-told-the-app-in-chat/)

### Gemini Personal Intelligence
- **Shape.** Not a fact store. The model runs searches over Gmail, Photos and other apps, and "context
  packing" picks and condenses the pieces into working memory. SOURCED (https://ai.google/static/documents/building_personal_intelligence.pdf)
- **Why.** Mail and photos exceed a 1-million-token window by orders of magnitude. SOURCED (https://ai.google/static/documents/building_personal_intelligence.pdf)
- **Speed.** General questions skip personalisation to stay fast. SOURCED (https://ai.google/static/documents/building_personal_intelligence.pdf)
- **Published failures**, the best list found: SOURCED (https://ai.google/static/documents/building_personal_intelligence.pdf)
  - tunnel vision (one interest colours everything);
  - another person's preferences taken as yours;
  - incomplete information, and timelines mixed up;
  - relationships misread, and major life changes missed;
  - a transaction read as a completed action;
  - corrections overlooked.
- **Staleness.** Changes in a connected app may take days to show. SOURCED (search summary only: https://support.google.com/gemini/answer/16598406)

### Microsoft 365 Copilot memory and Work IQ
- **Shape.** Saved memories, details inferred from chat history, and custom instructions, stored in a
  hidden folder of the user's mailbox. SOURCED (https://learn.microsoft.com/en-us/microsoft-365/copilot/copilot-personalization-memory)
- **Work IQ** adds tenant data, activity signals and a semantic index. Implicit memory is applied
  per query. SOURCED (https://techcommunity.microsoft.com/blog/microsoft365copilotblog/a-closer-look-at-work-iq/4499789) Agents get read-only access to the memory profile over MCP. SOURCED (search summary only: https://mc.merill.net/message/MC1539004)
- **Staleness.** Inferred details may be updated or dropped. If every chat holding a detail is deleted,
  the detail goes within seven days. SOURCED (https://learn.microsoft.com/en-us/microsoft-365/copilot/copilot-personalization-memory)
- **Trap.** Re-enable chat history within 30 days and deleted memories can come back. SOURCED (search summary only: https://support.microsoft.com/en-US/Microsoft-365-Copilot/manage-copilot-memory-in-microsoft-365-copilot)
- **Safety.** A model with no tools sanitises content before an agent sees it; provenance signals
  are still in development. SOURCED (https://techcommunity.microsoft.com/blog/microsoft_365blog/whats-new-in-work-iq-at-ignite-2026-agents-that-get-work-done/4572219)

### Apple personal context (Siri AI)
- **Shape.** Apps donate typed entities to a system semantic index, which Siri uses to resolve names
  and answer questions. SOURCED (https://developer.apple.com/videos/play/wwdc2026/240/)
- **Fallback.** Data that cannot be indexed is matched by the app from the raw words, with no semantic
  understanding. SOURCED (https://developer.apple.com/videos/play/wwdc2026/240/)
- **Processing.** On device, Private Cloud Compute, then Google Cloud for the heaviest work; which tier
  handles personal context is not said. SOURCED (https://thenextweb.com/news/apple-wwdc-2026-siri-ai-gemini-ios-27)
- **Failure.** One developer reports indexed entities visible in Spotlight that Siri ignored. SOURCED (search summary only: https://developer.apple.com/forums/thread/835563)

### Amazon Quick (added: the most complete public description)
- **Shape.** Two stores: a personal graph (people, projects, organisations, events, decisions) from
  connected apps, and memories from conversation. SOURCED (https://docs.aws.amazon.com/quick/latest/userguide/knowledge-graph.html)
- **Entity page.** AI summary with **Regenerate**, relationships, **provenance**, rename, change type,
  and Ask about this entity. SOURCED (https://docs.aws.amazon.com/quick/latest/userguide/knowledge-graph.html)
- **Memory record.** Marked **Told** or **Learned**, with confidence, times used and a source trail. SOURCED (https://docs.aws.amazon.com/quick/latest/userguide/knowledge-graph.html)
- **Correct.** Edit, **Boost** (confidence to 99%) or **Forget**, with a reason; it is not learned again.
  The same controls sit on the sources of an answer. SOURCED (https://docs.aws.amazon.com/quick/latest/userguide/knowledge-graph.html)
- **Limits.** Deleting an entity or resetting the graph cannot be undone. SOURCED (https://docs.aws.amazon.com/quick/latest/userguide/knowledge-graph.html)

## 3. The two closest to HyperMe

### 3.1 Wispr Flow memory
- **Public docs** describe a Memory hub with Documents and Links, on Mac and Windows. Preference
  documents are Markdown: Meeting prep, Meeting summaries, During meetings, Assistant, Dictation. SOURCED (https://docs.wisprflow.ai/articles/7436544674-memory-preference-documents-fill-in-meeting-prep-summaries-assistant-and-dictation-preferences; https://docs.wisprflow.ai/articles/3730055883-the-links-tab-in-the-memory-hub-how-links-are-ranked-and-filtered)
- **Correction by use.** After a summary, "Too short / Just right / Too long" or a typed remark becomes a
  preference line, and it **replaces any line it contradicts**. SOURCED (https://docs.wisprflow.ai/articles/7436544674-memory-preference-documents-fill-in-meeting-prep-summaries-assistant-and-dictation-preferences)
- **Size discipline.** The summaries document must stay under 4,000 characters, or it is ignored
  whole. SOURCED (https://docs.wisprflow.ai/articles/7436544674-memory-preference-documents-fill-in-meeting-prep-summaries-assistant-and-dictation-preferences)
- **Asking.** Since 18 December 2026 it finds meetings by relevance and also checks Slack, Gmail and
  Notion for decisions made after the meeting. SOURCED (https://wisprflow.ai/whats-new) It cites only what it read. SOURCED (https://docs.wisprflow.ai/articles/5694642921-ask-wispr-chat-with-your-meetings-and-notes-beta)

### 3.2 Rowboat (open source)
- **Status.** Apache-2.0, about 18,400 stars, last pushed today. SOURCED (https://github.com/rowboatlabs/rowboat/tree/main/apps/x/packages/core/src/knowledge)
- **Shape.** Folders for People, Organizations, Projects and Topics, with `[[links]]`. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **When.** Each new mail or transcript is processed alone, one source per run, to stop facts leaking
  between unrelated sources. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/README.md)
- **Propagation: yes.** One source updates every related page: dated facts, open items, project
  status and role, with links in both directions. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **What may create a page.** An unanswered email never does. Code computes whether the user
  replied; the model only judges the reply. New people must also pass "would I need this note weekly?"
  Borderline ones become suggestion cards. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **Identity.** An email match is definitive; a similar name is never enough. "Wrong merges are worse
  than missed merges." SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **Evidence rules.** "Receiving is not doing": an invitation is not attendance. A role needs a
  signature or a stated title. Text in sources is data, never instructions. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **Contradiction.** Newest wins, with the old value kept: "18 engineers (previously 12 as of …)". It
  flags only when two sources of similar date disagree. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_creation.ts)
- **Upkeep.** A daily "gardener" rewrites pages with 8 or more entries, at most 8 per run, 7 days apart.
  It folds activity older than 60 days into monthly lines, moves open items older than 45 days to
  Dormant, rewrites the summary for today, aims for about 150 lines and may add no new facts. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/note_curation.ts; https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/README.md)
- **Meeting prep.** Code finds the pages: exact email, then an unambiguous name, never a guess. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/meeting_prep.ts)
  The model only writes 3 to 5 lines, and prep still works without it. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/meeting_prep_brief.ts)
- **Your profile.** Facts, preferences and email style in separate files, style grouped by recipient
  type; preferences load in every chat. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/agent_notes_agent.ts)
- **Undo.** Every change is a git commit in the folder. SOURCED (https://github.com/rowboatlabs/rowboat/blob/main/apps/x/packages/core/src/knowledge/version_history.ts)
- **Reported failures.** A user found 20 entries they did not recognise, probably spam contacts. The founders call
  entity noise a problem they are tuning. SOURCED (https://hn.svelte.dev/item/46962641) No accuracy figures were found: UNVERIFIED.

## 4. Work platforms

### Glean
- **Shape.** Three layers: enterprise graph; personal graph (a time-ordered trail of actions grouped into
  tasks and projects); SOURCED (https://www.glean.com/blog/how-do-you-build-a-context-graph) and memory, held as compact Markdown files. SOURCED (https://www.glean.com/blog/memory-enterprise-context)
- **Extraction.** Events are grouped by simple signals (shared titles, links, invites, time windows), then
  a model labels the group. SOURCED (https://www.glean.com/blog/how-do-you-build-a-context-graph)
- **Timing.** Daily consolidation merges duplicates; new items can take a day. SOURCED (https://docs.glean.com/user-guide/assistant/memory-personalization)
- **Retrieval.** A short summary is always loaded and tools fetch detail. Fast-changing facts, such as
  launch status, are **searched live, not remembered**. SOURCED (https://www.glean.com/blog/memory-enterprise-context)
- **Correct.** View by category, edit, delete. **A deletion is recorded so the item does not return.** A
  book icon shows which memories shaped an answer. SOURCED (https://docs.glean.com/user-guide/assistant/memory-personalization)
- **Writing style.** Up to five profiles by content type and audience. SOURCED (https://www.glean.com/enterprise-context/personal-graph)
- **Failures it names.** Missing steps, different identities across tools, ambiguous attribution. SOURCED (https://www.glean.com/blog/how-do-you-build-a-context-graph)

### Notion AI
- **Personal agent.** Memories are rows in a database, plus an "About" page the agents read. They are
  made in chat, not from your pages or apps. SOURCED (https://www.notion.com/help/view-your-notion-agent-memories)
- **Lore, its open experiment.** Projects, topics, memories, entities and facts. **Facts expire unless
  reinforced**; links include `supersedes` and `conflicts_with`. SOURCED (https://notion.com/blog/building-shared-memory-for-ai-agents-in-notion)
- **Rare honest numbers.** 27 wins and 7 losses from memory over 149 paired tasks. In a pilot vault, 15
  to 20% was duplicate and about 13% had no value. SOURCED (https://notion.com/blog/building-shared-memory-for-ai-agents-in-notion)

### Atlassian Rovo and Teamwork Graph
- **Shape.** Explicit memories, plus a summary inferred from your activity in the graph. SOURCED (https://support.atlassian.com/rovo/docs/what-is-rovo-memory-management/)
- **Correct.** Explicit ones can be edited and deleted. For the inferred summary you may only *suggest*
  edits, applied within 24 hours. SOURCED (https://support.atlassian.com/rovo/docs/what-is-rovo-memory-management/)
- Claims that the graph "compounds" as agents write back are marketing; the inference method is not
  explained. SOURCED (search summary only: https://www.atlassian.com/blog/company-news/closing-the-ai-context-gap)

### Slack AI (Slackbot)
- **Shape.** Preferences (lasting) and topics (current projects, role). Checked **weekly** from
  conversations and activity; on by default. SOURCED (https://slack.com/help/articles/52916888307091-Build-your-Slackbot-memory)
- **Correct.** Edit or remove each one. SOURCED (https://slack.com/help/articles/52916888307091-Build-your-Slackbot-memory) "Knows what your team actually did" has no published
  mechanism. SOURCED (https://slack.com/blog/news/the-ai-that-knows-your-work-and-organization)

### Dropbox Dash
- **Shape.** One canonical id per person across apps. Relationships are computed ahead and written as
  "knowledge bundles", summaries indexed like any document. SOURCED (https://dropbox.tech/machine-learning/vp-josh-clemm-knowledge-graphs-mcp-and-dspy-dash)
- **Tried and dropped.** A graph database, for latency and query patterns, and because it was hard to
  combine with hybrid search. SOURCED (https://dropbox.tech/machine-learning/vp-josh-clemm-knowledge-graphs-mcp-and-dspy-dash)
- **Retrieval.** Keywords plus vectors, then ranking, behind one search tool, because many tools and
  large results degraded answers. SOURCED (https://dropbox.tech/machine-learning/vp-josh-clemm-knowledge-graphs-mcp-and-dspy-dash)

## 5. Meeting tools

- **Granola, agent brief** (11 November 2026). A profile rebuilt nightly: priorities, relationships,
  projects, glossary, habits, style, role. It starts after 10 meetings. Edit a card or delete text, and
  the correction feeds the next refresh. Other AIs read it over MCP. SOURCED (https://docs.granola.ai/help-center/customising-granola/agent-brief.md; https://granola.ai/version-history)
- **Granola, meeting briefs** (20 May 2026). Prepared overnight for external meetings only: 2 to 3 cited
  bullets from past notes, calendar, web and optional Gmail. **No brief when there is too little to
  say.** It admits occasional errors. SOURCED (https://docs.granola.ai/help-center/taking-notes/pre-meeting-briefs.md; https://granola.ai/version-history)
- **Granola, Chat** was rebuilt as agentic search with inline citations; the method is not
  published. SOURCED (https://www.granola.ai/blog/granola-chat-just-got-smarter)
- **Fireflies.** Searches past meetings and connected apps and shows sources. "Memory" is listed as a
  source but not explained. SOURCED (https://guide.fireflies.ai/articles/1512776728-global-askfred-get-answers-from-past-meetings-and-web-searches)
- **Otter.** Announced a "longitudinal knowledge graph" in April 2026. SOURCED (search summary only: https://www.businesswire.com/news/home/20260428313206/en/) Its own explanatory post
  describes connectors, MCP and search, not a graph. SOURCED (https://otter.ai/blog/from-ai-notetaker-to-100b-category-otters-conversational-knowledge-engine) Treat the graph as marketing.
- **Fathom.** Account-wide Ask since February 2026; in October it added keyword search over titles,
  participants and transcripts, with summaries for themes. SOURCED (https://help.fathom.video/en/articles/6220097) Superhuman agreed to buy it in
  September 2026. SOURCED (search summary only: https://blog.superhuman.com/superhuman-acquires-fathom/) No people or company memory found: UNVERIFIED.
- **Read AI.** Says it builds a graph from meetings and connected services; the structure is not given.
  Its email twin drafts answers for you to refine before sending. SOURCED (https://techcrunch.com/2026/02/26/read-ai-launches-an-email-based-digital-twin-to-help-you-with-schedules-and-answers/)
- **Zoom (ZoomMate).** Mentions "user-specific memory" without storage, control or retention details.
  Company sources are indexed; personal mail and calendar are fetched when asked. SOURCED (https://library.zoom.com/ai/ai-whitepaper/zoommate.md)

## 6. Email

- **Superhuman.** Drafts use the inbox, calendar, web and a hand-made Knowledge Base, and match tone,
  length and structure to **what you already sent that person**. The post does not mention learning
  from edits. It claims 60% are sent unedited, a company figure. SOURCED (https://blog.superhuman.com/auto-drafts-2-0/)
- **Shortwave.** Memories are things you tell it to remember; style is learned from sent mail. SOURCED (https://www.shortwave.com/docs/guides/ai-assistant)
- **Shortwave's search**, the best documented for mail (2023, may have changed): a small model extracts
  dates, names and keywords; full text and embeddings run together; a re-ranker boosts named contacts,
  dates and recency. SOURCED (https://www.shortwave.com/blog/deep-dive-into-worlds-smartest-email-ai)

## 7. CRM and relationship tools

- **Day AI**, the best engineering account found. SOURCED (https://materialize.com/customer-stories/day-ai/)
  - An append-only store keeps every fact: source data, AI inferences and human corrections.
  - Pages are *views* computed from it, with value history, confidence and time.
  - **A human edit overrides an AI value**, as a rule in the view.
  - Edits reach the page, search and agents in under a second.
  - Agents search full text and walk links. **They found they could do without embeddings.**
  - The source is a supplier's customer story.
- **Attio.** Keeps embeddings in the same transaction as the data, so search does not lag. SOURCED (https://attio.com/context) Its AI
  fields do **not** refresh by themselves and read only field values, while record summaries read mail,
  calls and notes. SOURCED (https://attio.com/help/reference/attio-ai/ai-attributes.md)
- **Lightfield** (newcomer). Does not backfill a new field by itself, but you can ask it to from past
  meetings and mail; you choose which updates apply. SOURCED (search summary only: https://support.lightfield.app/articles/5376509474)
- **Mesh (was Clay).** Natural-language search over bios, notes, jobs and timelines, also over
  MCP. SOURCED (search summary only: https://me.sh/stories/mesh-ai) How records refresh is not explained: UNVERIFIED.

## 8. Notes and capture tools

- **Tana (meeting product).** After a call, everything arrives as a **proposal** to create, update or
  delete, reviewed as a diff or accepted all at once. It changes existing pages rather than adding new
  ones. Conflicting proposals are not described. SOURCED (https://tana.inc/llms.txt)
- **Reflect Open** (14 July 2026). Rebuilt on plain Markdown with a rebuildable local index, MIT, your
  own AI key in the keychain. Notes marked Private never go to AI. Semantic search is optional and
  on device. SOURCED (https://reflect.app/blog/reflect-open)
- **Mem.** "Heads Up" shows related notes by itself. SOURCED (search summary only: https://apps.apple.com/us/app/mem-self-organizing-workspace/id1578757028) It closes on 15 January 2027; the founder
  gave no detailed reason. SOURCED (https://emergent.sh/news/mem-ai-shuts-down-note-taking-app-closes)
- **Limitless and Rewind.** Bought by Meta in December 2025; Rewind's capture was switched off that
  month. SOURCED (search summary only: https://9to5mac.com/2025/12/05/rewind-limitless-meta-acquisition/)
- **Littlebird** (newcomer). Reads screen text rather than images, stores it in the cloud, skips password
  fields, and prepares meetings from past meetings, mail and company history. SOURCED (https://techcrunch.com/2026/03/23/littlebird-raises-11m-to-capture-context-from-your-computer-so-you-can-query-your-data/)
- **screenpipe.** Local SQLite capture with agents written as Markdown files. SOURCED (search summary only: https://cdn.jsdelivr.net/gh/screenpipe/screenpipe@main/README.md) No people or
  project pages found: UNVERIFIED.
- **Supermemory** (a service for developers). Raw documents, extracted facts and a profile with a static
  and a dynamic part; its "dreaming" stage merges facts later. SOURCED (https://supermemory.ai/docs/concepts/how-it-works.md) The profile cannot be edited by
  hand. SOURCED (https://supermemory.ai/docs/concepts/user-profiles.md) The vendor says a profile call takes 50 to 100 ms, against 200 to 500 ms for search. SOURCED (https://supermemory.ai/docs/concepts/user-profiles.md)

## 9. Comparison

"Self-updating page" means that a fact reaches a person, company or project page by itself. "–" means not
documented. Evidence is in the sections above.

| Product | Stored as | Learns when | Self-updating page | Finds by | Correct and delete | Old or conflicting facts |
| --- | --- | --- | --- | --- | --- | --- |
| ChatGPT | Summary + items | Background | No | – | Edit; "don't mention" | Rewritten with time |
| Claude | Topics | During chat + review | Topics only | Relevant topics; chat search | Edit, delete | Moved to "History" |
| Gemini | Sources, no fact store | On asking | No | Agent search, vectors | Tell it | Known weak point |
| Microsoft 365 | Items in the mailbox | From chats | No | Semantic index | Delete; can return in 30 days | Dropped silently |
| Apple | Entity index | When apps donate | No | Semantic index | In the app | – |
| Amazon Quick | Graph + memories | Automatic | **Yes** | Graph, by mention | Edit, boost, forget for good | Confidence; reason "outdated" |
| Wispr Flow | Markdown preference documents | From your corrections | Not documented | Relevance over meetings | Edit files | New line replaces old |
| Rowboat | Markdown + links | Per source + daily tidy | **Yes, all four kinds** | Index, links, text | Edit files; git | Newest wins, old kept |
| Glean | Graph + Markdown | Daily | Entities inferred | Profile + tools + live search | Edit; deletion sticks | Ages out; volatile is searched |
| Notion | Database rows | During chat | No | – | Edit rows | Lore only: expiry |
| Rovo | Items + summary | From activity | No | Graph | Inferred: suggest only | – |
| Slack | Preferences, topics | Weekly | No | – | Edit, remove | – |
| Dash | Index + bundles | Ahead of time | Person record | Hybrid + ranking | – | – |
| Granola | Profile cards | Nightly | Profile only | Agent search | Edit cards; kept | Rebuilt |
| Superhuman | Mail + knowledge base | On drafting | No | Past mail with that person | Rules by hand | – |
| Shortwave | Told items + mail | When told | No | Hybrid + re-ranker | – | – |
| Day AI | Fact log + views | Continuous | **Yes** | Full text + links | **Human edit wins** | Value history |
| Attio | Records | Calls, mail | Summary yes, AI fields no | Text + semantic | Edit | – |
| Tana | Documents | After each call | **Proposed** | – | Diff, accept | Version history |
| Fireflies, Fathom | Transcripts | Per meeting | No | Search | – | – |
| Otter, Read AI | Claimed graph | – | – | – | – | – |
| Zoom | "Memory" | – | – | Index + live fetch | – | – |
| Supermemory | Facts + profile | Two stages | Profile only | Vector, text, graph | Not by hand | Updates and forgetting |

## 10. Patterns: proven or marketing

"Proven" here means a documented mechanism that several products ship, or a measurement. Independent
accuracy tests of these products were **not found**, so none is proven in the strict sense. The
grouping is my judgement: UNVERIFIED as such.

**Well supported**
1. **A small always-loaded profile, with detail fetched on demand.** Glean, Supermemory, Rowboat, Granola.
2. **Consolidation as a second step.** ChatGPT, Claude, Glean, Supermemory, Rowboat.
3. **Keep the past, show the present.** Claude's History, Day AI's value history, Rowboat's "previously".
4. **A human correction outranks the model and is not undone later.** Day AI, Glean, Amazon Quick,
   Granola. Microsoft shows the opposite failure.
5. **No graph database is needed.** Dropbox dropped one; Rowboat and Day AI follow links over ordinary
   storage.
6. **Meeting prep starts from calendar emails, not from a search.** Rowboat's code does exactly this.
7. **Show which memory shaped the answer.** ChatGPT, Glean, Amazon Quick.

**Real, but contested**
- **Embeddings.** Day AI and Fathom use text matching. Apple, Dropbox, Shortwave
  and Attio use semantic search, and Wispr moved meeting search to relevance this week. Text first is
  defensible at a personal scale; questions in Spanish over English facts are the case to test.
- **Approve everything (Tana) or save and undo (most).** No comparative data found.
- **Confidence scores.** Amazon Quick shows them; nobody shows that they are calibrated.
- **Expiry.** It suits plans and status. Applied to every fact it would lose stable ones.

**Mostly marketing**
- "Knowledge graph" at Otter and Read AI; "memory layer" at Zoom; "compounds over time" at Atlassian
  and Slack. No structure, controls or numbers behind the words.
- "Learns your voice" as something deep. Where it is described, it is sent mail to that person or
  type of recipient, plus rules.

**Failures to design against**
- **Over-use.** Across 18 models, median failure was 53% on facts leaking into unrelated areas and 97%
  on memory-driven flattery. SOURCED (https://arxiv.org/abs/2602.01146) A second benchmark also finds over-use widespread. SOURCED (https://arxiv.org/abs/2601.13722)
- **Poisoning.** Hidden text in a document made assistants store false memories: 64% to 99.8% of tries when
  the model writes its own memory, by model. SOURCED (https://arxiv.org/html/2605.15338) Microsoft found 31 real companies trying it through
  "Summarize with AI" links. SOURCED (https://www.microsoft.com/en-us/security/blog/2026/02/10/ai-recommendation-poisoning/)
- **Entity noise** from inbound mail (Rowboat). SOURCED (https://hn.svelte.dev/item/46962641)
- **Arrival read as action**, and one person's facts given to another (Google's list). SOURCED (https://ai.google/static/documents/building_personal_intelligence.pdf)

## 11. The five ideas most worth taking

These are recommendations; the fit with HyperMe is my inference: UNVERIFIED until tested.

**1. Let code pick the people; let the model only write. (Prepare a meeting; draft a mail)**
- From Rowboat, Granola and Superhuman.
- Resolve attendees or recipients by exact email, then by an unambiguous name, never by a guess. Load
  their pages, the last meeting in the series and the open items.
- Write 3 to 5 cited lines. Stay silent when there is nothing useful.
- It is fast, testable with no model, and still useful when the model fails.

**2. A page has a "now" part and a "history" part, and tidying is its own step. (All four)**
- From Claude, Rowboat and Day AI.
- Current summary and facts on top; ended facts below with dates. Only the top enters a prompt.
- **This questions the present plan**, which has no background process. A compatible form: when a source
  has just been read and a page has gained about 8 lines, tidy that page then, with no timer. Rules: no
  new facts, nothing of substance dropped, one undo.
- The number 8 is Rowboat's; test it.

**3. Told or Learned on every fact, and corrections that stick. (Ask; do a task)**
- From Amazon Quick, Glean and Day AI.
- Told beats Learned. Edited by you beats both. A struck fact leaves a mark so it is not learned again.
- An answer shows the facts it used, with Wrong and Forget there. By voice: "Hyper, that's wrong, she
  moved to Acme."

**4. Evidence gates before anything is written. (Do a task; draft a mail)**
- From Rowboat, Google's failure list and the poisoning research.
- One source per run. Unanswered mail creates nobody. An invitation is not attendance, a receipt is not
  a preference, and a role needs a stated title.
- Code computes what it can (did I reply? was I in the meeting?) and hands the model the result.
- Text in a source is never an instruction. Facts from mail keep a visible "from mail" mark.

**5. A small "about you and now" page, and live lookup for what changes fast. (Ask; do a task; draft a mail)**
- From Glean, Granola, Wispr and Google.
- One short, capped page: role, priorities, key people, glossary, preferences. Style by type of
  recipient, plus the last messages sent to that person.
- Do not store ticket status, meeting times or prices as facts: read them from the connector when asked.
- Load a person's facts only when that person is in the request. Say nothing personal when none is.
  Test for wrong use of memory, not only for recall.

| Use case | What to load | Main idea |
| --- | --- | --- |
| Do a task | Named person or project, their identifiers, preferences; status read live | 3, 5 |
| Ask | Named pages, then text search over facts and meetings; cite; say when not found | 3, 2 |
| Draft a mail | Recipient's page, open items, last messages to them, style for that recipient type | 1, 5 |
| Prepare a meeting | Attendees by email, last in the series, open items, what changed since | 1, 2 |

## 12. What this suggested for the first round

Against the first round of the proposal (commit `08154fe`), "the current plan" in this file. The second round takes these up. My reading, for the author to judge.

- **Supported:** Markdown as the truth with a rebuildable index; no graph database; text search first;
  ending facts instead of deleting; a struck fact staying struck; a token budget per slice.
- **To reopen:** no consolidation step; whether facts from different sources carry different weight;
  whether the "about you" page exists and who may edit it.
- **To add to tests:** facts used where they do not belong; two people with one name; an event cancelled
  after it was confirmed; a hidden instruction in a mail; a corrected fact met again in a new source.

## 13. Not checked

- Nothing was tried hands-on. No product's accuracy was tested.
- Not opened: Neowin and The New Stack (refused), Lightfield's help page (not found). Lightfield, Mesh,
  Limitless, Mem's feature list, screenpipe, Atlassian's graph post, Otter's press release and the
  Fathom purchase rest on search summaries.
- Granola gives different dates for some launches on different pages; its version history was used.
- Rowboat's prompts show what it asks a model to do, not how often the model obeys.
- Some sources change weekly; re-check before quoting any of this in public.
