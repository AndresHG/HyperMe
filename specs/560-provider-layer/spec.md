# Provider layer: every provider on its own API, reasoning per model, a default model for tasks

- **Status:** approved by the owner, 6 December 2026, in his own words in this spec's session: "I
  approve spec 560 with my answers". His answers to Q-1 to Q-7 are folded in below (Q-7 on
  7 December 2026, after the slice 1b run).
- **Issue:** [#560](https://github.com/AndresHG/HyperMe/issues/560). **Size:** L.
- **Owner of delivery:** the 0.2 coordinator. The 0.3 coordinator waits on slice 1 for mail
  drafts with reasoning on Claude (spec 381, slice 7).
- **Amends:** spec 96 (the catalogue, protocols, roles, efforts), spec 27 (R-21 and R-25: the
  Commands model and its fallback), spec 271 (R-14: the answers model), spec 381 (R-28: mail goes
  to the answers provider). Each amendment is named where it happens.

## Problem

HyperMe reaches language models through one client for OpenAI's chat completions API
(`ChatHost` and `ChatModel`, `crates/hyperme-providers/src/chat.rs` and `commands.rs`). Cleanup,
voice edits, Chat answers and mail drafts all go through it. Claude is reached through
Anthropic's OpenAI compatibility layer, which ignores reasoning effort and which Anthropic's docs
call "for testing", so a Claude model can never think before it drafts a reply. PR 548 added
native clients for Anthropic's Messages API and OpenAI's Responses API, but for voice commands
only, and as two more catalogue entries ("Anthropic, with thinking" and "OpenAI, with
reasoning") beside the compatible ones. The owner: "Why do we have anthropic and anthropic with
thinking as two different options. That doesn't make any sense" (6 December 2026).

Every task also has its own copy of provider, model and effort (`[commands]`, `[answers]`), and
mail drafts share Chat's. The owner wants one default for tasks, with a few overrides, and a
settings page that does not get crowded.

## Goal

One provider layer in which:

1. every provider is called through its own native API: Anthropic Messages, OpenAI Responses,
   and the OpenAI-compatible chat API for Groq and the other compatible hosts; another protocol
   is one more client behind the same trait;
2. the reasoning level is its own setting next to the model, offered only where the model takes
   it, and sent the way that provider's API expects;
3. each provider has one entry;
4. Speech and Cleanup stay as they are; every other task uses one default model with a reasoning
   level, and a task may override it;
5. provider-specific features have room, first OpenAI's Decisions API for a fast, cheap choice
   among fixed answers. Its own spec, in a separate thread, builds it (Q-5); this one only keeps
   room for it.

The owner, relayed on 6 December 2026: "OpenAI and Claude first, but we also have Groq for a lot
of things and we will have more providers… open source… different reasoning efforts… call the
APIs properly."

## Words used here

- **Provider entry**: one `[providers.<id>]` block of the catalogue (`default-providers.toml`) or
  of the user's `config.toml`. It names one protocol, one endpoint and one key.
- **Protocol**: the wire API a client speaks: `openai-chat`, `openai-responses`,
  `anthropic-messages` (and, for speech, `speechmatics-rt` and `openai-realtime`, untouched).
- **Role**: what the catalogue's `roles` field and `Protocol::roles` say an entry can do:
  `speech`, `cleanup`, and, new here, `tasks` (which replaces `commands`).
- **The layer**: the `LanguageModel` trait and its request type in `hyperme-core`, and one client
  per protocol in `hyperme-providers`.
- **Reasoning level**: how much the model thinks before it answers, in one set of words for every
  provider (R-10, Q-2).
- **Task**: a job that asks a language model something: commands (stage 3, the tool call that
  fills a command's fields), chat (Chat, the quick sheet's ask box, spoken questions), email
  (mail drafts and summaries of mail; Q-4). Speech and cleanup are not tasks.
- **Default model**: the provider, model and reasoning level every task uses unless overridden.
- **Override**: a task's own provider, model and reasoning level.

## What exists today

| Piece | Where | What it does | Fate |
| --- | --- | --- | --- |
| `ChatHost` | `providers/src/chat.rs` | One reqwest client per host; auth headers (Bearer, or `x-api-key` with `anthropic-version`); no redirects for Anthropic; key-safe errors; `GET /models` warm-up | Kept as the shared host, one per provider and endpoint (R-7) |
| `ChatModel` | `providers/src/commands.rs`, `answers.rs` | Chat completions: classify, call one tool, stream an answer with tools | Becomes the `openai-chat` client |
| `ResponsesModel` | `providers/src/responses.rs` | Responses: classify, call one tool, `store: false`, `reasoning.effort` | Becomes the `openai-responses` client, grown to stream and to carry a tool loop |
| `MessagesModel` | `providers/src/messages.rs` | Messages: classify, call one tool, adaptive thinking with `output_config.effort`, `disabled`, `between_tools` | Becomes the `anthropic-messages` client, grown the same way |
| `ChatCleanup` | `providers/src/cleanup.rs` | Streams cleanup and voice edits over chat completions; prompts; dictionary line | Unchanged until slice 3; then its prompts stay and its transport is the layer |
| `FieldsModel`, `AnyCleanup` | `commands.rs`, `any.rs` | Enum dispatch per protocol (spec 96, D-8) | Replaced by one `AnyModel` enum |
| `CleanupProvider`, `TextEditor`, `CommandModel`, `AnswerModel` | `core/src/traits.rs`, `commands/stages.rs`, `chat.rs` | The engine's seams; every fake implements them | **Kept** (D-2): each is implemented once, over `LanguageModel` |
| The Chat tool loop | `core/src/chat.rs` (about lines 211 to 326) | Rebuilds the messages each round from `Message::ToolCall` and `Message::ToolResult` | Gains an opaque reasoning message (R-14) |
| `Meter`, `TokenUsage` | `commands.rs` | Tokens per answer, for the bench | Moves into the layer: every client reports usage |
| `SseLines` | `cleanup.rs` | Server-sent event lines | Shared by every streaming client |
| `Role`, `Protocol::roles`, the role check | `core/src/config/providers.rs`, `validate.rs` | Responses and Messages may do Commands only; `[answers]` is checked as Cleanup | Changed (R-17, R-18) |
| `Protocol::efforts`, the effort check | `providers.rs`, `validate.rs` | Which efforts a model takes; refuses others, for Commands only (#547) | Extended to every task (R-13) |
| `model_menu` | `providers/src/models.rs` | Lists a key's models only on `openai-chat` | Lists them for `openai-responses` too (R-53) |
| `[commands]`, `[answers]` | `core/src/config/sections.rs` | Provider, model, endpoint, effort and deadline per task | Provider, model, endpoint and effort move to `[models]`; the rest stays |
| Keychain accounts | `key_from` in the catalogue | One key per provider: `anthropic`, `openai`, `groq` | **Unchanged** |

## Requirements

### The layer

- R-1. HyperMe shall have one trait for language models, `LanguageModel`, in
  `hyperme_core::llm`, taking one request type. A request carries the system text, the messages,
  the tools offered with the tool choice, the output wanted, the reasoning level, a cap on output
  tokens, and whether to stream.
- R-1a. The messages shall be user text, assistant text, tool calls, tool results, and an opaque
  reasoning item (R-14).
- R-1b. The output wanted shall be an enum. This spec builds one variant, text; the Decisions spec may add
  "one of these choices" (R-40). JSON-schema output is not built until something calls it.
- R-1c. The answer shall reach the caller through a callback (`&mut (dyn FnMut(Event) + Send)`),
  as `CleanupProvider::clean` does today, so the fallback wrapper's "before the first piece" rule
  stays as it is. The events are: a text piece, a tool call with parsed arguments, an opaque
  reasoning item, usage (input and output tokens, thinking counted as output), and the end with
  its reason.
- R-1d. When a provider reports an error after the answer has started (Anthropic's `error` event,
  Responses' `response.failed` or `response.incomplete`, a chat completions `error` chunk), the
  client shall end the request with an error that names the provider and the model. What the
  caller keeps of the text already received is what it keeps today on a chat completions error
  chunk (`answers.rs`).
- R-2. The trait shall offer `warm` (open the connection ahead of time) and `check` (Settings'
  Test: the key and the model together).
- R-3. HyperMe shall have one client per protocol in `hyperme-providers`, `openai-chat`,
  `openai-responses` and `anthropic-messages`, dispatched through one enum, `AnyModel`, as spec
  96 D-8 does (the traits return `impl Future`, so no trait objects).
- R-4. When a new protocol is added, only its client module, its `AnyModel` variant, its
  `Protocol` variant and its catalogue entries shall change; the tasks, the engine and their tests
  shall not.
- R-5. HyperMe shall call Anthropic's models only through the Messages API, and OpenAI's own
  models only through the Responses API, with two named exceptions: cleanup and voice edits on
  these providers until slice 3 (R-35), and OpenAI's Decisions API if its own spec builds it (Q-5).
  *Amends spec 96: the catalogue's `anthropic` entry stops using the compatibility layer.*
- R-6. When HyperMe needs a model name, endpoint, price or reasoning level, it shall read it from
  the catalogue or `config.toml`, never from code (CLAUDE.md).
- R-7. HyperMe shall build one HTTP client per provider and endpoint, with no redirects, and set
  each protocol's auth header per request, so that every client for that provider and endpoint
  shares the connection cleanup warms on key-down (spec 27, R-34), whatever protocol it speaks.
  *Built in slice 3, with cleanup, so slices 1b and 2 do not touch the client cleanup warms. Until
  then, a task on cleanup's provider and endpoint over `openai-chat` keeps sharing cleanup's host
  as today (`ChatModel::on`), and a task on a native protocol gets its own host, as PR 548's
  clients do.*
- R-8. No error message, log line or trace shall carry a key; the body of a 401 or 403 shall never
  be read (spec 96, R-21; `ChatHost::failure` today).
- R-9. When a request carries a reasoning level or a feature the chosen catalogue model does not
  list, the client shall fail before sending, with an error naming the provider, the model and
  what is missing. It shall never drop the field without saying so.

### Reasoning

- R-10. Each catalogue model shall list the reasoning levels it takes, fastest first, in the
  shared words `off`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`. These are the words
  Anthropic's and OpenAI's APIs use today; `off` stands for every provider's way of not thinking
  (OpenAI's `none`, Anthropic's `disabled` or `between_tools`). A model with no list takes none.
  A model that cannot stop thinking (Claude Opus 5.5) does not list `off`.
- R-11. When a task's model is on `anthropic-messages`, the client shall send a level as
  `thinking: {type: "adaptive"}` with `output_config.effort: <level>`, and `off` as
  `thinking: {type: "disabled"}`, or as the model's `reasoning_off` (Sonnet 5.5: `between_tools`).
- R-11a. When a task's model is on `openai-responses`, the client shall send a level as
  `reasoning: {effort: <level>}`, and `off` as `reasoning: {effort: "none"}` when the model's
  `reasoning_off` is `none`, else with no `reasoning` field.
- R-11b. When a task's model is on `openai-chat`, the client shall send a level as
  `reasoning_effort: <level>`, and `off` with no `reasoning_effort` field, or as the model's
  `reasoning_off` value.
- R-11c. When a task has no `reasoning` set, the client shall send no reasoning field at all, so
  the provider's own default applies. (This keeps today's `off` on a model, such as Groq's
  gpt-oss, that has no way of not thinking: R-32.)
- R-12. When the chosen model is not in the catalogue (one from the key's list, or typed), HyperMe
  shall accept any shared word and send it the protocol's usual way, as the chat protocol does
  today.
- R-13. The config check shall refuse, for each task, a reasoning level that the chosen catalogue
  model does not list, naming the section, the model and the levels it takes. *Extends #547's
  check, which covers Commands only.* Cleanup's check is unchanged until slice 3.
- R-14. HyperMe shall never show, store or log a model's thinking; its tokens are counted in
  usage. When a tool loop needs the thinking passed back (Anthropic's thinking blocks with their
  signature; OpenAI's encrypted reasoning, asked for with `include: ["reasoning.encrypted_content"]`
  since requests send `store: false`), the client shall emit it as an opaque reasoning event, the
  loop shall put it back in the next request as an opaque reasoning message, and the type shall
  implement neither `Serialize` nor a `Debug` that prints its content, so the thread store, the
  trace and the log cannot hold it.
- R-14a. When the `anthropic-messages` client sends a tool loop, it shall group consecutive tool
  calls into one assistant turn (after the reasoning item) and the matching tool results into the
  next user turn, as the Messages API requires.
- R-15. When a level makes a provider refuse a forced tool (Anthropic with thinking on), the client
  shall send `auto` and treat an answer without the required call as invalid, asked again once,
  as `MessagesModel` does today (spec 27, R-10).
- R-16. The `anthropic-messages` client shall send `anthropic-version: 2026-10-21`, the version
  Anthropic's docs use today, and no `temperature`, `top_p` or `top_k`, which that version
  refuses. *Today's clients send `2023-06-01`.*
- R-17. When commands' reasoning makes stage 3 slower, the commands deadline
  (`commands.deadline_ms`, 4,000 ms by default) shall still apply, with today's failure card.

### Roles

- R-18. The catalogue's roles shall be `speech`, `cleanup` and `tasks`. A file that says
  `commands` shall be read as `tasks`. `Protocol::roles` shall give `openai-chat` cleanup and
  tasks; `openai-responses` and `anthropic-messages` tasks, and cleanup through R-35 until slice
  3, then natively.
- R-19. The config check shall check every task's model as `tasks`, not as `cleanup` (today
  `[answers]` is checked as cleanup), and the commands task's model shall also be marked
  `tools = true` when it is a catalogue model, as today.

### Tasks, the default model and overrides

- R-20. When `config.toml` has `[models.default]`, every task shall use its `provider`, `model`,
  `reasoning` and optional `endpoint`, unless the task has an override. When it has none, the
  default file's `[models.default]` applies.
- R-21. When a task has an override (`[models.commands]`, `[models.chat]`, `[models.email]`)
  naming `provider` and `model`, the task shall use it. An empty or missing override uses the
  default whole.
- R-21a. The config check shall refuse an override with a provider and no model, or a model and no
  provider, naming the section.
- R-21b. When an override sets no `reasoning`, the task shall send no reasoning field, so the
  provider decides (as R-11c, and as the owner's answer to Q-2 says: "leaving the level unset
  lets the provider decide"). *Amended in slice 1a (6 December 2026): the approved text had the
  override take the default's level, which both code reviews showed would change the request of
  a migrated `off` on a model that cannot stop thinking (Groq's gpt-oss, Luna on OpenRouter).*
- R-21c. An override shall never take the default's `endpoint`: it uses its own provider's
  endpoint from the catalogue unless it sets one.
- R-22. When a task is added, it shall be named once, in one list in `hyperme_core::config` (its
  key and the words Settings shows), which the config check, the resolver and the future Settings
  page read.
- R-23. The tasks shall use their model as follows. *Amends spec 27 R-25, spec 271 R-14 and spec
  381 R-28: "the answers provider" becomes the chat or the email model.*

  | Task | Requests | Fallback | Deadline |
  | --- | --- | --- | --- |
  | commands | Stage 3, the tool call that fills a command's fields | The cleanup fallback, as today (spec 27, R-21), built on whichever protocol it speaks (R-24a) | `commands.deadline_ms` |
  | chat | Chat, the quick sheet's ask box, spoken questions that go to answers, Regenerate and Switch model | None, as today | `answers.deadline_ms` |
  | email | Mail drafts and summaries of mail (Q-4) | None: mail never goes to a fallback (spec 381, R-28) | The one mail drafts use today (spec 381) |

- R-24. Speech and Cleanup shall keep their sections, settings, keys, fallbacks and wire requests
  exactly as they are until slice 3, and their sections and settings after it. Voice edits stay on
  the cleanup provider (spec 151). Stage 2, the classifier, stays on the cleanup provider and its
  warm host (spec 27, C-8).
- R-24a. When the cleanup fallback is on any language-model protocol, commands shall build their
  fallback on that protocol. *Today `chat_model` builds `openai-chat` only, so a fallback on
  `anthropic` or `openai` would be skipped without a word once those entries are native.*
- R-25. The deadlines and the rest of `[commands]` (keywords, day rows, tools turned off) shall
  stay where they are.
- R-26. When the user picks Switch model in Chat, HyperMe shall offer the models of the task's
  provider (chat, or email for a mail summary: Q-4); the new model keeps the current
  level if it lists it, else takes its first listed level.
- R-27. When a task's provider has no key, the task shall fail with "No <provider> key yet", as
  Commands does today. It shall not use the default model instead.

### One entry per provider, and the migration

- R-30. The catalogue shall have one entry per provider for language models: `groq`
  (`openai-chat`), `openai` (`openai-responses`), `anthropic` (`anthropic-messages`),
  `openrouter`, `gemini` and `local` (`openai-chat`). The `openai-responses` and
  `anthropic-messages` entries of PR 548 shall be removed. Speech entries are untouched
  (`openai-speech` keeps sharing the OpenAI key).
- R-31. Each merged entry shall list every model the two old entries listed, with the newer entry's
  prices and levels (checked 5 December 2026) in the shared words.
- R-32. When HyperMe starts and `config.toml` names `anthropic-messages` or `openai-responses`, or
  has `provider`, `model` or `reasoning_effort` under `[commands]` or `[answers]`, it shall migrate
  the file once, comparing **resolved** values (the file's, else the default file's):
  - `anthropic-messages` becomes `anthropic`; `openai-responses` becomes `openai`;
  - when `[answers]` sets a provider or model, its provider, model, endpoint and effort become
    `[models.default]`; when it sets none, no `[models.default]` is written and the default file's
    applies, as it does today;
  - when the resolved `[commands]` provider, model, endpoint or effort differs from the resolved
    answers ones, they become `[models.commands]`; else none is written;
  - an effort becomes the shared word only where the wire request stays the same: `none` on a
    model whose `reasoning_off` is `none` and `between-tools` on Sonnet 5.5 become `off`; `off` on
    a model that has no `off` becomes no `reasoning` key (R-11c); every other word is kept;
  - `[cleanup]` and its fallback are not touched (R-24);
  - the old keys are left in the file commented out, under a line saying where they went, so an
    older build ignores nothing silently and the user can see the change.

  Each task shall send the same provider, model and reasoning on the wire before and after, except
  where the protocol itself changes (Claude from the compatibility layer to Messages; OpenAI from
  chat completions to Responses), where the level means the same.
- R-32a. The owner's file today: `[commands]` on `anthropic-messages`, `claude-haiku-5-5`,
  `reasoning_effort = "off"`, and no `[answers]` section. After the migration: no
  `[models.default]` (the default file's Groq `openai/gpt-oss-20b` at `low` keeps applying), and
  `[models.commands]` with `anthropic`, `claude-haiku-5-5`, `off`. After his answer to Q-6 ("Light
  thinking"), the 0.2 coordinator reports setting his `reasoning_effort` to `low` on 6 December
  2026 (a backup beside the file), which gives `[models.commands]` with `low`. Both shapes are
  tested. His chat and email stay on the default (Groq) after the migration; which model he
  wants for them is Q-7, asked when slice 1b lands, so he can try Claude there first. His answer
  (7 December 2026, about 18:45 CET, by button in the General Coordinator's session, after the slice
  1b test-copy run): "Claude for both". So with the install that carries slice 1b, the 0.2
  coordinator sets `[models.chat]` and `[models.email]` in his file to `anthropic`,
  `claude-haiku-5-5`, `low`, as Settings would save them, with a backup beside the file. Before
  that install his file is not touched. Email drafts on Claude were not tried in that run (the
  test copy had no Google sign-in); they are checked against a local fake before the install, and
  on his copy after it.
- R-33. The migration shall edit `config.toml` as text, the way Settings saves (`config/edit.rs`),
  so comments and order stay; keep the old file beside it as `config.toml.before-models`; and write
  one line to the log naming the keys it moved.
- R-33a. When the file has `[models]` and none of the old keys, the migration shall not run.
- R-33b. When the file has both `[models]` and old keys, `[models]` shall win, and the old keys
  shall be reported as unknown, as other unknown keys are today.
- R-33c. When the file cannot be parsed, the migration shall not run, and the existing error for a
  bad file applies. When it cannot be written, HyperMe shall use the migrated values in memory for
  this run, log that it could not write, and try again at the next start.
- R-34. When the user's `config.toml` has its own entry named like a built-in one, it shall keep
  winning (spec 96, R-4), and the migration shall not rename references to the user's own entries.
  When a user's own `anthropic` entry says `openai-chat`, HyperMe shall use it, and log once that
  Claude goes through Anthropic's compatibility layer.
- R-35. Until slice 3, cleanup and voice edits on `openai` or `anthropic` shall keep posting to
  `{endpoint}/chat/completions`, with exactly today's request (both providers serve it at the same
  base URL as their native API). Slice 3 removes this requirement.

### Room for choosing among fixed answers (built by its own spec)

- R-40. The request's output (R-1b) shall stay an enum, so that "one of these choices" can be added
  as a variant without changing the other variants or their callers.
- R-41. The config check shall accept catalogue model flags it does not yet use, so a later
  `decisions = true` or `structured = true` needs no migration.

His answer to Q-5, as relayed: "Yes, test it but open it in a different thread and also tell the
coordinator and the general coordinator, as I want them to be aware of this and handle this
research. And so on properly and following the practices that we established, because I think
this is a very like a clean feature that will be later used in many other places. So I want this
to be done and built properly." OpenAI's Decisions API, structured output for choices, and whether
stage 2 moves to them are therefore a separate spec, by the build path. The first draft's design
(the Decisions endpoint for `gpt-6-luna`, structured output elsewhere, words as the last resort, a
bench before stage 2 moves, `[models.classify]` defaulting to the cleanup provider) is input for
that spec, not a decision here.

### Settings until the Settings page is designed

- R-50. Every menu of providers for a language model shall list each provider once.
- R-51. The Commands row of Settings shall edit `[models.commands]`. When it is set to the
  default's provider, model and level, HyperMe shall remove `[models.commands]` (a section clear
  in `config/edit.rs`, which today only comments out single keys).
- R-52. No new Settings rows in this spec. The default model and the chat and email overrides are
  set in `config.toml` until the Settings page is designed (non-goal).
- R-53. The model menu shall list a key's models for `openai-responses` entries too (OpenAI's
  `GET /models`), so OpenAI's own list does not disappear from the menu.
- R-54. Settings' Test of the Commands row shall test the commands task's resolved model.

### Privacy and traces

- R-60. Nothing new shall leave the Mac: each request sends what it sends today, to the provider
  the user chose for that task.
- R-61. Every Responses request shall send `store: false`. No request shall turn on a provider-side
  store, conversation state or file upload.
- R-62. The trace shall name the task, its provider, model and reasoning level, and token counts
  (the `answers_provider` and `answers_model` fields become `task_provider` and `task_model`, with
  `task` and `task_reasoning`). It never holds thinking (R-14).

### Budgets

- R-70. Key release to cleaned text shall stay under 800 ms at the median, and slice 3 shall be no
  more than 5% slower at the median than before on the same provider, model and clips.
- R-71. Release to card for a command shall be no slower at the median, within 50 ms, on the same
  model before and after slice 2.
- R-72. Idle memory and idle CPU shall not change measurably; each slice's pull request shall
  report the release binary's size change.

## Acceptance criteria

Tests run against local fake servers only: never a paid API, never a key (CLAUDE.md). Each test
cites its AC. AC-24 and AC-33 are measurements the owner runs on his Mac, not tests.

### Slice 1a: the migration and the catalogue (its own pull request, two reviews: it edits the owner's file)

- AC-1. The migration turns each of these files into the expected one, comments kept, old keys
  commented out, and a copy of the old file left: the owner's real shape (R-32a: commands on
  `anthropic-messages` Haiku `off`, no `[answers]`); the shipped default (no override written);
  commands on `openai-responses` `none`; Sonnet on `between-tools`; Groq gpt-oss with `off`
  (becomes no `reasoning` key); `[answers]` set and `[commands]` equal to it (no override). For
  each, every task and `[cleanup]` resolve to the same provider, model and wire reasoning before
  and after. (R-32, R-32a, R-33)
- AC-2. An already migrated file is left alone; a file with both shapes uses `[models]` and reports
  the old keys as unknown; an unparsable file is not touched; an unwritable file is migrated in
  memory and the log says so; a user's own entry named `anthropic-messages` keeps its references.
  (R-33a to R-33c, R-34)
- AC-3. The catalogue has one entry per language-model provider; every menu of providers lists each
  once; a file with `roles = ["commands"]` reads as `tasks`. (R-18, R-30, R-50)
- AC-4. The config check accepts `[models.default]` on `anthropic` and `openai`; refuses
  `[models.chat] reasoning = "high"` on a model that lists only `off` and `low`, naming the section,
  the model and its levels; refuses an override with a provider and no model; and accepts any
  shared word on a model not in the catalogue. (R-12, R-13, R-19, R-21a)
- AC-5. For every catalogue provider, the cleanup and voice-edit requests are byte for byte the same
  before and after slice 1, including on `openai` and `anthropic` through `/chat/completions`.
  (R-24, R-35)

### Slice 1b: the layer and the answers tasks

- AC-10. Messages client: a level sends `thinking` adaptive and `output_config.effort`; `off` sends
  `disabled`, or `between_tools` for a model whose entry says so; every request sends
  `anthropic-version: 2026-10-21` and no sampling field. (R-11, R-16)
- AC-11. Responses client: a level sends `reasoning.effort`; `off` sends `none` for a model whose
  `reasoning_off` is `none`, else no `reasoning`; every request sends `store: false`. (R-11a, R-61)
- AC-12. Chat completions client: a listed level sends `reasoning_effort`; `off` sends nothing or
  the model's `reasoning_off`; a task with no `reasoning` sends no field. (R-11b, R-11c)
- AC-13. Each client turns a recorded event stream into the same text pieces, the same tool call
  with parsed arguments and the same usage; thinking events add only to output tokens. (R-1c)
- AC-14. An error event after the first text piece, on each client, ends the request with an error
  naming the provider and the model. (R-1d)
- AC-15. A Chat answer with one tool round passes the thinking back in the second request on each
  native client (Anthropic thinking blocks with signature, in one assistant turn with the tool
  calls, and the results in one user turn; Responses encrypted reasoning with
  `include: ["reasoning.encrypted_content"]`), and none of it reaches the stored thread, the trace
  or the log. (R-14, R-14a, R-62)
- AC-16. With only `[models.default]` set, commands, chat and email resolve to it; with
  `[models.email]` set, email resolves to it; an override without `reasoning` sends no reasoning
  field; an override never takes the default's endpoint.
  (R-20, R-21, R-21b, R-21c)
- AC-17. Chat and mail drafts on `anthropic` go to the fake server's `/messages`; on `openai`, to
  `/responses`; never to `/chat/completions`. A mail draft whose email model fails gets no
  fallback request. A task whose provider has no key fails with "No <provider> key yet". (R-5,
  R-23, R-27)
- AC-18. Switch model to a model without the current level uses that model's first listed level.
  (R-26)
- AC-19. A request with a level the catalogue model does not list fails before it is sent, naming
  the provider, the model and the level. No error message from any client shows a key, for 401,
  403, 404 and 500 answers from each fake server. (R-8, R-9)
- AC-20. `AnyCleanup`, `ChatCleanup` and the HTTP client cleanup warms on key-down are unchanged
  by this slice (the diff does not touch them), and a chat task on cleanup's provider and endpoint
  over `openai-chat` still shares cleanup's host. (R-7, R-24)
- AC-20a. Each client's `check` against a fake server succeeds with a good key and a known model,
  and fails naming the provider for a 401 and naming the model for an unknown model. (R-2)
- AC-20b. The model menu of `openai`, an `openai-responses` entry, lists the fake server's
  `GET /models` after the catalogue's models; without a key it lists the catalogue's alone. (R-53)
- AC-21. The trace of a Chat answer and of a mail draft names the task, provider, model and level.
  (R-62)

### Slice 2: commands on the layer (two reviews: command path)

- AC-22. Stage 3 on each protocol, over the layer, passes `tests/commands.rs` and
  `tests/reasoning_commands.rs` with the same behaviour; their expected version header and effort
  words are updated per R-16 and R-10. (R-3, R-15)
- AC-23. A cleanup fallback on `anthropic` builds a commands fallback on Messages. Setting the
  Commands row to the default's model removes `[models.commands]`; its Test uses the resolved
  model. (R-24a, R-51, R-54)
- AC-24 (measurement, owner). The command bench records release to card, accuracy and cases over
  the deadline for the shipped default and the owner's model before and after this slice, Groq
  included; numbers in `docs/results/`. (R-17, R-71; Q-3, Q-6)

### Slice 3: cleanup on the layer (two reviews: dictation path)

- AC-30. Cleanup and voice edits on each protocol, over the layer, pass the existing cleanup,
  fallback and edit tests; `[cleanup]`'s effort moves to the shared words with the same wire
  request, through the same migration rules. (R-24, R-32)
- AC-31. Nothing posts to `/chat/completions` on `openai` or `anthropic`. (R-35)
- AC-32. A Messages client and a cleanup client on the same provider and endpoint share one HTTP
  client, with no redirects; the cleanup client keeps the warm-up's connection. `AnyCleanup` gives
  way to the task wrapper of D-2. (R-7, D-2)
- AC-33 (measurement, owner). flowbench before and after, on the owner's Mac, same clips,
  provider and model: key release to cleaned text under 800 ms at the median and no more than 5%
  slower; idle memory, CPU and binary size before and after, in `docs/results/`. (R-70, R-72)

## Prior art and reuse

### In this repository, first

PR 548's clients already do the hard part for two of the three protocols. `MessagesModel`
(`messages.rs`) sends adaptive thinking with `output_config.effort`, `disabled` and
`between_tools`, and lets the model choose the tool when a forced one would skip thinking.
`ResponsesModel` (`responses.rs`) sends `reasoning.effort`, `store: false` and strict single
calls. `ChatHost` (`chat.rs`) holds the key safely: a sensitive header, no redirects for
`x-api-key`, 401 bodies never read, and one pooled client that the key-down warm-up opens.
`answers.rs` already parses a streamed tool loop on chat completions, and `SseLines`
(`cleanup.rs`) splits server-sent events. The layer generalises these: the two native clients
learn to stream and to carry a tool loop, and the three copies of each protocol (`ChatModel` for
commands, `ChatModel` for answers, `ChatCleanup`) become one client per protocol, under the task
traits the engine already has. No new code does what one of these already does.

### Rust libraries (checked 6 December 2026)

The owner asked: "Is there in Rust any framework like LangChain that supports this thing … a
common way to connect to almost any provider? … But for Anthropic and OpenAI I definitely want
their proper connections." There is no official Rust SDK from Anthropic or OpenAI (their SDK
lists, [Anthropic](https://platform.claude.com/docs/en/api/client-sdks) and
[OpenAI](https://developers.openai.com/api/docs/libraries), and both GitHub organisations).
Numbers come from the crates.io and GitHub APIs on 6 December 2026. "Crates" counts unique crates
with default features, including the reqwest, TLS and tokio stack (about 90 to 100 crates on its
own), so it compares the libraries with each other, not with HyperMe's own build.

| Crate | Licence | Latest | Upkeep | Kind | Native features | Crates | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [`genai`](https://crates.io/crates/genai) | MIT OR Apache-2.0 | 0.7.7, 3 Dec 2026 (0.8 alpha the same day) | 960 stars, 720k downloads, one main maintainer | Connection library | Anthropic adaptive thinking with `output_config.effort` and `.format`; an OpenAI Responses adapter; Groq, Gemini, Bedrock and more; an `extra_body` escape hatch. No Decisions API; pins `anthropic-version` 2023-06-01 | 144 | The best fit if we adopt one. Not now (below) |
| [`rig-core`](https://crates.io/crates/rig-core) | MIT | 0.47.2, 2 Dec 2026 | 9.4k stars, 5.1M downloads | **Agent framework**: agents, tool loops, vector stores, loaders, `serve` | Native per provider: Anthropic effort with per-model checks, OpenAI Responses, Groq Responses | 106 (153 with reqwest) | Excluded: CLAUDE.md allows no agent framework |
| [`llm`](https://crates.io/crates/llm) | MIT | 1.3.8, 19 Apr 2026 | 369 stars | Backends plus a CLI and terminal UI by default | Anthropic through `budget_tokens`, which the 5.5 models refuse | 372 | Excluded: broken for Claude 5.5; BSL-1.0 crates in its defaults |
| [`async-openai`](https://crates.io/crates/async-openai) | MIT | 0.43.0, 1 Nov 2026 | 2.0k stars, 11.9M downloads | OpenAI-only typed client | Responses, and a `decisions` module | 97 | Excluded: one provider, a large typed surface for the few calls we make |
| [`openai-api-rs`](https://crates.io/crates/openai-api-rs) | MIT | 10.0.2, 3 Oct 2026 | 485 stars | OpenAI-only | Partial | 132 | Excluded: one provider |
| `anthropic`, `misanthropic`, `async-anthropic`, `anthropic-ai-sdk`, `clust`, `anthropic-sdk` | MIT (or MIT OR Apache-2.0) | 2024 to Dec 2026 | 83 stars or fewer | Anthropic-only | None sends `output_config` or effort | 126 to 136 | Excluded: small, and miss what we need |
| `langchain-rust`, `swiftide` | MIT | Nov and Dec 2026 | 1.4k and 0.8k stars | Agent and retrieval frameworks | Not inspected | — | Excluded: agent frameworks |

With default features, `genai`, `rig-core` and `async-openai` bring `aws-lc-sys` (reqwest
0.13's default TLS, with OpenSSL-derived terms) and `webpki-roots` (CDLA-Permissive-2.0), neither
allowed by `deny.toml`; matching HyperMe's reqwest features (`native-tls`, no defaults) may avoid
them, which was not tested. No GPL code in any tree measured. Binary size and start-up time were
not measured for any library.

### Recommendation: keep our own clients

Of the owner's three options (one library for everything; one library for the long tail with our
own clients for Anthropic and OpenAI; our own clients), this spec recommends **our own clients,
for now**, and names when to revisit:

- The long tail already has a common way in: the OpenAI-compatible chat API. Groq, OpenRouter,
  Gemini's compatibility endpoint, Ollama, LM Studio and most new hosts speak it, so one client
  covers every provider in the catalogue that is not Anthropic or OpenAI.
- Our clients exist and are tested (PR 548, two clean-context reviews), and they already do what
  `genai` lacks: the Decisions API (its own spec), `between_tools`, the key-safety rules, and sharing the
  connection cleanup warms on key-down, which the 800 ms budget depends on.
- Each library adds about 40 to 50 crates beyond what HyperMe already builds, licences `deny.toml`
  would have to rule on, and a 0.x API that changes often, for three request shapes we already
  write.
- Provider changes land in our hands the same day: Anthropic's 2026-10-21 version and the 5.5
  models' refusal of `budget_tokens` both stranded libraries this autumn (`llm` still sends
  `budget_tokens`; `genai` and `rig-core` still pin 2023-06-01).

**Revisit** when the first provider HyperMe wants speaks none of the three protocols (Gemini's
native API, Bedrock, Vertex): then try `genai` behind the same `LanguageModel` trait, for that
provider only (option two), with its size, start-up time and licences measured in the pull request.

### Provider docs (checked 6 December 2026)

- Anthropic: [Messages](https://platform.claude.com/docs/en/api/messages);
  [versions](https://platform.claude.com/docs/en/api/versioning) (2026-10-21 removes the sampling
  fields); [effort](https://platform.claude.com/docs/en/build-with-claude/effort) (`low` to `max`;
  default `medium` on Haiku and Opus 5.5, `high` on Sonnet 5.5);
  [extended thinking](https://platform.claude.com/docs/en/build-with-claude/extended-thinking)
  (adaptive; `budget_tokens` refused on the 5.5 models; Opus 5.5 cannot turn thinking off; Sonnet
  5.5 uses `between_tools`; Haiku 5.5 takes `disabled`);
  [structured outputs](https://platform.claude.com/docs/en/build-with-claude/structured-outputs)
  (`output_config.format`, generally available);
  [tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools) (a forced
  tool is refused on Opus and Sonnet 5.5, skips thinking on Haiku 5.5); streaming events
  `message_start`, `content_block_*`, `message_delta`, `message_stop`, `error`, with
  `thinking_delta` and `signature_delta`;
  [OpenAI SDK compatibility](https://platform.claude.com/docs/en/cli-sdks-libraries/libraries/openai-sdk)
  (for testing, not production; ignores `reasoning_effort`; refuses adaptive thinking; no prompt
  caching).
- OpenAI: [Responses](https://developers.openai.com/api/reference/resources/responses/methods/create)
  (`reasoning.effort` `none` to `max`, by model; `text.format` strict JSON schema; `store` defaults
  to true; with `store: false` reasoning comes back encrypted); streaming events such as
  `response.output_text.delta`, `response.function_call_arguments.delta`, `response.completed`,
  `response.failed` (exact strings inferred from the SDK class names on that page: check when
  coding); [Decisions API](https://openai.com/index/decisions-api/) and its
  [reference](https://developers.openai.com/api/reference/resources/decisions/methods/create)
  (generally available 22 October 2026; `gpt-6-luna` only; `predicate`, `choice` with 2 to 255
  choices, and `score` questions; USD 0.10 per million input tokens and no output charge; OpenAI
  says up to ten times faster than Luna on Responses, not measured here; no streaming documented).
- Groq: [reasoning](https://console.groq.com/docs/reasoning) (gpt-oss: `low`, `medium`, `high`);
  [structured outputs](https://console.groq.com/docs/structured-outputs) (strict on gpt-oss; not
  with streaming or tools); [tool use](https://console.groq.com/docs/tool-use);
  [Responses API](https://console.groq.com/docs/responses-api) (beta, stateless, no `store`).
  Groq stays on chat completions: its Responses API is a beta and adds nothing cleanup or commands
  need.

## Config shape

What `config.toml` holds after this spec (comments as the default file would carry them):

```toml
# The model every task uses: commands, Chat and questions, email. Speech and cleanup have their
# own sections. A provider from the catalogue, one of its models, and how much it thinks.
[models.default]
provider = "groq"
model = "openai/gpt-oss-20b"
reasoning = "low"

# Optional: a task's own model. Leave a task out to use the default.
# [models.commands]
# provider = "anthropic"
# model = "claude-haiku-5-5"
# reasoning = "low"
# [models.chat]
# [models.email]
```

And a catalogue model:

```toml
[[providers.anthropic.models]]
id = "claude-sonnet-5-5"
tools = true
price_input_per_million_usd = 2.00
price_output_per_million_usd = 10.00
prices_checked = "2026-12-05"
reasoning = ["off", "low", "medium", "high", "xhigh", "max"]
# Sonnet 5.5 refuses thinking "disabled"; it turns thinking off this way.
reasoning_off = "between_tools"
```

The shipped default stays Groq's `openai/gpt-oss-20b` at `low` (Q-3: "Keep Groq for now"): it is
the one key onboarding asks for. A later bench with Groq in it informs any change.

## Non-goals

- The Settings page for models and tasks (R-52). The owner wants to look at how other apps lay it
  out first ("maybe we can try to copy some other player"). This spec only keeps the config shape
  ready for it.
- Speech providers and their protocols.
- An agent runtime or framework (CLAUDE.md). The tool loop stays the small in-process loop of Chat
  and commands.
- Prompt caching, batch requests, provider-side conversation state, files, images, and JSON-schema
  output for tasks. The request type leaves room for them; none is built here.
- Changing the shipped default model (Q-3), or anyone's configured models, through code.
- OpenAI's Decisions API and choices among fixed answers: specified separately, in their own
  thread (Q-5). Moving stage 2 to the Decisions API would send the words of each utterance that
  stage 2 sees to OpenAI; that spec asks the owner before it does.
- New providers beyond today's catalogue (Gemini's native API, Mistral and others). The trait
  leaves room; each is a later pull request.
- Deep runs through the user's Claude Code or Codex (0.4): they do not go through this layer.

## Pre-mortem

"It is March 2027 and this failed. Why?"

1. *The owner's Commands model silently changed after the update.* R-32 compares resolved values;
   AC-1 tests his real file (Haiku `off`, no `[answers]`) and checks the wire reasoning of every
   task and of cleanup before and after. A first draft of this spec had his file wrong; the critic
   caught it from the file itself.
2. *Cleanup got slower or changed what it sends before slice 3.* AC-5 holds cleanup's request byte
   for byte through slice 1; cleanup moves last, behind a measurement and two reviews (AC-33).
3. *A provider changed its thinking API again and requests started failing with 400s.* Levels and
   ways of turning thinking off live in the catalogue (R-10, R-11), and every client fails with a
   message naming the provider and model (R-9, R-1d), so the fix is a catalogue line, and the user
   sees what broke.
4. *Thinking leaked into a stored Chat thread or a log.* R-14: an opaque type with no `Serialize`;
   AC-15 checks the thread, the trace and the log.
5. *Claude's thinking pushed commands past their deadline.* R-17 keeps the deadline and its card;
   AC-24 counts cases over the deadline for each level before the default or the owner's level
   changes.
6. *An error halfway through an answer left Chat stuck or showed a provider's raw message.* R-1d
   and AC-14.
7. *A user with cleanup on Anthropic or OpenAI lost cleanup when the entry changed protocol.* R-18
   gives those protocols cleanup through R-35; AC-5.
8. *A library pulled in a different HTTP stack and doubled the binary or the idle memory.* The
   recommendation adds no crate; any later one must report size and memory (R-72).
9. *The migration ran twice, broke a hand-edited file, or an older build read a migrated file as
   Groq everywhere.* R-33 to R-33c, and the old keys stay as comments; AC-1 and AC-2.
10. *The config grew a model block per task anyway.* R-21 and R-22: overrides are optional and fall
    back to the default; a new task is one list entry.

## Decisions

- D-1. **Own clients, one per protocol, no library for the transport** (Q-1: "Keep our own"). Rejected for
  now: `genai` for everything or for the long tail (no provider needs it yet); `rig-core` and the
  other frameworks (CLAUDE.md); OpenAI-only and Anthropic-only crates. Revisit at the first
  provider none of the three protocols reaches.
- D-2. **One transport trait with one request type and enum dispatch, under the task traits that
  stay.** `CleanupProvider`, `TextEditor`, `CommandModel` and `AnswerModel` remain the engine's
  seams and its fakes' targets; each gets one implementation over `LanguageModel` (for example a
  `Cleaner<M>` that holds the prompts and the dictionary line), so `Fallback<Cleaner<AnyModel>>`
  leaves the engine unchanged. The classifier gets cleanup's warm host through an accessor on that
  wrapper, replacing today's `let AnyCleanup::Chat(..)`. The cleanup half of this (the wrapper
  and the end of `AnyCleanup`) lands in slice 3, so slices 1b and 2 stay off the dictation path.
  Rejected: a transport per task (today's
  three copies of each protocol); trait objects (spec 96 D-8).
- D-3. **One entry per provider; the protocol is a property of the entry.** Owner, 6 December 2026.
  Rejected: an entry per protocol (PR 548's shape).
- D-4. **One set of reasoning words, the providers' own, with `off` for every way of not thinking**
  (Q-2: "Yes, one menu"). Rejected: each provider's raw words in the menu (`none`, `between-tools`).
- D-5. **`[models.default]` plus optional overrides per task.** Owner, relayed 6 December 2026.
  Rejected: a full model block per task, which is today's `[commands]` and `[answers]`.
- D-6. **Stage 2 stays on the cleanup provider** in this spec; the Decisions spec may move it.
  It needs the connection warmed on key-down (spec 27, C-8).
- D-7. **Migration at launch, as a text edit, with a copy kept and the old keys commented out.**
  Rejected: migrating only in memory, which keeps the old names in the file and makes Settings
  write a mixed file.
- D-8. **A missing key fails the task; it does not fall back to the default** (R-27). This is what
  Commands does today, and a silent switch of model is the failure the owner minds most.
- D-9. **Cleanup's settings and wire request are frozen until slice 3**, including its effort words
  (R-24, R-35, AC-5). Answers the critic's blocker 2 and the architect's blocker 3.

### Answers to the architect pass

| # | Finding | Answer |
| --- | --- | --- |
| A1 | Thinking cannot be passed back through the core loop | R-14 (opaque reasoning event and message, no `Serialize`), R-14a (Anthropic turn grouping), `include` for Responses; AC-15 |
| A2 | Merged entries and `[models.default]` fail the role check | R-18 (roles `speech`, `cleanup`, `tasks`; native protocols get cleanup through R-35), R-19; AC-3, AC-4 |
| A3 | Effort migration can change cleanup's request; compare resolved values | R-32 (resolved values; words change only where the wire stays the same; cleanup untouched), D-9; AC-1, AC-5. `[cleanup] reasoning_effort` becomes `reasoning` only in slice 3 (AC-30) |
| A4 | The task traits must stay; the classifier's `AnyCleanup::Chat` destructure | D-2 |
| A5 | Commands fallback lost on native protocols | R-24a; AC-23 |
| A6 | Redirect policy blocks sharing a pool across protocols | R-7 (one client per provider and endpoint, no redirects, auth per request); AC-20, AC-32 |
| A7 | Switch model and levels; mail summaries | R-26; AC-18 |
| A8 | `chat_endpoint` not needed | Dropped: R-35 posts to `{endpoint}/chat/completions` |
| A9 | Interfaces not listed (model menu, Settings, traces, keychain) | "What exists today" table; R-51, R-53, R-54, R-62 |
| A10 | Choices, Decisions and `[models.classify]` are speculative | Out of this spec (Q-5: its own thread); R-1b and R-40 keep room |
| A11 | Downgrade, deadlines, endpoint inheritance | Old keys commented out (R-32); deadlines in R-23; R-21c |
| A12 | Callback, not a channel | R-1c |
| — | Land the migration as its own pull request with two reviews | Slice 1a |

### Answers to the critic pass

| # | Finding | Answer |
| --- | --- | --- |
| C1 | The owner's file is Haiku `off` with no `[answers]` | R-32 and R-32a corrected; AC-1 uses his real shape; Q-6 asks whether he wants `low`, as the bench suggests |
| C2 | Slice 1 changes cleanup | D-9, R-24, R-35; AC-5 (byte-identical); roles defined in R-18 |
| C3 | AC on reasoning tests cannot pass "unchanged" | AC-22 reworded; the version AC moved to slice 1b (AC-10) |
| C4 | Missing failure modes | R-1d (error mid-stream), R-27 (no key), R-34 (user's own entry), R-33b and R-33c (migration edges); AC-2, AC-14, AC-17 |
| C5 | Overrides ambiguous | R-21b, R-21c, R-26; AC-16, AC-18 |
| C6 | Questions not in plain words; Q-2 hides choices | Questions rewritten; Q-2 says what "Off" merges and that Extra high and Max appear where a model has them |
| C7 | R-5 contradicts R-35 and R-41 | Exceptions named in R-5 |
| C8 | Stage 2 changes need two reviews | Out of this spec; the Decisions spec decides |
| C9 | Choices on every protocol before Q-5 | Out of this spec (Q-5) |
| C10 | EARS form | Requirements split and rephrased (R-1a to R-1d, R-11a to R-11c, R-21a to R-21c, R-33a to R-33c) |
| C11 | Requirements without an AC | AC-2, AC-4, AC-18, AC-19, AC-21 added; R-6 and R-22 are checked in review |
| C12 | Owner-run measurements are not tests | AC-24 and AC-33 labelled as measurements |
| C13 | Pre-mortem not honest | Items 1, 2 and 7 corrected; items 5 and 6 added |
| C14 | "Probably avoids" licences | Kept out of Q-1 |

## Questions for the owner, and his answers

Sent through the 0.2 coordinator, one decision each, in plain words. His answers, as the
coordinator relayed them on 6 December 2026:

| Q | His answer | Where it lands |
| --- | --- | --- |
| Q-1 | "Keep our own" | D-1 |
| Q-2 | "Yes, one menu" | R-10, D-4 |
| Q-3 | "Keep Groq for now" | Config shape |
| Q-4 | "Email model" | R-23, R-26 |
| Q-5 | Test it, in a separate thread, built properly (quoted under R-41) | R-40, R-41; non-goals |
| Q-6 | "Light thinking" (low); the coordinator set his copy | R-32a |
| Q-7 | "Claude for both": Chat and email on Haiku 5.5, light thinking (7 December 2026) | R-32a |

The questions as asked:

- Q-1. **Outside code library.** There is no official Rust package from Anthropic or OpenAI. The
  best general package would add a large amount of outside code and still could not use OpenAI's
  Decisions feature, while HyperMe's own code already talks to Claude, OpenAI and Groq through each
  one's proper API. Keep our own code, and look at that package again only when we add a provider
  that none of the three ways can reach? Recommended: yes.
- Q-2. **Thinking levels in the menu.** Next to each model, show one menu with the same words for
  every provider: Off, Low, Medium, High, plus Minimal, Extra high or Max only where that model has
  them. "Off" would mean "don't think" everywhere (OpenAI calls it "none", Claude "disabled"); when
  a model cannot stop thinking, it has no Off, and leaving the level unset lets the provider
  decide. Recommended: yes.
- Q-3. **What new users get.** The bench of 5 December found Claude Haiku 5.5 at low thinking among
  the most accurate and cheapest for voice commands, but Groq was not in that run. Keep Groq as the
  default for every task for new users (it is the only key setup asks for) until a run with Groq in
  it, and then you decide? Recommended: yes.
- Q-4. **Summaries of mail.** When you ask for a summary of an email thread, should it use the email
  model (like drafts, because it reads your mail) or the chat model (because it shows in Chat)?
  Recommended: the email model, so everything that reads your mail goes to one place, never to a
  backup provider.
- Q-5. **"Decisions".** OpenAI launched a Decisions feature on 22 October 2026: it picks one of a
  fixed set of answers with a confidence score, only on GPT-6 Luna, and charges nothing for output.
  Is that what you meant? If yes, should we test it for deciding whether you gave a command or
  dictated text, and which kind of command, and switch if it is faster or more accurate than
  today's Groq step? It would need your OpenAI key. Recommended: yes, test it.
- Q-6. **Your own voice-command model.** Your copy uses Claude Haiku 5.5 with thinking off for
  voice commands. In the bench, Haiku with low thinking got 54 of 55 right against 52 with it off,
  at about 180 ms more at the median (1,479 against 1,301 ms) and USD 0.23 against 0.20 per 1,000
  commands. Switch your copy to low? Recommended: yes (one run of 55 cases; a direction, not a
  verdict).
- Q-7. **Your own Chat and email model** (asked when slice 1b lands). After the update your Chat
  and email use the default, Groq, as today. Do you want Claude (which model, and how much
  thinking) for Chat, for email drafts, or for both?

## Slices

| # | Slice | Proves | Size | Reviews |
| --- | --- | --- | --- | --- |
| 1a | The merged catalogue, roles, the `[models]` section and the migration; cleanup frozen | AC-1 to AC-5 | M | Two (it edits the owner's file) |
| 1b | The layer, three clients, the opaque reasoning loop, and the chat and email tasks on it; cleanup and its host untouched | AC-10 to AC-21 | L | One (off the dictation path: AC-20) |
| 2 | Commands on the layer; the Commands row edits the override; the bench rerun | AC-22 to AC-24 | M | Two (the command path counts as dictation-path code) |
| 3 | Cleanup and voice edits on the layer; the shared host (R-7); `[cleanup]` effort words; the measurement | AC-30 to AC-33 | M | Two (dictation path) |

Slice 1a and 1b may be built in parallel; 1b merges after 1a. Slice 1b unblocks spec 381's mail
drafts with reasoning on Claude.
