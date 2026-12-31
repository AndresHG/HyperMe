# Knowledge base, second pass: open-source systems and papers (22 December 2026)

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

It continues the first survey, whose table is in the first round of the proposal (commit `08154fe`), called "pass 1" here.

How to read the marks:

- **[S]** sourced: the page was read, URL given. An arXiv number means `https://arxiv.org/abs/<number>`.
- **[S-own]** sourced, but the authors measured their own system. **[V]** vendor number.
- **[M]** measured here, on an M1 Pro with 16 GB under heavy load from other work (load average 31 to 76), so times are pessimistic and noisy.
- **[I]** my inference or arithmetic. **UNVERIFIED**: not confirmed.

Scores of different papers cannot be compared: reader model, judge and prompt differ. One paper finds that reader and retry settings alone move a benchmark by 8.9 points (2608.23920 [V]).

## 0. What to take from this

1. **Look up the entity first, through an alias table, with the same resolver on write and on read.** In the one test of renamed people, exact names found the current fact 17% of the time, and a shared resolver plus alias table 91% (2611.19752 [S-own]).
2. **Then word search (SQLite FTS5). Do not start with embeddings.** Word search is strong on names and weak on paraphrase and across languages. Close the language gap when writing: store the fact in one language plus a short line of search words in the other.
3. **Leave a slot for embeddings and let a test set decide.** The evidence for hybrid over words alone on short facts is real (section B1). Cost is no obstacle for vectors (0.7 to 2.4 ms for 50,000 [M]); the obstacle is the model: about 100 MB at least for a local one, against a 100 MB idle budget.
4. **Rebuild pages from facts; do not let a model keep rewriting them.** Repeated rewriting made memory worse than none in one study (2605.12978 [S]).
5. **Keep old facts, closed with a date, and return only current ones by default.**
6. **Untyped links by default, plus a short fixed list of typed relations.** Derive the graph and the timeline by code.
7. **No published test matches this product**: short facts about people, Spanish questions, a local app. About 100 to 200 own questions are needed before choosing between words and hybrid.

## 1. Corrections to pass 1, and its open items

| Item | Now |
| --- | --- |
| `serde_yml` as the YAML crate | **Wrong.** 0.0.13 is itself marked deprecated. Maintained: `serde-saphyr` 3.1.0 (13 Dec 2026) and `yaml-rust2` 0.13.2 (21 Nov 2026), both MIT/Apache [S crates.io] |
| pulldown-cmark and wikilinks | 0.13.6 (MIT) has options for wikilinks and for YAML front matter [S github.com/pulldown-cmark/pulldown-cmark, source] |
| comrak | 1.4.0 (9 Dec 2026), BSD-2-Clause [S crates.io] |
| Graphiti's "Relate" backend | An embedded graph database inside the Python process (`relate-db`). Graphiti also depends on `posthog`, a telemetry library [S github.com/getzep/graphiti, README and pyproject] |
| FalkorDB licence | SSPLv1 or AGPLv3, either one: not allowed here [S github.com/FalkorDB/FalkorDB] |
| Cognee and Kuzu | The sample settings still default to `kuzu` for the graph, with SQLite and LanceDB. A search of its `pyproject.toml` found no `kuzu` line, so how it is packaged is UNVERIFIED [S github.com/topoteretes/cognee, `.env.template`] |
| Hindsight 94.6% on LongMemEval | Vendor figure. The paper says 91.4%, and 89.61% on LoCoMo (2512.12818 [S-own]). The repository is now `hindsightai/hindsight` |
| sqlite-vec | Stable 0.1.9 (31 Mar 2026); alpha 0.1.10-alpha.4 (18 May 2026); no commit since. README still warns of breaking changes before v1 [S github.com/asg017/sqlite-vec] |
| Jina multilingual reranker as an option | CC-BY-NC: **not allowed** [S huggingface.co] |
| LongMemEval v2 | 451 questions on web-agent histories up to 115M tokens. Best: a file-based memory searched by a coding agent, 74.9%, but 108 s per question. Not about people [S xiaowu0162.github.io/longmemeval-v2] |
| `model2vec-rs` licence | MIT in its repository; crates.io shows "non-standard" [S github.com/MinishLab/model2vec-rs] |
| LoCoMo audit; Letta archival details; consumer assistants | Not checked in this pass: still UNVERIFIED |

