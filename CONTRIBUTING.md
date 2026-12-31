# Contributing to HyperMe

Thank you for helping. HyperMe is small on purpose: fast, light, and easy to read. These rules
keep it that way. `CLAUDE.md` holds the full set for coding agents; this page is the part every
contributor needs.

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Before you start

- Look for an issue, or open one. Say what you want to change and why, before writing code.
- Read `docs/SPEC.md` for the architecture, budgets and safety rules, and the "Current phase"
  section of `CLAUDE.md`. Work that belongs to a later phase waits until its gate has passed.

## How a change is built: spec first, test first

1. **Size it.**
   - **S**: a bug with a repro, copy, config. Write the expected behaviour in the issue and go
     straight to a failing test.
   - **M**: one feature or behaviour inside one part. Write acceptance criteria in the issue as
     `AC-1`, `AC-2`, ...
   - **L**: a new part, a new provider or connector, a change to what leaves the machine, or work
     that needs more than one pull request. Write a spec in `specs/<issue>-<slug>/spec.md` and get
     it agreed before production code. See `specs/README.md`.
2. **Look before building.** Search the repository for code that already does the job or comes
   close, and share it instead of copying it. Then look for a well-kept, widely used library. Say
   what you found in the issue, or in the spec for an L-sized change. Choosing a model, provider,
   prompt, algorithm, library or architecture follows [docs/HOW_WE_DECIDE.md](docs/HOW_WE_DECIDE.md): the
   more a wrong choice costs, the more evidence it needs.
3. **Write the failing test.** Each test names the `AC-n` it proves, in a comment or doc comment.
   A bug fix starts with a test that reproduces the bug. Each test proves one behaviour or one
   logic change; do not add tests to raise a count or to cover the same behaviour twice.
4. **Make it pass** with the simplest code that does.
5. **Measure** anything that touches a budget (latency, memory, CPU) and record the numbers in
   `docs/results/` with the date, machine and network.
6. **Get it reviewed** by someone who did not write it. The review checks the change against what
   was agreed, not only the code style.

Coding agents follow the fuller path in `CLAUDE.md`, "The build path". It adds a design review
before code (its step 5 says for which changes) and a verifier pass that runs the change against
each `AC-n` before it is called done. Those passes (architect, critic, design, verifier) are defined in `.claude/agents/`. What is
decided and known about each area is in [docs/themes/](docs/themes/README.md), and a question for
the maintainer is a card in the [decision queue](docs/DECISION_QUEUE.md).

A machine checks before a person does. Each acceptance criterion in a new spec ends with a tag
naming the test, CI step or results file that proves it, or why it needs a person
(`specs/README.md`, "Tags"); CI fails a new spec with an untagged criterion. `sh
scripts/rig-ledger.sh specs/<n>-<slug>` then prints what passed on the current commit, and a
hands-on step reaches the maintainer only as `--steps` prints it: in the words of a page test
that passed on the build he will use.

