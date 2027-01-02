<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/hyperme-logo-dark.png">
  <img alt="HyperMe" src="docs/brand/hyperme-logo-light.png" width="380">
</picture>

### Your personal assistant for work: say it, and it's done.

Open source, light, and on your own keys. For Mac.

[![CI](https://github.com/AndresHG/hyperme/actions/workflows/ci.yml/badge.svg)](https://github.com/AndresHG/hyperme/actions/workflows/ci.yml)
[![Licence: MIT OR Apache-2.0](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-7C5CFF)](#licence)
[![Platform: macOS](https://img.shields.io/badge/platform-macOS-111113?logo=apple&logoColor=white)](#install)
[![Release: 0.4.0](https://img.shields.io/badge/release-0.4.0-F59E0B)](https://github.com/AndresHG/hyperme/releases/tag/v0.4.0)
[![Built with Rust and Tauri 2](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202-B7410E?logo=rust&logoColor=white)](docs/SPEC.md)

[Install](#install) · [What it does](#what-it-does) · [Not yet](#not-there-yet) ·
[Roadmap](#roadmap) · [Contributing](#contributing) · [Documents](#documents)

<br>

<img alt="Mockup of HyperMe at the bottom of the screen: hold a key and talk, let go, and clean text is pasted at your cursor" src="docs/brand/demo-placeholder.png" width="820">

</div>

HyperMe is a personal assistant that you talk to. Hold a key and speak, and clean text lands at
your cursor in any app, in English or Spanish. Start with "Hyper" and it acts:

- "Hyper, remind me to call the dentist tomorrow at 10"
- "Hyper, what's on today?"
- "Hyper, make this shorter"
- "Hyper, create a ticket for this in GitHub"

In the morning it shows you your day and the mail that waits for your answer. Nothing is created
outside the app until you press Enter, and mail is only ever a draft.

Since 0.4, when a call ends, HyperMe can also leave you its text and, if you ask, notes and to-dos. It
records only if you said yes to "Transcribe?".

**What comes next:** the core of a memory, and then an agent for what has no ready command (0.5); later,
a memory that answers from what it knows and learns from your mail and meetings (0.6). None of it is
in a release yet.

> [!IMPORTANT]
> **Early software.** This page describes HyperMe 0.4.0, the latest release. HyperMe runs on Macs with
> Apple silicon only, and the build is not notarised by Apple (see [Install](#install)). Expect rough
> edges, and please [open an issue](https://github.com/AndresHG/hyperme/issues) when you find one.

## What it does

The full list, by version, is in the [changelog](CHANGELOG.md).

**Dictation**

- 🎙️ **Hold to talk, or hands-free, in any app.** Speech streams while you talk, a fast language
  model cleans it up, and the text is pasted at your cursor. What you had copied comes back
  afterwards. Up to 5 minutes at a time; long dictations are pasted in paragraphs. Esc cancels.
- 🌍 **English and Spanish**, detected per dictation and never translated.
- 📖 **A personal dictionary** that picks up names and spellings from your corrections, with import
  from Wispr Flow. Cleanup levels, and a tone per app.
- 🛟 **Kept on your Mac.** A dictation that fails keeps its audio, so you can retry it. History
  keeps audio and text for 30 days by default, under a size limit you set.

**Meetings**, on macOS 26 or later

- 📝 **A call turned into text and notes.** HyperMe asks "Transcribe?" when a call starts in Chrome or
  Brave; for any other call, press **Start meeting** in the menu. Nothing is recorded without your
  yes, and a red sign shows while it records. The text is made on your Mac, from both sides of the
  call. **Make notes** gives a summary, decisions and open items; yours wait under your to-dos until
  you accept them.
- 🔴 **Live text** of the call, on your Mac, while you look at it.
- 🛟 **The sound never leaves your Mac** and is deleted after 30 days by default. Text and notes stay
  until you delete the meeting.

**"Hyper, …" on the same key**

- 💬 **Answers and edits.** Short answers on a card, and edits of the text you select. **Chat** in
  Home keeps longer threads.
- ✅ **A to-do list** with due dates and tasks that wait on others, a morning card, and alerts for a
  to-do with a time. "Hyper, remind me …" sets one.
- 🎫 **Tickets in GitHub and Linear**, after you sign in. You see the ticket before it is created.
  To show similar open issues, HyperMe searches that tracker with the ticket's title while the card
  is open.
- 🫧 **Hyper**, a small animated companion you can drag anywhere. Click it, or press ⌥Space, for the
  quick panel: To do, Chat and Dictations.

**Mail and calendar**, with your Google account

- ✉️ **Mail that waits for your answer**, newest first. **Reply** opens the thread in Gmail;
  **Draft** writes a reply you read before it is saved as a Gmail draft. **HyperMe never sends
  mail.** In Chat, ask about one thread or for its summary.
- 🧭 **Deep task**, off by default: your own Claude Code looks things up and writes the reply's
  draft. HyperMe first tests, on an invented project, that it only reads; what your own tool
  servers do, HyperMe can't see. Claude Code can read the folder you choose and the web. The draft
  is saved only when you press Enter; Claude Code keeps its own copy of the conversation on your
  Mac.
- 📅 **Calendar** in Home, by week and day, and new events by voice behind a preview card.

**Keys, providers and privacy**

- 🔑 **Your keys, your providers.** Speechmatics, OpenAI or AssemblyAI for speech; Groq, OpenAI,
  Anthropic, Google Gemini, OpenRouter, a local server or any OpenAI-compatible endpoint for
  cleanup. You pay them per use. Keys live in the macOS keychain, never in files or logs.
- 🔌 **Connectors through MCP**: Google, GitHub, Linear, and any MCP server you add. On a server you
  add, tools that send or post start switched off.
- 🔒 **A privacy boundary you can read.** Your audio goes to your speech provider; AssemblyAI also
  gets words from your dictionary. The transcript, your dictionary and the app name go to your
  model provider. A command also sends the date, time and time zone, the names of your connected
  accounts and, when your words seem to refer to it or you choose to include it, the text you have
  selected. A question may first go out as a command does, to tell what you are asking for; its
  answer uses the earlier messages of that chat and, for your day or week, the titles and times of
  your to-dos and meetings, the names of the people invited to those meetings, never their email
  addresses. An edit sends the text you selected. Mail and calendar content goes to
  your model provider only when a summary, answer or draft you asked for needs it. If you set a
  fallback provider, it gets the audio, or the text of a dictation, edit or command, when the
  first one fails. Mail and Chat answers never go to a fallback. If you turn on learning from Chat,
  off by default, all the questions of a chat that names somebody or something Hyper knows go to the
  provider you chose for it, private matters too, with what Hyper knows about them and about you,
  except what is marked private. A meeting's text goes to a
  service only to write its notes: when you press **Make notes**, or after each call if you choose
  that. A deep task gives the mail and what it reads to your own Claude Code and through it to
  Anthropic, and its web searches, the addresses it opens and what it asks your tool servers can
  leave your Mac too. A tool you add to Claude Code is a program on your Mac and can read what Hyper
  knows. The full list is in Settings > Privacy. HyperMe takes no dictation in a
  field that macOS marks as a password field.
  **No telemetry**: **Report a problem** builds a bundle you read before you attach it to an issue
  yourself.

## Not there yet

- **In meetings**: the call's event and guests, meetings in a room, correcting the text, and search.
- **Agents**: Hyper's own is planned for 0.5; the web, any connector, tickets, and full hand-off of a
  task to your own Claude Code or Codex for 0.5.2.
- **Memory** ("Hyper, remember …"), with people, companies and projects. Telling it something, and
  seeing, correcting and forgetting what it knows: planned for 0.5, before the agent. Answering from
  it, learning from mail and meetings, and preparing meetings: 0.6.
- **Linux and Windows**, local speech models, Microsoft 365, spoken answers and a wake word: after
  1.0. There is no build for Intel Macs.
- **A notarised build**: there is no Apple Developer account for now.
- **Known issues**: "Hyper" at the start of a command is sometimes misheard, and the sentence is
  then pasted as text. In a call, "Transcribe?" may not come by itself: if you don't see it, press
  **Start meeting** in the menu. After a meeting, HyperMe keeps up to about 10 MB more memory than
  before it, until you restart it. In our test, three meetings in a row added less than 1 MB after the
  first one. We are looking for the cause. Each version's known limits are in the
  [changelog](CHANGELOG.md).

## How it measures up

One speaker, the owner, on one Mac (MacBook Pro, M1 Pro), except idle, which ran on a hosted Mac.
**All of it was measured before 0.3.4**, and the daily-use figures do not record the network. Each
number links to its record; claims we have not earned yet are in the
[claims ledger](docs/PITCH.md#claims-ledger).

| | Target | Measured |
| --- | --- | --- |
| Quality, edits per 100 characters on the owner's 50 samples | at or below Wispr Flow's | 9.1, against Wispr Flow's 11.6 on the same samples, November 2026 ([record](docs/results/2026-11-27-cleanup-levels.md)); in an earlier test Wispr Flow got 4 of 7 internal names right and HyperMe at most 1 ([record](docs/results/2026-11-26-wispr-comparison.md)) |
| Key release to cleaned text | under 800 ms | 563 ms median, 867 ms at the 90th percentile, from 27 November to 9 December 2026 ([record](docs/results/2026-12-10-budgets-30-days.md)). Over the 7 days to 21 December, 539 ms median, and 21.3% of dictations over 800 ms ([record](docs/results/2026-12-21-perf-fluidity.md)) |
| Key-down to recording | under 50 ms | **Not met:** 73 ms median, 124 ms at the 90th percentile, over the 7 days to 21 December 2026 ([record](docs/results/2026-12-21-perf-fluidity.md)); 83 ms median, and 24.7% over 150 ms, in the record before it ([record](docs/results/2026-12-10-budgets-30-days.md)) |
| Idle memory | under 100 MB | About 55 MB with its WebKit helpers and no account connected, 21 December 2026 ([record](docs/results/2026-12-21-whole-app-idle.md)). Not measured with an account connected |
| Idle CPU | near 0% | About 0.02% for the main process, in the same check |

HyperMe has not yet been measured beside Wispr Flow or other apps for memory, nor timed beside
Wispr Flow on the same key presses.

## Why HyperMe

- **Open.** A small native app you can read, under MIT OR Apache-2.0.
- **Yours.** Your keys and your choice of providers, with no subscription in between. History, with
  its audio, is kept on your Mac; what you say goes to the providers you chose, to GitHub, Linear or
  Google when you ask for a ticket, an event or a draft, and to your own Claude Code in a deep task.
- **Light.** A Rust core in Tauri 2 with the system's web view, not a browser bundle.
- **It asks first.** Anything created outside the app shows a preview and waits for Enter.

## Install

You need:

- A Mac with Apple silicon and **macOS 14.2 or later**. Meetings need macOS 26 or later, and Apple's
  speech model for the call's language, Spanish or English; HyperMe does not download it.
- **Your own speech key and your own cleanup key.** HyperMe comes with none: you create an account
  with each provider, and beyond any free allowance you pay it per use. The walkthrough suggests
  [Speechmatics](https://www.speechmatics.com/) for speech and [Groq](https://groq.com/) for
  cleanup. Today you can start with both without paying: Speechmatics gives a starting credit and
  Groq has a free plan with a daily limit. Others are in Settings.
- For Google mail and calendar only: **your own Google Cloud client**. See
  [below](#google-mail-and-calendar).

1. Download the `.dmg` (for example `HyperMe_0.4.0_aarch64.dmg`) from the
   [latest release](https://github.com/AndresHG/hyperme/releases/latest) and drag HyperMe to
   Applications.
2. The build is not notarised by Apple, so macOS blocks its first open. Open it once from
   System Settings > Privacy & Security > **Open Anyway**.
3. The walkthrough asks for the microphone, Accessibility and Input Monitoring, then for your
   keys, and tests each step. The first meeting asks for the Mac's sound.

HyperMe has not been tested on macOS 27.3 yet. There, Apple splits Accessibility in two, and the
permission for apps that control other apps is called **System & App Protection Override**
([Apple's release notes](https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes)).

Later versions install from **Check for updates…** in the app menu. After an update macOS may ask
for your login password so HyperMe can read its saved keys: click **Always Allow**.

### Google mail and calendar

HyperMe has no Google client of its own, so nothing passes through us. You create a project in
Google Cloud, turn on the Gmail and Calendar APIs and their MCP servers, and make an OAuth client
([Google's guide](https://developers.google.com/workspace/guides/configure-mcp-servers)). Then you
paste its client ID and secret in Settings → Connectors, which can also copy the `gcloud` steps. If
your project's status is Testing, Google signs you out every 7 days: set it to In production.

GitHub and Linear need none of this: you sign in from the same page.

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
| **0.3.1 to 0.3.4** | Fixes, dictations up to 5 minutes, AssemblyAI for speech, a model of their own for commands | ✅ Released, the last on 23 December 2026 |
| **0.3.5** | The quick panel as a native Mac panel, and fixes to pasting and to a stuck network | ✅ Released 25 December 2026 |
| **0.4** | Meetings: transcribed on your Mac, with live text, notes and proposed to-dos; reply drafts handed to your own Claude Code, read-only; reminders by voice | ✅ Released 31 December 2026 |
| **0.5** | The core of the memory: tell it something, and see, correct or forget what it knows, in a folder on your Mac. Then Hyper's own agent | ⚪ Planned |
| **0.5.1** | Meetings, easier to start and keep | ⚪ Planned |
| **0.5.2** | The agent goes further: the web, any connector, tickets, mail attachments after asking, and hand-off to your own Claude Code or Codex | ⚪ Planned |
| **0.6** | What uses the memory: answers from it, learning from mail and meetings, and preparing meetings | ⚪ Planned |
| **0.6.1** | After a meeting, as one experience: tickets, sending the notes and what goes to the memory | ⚪ Planned |
| **1.0** | All of the above, stable | ⚪ Planned |
| **After 1.0** | Linux and Windows, local speech models, Microsoft 365, spoken answers, a wake word | ⚪ Ideas |

HyperMe is a personal assistant for daily work, not a coding assistant. What it will not do is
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

[Open an issue](https://github.com/AndresHG/hyperme/issues) to say what you would like HyperMe to do.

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