## A. Systems and papers

### A1. Surveys and studies across systems

| Source | What it adds |
| --- | --- |
| Memory for autonomous agents, 2603.07670 [S] | Write, manage, read. Asks for quality gates on write: confidence, contradiction checks, expiry. One bad write pollutes later answers |
| Always-On Agents, 2606.30306 [S] | Forgetting is four things: decay, deletion, safety removal, reinforcement. Many systems only lower a fact's rank. Dedicated memory does not reliably beat plain recent context. The missing half is provenance, undo and deletion that reaches every copy |
| Forms, functions, dynamics, 2512.13564; operations, 2505.00675; substrates, 2602.06052 [S] | Taxonomies; little that changes a design |
| Memory in the LLM era, 2604.01707 [S] | Hierarchy beats flat; keep the raw dialogue beside the facts; process several turns together; update by marking validity, not by overwriting |
| Does memory need graphs?, 2601.01280 [S] | Section C2. Descriptions of entities help; similarity links hurt |
| Useful memories become faulty, 2605.12978 [S] | Memory rewritten again and again first helps, then falls below no memory. A model failed 54% of puzzles it had solved before consolidating. One pass beats a stream of rewrites. Caveat: puzzle-solving, not personal facts |
| Merge without measure, 2612.15556 [S; the authors sell a rival] | Reads the code of Mem0, Graphiti, Letta, GraphRAG, Cognee and LangMem. All thresholds are hard-coded, none publishes a false-merge rate, and no merge can be undone from the store |
| StaleBench, 2611.19752 [S-own] | 892 facts that change. Similarity search returns the stale version 53% of the time |
| HaluMem, 2511.03506 [S; a co-author makes MemOS] | Tests extraction, updates and answers separately (A3) |

### A2. Systems

"Propagation" is how a new fact reaches the page or profile of a person.