A change to what the user sees or what HyperMe does brings a machine check of the running app,
not only code tests (adopted 13 December 2026, #976): an end-to-end test on a hosted Mac for what
a page, a command, a setting, a connector or a model's answer reaches; a nightly live check for
the bubble, windows, menus, focus and pasting; an approved image for how a page looks. If the test
setup cannot reach the behaviour, extend the setup first: "the tools cannot" is not a reason to
hand someone a step. Only the maintainer may accept an item without its check, on that item, and
its step then reads "not automated yet". The full rule, with where each check runs, is in
`CLAUDE.md`, "The build path", and spec 975, section 9.

## Checks

Run these in each crate you changed. CI runs the same, plus a secret scan and a licence and
advisory check (`deny.toml`).

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The pages are Svelte 5 components in TypeScript under `app/web`, built by Vite
([spec 257](specs/257-ui-framework/spec.md)). They call Rust only through
`app/web/src/lib/bindings.ts`, generated from the Rust commands by tauri-specta; after changing a
command or a type it sends, run `HYPERME_UPDATE_BINDINGS=1 cargo test -p hyperme-app bindings` on
a Mac and commit the new file (a test fails until you do). Building the app needs Node 22 or later and npm: `cargo build` builds the
pages first, through the app's build script. A change to the pages also runs their checks, and the
screenshot checks on a Mac:

```sh
cd app/web && npm run check                  # svelte-check, TypeScript, ESLint
cd app/ui-tests && npm install && npm test   # npm run update after a change you mean
```

`cd app/web && npm run tauri dev` runs the app with the pages served by Vite, so a saved change to
a page shows at once.

Tests must not call a paid API or need a key. Use the local fakes and test servers, as
`spikes/flowbench` does. On Linux, `cpal` needs the ALSA headers (`libasound2-dev`).

### Unreliable tests (quarantine)

A test that fails now and then, with no change that explains it, can go on
`.config/quarantine.txt` while someone fixes it. A test that fails every time is broken, not
unreliable: fix it, or remove it in its own pull request.

- One test a line: where it runs, its test program, its exact name, an owner (`@name`), the issue
  that tracks the fix (`#n`), and an expiry date at most 14 days ahead. The list's own header
  gives the format and an example. Only exact names: no pattern, and one entry leaves out one test.
- A quarantined Rust test is left out of the run that can turn a check red. It still runs on its own in
  the same job, and the result shows: a failure is a warning on the run and a line in its summary.
- An entry past its date or not well formed fails every check until the test is fixed and the
  entry removed, or the entry is renewed on purpose (`sh scripts/ci-quarantine.sh check` says
  why). A Rust entry that matches no test fails the job's quarantine step.
- Rust tests of the root workspace are left out and run apart (`cargo nextest`). Page tests
  (`pages`) and the native bubble's Swift tests (`swift`) can be listed with the same rules and
  are checked for format, owner and date (not whether the test exists), but until
  [#784](https://github.com/AndresHG/hyperme/issues/784) they still run with the others and can
  still turn their check red.

## Developer settings

Environment variables for checking the app by eye and for measuring it. They change nothing a user
sees unless set.

| Variable | Effect |
| --- | --- |
| `HYPERME_NO_WALKTHROUGH=1` | The first-launch walkthrough stays closed (`scripts/measure-idle.sh` uses it) |
| `HYPERME_SHOW_PILL=1` | The pill shows at launch, to check its shape |
| `HYPERME_OPEN_HOME=<target>` | Home opens at launch at a section or block, such as `history` |
| `HYPERME_OPEN_SETTINGS=<section>` | Home opens at launch with the Settings sheet at a section, such as `general` |
| `HYPERME_PILL_DEMO=<state>` | The pill shows `done`, `error` or `idle` at launch, to check its shape and shadow (`swift scripts/check-corners.swift`) |
| `HYPERME_TRACE_CHROME=<path>` | With `--features trace-chrome`: a trace of the session at `<path>`, to open in [Perfetto](https://ui.perfetto.dev) |
| `HYPERME_OTLP_ENDPOINT=<url>` | With `--features otel`: spans exported over OTLP/HTTP to `<url>/v1/traces`, such as `https://api.honeycomb.io` |
| `HYPERME_OTLP_HEADERS=<name>=<value>,…` | Headers for that export, such as `x-honeycomb-team=<your key>`. Never logged; keep the key out of shell history |

The two trace features are for your own builds (`cargo run -p hyperme-app --features custom-protocol,otel`). A
release never contains them, and CI checks that (spec 182, R-17). Warnings and errors always go to
`~/Library/Logs/HyperMe/warnings.log`, with personal text removed.

## Pull requests

- Branch from `master`; never commit to `master`. One topic per pull request.
- Fill in the template, including `## Lessons` ("None" is a valid answer).
- Keep it in draft while you are still pushing. A draft runs the Linux checks and no Mac job, so
  it has no green `CI gate`: a grey line, "Draft, not judged", when what ran passed, and a red
  `CI gate` when something did not.
  Mark it ready for review to run the full set. Merge only when the check named `CI gate` is green.
- CI runs on one fixed Rust version. The maintainer (or the coordinator session, for them) raises
  it by hand in a pull request of its own, after each new stable release (every six weeks) and at
  once for a security fix in the toolchain: `rust=` in `scripts/ci-wiring.sh` and every workflow it names.
- Small commits with clear messages. A commit that adds a crate says why it is needed.
- Anything you defer gets its own issue, linked from `## Not done`.

## Labels

| Label | Means |
| --- | --- |
| `phase-0` to `phase-5` | The roadmap phase the issue belongs to ([docs/ROADMAP.md](docs/ROADMAP.md)) |
| `size: S`, `size: M`, `size: L` | The size from "How a change is built". `size: L` needs a spec |
| `area: core`, `area: speech`, `area: cleanup`, `area: audio`, `area: input`, `area: ui`, `area: app`, `area: flowbench`, `area: docs`, `area: ci` | The part of the code |
| `good first issue` | Small, well bounded, with its acceptance criteria written; a good start |
| `help wanted` | The maintainer would welcome a pull request |
| `needs decision` | A card in the [decision queue](docs/DECISION_QUEUE.md): a choice by the maintainer. `Blocking:` in the title, or no prefix on an older issue, means do not start yet; `Default:` means the default was applied and he may overturn it |
| `privacy` | Changes what leaves the machine; always `size: L` |
| `bug`, `enhancement`, `documentation`, `question`, `dependencies` | The kind of issue |
| `roadmap`, `validation`, `harness` | Phase trackers, gate checks, and tooling for coding agents |

## What never goes in the repository

- Keys, tokens or passwords. Keys come from environment variables or the OS keychain. If one is
  committed by mistake, revoke it first, then tell the maintainer: deleting the file does not
  remove it from history.
- Audio, dictation transcripts, meeting notes or anything else a real person said. Test fixtures
  are synthetic. `docs/results/` holds numbers, not transcripts.
- Personal details about anyone, including the maintainer, and anything about an employer or
  client.
- GPL code. Dependencies must be MIT, Apache-2.0 or BSD (`deny.toml` lists the exceptions).
  Reading GPL projects for ideas is fine; copying from them is not. Code borrowed from a
  permissive project is recorded in `NOTICE.md` with its repository, commit and licence.

## Platforms

macOS comes first. Linux and Windows follow, so keep platform code behind a trait or a
`#[cfg(target_os = ...)]` module, and keep the core free of platform calls. CI runs on Linux and
macOS today; Windows joins when there is code for it.

On a Mac, `hyperme-platform` also builds a small Swift package, the native bubble
(`crates/hyperme-platform/swift/HyperMeBubble`, [spec 391](specs/391-dot-quick-sheet/design.md)),
so building needs Xcode or the Command Line Tools. Some Xcode 27 builds leave the package's C
functions internal; rustup's `llvm-tools` lets the build promote them (Xcode 27.1 did not need it,
3 December 2026), and the build stops and says so when they stay internal or Swift is missing:

```sh
rustup component add llvm-tools
```

Its own tests run with `swift test` in that folder. Linux and Windows builds never need Swift.
CI runs them only when a change can affect the package (`scripts/ci-swift.sh`: the package, the
workflows, the CI scripts, `.gitattributes`), and on a copy of its folder outside the checkout, so
the package must read nothing outside its folder. If it ever has to, list that path in
`scripts/ci-swift.sh` and its test in the same pull request.

## Licence

HyperMe is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Unless you say otherwise, any contribution you submit for inclusion is dual-licensed the
same way, with no additional terms or conditions.
