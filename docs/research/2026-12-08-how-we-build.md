# How we build: a stronger structure for agents, checks and releases

Research of 8 December 2026, asked by the owner the night 0.2 became ready for his daily use. His
words: 0.2 felt like "an endless version"; he is concerned about "the back and forth", "the manual
testing" and how long builds take; and he plans "a new structure of orchestrators" with roles such
as an architect, a critic, a design and brand role, a general coordinator, coordinators that hold
the context of the big themes, and threads per topic. He asked for research on the state of the
art and on what to bring in so that development is "stronger, more accurate and faster".

**Adopted by the owner on 8 December 2026.** His words on the seven decisions of
[section 8](#8-decisions-for-the-owner): "the seven recommendations sound good to me, let's
implement that in parallel so whenever 0.2 and 0.3 are released, we can start moving forward with
the new schema and design". His answers are recorded there. The sections below are kept as
written, as the proposal he read.

How it was made: five research passes on 8 December 2026 (agent structures, testing a Mac app
without a person, build and CI speed, release rhythm and decisions, and our own numbers from
GitHub), the hand-over notes of the 0.2, 0.3 and style coordinators, and what the general
coordinator saw. An independent pass then re-opened the eighteen sources the conclusions lean on
most; its result is in [section 9](#9-what-is-checked-and-what-is-not).

## Verdict in short

- **0.2 was not slow at writing code. It was slow at finishing.** In eleven days 254 pull requests
  merged, half of them within an hour of being opened. What made it feel endless was everything
  around the code: scope that kept arriving, decisions and approvals that travelled through two
  layers of sessions, checks only the owner could do on the one Mac he also works on, and waits
  for the slowest automatic check.
- **Fewer layers, not more roles.** The evidence is consistent: every hand-off between agents
  loses context, and standing "persona" roles add no measurable accuracy. What does help is an
  independent reviewer with a fresh context, called at a fixed gate, with written criteria, and
  best of all one that runs the app.
- **So keep the owner's roles, but as gates, not as sessions that talk all day.** Architect,
  critic, design and a new verifier become short, fresh passes at fixed points of the build path,
  each defined in a file in the repository. One coordinator talks to the owner. The context of
  each big theme lives in a file, so any session can pick a theme up and none has to be kept alive.
- **The biggest win is a test rig, so that a machine has run a check before the owner is asked.**
  Three investments would replace most of the hands-on checks of 0.2: a replay microphone with
  recorded clips, a nightly live job on a clean Mac in GitHub's cloud, and end-to-end tests that
  drive the real app.
- **One queue of decisions for the owner, asked in batches, with defaults.** Reversible choices
  are decided, written down and open to his veto; only the irreversible or sensitive ones block.
- **A version gets a fixed length and a frozen list on day one.** New asks, including what a
  hands-on session turns up, go to an inbox and are placed only between versions.
- **Five changes to builds and checks** would cut most of the waiting: a docs-only fast path, a
  lighter debug profile, a shared compile cache across worktrees, a faster test runner with the
  Mac job split, and, if the owner agrees to the cost, a larger Mac runner.

## 1. What happened in 0.2

### 1.1 Our own numbers

From GitHub, 28 November to 8 December 2026 (UTC), read-only. Docs-only against code is from a
sample of 60 pull requests; job timings are from a sample of 40 runs.

| Measure | Value |
| --- | --- |
| Pull requests merged | 254, between 3 and 51 a day |
| Time from opening to merge | median 0.96 h, 90th percentile 7.9 h; 51% within one hour |
| Size of a code pull request (sample of 51) | median 578 changed lines and 10 files; 90th percentile 2,179 lines |
| One full run of the checks | median 9.6 min, 90th percentile 19.3 min, longest 63 min |
| Slowest job | the Rust job on macOS in 32 of 40 sampled runs (median 6.3 min, 90th percentile 15.2 min) |
| Runs cancelled | 226 of 815 (28%), mostly, it seems, replaced by a newer push |
| Commits whose checks had to be run again | 40 of 813 |
| Issues opened in the period | 148, of which 108 after 1 December |
| Issues opened after 1 December that are in 0.2 today | 29 (another 16 in 0.2.1) |

What the numbers do not show: time in queue for a runner, how long the owner's answers took, and
which issues were moved out of 0.2 (GitHub keeps no milestone history).

Two things stand out. First, the machine side is fast: a typical change is merged in an hour. A
new structure should protect that, not add steps to it. Second, scope kept arriving: more than two
thirds of the period's issues were opened after 1 December, and 29 of those went straight into the
version that was supposed to be closing.

### 1.2 What slowed us, with examples

From the three coordinators' hand-over notes and the general coordinator's own view of the last
sitting (7 to 8 December).

1. **Decisions and approvals travelled through layers.** A question went from a worker to its
   coordinator, to the general coordinator, to the owner, and back. The question about which
   microphone he used took four messages and a button. Messages crossed at least five times in one
   evening, so answers arrived after the decision they were about. Approvals to install or to
   close his running copy could not be relayed at all, rightly, so he was sent to type one line in
   another session three times in one night.
2. **Hands-on checks were written from memory, not from the build.** Three steps given to him in
   one sitting were wrong: a step that contradicted the spec (Esc in the ask box), a step in the
   wrong place (a mail summary typed where only a command works), and a step for a feature that
   had been moved to the next version (resizing the panel). Each cost him a try and a round trip.
3. **Real problems were found only by him using the app.** The first words of a dictation are cut
   when the microphone is a Bluetooth headset ([#645](https://github.com/AndresHG/hyperme/issues/645)):
   the numbers were already in the local traces (key-down to recording over 150 ms in 24 of 40
   dictations on 7 December, against 2 of 54 on 29 November), but nothing was watching them. A
   spec and the code disagreed about which mail is kept on the Mac, found when a summary failed in
   his hands.
4. **One screen.** Every test copy appears on the Mac he works on, one at a time, in a queue. The
   native bubble has no test that renders it off screen, so each look check needed his screen; one
   round needed a twelve-minute slot and two password dialogs.
5. **Waiting for checks.** A docs-only pull request took 14 to 46 minutes to go green. Two
   unreliable tests turned two pull requests red in one night, and each rerun cost 20 to 40
   minutes. On one pull request the checks never started and needed an empty commit. GitHub
   cancelled Mac jobs for lack of capacity. A cold release build takes 10 to 13 minutes, and each
   worktree keeps 4 to 20 GB of build output.
6. **Scope moved while the version was open.** The provider layer (three pieces of work) joined
   0.2 on 7 December, and each sitting added items to the open version.
7. **Rules lived in sessions.** How to install, how to run a test copy, the look rules of the
   panel beside Hyper: none of it was in a file, so it was relayed, and long-lived sessions
   re-derived their own rules after each context reset.
8. **Design mistakes were found after the build, not before it.** Two mail changes of size M
   passed their tests and were stopped only by the review afterwards: the first sent words the
   model had invented to the Gmail search, and the second read only the first page of the inbox.
   Neither had a design pass, because an M gets one only when it adds a module or changes an
   interface. Each cost a second build and a second round of checks.

## 2. What the field says

Each line names its source. "Measured" means the source reports a measurement; otherwise it is the
source's argument or experience.

### 2.1 Structure of agents

- **Splitting by role loses context; split by context instead.** Anthropic (January 2026) calls
  the role chain a "telephone game" and reports an experiment where role agents spent more on
  coordination than on work. [Source](https://claude.com/resources/articles/building-multi-agent-systems-when-and-how-to-use-them)
- **One writer, many advisers.** Cognition (April 2026): parallel writers make hidden decisions
  that conflict; one agent writes while others review or inform. Measured there: the reviewer
  finds about two bugs per pull request. [Source](https://cognition.com/blog/multi-agents-working)
- **Coordination has a measured cost.** A study of agent systems (December 2025) found results
  from 80.8% better than one agent on a task that splits cleanly to 70% worse on planning that
  must be done in order. So more agents help only where the work is truly parallel.
  [Source](https://arxiv.org/abs/2512.08296)
- **Where multi-agent systems fail.** The MAST study of about 1,600 runs names fourteen ways;
  summed by group, about 44% of failures come from the system's design, 32% from agents
  misunderstanding each other and 24% from weak verification.
  [Source](https://arxiv.org/html/2503.13657v3)
- **Personas add nothing measurable.** Giving a model an expert persona did not reliably raise
  accuracy (Wharton, December 2025; an earlier study of 162 roles found the same).
  [Source](https://arxiv.org/abs/2512.05858), [source](https://arxiv.org/pdf/2311.10054)
- **A separate evaluator that runs the app is the strongest lever.** Anthropic (March 2026):
  agents rate their own work too highly; an evaluator that clicks through the running app against
  pass marks agreed before coding fixed that, at a real cost in time and money.
  [Source](https://anthropic.com/engineering/harness-design-long-running-apps)
- **State in files, sessions disposable.** Anthropic (November 2025): a progress file, a list of
  features where an agent may only flip "passes", one feature per session. OpenAI (February 2026):
  the repository as the single source of truth, a short instruction file used as a map, plans and
  decision logs checked in; their bottleneck became human attention for checking.
  [Source](https://anthropic.com/engineering/effective-harnesses-for-long-running-agents),
  [source](https://openai.com/index/harness-engineering/)
- **Real setups by one person are flat and small**: three to five sessions in worktrees, one
  shared rules file, the agent checking its own work in a browser. Claude Code's own guidance for
  agent teams says three to five teammates, each owning separate files, and not for work that
  must be done in order. [Source](https://simonwillison.net/2025/Oct/5/parallel-coding-agents/),
  [source](https://code.claude.com/docs/en/agent-teams)

### 2.2 Checking a Mac app without a person

- **Driving the real app.** Tauri's own driver still does not support macOS. The route Tauri's
  documentation gives for macOS is WebdriverIO's Tauri service with a WebDriver server embedded in
  a debug build. It reaches the web pages only, not the native panel, the bubble or focus.
  [Source](https://v2.tauri.app/develop/tests/webdriver/)
- **A clean Mac in GitHub's cloud can run live microphone and accessibility tests.** An open
  dictation app does it: a virtual audio device as the default input, generated sound played into
  it, and the job fails if a suite silently skips. [Source](https://github.com/AssemblyAI/blurt/pull/411)
  The virtual device (BlackHole) is GPL-3.0, so it may only be a tool on the runner, never part of
  HyperMe. [Source](https://github.com/ExistentialAudio/BlackHole)
- **Virtual Macs on the owner's machine are possible but limited.** At most two at once by
  Apple's licence; microphone, hotkeys and permissions inside one are only partly verified.
  [Source](https://developer.apple.com/forums/thread/845455)
- **Audio.** The best layer is a test-only audio source that replays recorded clips with real
  timing, including a late start or a device switch. A real Bluetooth headset cannot be emulated.
- **Look.** Screenshot comparison for web pages is mature; a model judging a screenshot describes
  defects well but raises many false alarms, so it sorts findings and does not gate.
  [Source](https://playwright.dev/docs/test-snapshots), [source](https://arxiv.org/pdf/2611.10234)
- **Speed and memory.** Wall time on shared runners varies by more than 30%, so budgets are better
  watched from the app's own traces as a nightly report than by one-off runs.
  [Source](https://docs.codspeed.io/instruments/walltime)
- **Unreliable tests.** The test runner nextest can mark a test that passes on retry as flaky and
  fail on it; good practice quarantines such a test to a non-blocking job with an owner and an
  expiry date. [Source](https://nexte.st/docs/features/retries/)

### 2.3 Builds and automatic checks

- **Cargo cannot yet share build output between worktrees**; the practical tool is sccache, which
  gained worktree support in version 0.20. One user's report: a second worktree built in 30 s
  against 41 s clean. [Source](https://goals.rust-lang.org/2026/cargo-cross-workspace-cache.html),
  [source](https://users.rust-lang.org/t/share-build-cache-with-sccache-across-git-worktrees/143761)
- **Less debug information is the cheapest speed-up**; Cargo's own guide recommends it, and one
  community benchmark measured a cold build going from 6 min 12 s to 5 min 02 s.
  [Source](https://doc.rust-lang.org/cargo/guide/build-performance.html)
- **nextest** ran tests 1.4 to 3.4 times faster than `cargo test` in its own Linux benchmarks; it
  does not run doc tests. [Source](https://nexte.st/docs/benchmarks/)
- **Skipping heavy jobs for docs-only changes needs a gate job**, because a required check that a
  path filter skips stays pending and blocks the merge.
  [Source](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks)
- **Larger Mac runners exist** at about 0.08 to 0.10 US dollars a minute against 0.062 for the
  standard one. A self-hosted runner is advised against for a public repository and is ruled out
  on the owner's own Mac. [Source](https://docs.github.com/en/actions/reference/runners/larger-runners)

### 2.4 Rhythm, scope and decisions

- **Heavy specs slow small changes.** A practitioner's test of three spec tools found a small bug
  fix turned into sixteen acceptance criteria; Thoughtworks rates the technique "assess". Our
  S, M, L sizing already answers this. [Source](https://www.martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html),
  [source](https://www.thoughtworks.com/radar/techniques/spec-driven-development)
- **Batch size is what hurts.** DORA's 2024 survey tied more AI use to less stability and blamed
  larger changes; a vendor's telemetry found that teams with high AI use merged 98% more pull
  requests while review time rose 91% and pull request size 154% (correlations at team level).
  [Source](https://www.infoq.com/news/2024/11/2024-dora-report/),
  [source](https://www.faros.ai/blog/ai-productivity-paradox-report-2025)
- **Feeling fast is not being fast.** In a randomised study of July 2025, sixteen experienced
  developers were 19% slower with AI tools and afterwards still believed they had been about 20%
  faster. The authors have since published newer data and call these results out of date; the
  lesson that stands is to measure rather than judge by feel.
  [Source](https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/)
- **Fixed time, variable scope.** Shape Up sets a fixed length, cuts scope to fit, cancels by
  default what did not ship, and follows each cycle with a cool-down for bugs and small asks.
  [Source](https://basecamp.com/shapeup/4.5-appendix-06)
- **Questions in small batches.** One spec tool asks at most five questions per round, picked by
  impact times uncertainty, and writes the answers into the spec.
  [Source](https://raw.githubusercontent.com/github/spec-kit/main/templates/commands/clarify.md)
- **Do the tests earn their place?** Mutation testing answers that: one study found full line and
  branch coverage with a 4% mutation score. [Source](https://arxiv.org/html/2506.02954v6)
- **Long rules files do not make agents succeed more often.** A study of February 2026 found that
  context files, generated or written by developers, did not generally raise task success and
  added more than 20% to the cost. Better to turn a lesson into a check and keep the rules file a
  short map. [Source](https://arxiv.org/abs/2602.11988)

## 3. Proposed structure

### 3.1 The shape

```
Owner
  └── Coordinator (one session; the only one that asks him, installs, and holds the screen)
        ├── reads and writes: the board, the decision queue, the theme files
        ├── starts: threads (short sessions, one issue each, one writer per area)
        └── gates, each a fresh pass defined in a file:
              architect · critic · design · verifier
```

- **One coordinator, no layer above or below it.** Today a question crosses two layers; here it
  crosses none. The coordinator is the only session that asks the owner, the only one that
  installs or touches his running copy, and the only one that hands out the test rig. It writes no
  product code.
- **Themes are files, not sessions.** Each big theme gets one file in the repository
  (`docs/themes/<theme>.md`): what it is, its decisions, its rules, its open questions, its
  budgets, and links to its specs and issues. A thread reads the theme file and its issue, does
  the work, updates the file, and ends. Proposed themes: dictation and speech; commands and the
  router; Hyper, the panel and the look; mail, calendar and connectors; tasks and Home; platform,
  build and tests; deep runs and agents.
- **Threads are short.** One issue, one writer per area of code, its own worktree, ended when its
  pull request merges. No more than three to five writing at once; anything beyond that is
  research or review.
- **The roles the owner named become gates.** Each is a definition file in `.claude/agents/`, so
  the role is the same every time and does not depend on a session's memory:

| Gate | When | Gets | Answers |
| --- | --- | --- | --- |
| Architect | spec of an L, or an M that adds a module, changes an interface, or changes what data goes to or comes from an outside service (a short pass on the data flow) | the spec, the theme file, the code it touches | fits the architecture and budgets, or what to change |
| Critic | the same spec, in a separate pass; and every pull request after its tests pass | the spec or the diff, and what the costly failure would be | MERGE or FIX FIRST with file and line; two critics for input and dictation code |
| Design | any change the user sees | `docs/DESIGN.md`, the theme's look rules, and screenshots made by the test rig | within the design system, or what differs |
| Verifier | before anything is called done, and before any step is given to the owner | the acceptance criteria and the built app in the test rig | each criterion passed, failed, or "needs a person", with evidence |

  The verifier is the new one, and the one the evidence favours most: it runs the app rather than
  reading the code, and it writes the owner's check steps from what it just ran, so a wrong step
  cannot reach him.

### 3.2 If the owner prefers standing theme coordinators

His sketch has coordinators that hold the full context of a theme. That can work if three rules
hold, and it is the fallback, not the recommendation: at most two or three of them; each one's
memory is its theme file, so it can be restarted at any time and loses nothing; and they do not
relay to the owner, they put cards in the one decision queue. The general coordinator then only
orders the queue, the screen and the installs.

### 3.3 The owner's decisions as one queue

- **One place.** Every question for him is a card: the question in plain product words, the
  options, the recommended default, and what it costs if the default is wrong. Cards live as
  issues with one label, so they survive any session.
- **Two classes.** *Blocking*: anything that cannot be undone, that leaves the app, that touches
  privacy, money, his running copy or his data, and any change to what the product does. *Default
  and veto*: wording, look details inside the design system, sizing, order of work. For these the
  thread applies the default, records it, and he can overturn it later.
- **Batches.** The coordinator asks in rounds of at most four or five cards, by button, ranked by
  impact times uncertainty, at times he chooses (for example morning and evening). His words go
  into the card and the theme file, so no question is asked twice.
- **Approvals without relays.** Because the session that asks is the session that acts, "type
  this line in the other session" disappears. Installing becomes one script that does every check
  it does today.

### 3.4 What moves from sessions into files

The install procedure, the test copy procedure, the look rules of the panel beside Hyper, the
rule that a cancelled check is not green, how idle memory is measured, that mail examples are
always invented, that a change to a reply or summary prompt merges only after a quality run the
owner agreed to: all of these are in the
hand-over notes of 8 December and none is in the repository. Each becomes a script, a test or a
short section of a theme file. Where a rule can be a check, it becomes a check rather than a line
in `CLAUDE.md`, which should stay a short map.

## 4. The test rig

The aim: **no step reaches the owner unless a machine ran it first**, and what still needs him is
a short, known list.

| Layer | What it is | Which hands-on checks it replaces |
| --- | --- | --- |
| 1 | Unit and property tests; command tests with Tauri's in-process test runtime | logic and wiring (exists in part) |
| 2 | A replay microphone behind the capture trait, with clips that start late, have a gap, or switch device | "the first words are cut", most dictation-path checks |
| 3 | The golden set through recorded speech results, scored for words and for commands caught | "does it still catch Hyper", after any change to speech or routing |
| 4 | Page tests with mocked commands and screenshots | "the card looks stretched", look of every web page (exists in part) |
| 5 | End-to-end tests that drive the real app's pages | click-through of windows, panels and cards |
| 6 | A nightly live job on a clean Mac in GitHub's cloud: virtual microphone, a small test app that checks focus and paste, screenshots of the panel and the bubble | focus taken from the other app, paste, the native look |
| 7 | A nightly report of the budgets from the trace store, with an alert on drift | one-off speed and memory measurements; it would have flagged the late microphone start on 5 December |
| 8 | The owner | real Bluetooth headsets, the first permission grants on a clean install, taste, and the week of daily use |

Three investments, in order of payoff: the replay microphone with late-start clips (about two to
three days); the nightly live job (about a week); the end-to-end driver with screenshot baselines
(about three to four days). The native bubble also needs an off-screen snapshot test, which the
style coordinator asked for.

Open points to settle by trying, not by reading: whether the end-to-end driver handles several
windows and the panel; whether a test build inherits the runner's permissions; whether hotkeys
work on the hosted runner.

## 5. Faster builds and checks

In order of payoff over effort. Each is measured before and after, and written to `docs/results/`.

1. **A fast path for docs-only changes**, with one always-run gate job and cancelling of
   superseded runs. Expected: such a pull request green in about a minute instead of 14 to 46.
   Measure: median time to green over twenty pull requests.
2. **Less debug information** in the development profile. Expected: 15 to 20% off cold builds and
   smaller build folders. Measure: a clean build with timings, and the folder's size.
3. **One shared compile cache for all worktrees** (sccache). Expected: a new worktree's first
   build clearly shorter; the only number found is one user's report. Measure: cache hit rate and
   the first build of a second worktree. It needs a licence check like any new tool.
4. **nextest and a split of the Mac job**: Linux does lint and the portable tests, the Mac builds
   and runs only what is Mac-specific. Measure: step times in the job log.
5. **A larger Mac runner**, if the owner accepts a monthly cost. Expected: an unmeasured guess of
   a third to a half off the Mac job, and no more capacity cancellations. Measure: the same commit
   three times on each runner.

Also: unreliable tests get a quarantine job with an owner and an expiry date, so "merge only on
green" stays strict without stalling; and a size cap on pull requests (for example 400 changed
lines, where ours have a median of 578) keeps reviews honest.

## 6. Rhythm of a version

1. **A fixed length**, for example two weeks, and a list frozen on day one.
2. **A done-list on day one**: every item with its acceptance criteria and the named automatic
   check for each. A criterion that no machine can check is marked "needs a person" and goes on
   the owner's short list from the start, not at the end.
3. **Small merges every day** behind the preview switch, as now.
4. **Nothing joins an open version** unless it unblocks an item on its list. That includes large
   refactors and everything a hands-on session turns up.
5. **An inbox with three classes** for new asks and findings: a bug in what shipped (fixed now),
   the next patch, later. The owner's own feedback list stays his, started on his word.
6. **One install a day at most**, built and verified by the rig overnight, with one short sitting
   whose steps the verifier wrote.
7. **At the end of the time**, what is not done is cut or moved, not extended.
8. **A few days of cool-down**: patch bugs, a short look back, and the owner's choice of what the
   next version holds.

## 7. How to get there

A first week, in this order, each step small and reversible:

1. Write the theme files from the hand-over notes and move the coordinators' rules into scripts
   and files. Close the release and style coordinator sessions once their theme files are read
   back as complete.
2. Define the four gates as agent files and add the verifier to the build path in `CLAUDE.md`.
3. Start the decision queue: one label, one card format, two rounds a day.
4. Do the first two build changes (docs-only fast path, debug profile) and measure.
5. Build the replay microphone and its late-start clips; this also prepares the fix for
   [#645](https://github.com/AndresHG/hyperme/issues/645).
6. Start the nightly live job and the nightly budget report.

How we will know it helps, measured each week from GitHub and the queue: minutes of the owner's
time per day; round trips per decision; hands-on steps per version and how many were wrong; time
to green at the 90th percentile; bugs he finds that a check could have found; and whether the
version closed on its date.

## 8. Decisions for the owner

1. **The shape**: one coordinator with themes as files (recommended), or standing theme
   coordinators under the three rules of section 3.2.
2. **The gates**: adopt architect, critic, design and verifier as fresh passes at fixed points,
   and add the verifier to the build path.
3. **Default and veto**: which kinds of choice may be decided without him and shown afterwards.
4. **The rhythm**: a fixed length and a frozen list per version, and how long.
5. **Money**: a larger Mac runner, and the hosted minutes of a nightly live job.
6. **Order**: whether the test rig comes before the feedback list or beside it. The late
   microphone start, first on that list, is also the first thing the rig would test.
7. **His times**: when the two daily rounds of questions and the one sitting suit him.

### 8.1 The owner's answers (8 December 2026)

He took the recommendation on each, as it was put to him that day:

1. **The shape**: one coordinator, with each theme's context in a file. If theme coordinators
   are ever wanted, the three rules of section 3.2 apply.
2. **The gates**: architect, critic, design and verifier as fresh passes at fixed points, each
   defined in a file. The verifier joins the build path.
3. **Default and veto**: wording, look details inside the design system, sizing and the order of
   work go ahead on a default and are shown to him afterwards. Anything that changes what the
   product does, leaves the app, or touches privacy, money, his running copy or his data still
   waits for him.
4. **The rhythm**: two weeks per version with the list frozen on day one, then a few days of
   cool-down. What is not done is cut or moved, not extended.
5. **Money**: start with the changes that cost nothing and measure them. The larger Mac runner
   and the nightly job's hosted minutes are priced and brought to him before any is bought.
6. **Order**: the test rig is built beside the feedback list, not before it, starting with the
   late microphone start ([#645](https://github.com/AndresHG/hyperme/issues/645)).
7. **His times**: the two rounds of questions are at 9:00 and 19:00 (answered later the same day);
   anything that blocks a release still comes at once. The time of the sitting is not fixed.

The build-out runs in parallel with the 0.2.0 and 0.3.0 releases, which stay with the current
coordinators until they are published.

## 9. What is checked and what is not

The research passes gathered the sources; a separate pass on 8 December 2026 re-opened eighteen
of them without seeing this note's conclusions. Its tool summarises pages, so quotes were not
compared word for word.

- **Confirmed (13):** the Anthropic article on splitting by context, the Cognition post, the
  Anthropic post on a feature list and progress file, the OpenAI post, the MAST study, Claude
  Code's agent teams guidance, Tauri's WebDriver page, the dictation app's live tests on a hosted
  Mac, nextest's flaky-test option, GitHub's note on skipped required checks, Cargo's advice on
  debug information, Shape Up's circuit breaker and cool-down, and the vendor telemetry on pull
  requests and review time.
- **Confirmed in part (4), and worded here as the source has it:** the evaluator post (it gives a
  hard threshold per criterion, no numbers); the agent-systems study (only the range from +80.8%
  to -70% is in its summary; figures on error growth that a research pass reported were not found
  there and are left out); the limit of two virtual machines (for macOS guests only); and the
  study of experienced developers (see the note on its date above).
- **Not supported as first reported (1), corrected above:** the study of rules files does not
  separate generated from hand-written files.

Every other source in this note was read by one research pass only.

Not verified by anyone, and to be settled by trying: several points about virtual Macs (hotkeys,
microphone input, permissions), the end-to-end driver across several windows, any measured gain
from a larger runner, whether a default-and-veto rule works in practice (it rests on Shape Up and
on practitioners' accounts), and any controlled comparison of a standing persona against a
fresh-context reviewer on coding work. No first-hand account was found of one person running a
hierarchy of coordinators like ours.

Our own numbers cover eleven days and one owner; the samples are small where the note says so.