| System (licence, language) | Write path and shape | Propagation | Conflicts | Importance, forgetting | Read path | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| **SoMem** 2611.11929 (MIT) | Linked Markdown topic files. Each statement carries a footnote with event time and source. Small core file | A model edits topics; edits are staged and code checks links, sources and dates, or rejects them. Graph and timeline are derived by code | Old and new kept with dates | None found | The agent picks BM25 or dense, then opens files | LoCoMo 88.96 against full context 84.22 and Mem0 80.32 [S-own]. About 20 s and $0.07 per question |
| **EverMemOS / EverOS** 2601.02163 (Apache, Python) | Episodes, atomic facts, and "foresight" with an end date | Grouped into scenes, then into a user profile | Recency-aware, conflicts tracked | Expiry of foresight | Hybrid, or agentic | LoCoMo 93.05, LongMemEval 83.0 [S-own]. EverOS keeps **Markdown files plus a rebuildable SQLite and LanceDB index**; 0.27 s hybrid, 6.7 s agentic [V] |
| **Hindsight** 2512.12818 (MIT, Python, Postgres) | Four stores: world facts, experiences, observations, opinions with confidence | A new fact on an entity triggers a background **recompute of its observation from all its facts**. "Pages" can be written to disk as Markdown [S README] | Observations refined, with evidence quotes and a proof count | Confidence on opinions | Meaning, BM25, graph and time in parallel, fused, reranked, cut to a token budget | Above |
| **gbrain** (MIT, TypeScript, PGLite) | Markdown, front matter and wikilinks | Links become typed edges by code, no model | Contradiction checks | Recency | Keyword plus optional vectors | See below |
| **MemOS** 2505.22101 (Apache, TypeScript) | "Cubes" over text, activation and parametric memory | Graph | Updates | Scheduler | Hybrid | Server needs Neo4j and Qdrant; the local plugin uses SQLite with FTS5 and vectors [S README]. LoCoMo 88.83 [V] |
| **MemoryOS** 2506.06326 (Apache, Python) | Short, mid and long-term layers | Hot segments promoted to the profile | Not found | **Heat = visits + length + recency** decides promotion and eviction | Per layer | +49% F1 on LoCoMo [S-own]; 55 to 60% in others' runs |
| **MIRIX** 2507.07957 (Apache, Python) | Six memory types, one writer agent each | Per type | By the agent | Not found | Embedding, BM25 or string match | LoCoMo 85.38, **below** full context 87.52 [S-own] |
| **Memobase** (Apache, Python; last push Jan 2026) | Profile slots by topic, plus an event timeline; buffered, then written in batches with 3 model calls | Direct into slots | Slot overwritten or merged | Not found | Plain SQL, under 100 ms [V] | Extraction recall 14.6% in HaluMem |
| **LangMem** (MIT, Python) | Tools during the chat, or a background manager | Optional profile document | The model edits | None | Vector store | Current-fact accuracy .77 to .80 in StaleBench |
| **Supermemory** (MIT repository, TypeScript) | Hosted API or a local binary | Static and dynamic profile | Contradictions, forgetting [V] | Automatic [V] | Hybrid | Correct updates 16.4% in HaluMem. The plugins are open; whether the engine's source is, is UNVERIFIED |
| **Nemori** 2508.03341 (MIT, Python) | Episodes; stores what the model **failed to predict** | None | Not found | Novelty is the filter | Vectors | About 80 on LoCoMo [S-own]; 72.5 in SoMem's run |
| **SimpleMem** 2601.02553 (MIT, Python) | Self-contained facts: names and dates resolved at write | Related facts merged at write | At write | Not found | Dense, BM25 and metadata, chosen by intent | LongMemEval 76.9% [S-own] |
| **Cognee** (Apache, Python) | Documents to a graph | Node id is a hash of the lowercase name | No conflict decision (2612.15556) | Not found | Graph and vector | HaluMem did not cover it |
| **HippoRAG 2** 2502.14802 (MIT, Python) | Open triples plus passages | None | None | None | Query to triple, filter, PageRank | Recall@5 87.1 on multi-hop; 59.6 with a naive query-to-node link [S-own] |
| **Memary** (MIT) | Graph | | | | | Dead since October 2024 |
| **memsearch** (MIT, Python) | Markdown is the truth, the vector index is a shadow | None | None | None | Hybrid, three layers | None published |
| **MemPalace** (MIT, Python) | Text kept word for word, filed by person or project | None | Not found | None | Vectors | 96.6% recall@5 on LongMemEval, but 60.3% recall@10 on LoCoMo [V] |

Not usable as a dependency: OpenViking, Honcho and basic-memory (AGPL), openknowledge (GPL-3). None of the systems above is in Rust, so all are sources of ideas only.

**gbrain publishes its own losses**, which is rare and useful [V, github.com/garrytan/gbrain `docs/proof.md`]:

- It beats plain grep-and-read on personal notes with one model (86.6 against 77.3%) and loses to it with another (67.3 against 74.5%, not significant).
- It trails a plain hybrid search on **renamed entities (35.7 against 55.5%)** and **quietly changed facts (29.7 against 53.6%)**.
- It trails grep by 16 points where two sources disagree.
- Automatic person and company merging: 77 of 77 correct, on its own data.

These are exactly the hard cases of a knowledge base about people.

### A3. How good is extraction and updating today

HaluMem, medium set [S 2511.03506], in percent:

| System | Extraction recall | Extraction accuracy | Updates right | Updates missed | Answers right |
| --- | --- | --- | --- | --- | --- |
| MemOS (co-author) | 74.1 | 59.6 | 62.1 | 37.5 | 67.2 |
| Mem0 | 42.9 | 60.9 | 25.5 | 74.0 | 53.0 |
| Mem0 with graph | 43.3 | 61.9 | 24.5 | 75.2 | 54.7 |
| Supermemory | 41.5 | 60.8 | 16.4 | 82.5 | 54.1 |
| Memobase | 14.6 | 32.3 | 5.2 | 94.3 | 35.3 |
| Zep | | | 47.3 | 52.3 | 55.5 |

