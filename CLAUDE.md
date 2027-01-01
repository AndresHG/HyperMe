# HyperMe

HyperMe is a lightweight, open-source personal assistant for your daily work on the desktop. One
always-on-top overlay that takes voice in and gets work done ("voice to done"): dictation, quick
commands ("create a ticket for this in GitHub"), short answers, a daily task list, email drafts
and meeting notes. Mac first; Linux and Windows later.

This is a personal agent for daily work, not a coding assistant. It never does coding work
itself; a later version may hand a task to Claude Code ([docs/PRD.md](docs/PRD.md)).

## Names

- The program is **HyperMe**. Folder, repository and package names are lowercase: `hyperme`.
- The assistant is addressed as **"Hyper"** ("Hyper, create a ticket for this in GitHub").
  Use that in UI copy, examples and any future wake word.
- Always write the full name HyperMe in public text; plain "Hyper" is used by many other apps.

## Principles

What the owner has asked for since the first day, more than once. They apply to every task, and
the gates check them.

1. **Understand, then research, then decide.** Start from how the thing is used. Do it well, not on
   the surface.
2. **Choose with evidence.** A model, provider, prompt, algorithm, library or architecture is chosen
   by [docs/HOW_WE_DECIDE.md](docs/HOW_WE_DECIDE.md): real alternatives, a baseline, a rule written
   before the run, a check for bias, the whole table. Never the first idea, never three numbers.
3. **Reuse before building.** Our code first, then a state-of-the-art, well-kept library, our own
   only with a strong reason. Modular, never duplicated.
4. **Light and fast is the product.** Say what a change costs in memory, CPU and time, and measure it.
5. **The smallest thing that works.** Plain code before a model where it is as good; no big
   machinery for a small need.
6. **What reaches the owner is already tested**, by a machine, as he would use it.
7. **Finish what is open.** New ideas go to the list, in order.
8. **If he has to say it twice, the system failed.** Fix what should have held it
   ([docs/COORDINATOR.md](docs/COORDINATOR.md), "When he says something twice").

## Read first

- The theme file of the area you work in, in `docs/themes/`, and the spec your issue names; update
  the theme file in your pull request
- `docs/HOW_WE_DECIDE.md` before choosing between options
- `docs/COORDINATOR.md` if you coordinate or start threads: the role, the routine, the brief
- `docs/DESIGN.md` before any UI work; a test holds every page to its tokens
- `docs/VISION.md`, `docs/PRD.md` (the source of truth for scope), `docs/SPEC.md` and
  `docs/RELEASES.md` for what HyperMe is, where it goes and what each version brings
- `CONTRIBUTING.md` and `specs/README.md`: how a change is sized, specified and tested
- [docs/README.md](docs/README.md): the index of the other documents, plans, specs and research notes

## Current phase

0.4.0 is the last release (31 December 2026), and 0.5 is in hand. What is in hand, what each version brought and what
comes next are in `docs/RELEASES.md`; the coordinator keeps it true. The owner's feedback list was
started by him on 17 December 2026 and goes out in the 0.3.x versions.

A week of daily use in a gate is an important check, but development does not stop to wait for it
(owner, 27 November 2026). Otherwise, do not start a phase before the gate of the previous one has
passed. When a gate passes, record the evidence in `docs/results/`.

## Decisions already made

- Rust core inside Tauri 2, with a thin web UI. The overlay is an NSPanel on macOS.
- Cloud speech and language-model APIs first. No local models for dictation in version 1;
  meetings on device (below) are the decided exception.
- Every provider sits behind a trait. Model names live in config, never in code.
- Connectors go through MCP (one client, `rmcp`). No integration code per service.
- No agent framework runtime (OpenClaw, Hermes and similar). A small in-process
  tool-calling loop is enough.
- SQLite for storage. Secrets in the OS keychain, never in files, logs or commits.
- Dependencies must be MIT, Apache-2.0 or BSD. Never copy GPL code (VoiceInk,
  FluidVoice): read it for ideas only.
