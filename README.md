<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/hyperme-logo-dark.png">
  <img alt="HyperMe" src="docs/brand/hyperme-logo-light.png" width="380">
</picture>

### The open-source voice copilot for your workday

Hold a key, speak, and get it done: clean text in any app, answers, previewed actions, your day
and your mail. Light, native, and on your own keys.

[![CI](https://github.com/AndresHG/hyperme/actions/workflows/ci.yml/badge.svg)](https://github.com/AndresHG/hyperme/actions/workflows/ci.yml)
[![Licence: MIT OR Apache-2.0](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-7C5CFF)](#licence)
[![Platform: macOS](https://img.shields.io/badge/platform-macOS-111113?logo=apple&logoColor=white)](#install)
[![Release: 0.3.0](https://img.shields.io/badge/release-0.3.0-F59E0B)](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0)
[![Built with Rust and Tauri 2](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202-B7410E?logo=rust&logoColor=white)](docs/SPEC.md)

[Install](#install) · [What it does](#what-it-does-in-030) · [Not yet](#not-there-yet) ·
[Roadmap](#roadmap) · [Contributing](#contributing) · [Documents](#documents)

<br>

<img alt="Mockup of HyperMe at the bottom of the screen: hold a key and talk, let go, and clean text is pasted at your cursor" src="docs/brand/demo-placeholder.png" width="820">

</div>

> [!IMPORTANT]
> **Early software.** HyperMe 0.3.0 was released on 9 December 2026. It runs on Macs with Apple
> silicon only, and the build is not notarised by Apple (see [Install](#install)). Expect rough edges, and please
> [open an issue](https://github.com/AndresHG/hyperme/issues) when you find one.

## What it is

HyperMe is one small pill at the bottom of your screen for everything you say at work. It starts
with dictation: hold a key, speak in English or Spanish, and clean text lands at your cursor in
any app. Start with "Hyper" and the same key runs a command instead: "Hyper, remind me to call
the dentist tomorrow at 10", "Hyper, what's on today?", "Hyper, make this shorter", "Hyper,
create a ticket for this in GitHub". Anything that creates something outside the app shows a
preview first and waits for Enter.

Dictation apps turn voice into text. HyperMe aims to turn voice into an outcome: text, an answer,
an action or a task.

## What it does in 0.3.0

Everything here ships in the [0.3.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0);
the full list is in the [changelog](CHANGELOG.md).

**Dictation** (since 0.1)

- 🎙️ **Hold-to-talk or hands-free dictation in any app.** Speech streams while you talk, a fast
  language model cleans it up, and the text is pasted at your cursor with your clipboard
  restored. Esc cancels.
- 🌍 **English and Spanish**, detected per dictation and never translated.
- 📖 **A personal dictionary** that learns from your fixes, with import from Wispr Flow; cleanup
  levels, tone per app, and list and paragraph formatting.
- 🛟 **Nothing lost.** Each dictation's audio is kept on your Mac, so a dropped connection can be
  retried. History keeps audio and text for 30 days by default, under a size limit you set.

**Voice commands and the to-do list** (since 0.2)

- 💬 **"Hyper, …" on the same key.** Short answers in a card; voice edits of the text you select;
  tasks with due dates and dependencies, a morning card and nudges; **Chat**, **Commands** and
  **Insights** pages in the Home window.
- 🎫 **Tickets in GitHub** by voice, after you sign in. The card shows the ticket before
  anything is created.
- 🫧 **Hyper**, a small animated companion you can drag anywhere, with a quick sheet of your day,
  what waits for you, Chat and recent dictations.

**Mail and calendar** (since 0.3)

- ✉️ **Mail waiting for your answer**, from your Google account, newest first. **Reply** opens the
  thread in Gmail; **Draft** writes a reply you read before it is saved as a Gmail draft.
  **HyperMe never sends mail.** Ask Hyper about one thread in Chat for a summary.
- 📅 **Calendar** in Home, with week and day views, and new events by voice behind a preview card.
- 🎫 **Tickets in Linear** as in GitHub, after "Sign in with Linear".

**Under it all**

- 🔌 **Connectors through MCP.** Google (Calendar and Gmail), GitHub and Linear, each with its own
  sign-in, and any MCP server you add yourself. On a server you add, tools that send or post
  start switched off until you turn them on.
- 🔑 **Your keys, your providers.** Speechmatics or OpenAI for speech; Groq, OpenAI or Anthropic
  for cleanup, commands and answers; a local server or any OpenAI-compatible endpoint for cleanup.
  You pay them per use.
  Keys live in the macOS keychain, never in files or logs.
- 🔒 **A privacy boundary you can read.** Audio, the transcript, your dictionary, the app name and
  the text before the cursor go to the providers you set up. Beyond that, text you
  select goes to your cleanup provider only when you ask Hyper to edit it. Mail and calendar
  content goes to your own model provider only when a summary, answer or draft you asked for
  needs it. Never password fields. **No telemetry**: **Report a problem** builds a bundle you
  read before you attach it to an issue yourself.

## Not there yet

- **Meetings**: on-device transcripts, notes and proposed tickets are planned for 0.4.
- **Deep runs**: handing a reply draft or a question to your own Claude Code or Codex, read-only,
  is planned for 0.4.
- **Agents**: Hyper's own agent for what no fixed command covers, and handing a task, coding
  included, to your own Claude Code or Codex, are planned for 0.5.
- **Memory** ("Hyper, remember …"), people and contexts come after 1.0.
- **Linux and Windows**, local speech models, Microsoft 365 and a wake word: later. There is no
  build for Intel Macs.
- **A notarised build**: there is no Apple Developer account for now.
- **Known issues in 0.3.0**: "Hyper" at the start of a command is sometimes misheard, and the
  sentence is then pasted as text; the rest are in the
  [release notes](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0). 0.3.1, a patch of
  fixes, is being built.

## How it measures up

Measured on the owner's Mac (MacBook Pro, M1 Pro) and voice, so one machine and one speaker. The
speed record from daily use does not record the network. Every number links to its record in [docs/results/](docs/results/); claims we have not
earned yet are tracked in the [claims ledger](docs/PITCH.md#claims-ledger).

| | Target | Measured |
| --- | --- | --- |
| Quality, edits per 100 characters on the owner's 50 samples | at or below Wispr Flow's | 9.1, against Wispr Flow's 11.6 on the same samples ([record](docs/results/2026-11-27-cleanup-levels.md)) |
| Key release to cleaned text | under 800 ms | 563 ms median, 867 ms at the 90th percentile, in the owner's daily use over the 30 days to 9 December 2026 ([record](docs/results/2026-12-10-budgets-30-days.md)) |
| Key-down to recording | under 50 ms | **Not met:** 83 ms median, and a quarter of presses over 150 ms, in the same 30 days |
| Idle memory | under 100 MB | About 58 MB with its WebKit helpers, a build of 8 December 2026 with mail off; 0.3.0 with its mail sync on is not measured yet ([record](docs/results/2026-12-08-draft-panel-ac18.md)) |
| Idle CPU | near 0% | 0.0% in the same check |

HyperMe has not yet been measured beside Wispr Flow or other apps for memory, nor timed beside
Wispr Flow on the same key presses.

## Why HyperMe

- **Open.** A small native app you can read, under MIT OR Apache-2.0.
- **Yours.** Your keys and your choice of providers, with no subscription in between. Your audio
  and history stay on your Mac.
- **Light.** A Rust core in Tauri 2 with the system's web view, not a browser bundle.
- **Safe actions.** Anything that creates, sends or posts outside the app shows a preview first.
  Email is never sent, only drafted.

## Install

You need a Mac with Apple silicon and macOS 14.2 or later (the build's minimum; it is used on
macOS 26), and API keys for the providers you
choose. The walkthrough suggests [Speechmatics](https://www.speechmatics.com/) for speech and
[Groq](https://groq.com/) for cleanup; others are in Settings.

1. Download the `.dmg` (for example `HyperMe_0.3.0_aarch64.dmg`) from the
   [latest release](https://github.com/AndresHG/hyperme/releases/latest) and drag HyperMe to
   Applications.
2. The build is not notarised by Apple, so macOS blocks its first open. Open it once from
   System Settings > Privacy & Security > **Open Anyway**, or run
   `xattr -dr com.apple.quarantine /Applications/HyperMe.app`.
3. The walkthrough asks for the microphone, Accessibility and Input Monitoring, then for your
   keys, and tests each step.

Later versions install from **Check for updates…** in the app menu. After an update macOS may ask
for your login password so HyperMe can read its saved keys: click **Always Allow**.

### Build from source

You need macOS, a Rust toolchain, and Node 22 or later with npm (the build makes the pages).

```sh
git clone https://github.com/AndresHG/hyperme.git
cd hyperme
scripts/create-signing-identity.sh   # once: a local signing identity, so permissions survive rebuilds
scripts/bundle-macos.sh              # builds HyperMe.app into ~/Applications
open ~/Applications/HyperMe.app
```

`cargo run -p hyperme-app --features custom-protocol` works too, but then macOS gives the
permissions to your terminal app.

**Just want to measure speed on your own voice?** `spikes/flowbench` times key release to cleaned
text on your recordings, and runs with fake providers if you have no keys. See
[its README](spikes/flowbench/README.md).

## Roadmap

One minor version per phase; each version's list and gate are in
[docs/RELEASES.md](docs/RELEASES.md), the phases in [docs/ROADMAP.md](docs/ROADMAP.md).

| Version | What it brings | State |
| --- | --- | --- |
| **0.1** | Dictation: hold or hands-free, dictionary, cleanup levels, providers, History, Report a problem, updates | ✅ Released 3 December 2026 |
| **0.2** | Voice commands and the to-do list: answers, voice edits, tasks, GitHub tickets, Chat, Commands, Insights, Hyper | ✅ Released 8 December 2026 |
| **0.3** | Mail and calendar: mail waiting for you, draft-only replies, the Calendar page, events by voice, Linear | ✅ Released 9 December 2026 |
| **0.3.1** | Fixes left over from 0.2 and 0.3 | 🟡 Being built |
| **0.4** | Meetings on device, notes to tickets; deep runs | ⚪ Planned |
| **0.5** | Agents: Hyper's own agent, and full delegation to your own Claude Code or Codex | ⚪ Planned |
| **Later** | Memory and contexts (after 1.0), Linux and Windows, local speech models, Microsoft 365, a wake word | ⚪ Ideas |

HyperMe is a personal copilot for daily work, not a coding assistant. What it will not do is
listed in [docs/PRD.md](docs/PRD.md#8-non-goals).

## Contributing

Contributions are welcome, and the project is young enough that early feedback shapes it.

- Read [CONTRIBUTING.md](CONTRIBUTING.md). Every change is sized S, M or L; every change starts
  from a failing test, and L-sized changes start from a spec in [specs/](specs/).
- Tests never call a paid API or need a key; they use local fakes.
- Before a pull request: `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- Dependencies must be MIT, Apache-2.0 or BSD (`deny.toml`). Never copy GPL code.
- Please follow the [code of conduct](CODE_OF_CONDUCT.md), and report security problems privately
  as described in [SECURITY.md](SECURITY.md).

Look for issues labelled
[`good first issue`](https://github.com/AndresHG/hyperme/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22),
or open one to say what you would like HyperMe to do.

## Documents

| | |
| --- | --- |
| [Product (PRD)](docs/PRD.md) | What HyperMe is, for whom, and in what order |
| [Releases](docs/RELEASES.md) · [Roadmap](docs/ROADMAP.md) | Versions, phases, gates, and where we stand |
| [Spec](docs/SPEC.md) | Requirements, architecture, budgets and safety rules |
| [UX](docs/UX.md) | Hyper, the cards, the Home window and settings, with mockups |
| [Pitch](docs/PITCH.md) | Positioning, and the ledger of claims still to earn |
| [The field](docs/FIELD.md) | Other projects, and what we learn from each |
| [Brand](docs/brand/README.md) | The logo and how to use it |
| [Changelog](CHANGELOG.md) · [Notice](NOTICE.md) | Changes, and borrowed work |

## Licence

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Unless you say otherwise, any contribution you submit is dual-licensed the same way.
