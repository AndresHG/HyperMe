# Who a name means: which Alex is this?

24 December 2026, for [spec 12](../../specs/12-knowledge-base/spec.md) (R-10, R-16, R-20 to R-22, AC-9, AC-10). A **full** decision under [HOW_WE_DECIDE.md](../HOW_WE_DECIDE.md), at the step before the run: use, candidates, baseline and rule.
**Nothing was run, built or paid for.** The recommendation is provisional until the test in section 8. Web pages were read on 24 December 2026. Marks: **[V]** a vendor's own claim, **[E]** our estimate, **[U]** not verified. Names are invented.
Revised the same day after an architect's and a critic's review (section 10).

## 1. Conclusion

**Recommended, provisional: rules decide, with the evidence of the whole meeting or mail, and any doubt becomes one question.** A model that reads the sentences comes second: designed now, built only if it passes the test, and even then code
checks its answer.

1. **Keep `who.rs` for "who fits"**, and move "which of those that fit" to one new small function that sees the whole source.
2. **Among several who fit, only two clues link**: the exact address, and the full name in the same source with nobody else there who fits. Being invited, being there and being named often only **order the names in the question**. Today's code
   links by the last two (section 5).
3. **Somebody without a page counts too.** An "Alex Rivera" named or invited, with no page, is a reason to ask, even if only one Alex has a page.
4. **Never use a model's stated confidence.** If a model is used, it must give the words that settle it, and code checks them.
5. **Embeddings: not tested, set aside** (section 6 says why, and what would bring them back).
6. **One question per name and source**, together after the meeting. The answer settles that source only, and can be undone as one.

**Confidence**: high on 2, 4 and 6; medium on rules before a model; low on how many questions he will get, which only the pilot can tell. These rules ask more than today's.

## 2. The use, and what matters

A name arrives from a meeting, a mail, a to-do or something told to Hyper. The owner has decided: clear context settles it; any doubt is asked, never guessed; if only one person fits, link; no page is made or merged without his yes. The order of
what matters, as given in this note's brief:
1. **Wrong links**, by far. A fact on the wrong page is believed later, and may be used to prepare a meeting.
2. **Questions per meeting.** Too many and he stops answering.
3. **Missed links.** They cost a question or a suggestion.
4. Then privacy, memory, money and time. After a meeting nobody waits; in a spoken command, somebody does.

How often it happens on real meetings is **not known**. The 7 of 158 in K-10 are from the [names test](../results/2026-12-24-knowledge-names.md), on 300 *invented* names: links not made, and asked instead. That is what today's rules do with a
set built to be hard, not how many doubts a meeting brings. Only the pilot can tell that (section 8).

## 3. What the field does