- MPL-2.0 is allowed only for the Tauri dependencies named in `deny.toml` (`option-ext`,
  `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`), unmodified; Zlib (`foldhash`) and
  ISC (`libloading`) likewise for those crates only (owner, 26 November 2026). MIT-0 likewise for
  `borrow-or-share` only, which the JSON-schema validator `jsonschema` brings in (owner,
  29 November 2026).
- Anything that creates, sends or posts outside the app shows a preview and waits for
  confirmation. Email is draft-only.
- Success means an open-source project other people install and use. What sets it apart
  is speed and lightness, with the full feature set (owner, 24 November 2026).
- The first gate is Wispr Flow performance, shown by a command-line tool on the owner's
  own utterances. No overlay is needed for it.
- Dictation is in Spanish and English, one language per dictation, detected
  automatically. Mixed-language sentences are not a requirement.
- Privacy boundary: audio, transcript, dictionary, app name and the text before the
  cursor may leave the machine, under the user's own keys. Window text or a screenshot
  only behind a visible switch that is off by default. Never password fields. No
  telemetry. Audio stays on the Mac: dictation history (audio and text) is on by default,
  kept 30 days or unlimited, under a size limit the user sets, so a dropped connection never
  loses a dictation (owner, 26 November 2026; this replaces "no audio kept on disk").
  The text the user selects may go to their own cleanup provider when they ask Hyper to edit it
  (owner, 27 November 2026, spec 151). Calendar and mail content from a connected account may go to the user's own language-model
  provider, only when a briefing, summary, triage, question or a reply draft the user asks for needs it (owner, 26 November 2026; reply drafts added by the owner, 2 December 2026, spec 381).
  The text of a meeting the user chose to transcribe, other people's words included, may go to the user's own cleanup and notes
  providers, only when cleanup for meetings is in the cloud or they press Make notes; its sound never leaves the Mac (owner, 24 December 2026, spec 1293).
  When the user asks Hyper for something no command does, what Hyper reads for it from anything connected (calendar, mail, to-dos,
  tickets, knowledge base) may go to the model set for the agent, for that request and its follow-ups only. A web
  search holds only its query, and never comes from a request that read any of it, or from its follow-ups. In a whole request, at most three words of what
  was read in one connected service may be searched for in another, shown as it happens; never copied passages, addresses, phone
  numbers or keys, and never in a connector the user added themselves (owner, 24 December 2026, spec 922; 0.5, off by default).
  When the user turns on learning from Chat, the questions of a chat that names somebody or something Hyper knows may go to the
  provider they chose for learning, with what Hyper knows about them and about the user, except what is marked private
  (owner, 28 December 2026, spec 12).
- The versions are dictation (0.1), voice commands and the to-do list (0.2), email (0.3), meetings
  (0.4), agents (0.5) and the personal knowledge base (0.6), all before 1.0 (owner, 27 November, 21
  and 22 December 2026). The core of the knowledge base opens 0.5 (owner, 28 December 2026). The
  knowledge base holds memory ("Hyper, remember …"), facts, people, companies and contexts in a
  folder of Markdown files on the user's Mac. Facts arrive without approval from meetings HyperMe
  transcribed (behind a switch), what the user tells Hyper, Chat and agent sessions; work mail and
  calendar go through an accept card; a new person or company, or a merge, waits for a yes (owner,
  22 December 2026, `docs/VISION.md` V-8, V-9; this replaces "memory after 1.0" and "nothing learned
  without approval"). See `docs/RELEASES.md` and `docs/PRD.md` section 7.5.
- 0.5 is agents (owner, 21 December 2026, by button), before 1.0, which now means 0.1 to 0.6 stable
  (owner, 22 December 2026): Hyper's own agent ("Hyper, do something" when no fixed command fits, on
  the small in-process loop above, no framework). Full delegation of a task, coding work included,
  to the user's own Claude Code or Codex moved out of 0.5 on 30 December and was numbered 0.5.2 on
  31 December 2026 (owner). Its gate is to be specified. See `docs/RELEASES.md`.
