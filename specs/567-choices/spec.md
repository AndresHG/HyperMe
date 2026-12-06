# Choices: pick one of a fixed set, with a confidence score, first for routing voice commands

- **Status:** draft, 6 December 2026. Not approved: no production code until the owner approves it
  in his own words.
- **Issue:** [#567](https://github.com/AndresHG/HyperMe/issues/567). **Size:** L.
- **Owner of delivery:** the 0.2 coordinator.
- **Builds on:** spec 560 (provider layer, PR 562, draft). This spec replaces spec 560's slice 4
  (R-40 to R-44, AC-40, AC-41) and amends its R-1b (below).
- **Amends:** spec 27 R-8a (stage 2 may run on a model of its own, through this capability).

## Problem

Several features ask a model the same kind of question: "which one of these?". Voice commands do
it today in stage 2 (spec 27, R-8a): when no keyword row decides, the classifier on the cleanup
provider (Groq `openai/gpt-oss-20b`) is asked in words to write back one row name, and
`stages.rs` reads the answer with `named` (exactly one known name as a whole word). Later features
have the same shape: which tracker a ticket goes to, which context a note belongs to, whether a
mail thread waits for the user, whether a call is a meeting worth transcribing.

Asking in words has three weaknesses. The model can answer with no name, or two (the answer is then
thrown away). There is no measure of how sure it is, so the app cannot act differently on a coin
toss. And the answer has to be generated, which costs output tokens and time.

OpenAI's Decisions API, generally available since 22 October 2026, answers exactly this question
type: it returns one of the caller's choices, a probability for each, and a confidence, charges
only for input, and OpenAI says it is about ten times faster than the same model through its other
APIs. The owner, 6 December 2026: "test it … I think this is a very like a clean feature that will
be later used in many other places. So I want this to be done and built properly."

## Goal

1. One capability in the provider layer, **choices**: the caller gives instructions, the input as
   data, and a fixed list of choices with short descriptions; it gets back exactly one of its
   choices with a confidence when the provider gives one, or an invalid answer. Nothing else.
2. It works on every language-model provider: natively on OpenAI's Decisions API, and in words on
   any other model (today's stage 2), so no caller depends on one provider.
3. Each place that uses it picks its model in config, with model names in config, never in code.
4. The first user is stage 2 of voice commands, and it moves only if the bench shows Decisions is
   better there (R-30), and the owner says yes.

## Words used here

- **Choice question**: instructions, an input, and a list of 2 to 255 **options**, each a value and
  a short description.
- **Chooser**: something that answers a choice question. One trait, several implementations.
- **Confidence**: a number from 0 to 1 that the provider returns with its choice. OpenAI does not
  define it beyond "a separate confidence field" next to the per-choice probabilities, and does
  not call it calibrated; this spec treats it as a ranking signal until the bench shows how it
  behaves (R-13).
- **Use**: one place in the app that asks choice questions, such as `route` (stage 2).

## What OpenAI's Decisions API is (checked 6 December 2026)

Sources, all read on 6 December 2026: the announcement
([openai.com/index/decisions-api](https://openai.com/index/decisions-api/), dated 22 October 2026),
the API reference
([developers.openai.com/api/reference/resources/decisions/methods/create](https://developers.openai.com/api/reference/resources/decisions/methods/create)),
the guide ([developers.openai.com/api/docs/guides/decisions](https://developers.openai.com/api/docs/guides/decisions)),
the pricing page ([developers.openai.com/api/docs/pricing](https://developers.openai.com/api/docs/pricing))
and the model page ([developers.openai.com/api/docs/models/gpt-6-luna](https://developers.openai.com/api/docs/models/gpt-6-luna)).

| Item | What the docs say | Source |
| --- | --- | --- |
| Endpoint | `POST /v1/decisions`, `Authorization: Bearer` | Reference, guide |
| Model | `model` is required; only `gpt-6-luna` is supported (one snapshot, `gpt-6-luna`) | Reference, guide, model page |
| Input | `input`: a string, or messages (user, developer; system is treated as developer), text, images and JSON parts; no audio or files | Reference, guide |
| Questions | `questions`: 1 to 400 per request (200 in the beta). Types: `predicate` (yes or no, a probability), `choice` (2 to 255 unique `{value, description?}`, values a string or boolean), `score` (2 to 10 levels). Each has `instructions` and an optional `name` | Reference, guide |
| Answer to a choice | `{"type": "choice", "name", "choice", "probabilities": [{value, probability}], "confidence"}`, in question order | Reference |
| Refusal | Any question may come back `{"type": "refusal", "name"}`; the others still get answers | Reference |
| Usage | `input_tokens` (cached ones included), `output_tokens` (0 in the examples), `total_tokens`, cache details | Reference, guide |
| Not in the request | `store`, `metadata`, `temperature`, `stream`, `max_output_tokens`: not documented. Streaming and batch are not documented for Decisions | Reference (absence, not a stated exclusion) |
| Price | USD 0.10 per million uncached input tokens, USD 0.01 cached; **output is not charged**; regional processing adds 10% | Announcement, guide, pricing page |
| Speed | "Up to 10x faster than GPT-6 Luna through the Responses API". No p50 or p95 from OpenAI. Customer claims (Box about 5x, Sierra under 280 ms p95) are theirs, not checked | Announcement, guide |
| Languages | **Not documented.** Nothing on Spanish or other languages | All five pages |
| Retention | Zero data retention for eligible customers; regional processing in the US and Europe | Announcement, guide |
| Rate limits | Not documented for Decisions; the model page gives Luna's (5,000 requests a minute on the first tier) | Model page |
| Errors | Error shapes not documented on these pages | — |
| Guidance | Give each question a `name`; meaningful values, not ids; short, distinct descriptions; offer a fallback option such as `other`; set thresholds from labelled examples by the cost of each kind of mistake | Guide |

The facts in the brief (22 October, one answer from a fixed list with confidence, only Luna, output
free) are right. Two things were not in it: there is no documented support for languages, and the
model page lists Luna's output at USD 0.50 per million, which applies to its other APIs; the
Decisions pages say Decisions is input-only.

## What exists today

| Piece | Where | What it does | Fate |
| --- | --- | --- | --- |
| `CommandModel::classify` | `core/src/commands/stages.rs` | Stage 2's seam: a system and user text in, the answer's text out | Stays until slice 2; then stage 2 asks a `Chooser` instead (R-20) |
| `classifier_prompt`, `named` | `stages.rs` | Lists the rows and `dictation`; reads exactly one name from the text | Move into the words chooser (R-5), which every non-Decisions model uses |
| `ChatModel::classifier_for` | `providers/src/commands.rs`, `any.rs` | The classifier on the cleanup provider's warm host (spec 27, C-8) | Stays the default when a use has no model of its own (R-21) |
| `ChatHost` | `providers/src/chat.rs` | One pooled client per host, key-safe errors, warm-up | The Decisions client posts through it (R-7) |
| `ResponsesModel` | `providers/src/responses.rs` | OpenAI Responses, `store: false` | Untouched; Decisions is another endpoint on the same `openai` entry |
| Spec 560's `LanguageModel` (draft) | `core::llm` (to come) | One request type for text and tools | The words chooser is built on it once it lands (R-6) |
| `--commands` bench | `spikes/flowbench/src/commands.rs` | Stages 1 to 3 per stage 3 model | Unchanged |
| `--stage2` bench (this PR) | `spikes/flowbench/src/stage2.rs` | Stage 2 alone per classifier, Decisions included | Research code; the evidence for R-30 |

## Requirements

### The capability

- R-1. HyperMe shall have one trait for choice questions, `Chooser`, in `hyperme_core::choice`,
  separate from `LanguageModel`. It takes a `ChoiceQuestion` (instructions, the input, the options)
  and returns a `ChoiceAnswer` through `impl Future`, and offers `warm`. *Amends spec 560 R-1b: the
  output of `LanguageModel` stays text and tool calls; choices are their own trait, because
  Decisions is not a text API and answers with probabilities, not text.*
- R-2. A `ChoiceAnswer` shall be either **picked** (the index of one of the caller's options, the
  confidence when the provider gives one, and the token usage) or **invalid** (with a reason that
  holds no words: no single option named, a value not in the list, a refusal). Errors (network, key,
  status) are an `Error`, as everywhere else.
- R-3. The input shall always be data: wrapped in the caller's delimiters, defused as stage 2 does
  today, and never put in the instructions (SPEC.md section 4).
- R-4. A chooser shall never return a value that is not one of the caller's options.

### The implementations

- R-5. **In words** (every language-model provider): the chooser asks the model to reply with
  exactly one of the option values, lists them with their descriptions, and accepts an answer only
  when it holds exactly one value as a whole word (today's `named`). It returns no confidence.
- R-6. Until spec 560's slice 1b lands, the words chooser is built on today's `CommandModel::classify`
  (any protocol the classifier speaks); after it, on `LanguageModel`. Its request stays byte for byte
  today's stage 2 request (R-23).
- R-7. **Decisions** (a catalogue model marked `decisions = true`, today only OpenAI's
  `gpt-6-luna`): the chooser sends one `choice` question, named, with the options as
  `{value, description}`, the instructions, and the input as the string `input`, to
  `{endpoint}/decisions` through the provider's `ChatHost`, so it shares its connection and its key
  rules. It returns the answer's `choice` and `confidence`.
- R-8. When the Decisions answer is a refusal, or its `choice` is not one of the options, it shall
  be invalid (R-2).
- R-9. When a use names a model that is not marked `decisions = true`, the words chooser shall be
  used, even on the `openai` entry. The mark is per model in the catalogue, so a second Decisions
  model is a catalogue line.
- R-10. Structured output (a strict enum of the values, on OpenAI Responses, Anthropic and Groq)
  is not built now. It is the next implementation if a use needs choices on a provider without
  Decisions and the words chooser proves unreliable there; it fits behind the same trait.
- R-11. One chooser enum, `AnyChooser`, dispatches the implementations, as `AnyModel` does in spec
  560 (no trait objects).

### Confidence

- R-12. The confidence shall go to the trace with the use and the chosen value (never the input).
- R-13. No use shall act on the confidence (for example, send a low-confidence answer elsewhere)
  until the bench for that use shows that low confidence picks out its misses; that behaviour is
  then the owner's decision for that use, written into its spec.

### Config

- R-14. Each use shall be named once, in the one list of tasks of spec 560 R-22, as a choice task.
- R-15. A use's model shall be set in its own optional section, `[models.<use>]` (provider, model;
  no reasoning level unless the words chooser's model takes one). For stage 2 the use is `route`,
  so the section is `[models.route]`. *Replaces spec 560 R-44's `[models.classify]`.*
- R-16. When a use has no section, it shall use its documented default, not `[models.default]`. For
  `route` the default is the cleanup provider's model in words, as today (spec 27, C-8). A use
  added later names its default in its own spec.
- R-17. The config check shall refuse a `[models.<use>]` whose provider has no such model in the
  catalogue only when the model is marked `decisions`; any other model (from the key's list or
  typed) is accepted and asked in words. A provider with no key fails the use with "No <provider>
  key yet" (spec 560, R-27).
- R-18. When `route` is on another host than cleanup, key-down shall warm that host too, so the
  first command finds its connection open (spec 27, R-34; spec 560, R-44).

### Stage 2 on choices

- R-20. Stage 2 shall ask a `Chooser` with the rows the registry offers and `dictation` as options,
  each with its row description, and the command words as the input. The chosen row's tools go to
  stage 3, `dictation` pastes nothing and shows the "didn't understand" card, as today.
- R-21. When `[models.route]` is not set, stage 2 shall use the words chooser on the cleanup
  provider's warm host, and its request shall be today's request, byte for byte.
- R-22. When the chooser fails (network, key, status) or answers invalid, stage 2 shall do what it
  does today on a failed or unreadable classifier answer (spec 27: a failure is `Failed` at once;
  an unreadable answer is paste). Whether a failed Decisions request should instead ask the
  cleanup provider in words, inside the deadline, is Q-2.
- R-23. The command deadline (`commands.deadline_ms`) covers stage 2 on any chooser, as today.

### Privacy

- R-24. Nothing new shall leave the Mac. With `[models.route]` on OpenAI, the command words and
  the row list go to OpenAI instead of the cleanup provider, under the user's own key, only because
  the user chose it. No request sets a store, a conversation or a file.
- R-25. No error, log line or trace shall carry a key, the input or the instructions; the body of a
  401 or 403 is never read (spec 96, R-21).

### Budgets

- R-26. With `[models.route]` unset, release to card shall not change (the request is the same).
- R-27. Idle memory and CPU shall not change measurably; the pull request reports the binary size
  change.

### The decision to move stage 2

- R-30. Stage 2's shipped default and the owner's own copy shall move to Decisions only if the
  bench (`flowbench --stage2`) on the 55 cases shows it at least as accurate as today's Groq step
  (no more commands routed to dictation), no slower at the median by more than 50 ms, and the owner
  says yes (Q-1). Its numbers go to `docs/results/`. If it moves for the owner only, the shipped
  default stays on the cleanup provider, since new users have only a Groq key.

## Acceptance criteria

Tests run against local fake servers only: never a paid API, never a key (CLAUDE.md). Each test
cites its AC. AC-10 is a measurement the owner runs, not a test.

### Slice 1: the capability (one review)

- AC-1. The Decisions chooser sends one named `choice` question to the fake server's `/decisions`,
  with the options in order as `{value, description}`, the instructions, the input as a string and
  `gpt-6-luna`; it returns the index of the answer's `choice` and its confidence. (R-7)
- AC-2. A Decisions refusal, a `choice` outside the options and an unreadable body are invalid; a
  429, a 500 and a timeout are errors naming the provider and model; a 401 or 403 body is never
  read, and no error holds a key or the input. (R-2, R-4, R-8, R-25)
- AC-3. The words chooser accepts an answer that holds exactly one option value as a whole word, and
  answers invalid on none, two, or a value outside the list. (R-5, R-4)
- AC-4. A model not marked `decisions` on the `openai` entry gets the words chooser; one marked gets
  Decisions. (R-9)
- AC-5. The config check accepts `[models.route]` on `openai` `gpt-6-luna` and on any typed model;
  a provider with no key fails the use with "No <provider> key yet". (R-15, R-17)
- AC-6. A Decisions chooser and a Responses model on the same `openai` entry share one HTTP client.
  (R-7)

### Slice 2: stage 2 on choices (two reviews: the command path)

- AC-7. With `[models.route]` unset, stage 2's request to the fake cleanup server is byte for byte
  today's, and `tests/commands.rs` passes unchanged. (R-6, R-21, R-26)
- AC-8. With `[models.route]` on Decisions, the chosen row's tools reach stage 3; `dictation` gives
  the "didn't understand" card; an invalid answer and a failure behave as R-22 says. (R-20, R-22)
- AC-9. Key-down warms the Decisions host when `route` is on another host than cleanup; the trace
  of a routed command names the use, the provider, the model, the chosen value and the confidence,
  and not the words. (R-12, R-18)
- AC-10 (measurement, owner). `flowbench --stage2` with today's Groq step, Decisions and Luna asked
  in words: right answers (all, to stage 2, English and Spanish), commands routed to dictation, p50
  and p90, USD per 1,000, and right answers above each confidence level; numbers in
  `docs/results/`. (R-13, R-30)

## Prior art and reuse

### In this repository, first

- **Stage 2 itself** (`stages.rs`): `classifier_prompt` and `named` are the words chooser; they
  move behind the trait instead of being written again. The registry's `offered` rows are the
  options.
- **`ChatHost`** (`chat.rs`): pooled client per host, `Bearer` auth, no redirects for `x-api-key`,
  401 and 403 bodies never read, key-safe errors, warm-up. The Decisions client is one more request
  shape through it, the way `ResponsesModel` is.
- **Spec 560**: the catalogue's model flags (`tools`, `reasoning`), the one list of tasks (R-22),
  `[models.<task>]` sections and their check, the warm host for a use on another provider (R-44),
  and the enum dispatch (`AnyModel`). This spec adds a flag (`decisions`), a kind of task, and one
  enum (`AnyChooser`); it adds no second config shape.
- **`flowbench`** (`spikes/flowbench`): the command cases, the world (`World`), prices from the
  catalogue then `prices.json`, failure reasons, and the loopback test server. The `--stage2` mode
  reuses all of them and captures the app's stage 2 prompt from `Stages` instead of copying it.

### Libraries (checked 6 December 2026)

Spec 560 checked the Rust libraries for model APIs on the same day: no official Rust SDK from
OpenAI or Anthropic; `genai` (the best general library) has no Decisions support; `async-openai`
0.43 has a `decisions` module but is OpenAI-only and large for one request (spec 560, "Rust
libraries"). The Decisions request is one JSON body and one answer: our own client on `ChatHost` is
less code than any dependency. No new crate.

## Design notes

- **Why a trait of its own, not an output variant of `LanguageModel`.** Spec 560 R-1b left room for
  "one of these choices" as an output of the text request. Decisions is a different endpoint with
  a different answer (probabilities, no text, no messages out), and choices may later come from
  something that is not a language model at all (a small local classifier). A `Chooser` keeps the
  callers free of how the answer is made; the words chooser is a thin adapter over the text model.
- **Why each use defaults to its own fallback, not `[models.default]`.** A choice is on the path of
  something the user is waiting for (stage 2 is between key release and the card). Sending it to
  the tasks' default model (possibly a thinking model) would make routing slower without anyone
  choosing it. Stage 2 stays on the warm cleanup host unless the user sets `[models.route]`.
- **One question per request.** Decisions allows 400; stage 2 needs one. Several questions in one
  request (for example "which row" and "is there a selection reference") are a later use's choice.
- **Why not threshold now.** OpenAI does not define its confidence, and the guide says to set
  thresholds from labelled examples. The bench reports right answers above each level so a
  threshold, if any, comes from our cases (R-13).

## Non-goals

- Structured output and score or predicate questions (R-10). The trait leaves room.
- A Settings row for `[models.route]`. It is set in `config.toml` until the models page of Settings
  is designed (spec 560, R-52).
- Changing the shipped default for stage 2 without the bench and the owner's yes (R-30).
- Batch, streaming, caching keys and images on Decisions.
- Any other use than stage 2 in this spec. Each later use names its options, its default and its
  bench in its own spec.

## Pre-mortem

"It is March 2027 and this failed. Why?"

1. *Spanish commands started landing as dictation after the switch.* Decisions documents no
   languages; the bench scores English and Spanish apart and R-30 refuses a switch with more
   commands routed to dictation.
2. *Commands got slower for the owner.* Decisions runs on OpenAI's host, not the warm Groq one. R-18
   warms it on key-down, and R-30 measures warm p50 and p90 against today.
3. *An OpenAI outage broke every command.* Stage 2 on Decisions fails like today's classifier
   (R-22); Q-2 asks whether to fall back to the cleanup provider in words.
4. *A use acted on a confidence that meant nothing.* R-13: no use acts on it without its own bench.
5. *Only one provider has Decisions, so features built on it broke for Groq-only users.* Every use
   works in words on any provider (R-5, R-16); Decisions is an option, never required.
6. *The capability grew a second config shape.* R-14 and R-15 put uses in spec 560's one list of
   tasks and its `[models.<use>]` sections.
7. *The words went into a log.* R-25 and AC-2, AC-9.

## Questions for the owner

Sent through the 0.2 coordinator, one decision each, in plain words.

- Q-1. **Switch the routing step.** (Asked with the bench's numbers, after his run.) The step that
  decides "command or dictation, and which kind" today asks Groq. Move it to OpenAI's Decisions on
  your copy if the bench shows it as accurate and no slower? New users keep Groq, since setup asks
  only for a Groq key.
- Q-2. **When OpenAI fails.** If the routing step is on Decisions and OpenAI does not answer, should
  HyperMe ask Groq the old way before giving up (a little slower on a bad day, but the command still
  works), or show the failure card as it does today? Recommended: ask Groq.

## Slices

| # | Slice | Proves | Size | Reviews | Depends on |
| --- | --- | --- | --- | --- | --- |
| 1 | `Chooser`, `ChoiceQuestion`, `ChoiceAnswer`, the words and Decisions choosers, `AnyChooser`, the `decisions` flag, `[models.<use>]` for choices | AC-1 to AC-6 | M | One | Spec 560 slice 1a (the `[models]` section and the task list) |
| 2 | Stage 2 on a chooser; `[models.route]`; the warm-up; the trace | AC-7 to AC-10 | M | Two (command path) | Slice 1; Q-1 for any change of default |

The bench spike (`flowbench --stage2`) comes before both, in this pull request, as research code
outside the app.
