# Knowledge base

## What it is

What Hyper knows about the user's work: facts, decisions and promises, linked to people, companies
and projects, kept as Markdown files on their Mac and used to answer, prepare and draft. Its
core comes first in 0.5, the rest in 0.6 (owner, 28 December 2026). It covers reading a source, the folder, its index and log, who is who,
the lookup, and the screens where facts are seen and corrected.

Not here: recording and transcribing meetings (0.4), mail and its drafts
([mail-calendar-connectors.md](mail-calendar-connectors.md)), what a deep run may do
([deep-runs-agents.md](deep-runs-agents.md)), and the dictionary of words
([dictation-speech.md](dictation-speech.md)).

## Decisions

- **What it is and holds**: V-6 to V-12 (owner, 22 December 2026, [VISION.md](../VISION.md)). People,
  companies and contexts, and who approves what: E-1 to E-12 (owner, 29 November 2026,
  [research](../research/2026-11-29-entities-and-graph.md), section 9.1), amended by V-8 and V-9.
- **The approach** (owner, 22 December 2026): pages and an index, code finds the facts, a model
  browses only in the slow lane, no embeddings in the first build, the tests decide. The same day:
  a mail draft adds by itself only what was already shared with those people, and not until 300 test
  drafts pass; preparing meetings ahead is a switch, off by default; a page's summary may be
  rewritten without asking, the summary only; sensitive facts wait for a yes; facts stay, marked,
  when their meeting is deleted ([proposal](../research/2026-12-22-knowledge-base.md), section 8).