- The usual failure is **missing** an update, not making a wrong one. Facts about relationships were among the worst (Mem0 27.8%).
- Adding explicit update and no-op steps raised recall from .733 to .807 and lowered precision from .936 to .883 (2601.01280 [S]).
- MOSAIC (typed entity graph, conflict check on save) detects 66% of planted conflicts, against 14% for the best baseline (2607.16211 [S-own]).
- Fixed-schema records: 90% of objects right but only 63% of whole outputs (2604.27906 [V]). Errors multiply across fields, so ask for few fields per fact.

**Deleting or keeping the old value.** On LongMemEval updates, "keep both, newest first" scored 78.2% and "invalidate or delete" 80.8% (p = .83, no difference). Deletion won questions about now 11 to 0 and lost questions about the past 1 to 10 (2612.15556 [S]). In StaleBench, showing old versions without dates cost 30 to 66 points. Together: **keep, close with a date, hide by default** [I].

### A4. LLM-kept wikis

- **Karpathy's note** (April 2026) [S gist.github.com/karpathy/442a6bf555914893e9891c11519de94f]: raw sources never change, the model owns the wiki, a schema file sets the rules. Three jobs: ingest, query, lint. One source may touch 10 to 15 pages. An index file is said to suffice for about 100 sources. It gives no evaluation.
- **Implementations** [S GitHub]: claude-obsidian, llm-wiki-agent, karpathy-llm-wiki, llm-wiki-compiler and nvk/llm-wiki (MIT), lucasastorian/llmwiki (Apache). nashsu/llm_wiki has a non-standard licence.
- **Independent test**, preregistered, 24 papers and 13 questions (2605.18490 [S]): the wiki was better at joining sources, cost about 100 times more to build and used **21 times more tokens per question**. Splitting the question in plain retrieval closed most of the gap. Small sample.
- **LLM-Wiki** (2605.25480 [S-own]): +2.0 to +8.1 F1 over graph methods. Its named failures: dangling links, unsupported statements, contradictions.
- **SoMem's ablation** [S-own], LoCoMo 88.96 for the full system: without sources 80.32, without topic pages 86.04, without timeline 87.99, without graph 88.05, without the core file 88.96. **Sources matter most.** The rest is within a few points.

What this means here [I]: a page per person is worth having for the user to read and for questions about one person. It should be a view over dated facts, with a source on each line, rebuilt in one pass when its facts change.

### A5. Importance and forgetting

- Scores set by a model on a 1 to 10 scale with fixed weights are the common method; one paper calls them ad hoc (2606.12945, from a search extract). A test that lets the score see the final question saturates near 0.98 and proves nothing (same source).
- FadeMem (2601.18642) reports 45% less storage from decay (search extract, own numbers).
- I found **no study showing that decay improves answers over a small store of personal facts**. At 50,000 short facts, about 9 MB in FTS5 [M], space is no reason to delete.
- Suggested [I]: rank by source (the user said it), recency and use. Lower the rank; delete only when the user asks or a date passes.

## B. Retrieval

### B1. Words, vectors, hybrid, agentic

| Test | Words (BM25) | Vectors | Hybrid | Source |
| --- | --- | --- | --- | --- |
| LoCoMo answers, average | 57.1 | 73.4 | 77.2 (with model rerank) | 2603.02473 [S] |
| Same, over **short extracted facts** | **49.4** | **72.2** | **77.3** | same |
| Same, over raw chunks | 59.2 | 77.9 | 81.1 | same |
| LoCoMo recall@5 | .833 | .863 | .894 | 2606.04194 [S] |
| LoCoMo hit@10 | **.945** (best) | | | 2605.25092 [S] |
| LongMemEval recall@5, session / round | .634 / .472 | .720 / .660 (Stella) | | 2410.10813 [S] |
| 22 memory datasets, nDCG@10 | 50.4 | 54.8 (0.5B model) | 63.8 to 68.5 with a reranker | 2603.12572 [S] |
| Single-entity questions, top 20 | **72.0** | 49.7 | | 2109.08535 [S] |
| "Who is X married to?" | **89.7** | 35.6 | | same |
| PopQA (entities), recall@5 | 35.7 | 43.2 to 51.0 | | 2502.14802 [S] |

What it says:

- **Short facts are the bad case for word search.** Each fact has few words, so a paraphrase matches nothing: BM25 over extracted facts missed in 46.3% of questions, hybrid in 15.1% (2603.02473). This is the strongest argument for embeddings later.
- **Names are the good case**, above all for people. The entity result dates from 2021 and newer vector models have closed or reversed it on PopQA. That is a reason to resolve the entity, not to trust either search with it.
- The published studies disagree about plain BM25 on the same benchmark. Splitting, tokenising and metric explain part of it.
- Agentic keyword search reached 88 to 95% of the scores of vector retrieval (2602.23368 [S]). Grep beat vectors in all ten model pairs with results inline, and lost five of ten when results came as files (2605.15184 [S], 116 questions). Its price: 80,000 to 209,000 tokens per question in one test (2603.12572). **Fit for Chat, not for a voice answer** [I].
- For collection size, no study isolates 1,000 to 50,000 short facts. UNVERIFIED.

### B2. Spanish questions over English facts

- Search by words across languages without translation nearly fails. BM25 recall@5 was 19.0% over 70 language pairs, and zero in 54 of them, against 95.2% with embeddings (2608.23920 [V], synthetic).
- English questions over French documents, MAP (2504.16264 [S]):

| Method | MAP |
| --- | --- |
| BM25, no translation | .181 |
| BM25, question translated by a model | .390 |
| BM25, **documents** translated | **.549** |
| Vectors, no translation (best) | .580 |
| BM25, perfect human translation | .611 |

- So **translating what is stored gets close to vectors; translating the question gets part of the way** [I from the table].
- Richer rewriting recovers more. On NeuCLIR 2022, nDCG@20 rose from .266 (translation only) to .345 and .399 with iterative expansion [S cs.uwaterloo.ca/~jimmylin, SIGIR-AP 2026a, own]. That needs several model calls. Across 13 methods and 25 collections, several expansions and answer-like text help, extra rounds add little, and models above 32B add nothing [S same authors, 2026b]. An earlier study found elaborate prompts add little (2511.19325 [S]).
- Multilingual memory systems: non-English scored lower in 11 of 12 comparisons, 9.8 points on average. For Spanish the retrieval loss was only 1.1 points; the loss came with memories stored in Spanish [S neurips.cc/virtual/2026/169562, abstract level, observational]. This supports **one stored language, with the user's own words kept as the source**.
- Names, products and places are the same in both languages, so entity lookup already avoids much of the problem [I].

### B3. Entity first

- StaleBench with people under other names, share of questions where the current fact came first [S-own]:

| Method | Current fact first |
| --- | --- |
| Exact name list | .169 |
| Fuzzy three-letter match | .714 |
| Fuzzy match plus alias table | .776 |
| Same key at write and read | .831 |
| Same key plus alias table | **.912** |
| Full names, for reference | .972 to .994 |

- Deployed systems in the same test: Graphiti as returned .347, with valid edges first .833; Mem0 2.0.11 .180; a simple sort by time .920.
- Activating entities beats activating triples (recall@5 .964 against .940, 2601.01280).
- Hindsight resolves a mention by name similarity, who appears with whom, and closeness in time (2512.12818). The same three signals run in SQLite without a model [I].
- Here [I]: names arrive from speech, so aliases must include misheard spellings. Each correction by the user should add one.

### B4. Rerankers: mixed

- For: LoCoMo answers rose from 76.8 to 84.7% with a small cross-encoder and to about 91% with large ones (2603.15599 [S-own]); +9 to +18 points over 22 sets (2603.12572).
- Against: a reranker trained on web search **lost 6.9 points** on LoCoMo (2606.04194 [S]).
- The good multilingual ones that are allowed weigh 1.2 to 2.3 GB. The time published is about 650 ms on a processor (2603.15599).
- Here [I]: skip them. Give the answering model 20 to 40 current facts and let it choose.

### B5. What embeddings cost on a Mac

**Models** [S huggingface.co file lists; sizes are files on disk]:

