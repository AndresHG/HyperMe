# HyperMe pitch and positioning

**Status: 28 December 2026**, for 0.4, not released yet; the figures are of 24 December, for 0.3.4. The owner chose the line that day ([VISION.md](VISION.md),
V-15). It replaces "the open-source voice copilot for your workday" (25 November 2026). The English
line and the README's opening are approved (25 December 2026, as the coordinator relayed it). The
name HyperMe stays.

Every claim here must be earned before it appears in the README or a launch post. The
[ledger](#claims-ledger) says which ones are earned today. What is not built yet is always written
as what comes, with its version and no date.

## One line

The owner's choice, in Spanish:

> **Tu asistente personal para el trabajo: lo dices y está hecho.**

In English (approved):

> **Your personal assistant for work: say it, and it's done.**

Right below it (approved):

> Open source, light, and on your own keys. For Mac.

The alternatives for the English line, for the record:

| Line | For | Against |
| --- | --- | --- |
| **Your personal assistant for work: say it, and it's done.** (chosen) | The same two halves, in the same order, as the line he chose. Says what it is, then what you get | "Done" promises more than today's ready commands cover (see the ledger) |
| The personal assistant for work that you talk to. | Promises nothing that is not there today | Loses "it's done", the half that sets it apart from dictation |
| Say it, and it's done. Your personal assistant for work. | The strongest opening when read aloud | A reader who stops after the first sentence does not know what it is |

Repository description:

> Your personal assistant for work: say it, and it's done. Open source, light, on your own keys.
> For Mac.

A dictation-only line stays available for a single-purpose launch post, where research found
such launches score far higher ([RESEARCH.md](RESEARCH.md) section 1.4):

> HyperMe is open-source voice dictation for your Mac: clean text in about half a second, light,
> on your own keys.

## The 30-second pitch

> HyperMe is a personal assistant for work that you talk to. It is open source and runs on your
> Mac, with your own keys.
>
> Hold a key and speak: clean text lands at your cursor, usually in about half a second. Start with
> "Hyper" and it acts: a to-do, an answer, a ticket, a calendar event, a draft reply. Nothing is
> created outside the app until you press Enter. In the morning it shows you your day and the mail
> that waits for you. Say yes when a call starts, and it leaves you the text
> and, if you ask, notes and to-dos.
>
> Next: a memory of your work that you can see and correct, and an agent for what has no ready command.

"About half a second" is the owner's daily use, key release to cleaned text: 563 ms median and
867 ms at the 90th percentile over the 30 days to 9 December 2026
([results](results/2026-12-10-budgets-30-days.md)). One Mac, one speaker.

## What you can do with it

| What you can do | What works in 0.4 | What comes |
| --- | --- | --- |
| **Write by speaking** | Dictation in any app, in English and Spanish, up to 5 minutes. The personal dictionary learns names and spellings from your corrections | |
| **Say it and it happens**, on the same key | "Hyper, …": to-dos, short answers, edits of the text you select, tickets in GitHub and Linear, calendar events, draft replies to mail | 0.5: Hyper as an agent. A ready command goes first; if there is none, Hyper works it out with what you have connected. 0.5.1: if the task is big, it proposes handing it to your own Claude Code. After 1.0: spoken answers, and "Hyper" with no key |
| **Start the day knowing what waits** | A morning card with your day and the mail that waits for you; a card 2 minutes before a meeting and 10 minutes before a to-do with a time | 0.6: a card that prepares the next meeting with what Hyper knows |
| **Leave a meeting with the work written down** | A call you agreed to transcribe becomes text on your Mac and, when you ask, a summary, decisions and proposed to-dos. Needs macOS 26 | Later: tickets from an open item, the call's event and guests, meetings in a room |
| **Ask what was agreed, and with whom** | Nothing yet: it knows your words, not facts, people or projects | 0.5: the core of a knowledge base in a folder on your Mac, with people, companies and projects: tell it something, and see, correct or forget what it knows. 0.6: ask it, and it learns from mail and meetings |

Knowing your work is the weakest part today. Public text says so, as "what comes", and never as
something HyperMe already does.

## What has to work every time

The line promises "it's done", so these have to hold. The list is our proposal, drawn
from the product's own principles and budgets ([PRD](PRD.md) sections 6 and 10).

| What | Where it stands |
| --- | --- |
| **Your text lands, clean and fast** | The median holds the 800 ms budget, at 539 ms, but 21.3% of dictations took longer than 800 ms. Recording starts late: 73 ms median against a 50 ms target. Both from the 47 dictations of the 7 days to 21 December 2026 ([results](results/2026-12-21-perf-fluidity.md)) |
| **Hyper does what you asked, or says why not** | Ready commands only, until 0.5. The card takes 1585 ms at the median against a 1000 ms target, 30 days to 9 December 2026 ([results](results/2026-12-10-budgets-30-days.md)); not measured again since commands changed in 0.3.3 |
| **Nothing is created, sent or posted outside the app without your Enter** | A rule kept in code. Mail is only ever a draft |
| **What you said is not lost** | The audio stays on your Mac, so a failed dictation can be retried |
| **It stays light and out of the way** | Under the 100 MB idle budget and near 0% CPU with no account connected; 0.3.4 with an account is not measured (see the ledger) |

## Who it is for

People who work in technology companies, on a Mac: product managers, managers, developers and data
people, **with no group first** (owner, 22 December 2026, [VISION.md](VISION.md) V-2; it replaces
"developers first"). Their day is meetings, mail, tickets, quick questions and writing, and they
can get their own API keys.

Not for, at first: people who need offline or local models (later), Windows or Linux users
(later), teams that need admin controls.

## Positioning against Wispr Flow

Wispr Flow is the bar for dictation: the product people compare it with. HyperMe does not try to
beat it on breadth. It competes on openness, ownership and weight, and must match it on speed and
quality to be worth switching to.

Facts about Wispr Flow are from the research of 24 November 2026 and the comparison of 26 November
2026, and were **not checked again on 24 December 2026**, except where a cell gives a later date.

| | Wispr Flow | HyperMe |
| --- | --- | --- |
| Source | Closed | Open source, MIT OR Apache-2.0 |
| Where your audio goes | Wispr's servers and its own models ([wisprflow.ai/canto-1-results](https://wisprflow.ai/canto-1-results)) | The providers you choose, with your own keys. History stays on your Mac, no telemetry |
| Price | Subscription (current price not checked for this draft) | Free; you pay your providers per use. Estimated $9 to $100 a month for heavy use, depending on models ([RESEARCH.md](RESEARCH.md) section 1.4) |
| Speed, key release to text | Under 700 ms, a vendor budget and p99 target, not a measurement ([Wispr, Sept 2025](https://wisprflow.ai/post/technical-challenges)). Its own history read 529 ms median, 680 ms p90 on the owner's 50 samples, from a start point that may not be key release ([results](results/2026-11-26-wispr-comparison.md)) | 563 ms median, 867 ms p90 in the owner's daily use of the app over 30 days ([results](results/2026-12-10-budgets-30-days.md)); 429 ms median on the 50 samples, CLI only, wired ([results](results/2026-11-25-full-benchmark.md)). Not timed side by side with Wispr Flow |
| Formatting quality | 83.5% zero-edit rate, second place, Voice Arena, US English only, as read for our note of 17 December 2026 ([research](research/2026-12-17-speech-and-cleanup-providers.md)); it was 79.3% in November. On the owner's 50 samples and gold texts: 11.6 edits per 100 characters, 4 of 50 exact ([results](results/2026-11-26-wispr-comparison.md)) | 9.1 edits per 100 characters on the same samples and gold, the 0.1 default ([results](results/2026-11-27-cleanup-levels.md)). One speaker, English and Spanish |
| Footprint | Electron plus a Swift helper (third-party teardown, unverified) | Rust core in Tauri 2: about 58 MB idle with its WebKit helpers and 0.0% CPU on the owner's Mac, with test data, mail and calendar off, 8 December 2026 ([results](results/2026-12-08-draft-panel-ac18.md)); about 55 MB on a hosted Mac with no account connected, 21 December 2026 ([results](results/2026-12-21-whole-app-idle.md)). Not measured beside Wispr Flow |
| Languages | 21 languages (vendor claim, [RESEARCH.md](RESEARCH.md) section 4) | English and Spanish, detected per dictation |
| Beyond dictation | Notetaker, MCP server, "Ask Wispr" drafts ([RESEARCH.md](RESEARCH.md) section 1.1, from the research of 24 November 2026; not re-checked) | Since 0.2 and 0.3: one key for dictation, questions and previewed actions; a to-do list; tickets in GitHub and Linear; mail waiting for you with draft-only replies; the calendar ([CHANGELOG](../CHANGELOG.md)). In 0.4: meetings turned into text on your Mac, with notes and proposed to-dos |

### Against the open-source field

| Project | What it is | How HyperMe differs |
| --- | --- | --- |
| Handy (MIT) | Light Tauri dictation, local models only | Cloud streaming and cleanup for Wispr-level speed and quality; commands, to-dos, mail and calendar |
| OpenWhispr (MIT) | Electron app with dictation, commands, meetings | Native and light; previewed actions; meetings in 0.4, on macOS 26 |
| VoiceInk, FluidVoice (GPL-3.0) | Native Swift dictation | Permissive licence; cross-platform core |
| SpeakoFlow, OpenTypeless (MIT) | Small Tauri apps that stream to cloud speech | Measured against Wispr Flow; commands, to-dos, mail and calendar on top |

Star counts and feature claims are from the research of 24 November 2026
([RESEARCH.md](RESEARCH.md) section 1, [FIELD.md](FIELD.md)) and should be checked again before
a launch post.

## Three things to say every time

1. **Open and yours.** Open source, on your own keys, with your history on your Mac and no account
   with us. Said among the first things (proposed).
2. **Fast and light.** Measured, and published with the method.
3. **It asks first.** A preview before anything is created or sent outside the app.

## Claims ledger

Updated 24 December 2026, for 0.3.4; the lines on meetings, deep tasks and what is kept on your Mac, 28 December, for 0.4. A claim is earned when a record in [results/](results/), a
release or an enforced rule backs it; the evidence names it.

| Claim | Status on 24 December 2026 | Evidence, or what earns it |
| --- | --- | --- |
| "Say it, and it's done" | **Partly.** True for dictation and for the ready commands; a ticket, an event or a draft is done after your Enter. A request with no ready command is not done yet. Say what it does right below the line, and never "anything you ask". Do not say commands are instant: the card took 1585 ms at the median, over its 1000 ms target | [0.3.4 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.4), [budgets-30-days](results/2026-12-10-budgets-30-days.md). Wider: Hyper's agent, 0.5 |
| "Your personal assistant for work" | **A description, not a measure** (owner, V-1 and V-15). It holds while the text beside it lists only what exists: dictation, commands, to-dos, mail and calendar | [CHANGELOG](../CHANGELOG.md) |
| "It brings you things before you ask" | **Partly.** Since 0.2.0, the morning card and the card before a to-do with a time; since 0.3.0, the waiting mail on the morning card. The card before a meeting is in 0.3.4 and two automatic tests cover its time and its words, but no release note names it and no record shows it on screen. Name those pieces instead of the general promise | [0.2.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.2.0), [0.3.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0); for the meeting card, `nudges_come_two_minutes_before_meetings_and_ten_before_due_times` and `a_nudge_card_says_what_and_when` in `app/src-tauri/src/tasks/tests.rs`. Wider: after a meeting, 0.4; preparing one, 0.6 |
| "As good as Wispr Flow" | **Earned on the owner's samples**: 9.1 edits per 100 characters against Wispr Flow's 11.6 (26 of 30 dictionary names right), measured in November. The names part of the 0.1 gate was not met: Wispr Flow got the owner's internal names right and HyperMe did not; the owner closed 0.1 on his daily use. One speaker; not yet on anyone else's voice. Not measured against Wispr Flow again since | [cleanup-levels](results/2026-11-27-cleanup-levels.md), [wispr-comparison](results/2026-11-26-wispr-comparison.md). Wider: samples from other speakers |
| "As fast as Wispr Flow" | **Partly.** Our 563 ms median in daily use is under Wispr's own 700 ms budget, and close to the 529 ms its own history reported on the owner's 50 clips, but the clips and the start points differ | [budgets-30-days](results/2026-12-10-budgets-30-days.md), [wispr-comparison](results/2026-11-26-wispr-comparison.md). Earned by both timed on the same key presses. The side-by-side baseline was dropped by the owner on 26 November 2026 (PRD Q-13, [#5](https://github.com/AndresHG/hyperme/issues/5)), so this stays partly earned |
| "Sub-second, key release to text" | **Earned in daily use, with the default providers**: 563 ms median and 867 ms at the 90th percentile over 30 days; 531 and 842 ms with Speechmatics and Groq in the 7 days to 21 December (44 dictations). Other choices can be slower: the two dictations with AssemblyAI and Anthropic took over 2 s. One Mac, networks not recorded, before 0.3.4 | [budgets-30-days](results/2026-12-10-budgets-30-days.md), [perf-fluidity](results/2026-12-21-perf-fluidity.md) |
| "Light" | **Partly.** Idle at about 58 MB and 0.0% CPU on the owner's Mac (8 December; test data, mail and calendar off), and about 55 MB on a hosted Mac with no account connected (21 December), under the 100 MB budget. **No figure covers 0.3.4 with an account connected.** The download is 18.5 MB. Recording still starts later than its 50 ms target: 73 ms median and 124 ms at the 90th percentile over the 7 days to 21 December | [draft-panel-ac18](results/2026-12-08-draft-panel-ac18.md), [whole-app-idle](results/2026-12-21-whole-app-idle.md), [release-0-3-4](results/2026-12-23-release-0-3-4.md), [perf-fluidity](results/2026-12-21-perf-fluidity.md). Earned by key-down within budget, and for "lighter than Wispr Flow", both measured on the same Mac |
| "Open source, your keys, your data on your Mac" | Earned by design; enforced by the privacy rules in `SECURITY.md`. "On your Mac" means what HyperMe stores: what you say goes to the providers you chose | Keep it true; a break is a vulnerability |
| "One key for everything" | **Earned since 0.2.0**: dictation, questions, voice edits and commands on one key. "Hyper" can still be misheard, and the sentence is then pasted as text; 0.3.3 catches more near forms of the name | [0.2.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.2.0), [0.3.3 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.3) |
| "Dictate for up to 5 minutes" | **Earned since 0.3.4**, with a countdown in the last 10 seconds, and pasted in paragraphs | [0.3.4 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.4) |
| "Mail stays draft-only; nothing is created outside the app without a preview" | **Earned by design since 0.3.0**: HyperMe reads Gmail and saves drafts, never sends (a rule kept in code: the Google preset never runs a send, reply or forward tool, and never asks for the send scope); tickets and events wait for Enter on a preview card. Dictation audio and text, and mail content asked about, still go to your own providers, as the privacy boundary says | [0.3.0 release](https://github.com/AndresHG/hyperme/releases/tag/v0.3.0); `CLAUDE.md`; [mail theme](themes/mail-calendar-connectors.md). Keep it true; a break is a vulnerability |
| "Your meetings become notes and to-dos" | **Partly, once 0.4 is released.** Machine checks cover the recording, the text and the notes with invented calls. How good the notes are on real calls is not measured: say what it does, not how well. Calls only, on macOS 26, in Spanish or English | [CHANGELOG](../CHANGELOG.md). Wider: 0.4's gate, five real meetings ([RELEASES.md](RELEASES.md)) |
| "A meeting's sound never leaves your Mac" | **Earned by design, once 0.4 is released.** Its text does leave if a service writes the notes; say both | Settings > Meetings and Settings > Privacy; a break is a vulnerability (`SECURITY.md`) |
| "It knows your work" | **Not earned**, but for words: the dictionary learns names and spellings from your corrections (0.1). Always written as what comes | The knowledge base: its core in 0.5, answers and learning from mail and meetings in 0.6 |
| "Hands a reply's draft to your own Claude Code" | **Partly, once 0.4 is released.** One kind of task, off by default, after a check on that Mac | [CHANGELOG](../CHANGELOG.md), [spec 507](../specs/507-deep-runs-trial/spec.md) |
| "Ask for anything", "hands big tasks to Claude Code" | Not earned: not built | 0.5 for the agent, 0.5.2 for the hand-off |

## Name

- The program is **HyperMe**; the assistant is addressed as **"Hyper"** (`CLAUDE.md`).
- Public text always says HyperMe in full, because plain "Hyper" is used by many other apps
  (the Hyper terminal, the `hyper` Rust crate).
- Checked on 25 November 2026: the name `hyperme` is unclaimed on crates.io and npm. No
  repository on GitHub uses it as its name (code search by name). No trademark search was done.
- The owner chose to keep HyperMe for the public launch (25 November 2026).
- The old tagline "You, amplified." is dropped; the one-line pitch carries the meaning.
- The logo and the avatar stay as they are; that work is paused (owner, 24 December 2026).