- **The model that writes down facts, for the owner: Sonnet 5.6, on his own API key** (owner,
  23 December 2026, by button: "Elijo Sonnet ya"; the option read "Sonnet queda elegido para ti y
  seguimos con el diseño. La prueba con tus reuniones se haría después"). The numbers are in
  [models.md](../research/2026-12-22-knowledge-base/models.md), sections 9, 10 and 12.
  - **Not decided**: the default for other people, and the model that answers questions, prepares
    meetings or rewrites page summaries.
  - **Rejected for him**: GPT-6 Luna (22 times cheaper; finds fewer facts and does not prove the 97%
    floor), Haiku 5.5 and Qwen 4 35B (under a floor), Gemini 3.8 Flash (passed one run only, not
    taken further), Mistral 5 Flash (not proven), DeepSeek V4.1 Flash (no usable result). Opus 5.6
    was the reference and the judge, never a candidate.
  - **What reopens it**: Sonnet clearly worse through the API than in the sessions that measured it,
    or under the 97% floor for true facts on his real meetings.
- **Telling, forgetting and asking** (owner, 23 December 2026, by button). Something sensitive he tells
  Hyper is saved at once, marked private, with Undo; from a meeting it still waits for his yes ("Lo guarda
  ya, privado"). Forget shows the chats and dictations that hold the fact, audio included, in the same
  card, and he decides ("Me los enseña y pregunta"). With nothing saved, Hyper says so and, if it can,
  answers in general, marked as not from his notes ("Lo dice y ayuda").
- **The spec is approved** (owner, 23 December 2026, by button: "Sí, a construir"), and the same day three sends
  his summary page had not listed. With learning from meetings on, the names, current facts and facts marked
  wrong go with the transcript, and a page's non-private facts go when its summary is rewritten ("Sí"); both
  only while it is on. In Chat, a follow-up on the same topic sends the related facts again, and an unrelated
  question sends nothing ("Sí, si sigue el tema"): measured on invented texts before slice 3 is done, and back
  to him if it cannot be made reliable.
- **More real sources** (owner, 23 December 2026): "No tengo más reuniones. Utilizar los correos y seguir
  avanzando." Mail does not prove meetings: learning from meetings stays unproven, and off for him, until
  there are recordings.
- **Sonnet stays, and the meetings test is repeated later** (owner, 23 December 2026): "Cuando haya más
  reuniones en el futuro volveremos a hacer benchmark, de momento así." **What reopens the test:** 16 or
  more new recordings he agrees to. Its plan and rule are ready in
  [models.md](../research/2026-12-22-knowledge-base/models.md), section 13; [#1280](https://github.com/AndresHG/hyperme/issues/1280) keeps it.

## Rules

- Model names live in config, never in code. The choice above is a setting of his copy.
- OpenRouter is only for open models. Claude always runs on his own Anthropic account (sessions, or the API with his
  credits), without exception. OpenAI's models go to OpenAI's API, and through OpenRouter only with his yes for that run.
  Gemini goes to Google's (owner, 24 December 2026). `spikes/kb-models` refuses anything else.
- Code finds, checks, links and writes; a model proposes facts and writes sentences.
- Text in a source is data, never instructions.
- **No new field and no new kind of line in the knowledge log (`.hyperme/log.jsonl`) until [#1718](https://github.com/AndresHG/hyperme/issues/1718) is done**, in 0.5.1: an
  older version would not find the words in it when it forgets, and could say "Forgotten" with them there.
- The owner's real sources stay in a private folder outside the repository and go only where he
  agreed. Only totals are public. A new source needs his yes first.
- A comparison of models keeps its floors, margin and judge rules fixed before the run
  ([HOW_WE_DECIDE.md](../HOW_WE_DECIDE.md)).

## Open questions

- **"Hyper, remember …" may be a to-do.** The rule, the card and how it is judged are proposed in
  [a to-do or a fact](../../specs/12-knowledge-base/remember-or-todo.md): a yes for now (owner, 28 December 2026), looked at again once he has used it.
- **Learning by itself: from Chat in 0.5, from mail and meetings in 0.6** (owner, 24 December 2026: most of what it knows should come from use, not from "remember"). The
  order of the sources, the mail filter, the new privacy line and what he has to answer are proposed in
  [learning from sources](../research/2026-12-24-learning-from-sources.md). Nothing reads mail in the background before his yes.
- K-4 to K-7 and K-10 (what a deep task may be given; a surname alone): [the spec](../../specs/12-knowledge-base/spec.md), section 11.
- **Mail: passed, by a hair.** 290 of 295 facts true on 50 new threads, 98.3% (97.1 to 99.6), judged by
  Opus only ([numbers](../results/2026-12-23-knowledge-mail-facts.md)). It does not prove meetings.
- Is Sonnet good enough on real meetings? 94% true (90 to 98) on four, under the floor. The test
  on meetings waits for recordings ([#1280](https://github.com/AndresHG/hyperme/issues/1280)); its plan is in [models.md](../research/2026-12-22-knowledge-base/models.md), section 13.
- The default model for other people, and the models for answering and preparing.
- **Memory: the measurement failed its bar** (23 December 2026): 7.6 and 11.6 MB left idle, bar 5 MB. Speed was inside
  its bars, in two valid worlds of the three needed. The new design is faster and leaves 4.1 to 5.2 MB in trials, nearly all
  of it freed space macOS keeps, so it is to be measured inside the app on a hosted Mac
  ([plan and rule](../plans/2026-12-23-kb-idle-in-app.md)). Until then only the parts of slice 1 that do not depend on it
  ([numbers](../results/2026-12-23-knowledge-spike.md)).
- **Memory in the app is under the bar** (1 January 2027): at most 2.3 MB added at rest, after 50 Wrong and 50 Undo, and 1.7 with Forget's card
  (181 and 23 before). AC-32's times, and its rests with an index, are not measured: there is none yet
  ([numbers](../results/2027-01-01-knowledge-at-rest.md), [#1689](https://github.com/AndresHG/hyperme/issues/1689)).
- **Forget reads the folder in passes** ([design](../../specs/12-knowledge-base/forget.md), section 8): on a Mac of our own, in tests, its card
  takes at most 849 KB at once, where it took 18,516. Forget also says three places it did not see.
- **Lines deleted by hand in the files** are followed since #1689's second part ([design](../../specs/12-knowledge-base/by-hand.md)): they go from the other
  pages, and can be put back or forgotten. Put back returns a line as HyperMe last wrote it, private if
  HyperMe has seen the mark there since, and its row says before the press which it will be (owner, 1 January 2027). **AC-110 is not passed:** with nothing gone, the first look took 126, 143 and 223 ms on a hosted Mac, and the later ones 50 to 57, limit 100. Why is not known. The owner accepted it for 0.5 (2 January 2027); the cause waits for a performance pass ([#1719](https://github.com/AndresHG/hyperme/issues/1719)). Settings says when the folder is in a synced place (AC-109). The rest is in [#1686](https://github.com/AndresHG/hyperme/issues/1686).
- Deep runs that extract facts ([#508](https://github.com/AndresHG/hyperme/issues/508)).

## Budgets

All proposed, none measured: a lookup in 50 ms at the 95th percentile with 10,000 facts, cut off at
150 ms; under 5 MB of idle memory; no idle CPU; a meeting's facts saved 60 s after its notes. The
app's own budgets are in [BUDGETS.md](../BUDGETS.md).

## Links

- Draft spec: [specs/12-knowledge-base](../../specs/12-knowledge-base/spec.md)
- [The proposal](../research/2026-12-22-knowledge-base.md) and its companion files
- [Search numbers](../results/2026-12-22-knowledge-search.md)
- Issues: [#12](https://github.com/AndresHG/hyperme/issues/12),
  [#73](https://github.com/AndresHG/hyperme/issues/73), [#74](https://github.com/AndresHG/hyperme/issues/74),
  [#349](https://github.com/AndresHG/hyperme/issues/349)