- Deep runs (owner, 2 December 2026; 0.4): a heavy task (a reply draft, a call summary, a Chat
  question) may be handed, when the user starts it, to the user's own Claude Code or Codex on their
  own login, in a project they chose. The material of that one task and the user's words may go to
  the agent; the agent may use every folder and tool of its own setup to look things up, read-only,
  and search and fetch the web (each search and page shown as it happens): no shell, secret files
  refused, and every write it asks for is refused and shown as refused. The result comes back to the
  task's own card and leaves the app only after Enter. No background, scheduled or batch runs. 0.4
  does the reply draft only; call summaries and Chat questions come later (owner, 30 December 2026).
  See `docs/research/2026-12-02-deep-drafts.md`.
- This project's own tickets live in GitHub Projects.
- After dictation comes smart routing and actions; the first tracker connector is GitHub,
  not Linear (owner, 25 November 2026). See `docs/ROADMAP.md`.
- Licence: MIT OR Apache-2.0, dual, at the user's option (owner, 25 November 2026).
- No Apple Developer account for now: macOS releases ship unsigned (the local identity, not
  notarised), as VFS does, and Developer ID is decided later. Linux and Windows matter more than
  notarisation (owner, 27 November 2026). See `docs/RELEASING.md`.
- This repository is the one that goes public. It was recreated on 26 November 2026 with its
  history rewritten so that internal project names never appear; the private original is the
  archive (owner, 26 November 2026). See `docs/LAUNCH.md`.
- `docs/ROADMAP.md` is the adopted plan; it replaces the old phase table in `docs/SPEC.md`
  (owner, 25 November 2026).
- Code-of-conduct reports go through GitHub private reporting, like security reports; no
  personal email in the repository (owner, 25 November 2026).