| Model | Dimensions | Full / int8 | Licence |
| --- | --- | --- | --- |
| granite-embedding-97m-multilingual-r2 (Apr 2026) | 384 | 195 / **98 MB** | Apache |
| multilingual-e5-small | 384 | 471 / 118 MB | MIT |
| paraphrase-multilingual-MiniLM-L12-v2 | 384 | 471 / 118 MB | Apache |
| multilingual-e5-base | 768 | 1.1 GB / 279 MB | MIT |
| arctic-embed-m-v2 | 768 | – / 311 MB | Apache |
| gte-multilingual-base | 768 | 611 MB / – | Apache |
| Qwen3-Embedding-0.6B | 1024 | 1.19 GB / – | Apache |
| bge-m3 | 1024 | 2.27 GB / – | MIT |
| potion-multilingual-128M (static word vectors) | 256 | 512 MB / – | MIT |
| EmbeddingGemma; Jina v3 and v5 | | | **Not allowed** (Gemma terms; non-commercial) |

- Best small candidate: granite-97m, 60.3 against 50.9 for e5-small on multilingual retrieval [V huggingface.co/blog/ibm-granite/granite-embedding-multilingual-r2].
- **Memory loaded and speed on Apple silicon: no published figure found. UNVERIFIED.** Memory cannot be much below the file size, so even int8 fills the 100 MB idle budget. A local model must load on demand and unload [I].
- Runtimes: `ort` 2.0.0-rc.15 (still a release candidate, wraps ONNX Runtime), `candle-core` 0.11.1, `fastembed` 8.0.0; all MIT or Apache [S crates.io].

**Apple's own** [S developer.apple.com; M]:

- `NLContextualEmbedding` (macOS 14 and later) has one model for 20 Latin-script languages, Spanish and English included: 512 dimensions, 256 tokens at most. The model files were **not on this Mac**; the system must download them first. I did not trigger that.
- It returns one vector per token, and Apple's page points to a different class for meaning similarity.
- That other class, `NLEmbedding`, has separate models: 640 dimensions for Spanish and 512 for English. They cannot be compared, so it cannot match Spanish questions to English facts.
- No retrieval benchmark found for either. Not a base to build on without an own test.

