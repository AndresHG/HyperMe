# Knowledge base (0.6): libraries, performance and a spike

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

Checked 22 December 2026. Read-only work: nothing compiled, installed, downloaded as a model or benchmarked. The spike in section 12 is designed, **not run**.

**How claims are marked.** SOURCED (link) means I read it there. EXTRACT means I saw it only in a search result, not on the page. COMPUTED means my arithmetic from sourced
inputs. ESTIMATE means arithmetic that also rests on an assumption I state. UNVERIFIED means I could not check it.
Every version, date, licence and download count comes from the crates.io API (`https://crates.io/crates/<name>`), and every star count and last push from the GitHub API
(`https://github.com/<owner>/<repo>`), read on 22 December 2026, unless another link is given.

---

## 1. Answer first

| Part | Reuse | Build | Why, in one line |
| --- | --- | --- | --- |
| 1 Full text | SQLite FTS5, already compiled in; `frostem` for Spanish stems | A stemmed copy of each fact in a second column | No new engine; published times at 100,000 documents are about 1 ms |
| 2 Vectors | Nothing at first | A plain scan over int8 vectors stored in SQLite, about 50 lines | 100,000 × 384 is 38 MB and a few ms; no index is needed |
| 3 Embeddings | Nothing in the first slice. If the test set asks: `model2vec-rs` with `blink-multilingual-64M`, then `ort` with a small transformer | A trait, and load on demand | Word search collapses between Spanish and English; small models do not |
| 4 Markdown | `pulldown-cmark` to read, `serde-saphyr` for front matter | Edits by replacing bytes; a check of modification times | No library rewrites a file and keeps the user's formatting; `notify` fails the licence rule |
| 5 Names | `strsim`, `aho-corasick`, the repo's own `fold` | The linking ladder | All three are in the tree; name models weigh 170 MB to 1.2 GB |
| 6 Extraction | `jsonschema`, the app's own provider layer | One hand-written schema | `rig` and `genai` would be a second provider layer |
| 7 Graph | SQLite tables and recursive queries | Two or three queries | A graph engine adds megabytes for one or two hops |
| 8 Frameworks | None | — | The mature ones are servers or Python; the small ones have no users |
| 9 Evaluation | The repo's own `hyperme-quality` | Recall, MRR and nDCG, about 60 lines | Python tools stay an optional cross-check |

**New crates for the first slice: three** (`frostem`, `pulldown-cmark`, `serde-saphyr`), all pure Rust, all within `deny.toml`. Models and native libraries: none.

**The finding most likely to change the plan.** In published tests, word search nearly ties with small models when question and text are both Spanish, and falls apart when they are
in different languages (section 4.3). So the choice about the language of facts (K-7) and the choice about embeddings (K-3) are one decision. If facts are kept in one language and the
question is searched with words in both, embeddings may stay out. Nobody has published a measurement of that trick, so the spike measures it.

---

## 2. Rules a library must pass

From `deny.toml`, `Cargo.toml` and `Cargo.lock` in the repository:

- **Licences allowed:** MIT, Apache-2.0 (also with the LLVM exception), BSD-2-Clause, BSD-3-Clause, Unicode-3.0. Exceptions exist only for named crates (MPL-2.0, Zlib, ISC, MIT-0).
- **Advisories:** `ignore = []`, with no `unmaintained` or `unsound` setting. The current default for both is `workspace`: only a **direct** dependency fails.
  SOURCED ([cargo-deny](https://github.com/EmbarkStudios/cargo-deny/blob/main/docs/src/checks/advisories/cfg.md)). This explains why CI is green with `paste` and `chrono` in the lock,
  both marked unmaintained ([paste](https://rustsec.org/advisories/RUSTSEC-2024-0436.html), chrono RUSTSEC-2026-0543). The comment in `deny.toml` ("unmaintained crates included")
  promises more than the check does. Worth a line to the owner of that file.
- **Rust version:** the workspace declares 1.90. `ort` 2.0.0-rc.15 declares 1.92 and `notify` 9.0.1 declares 1.91, so either would need a bump.
- **macOS 13** is the minimum. Several Apple features below need 14.
- **Already in the tree:** `rusqlite` 0.43 with bundled SQLite 3.54.1 (FTS5 on), `strsim` 0.11.1, `aho-corasick` 1.1.5, `regex`, `memchr`, `jsonschema` 0.63.2,
  `unicode-normalization`, `sha2`, `objc2` 0.6, `rmcp` 3.12, and `schemars` 1.2.3 through others.
- **Not in the tree:** `tantivy`, `notify`, `pulldown-cmark`, `comrak`, any YAML crate, `rayon`, `ndarray`, `petgraph`, `tokenizers`, `ort`.

---

## 3. Full-text index

| Candidate | Version, date | Releases in 12 months | Stars, downloads | Licence, `deny.toml` | Size | Risk |
| --- | --- | --- | --- | --- | --- | --- |
| **SQLite FTS5** through `rusqlite` | in tree 0.43; latest 0.44.0, 10 Dec 2026 | 9 | 4,630; 200M | MIT, public-domain SQLite. Pass | 0 added | Stemmer is English only |
| `tantivy` | 0.27.0, 17 Oct 2026 | 4 | 16,618; 25.5M | MIT. Pass on its own; full tree not run through the check | Python wheel 9.5 MB for two architectures | Second index folder and its own commits |
| `seekstorm` | 5.4.0, 14 Dec 2026 | 51 | 1,946; 58k | Apache-2.0 | not checked | Small user base, very fast churn |
| `bm25` | 2.3.2, 7 Sep 2025 | 0 | —; 10.4M | MIT | small | In memory only; no release for 15 months |
| `frostem` (stemmer) | 3.20261221.0, 22 Dec 2026 | 34 | **4**; 2.49M | BSD-3-Clause, no dependencies. Pass | small | One maintainer; users come through `tantivy` |
| `rust-stemmers` | 1.2.0, 17 Nov 2019 | 0 | 138; 50M | MIT or BSD-3-Clause. Pass | small | Seven years without a release |
| `fts5-snowball` (C) | last push May 2021 | 0 | 55 | BSD-3-Clause | small | Dead |

### Spanish: stems and accents

- FTS5's `porter` stemmer is for English only. `unicode61` strips accents with `remove_diacritics`; value 2 is the correct one. The `trigram` tokenizer matches parts of words.
  SOURCED ([SQLite](https://sqlite.org/fts5.html)).
- `rusqlite` has no API for a custom tokenizer ([issue 689](https://github.com/rusqlite/rusqlite/issues/689)). Writing one means unsafe C calls. **Avoid it: stem in Rust and store the
  stems in a second indexed column.** The query is stemmed the same way.
- Snowball's own word list shows what it does. It joins *reunión / reuniones*, *contrató / contrato*, *decidió / decidido*, *precio / precios*. It does **not** join *decidir / decisión*,
  *acordó / acuerdo* or *dijo / decir*. SOURCED ([data](https://github.com/snowballstem/snowball-data/tree/main/spanish)).
- Losing accents rarely hurts it: of 581 accented words whose accent-free form is also in that list, 516 (89%) reach the same stem once accents are folded. COMPUTED from the same data.
- **A trap: ñ.** The repo's `fold` in `crates/hyperme-core/src/dictionary.rs` keeps ñ on purpose ("año" is not "ano"). FTS5's `remove_diacritics` strips it. Fold in Rust before
  inserting and set `remove_diacritics 0`, so both sides follow one rule.
- How much stemming improves Spanish search: I found no figure I could open. UNVERIFIED.

**Conclusion: reuse FTS5 and `frostem`; build the stemmed column.** `tantivy` is faster (section 11), but the gain is a millisecond or so at this size, and it would add a second store to keep
in step with SQLite. Keep the stemmer behind one function so `rust-stemmers` can replace it. Add a trigram table only if partial names prove to be missed.

---

## 4. Vector search

| Candidate | Version, date | Stars, downloads | Licence | Weight | Verdict |
| --- | --- | --- | --- | --- | --- |
| **Own scan** over BLOBs | — | — | — | 0 | Enough up to 100,000 |
| `sqlite-vec` | 0.1.9, 31 Mar 2026; alpha 18 May | 8,315; 5.1M | MIT or Apache-2.0 | 0.2 MB | Second choice |
| SQLite `vec1` | 0.7 in July 2026 (EXTRACT) | official SQLite project | not checked | one C file | Watch |
| `sqlite-vector` (sqliteai) | C, not on my crates list | 1,250 | Apache-2.0 | small | Watch |
| `usearch` | 2.26.6, 25 Oct 2026 | 4,437; 2.0M | Apache-2.0 | 0.5 MB wheel, C++ | More than needed |
| `hnsw_rs` | 0.3.5, 9 Oct 2026 | 258; 1.75M | MIT or Apache-2.0 | pure Rust | More than needed |
| `arroy` | 0.9.0, 22 Oct 2026 | 315; 575k | MIT | adds LMDB | A second store |
| `lancedb` | 0.42.1, 30 Nov 2026 | 12,119; 3.2M | Apache-2.0 | **80.7 MB** wheel | Too heavy |
| `qdrant-edge` | 0.10.0, 21 Dec 2026 | 36,137 (whole project); 32k | Apache-2.0 | 12.5 MB wheel | Too heavy, new |
| `simsimd`, now `numkong` | 7.8.7, 1 Nov 2026 | 1,926; 656k | Apache-2.0 | 0.8 MB wheel, C | Only if the plain scan is slow |

- `sqlite-vec` says "pre-v1, so expect breaking changes". SOURCED ([README](https://github.com/asg017/sqlite-vec)). Its last push was 18 May 2026, with 269 open issues and an issue asking if it is
  still maintained (226).
- `qdrant-edge` brings `bincode` 1.3 and `serde_cbor`, both with unmaintained advisories, and `lancedb` brings `chrono`. As indirect dependencies they would pass today's check, but they are a cost.
- **Precedent.** `akitaonrails/ai-memory`, the largest Rust project of this kind (17,233 stars, MIT), stores packed vectors in SQLite and scans them. It would add `sqlite-vec` only past
  roughly 5,000 to 10,000 pages, or when search takes 150 to 250 ms. SOURCED ([policy](https://github.com/akitaonrails/ai-memory/blob/main/docs/vector-backend-policy.md)).

**Joining word and vector results.** Reciprocal rank fusion needs no tuning, and Elastic measured +18% nDCG@10 over BM25 alone; a weighted sum did better on average but less evenly.
EXTRACT ([Elastic](https://www.elastic.co/blog/improving-information-retrieval-elastic-stack-hybrid)). Bruch and others argue that a tuned weighted sum is better and more robust.
EXTRACT ([paper](https://arxiv.org/abs/2210.11934)). Start with rank fusion, about 20 lines, and k = 60.

**Conclusion: build the scan, reuse nothing yet.** This is a justified exception to "library first": the job is a dot product in a loop, and the natural library is unfinished and quiet.

---

## 5. Embeddings

### 5.1 Ways to run a model on the Mac

| Runtime | Version, date | Stars, downloads | Licence | Weight | Notes |
| --- | --- | --- | --- | --- | --- |
| **`model2vec-rs`** (static) | 0.6.1, 12 Dec 2026 | 248; 811k | MIT, given as a file, so the check must detect the text (UNVERIFIED) | 3.4 MB wheel | Table lookup, no neural network. Use `local-only` and `fancy-regex` to avoid downloads and a C library |
| **`ort`** (ONNX Runtime) | 2.0.0-rc.15, 19 Oct 2026 | 2,663; 32.4M | MIT or Apache-2.0 | runtime 22.5 MB wheel, 38.7 MB archive | Still a release candidate; needs Rust 1.92 |
| `fastembed` | 8.0.0, 16 Dec 2026 | 1,076; 7.6M | Apache-2.0 | `ort` plus `tokenizers` | Pins an exact `ort`; default features download files |
| `candle` | 0.11.1, 31 Oct 2026 | 21,589; 14.2M | MIT or Apache-2.0 | pure Rust | No native library; speed on these models not found |
| `llama-cpp-2` | 0.1.161, 3 Nov 2026 | 690; 2.5M | MIT or Apache-2.0 | C++ | Better suited to large models |
| `mlx-rs` | 0.34.0, 4 Nov 2026 | 400; 318k | MIT or Apache-2.0 | 46.7 MB Metal wheel | Heavy |
| Apple `NLContextualEmbedding` | system | — | system | 0 in the app | Needs macOS 14; see below |

**Apple's model is not the default choice.** It needs macOS 14 and downloads its files on request, and Apple points to a different class, `NLEmbedding`, for comparing meaning.
SOURCED ([Apple](https://developer.apple.com/documentation/naturallanguage/nlcontextualembedding)). The only comparison I found, with 10 queries, had it well behind MiniLM (EXTRACT; the page was
closed). Its vector size is reported as both 512 and 768. UNVERIFIED.

### 5.2 Models that fit

| Model | Licence | Dimensions | Files | Notes |
| --- | --- | --- | --- | --- |
| **[blink-multilingual-64M](https://huggingface.co/minishlab/blink-multilingual-64M)** | MIT | 256 | 256 MB, about 64 MB as int8 (COMPUTED); tokenizer 11.6 MB | Static; 8 Dec 2026, two weeks old |
| [bekko a8m](https://huggingface.co/hotchpotch/bekko-embedding-v1-a8m) | MIT | 384, can be cut to 64 | 130 MB; tokenizer 34 MB | One author, August 2026; no prefixes needed |
| [bekko a25m](https://huggingface.co/hotchpotch/bekko-embedding-v1-a25m) | MIT | 384 | 199 MB | Same author |
| [multilingual-e5-small](https://huggingface.co/intfloat/multilingual-e5-small) | MIT | 384 | 118 MB int8, 470 MB full; tokenizer 17 MB | The proven one: 10.5M downloads a month. Needs `query:` and `passage:` |
| [granite-97m-r2](https://huggingface.co/ibm-granite/granite-embedding-97m-multilingual-r2) | Apache-2.0 | 384 | 98 MB int8 | IBM, April 2026 |
| [voyage-4-nano](https://huggingface.co/voyageai/voyage-4-nano) | Apache-2.0 | 256 to 2,048 | 340M parameters, about 340 MB as int8 (COMPUTED) | Shares its vectors with Voyage's cloud models |
| [shimmer-multilingual](https://huggingface.co/minishlab/shimmer-multilingual) | MIT | sparse | 26 MB; tokenizer 7.4 MB | A word-search replacement; 16 Dec 2026; not cross-language |

Ruled out: jina v3 and v5 (non-commercial licence), EmbeddingGemma (Gemma licence, gated), and bge-m3 on device (2.27 GB).

### 5.3 Scores in Spanish and across languages

nDCG@10 × 100, from the [MTEB results repository](https://github.com/embeddings-benchmark/results). SOURCED. "es→en" is a Spanish question over English text.

| Model | Belebele es→es | es→en | en→es | MLQA es→es | es→en | en→es | MIRACL es |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **BM25 (word search)** | 88.9 | **35.9** | **23.9** | 64.2 | **27.9** | **27.4** | 26.0 |
| blink-multilingual-64M | 84.7 | 80.2 | 78.2 | 58.6 | 55.5 | 55.2 | 26.6 |
| bekko a8m | 91.5 | 90.3 | 89.5 | 69.1 | 68.8 | 68.2 | 46.6 |
| bekko a25m | 92.3 | 91.6 | 91.3 | 70.2 | 70.4 | 69.4 | 51.8 |
| multilingual-e5-small | 92.7 | 89.7 | 87.0 | 70.2 | 66.7 | 65.2 | 53.0 |
| granite-97m-r2 | 90.0 | 87.9 | 86.2 | 62.4 | 62.5 | 59.1 | 48.6 |
| OpenAI 3-small (cloud) | 92.6 | 94.1 | 92.9 | 68.0 | 71.2 | 67.0 | not found |
| gemini-embedding-001 (cloud) | 96.6 | 96.4 | 96.2 | 79.8 | 80.5 | 76.0 | 57.5 |
| Cohere multilingual v3 (cloud) | 95.2 | 95.2 | 92.9 | 73.0 | 73.9 | 71.2 | 56.3 |

How to read it: within Spanish, word search is close on two of the three sets and far behind on MIRACL. Across languages it loses 36 to 65 points. These sets are encyclopedia-style passages, **not**
short facts full of names, where shared names help word search. So the real gap for us is probably smaller. That is a guess.

### 5.4 Embeddings in the cloud

| Provider | Price per million tokens | 100,000 facts of 30 tokens |
| --- | --- | --- |
| OpenAI 3-small / 3-large ([prices](https://developers.openai.com/api/docs/pricing)) | $0.02 / $0.13 | $0.06 / $0.39 |
| Voyage 4-lite / 4 / 4-large ([prices](https://docs.voyageai.com/docs/pricing)) | $0.02 / $0.06 / $0.12, first 200M free | $0.06 / $0.18 / $0.36 |
| Google embedding-001 / 2 ([prices](https://aistudio.google.com/docs/pricing)) | $0.15 / $0.20 | $0.45 / $0.60 |
| bge-m3 through [OpenRouter](https://openrouter.ai/baai/bge-m3) | $0.01 (EXTRACT) | $0.03 |
| Cohere, Mistral | price not on the pages I opened | — |

Costs are COMPUTED. Voyage offers 256 to 2,048 dimensions, 1,024 by default ([docs](https://docs.voyageai.com/docs/embeddings)). OpenAI's 1,536 and 3,072 are from memory. UNVERIFIED.
Price is not the obstacle: every fact, and every question, would go to a provider. That is a new flow of personal data, and so the owner's decision.

**Conclusion: no embeddings in the first slice; keep a trait.** If the test set asks for them, try blink first (no neural runtime), then e5-small or bekko a8m through `ort`, downloaded only
if the user turns it on, loaded for the query and dropped after. Do not keep a model in memory: 64 MB of blink alone would use most of the 100 MB idle budget.

---

## 6. Markdown, front matter and watching files

| Candidate | Version, date | Stars, downloads | Licence, `deny.toml` | Verdict |
| --- | --- | --- | --- | --- |
| **`pulldown-cmark`** | 0.13.6, 30 Oct 2026 | 2,778; 254M | MIT. Pass | Has wikilinks, YAML blocks and byte offsets for every event (read in its source) |
| `comrak` | 1.4.0, 9 Dec 2026 | 1,763; 12.5M | BSD-2-Clause, but `finl_unicode` includes **Unicode-DFS-2016: fails** without an exception | Its writer normalises the file |
| `markdown` | 1.0.0, Apr 2025 | 1,605; 22M | MIT | No release for 20 months |
| **`serde-saphyr`** | 3.1.0, 13 Dec 2026 | 265; 34.4M | MIT or Apache-2.0. Pass | Active, limits on hostile input; mostly one author |
| `saphyr` | 0.4.1, 25 Nov 2026 | 343; 4.7M | MIT or Apache-2.0 | Lower level |
| `yaml-rust2` | 0.13.2, 21 Nov 2026 | not checked; 88.5M | MIT or Apache-2.0 | Good fallback, no serde |
| `serde_yaml` | 0.9.34, Mar 2024 | — | — | Deprecated by its author |
| `serde_yml` | — | — | — | **Fails**: unsound, [RUSTSEC-2025-0068](https://rustsec.org/advisories/RUSTSEC-2025-0068.html) |
| `serde_yaml_ng`, `serde_norway` | 2024 | 115; 38M, 61; 31M | MIT for the first | No release for two years |
| `yaml-edit` | 0.3.6, 31 Oct 2026 | **12**; 586k | Apache-2.0 | Keeps formatting, but one person's small project |
| `notify` | 9.0.1, 19 Dec 2026 | 3,508; 234.6M | **CC0-1.0: fails**; needs Rust 1.91 | Would need an exception |

**Rewriting safely.** No candidate reads a Markdown file and writes it back unchanged. So never write out a parsed tree. Instead:

1. Read the bytes and remember size, modification time and hash.
2. Find the byte range of the one line or front-matter key to change.
3. Replace only that range. Everything else stays identical, byte for byte.
4. Check the file has not changed since step 1; if it has, start again.
5. Write to a temporary file in the same folder and rename it over the original.
6. If the front matter does not parse, do not write. Show the user the file.

Obsidian requires quotes around links inside front matter (EXTRACT, [help](https://help.obsidian.md/properties)), so our writer must add them. Fact lines are our own format; a small line reader
finds them, and `pulldown-cmark` is needed only for what the user wrote freely and to skip code blocks. **If the spec has no free-text parsing, leave `pulldown-cmark` out too.**

**Watching or checking.** A watcher runs all the time and `notify` fails the licence rule. Checking each file's time and size before a read costs nothing when idle. Published hints for the cost per file:
about 2 µs in a Rust file server on an internal SSD (200 entries in 410 µs, SOURCED, [rshs](https://docs.rs/crate/rshs/0.9.2/source/docs/benchmark-report.md)), and about 45 µs in an older Apple forum
report (EXTRACT, [thread](https://developer.apple.com/forums/thread/849637)). For 5,000 files that is **10 to 225 ms**, too wide to rely on, so the spike measures it.

**Conclusion: reuse `serde-saphyr` and, if needed, `pulldown-cmark`; build the byte edits and the time check.**

---

## 7. Names: linking and duplicates

| Candidate | Version, date | Stars, downloads | Licence | Verdict |
| --- | --- | --- | --- | --- |
| **`strsim`** | 0.11.1, Apr 2024 | 499; 1.44B | MIT | In the tree. Jaro-Winkler for "did you mean" |
| **`aho-corasick`** | 1.1.5 | 1,324; 1.6B | MIT or Unlicense | In the tree. Finds every known name in one pass over a transcript |
| `daachorse` | 5.1.0, 18 Oct 2026 | 290; 19.5M | MIT or Apache-2.0 | Faster at huge lists; not needed |
| `rapidfuzz` | 0.5.0, Dec 2023 | 77; 14.1M | MIT | Three years without a release |
| `nucleo-matcher` | 0.3.1, Feb 2024 | 1,537; 12.6M | **MPL-2.0: fails** | For typing in a picker, not linking |
| `rphonetic` | 4.0.5, 21 Dec 2026 | 18; 2.0M | Apache-2.0 | No Spanish algorithm |
| `splink` (Python) | 5.0.0, 28 Sep 2026 | 2,645 | MIT | For millions of rows; needs DuckDB |
| `gline-rs` (GLiNER) | 1.1.0, 5 Aug 2026 | 176; 203k | Apache-2.0 | Pins an old `ort`; model below |

- `aho-corasick` ignores case only for ASCII. Fold the text and the names first, and check word boundaries yourself, or "Ana" will match inside "mañana".
- GLiNER models that know Spanish: `gliner-x-small` 173 MB quantised, `gliner_multi-v2.1` 1,156 MB (Hugging Face file sizes). `gline-rs` reports 6.67 texts a second on an Intel i9 processor.
  SOURCED ([README](https://github.com/fbilhaut/gline-rs)). The extraction call already finds new names, so a second model earns nothing.
- For misheard names, a few Spanish sound rules (b/v, silent h, ll/y, c/z/s, g/j) as **candidates only** are about 40 lines. Add them only if experiment E4 in the benchmark plan shows missed names.

**Conclusion: reuse the three things in the tree; build the ladder** (exact, folded, alias, then ask). A close spelling proposes; it never links by itself.

---

## 8. Extraction with structured output

| Candidate | Version, date | Stars, downloads | Licence | Verdict |
| --- | --- | --- | --- | --- |
| **App's provider layer** + `jsonschema` | in tree 0.63.2; latest 0.67.0 | 846; 155M | MIT | Already used, tested and behind a trait |
| `schemars` | 1.2.3, 12 Oct 2026 | 1,444; 805M | MIT | Optional: makes the schema from Rust types |
| `rig-core` | 0.47.2, 2 Dec 2026 | 9,520; 5.7M | MIT | An agent framework, which the project rules out |
| `genai` | 0.7.7, 3 Dec 2026 | 981; 825k | MIT or Apache-2.0 | A second provider layer |
| `async-openai` | 0.43.0, 1 Nov 2026 | 2,050; 13M | MIT | One provider's API |
| `instructor-ai` | 0.1.8, 2024 | — | — | Abandoned |

**Conclusion: reuse what is there; hand-write one schema.** `rig` released 28 times and `genai` 80 times in a year, so either would mean constant upgrades for work the app already does. Validation must go
beyond the schema: the quoted words must exist in the source, and names must match known ones. That part is ours in any case.

---

## 9. Graph and whole frameworks

| Candidate | Version, date | Stars, downloads | Licence | Verdict |
| --- | --- | --- | --- | --- |
| **SQLite recursive queries** | in tree | — | — | One or two hops over an indexed link table |
| `petgraph` | 0.8.3, Sep 2025 | 4,090; 702M | MIT or Apache-2.0 | Only for real graph algorithms |
| LadybugDB (`lbug`) | 0.24.0, 20 Dec 2026 | 2,037; 1.3M | MIT | C++, 6.3 MB wheel; the fork that follows Kuzu, whose crate last shipped in October 2025 |
| `oxigraph` | 0.5.14, 9 Dec 2026 | 2,129; 1.25M | MIT or Apache-2.0 | RDF, a different model |
| `cozo` | 0.7.6, 2023 | — | **MPL-2.0: fails** | Stopped |
| `surrealdb` | 4.1.3 | — | non-standard licence: fails | Whole database |

**Graph: reuse SQLite.** At 100,000 facts the links are a table of a few hundred thousand short rows.

| Framework | What it is | Usable inside the app? |
| --- | --- | --- |
| [ai-memory](https://github.com/akitaonrails/ai-memory) (akitaonrails) | Rust, MIT, 17,233 stars. Markdown is the truth; SQLite FTS5, names, link neighbours and optional vectors, joined by rank fusion | No: a server program. **The closest design to ours; read it** |
| [qmd](https://github.com/tobi/qmd) | TypeScript, MIT, 32,204 stars. Word search, vectors and a local model to re-rank | No: Node; loads gigabyte-class models |
| [basic-memory](https://github.com/basicmachines-co/basic-memory) | Python, **AGPL-3.0**, 5,050 stars | No. Ideas only, never code |
| mem0, graphiti, cognee, letta | Python, 25,000 to 71,000 stars | No: Python services |
| `memvid-core` | Rust, Apache-2.0, 46k downloads | Its own file format, not Markdown |
| `sqlite-memory` (sqliteai) | C, Apache-2.0, 135 stars | Young |
| `alaya`, `memori`, `rustmem`, `femind`, `codemem` | Rust crates, 33 to 1,200 downloads | No users to speak of |

`ai-memory` chose the same parts as this note: `rusqlite`, `pulldown-cmark`, `serde-saphyr`, `schemars`, and brute-force vectors
(SOURCED, its [Cargo.toml](https://github.com/akitaonrails/ai-memory/blob/main/Cargo.toml)). It differs in using `notify` 8 and `candle`. Its FTS5 setup has no Spanish stemming in the first
migration, so our stemmed column has no precedent there.

**Conclusion: no framework; borrow ideas from `ai-memory`** and record it in `NOTICE.md` if any code is taken.

---

## 10. Evaluation tools

| Tool | Version, date | Stars | Licence | Fit |
| --- | --- | --- | --- | --- |
| **`hyperme-quality`** (this repo) | — | — | — | Already runs sets and writes reports; add the metrics here |
| [ranx](https://github.com/AmenRa/ranx) | 0.3.21, Aug 2025 | 714 | MIT | Best cross-check of our metrics; Python with numba |
| [inspect_ai](https://github.com/UKGovernmentBEIS/inspect_ai) | 0.3.298, 16 Dec 2026 | 3,606 | MIT | Best choice if model judges outgrow our own runner |
| [ragas](https://github.com/explodinggradients/ragas) | 0.4.4, 14 Nov 2026 | 16,661 | Apache-2.0 | Sends anonymous usage data by default |
| [deepeval](https://github.com/confident-ai/deepeval) | 4.2.4, 22 Sep 2026 | 20,394 | Apache-2.0 | Tied to a hosted product; telemetry not checked |
| [promptfoo](https://github.com/promptfoo/promptfoo) | 0.128.0, 13 Dec 2026 | 28,718 | MIT | Node; now part of OpenAI, which is also one of the providers under test |
| `ir_measures`, `pytrec_eval` | — | 106, 355 | Apache-2.0 for the first | Older cross-checks |

**Conclusion: build the metrics in Rust** (recall@k, MRR, nDCG: about 60 lines) and check them once against ranx on the same file. The judge is one more call through the app's provider layer.

---

## 11. Performance

### 11.1 Sizes from first principles (COMPUTED)

Raw bytes for the vectors alone:

| Dimensions | Form | 1,000 facts | 10,000 | 100,000 |
| --- | --- | --- | --- | --- |
| 256 (blink) | f32 | 1.02 MB | 10.2 MB | 102.4 MB |
| 256 | int8 | 0.26 MB | 2.6 MB | 25.6 MB |
| 384 (e5-small, bekko, granite) | f32 | 1.54 MB | 15.4 MB | 153.6 MB |
| **384** | **int8** | **0.38 MB** | **3.8 MB** | **38.4 MB** |
| 384 | 1 bit | 0.05 MB | 0.48 MB | 4.8 MB |
| 1,024 (Voyage) | int8 | 1.02 MB | 10.2 MB | 102.4 MB |
| 1,536 (OpenAI small) | f32 | 6.1 MB | 61.4 MB | 614.4 MB |

These can stay on disk and be read for each query, so idle memory need not grow.

### 11.2 Time and size at our three scales

No source measured **short facts** at these sizes on an Apple M1 Pro. Every figure below comes from another size or machine, or is an estimate.

| Measure | 1,000 | 10,000 | 100,000 | Basis |
| --- | --- | --- | --- | --- |
| FTS5 query | under 1 ms | under 1 ms | 0.2 to 1 ms typical; 25 ms worst case seen | ESTIMATE from the runs below |
| FTS5 build | under 10 ms | under 0.1 s | 0.2 to 2 s | ESTIMATE, scaled in proportion |
| FTS5 index size | 0.15 MB | 1.5 MB | 15 MB, and as much again for the stemmed column | ESTIMATE: 100 bytes a fact × 1.5, the ratio in run C |
| `tantivy` query | under 0.1 ms | under 0.1 ms | 0.06 ms | Run A |
| Vector scan, 384 f32 | 0.05 to 0.1 ms | 0.5 to 1 ms | **5 to 10 ms** | ESTIMATE from `sqlite-vec`, below |
| Vector scan, 384 int8 | less | less | not derived | No published M1 figure; the spike measures it |

**Published runs used:**

| Run | Data and machine | Result |
| --- | --- | --- |
| A [in-process search](https://github.com/jhagerer/in-process-search-benchmarks) | 100,000 documents × 60 words, Linux x86, 4 processors, Python | FTS5: build 1.67 s, query 1.06 ms. `tantivy`: 0.58 s, 0.062 ms. One run on a shared machine |
| B [Syrinx](https://github.com/Fledge-Software/Syrinx-app/issues/52) | 100,000 web pages, Windows, 24 processors | Slowest query p95: FTS5 24.8 ms, `tantivy` 2.3 ms. Peak memory: 382 and 562 MB. FTS5 was faster at adding 1,000 at a time. Very common words: FTS5 200 to 300 ms |
| C [dadops](https://dadops-site.pages.dev/blog/sqlite-fts-vs-rapidfuzz) | 500,000 short product names, 15 MB, 4 virtual processors | FTS5 0.12 to 0.18 ms, build 0.85 s, +23 MB. Trigram 0.45 to 0.53 ms, 2.1 s, +38 MB. The post contradicts itself on another figure |
| D [Search Benchmark Game](https://github.com/quickwit-oss/search-benchmark-game) | English Wikipedia, Ryzen 9800X3D | `tantivy` top 10: median 0.26 ms, p95 2.6 ms (COMPUTED from its results file) |
| E [sqlite-vec](https://alexgarcia.xyz/blog/2024/sqlite-vec-stable-release/index.html) | Author's Mac mini, 2024 | 1,000,000 × 128: 17 ms from memory, 33 to 35 ms from its table. 100,000 × up to 1,024 from disk: under 75 ms |
| F [sqlite-vector](https://github.com/sqliteai/sqlite-vector) | 1,000,000 × about 768, Apple M5 Pro | int8 in memory 37.6 ms with 740 MB; streamed 114 ms with 30 MB; full scan 484 ms |

Run C is the closest to our data: short texts. Vector estimate: run E does 128M multiplications in 17 to 35 ms; 100,000 × 384 is 38.4M, so 5 to 10 ms.

### 11.3 Speed of the models

| Model | Published speed | Machine |
| --- | --- | --- |
| blink-8M through `model2vec-rs` | 1.13M texts/s on one thread; loads in 30 ms | Apple M3 Pro ([README](https://github.com/MinishLab/model2vec-rs)). A smaller sibling of the multilingual one |
| bekko a8m | 76 texts/s PyTorch CPU, 297 OpenVINO CPU, 592 GPU | Apple M4 Max ([paper](https://arxiv.org/abs/2607.25180)) |
| multilingual-e5-small | 200 texts/s PyTorch CPU, 370 GPU | same |
| granite-97m-r2 | 286 texts/s GPU | same |

Those are batches of 64 texts of up to 512 tokens. Time for **one short question** is not published. At 76 to 300 texts a second, first-time indexing of 10,000 facts takes roughly half a minute to
2 minutes, and less for short facts (ESTIMATE).

---

## 12. What nobody has published, and a cheap spike

### 12.1 Gaps that would change a choice

| # | Unknown | What it could change |
| --- | --- | --- |
| G1 | Cross-language recall on **short facts with names**, with and without query words in both languages | Embeddings in or out (K-3), and the language of facts (K-7) |
| G2 | What the Spanish stemmed column adds | Whether `frostem` is worth a crate |
| G3 | Memory after a model is dropped: does it return to the system? | Whether a model can live in the app or needs a helper process |
| G4 | Time for one question, model load included, on an M1 | Static model or transformer |
| G5 | Scan time for f32 and int8 on an M1 | Own scan or `sqlite-vec` |
| G6 | FTS5 on 1,000, 10,000 and 100,000 short facts through `rusqlite` | Expected to confirm FTS5 |
| G7 | Time to check 1,000 to 10,000 files on APFS | Time check or a watcher |
| G8 | Real growth of the app with each crate | Any of the above |

### 12.2 The data

A Python script with a fixed seed and only the standard library. Everything is invented.

- **World:** 300 people (Spanish and English names, 10% sharing a first name), 80 companies, 60 projects.
- **Facts:** 40 templates, each written by hand in Spanish and in English (role, decision, price, date, preference, commitment, blocker, relation), 8 to 25 words, with 3 to 5 wordings each.
  Sizes 1,000, 10,000 and 100,000. Names follow a skewed distribution: a few people have hundreds of facts.
- **Questions:** 600, each with its known right facts: 150 es→es, 150 en→en, 150 es→en, 150 en→es. Each group has three kinds of 50: names the person; a paraphrase **without** the name; an inflected
  form (*contrató* against *contrato*).
- **Query words in both languages:** a fixed list written by hand once per template, standing in for the model's translation. A second list with 20% of the words wrong shows how fragile the trick is.
- **Limit:** templates are easier than life. The spike compares options; it does not predict real quality. Experiment E8 in [tests.md](tests.md) stays the judge.

### 12.3 Measurements and bars

Bars are my proposals. Times are p50 and p95 over 600 queries after a warm-up; also record the first, cold query.

| # | Measure | Sizes | Pass bar | If it fails |
| --- | --- | --- | --- | --- |
| S1 | FTS5 query p95, with and without the stemmed column | 1k, 10k, 100k | ≤ 10 ms at 100k | Try `tantivy` |
| S2 | FTS5 build from nothing; size on disk; adding one fact | same | ≤ 10 s, ≤ 60 MB, ≤ 5 ms | Index one column only |
| S3 | Recall@10 per direction: plain, + stems, + both-language words | 10k | Stems: ≥ 3 points on inflected questions | Leave `frostem` out |
| S4 | Recall@10 of blink, bekko a8m and e5-small, alone and joined with words | 10k | Joined beats S3's best by **≥ 5 points** on cross-language questions, the bar E8 already uses | No embeddings in 0.6 |
| S5 | Scan of random vectors, f32 and int8, 256 and 384 | 1k, 10k, 100k | ≤ 15 ms p95 at 100k | `sqlite-vec` or `numkong` |
| S6 | int8 against f32: overlap of the top 10 | 10k real vectors | ≥ 95% | Store f32 |
| S7 | Model load, one question, 100 questions | — | ≤ 300 ms load, ≤ 50 ms a question | Static model only |
| S8 | Resident memory before load, loaded, and 10 s after drop, five rounds | — | ≤ 10 MB left, no growth | Run the model in a helper process |
| S9 | Checking time and size of every file, warm and cold | 1k, 5k, 10k files | ≤ 50 ms warm for 5,000 | Check only the files a query touches |
| S10 | Size of a stripped release binary with and without each crate | — | ≤ 3 MB for the first slice | Drop the largest |

**Uncertainty.** With 150 questions in one direction, a recall near 80% carries about ± 6.4 points; the 300 cross-language questions together carry about ± 4.5 (COMPUTED). Compare options on the same
questions, pair by pair, with a bootstrap. A gain of 5 points that the interval does not support means more questions, not a decision.

### 12.4 The lightest way to run it

| Step | Covers | How | Processor time | Disk | Download |
| --- | --- | --- | --- | --- | --- |
| 1 | S1, S2, S3, S9 | Python and its own `sqlite3`; no compiler. Stems from a small Snowball package | 2 to 5 min | under 300 MB | under 1 MB |
| 2 | S4, S6 | Python with `onnxruntime`, `tokenizers`, `numpy` and `model2vec`, **10,000 facts only** | 5 to 15 min | about 1.2 GB | about 620 MB |
| 3 | S5, S7, S8, S10 | One throwaway Rust crate outside the workspace, release build, two jobs | 5 to 15 min, mostly compiling | 1 to 3 GB | about 100 MB |

All processor times are ESTIMATES. The step 2 download is blink 268 MB, bekko 165 MB, e5-small 135 MB, and the Python packages about 50 MB.

- **Where.** S3, S4 and S6 are about quality and give nearly the same answer on any computer: run them on a hosted Linux machine. S5, S7, S8 and S9 need Apple hardware; run them on a hosted macOS
  machine first, and once on the owner's Mac only in a slot the coordinator gives, with `nice -n 19` and two threads.
- **Check first** that Python's `sqlite3` has FTS5, and note its SQLite version: it will differ from the app's 3.54.1.
- **Order.** Step 1 alone settles G2, G6, G7 and half of G1. If words in both languages bring cross-language recall within 5 points of same-language recall, **stop: steps 2 and 3 are not needed.**
- **Clean up** the models and the build folder at the end. Keep only numbers, in `docs/results/`.

---

## 13. Risks to carry into the spec

1. **`frostem` has 4 stars.** Its downloads come from `tantivy`. It is generated from Snowball's own sources and has no dependencies, so replacing it is cheap.
2. **`serde-saphyr` is mostly one person's work** (853 of about 920 commits by the leading contributors) and reached version 3 quickly. `ai-memory` uses it too. Keep YAML behind one function.
3. **blink and shimmer are two weeks old**, and bekko four months. e5-small is the safe choice if maturity matters more than size.
4. **MTEB scores are not our data.** Several come from the models' own authors.
5. **Common words are FTS5's weak spot** (run B: 200 to 300 ms). Limit by person or project before searching, and drop very common words from the query.
6. **User text in an FTS5 query must be quoted**, or words such as `AND` and characters such as `-` change its meaning.

## 14. Not checked

- SQLite's `vec1` pages: the fetch tool could not read them, so they were not read. Its facts come from search extracts.
- `deny.toml` was read, not run, against any candidate. The full dependency trees of `tantivy`, `ort` and `model2vec-rs` were not checked licence by licence.
- App size: Python wheel sizes stand in for the real growth. S10 measures it.
- The effect of Spanish stemming in the CLEF papers: the one I tried was behind a bot check.
- Prices for Cohere and Mistral embeddings; batch and minimum charges anywhere.
- Whether macOS 26 or later offers an embedding API better than `NLContextualEmbedding`.
- Windows and Linux builds of any candidate.
