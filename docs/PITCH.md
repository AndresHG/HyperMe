# HyperMe pitch and positioning

**Status: 25 November 2026.** The owner chose to lead with the full copilot, and to keep the
name HyperMe for the public launch. Brought up to what 0.3.0 does on 12 December 2026
([#893](https://github.com/AndresHG/hyperme/issues/893)); the headline, the name and the
positioning are unchanged, and the brand work may retouch them. It builds on
[RESEARCH.md](RESEARCH.md) section 3, which it replaces as the place to edit the pitch.

Every claim here must be earned before it appears in the README or a launch post. The ledger at
the end says which ones are earned today.

## One line

> **HyperMe: the open-source voice copilot for your workday.**

The headline leads with the full copilot (owner, 25 November 2026). The README says in its first
paragraphs that it starts with dictation. Since 0.3.0 voice commands, the to-do list, mail and
the calendar exist too; meetings and memory do not yet. Repository description:

> The open-source voice copilot for your workday. Starts with dictation as fast as Wispr Flow;
> light, on your own keys.

"As fast as Wispr Flow" is only partly earned: no side-by-side timing exists (see the
[ledger](#claims-ledger)). Until it is, public text says what was measured instead.

A dictation-only line stays available for a single-purpose launch post, where research found
such launches score far higher ([RESEARCH.md](RESEARCH.md) section 1.4):

> HyperMe is open-source voice dictation for your Mac: as fast as Wispr Flow, light enough to
> forget it is running, on your own keys.

## Elevator pitch (about 30 seconds)

> You talk three times faster than you type. Wispr Flow proved that a hotkey, your voice and a
> bit of cleanup beat the keyboard for most of what you write, from chat messages to prompts for
> coding agents. But it is closed, it runs on its vendor's servers, and you pay a subscription
> for it.
>
> HyperMe does the same in a small native app you can read: hold a key, speak in English or
> Spanish, and clean text lands at your cursor in under a second. It streams to the speech and
> language models you choose, with your own keys, and keeps your data on your Mac. Then the same key
> becomes a copilot: "Hyper, create a ticket for this", short answers, your to-dos, your calendar,
> and draft replies to your mail. Next, your meetings turned into tasks.

"Under a second" is the owner's daily use: 563 ms median and 867 ms at the 90th percentile from
key release to cleaned text, over the 30 days to 9 December 2026
([results](results/2026-12-10-budgets-30-days.md)). One Mac, one speaker.

## The vision (two sentences)

> HyperMe is one small pill for everything you say at work. Hold a key and your words land as
> clean text in any app; your meetings become tasks, your agents take orders, and it knows you
> better every day, on your own keys and your own disk.

"Knows you better every day" stays out of the README until a memory design exists
([RESEARCH.md](RESEARCH.md) section 3).

## Who it is for first

Decided by the owner on 26 November 2026 ([PRD](PRD.md) section 3, Q-4): people who work in
technology companies, on a Mac, developers first, because they dictate all day into coding agents
and chat, already use GitHub and can get their own API keys. In the one thread with usage
reports, commenters described thousands of dictated prompts, mostly into coding agents
([RESEARCH.md](RESEARCH.md) section 2).

Not for, at first: people who need offline or local models (later), Windows or Linux users
(later), teams that need admin controls.

## Positioning against Wispr Flow

Wispr Flow is the bar: the product people compare dictation with. HyperMe does not try to beat it
on breadth. It competes on openness, ownership and weight, and must match it on speed and
quality to be worth switching to.

| | Wispr Flow | HyperMe |
| --- | --- | --- |
| Source | Closed | Open source, MIT OR Apache-2.0 |
| Where your audio goes | Wispr's servers and its own models ([wisprflow.ai/canto-1-results](https://wisprflow.ai/canto-1-results)) | The providers you choose, with your own keys. History stays on your Mac, no telemetry |
| Price | Subscription (current price not checked for this draft) | Free; you pay your providers per use. Estimated $9 to $100 a month for heavy use, depending on models ([RESEARCH.md](RESEARCH.md) section 1.4) |
| Speed, key release to text | Under 700 ms, a vendor budget and p99 target, not a measurement ([Wispr, Sept 2025](https://wisprflow.ai/post/technical-challenges)). Its own history read 529 ms median, 680 ms p90 on the owner's 50 samples, from a start point that may not be key release ([results](results/2026-11-26-wispr-comparison.md)) | 563 ms median, 867 ms p90 in the owner's daily use of the app over 30 days ([results](results/2026-12-10-budgets-30-days.md)); 429 ms median on the 50 samples, CLI only, wired ([results](results/2026-11-25-full-benchmark.md)). Not timed side by side with Wispr Flow |
| Formatting quality | 79.3% zero-edit rate, Voice Arena, US English only ([voicearena.com](https://voicearena.com/dictation-bench)). On the owner's 50 samples and gold texts: 11.6 edits per 100 characters, 4 of 50 exact ([results](results/2026-11-26-wispr-comparison.md)) | 9.1 edits per 100 characters on the same samples and gold, the 0.1 default ([results](results/2026-11-27-cleanup-levels.md)). One speaker, English and Spanish |
| Footprint | Electron plus a Swift helper (third-party teardown, unverified) | Rust core in Tauri 2: about 58 MB idle with its WebKit helpers, 0.0% CPU ([results](results/2026-12-08-draft-panel-ac18.md)). Not measured beside Wispr Flow |
| Languages | 21 languages (vendor claim, [RESEARCH.md](RESEARCH.md) section 4) | English and Spanish, detected per dictation |
| Beyond dictation | Notetaker, MCP server, "Ask Wispr" drafts ([RESEARCH.md](RESEARCH.md) section 1.1, from the research of 24 November 2026; not re-checked) | Since 0.2 and 0.3: one key for dictation, questions and previewed actions; a to-do list; tickets in GitHub and Linear; mail waiting for you with draft-only replies; the calendar ([CHANGELOG](../CHANGELOG.md)). Meetings planned for 0.4 ([RELEASES.md](RELEASES.md)) |

### Against the open-source field

| Project | What it is | How HyperMe differs |
| --- | --- | --- |
| Handy (MIT) | Light Tauri dictation, local models only | Cloud streaming and cleanup for Wispr-level speed and quality; commands, to-dos, mail and calendar |
| OpenWhispr (MIT) | Electron app with dictation, commands, meetings | Native and light; previewed actions; no meetings yet |
| VoiceInk, FluidVoice (GPL-3.0) | Native Swift dictation | Permissive licence; cross-platform core |
| SpeakoFlow, OpenTypeless (MIT) | Small Tauri apps that stream to cloud speech | Measured against Wispr Flow, then a copilot on top |

Star counts and feature claims are from the research of 24 November 2026
([RESEARCH.md](RESEARCH.md) section 1, [FIELD.md](FIELD.md)) and should be checked again before
a launch post.

## Three things to say every time

1. **Fast.** Sub-second from key release to text, measured and published with the method.
2. **Light and open.** A small native app you can read, under your own keys, your data on your Mac.
3. **More than dictation.** The same key answers, edits, files tickets, keeps your to-dos and
   drafts your replies, with a preview before anything is created or sent outside the app.

## Claims ledger

Updated 12 December 2026, for 0.3.0. A claim is earned when a record in [results/](results/), a
release or an enforced rule backs it; the evidence names it.

| Claim | Status on 12 December 2026 | Evidence, or what earns it |
| --- | --- | --- |
| "As good as Wispr Flow" | **Earned on the owner's samples**: 9.1 edits per 100 characters against Wispr Flow's 11.6 (26 of 30 dictionary names right). The names part of the 0.1 gate was not met: Wispr Flow got the owner's internal names right and HyperMe did not; the owner closed 0.1 on his daily use. One speaker; not yet on anyone else's voice | [cleanup-levels](results/2026-11-27-cleanup-levels.md), [wispr-comparison](results/2026-11-26-wispr-comparison.md). Wider: samples from other speakers |
| "As fast as Wispr Flow" | **Partly.** Our 563 ms median in daily use is under Wispr's own 700 ms budget, and close to the 529 ms its own history reported on the owner's 50 clips, but the clips and the start points differ | [budgets-30-days](results/2026-12-10-budgets-30-days.md), [wispr-comparison](results/2026-11-26-wispr-comparison.md). Earned by both timed on the same key presses. The side-by-side baseline was dropped by the owner on 26 November 2026 (PRD Q-13, [#5](https://github.com/AndresHG/hyperme/issues/5)), so this stays partly earned |
| "Sub-second, key release to text" | **Earned in daily use**: 563 ms median, 867 ms at the 90th percentile, on one Mac (networks not recorded) | [budgets-30-days](results/2026-12-10-budgets-30-days.md) |
| "Light" | **Partly.** Idle about 58 MB and 0.0% CPU, under the 100 MB budget. Key-down to recording misses its 50 ms target (83 ms median, a quarter of presses over 150 ms) | [draft-panel-ac18](results/2026-12-08-draft-panel-ac18.md), [budgets-30-days](results/2026-12-10-budgets-30-days.md). Earned by key-down within budget, and for "lighter than Wispr Flow", both measured on the same Mac |
| "Open source, your keys, your data on your Mac" | Earned by design; enforced by the privacy rules in `SECURITY.md` | Keep it true; a break is a vulnerability |
| "One key for everything" | **Earned since 0.2.0**: dictation, questions, voice edits and commands on one key. "Hyper" is sometimes misheard, and the sentence is then pasted as text (a known issue of 0.3.0) | [0.2.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.2.0) |
| "Mail stays draft-only; nothing is created or sent outside the app without a preview" | **Earned by design since 0.3.0**: HyperMe reads Gmail and saves drafts, never sends (a rule kept in code: the Google preset never runs a send, reply or forward tool, and never asks for the send scope); tickets and events wait for Enter on a preview card. Dictation audio and text, and mail content asked about, still go to your own providers, as the privacy boundary says | [0.3.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0); `CLAUDE.md`; [mail theme](themes/mail-calendar-connectors.md). Keep it true; a break is a vulnerability |
| "Your meetings become tasks" | Not earned: no meetings yet | 0.4 |
| "Knows you better every day" | Not earned; no design | Memory, after 1.0; keep out of public text until then |

## Name

- The program is **HyperMe**; the assistant is addressed as **"Hyper"** (`CLAUDE.md`).
- Public text always says HyperMe in full, because plain "Hyper" is used by many other apps
  (the Hyper terminal, the `hyper` Rust crate).
- Checked on 25 November 2026: the name `hyperme` is unclaimed on crates.io and npm. No
  repository on GitHub uses it as its name (code search by name). No trademark search was done.
- The owner chose to keep HyperMe for the public launch (25 November 2026).
- The old tagline "You, amplified." is dropped; the one-line pitch carries the meaning.
