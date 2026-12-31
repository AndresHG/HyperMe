# HyperMe vision

**Status: from the owner's interview of 22 December 2026** (decisions V-1 to V-14 below), with his
line of 24 December 2026 (V-15) and what he confirmed that day (V-16). This file says where HyperMe
is going and why.
[PRD.md](PRD.md) stays the source of truth for scope and priority, [ROADMAP.md](ROADMAP.md) for
phases and gates, [RELEASES.md](RELEASES.md) for versions. When this file and an older one
disagree, the dated decisions here win and the older one is corrected.

## What HyperMe is

HyperMe is a **personal assistant for your workday that you talk to** (owner, V-1). You talk and it
happens.

"Voice to done" ([PRD](PRD.md) section 2) still describes how it works: you speak and the thing
is done, as text, an answer, an action or a task. "A copilot that learns" describes it too. The
concept behind both is the personal assistant. Its public line is "Tu asistente personal para el
trabajo: lo dices y está hecho" (V-15); the English wording is in [PITCH.md](PITCH.md#one-line).

The owner is realistic about the field: large companies are building personal assistants with far
more people. HyperMe aims at the same idea from a different place: open source, light, native, on
your own keys, with your knowledge kept on your own Mac.

## Talking to Hyper

You hold a key and speak; Hyper answers with text on a card. That stays as it is for now (owner,
V-5), and it comes first (V-16). Spoken answers and a keyless "Hyper, …" wake word are possible
future versions, not planned before 1.0 (V-13).

## For whom

People who work in technology companies, on a Mac: product managers, managers, developers and
data people, **with no group first** (owner, V-2; this replaces "developers first" in
[PRD](PRD.md) Q-4). Their day is meetings, mail, tickets, quick questions and writing, and they can
get their own API keys.

## What it is not