- Public positioning leads with the personal assistant ("Tu asistente personal para el trabajo: lo
  dices y está hecho"), with learning told right below as what comes (owner, 24 December 2026, V-15).
  Proposed, not his yet: open source among the first things said. The name HyperMe stays for the
  public launch (owner, 25 November 2026). See `docs/PITCH.md`.
- Notes and contexts (owner, 27 November 2026): when a call is detected HyperMe asks "Transcribe?"
  every time and never records without a yes; tags are two-level contexts (Customers > Amazon),
  each a file in the memory folder; facts and to-dos link to meetings only through contexts. See
  `docs/ROADMAP.md`, "Notes, memory and contexts".
- People, companies and the graph (owner, 29 November 2026; in 0.6 with memory since 22 December 2026, its core in 0.5 since 28): three kinds
  of thing (person, organisation, context), each a file in the memory folder with a stable id;
  groups are labels, not folders (amends the line above); a spoken name links on a clear match
  and asks on a tie; no person or company is created or merged without a yes (facts about them may arrive by themselves, V-9); no Contacts access
  at first. See `docs/research/2026-11-29-entities-and-graph.md`, section 9.1.
- Paid accounts (owner, 27 November 2026): no sign-in replaces the speech key. "Continue with
  ChatGPT" is the only plan sign-in; there is no Claude sign-in, so Claude subscribers use an
  Anthropic key, paid by their plan's monthly API credits on Max, Ultra and Team. Launching a Claude
  Code or Codex task by voice uses their own command line on the user's login, never an embedded
  interface; deep runs bring a read-only result back in 0.4 (below), and full delegation, coding
  hand-offs included, moved out of 0.5 on 30 December and was numbered 0.5.2 on 31 December 2026
  (owner). See `docs/research/2026-11-27-paid-accounts-and-agent-sessions.md`.
- HyperMe stays standalone (owner, 27 November 2026): it is the one that learns and grows
  (facts, notes, memory, contexts), and other tools may read that memory through its MCP server.
  It never indexes or searches the user's files or answers questions over them, and has no
  chat-app sources. A separate app with an MCP server is reached as an ordinary connector, never
  through shared code.
- Meetings run on device first: Apple's on-device recognizer for the live transcript, and a
  cleanup setting of cloud (Groq, default), local model, or off (owner, 26 November 2026). See
  `docs/ROADMAP.md`, "Meetings on device". Dictation stays on cloud speech.

## Budgets (targets to design against)

| Measure | Target |
| --- | --- |
| Idle memory | under 100 MB |
| Idle CPU | near 0% |
| Key-down to recording | under 50 ms |
| Key release to cleaned text | under 800 ms |

## Open decisions: ask the owner, do not assume

The single list is `docs/PRD.md` section 12. The interview of 26 November 2026 settled the
earlier ones here: Google first for mail and calendar, actions wait for Enter, daily tasks and
email before meetings, first users are people in tech companies (no group first since 22 December 2026), and the
research checks are dropped.

## How the work is organised

One coordinator session and no layers (owner, 8 December 2026). 0.2.0 and 0.3.0 were finished by
their own coordinators; this shape applies from 0.3.1 on.

- **The coordinator** is the only session that asks the owner, installs or touches his running
  copy, and hands out the screen. It writes no product code. Its role, its routine and the brief
  each thread gets are in `docs/COORDINATOR.md`, read again after every context summary.
- **Threads** are short: one issue, one writer per area of code, its own worktree, ended when
  its pull request merges. At most three to five write at once.
- **Themes are files**, not sessions: `docs/themes/<theme>.md`.
- **Gates** are fresh passes at fixed points of the build path, each defined in
  `.claude/agents/`: `architect`, `critic`, `design`, `verifier`. These are the project's own,
  not a plugin's agent of the same name.
- **Questions for the owner** are cards in one queue (`docs/DECISION_QUEUE.md`): blocking, or
  default and veto. Where the build path says to ask the owner, a thread opens a card and goes
  on with the rest; the coordinator asks him.
- **A version** has its list frozen on day one; what is not done is cut or moved. No dates on
  a version or its items (owner, 9 December 2026; this replaces "two weeks").
- **What reaches the owner is already tested** (owner, 9 December 2026): nothing is given to
  him to try unless a machine ran that same step first and it passed. Each bug he finds in a
  sitting is counted in `docs/results/sittings-ledger.md` and gets a check.

## The build path

Every new piece of code follows these steps, in this order (owner, 6 December 2026). The size of
the change (S, M or L, `CONTRIBUTING.md`) sets how heavy each step is; a step is never skipped
without saying so in the pull request.

1. **Understand it.** Say what the feature or fix is and why, in the issue.
2. **Ask the owner about behaviour.** Any choice about what the user sees or what HyperMe does is
   his; ask in plain words before building. Run a longer interview only when the behaviour is
   still unclear after that, never as a ritual.
3. **Look before building.** Search this repository for code that does the job or comes close,
   and generalise it so both places share it. Then look for a well-kept, widely used library.
   This can happen before or after the spec, but before code. Say what was found in the issue
   (S, M) or in the spec's "Prior art and reuse" section (L). When there is a choice to make,
   `docs/HOW_WE_DECIDE.md` says how much evidence it needs, whatever the size of the change.
4. **Write it down.** S: the expected behaviour and a repro. M: `AC-n` in the issue. L: a spec,
   approved before production code.
5. **Review the design (L; any M that adds a module, changes an interface, or changes what data
   goes to or comes from an outside service; and a full choice, `docs/HOW_WE_DECIDE.md`, at any
   size).** An architect
   pass and a critic pass on the spec and design, each in a clean context, before the spec is
   approved. Their findings are answered in the spec. For a full choice with no spec, the architect
   reads the plan before the run and the critic the finished note before the owner sees it. For a change to the data flow alone, the
   architect's pass is a short one on that flow.
6. **Test first, and only tests that earn their place.** Each test proves one behaviour or one
   logic change and cites its `AC-n`. No test written to raise a count, to restate the code, or to
   cover the same behaviour twice.
7. **Review the result in a clean context.** After the code is written and the tests pass, a
   reviewer that did not write it checks that the change does what was agreed, misses nothing
   and overlaps nothing that exists. The review is told what the costly failure would be and
   answers MERGE or FIX FIRST with file and line. Anything that takes keyboard or mouse input
   from other apps, or touches the live dictation path, gets two independent reviews. A change
   the user sees also gets the design pass, on screenshots a machine made. Merge only after the
   fixes are pushed and every check is green.
8. **Verify before it is called done** (owner, 8 December 2026). A verifier that did not write
   the change runs its tests or the built app against each `AC-n` and answers passed, failed or
   "needs a person", with evidence. No hands-on step reaches the owner unless the verifier ran
   it first and wrote the step from what it ran.

The passes of steps 5, 7 and 8 are defined in `.claude/agents/` (`architect`, `critic`, `design`,
`verifier`); call them by name, in a fresh context, and give each what its file asks for. If
your session does not offer the project's gate by that name, start a general agent, tell it to
read the gate's file and follow it, and say in the pull request that you did.

| Step | S | M | L |
| --- | --- | --- | --- |
| Owner's answer on behaviour | if any behaviour changes | yes | yes |
| Reuse and library check | one line in the issue | in the issue | in the spec |
| Written down as | repro and expected behaviour | `AC-n` in the issue | spec, approved |
| Evidence for a choice (`docs/HOW_WE_DECIDE.md`) | by its weight | by its weight | by its weight |
| Architect and critic on the design | only for a full choice | when it adds a module, changes an interface, changes what data goes to or comes from an outside service, or makes a full choice | yes |
| Clean-context review after the code | one | one | one, or two for input and dictation code |
| Design pass on screenshots | if the user sees the change | if the user sees the change | if the user sees the change |
| Verifier against each `AC-n` | its test passes; a full pass before any step goes to the owner | yes | yes, each slice |

**A machine check of the running app** (owner, 13 December 2026, #976; spec 975, section 9). Every
change that alters what the user sees or what HyperMe does brings, in its pull request, a check
that runs the app itself, for each line that fits: an E2E test (`scripts/rig-e2e-lib.sh`,
`e2e.yml`) when a page, a command, a setting, a typed or scripted ask, a scripted dictation, a
connector or a model's answer reaches it, citing the item's `AC-n` and asserting the words on
screen and what the stand-ins received (if `e2e.yml` filters the Google block by paths, the item's
files are under that filter or the filter is widened; spec 975, section 8); a live check (`scripts/rig-live.sh`, nightly) for a native window, the bubble, a drag, a
menu, focus, a paste or real key events, not done until one scheduled night is green; an approved
image (`pages-look.yml`) for how a page looks, with the design pass on the machine's images; unit tests only for logic with nothing new on
screen. And without exception:

1. A tool limit is never a reason. If the rig cannot reach the behaviour, the thread builds the
   missing rig piece first. Only the owner, on the item's own decision card, may accept the item
   without it, and then its hands-on step reads "not automated yet, #<issue>" (never a P-code).
   The thread never decides that.
2. Only spec 671's P1 to P7 skip a machine (`specs/671-test-rig/spec.md`, section 6), and the step
   names its code.
3. A fault the owner found gets the check that would have found it, failing first, in the fix's
   pull request; its row in `docs/results/sittings-ledger.md` names that check.
4. The item's hands-on step is tagged `[run: e2e::<test>]` or `[run: live::<check>]`.
5. A Google, Linear or GitHub behaviour checked against the stand-in is also covered by the live
   connector check (`examples/test_account.rs check` in `crates/hyperme-providers`, by hand until
   `live-connectors.yml`, #881) when the change alters what is sent to the service: a new tool, new
   arguments, a new scope.

## Spec first, test first

- Size every change S, M or L before coding (`CONTRIBUTING.md`). L gets
  `specs/<issue>-<slug>/spec.md` with `AC-n` criteria, approved before production code; M keeps
  its `AC-n` in the issue; S starts from a failing test.
- Write the failing test before the code. Each test cites the `AC-n` it proves; a bug fix starts
  with a test that reproduces it.
- Tests never call a paid API or need a key: use local fakes and test servers.
- CI (`.github/workflows/`) runs fmt, clippy, tests, a full-history secret scan and the licence
  and advisory policy in `deny.toml`. A red check is fixed, never skipped or allowlisted to pass.
- Never merge a pull request while any check on its head is red, CI or local. Merge only when `CI
  gate` itself is `pass`: a check that was skipped or did not run is not a pass (owner, 31 December
  2026). Wait for every check, or fix the red one first. PR 268 merged with its Linux check red and
  broke master's Linux build. GitHub does not enforce this, so a lapse in CI billing cannot block
  merges (owner, 28 November 2026).
- Keep platform code behind a trait or a `cfg(target_os)` module, so Linux and Windows can follow
  macOS without touching the core.

## Working rules

- Check external API shapes against the provider's current docs before coding against
  them. Speech and model names changed more than once in 2026.
- API keys come from environment variables or the keychain. Never print, log or commit them.
- Our own tests, benchmarks and tools use OpenRouter only for open-weight models (Mistral, Qwen,
  DeepSeek, GLM, Gemma, gpt-oss and similar). Claude always runs on Anthropic's own API or in a
  Claude session, with no exception. OpenAI's closed models run on OpenAI's own API; through
  OpenRouter only when the owner has said yes for that one run. Google's closed models run on
  Google's own API. A model whose own key is missing is left out of the run, never moved to
  OpenRouter. What a user picks in Settings is not restricted (owner, 24 December 2026).
  Our tools refuse any OpenRouter model not listed by exact id in
  `crates/hyperme-core/src/own_runs.rs`; add one only after checking that its weights are public.
- Measure before optimising. Write numbers to `docs/results/` with date, machine and
  network.
- Reuse before building (owner, 3 December 2026). Before writing new code, look in this
  repository first: if a module already does the job, use it, and if one comes close, generalise
  it so both places share it. Never duplicate code. Then look for a state-of-the-art library:
  well known, maintained and widely used, not a small one-person project. Write our own only
  when there is a strong reason, and say why in the pull request; when the reason is that the
  library misses a budget, bring him the numbers first. Keep code modular and follow the language's best practice.
- Keep dependencies few: no weak or needless crates, but never a reason to rewrite what a strong
  library already does. Say why each new crate is needed in the commit message.
- When borrowing code, record the source repository, commit and licence in `NOTICE.md`.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and tests pass before every commit.
- Changed files end in a pull request into `master` with its `## Lessons` filled in: never
  a commit on `master`, never left uncommitted. An uncommitted plan was missing for the
  session that needed it, and a clean-context check found six errors (PR 1).
- Rename an auto-created `claude/*` branch before the first push. GitHub cannot re-point
  a pull request's head.
- A claim about the field or a competitor in `docs/` names its source or says it is
  unverified. The first analysis took its own field list as checked and its headline was
  wrong (PR 1).
- Small commits with clear messages. Open a GitHub issue for anything deferred.
- The owner uses the installed HyperMe.app on the same Mac where sessions build and test. Never
  quit it by name (`osascript -e 'quit app "HyperMe"'`, `killall hyperme`, `pkill -f hyperme`):
  that quits the owner's copy too. Stop only the process you started, by its pid. A copy run from
  `target/` or a temporary folder is a test copy: it keeps `~/Library/Application Support/HyperMe
  Dev` and opens no window unless asked (`HYPERME_WALKTHROUGH`, `HYPERME_OPEN_HOME`,
  `HYPERME_OPEN_SETTINGS`). Those windows show on the owner's screen, so open them only when a
  check needs them, and never replace or reinstall `~/Applications/HyperMe.app` unless the owner
  asked. On 28 November 2026 about 30 test copies and several quits by name looked to the owner like
  HyperMe opening and closing windows at random.
- Build output fills the owner's disk: each worktree's `target/` grows to 5 to 20 GB, and on
  29 November 2026 there were 338 GB of them. Build with `CARGO_INCREMENTAL=0`. When your pull
  request merges, remove your worktree (`git worktree remove <path>`), which takes its `target/`
  with it. `scripts/clean-builds.sh` runs daily and enforces the rest (`docs/CLEANUP.md`); run it
  by hand with `--apply` when the disk is low.
- Work data from the owner's employer is out of scope until the owner says otherwise.
- The repository is meant to be public. Never commit audio, transcripts, meeting notes, personal
  or family details, or anything naming the owner's employer, clients or other projects.
  `docs/results/` holds numbers only.