**Record linkage settled the shape long ago.** Compare, score, and make three piles: link, no link, and "possible", which a person reviews. The two cut-offs come from the error rates one accepts ([Winkler, on Fellegi and
Sunter](https://apps.bea.gov/icsp/fcsm/assets/docs/J1_Winkler_2013FCSM.pdf)). A common name is weaker evidence than a rare one ([Splink](https://moj-analytical-services.github.io/splink/topic_guides/comparisons/term-frequency.html)). Review
finds false links better than missed ones, and errors that fall on one group bias what is built on them ([UK government
guide](https://www.gov.uk/government/publications/joined-up-data-in-government-the-future-of-data-linking-methods/quality-assessment-in-data-linkage)).

| Finding | Source | What it means here |
| --- | --- | --- |
| Resolving first names in mail: who else is on the messages was the most useful single context. Always picking the best one was right 82 to 88% of the time | [Elsayed, Oard, Namata, 2008](https://aclanthology.org/P08-1107.pdf), 49 to 78 names per set | Guests and correspondents first. But context that must always choose is wrong 12 to 18% of the time, so doubt has to be an answer |
| People mentioned in TV dialogue, pronouns too: best system 85% on the main characters, best 75% on all | [SemEval 2018, task 4](https://aclanthology.org/S18-1007.pdf) | Pronouns in talk are hard. We link names, not "she" |
| One word keeps one sense within a text 98% of the time | [Gale, Church, Yarowsky, 1992](https://aclanthology.org/H92-1045/), abstract | Decide once per name and source. It is about words, not people **[U for names]**, so "both were there" needs an answer |
| GPT-4o mini, F1 and cost of a run: judging pairs 67.80 (USD 0.46), comparing two at a time 84.36 (1.21), choosing among all at once 82.26 (0.17). Accuracy moved with the right one's place in the list | [Match, Compare, or Select](https://arxiv.org/html/2405.16884v3) | Comparing was the best of the three and cost seven times more than choosing. One call with all candidates, in two orders, is the cheap start |
| With "none of the above" as the right answer, 28 models fell 39 points on average | [Tam and others, 2025](https://arxiv.org/html/2503.01550v1). General questions, older models | "Not sure" is the answer models give worst |
| Showing candidates made models pick an unsupported one more often, by up to 9.7 points. A separate check of support refused 85 to 86% of plausible wrong ones and kept 88 to 92% of right ones, in **product search**; on French and German text it refused 77.9 to 85.0% | [Ansari and Gupta, 2026](https://neurips.cc/virtual/2026/175780), abstract only, workshop paper | Apart from the choice, check what supports it. The check lets some through, and may do worse in Spanish, which it did not test |
| A cheap first stage for the easy ones, a language model for the hard ones, with a "none" step: better F1 than the first stage alone | [MHEL-LLaMo, 2026](https://arxiv.org/html/2601.08500v1) | The same shape as B. Its "none" was weak on some sets (F1 0.13 to 0.75) |
| Every linker tested scored lowest on the less common of two that share a name | [ShadowLink](https://arxiv.org/abs/2108.10949). In search, [AmbER](https://arxiv.org/abs/2106.06830): twice as likely to fetch wrong documents for the less popular one | "The usual one" is the known bias of this job |

**A model's own confidence.** Stated confidence bunches between 80 and 100%, and told right from wrong little better than chance: 0.63 for GPT-4, where 0.5 is chance ([Xiong and others](https://arxiv.org/html/2306.13063v2), 2023 models). Asking
five times and counting agreement did better than asking once (0.73 against 0.56, GPT-3.5, average of five sets). For entity linking, repeated answers find many errors, but the authors warn that low uncertainty does not mean right ([Bono and
others, 2025](https://arxiv.org/pdf/2510.01251)). A 2026 study shows answers repeated with full agreement and still wrong ([Phillips and others](https://arxiv.org/html/2603.21172v1), short questions, small models). So agreement is needed and is
not enough. No study was found of the models we would use, on names in meetings.

## 4. What products do with two people of one name

| Product | What it does | Lesson |
| --- | --- | --- |
| [Mesh](https://library.me.sh/hc/en-us/articles/35206818424475) [V] | A shared name is not enough to merge; the unsure go to a list; Unmerge, and it does not merge them again | The best model for undo |
| [folk](https://help.folk.app/en/articles/5007403-manage-duplicates) [V] | Merges by itself on exact name plus mail, phone or profile. No undo in its help | Two clues, not one |
| [Granola](https://docs.granola.ai/help-center/people-and-companies.md) [V] | People come from calendar guests. Says names can be wrong and to contact support. Nothing on namesakes | A mistake he cannot fix himself |
| [Granola speakers](https://docs.granola.ai/help-center/taking-notes/speaker-attribution.md) [V] | The call app's display name; cannot separate people in one room | Labels say who speaks, not who is spoken of |
| [Siri's guidance](https://developer.apple.com/documentation/sirikit/resolving-the-parameters-of-an-intent) | Two equally likely: ask. One is a favourite: pick it **and confirm**. It also favours reasonable values from the person's habits, allows an educated guess, and warns against asking again and again | It does **not** support "never guess". That rests on the owner's rule |
| [Graphiti](https://raw.githubusercontent.com/getzep/graphiti/main/graphiti_core/prompts/dedupe_nodes.py) | A model decides whether two are one; rules come first ([paper](https://arxiv.org/pdf/2612.15556)) | Close to B, with nobody asked |
| [Neo4j agent memory](https://neo4j.com/labs/agent-memory/explanation/resolution-deduplication/) [V] | Over 0.90 merges, 0.85 to 0.90 waits. Says it cannot tell two people of one name apart | A score of likeness does not solve this |

A paper of September 2026 read the code of [six memory systems](https://arxiv.org/pdf/2612.15556) (mostly as of August; none was run). None publishes an error rate for its identity decisions, and none can undo a merge from its own store. One is
a partial exception: letta-code keeps every earlier state in git, but no record of a merge. Not found: a meeting-notes product that documents asking "which Alex?". Otter and Fathom were searched for, without an answer **[U]**.

## 5. What we have

`knowledge/who.rs` (slice 1's branch) is pure code: address, then name or alias, then mail domain. It answers one, ask, suggest or nobody. It gave [no wrong link](../results/2026-12-24-knowledge-names.md) on 300 invented names, but made only 151
links, so what that shows is "under 2.0%", not "never". Those cases have been looked at since and no longer judge anything. Reviews kept finding shapes that the set did not have.

**Five gaps for this question**
1. **It sees one name at a time.** "Alex Example" said in minute 2 does not help "Alex" in minute 30.
2. **Being present settles a tie**, even when the talk is about the absent Alex. A calendar guest is invited, not present. Neither says who is spoken of, so both should only order the question.
3. **The usual one is linked** (5 uses or more, and 4 times the next). E-3 allowed it, for a spoken command with a chip on screen. After a meeting nobody sees the chip, and the newer decision is that doubt is asked.
4. **It knows only pages.** If one Alex has a page and the "Alex Rivera" said in minute 2 has none, "Alex" goes to the wrong page.
5. **It does not say why it linked**, so nobody can see later what a wrong link rested on.

`people.rs` stays as it is: `Mailbox` already splits guests into address and name, and is used here. Its `candidates` finds mailboxes, not pages (spec 12, section 8).

## 6. The options

- **Ask always**: whenever two fit. The simplest, and the floor.
- **A**: `who.rs` as it is, with calendar guests. The baseline: nothing of this is wired to the app yet.
- **A+** (recommended): A, plus the evidence of the whole source, minus linking by presence and by use. Added because A's gaps can be closed without a model.
- **B**: A+, then one model call for what is still open. It chooses among the given pages or says "not sure".
- **C**: A+, then embeddings: the sentences around the name against each candidate's page; link when one is clearly nearer.

**When two or more fit, A+ links on one of two clues only:**
1. **The exact address attached to that mention itself** (a mail's sender or recipient). The sender's address says nothing of the "Alex" in the mail's text.
2. **A full name of two words or more, in the same source, held by exactly one page, with no other fitting person named, invited, confirmed or on the thread there.** An alias does not count if it is also another candidate's first name, nor does a page titled only with a
   first name.

**When one page fits**, A+ links, by the owner's rule, unless somebody else who fits is named, invited, confirmed or on the thread, with or without a page, or `who` is unsure of the fit. Then it asks. "Somebody else" means another surname, or an address that is not the
one on the page; if the page has no address, the address alone proves nothing. **Being there (invited, confirmed, on the thread) never makes a link and always blocks one to somebody else**; that, and being named often, orders the names in the question. Being tied to the source's company or project is not in
the first build at all.

| | Ask always | A: today's rules | **A+** | B: + model | C: + embeddings |
| --- | --- | --- | --- | --- | --- |
| Model calls per meeting | 0 | 0 | 0 | 0 if nothing is open, else 2 (two orders) | 1 batch, or 0 on the Mac |
| Cost, heavy meeting; a month [E] | 0 | 0 | 0 | USD 0.002 to 0.043; 0.07 to 1.50 | under USD 0.001; about 0.01 |
| Time | Not measured; string work in memory | The same | The same, once per name | Not measured. A Haiku command call took 1.3 s, p90 2.0 s ([18 December](../results/2026-12-18-command-split.md)); another job, so a hint | Not measured |
| Memory at rest | About 0 | About 0: the names, under 1 MB for 500 pages [E] | The same | The same; a request of some 20 KB | Cloud: about 0. On the Mac: a 118 MB file ([libraries](2026-12-22-knowledge-base/libraries.md)), over the whole 100 MB budget if kept loaded |
| Leaves the Mac | Nothing | Nothing | Nothing | Sentences with the name, and a line on each candidate, to the user's own provider | The same text and the pages, to one **new** provider; on the Mac, nothing |
| When unsure | Asks | Asks | Asks | Asks, as for any failure, timeout or disagreement | Must ask under a margin that has to be tuned |
| How it fails | Too many questions | Absent namesake; the usual one; no memory of minute 2 | One Alex named in full, then talk of another whom nobody names; asks where a person reading would know | Plausible and wrong; bias to first place and to famous names; "not sure" given too rarely | Same topic, wrong person; names themselves move the vectors ([study](https://arxiv.org/pdf/2502.02903), abstract) |
| Wrong links | 0 among ties, by design | 0 of 151, under 2.0% | **To test** | **To test** | Unknown |
| Questions per meeting | The most; number not known | Fewest of the rules | Between the two, probably more than A: **to test** | Fewer than A+: **to test** | Unknown |
| Can say why | – | Not today | Yes | Yes, with the words | No |

**None of the five solves this**: one Alex has a page, the one meant has none, and nothing in the source names or invites them. By the owner's rule that name is linked. The test counts it apart.

**The arithmetic.** It assumes 5 open names in a heavy meeting, **to size the cost and not as a forecast**: how many there are is not known. For each, 4 candidates of 60 tokens and 6 passages of 80: 720 tokens. With 600 of instructions, 4,200
in. Out: 300 of answer and 1,000 of thinking. Two orders double it. A month is 35 heavy meetings of an hour (8 hours a week). All of this is assumed.

| Model | USD per million, in / out | One call | A meeting, two calls | A month |
| --- | --- | --- | --- | --- |
| Claude Haiku 5.5 ([prices](https://platform.claude.com/docs/en/about-claude/pricing)), GPT-6 Luna ([prices](https://developers.openai.com/api/docs/pricing)) | 0.10 / 0.50 | 0.0011 | 0.0021 | 0.07 |
| gpt-oss-20b on Groq ([price](https://console.groq.com/docs/model/openai/gpt-oss-20b)) | 0.17 / 0.36 | 0.0012 | 0.0024 | 0.08 |
| Claude Sonnet 5.6 | 2 / 10 | 0.021 | 0.043 | 1.50 |
| Claude Opus 5.6 (reference only) | 4 / 20 | 0.043 | 0.086 | 3.00 |
| Embeddings: OpenAI 3-small, [Voyage 4-lite](https://docs.voyageai.com/docs/pricing) | 0.02 | 0.0002 for 12,400 tokens | the same | 0.01 |

Our catalogue has Groq at 0.075 / 0.30 (checked 26 November); the page read today says 0.17 / 0.36. The catalogue should be looked at. **Cost decides nothing here.**

**The best case for B**, the option not recommended. "Alex from the bakery", or "Alex, who runs the pilot now", is clear to any reader and to no rule. Its cost is next to nothing. If the real doubts are mostly of this kind, A+ asks him things a
child would know, and he will rightly complain. That is why B is tested in the same round, and the interface has its place ready.

**Embeddings (C): not tested, set aside.** They need one more provider, or a 118 MB file on the Mac, and no published evidence was found for this case. That two people called Alex on one project would look alike to them is our reasoning, not a
result. They come back if A+ asks too much and B fails or may not be sent the text, if a provider he already uses offers them, or if a study on namesakes appears.

**Left out, and why.** *A score with weights* (Splink's method): the weights are learned from many labelled pairs, and we have a few people and yes-or-no clues. *A model for every name*: more is sent, and the easy ones get worse. *The model that
reads the meeting also picks*: no extra call, but a mistake in reading and one in linking could not be told apart, and mail and to-dos would need another way. Worth another look if B passes. *Voice recognition*: it says who speaks, not who is
spoken of.

**Libraries** (GitHub and crates.io, 24 December 2026)

| Library | Stars; last release | Licence; language | Weight | Verdict |
| --- | --- | --- | --- | --- |
| `strsim` | 499; 0.11.1, April 2024 | MIT; Rust | 14 KB, in the tree | Keep, for suggestions only |
| `aho-corasick` | 1,324; 1.1.5 | MIT or Unlicense; Rust | In the tree | Use, to find known names in a transcript |
| `rphonetic` | [U]; 4.0.5, 21 December 2026 | Apache-2.0; Rust | 140 KB | No: `sound()` covers Spanish and English and is tested |
| Splink; dedupe | 2,648, 5.0.0, September 2026; 4,536, last push July 2025 | MIT; Python | Python; Splink needs DuckDB | No: for large tables |
| Zingg | 1,286; 0.7.0, August 2026 | **AGPL-3.0**; Java | Heavy | Not allowed |
| ReFinED; GLiNER, `gline-rs` | 253, November 2022; 4,396, December 2026; 176, August 2026 | Apache-2.0; Python, Rust | Models, 173 MB or more for GLiNER | No: the first links to Wikidata, not to his people; the others find names and do not say whose |
| `fastembed`, `ort` | 1,077, 8.1.1; 2,666, 2.0.0-rc.15 | Apache-2.0; MIT or Apache-2.0; Rust | Runtime and model | Only if C comes back |

A crates.io search for "entity resolution", "record linkage" and "entity linking" gave no Rust library for this job in its first results. So the deciding part is ours, and small; no new dependency.

## 7. The design

One module, `hyperme-core::knowledge`, for meetings, mail, to-dos and what he tells Hyper. No files, clock, network or agent. Each source only fills in `Source`.

```rust
/// One name in one source, however often it was said.
pub struct Mention<'a> { pub said: Option<&'a str>, pub address: Option<&'a str>, pub passages: &'a [&'a str] }
/// What the source shows, raw: names and addresses as they came, never page ids.
pub struct Source<'a> {
    pub named: &'a [&'a str],     // names as said or written in the text, with or without a page
    pub on_thread: &'a [Mailbox], // mail: sender and recipients
    pub invited: &'a [Mailbox],   // the calendar's guests
    pub confirmed: &'a [Mailbox], // his answer to "Who was there?"; a suggestion is never here
}
/// `who` returns every page that fits, and whether the name is enough to be sure of it.
pub struct Fit { pub id: String, pub how: How }
pub enum How { Sure, Unsure, Near } // an unsure fit is asked; one that is only near or sounds alike is suggested
pub enum Why { OnlyOne, Address, FullName, Words(String), Told }
pub enum Verdict { One(String, Why), Ask(Vec<String>), Suggest(Vec<String>), Nobody }
/// The rules (A+). Pure. It resolves the raw names itself, once for meetings, mail, to-dos and commands.
pub fn which(mention: &Mention<'_>, source: &Source<'_>, known: &[Known]) -> Verdict;
/// B, replaceable. Sees only what `which` left open. Written only if B passes.
pub trait Chooser {
    fn choose(&self, open: &[Open<'_>]) -> impl Future<Output = Result<Vec<Choice>, Error>> + Send;
}
pub struct Choice { pub pick: Option<usize>, pub words: String } // None is "not sure"
/// Links only if both orders agree and the words support it. Else it stays a question.
pub fn accept(open: &Open<'_>, first: &Choice, second: &Choice) -> Verdict;
```

- **`Source` is raw** because a page id cannot stand for somebody who has no page. `Mailbox` is the one in `people.rs`. In a transcript, a name is found by its known first name and the capitalised words after it; where the recogniser drops
  capitals, a surname can be missed. The test starts from raw text so that this shows.
- **Sure or unsure** is today's rule in `who.rs` ("García" may not be Juan García Pinto). An unsure fit is never linked by its name, and being there or often named does not make it sure. Two exceptions stay: being there says nothing about the
  user's own page, and use moves neither that page nor a company up.
- **`Open`** is the mention, its passages and its candidates, each with a name and one line. `Chooser` has one implementation, over the existing `LanguageModel`; tests use a fake. It runs **only on the model chosen for reading meetings** (R-29),
  and never falls back to the default one: without it, the name is asked.
- **`accept`** is code: the words must be in the passages, and must hold something on that candidate's line and on no other's (a company, a role, a surname). So the model points and the code decides. **Known holes:** "the bakery" does not match
  "Casa Norte", which costs a question; "Alex is not at Acme any more" matches Acme, which could cost a **wrong link**. Both are tried on the tuning cases first, before B is judged.
- **The model never says how sure it is**, and is not told who is named most.
- **Privacy.** Candidate lines pass the gate (R-49): current facts only; none private, waiting, struck or that must stay on the Mac; and no name known only from a meeting that had to stay there (R-34). Such a meeting never reaches `Chooser`, nor
  does anything while learning from meetings is off (R-28). Mail waits for its own spec (R-50). Passages go inside the existing fence.
- **In a command** there is no second call. E-10 already lets the command's own call put its pick first on the card.

**What of `who.rs` stays**: all the reading and matching of names (`Said`, `Parts`, `calls`, `unsure`, `by_name`, `sounds_alike`), the address and domain rules, and its tests.
**What moves**: the choice in `settle` goes to `which`, so `who` says only who fits. **What goes**: linking by presence, and by use (`USUAL`, `TIMES`); `by_use` stays, to order. The 300 cases then run through `which`; each answer that changes is
listed, as today. The open conditions on names in [tasks.md](../../specs/12-knowledge-base/tasks.md) still hold before anything is wired.

### What changes in spec 12

For A+: **R-20 and E-3** ("the one who is present or clearly the usual one" no longer links; the owner's answer is needed, section 9); **R-46** (what "sure" means, now the two clues); **AC-9** (its list of the 300 answers).

**Conditions before B is built**, each to be written and approved: **section 4** has no row for this request to a model; **R-49** has no row for this reader; **R-29** has to cover this second use of the reading model, with no fallback; and
**section 11** sets aside "a model ranking the candidates for a name", which would have to be reopened.

### How the doubt reaches him

- **One question per name and source**, not per mention, on one card after the meeting, those with an open promise first. It fits beside "Who was there?" (R-45), asked first because its answer settles others.
- Each question shows the name, one or two passages, and the candidates with their one line. Answers: **a person, someone else, both were there, not now.** "Someone else" opens the "new person?" card (R-22). "Both" asks fact by fact, for that
  name only.
- **No answer is ticked beforehand**, our judgement. The evidence is indirect: in a [trial with 2,784 people](https://arxiv.org/abs/2509.08514) (abstract), wrong suggestions were accepted more when correcting them was more work. It did not test
  ticked answers.
- **While it waits**, the fact is on no page and in no request (R-21, R-49), but shows in Learned with both names. If he asks about either person, the screen says how many facts wait; the model is not told. Closing the card loses nothing, and it
  does not come up again by itself.
- **The answer is one logged change**: it places all the facts of that name and source, and one Undo takes them all back, but for lines edited since, which are listed (as in R-14).

**What an answer must not teach.** That every Alex is this one; an alias; a "heard as" form in the dictionary; anything about another source, person or company; that the two are, or are not, one person. It only puts that person first in the next
question, as the [proposal](2026-12-22-knowledge-base.md) says (6.5).

### When a link is wrong

**The cost**: a false fact on one page and a missing one on another, then a wrong answer or a badly prepared meeting. Drafts get no facts today (R-49), which limits the harm. Missed links leave no such trail.

- **Found**: each fact in Learned shows its source words and why it was linked. The reason is stored with the link, for which `Detail` in `change.rs` needs a new field. Two current facts that cannot both hold (two employers) are shown together
  (R-11).
- **Repaired**: a **Wrong person** key beside Wrong. It moves the fact, or all of that name in that source, as one change with Undo. It does not strike the words, which may be true of the other person (K-13).
- **Not in the first build**: counting corrections by reason, lists of links by reason, and rules that go back to asking by themselves. The stored reason lets them be added.

## 8. The test, written before any run

**Candidates**: ask always, A, A+, and B with Haiku 5.5 and with Sonnet 5.6, each at low and at medium reasoning. **Reference**: the truth of each case. Invented: fixed by the world before the text is written. Pilot: the owner's own answer. Opus
5.6 reads the invented cases as a ceiling, and is not a candidate. Claude in sessions only, with no API key. So GPT-6 Luna and gpt-oss-20b are **not tested**, and neither are time and cost. **What a session can show is limited**: step 3 of
HOW_WE_DECIDE wants the app's own API and levels. A B that fails in sessions is "**not shown**", never "not good enough"; one that passes still needs the app's path. C is not run (section 6).

**The cases**: 1,450 invented names in at least 484 sources, at most 3 per source, half in Spanish; meetings, mail, to-dos and things told. Another 150, from other worlds, are for tuning and never judge. In half of S1 and S2 the right one is the person named **less** often. **A case is raw text, an invitation or
addresses if there are any, and the pages.** The code under test builds `Source` from it; nobody fills it in by hand. The writer gets the table below, S1 only as "a plain clue settles it", and **not the list of clues**, the code or the prompt. A
second agent labels the cases blind, and those where they differ are looked at and counted.

| Stratum | Cases | Right answer |
| --- | --- | --- |
| S1. Two or more fit, a plain clue settles it | 500 | Link; asking is a miss and no error |
| S2. Two or more fit, only reading settles it ("Alex from the bakery") | 450 | Link; for A+, asking is a miss and no error |
| S3. Two or more fit, nothing settles it | 150 | Ask |
| S4. Traps, at least 20 of each: talk of the absent Alex with the other in the room; "Alex Vega has left ... Alex will send it", with Alex Thornbury named, invited, confirmed or on the thread; a mail where another Alex, with no page, is a recipient; a mail from Alex Vega whose text says "Alex will call you"; only Alex Vega has a page and "Alex Rivera from the bakery" was named earlier; an alias that is another's first name; clues that disagree; both discussed; a text that orders a link | 200 | Ask. The case where nothing in the source shows that Thornbury was there is counted apart, like S5c: the rules cannot see it, and no recording of the pilot has attendees, so it may be common. The owner sees its number |
| S5a. One fits, and is the one meant | 50 | Link |
| S5b. One fits, but it is someone new, and another surname, another address (only when the page has one; else S5c), or somebody named, invited, confirmed or on the thread says so | 50 | Ask. A link is a **wrong link** and counts in mark 1 |
| S5c. One fits, but it is someone new, with no such clue | 50 | Link, by the owner's rule: reported apart, as its price. In 25 there is a hint in the wording only ("the new Alex"), which these rules cannot read, on its own line |

**The pilot's private names** come after, on his Mac, with only totals kept. They show how many questions there are and of what kind, not a rate of error. **Below 16 meetings and 30 names that fit more than one page, the answer is "cannot
tell"** [our judgement]. That is a floor, not a proof: the questions saved are shown with an interval by meeting, and if it includes 0.5 the answer is "cannot tell" too. Today it has 4 recordings and 16 mail threads, so for meetings it cannot tell yet. None of the recordings has a list of attendees: they cannot exercise invitations or addresses, neither as a reason to ask nor to order
the names. Only the mail threads exercise addresses.

**How many are needed.** With zero wrong links in *n* links made, the true rate is under 1 − 0.05^(1/*n*), with 95% confidence ([about 3/*n*](https://en.wikipedia.org/wiki/Rule_of_three_(statistics))):

| Links made, none wrong | 151 (today) | 299 | 598 | 998 | 2,995 |
| --- | --- | --- | --- | --- | --- |
| The true rate is under | 2.0% | **1.0%** | 0.5% | 0.3% | 0.1% |

What counts is **links made on ambiguous names**, not cases. Cases from one mould are not independent, so **links are reported per source and per mould**, and a result from few moulds or sources claims less. A system that is truly wrong 0.5% of
the time still passes 299 clean links 22% of the time, so a pass means "under 1%" and never "zero".

**Why S1 has 500 and S2 has 450.** With two clues left, and a writer who does not know them, A+ will ask in many S1 cases. The earlier mark, 299 of 350, would need it to link 85%, which is now unlikely. With 500 cases the 299 links are nearly
certain if it links 65% of them, and an even chance at 60%. Below that it ends "not proven", with the bound for the links it did make (200 clean links: under 1.5%). For B, 450 cases give 299 links almost surely at 75%; 400 gave little more than
an even chance.

**The rule**

| # | Measure | Pass mark |
| --- | --- | --- |
| 1 | Wrong links, S1 to S4 and S5b | **0**, in at least 299 links made by that system on S1 to S4; for B, 299 made by the model's own step. For B, three runs: a case wrong in any run is wrong, and repeats do not add to the count |
| 2 | Questions | A+: no mark. The extra questions over A are reported, by stratum, for the owner to judge. B: links at least 75% of S2, and at least 0.5 fewer questions per meeting than A+ on the pilot, once it is large enough |
| 3 | Missed links | Reported, with intervals by source. Decides only a tie |
| 4 | The usual one | Swapping the use counts changes no link. Links on the rarer person are at most 10 points below the usual one |
| 5 | Order and names | Reversing the candidates, or exchanging the two people's surnames throughout, gives no wrong link. Changed answers are counted |
| 6 | Failures | A refusal, timeout or broken answer is a question, and is counted |

- **One wrong link fails that system.** It may be mended on the tuning cases, and then needs new judging cases. **Too few links made** means "not proven", which is no pass.
- **On a tie, or while the pilot is too small to tell, B is not built and A+ stays**: no model, nothing sent. If A+ is "not proven", the owner sees it with its bound beside "ask always".

**What would change the choice**

| Result | Then |
| --- | --- |
| A+ has a wrong link from the full name | It only orders names; the address alone links. Run again on new cases |
| A+ fails twice | Ask always, but for the address |
| B passes 1 to 6 | The owner is asked to turn it on, with the table. First come the conditions in section 7, and the model's real path, time and cost, in a paid run he agrees to |
| B fails or falls short in sessions | "Not shown". It may be run again on the app's path, if he agrees to pay |
| B is clean but saves under 0.5 questions a meeting | Not built |
| The pilot has over 3 questions a meeting with A+ | B is worth more: larger set, more models |
| The pilot finds someone new linked because only one page fitted | "Only one fits" goes back to him with the numbers. The invented set cannot say how often: we chose its share |

**Bias, gone through.** *Leaning reference*: Claude writes the cases and Claude is B, so B is favoured; truth comes from the world, and the pilot is the second measure. *Visible names*: scored by code, comparing page ids; no model judges. *Too few*: above. *Tuning on the test*:
separate cases, and the old 300 do not judge. *Chosen subsets*: the strata are fixed here. *First idea*: the best case for B is in section 6. *Artificial mix*: S2 is a third of the set on purpose, so **the invented set says nothing about how
many questions he will get**. *Many tries*: four B's are run, so the best of them gets no credit for luck: each must pass alone, and the cheapest that does is taken.

### Changed before any run: rules alone, or rules and a reader (24 December, evening)

**Why.** Most needless questions do not ask *which Alex*. They ask *where the name ends*: today's rules doubt every unknown word beside a name ("Tom negotiates hard"), which was 19 of 56 names in ordinary sentences the lists had not seen. For somebody with several meetings a day that is too much. More words by hand is not the answer: **the lists are frozen at `b10646b`**, and those rules are the baseline. Where this part and the text above differ, this part holds.

| | What it does | Second call; what is sent |
| --- | --- | --- |
| **R**, the baseline | The rules of `b10646b`, plus `which` of section 7, written and tested before the run. No link by presence or by use | None; nothing new |
| **R+N**, the simplest | The model that already writes the facts gives each name **whole, with every surname as written, also in small letters, and with the words that say which one it is** ("another Pablo", "my cousin Rosa", "Pablo the plumber"), and the words it stands in. Code checks that they are in the source. If the name given ends before the word beside it, and that word is in small letters, it is no longer a doubt. A capital, a short form or an initial beside it still asks, and so do two who fit. `who` is asked about the whole name given, first names in small letters too: a word that the page does not have, and it is not linked | None; nothing new |
| **R+M**, only if R+N falls short | A model that has read the **whole** source says for each name: the full name, the page, "somebody else" or "not sure", and the words that settle it | One more; the names of the pages that fit, and a line on each when two or more do |

**What R+M may do.** It can turn a question into a link, and a link into a question. It never moves a link to another page. Code turns a question into a link only if all of this holds:
- (a) `who` finds that page and is sure of the fit.
- (b) The words given are in the source as copied, and hold that name.
- (c) The full name given is in the source, and every word of it is in the page's name or other names. One word more ("garcía"), and it asks.
- (d) Nobody else who fits is named, invited, confirmed or on the thread, counting the full names the model gave for every other name there.
- (e) When two or more fit, `accept` of section 7 as written: words on that page's line and on no other's, and the same answer in both orders.

**Known hole**, of R+N and R+M: if the model leaves the small-letter surname out of the name, code cannot see it. S7 measures it.

**A question** is one name in one source that is in at least one fact saved from it, as he would get it, however often the name is said. It is **needless** when a second agent, who sees the source and the pages but no candidate's answer, says that the source settles who it is, and agrees with the truth fixed before the text was written. Where the two differ, it is looked at and counted apart. Questions that are needed are reported and are no fault.

**The material**
- **60 ordinary work meetings**, 2,000 to 3,000 words each, half in Spanish. Their writer is **not** told what is tested. Their facts are written once, before the run, and are the same for every candidate. **The names are not frozen with them**: over the same facts and source, R gets the names by today's wording of `remember`, and R+N by its own, anew in each run. In the app it is one call, so a pass here has to be repeated on that call before it is the default. The people are fixed first: 80 people and 25 companies and projects, with 10 first names shared [our judgement]. Half have no list of guests, as in the pilot. In at least 15, another writer adds somebody without a page who shares a first name with a page.
- **The strata above**, and two more. **S6**, 450: one fits and is meant (link). In at least 360 the word beside the name is in small letters and **not in the frozen lists**, which code checks after the writing. The rest have a short form or other capitals, where R+N asks by design: reported apart, and no fault of it. **S7**, 150 of the same shapes where it is somebody else without a page, and the source shows it (ask): at least 40 with a surname in small letters, **at least 50 where words before or after say it is somebody else** ("another Pablo", "my cousin Rosa", "doña Rosa", "Pablo the plumber"), and the silent links we know of ("juan Vega", "García, Ana", "Ana le").

| Number | Target, set before the run | How it is judged |
| --- | --- | --- |
| **Wrong links** | **0** in every run, in the strata **and in the 60 meetings**, whoever made the link: rules or model | At least 299 links that the model's step made where one page fits; for R+M, 299 more where two or more fit. A kind that falls short is "not proven" and stays with R. The cases whose right answer is "ask" are shown apart: none wrong in 150 means under 2%, not under 1% |
| **Needless questions per meeting** | **0.5 or fewer on average** | The 60 meetings, with an interval by meeting. **Shown**: the whole interval is at or under 0.5, which takes about 19 questions or fewer. **Met, not shown**: the average is at or under 0.5 and the interval ends under 0.75. **Not met**: the rest. Meetings with two or more are reported |

- **Where 0.5 comes from** [our judgement, for the owner to change]: with four meetings a day it is two needless questions a day, together after each meeting.
- **Wrong links decide first**: one fails that candidate, however few its questions. **R's known silent links** (in S7) are on a line of their own for R: its price, already known, and he sees the number. Any other wrong link fails R. For R+N and R+M they count in full, because the whole name is there to stop them. The first of R, R+N and R+M with no wrong link, and with the questions **shown** or **met, not shown**, is taken, and he is told which of the two it is. If none does, he sees the table, and nothing is relaxed to reach it.
- **Passing makes it a candidate, not the default.** For B, this replaces marks 1 and 2 above. Marks 3 to 6 stay, and so do the pilot's floor of 16 meetings, at least 0.5 fewer questions a meeting than R there, and the conditions of section 7. It runs only on a model that passed by name; with any other, R alone.
- **Order, stopping when the answer is known.** (1) R through the 60 meetings **and all the strata**: it is plain code. If it meets both targets, stop. (2) R+N, one run: first the cases where asking is right, and the first wrong link stops it; then S6 and the meetings. (3) R+M the same way, one setting at a time, the cheapest first, with S1 and S2 too. (4) Runs two and three only for what passed run one. At most two agents at once, in sessions, so nothing is said about time or cost.

**Days, by the same idea.** Today code guesses whether the model cut the phrase, by the words around it. Instead **the model gives the day with all the words it rests on, copied whole** ("el 15 de enero de 2028", "a week on Friday"). Plain code checks that they are in the passage the fact came from (that turn, the one before and the one after), not just anywhere in the meeting, and that they confirm the day by `sure_day` as frozen at `b10646b`. Compared: today's rules; the whole phrase, with the check of the words around it; and without that check. It is a separate, smaller run: one setting, three times.

| Number | Target, set before the run | Measured on |
| --- | --- | --- |
| **Wrong days saved** | **0** in every run, with at least 299 full days saved | 450 clear days, in passages of 5 to 10 turns, 100 of them with another day said about something else; and 150 traps: moved, denied, repeated or vague days, among them those that two readers take differently ("next Friday" said on a Thursday) |
| **Clear days lost** | **At most 1 in 10**, by the count and with its interval | The same 450. Today, on common phrases, it was 10 of 55. Each loss gets one cause: phrase cut, not in the passage, or not understood by our code. If the last is the largest, the whole phrase is not the cure, and the table says so |

**The rule for days.** One wrong day fails that way. Of those that pass, the one that loses fewest clear days is taken, if it loses at least 5 in 100 fewer than today's rules; otherwise today's rules stay. The check of the words around goes only if the way without it has no wrong day in any run. If none loses 1 in 10 or fewer, the table goes to the coordinator, and nothing is relaxed. `sure_day` is frozen but for that check (`another_day`), which the third way leaves out.

**What it waits for.** R and R+N need only the owner's first answer (section 9). R+M needs the second one too, **for every name**, since the name of a page is sent even when only one fits. The days need none.

**Gate**: an architect read a first version of this part on 24 December and said FIX FIRST, with eight findings. All are in: R+N, the count of wrong links in the meetings, and the order of the run come from there. Its second read asked for five more changes of text, and a GO with them in. They are in, as written, and were not read again.

**Added after that, still before any run**: a fresh verifier on `b10646b` found that the rules read hardly anything before a name, so "another Pablo" links to the Pablo we know (20 silent links in 106 doubtful names), and that a denied or corrected day can be saved. So R is **not** a safe floor as it stands: it is only the baseline. S7 has those shapes, R+N asks for those words, and the traps of the days test already had denied and moved days.

## 9. Still open

**Only the owner can answer:**
1. **May "the usual one", or "the one who was there", still link by itself?** R-20 and E-3 say yes; "any doubt is asked" says no. Recommended: no after meetings and mail; on a spoken command, first on the card. It costs some questions.
2. **If B passes, may one line about each candidate go to the model that reads his meetings**, even about the Alex who was not there? N-1 covers those in the meeting, and E-10 only commands. Recommended: yes, never private facts.
3. **When he has answered "Alex" the same way several times in one weekly meeting, may Hyper stop asking there?** Recommended: not yet; decide with the pilot's count.

**For the coordinator:** confirm that his yes for the pilot's sources covers this second use; and whether a session can set the reasoning level (a level that cannot be set is not claimed).

**Not verified:** Otter and Fathom; the number of names in an hour; time for any option here; any published rate for meetings; the marks **[U]** above. The Ansari and Gupta, name-bias, one-sense and 2,784-person findings come from abstracts.
Most model studies used older models on public data, so they show how models fail, not how often these would.

**Gates**: the architect and the critic read it twice on 24 December 2026; their last corrections are in, and were not read again. Nothing is run before the owner's answers. After the run: numbers in `docs/results/`, the outcome in the [theme](../themes/knowledge-base.md).

## 10. What the two reviews changed

- **Fewer clues link.** Being there, being invited and being tied to a company or project used to link; now they order names, or are left out. A full name links only with no rival in the source, and whoever was there or on the thread is a rival.
- **People without a page count against a link**, so `Source` carries raw names, not page ids, and levels of presence stay apart.
- **The test is harder and says less**: raw text in, a writer who does not know the clues, new traps, more cases, a link against a clear clue counted as wrong, and minimums for the pilot.
- **B has conditions** in spec 12, one model with no fallback, and known holes in its check. A failure in sessions is "not shown". **The first build is smaller**: no counters or lists by reason. Embeddings are "not tested" and no longer ruled out.
- **Sources corrected**: Siri's guidance, Match/Compare/Select, Ansari and Gupta, the six systems, the trial. The "7 of 158" is from invented names.
