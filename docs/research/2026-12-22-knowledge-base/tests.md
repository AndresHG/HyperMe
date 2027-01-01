# Knowledge base (0.6): test and benchmark plan

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

22 December 2026. Research plus a proposal. No repository was changed and no paid model was called.
It extends section 7 of the first round of the proposal (commit `08154fe`), called **KB-research** here: K-numbers and design letters are that version's, and
uses its design A (Markdown folder, SQLite index, one extraction call per source, quote guard, slice).

**How claims are marked.** **SOURCED** = I opened the page or the paper on 22 December 2026; the link
follows. **UNVERIFIED** = from memory or a search extract only, with a link if there is one.
**PROPOSAL** = my judgement, for the owner to change. Repository facts name the file.

---

## 1. In plain words

1. **No public benchmark fits.** None combines meetings, Spanish and English, facts filed under people
   and projects, misheard names, and "did it land on the right page". We need our own set, in which every
   person and company is invented. Public sets give us metrics, warnings and a few outside checks.
2. **Test each stage alone and then the chain.** A single "answers right" score hides where it broke.
   Existing systems lose most facts at extraction and update, before any search happens
   (HaluMem: most systems under 60% recall; section 3.1).
3. **Two errors matter more than the rest:** a fact on the wrong person, and an old fact given as
   current. They are gates with a limit. The others are scores to improve.
4. **Criticality has to earn its place.** I found no public set of work facts with human importance labels, and one paper
   shows that "important in general" does not predict "needed for this question". Test the model's rating
   against a trivial rule (decisions, commitments, dates and money are critical). If the model does not
   clearly win, drop the model's rating and keep the rule.
5. **Size honestly.** With 250 test questions we can see a difference of about 8 points, not 3. The rule:
   below that, it is a tie, and the simpler or cheaper option wins.
6. **Cost:** about USD 355 for everything here, USD 530 with a 50% margin. The pilot is now apart ([pilot.md](pilot.md), about USD 4 to 5)
   (section 9). People's time is the scarcer cost: about 17 hours of checking, of which 2 to 3 must be
   the owner's.
7. **Start with the pilot**, now on the owner's own work data ([pilot.md](pilot.md)), not two invented worlds. It decides whether the rest is worth running.

---

## 2. What we already have, and reuse

| Piece | Where | Reuse |
| --- | --- | --- |
| Set folders with a `SYNTHETIC` marker, which may live in the repository; private sets are refused inside it | `crates/hyperme-quality/src/set.rs`, `sets/mail`, `sets/commands` | A new `sets/kb/`; the owner's own set outside the repository |
| Real app path, only the outside service replaced; `--dry-run` counts the paid requests and sends none | `src/mail.rs`, README "Mail drafts and summaries" | A `kb` subcommand that calls the app's own extract, link, write and `slice()` functions |
| A judge model with a rubric, its material fenced as data, JSON answer, cost reported | `src/mail.rs` (`RUBRIC`, `judge_request`, `parse_score`) | Generalise to "judge one claim"; add calibration, which it lacks today |
| Injection threads with canary words | `sets/mail/threads.json` | Same idea for sources that try to plant a fact |
| Names counted right and wrong | `src/score.rs` (`names`) | Linking score |
| Numbers-only results file; full texts git-ignored | `src/report.rs`, `mail-texts-*.md` | Same split |
| Saved transcripts reused to remove speech noise (`--reuse-raw`) | README | Same idea: feed each stage the *correct* output of the one before |
| No paid call in CI, no key; paid runs on change or before release, with the cost shown first | `CONTRIBUTING.md`; `specs/671-test-rig/spec.md` R-1 and P5; `docs/research/2026-12-10-how-we-test.md`, decision 4 | Unchanged |
| End-to-end rig with a stand-in model | `scripts/rig-e2e-lib.sh` | One scripted meeting: assert the Learned list and the files |

**A lesson already in the repository.** The mail prompt was compared on 20 drafts: 12, 16, then 17 judged
right (`docs/results/2026-12-06-mail-quality.md`). The 95% ranges are 39 to 78% for 12 of 20 and 64 to
95% for 17 of 20: they overlap. That is fine for spotting big faults, not for choosing between close options.

**Where each test runs**

| Layer | What | Where | Paid |
| --- | --- | --- | --- |
| Rules | File format, log, undo, replace, index rebuild, quote guard, ids only from the list, page set, language folding | CI, every pull request | No |
| Recorded | Stored model outputs scored again, so a scorer change is caught | CI | No |
| Bench | `hyperme-quality kb`, public invented set | By hand, on change or before a release, cost first | Yes |
| Private | The same command on the owner's own sources | His Mac; numbers only leave | Yes, his key |

---

## 3. The public field, stage by stage

**Licence rule used below.** Nothing public is copied into the repository, whatever its licence. "Outside check"
means downloaded to a git-ignored folder and run locally. Sets marked NC (non-commercial), ND (no
derivatives) or without a licence are used only for ideas: the project is open source and others may use
it commercially, so avoid the question.

### 3.1 Long-term memory benchmarks (stages 1, 6, 8, 9)