**Cloud prices**, per million tokens [S, vendors' pages]: OpenAI 3-small $0.02, 3-large $0.13; Voyage 4-lite $0.02, 4 $0.06, 4-large $0.12, first 200M free; Gemini embedding-2 $0.20, embedding-001 $0.15. Gemini's free tier may use the data to improve products. Cohere: UNVERIFIED. 50,000 facts of 30 tokens are 1.5M tokens: **about $0.03 once** at $0.02 [I]. Money is irrelevant; the costs are one network trip per question, and facts leaving the Mac to a provider the user may not have.

**Searching 50,000 vectors by brute force** in plain Rust, one thread, top 20 [M]:

| Vectors | Size | Median | 95th percentile |
| --- | --- | --- | --- |
| 5,000 × 384, float | 7 MB | 0.2 ms | 0.6 ms |
| 50,000 × 384, float | 77 MB | 2.4 ms | 7.2 ms |
| 50,000 × 384, **int8** | **19 MB** | **0.7 ms** | 1.8 ms |
| 50,000 × 768, int8 | 38 MB | 1.2 ms | 3.7 ms |

- The vectors were in memory and random. Reading 19 MB of blobs from SQLite first was not measured.
- Published for sqlite-vec 0.1.6, 100,000 × 384: 38.7 ms float, 2.0 ms binary [S coderdayton.github.io/SimpleVecDB/benchmarks, hardware unclear]. Another gives 67.8 ms on an M1 Pro [V, author of a rival].
- So **sqlite-vec is not needed at this size**: int8 blobs in a normal table and a short loop do the job, without a C extension that has not moved for seven months [I].

**FTS5 over 50,000 made-up facts of 16 words**, accents ignored [M]: file 8.9 MB; a two-word name 0.15 ms; eight ordinary words joined with OR 0.8 ms; eight of the **most frequent** words 61 ms median and 105 ms at worst. Drop stop words in both languages from the query.

## C. Relations

### C1. Error rates of graphs built by models

| Finding | Source |
| --- | --- |
| Open extraction, judged by people: precision .98 on simple text, .90 on harder text, but hundreds of relation names. Merged by a model to 200 to 225 names: .96 and .87. By clustering only: .72 and .50 | 2404.03868 [S] |
| Fixed schema against reference answers, GPT-4: F1 .78, .68 and .55 on three sets | same |
| Triples that fit the ontology: 63 to 68% when extracted freely and aligned later; 78 to 98% with the ontology in the prompt; **96 to 98% after a correction step by code and model**. Answers equal or better | 2605.29168 [S] |
| The strictest model gave far fewer facts (67,000 against 114,000) | same |
| Facts kept from a text: OpenIE 30%, GraphRAG 48%, KGGen 66 to 73% depending on the model | 2502.09956 [S-own], and a third-party run |
| From a model's own memory, no text: 19.5% false | 2507.05740 [S] |
| Outputs in the wrong format, small models: over 73% in one system, 2 to 9% in another | 2605.01386 (search extract) |

### C2. Does the graph help answers?

- Entity–relation graph against flat facts, recall@5: .912 against .905. With **a description on each entity: .933**. With links by similarity: **.842, worse** (2601.01280 [S]). On the larger set: .661, .706, .766 and .604.
- In answers, the graph won when the model then read whole sessions (.892 against .760) and lost when it read only the keys (.690 against .752). Same source.
- Mem0's graph version scored 54.7 against 53.0 in HaluMem. SoMem lost 0.9 without its graph.
- Graph memory won only on questions that cross areas (.653 against .629, 30 questions) and lost overall to full context (2604.21229 [S]).
- LinearRAG drops relations and keeps only "this text mentions this entity", citing wrong and inconsistent relations; it reports better results than graph methods with no model cost to build (2510.10114 [S-own]).
- Relations earn their cost in multi-hop questions: HippoRAG 2 above, and EvLink (2609.29695, average +2.4 recall@5 over graph baselines [S-own]).

### C3. What to do here [I]

- **Every fact links to its entities, untyped.** That is what the evidence supports, and `[[links]]` in Markdown give it for free.
- **A short fixed list of typed relations**, for the few questions that need them: works at, role, reports to, part of, customer of, works on, partner or family of. Give the list to the model, allow "other" with free text, and let code check the kinds (a person works at an organisation).
- Typed relations need dates more than anything else: jobs and roles change.
- No graph database. One table of links in SQLite answers one or two hops.
- Merges must be logged and reversible. No system studied offers it.

## D. Proposed shape, for the plan to argue with [I]

**Write**

1. Keep the source as it was, never edited.
2. Extract short, self-contained facts: names and dates resolved, one main entity, few fields, the source quoted.
3. Resolve entities: alias table, then fuzzy name, then who and when. On a tie, ask.
4. Fetch the current facts of that entity and let the model choose: add, same, or replaces. Code closes the old fact with a date.
5. Add a line of search words in the other language.
6. Mark the page as stale; rebuild it once, from current facts, when idle.
7. Code validates every edit (links, sources, dates) before it lands. SQLite is an index that can be rebuilt from the files.

**Read, by voice** (one model call)

1. Find the entities in the question by the same resolver.
2. Take their current facts, plus FTS5 results for the question's words in both languages.
3. Give the model 20 to 40 dated facts. It answers with sources, or says it does not know.

**Read, in Chat**: the same, plus a few rounds of search and opening pages.

**When to add embeddings**: if the own test set shows more than a few questions missed because the words differ. Start with int8 vectors in SQLite, computed by the user's cloud key or by a local model loaded on demand.

**The test set**: 100 to 200 questions, half in Spanish; at least a third with nicknames or misheard names, plus changed facts, facts about the past, and questions with no answer. Measure separately: entity found, fact in the top 20, answer right, stale fact shown.

## E. Still open

- Memory and speed of a small embedding model on Apple silicon: measure it.
- Quality of Apple's embedding for this use: needs a download and a test.
- Word search against hybrid on short bilingual facts about people: nobody has published it.
- Whether the source of Supermemory's engine is open: its repository lists apps, packages and skills; I did not find the engine confirmed.
- LoCoMo's known errors, Letta's archival memory and consumer assistants were not checked.
- 2605.01386, 2601.18642 and 2606.12945 were seen in search extracts, not read.
- "Not found" in A2 means I did not see it in what I read, not that it does not exist.