The limits of [PRD](PRD.md) section 8 all stay (owner, V-3). In short: not a chat app for long
conversations, it never codes by itself (it hands coding to the user's own agent), it never
indexes or searches the user's files, and there is no account with us and no telemetry.

## Your day and your meetings

Like a good assistant, Hyper brings you what you need to know before you ask (V-1). It speaks up
at the right moment and leaves the work ready, and **nothing leaves the app without your Enter**
(owner, V-4). Examples the owner gave:

- Before a meeting, a card that prepares it.
- After a meeting, without being asked: the summary, the facts and decisions saved to the
  knowledge base, and the pending tasks proposed for the to-do list.

What exists today: the morning card, "meeting now" nudges, and mail waiting for you (0.2, 0.3).
More of this will come from every side of the product; the other places are still to be defined,
feature by feature.

## The knowledge base

The owner calls a personal knowledge base "super important". It is what turns a fast voice tool
into an assistant that knows you, better every month (V-1).

- **What it holds.** Facts, decisions and data about the user's work, linked to people, companies,
  and topics or projects.
- **Where it lives.** In principle as decided in November: a folder of Markdown files on the
  user's Mac, readable in any editor (Obsidian, for example), one file per person, company or
  topic, with a search index. It is the user's data and leaves the Mac only as context to their
  own providers (V-10). The [people, companies and graph research](research/2026-11-29-entities-and-graph.md)
  and its decisions E-1 to E-12 are the starting point, amended by V-8 and V-9 below.
- **What it is for.** Asking Hyper about it comes first, for certain ("what did we agree with that
  company?"). Better drafts and tickets and meeting preparation matter too, by pulling in only the
  knowledge linked to the person or project at hand, never all of it (V-11). How far that goes
  depends on how the knowledge base is built, so it is decided in its definition.
- **How to build it.** The owner does not know the best way yet: plain files, a graph, links
  between entities. A research thread compared the options and proposed one, reviewed with the
  owner (V-10). Research, functional definition and spec are done (approved 23 December 2026,
  [pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)).
- **When.** Its own version, **0.6, before 1.0** (owner, V-12); its core in 0.5 (owner, 28 December 2026: "Sí, adelántala"). 0.4 (meetings) keeps what 0.6 will
  need.

### Where its knowledge comes from

This is decided **feature by feature**, not by one rule for everything (owner, V-6). What is
decided so far:

| Source | How Hyper learns from it | Decision |
| --- | --- | --- |
| Meetings transcribed by HyperMe | With a switch the user turns on: after the meeting, a model chosen in Settings for its cost and quality extracts facts, decisions and data into the knowledge base. Pending tasks go to the to-do list as proposals, shown apart (for example in their own section, in another colour) until the user accepts or removes each one; the design is to be worked out | V-7 |
| What you tell Hyper (commands, "Hyper, remember …"), Chat, and sessions of the user's own agents (Claude Code, Codex) that Hyper starts | Learns directly, no confirmation | V-8 |
| Mail and calendar | Only what is about work, and through a card the user accepts | V-8 |
| People and companies | Facts are saved by themselves, visible and undoable. A new person or company, or merging two, still waits for a yes, because a mistake about who is who spoils everything after it | V-9 |
| Words and spelling | The dictionary learns from corrections, as today (0.1) | Unchanged |

This changes the earlier rule that nothing is learned without approval ([PRD](PRD.md) 7.5, M-1):
facts now arrive by themselves from the sources above; the approval stays for mail, calendar, new
people and companies, and merges. Ordinary dictation is not a source.

## Direction

The order of versions, with no dates (owner, 9 December 2026: no dates on versions):

| Version | What it brings | What changes for the user |
| --- | --- | --- |
| 0.1 to 0.3 (shipped) | Dictation as good as Wispr Flow; one key for dictation, questions and previewed actions; the to-do list, morning card and nudges; mail triage and draft-only replies; the calendar | You talk and it happens; the day and the mail in the morning |
| 0.4 | Meetings: on-device transcript, "Transcribe?" on a call, notes; deep runs: a reply draft handed to the user's own Claude Code, read-only, result back on a card (owner, 30 December 2026) | A call becomes notes you can keep |
| 0.5 | The core of the knowledge base first; Hyper's own agent for "do something" when no fixed command fits, off by default; the first-run guide; the pill's new animation and Hyper's moves (owner, 30 December 2026) | Hyper gets things done that have no ready command |
| 0.5.1 | Meetings, easier to start and keep, with a local trail of what Meetings decides (owner, 31 December 2026) | A meeting is easy to start and to keep |
| 0.5.2 | The agent's harness first, then web answers, tickets, any connector, attachments after asking, and handing a task, coding included, to the user's own Claude Code or Codex (owner, 31 December 2026) | Hyper does more, and passes real work on |
| 0.6 | The rest of the personal knowledge base: facts, decisions, people, companies and projects, learned from meetings, Hyper, Chat, agent sessions and, with a card, work mail and calendar; used to answer, and to prepare meetings and work | Hyper knows your work, and prepares you with it |
| 0.6.1 | After a meeting, as one experience: tickets, sending the notes, what was said to Hyper during the call, and what goes to the knowledge base (owner, 31 December 2026) | The work that comes out of a meeting is ready |
| 1.0 | 0.1 to 0.6, stable | |
| After 1.0 | All wanted, order open (owner, V-13): full voice (Hyper speaks, keyless "Hyper"); Linux and Windows; a local mode with downloaded models and no keys; more work connectors, Microsoft 365 first | Hyper speaks; more computers and more services |

Deep runs stay in 0.4, as decided on 2 December, for a reply draft only; full delegation, decided
for 0.5 on 21 December, moved out of 0.5 on 30 December and was
numbered 0.5.2 on 31 December 2026.

## How the story is told

The landing page and the README open with the vision: a personal assistant for work, "say it, and
it's done" (V-15). Right below, what works today: fast dictation, voice commands, the to-do list,
mail and the calendar. That it learns is told there too, as what comes. Only what exists is
promised, as the [claims ledger](PITCH.md#claims-ledger) requires (owner, V-14). The rewrite of both
comes after the knowledge-base definition (V-14), unless the owner approves a new README opening
before. Proposed, not decided by him: open source stays among the first things said.

## Decisions of 22 December 2026

| ID | Question | Decision |
| --- | --- | --- |
| V-1 | What HyperMe is | A personal assistant; "voice to done" and "a copilot that learns" both describe it; the public name and line go to branding |
| V-2 | For whom | People in tech companies on a Mac, no group first (replaces "developers first", Q-4) |
| V-3 | What it is not | All the non-goals of PRD section 8 stay |
| V-4 | What Hyper does before you ask | Tell and prepare; nothing leaves without Enter; more places defined feature by feature |
| V-5 | How you talk to it | Key and text for now; spoken answers and a wake word are future |
| V-6 | What it picks up from your work | Decided feature by feature |
| V-7 | After a meeting | A switch; a model chosen for cost and quality extracts facts, decisions and data; pending tasks arrive as proposals to accept or remove |
| V-8 | Sources | Meetings, what you tell Hyper, Chat and agent sessions without confirmation; work mail and calendar through a card |
| V-9 | People and companies | Facts save themselves; a new person or company, or a merge, waits for a yes |
| V-10 | Storage and design | Markdown folder on the Mac in principle; research the best build (graph or not, links) and review it with the owner |
| V-11 | First use | Asking it; better work and meeting prep with only the relevant knowledge, settled in the definition |
| V-12 | When | 0.6, before 1.0. Amended: its core opens 0.5 (owner, 28 December 2026: "Sí, adelántala") |
| V-13 | Deep runs, after 1.0 | Deep runs 0.4 and delegation 0.5 unchanged; after 1.0 all four directions wanted, order open. Amended: delegation moved out of 0.5 on 30 December and was numbered 0.5.2 on 31 December 2026 |
| V-14 | The story | Open with the vision, then what works today; claims only when earned; the name in branding |

## Decisions of 24 December 2026

| ID | Question | Decision |
| --- | --- | --- |
| V-15 | The public line | "Tu asistente personal para el trabajo: lo dices y está hecho", chosen by button from three. That it learns is told right below, as what comes. It replaces "the open-source voice copilot for your workday" as headline. Settles the line V-1 and V-14 left to branding |
| V-16 | What leads | Talking to Hyper comes first; the other decisions of 22 December stand |

Branding for now is only this: what HyperMe is, where it goes and the pitch. The logo
and the avatar stay as they are, and that work is paused (owner, 24 December 2026).

The word that came through dictation as "Netspace" in the owner's request: he said it does not
matter, so it is dropped.

## Next

1. Done: research on the best way to build the knowledge base (files, graph, entity links,
   retrieving only what is relevant), with a proposal reviewed with the owner.
2. Done: the knowledge base's functional definition and spec (approved 23 December 2026,
   [pull request #1228](https://github.com/AndresHG/HyperMe/pull/1228)).
3. A deep dive per version: 0.4, 0.5, 0.6.
4. The landing page, told as above. The English line and the README's opening are approved
   ([PITCH.md](PITCH.md#one-line)).