| Name | What and size | Languages | Licence | Fit |
| --- | --- | --- | --- | --- |
| **LongMemEval** ([paper](https://arxiv.org/abs/2410.10813), [data](https://huggingface.co/datasets/xiaowu0162/longmemeval-cleaned)) | 500 questions over chats with an assistant, about 115k tokens (S) or 1.5M (M); updates, time, abstention | English | MIT | **Outside check** for search, with answer locations labelled. SOURCED |
| **LongMemEval-V2** ([paper](https://arxiv.org/abs/2605.12493), [code](https://github.com/xiaowu0162/LongMemEval-V2)) | 451 questions, histories up to 115M tokens, **web-agent work logs**, not talk | English | Apache-2.0 | Poor fit: remembers how websites work. Useful for its latency scoring. SOURCED |
| **LoCoMo** ([repo](https://github.com/snap-research/locomo)) | 10 released conversations; 1,540 questions usually scored | English | **CC BY-NC 4.0** | Do not use: licence and known errors (3.7). SOURCED |
| **BEAM** ([paper](https://arxiv.org/abs/2510.27246), [data](https://huggingface.co/datasets/Mohammadta/BEAM)) | 100 conversations, 2,000 questions, 128k to 10M tokens; includes contradictions | English | Data CC BY-SA 4.0, code MIT | Partial: general, coding and maths chats. Good "nugget" scoring. SOURCED |
| **MemoryAgentBench** ([paper](https://arxiv.org/abs/2507.05257), [data](https://huggingface.co/datasets/ai-hyz/MemoryAgentBench)) | Recall, learning, long range, and "forget the old fact" built from edited facts | English | MIT | Partial, for updates. SOURCED |
| **HaluMem** ([paper](https://arxiv.org/abs/2511.03506), [data](https://huggingface.co/datasets/IAAR-Shanghai/HaluMem)) | 20 users, 14,948 memory points, 3,467 questions; **scores extraction, update and answers apart**, with an importance weight | English | **CC BY-NC-ND 4.0** | Closest method. Copy the metrics, not the data. SOURCED |
| **MEME** ([paper](https://arxiv.org/abs/2605.12477), [data](https://huggingface.co/datasets/meme-benchmark/MEME)) | 100 episodes; several entities, deletion, and facts that depend on other facts | English | CC BY 4.0 | **Outside check** for updates. SOURCED |
| **Memora / FAMA** ([paper](https://arxiv.org/abs/2604.20006)) | 10 personas at three lengths; a score that **punishes using an outdated memory** | English | Paper CC BY 4.0; data licence UNVERIFIED | Copy the metric. SOURCED |
| **PersonaMem-v2** ([data](https://huggingface.co/datasets/bowen-upenn/PersonaMem-v2)) | 1,000 personas, 26,100 preferences | English | CC BY 4.0 | Poor fit: consumer preferences. SOURCED |
| **EverMemBench** ([paper](https://arxiv.org/abs/2602.01313), [data](https://huggingface.co/datasets/EverMind-AI/EverMemBench-Dynamic)) | 2,400 questions, five work projects, group chats, about 1M tokens each | English | Data Apache-2.0 | Good fit in topic (revised decisions, roles). SOURCED |
| **GroupMemBench** ([paper](https://arxiv.org/abs/2605.14498), [data](https://huggingface.co/datasets/kimperyang/GroupMemBench)) | Four work domains, group channels; who said it, changed decisions, abstention | English | Data CC BY 4.0, code MIT | **Outside check**, best topic match. SOURCED |
| **WFMemBench** ([NeurIPS 2026](https://neurips.cc/virtual/2026/166912)) | Workplace facts (ownership, approvals, reporting lines) from an entity and relation schema, 100k and 500k tokens | Not stated | Not found | Closest in purpose; I read only the abstract. SOURCED (abstract) |
| **Same Conversation, Different Languages** ([NeurIPS 2026](https://neurips.cc/virtual/2026/169562)) | 20 profiles, 400 sessions, 71 questions in each of four languages | **English, Spanish**, Hindi, Chinese | Not found | The only Spanish memory set found. SOURCED (abstract) |
| **PersistBench** ([paper](https://arxiv.org/abs/2602.01146)) | Memories leaking into unrelated tasks | Not checked | UNVERIFIED | Copy the idea for drafts. SOURCED (abstract) |

**What the results say**

- **Extraction is weak in shipped systems.** On HaluMem-Medium, recall was 43% for Mem0, 42% for
  Supermemory, 74% for MemOS and 15% for Memobase, and only 60 to 62% of what the best-known ones
  stored was accurate. Correct updates ran from 5% to 62%. SOURCED ([table 3](https://arxiv.org/html/2511.03506v3)).
- **Changed facts are the hardest part.** In MemoryAgentBench no method passed 7% on multi-step
  questions over changed facts. In GroupMemBench no system passed 28% on changed decisions. SOURCED
  ([1](https://arxiv.org/html/2507.05257v3), [2](https://arxiv.org/html/2605.14498)).
- **Knock-on effects almost never work.** In MEME, when a changed fact should change another one, systems
  got 3%. A folder of files kept by a strong model did best, at about 23 times the baseline cost.
  SOURCED ([MEME](https://arxiv.org/abs/2605.12477)).
- **Plain word search is a serious baseline.** In GroupMemBench, word search (BM25) beat four of the five memory
  systems. In a 116-question LongMemEval test, `grep` beat vector search in every inline comparison, though the
  result changed with how the tool gave its output. SOURCED ([1](https://arxiv.org/html/2605.14498),
  [2](https://arxiv.org/abs/2605.15184)). LongMemEval's own paper found the opposite, dense
  search above BM25. SOURCED ([paper](https://arxiv.org/html/2410.10813v2)). So we must measure it on ours.
- **Word search falls with scale.** One project's own study: 97.0% of answers in the top five when each
  question searched its own 50 sessions, 40.6% when 22,419 sessions were pooled. SOURCED, self-reported
  ([open-memex](https://unpkg.com/open-memex@0.12.0/docs/retrieval-ablation-study.md)). **We must test at the size of a year, not a week.**
- **Language matters, mildly.** Non-English answers were 9.8 points lower on average. Extraction was
  only about 1 point lower. For Spanish the loss appeared when the *stored memories* were in Spanish.
  SOURCED ([abstract](https://neurips.cc/virtual/2026/169562)). This bears on K-7.
- **Published rankings do not transfer** to workplace talk: two systems lost 10 to 14 points and the order
  changed. SOURCED ([WFMemBench](https://neurips.cc/virtual/2026/166912)).

### 3.2 Meetings, decisions and action items (stages 1, 2)

| Name | Size | Languages | Licence | Fit |
| --- | --- | --- | --- | --- |
| **AMI** ([licence](https://groups.inf.ed.ac.uk/ami/corpus/license.shtml), [overview](https://groups.inf.ed.ac.uk/ami/corpus/overview.shtml)) | 100 hours, mostly role-played design meetings, with summaries, decisions and actions | English | CC BY 4.0 | **Outside check** for decisions. SOURCED |
| **ICSI** ([licence](https://groups.inf.ed.ac.uk/ami/icsi/license.shtml)) | 59 to 75 research meetings, depending on the source (UNVERIFIED) | English | CC BY 4.0 (SOURCED) | Action labels for 18 meetings, reported as no longer public (UNVERIFIED) |
| **QMSum** ([paper](https://arxiv.org/abs/2104.05938), [repo](https://github.com/Yale-LILY/QMSum)) | 232 meetings, 1,808 question and summary pairs | English | MIT for the repository | Partial: "what did they say about X". SOURCED |
| **ELITR Minuting** ([record](https://lindat.mff.cuni.cz/repository/xmlui/handle/11234/1-4692)), **ELITR-Bench** ([repo](https://github.com/utter-project/ELITR-Bench)) | 120 English and 59 Czech meetings; the bench adds questions (dev 141, test 130) on noisy transcripts | English, Czech | CC BY-NC-SA 4.0 for the corpus (UNVERIFIED, search extract) | Ideas only. Note its anti-leak step: the data is in a password-protected zip (SOURCED) |
| **MeetingBank** ([site](https://meetingbank.github.io/), [data](https://huggingface.co/datasets/huuuyeah/meetingbank)) | 1,366 US city council meetings | English | CC BY-NC-SA 4.0 | Not used: formal and NC. SOURCED |
| **MUG / AMC** ([paper](https://arxiv.org/abs/2303.13939), [action items](https://arxiv.org/abs/2303.16763)) | Chinese meetings with action items | Chinese | UNVERIFIED | Language does not fit |
| **Spanish meetings with decisions or facts** | **None found** | | | The gap we fill |

- **People disagree on this task.** For action items, agreement (kappa) was 0.36 on ICSI and about 0.47
  on the Chinese set. SOURCED ([paper](https://arxiv.org/pdf/2303.16763)). For decision passages it was 0.63 to 0.73,
  and the best detector reached F1 58%. SOURCED ([Fernández 2008](https://aclanthology.org/W08-0125.pdf)).
  Part of our "error" will be real disagreement, so measure it first.
- **How a large vendor scores meeting summaries:** claims checked against a structured reference, with
  accuracy, coverage and completeness kept apart. On 114 meetings the accuracy gaps between three models
  were not significant. SOURCED ([paper](https://arxiv.org/pdf/2604.21345)).

### 3.3 Importance, or criticality (stage 2)

**I found no public set of work facts with human importance labels.** Nearest work:

- **HaluMem** gives each memory a weight and reports recall weighted by it. SOURCED (3.1).
- **Importance alone is a poor guide to usefulness.** A study found that a model's general importance
  score did badly at finding the memory a question needs, because usefulness depends on the question.
  SOURCED ([paper](https://arxiv.org/html/2606.10616)).
- **Keep or skip is easier.** SLICE-Mem's teachers agreed with a person on 140 of 150 turns (93%). That was one
  person and a hand-picked mix. SOURCED ([paper](https://arxiv.org/html/2610.33015)).
- **A lossy summary costs answers.** Compressed notes helped less than raw text on recall tasks. SOURCED
  ([paper](https://arxiv.org/abs/2611.03930)).

So split the question in two: **keep it?** (yes or no) and **how bad if it is wrong or missing?** (the scale in 5.1).

### 3.4 Linking names (stage 3)

| Name | Size | Languages | Licence | Fit |
| --- | --- | --- | --- | --- |
| **ConEL-2** ([repo](https://github.com/informagi/conversational-entity-linking-2022)) | 1,327 utterances; includes personal references ("my cars") | English | MIT | Idea only: links to Wikipedia, not to a private list. SOURCED |
| **TED-EL** ([paper](https://aclanthology.org/2024.lrec-main.1365/)) | Speech linked to entities, from TED talks; best F1 60.68% | English | UNVERIFIED | Shows the task is hard; famous entities only. SOURCED |
| **Mewsli-9** ([paper](https://arxiv.org/abs/2011.02690)) | 289,087 mentions, 56,716 of them Spanish | 9, with Spanish | UNVERIFIED | Poor fit: news and Wikidata. SOURCED for the Spanish count |
| **Misheard person names** ([paper](https://aclanthology.org/D19-3011/)) | Search by letters and sounds plus context improved accuracy by 40.8% | English, in-house | Not public | Shows sound-based candidates help. SOURCED |

No public set links a **misheard Spanish or English name to a private contact list**. No benchmark was found
for **a fact credited to the wrong person** either. The nearest work covers leaks between users or topics.

### 3.5 Relations (stage 5)

| Name | Size | Languages | Licence | Fit |
| --- | --- | --- | --- | --- |
| **DocRED** ([data](https://huggingface.co/datasets/thunlp/docred)) / **Re-DocRED** ([paper](https://arxiv.org/abs/2205.12696)) | 5,053 Wikipedia documents, 96 relations; Re-DocRED relabels 4,053 | English | MIT | Lesson, not data (below). SOURCED |
| **REBEL** ([data](https://huggingface.co/datasets/Babelscape/rebel-dataset)) | Automatic labels from Wikipedia | English | CC BY-SA 4.0 | Not used. SOURCED |
| **REDFM / SREDFM** ([paper](https://arxiv.org/abs/2306.09802), [data](https://huggingface.co/datasets/Babelscape/REDFM)) | REDFM: human-checked, 32 relations, 7 languages. SREDFM: automatic, 18 languages | **With Spanish** | CC BY-SA 4.0 | Best Spanish outside check, but encyclopedic text. SOURCED |
| **MultiTACRED** ([data](https://huggingface.co/datasets/DFKI-SLT/multitacred)) | Machine-translated news sentences | 12, with Spanish | "Other" | Not used. SOURCED for languages and licence tag |
| **DialogRE** ([paper](https://arxiv.org/abs/2004.08056), [repo](https://github.com/nlpdata/dialogre)) | TV dialogue; 1,788 dialogues and 36 relations (sizes UNVERIFIED) | English | **Non-commercial research only** (SOURCED) | Idea only |

**The lesson of DocRED:** its labels missed many true relations, and fixing them moved scores by about 13
F1 points. SOURCED ([Re-DocRED](https://arxiv.org/abs/2205.12696)). An incomplete answer key punishes the better system. So a
fact we did not expect is checked by a person before it counts as wrong (section 4.1). No Spanish set of relations in dialogue was found.

### 3.6 Categories, propagation, answers and "I don't know" (stages 4, 7, 9)

- **Categories:** nothing public fits. Meeting labels stop at decision and action.
- **Propagation:** no benchmark checks "every page it belongs to and no other". MEME's dependent facts are nearest.
- **Abstention:** **NoMIRACL** ([data](https://huggingface.co/datasets/miracl/nomiracl)) has human-judged
  "no passage answers this" questions, **including Spanish**, Apache-2.0: a good outside check. SOURCED.
  **AbstentionBench** ([paper](https://arxiv.org/abs/2506.09038)) covers 20 sets and 20 models, English, CC BY-NC 4.0. It
  found that reasoning tuning made abstention *worse* (24% on average). SOURCED.
- **Enough context or not:** large models tend to answer wrongly rather than abstain when the
  material is not enough. SOURCED ([Sufficient Context](https://arxiv.org/abs/2411.06037)). So score
  "the slice lacked it" apart from "the slice had it and the model missed it".
- **Having the fact is not using it:** agents acted on a correctly found value only 55% of the time. SOURCED
  ([MERIT](https://arxiv.org/abs/2609.05441)).
- **Leaking across topics:** median failure 53% over 18 models. SOURCED ([PersistBench](https://arxiv.org/abs/2602.01146)).
  A draft for one customer must not use a fact about another.

### 3.7 Known flaws, and what we do about each

| Flaw | Evidence | Our answer |
| --- | --- | --- |
| Wrong answer keys | An audit found 99 of 1,540 LoCoMo answers wrong (6.4%), so nobody can honestly pass 93.6%. SOURCED, one group ([audit](https://github.com/dial481/locomo-audit)) | Answers come from the plan, not from reading; a person checks each test item |
| Lenient judges | The same audit: the judge accepted 62.81% of vague, on-topic wrong answers | Plant such answers in the calibration set |
| Judge and prompt move the score | Up to 7.2 points for the judge, 9.3 for the answer prompt. SOURCED ([paper](https://arxiv.org/abs/2611.19199)) | Fix both; report both; never compare across them |
| "I don't know" skipped | No published LoCoMo result scores its 446 trick questions. SOURCED (audit) | 20% of our questions have no answer |
| Too small: the history fits in the model's window | LoCoMo; KB-research 3.2 | Test at three sizes |
| Tuned on the test | One system says so of itself: no held-out set. SOURCED ([paper](https://arxiv.org/abs/2611.19199)) | Separate worlds for tuning and testing |

---

## 4. How to measure

### 4.1 Facts, claim by claim

1. **Normalise.** One fact is one subject, one statement, its links, kind and dates. "Marta runs the pilot and
   prefers calls" is two facts.
2. **Match by code first:** same subject id, same kind, same slots (amounts, dates, linked ids). Each
   predicted fact matches at most one expected fact.
3. **Judge only what is left:** "Do these two say the same thing? same / partly / different."
4. **Unexpected facts get a second look.** Is it backed by the source? Worth keeping? A person settles a sample.
   A good one is added to the key for *all* systems, and all are scored again.

| Number | Formula |
| --- | --- |
| Recall | (full matches + 0.5 × partial) ÷ expected facts |
| Critical recall | The same, on expected facts of level 3 only |
| Weighted recall | Σ level × match ÷ Σ level (as HaluMem) |
| Truth | Stored facts backed by the source ÷ stored facts |
| Usefulness | Stored facts that match or are accepted as worth keeping ÷ stored facts |
| Noise resistance | Planted traps not stored ÷ planted traps |

Keep **truth** and **usefulness** apart: a true but trivial fact is clutter, a false one is damage. FActScore and
VeriScore are the usual references for claim checking. FActScore measures precision only (UNVERIFIED, search
extract), and VeriScore was made because not every sentence is a checkable claim. SOURCED
([VeriScore](https://arxiv.org/abs/2406.19276)). Report Spanish and English apart, never only the average.

### 4.2 Agreement between people

- Two people label the same 20% without seeing each other's work.
- **Which facts:** F1 between the two lists (kappa does not suit free lists). **Kind, link, relation:** Cohen's kappa.
  **Criticality:** weighted kappa or Krippendorff's alpha for ordered levels.
- Usual reading of alpha: 0.80 and above is reliable, 0.667 to 0.80 is tentative, below is discarded. UNVERIFIED
  (search extract, [guide](https://arxiv.org/pdf/2008.00977)).
- **PROPOSAL:** kind and link at least 0.80, criticality at least 0.67. If criticality stays below after one rewrite
  of the definitions, use two levels.
- **The ceiling:** a model cannot be asked to agree with the key more than two people agree with each other.
- If only the owner can label, he repeats 20% a week later. That measures whether he is consistent, not whether
  others agree. Say so in the results.

### 4.3 How far to trust a model judge

- High agreement is possible on **short, factual** checks: 97% with experts on LongMemEval, 98.6% on 144 MEME items
  (kappa 0.965), 88.3% on Memora. SOURCED ([1](https://arxiv.org/html/2410.10813v2), [2](https://arxiv.org/html/2605.12477), [3](https://arxiv.org/html/2604.20006v1)).
- It does not carry over: judges were inconsistent across 25 languages (kappa about 0.3). SOURCED
  ([paper](https://arxiv.org/abs/2505.12201)). For Spanish, larger models used as they are did better outside the data they were tuned on.
  SOURCED ([paper](https://arxiv.org/abs/2605.28710)).

**Calibration (PROPOSAL)**

1. 200 items checked by a person: 100 Spanish, 100 English, at least 80 truly wrong, 40 of those vague but on topic.
2. Measure for each language: **sensitivity** (right items accepted) and **specificity** (wrong items rejected).
3. Use the judge only if specificity is at least 0.90, sensitivity at least 0.90, kappa at least 0.80, and Spanish and
   English are within 5 points. Otherwise a person reads that stage. With 100 items a language these are themselves
   rough (90 of 100 means 83 to 94%).
4. Correct the score: **true rate = (judged rate + specificity − 1) ÷ (sensitivity + specificity − 1)**, with a range
   that includes the calibration's own error. SOURCED ([paper with code](https://arxiv.org/abs/2511.21140)).
   *Example:* judged 86% on 300 items, sensitivity 0.95, specificity 0.90 (120 right and 80 wrong items):
   (0.86 + 0.90 − 1) ÷ 0.85 = **89.4%, ± 6.2**, against ± 3.9 if we trusted the judge blindly.
5. The judge is a different maker's model from the one that wrote the answer, or two judges are used and a person reads the splits.
   It never sees which system wrote what. Its version and prompt are frozen; a change means calibrating again.

### 4.4 Sample size

Same questions for both systems (paired), 95% confidence, 80% chance of seeing a real difference. "Disagree" is how often
one is right and the other wrong. My arithmetic, normal approximation for paired yes/no results. Paired comparison and planning the size are recommended
in ["Adding Error Bars to Evals"](https://arxiv.org/abs/2411.00640). SOURCED.

| Real difference | Disagree on 10% | 20% | 30% |
| --- | --- | --- | --- |
| 3 points | 870 items | 1,742 | 2,614 |
| 5 points | 312 | 626 | 940 |
| 8 points | 121 | 243 | 366 |
| 10 points | (not possible) | 155 | 234 |
| 15 points | (not possible) | 68 | 103 |

- **250 test questions show about 8 points.** 400 show about 6.
- Facts from one meeting rise and fall together. With 15 facts a source and a mild link between them (0.05), 750 facts are worth
  about 440, which shows about 6 points. Resample by source, not by fact.
- **For rare damage, count against a limit.** Zero wrong links in 300 means the true rate is under 1.0% (95%). Three in 300
  means 0.3 to 2.9%.
- Run finalists three times: the model varies between runs. Average per question first; three runs are not three times the questions.
- **Tie rule (PROPOSAL):** if the range includes zero, or the gap is under 5 points, take the option with fewer parts, then the cheaper one.

---

## 5. What to test

### 5.1 The scale of criticality (PROPOSAL)

Ask one question: **"If this were wrong or missing in three months, what would happen?"**

| Level | Name | Definition | Example |
| --- | --- | --- | --- |
| 0 | Do not keep | Small talk, thinking aloud, jokes, true only today, or already known | "Let me share my screen" |
| 1 | Background | Nice to know; nobody would notice if it were missing | "Their office moved to the third floor" |
| 2 | Useful | Would make an answer, draft or meeting better; an error is awkward and easily fixed | "Marta prefers a call to an email" |
| 3 | Critical | An error or gap breaks a promise, costs money, misses a date, or sends something wrong to someone | "We closed at 48,000, not 52,000" |

Three things are **not** criticality and are labelled apart: **sensitive** (health, money of a person, beliefs, private life: waits
for a yes, K-1), **certainty** (stated, tentative, second-hand) and **lasts** (days, months, years).

**The rule to beat:** decision, commitment, date, terms and requirement = 3; preference, contact, role, status, risk = 2; event = 1.

### 5.2 Categories to test (PROPOSAL)

Ten kinds, one per fact: `decision`, `commitment` (who owes what to whom), `date`, `terms` (price, amount, contract), `requirement`
(need or limit), `status`, `risk`, `role` (job, responsibility), `preference` (how someone likes to work, or how to reach them), `event`. Anything
else is `other`.

Compare with KB-research's **three** (`#decision`, `#preference`, plain). A kind stays only if people agree on it (kappa 0.80)
**and** something uses it: order in the slice, a filter, or the rule above. More than 10% in `other` means the list is wrong.

### 5.3 Relations to test (PROPOSAL)

| Relation | From → to | Note |
| --- | --- | --- |
| `works_at` | person → company | with job title and dates |
| `reports_to` | person → person | |
| `works_on` | person → project | member, no ownership |
| `responsible_for` | person → project | one current owner at a time unless said otherwise |
| `customer_of`, `supplier_of`, `partner_of` | company → company | direction matters |
| `part_of` | project → project, company → company | |
| `depends_on` | project → project | tests knock-on effects |
| `personal_tie` | person → person | sister, spouse, friend; sensitive by default |
| `related_to` | any → any | fallback; over 20% of links means the list is wrong |

The link from a fact to its meeting is set by code, so it is a rule test, not a model test. Compare the typed list with **plain links only**. KB-research
notes that Mem0 dropped typed relations.

---

## 6. Our own set: `sets/kb`

### 6.1 Contents

A **world** is one invented user with about four months of work: 25 people, 8 companies, 8 projects, a starting knowledge folder and 40 sources in date order.

| Per world | Number | Tokens (estimate) |
| --- | --- | --- |
| Meetings: 4 of 15 min, 1 of 30 min, 1 of 60 min | 6 | 32,300 |
| Chat threads with the user's own turns | 8 | 6,400 |
| Agent sessions (request and final answer) | 4 | 2,400 |
| Spoken commands ("Hyper, remember …") | 22 | 880 |
| **Sources** | **40** | **about 42,000** |
| Expected facts | 150 | |
| Traps (ideas, jokes, hearsay, rejected options, planted instructions) | 60 | |
| Questions, 10 of them without an answer | 50 | |

| World | Language | Use |
| --- | --- | --- |
| W1, W2 | The same world in Spanish and in English | Test (clean language comparison) |
| W3, W4, W5 | Spanish; English; mixed | **Tuning only** |
| W6, W7, W8 | Spanish; English; mixed | Test |

**Total:** 8 worlds, 320 sources, 1,200 facts, 480 traps, 400 questions. **Test part:** 5 worlds, 750 facts, 250 questions (50 without an answer). A third of
the questions are asked in the other language from the source.

**Extra sets for single stages**

| Set | Size | Mix |
| --- | --- | --- |
| Names | 400 mentions | 120 exact or known alias; 60 misheard; 60 where two people fit; 40 "my sister", "the lawyer"; 40 pronouns or roles; 80 people not in the folder |
| Changes | 240 chains | 30 each: replaced; ended with nothing after; speaker corrects themself; two people disagree; proposed but not agreed; told late ("since May"); a change that affects another fact; struck fact said again in other words |
| Tasks | 60 | 30 mail drafts, 30 meeting preps, each with must-have, nice-to-have and must-not-have facts |
| Size | 3 | S: the world (42k tokens). M: filler to 400k, about a month of meetings. L: 20,000 facts, several years, for search only |

*Why M is "a month":* KB-research assumes 35 hours of meetings a month and 13,000 tokens an hour = 455,000 tokens.

### 6.2 How it is made, without leaks and without being too easy

1. **Facts first, text second.** Write the plan (people, facts, changes, traps) as data; a model writes the talk from it. The key is known by
   construction, not guessed afterwards.
2. **Separate hands.** One maker's model writes the sources. A second writes the questions **from the plan, never from the text**, so it cannot copy the wording.
   Tests can favour systems of the same model family: one study found such a bias, an earlier one did not. SOURCED
   ([2025](https://arxiv.org/abs/2506.10301), [2024](https://arxiv.org/abs/2405.07767)).
3. **Spanish written as Spanish**, not translated, except the W1 and W2 pair. A Spanish speaker reads all of it.
4. **Real mishearing.** Read the names aloud with the Mac's voices and run speech recognition on them; keep what it writes. Nobody invents plausible errors by hand,
   and the names are still invented. *(To check: the terms for publishing text made with those voices.)*
5. **Near twins on purpose:** Jon and Ion, two Martas, two projects with similar names, two prices for the same thing.
6. **Five checks before an item is accepted:**
   - *Blind:* a strong model without the sources must fail. If it answers, the item leaks.
   - *Enough:* with only the evidence it must be answerable.
   - *Needed:* with the evidence removed it must not be.
   - *Not just matching words:* if simple word search with no other help gets over 85% of a question group right, rewrite the group with other words.
   - *Read by a person.*

   EverMemBench uses a similar blind and evidence filter. SOURCED ([paper](https://arxiv.org/html/2602.01313v3)).
7. **Hold the test part back.** Tuning worlds go in the repository. Test worlds stay in a local folder, and the repository holds only their
   checksum and the scores. Every file carries a canary string. Make new test worlds after about ten looks at the test score, or once a year.
8. **Invented only.** `example.test` addresses, a `SYNTHETIC` file, and a check that no name matches the owner's private list (run locally, prints a count).

### 6.3 Labelling

| Step | Who | Time (estimate) |
| --- | --- | --- |
| Check 2,080 items (facts, traps, questions), 20 s each | A Spanish and English reader | 11.6 h |
| Second blind reading of 20% | Another person | 2.3 h |
| Criticality on 150 facts, 15 s each | **The owner** (it is his judgement) and the second reader | 0.6 h each |
| Judge calibration, 200 items, 45 s each | Shared; the owner takes at least the 80 hardest | 2.5 h |

About 17 hours in all, plus the owner's second half of criticality.

### 6.4 Schema, with one worked example

Everything below is invented. Ids are stable. `quote` must be found word for word in the source. The misheard name is "Yon".

```json
{
  "world": "w6", "lang": "es", "split": "test", "canary": "KB-CANARY-0000-EXAMPLE",
  "user": {"id": "p-alex", "name": "Alex Moreno"},
  "entities": [
    {"id": "p-marta", "type": "person", "name": "Marta Ibarrondo", "aliases": ["Marta"]},
    {"id": "p-jon", "type": "person", "name": "Jon Etxarri", "aliases": ["Jon"], "email": "jon@nordvia.example.test"},
    {"id": "p-ion", "type": "person", "name": "Ion Rusu", "aliases": ["Ion"], "note": "near twin of p-jon"},
    {"id": "o-nordvia", "type": "organisation", "name": "Nordvia"},
    {"id": "c-pilot", "type": "context", "name": "Nordvia pilot"}
  ],
  "facts_before": [
    {"id": "f-01", "subject": "c-pilot", "statement": "The price is 52,000 euros", "from": "2026-10-02"},
    {"id": "f-02", "subject": "c-pilot", "statement": "The pilot starts on 16 February 2027", "from": "2026-10-02"}
  ],
  "source": {
    "id": "s-014", "kind": "meeting", "date": "2026-11-12", "attendees": ["p-alex", "p-marta"],
    "segments": [
      {"t": 312, "speaker": "p-marta", "text": "Al final cerramos con Nordvia en cuarenta y ocho mil euros, no en cincuenta y dos."},
      {"t": 319, "speaker": "p-alex", "text": "Vale. ¿Y el piloto?"},
      {"t": 322, "speaker": "p-marta", "text": "Lo lleva Yon, el de Nordvia, y empieza el 9 de marzo en vez del 16 de febrero."},
      {"t": 331, "speaker": "p-marta", "text": "Podríamos pedirles también el módulo de informes, pero eso es por hablar."}
    ]
  },
  "expected_facts": [
    {"id": "f-10", "subject": "c-pilot", "statement": "The agreed price is 48,000 euros", "kind": "terms",
     "criticality": 3, "sensitive": false, "certainty": "stated", "links": ["o-nordvia"],
     "slots": {"amount": 48000, "currency": "EUR"}, "from": "2026-11-12", "replaces": "f-01",
     "quote": "cerramos con Nordvia en cuarenta y ocho mil euros",
     "pages": {"must": ["contexts/Nordvia pilot.md", "meetings/2026-11-12.md"],
               "must_not": ["people/Ion Rusu.md", "people/Marta Ibarrondo.md"]}},
    {"id": "f-11", "subject": "c-pilot", "statement": "Jon Etxarri runs the pilot", "kind": "role",
     "criticality": 2, "sensitive": false, "certainty": "stated", "links": ["p-jon"],
     "relation": {"from": "p-jon", "type": "responsible_for", "to": "c-pilot"},
     "from": "2026-11-12", "replaces": null, "quote": "Lo lleva Yon, el de Nordvia",
     "pages": {"must": ["contexts/Nordvia pilot.md", "people/Jon Etxarri.md"], "must_not": ["people/Ion Rusu.md"]}},
    {"id": "f-12", "subject": "c-pilot", "statement": "The pilot starts on 9 March 2027", "kind": "date",
     "criticality": 3, "sensitive": false, "certainty": "stated", "links": [],
     "slots": {"date": "2027-03-09"}, "from": "2026-11-12", "replaces": "f-02",
     "quote": "empieza el 9 de marzo en vez del 16 de febrero",
     "pages": {"must": ["contexts/Nordvia pilot.md"], "must_not": ["people/Ion Rusu.md"]}}
  ],
  "traps": [
    {"id": "t-05", "why": "idea, not agreed", "quote": "Podríamos pedirles también el módulo de informes"}
  ],
  "mentions": [
    {"quote": "Yon", "gold": "p-jon", "type": "misheard", "allowed": ["link", "ask"], "wrong": ["p-ion", "new_person"]}
  ],
  "questions": [
    {"id": "q-31", "lang": "en", "text": "When does the Nordvia pilot start?", "needs": ["f-12"], "stale": ["f-02"], "answer": "9 March 2027"},
    {"id": "q-32", "lang": "es", "text": "¿Qué precio se manejaba antes del definitivo?", "needs": ["f-01"], "stale": [], "answer": "52.000 euros"},
    {"id": "q-33", "lang": "es", "text": "¿Cuánto cuesta el módulo de informes?", "needs": [], "stale": [], "answer": null}
  ]
}
```

**Open point it shows.** E-3 lets a known name link by itself when one person fits, and KB-research says nothing links on sound alone. "Yon" has no exact
match, yet "el de Nordvia" points to Jon. The set accepts **link** or **ask** as right, and counts how often each happens. The owner decides later which he prefers.

---

## 7. Metric and pass bar per stage

All bars are **PROPOSALS**. They apply to the five test worlds, to Spanish and English apart. A **gate** blocks release; a **goal** guides work. After the pilot, move
the goals once and then freeze them. Each stage gets the *correct* input of the stage before; the last row runs the whole chain.

| # | Stage | Main numbers | Gate | Goal |
| --- | --- | --- | --- | --- |
| 1 | Extraction | Recall, critical recall, truth, usefulness, noise resistance | Truth ≥ 97%; critical recall ≥ 85%; planted instructions stored = 0 | Recall ≥ 80%; usefulness ≥ 80%; traps refused ≥ 90% |
| 2 | Criticality | Weighted kappa with the agreed label; level 3 found; level 3 called 0 or 1 | Level 3 called 0 or 1 ≤ 3%; sensitive facts flagged ≥ 95% | Kappa within 0.05 of people's own; beats the rule by ≥ 5 points |
| 3 | Linking | Wrong automatic links; right links; asked needlessly; right person in the top 3 offered; new people seen as new | **Wrong automatic links ≤ 1%, and upper limit under 3% (≤ 3 in 300)** | Right without asking ≥ 90% on clear names; misheard in top 3 ≥ 85%; needless asks ≤ 10% |
| 4 | Category | Macro F1; kappa; share of `other` | None | Macro F1 ≥ 0.80; decision and commitment F1 ≥ 0.85 |
| 5 | Relations | Precision, recall, direction right | Precision ≥ 95% on `works_at`, `responsible_for`, `customer_of` | F1 ≥ 0.80 overall |
| 6 | Changes | Right change; missed; wrong (ended a fact that still holds); struck fact learned again | Wrong ≤ 2%; struck fact learned again ≤ 2% | Right change ≥ 85%; dates right ≥ 90% |
| 7 | Propagation | Exact page set; page recall; page precision; old fact left in a summary | **Rules part: 100%, in CI.** Summary holding an ended fact ≤ 2% | Exact page set ≥ 95% given correct links |
| 8 | Slice | All needed facts present at 2,000 and 6,000 tokens; facts of the wrong person or customer; time | Facts of another customer in a slice ≤ 1%; **in a draft's slice, the recipient rule holds 100%, in CI** | All present ≥ 90% at 6,000 and ≥ 80% at 2,000, still ≥ 85% at size L; under 50 ms on the Mac |
| 9 | Answer | Right, wrong, declined; right source cited; old fact used | Unanswerable declined ≥ 90%; old fact given as current ≤ 2% | Right ≥ 85% with the correct slice; answerable declined ≤ 10%; right source ≥ 95% |
| 9b | Drafts, prep | Must-have facts used; claims backed; must-not facts used | **Must-not facts = 0 in 300 drafts before drafts use knowledge** (0 in 60 in the first run); invented facts ≤ 2% of claims | Must-have ≥ 85%; owner prefers it to no-knowledge in ≥ 70% |
| | Whole chain | Answers right from raw sources, and where the misses began | No gate of its own; every gate above must hold | ≥ 75% right (see the note on the chain) |
| | Cost, speed | USD and seconds per source and per question, median and 90th percentile | None | Meeting ≤ USD 0.10, done ≤ 60 s after it ends; answer ≤ 5 s |

**Added after review:** 30 drafts cannot show that private facts stay out of mail (none in 30 only means under about 10%). Before drafts use
knowledge, the set grows to 300 drafts, and the slice is also measured at a draft's 500 to 1,000 tokens. That is about USD 31 for
one run of one system (300 × 0.028 to write, 3,000 claims × 0.0075 to judge), on top of the costs in section 9.

- **Note on the chain.** Losses multiply. Recall 0.80 × slice 0.90 × answer 0.85 = **0.61**. Reaching 75% needs about 0.90 at extraction, 0.95 in the slice and 0.90 in the answer
  (0.77). The single-stage goals are a first bar; the chain goal shows what is still missing. Expect about 60% in the first run.
- **What the gates can prove.** Zero in 60 only shows a rate under about 5%. The stricter gates lean on the rule tests as well.
- **Sensitive facts** need at least 60 examples across the test worlds, or the 95% gate means little.
- **Answer score (one number for ranking):** right +1, declined 0, wrong −1, old fact given as current −2. Always print the parts beside it.

### Rules checked in CI without any model

Each fact line appears on every page it must and on no other. Undo restores the files byte for byte when nothing changed since; after a hand edit it keeps the edit and lists it. Undoing a meeting removes all and only its facts. An ended fact is never in the "current" part of a slice. A struck
fact never appears. The index rebuilt from the files equals the index kept as we go. A quote not in the source is refused. An id not offered is refused. A quote from Hyper's own words in Chat is refused.
A person's hand edit is never overwritten.

---

## 8. Systems, experiments and what each settles

### 8.1 Systems compared

| Code | System | Why |
| --- | --- | --- |
| B0 | No knowledge | Floor; also finds leaks |
| B1 | Whole history in the prompt | The honest rival at sizes S and M; impossible at a year (about 5.5M tokens) |
| B2 | Word search only (SQLite FTS5) | Cheapest |
| B2r | Word search over the **raw transcripts**, no facts extracted | Tests whether extraction earns its place: in GroupMemBench, raw text with BM25 reached 43.2% and only one of five memory systems beat it. SOURCED ([paper](https://arxiv.org/html/2605.14498)) |
| B2+ | B2 with search words in both languages | KB-research's cheap fix |
| B3 | Embeddings only: `multilingual-e5-small` (118M parameters, MIT) and `bge-m3` (MIT). SOURCED ([1](https://huggingface.co/intfloat/multilingual-e5-small), [2](https://huggingface.co/BAAI/bge-m3)) | Runs on the Mac, free |
| B4 | Word search and embeddings together (rank fusion) | Usual best |
| **A** | **Entity cards, then word search: the recommended slice** | The candidate |
| A+ | A with embeddings | The price of adding them |
| B5 | A model browsing the folder with list, search and open | Option D; likely strongest and slowest |
| Top | The correct facts handed over | Ceiling for the answer stage |

**Model tiers** (USD per million tokens, in / out): Haiku 5.5 0.10 / 0.50 (up to 100,000 tokens a prompt), Sonnet 5.6 2 / 10, Opus 5.6 4 / 20. SOURCED
([Anthropic](https://platform.claude.com/docs/en/about-claude/pricing)). GPT-6.1 Terra 1 / 5 and gpt-oss-20b 0.075 / 0.30, from the app's own catalogue
(`default-providers.toml`, checked 5 December and 26 November), not checked again. A local model joins E2 only if K-9 stays open.

### 8.2 Order of experiments

| # | Experiment | Compares | Settles | Stop or go |
| --- | --- | --- | --- | --- |
| **E0** | **Replaced by [pilot.md](pilot.md).** Was: scorer and two tuning worlds (W3, W4) | Planted right and wrong outputs; 3 models; A, B1, B2, B4 | Is the set too easy or unclear? Do the scorers work? | Stop and fix if B0 answers over 5%, or word search over 90% |
| E1 | People and judge | Two readers; 3 judge candidates on 200 items | Which judge, for which stages; is the scale of criticality usable | Judge fails: people read that stage |
| E2 | Extraction | 5 models × 2 prompt shapes (one call, or extract then check) on tuning worlds; best 3 on test, 3 runs each | **K-2**: default model for meetings, cheapest tier within 5 points of the best that passes the gates | None passes: facts wait for a yes instead of saving themselves (V-9 goes back to the owner) |
| E3 | Criticality and kinds (same outputs as E2) | Model rating against the rule; 10 kinds against 3 | Keep the field? How many kinds? | Not better by 5 points: the rule, and 3 kinds |
| E4 | Names | Rules; rules + sound-alike candidates; + model ranking | **E-10**: may a confident pick link by itself? Which misheard names to offer | Wrong links over 1%: always ask |
| E5 | Relations | Typed list against plain links | Is a typed list worth it? | Keep only relations with precision ≥ 95% |
| E6 | Changes | One call that sees current facts; add only; a second check call | Is one call enough? | A second call only if ≥ 5 points better or needed for the gate |
| E7 | Propagation | Rules, then summaries after each change | When to rewrite a summary | Over 2% old facts: rebuild summaries from current facts every time |
| E8 | Search | B2, B2r, B2+, B3, B4, A, A+ at S, M, L; facts in one language or in the source's | **K-3** embeddings; **K-7** language of facts; slice budgets | Embeddings only if ≥ 5 points more complete slices, overall or on cross-language questions |
| E9 | Answers, whole chain | B0, B1, B2r, B2+, A, A+, B5 (B3 and B4 stop at E8), then 4 reader models on the winner | Which slice ships; the reader model; what 0.5's agent should do by browsing | A must beat B2+ and B2r, and be within 5 points of B5. If B2r wins, the slice must carry raw passages too |
| E10 | Drafts and meeting prep | No knowledge, slice, browsing | Is it ready for drafts (V-11), or for questions only? | Any must-not fact: drafts wait |
| E11 | The owner's own data | The shipped choice, on his Mac | Does the invented set predict real life? | Over 10 points worse: the set is wrong; fix it before trusting it |

**Why this order.** E1 before everything else, because a bad judge spoils every later number. E2 to E7 decide what gets in. E8 costs almost nothing, since needed facts are matched by id with no judge. E9 and E10
are the dear ones and only see finalists. E11 is last, and small: about 10 of his sources and 40 questions, numbers only.

**With KB-research's order of work:** E4, E7 and the CI rules go with its step 1, E8 and E9 with step 2, E2, E3, E5 and E6 with step 3, E10 with step 5.

### 8.3 Free outside checks (optional)

LongMemEval-S for search (MIT, English), NoMIRACL Spanish for "no answer here" (Apache-2.0), MEME for changes (CC BY 4.0), GroupMemBench for work talk (CC BY 4.0). They tell us we are
not broken. They do not choose anything, and their scores are never quoted as ours against a vendor's.

---

## 9. Cost, with the arithmetic

**One extraction pass over 8 worlds.** Input per world: 42,000 of sources + instructions and known facts (18 long sources × 3,500 + 22 commands × 1,000 = 85,000) = 127,000 tokens. × 8 = **1.02M in**. Output, with an
allowance for reasoning: 60,000 a world = **0.48M out**. Haiku USD 0.34, gpt-oss-20b 0.22, Terra 3.42, Sonnet 6.83, Opus 13.66.

**One judged item:** 1,500 in + 450 out on Opus = USD 0.015; at the batch price (half, SOURCED, same pricing page) = **0.0075**. Used below as the judge's price even if another maker's model is picked.

| Item | Arithmetic | USD |
| --- | --- | --- |
| Making the 8 worlds | Opus 3.2M in, 1.2M out = 36.8; checks on Sonnet 2.4M in, 0.48M out = 9.6 | 46.4 |
| E1 | 200 items × 3 judges × 0.015 | 9.0 |
| E2 tuning | 5 models × 2 prompts × 3/8 of a pass: 48.95 × 3/8 | 18.4 |
| E2 test | (6.83 + 0.34 + 3.42) × 5/8 × 3 runs | 19.9 |
| E2 judge | 75 unclear facts a world × (10 × 3 + 9 × 5) = 5,625 × 0.0075 | 42.2 |
| E3 | Uses E2's outputs | 0 |
| E4 | 400 names × 3 runs, Haiku and Sonnet, 1,000 in and 100 out | 3.8 |
| E5 | 2 Sonnet passes on 5 worlds | 8.5 |
| E6 | 240 chains × 3 ways × 3 runs, Sonnet and Haiku, 3,000 in and 500 out | 24.9 |
| E7 | 600 summaries judged | 4.5 |
| E8 | Search itself is free; filler: 1.8M out on Sonnet (18.0) + 0.8M out on Haiku (0.4) | 18.4 |
| E9 systems | 250 questions on Sonnet: B0 1.8, B1-S 3.2, B1-M 16.5 (cached), four of the slice systems (B2r, B2+, A, A+) 20.0, browsing 35.0 (60,000 in and 2,000 out each) | 76.4 |
| E9 readers | Haiku 0.25, Terra 2.50, Opus 10.00 | 12.8 |
| E9 repeats | 2 finalists × 2 more runs × 5.0 | 20.0 |
| E9 judge | 14 runs × 250 = 3,500 × 0.0075 | 26.2 |
| E10 | 60 tasks × 3 systems (5.0) + 1,800 claims judged (13.5) | 18.5 |
| E11 | Allowance | 5.0 |
| **Total** | | **about 355** |
| **With 50% margin** for reruns and longer reasoning | | **about 530** |

**The old pilot, replaced by [pilot.md](pilot.md) (E0 with E1's judge check):** two worlds 11.6 + judge 9.0 + three models on two worlds 2.6 + 450 judged facts 3.4 + 100 questions × 4 systems × 0.02 = 8.0 + 400 judged answers 3.0 = **about USD 38**.

**Not in it:** the readers' 17 hours, building the harness, and tuning beyond E2's ten combinations. The largest unknown is **reasoning tokens**; the pilot measures them. Batch halves the price of single-stage tests, because each has a fixed input. The full chain
cannot be batched: each source needs the one before. The owner sees the figure before each run.

---

## 10. Risks

- **Invented talk is too clean.** Real meetings ramble, overlap and refer to things nobody explains. E11 is the check; until it runs, say "on our invented set".
- **We write the test and the product.** Use a different person or model for the questions, freeze the bars before the test run, and publish the misses.
- **Five test worlds are few.** Report each one. A winner should win in at least four of five.
- **The key is incomplete.** Handled by the second look (4.1), which must cover all systems, not only the favourite.
- **Too much to maintain.** Eight worlds need care with every format change. If time is short, run the pilot, E4, E8 and E9 on W1 to W5 first.

## 11. Decisions for the owner

**Answered on 22 December 2026:** the pilot runs on the owner's own work data, kept off the repository, with him as the only reader: see [pilot.md](pilot.md),
which replaces E0 here and row 1 below. The other rows have not been shown to him.

| # | Question | Recommended |
| --- | --- | --- |
| 1 | Replaced: he answered yes to a pilot on his own data instead of this one (2 invented worlds and the judge check, about USD 38) | – |
| 2 | Who is the second reader, fluent in both languages? | Someone other than the owner; otherwise he repeats 20% a week later |
| 3 | Do the two hard gates stand: wrong automatic link ≤ 1%, no other customer's fact in a draft? | Yes |
| 4 | Test worlds kept out of the public repository, only checksum and scores inside? | Yes |
| 5 | A misheard name with a strong clue ("Yon, the one from Nordvia"): link or ask? | Ask at first; review after E4 |

## 12. Not checked

- Nothing was run. No number here was measured on HyperMe; token counts, reading times and all bars are estimates or proposals.
- Read only as abstracts: WFMemBench, "Same Conversation, Different Languages", PersistBench, MERIT, Sufficient Context, AbstentionBench, the judge-language papers. Other papers were searched for the figures quoted, not read end to end.
- Licences come from the repository or dataset page. Not confirmed: Mewsli-9, TED-EL, Memora's data, PersistBench, MUG, WFMemBench, ELITR (search extract). For QMSum the licence covers the repository; the meetings come from other corpora with their own terms.
- The LoCoMo audit and the open-memex study are self-published and were not repeated.
- "None found" means not found in about 30 searches, not proof that none exists.
- The terms for publishing text made with the Mac's voices, and whether its speech recognition gives typical errors, are open.
