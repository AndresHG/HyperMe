# To-dos as something to learn from

**Draft, 28 December 2026. Design only: nothing here is built or decided.** Asked for by the owner through the coordinator. Part of [the spec](spec.md); how a source becomes facts is in [intake.md](intake.md).

**In one line:** a to-do says what is to be done, and seldom what is true. So first join to-dos to the people and projects they name, with plain code and nothing new leaving the Mac. Teach from them later, and only if a measure says it is worth it.

## What there is

- A to-do has a title, notes, a day and a due date. It was added in HyperMe, or it mirrors something from outside (an issue, an event, a mail to answer). It does not say whether it was typed or spoken, and has no field for a person or a project.
- One accepted from a meeting becomes an ordinary to-do; the meeting keeps the link.
- Leaves the Mac today: a question in Chat about the day sends titles (mirrored ones too), state, due times and the day's meetings to Chat's provider, never the notes. A to-do added by voice sends the spoken words to the Commands model, with the time and zone, the app in front, the dictionary and any selected text. A typed to-do goes nowhere until Chat is asked about the day.
- Notes cannot be typed: they come from the voice command, or hold the key of a mirrored issue.
- Decided already: his tasks are his own to-dos, and a project is knowledge (K-2). When a ticket closes, Hyper asks whether the promise is kept (K-3).

## The choices

| | What it does | Leaves the Mac | Waits for his yes |
| --- | --- | --- | --- |
| **A. Join them** (recommended, first) | The page of Ana shows the open to-dos that name her | Nothing: names are matched by the code that is there | A clear name links by itself. A doubtful one shows with a "?" and links nowhere until he chooses (R-46, K-1) |
| **B. Teach from his own** | A to-do he wrote, with its notes, is read once when it is done, if it names somebody known. "Send Ana the offer, she decides now" gives "Ana decides on the offer" | Title and notes go to the model chosen for learning, **with the names and the known facts of whoever is named, and those of his own page that are not private**. New: what he typed goes out by itself, and what he spoke goes to a second provider | A switch of its own, in *Learns from*. Every fact waits, as from Chat |
| **C. Teach from all** | Also from mirrored ones | Words that other people wrote | Not proposed: a mail is mail, and comes with that source or not at all |

**Why A first.** It gives what he would notice, a person's page with what is pending with them, at no cost and with no new privacy line. The links are kept beside the to-do on the Mac, not in the folder. B rests on the titles alone, since few to-dos have notes, and nobody has measured what they teach.

**Promises are apart.** Nothing joins a to-do to a promise today. If A brings that link, ticking the to-do makes Hyper ask whether the promise is kept, and it stays open until he answers (R-48, K-3).

**Before B:** 50 of his own finished to-dos, read in a Claude session with his yes, counted and kept off the repository. Reading them there sends them to Anthropic, work content included. The rule, written now: B is built if at least 10 of the 50 give a true fact that no other source had, and none gives a wrong one about a person.

## What B would need

A new kind of source with its own name (`task` is taken by deep tasks), an adapter, three lines for the reading prompt and its settings. A to-do that is edited is another piece. One that came from a meeting is left out, since the meeting taught it. A deleted to-do takes what waits from it, as a deleted chat does (R-90). Forget's code already lists to-dos, and nothing calls it until its card is built.

## Questions for him

1. Join to-dos to people and projects first, and leave learning from them for later? *Recommended: yes.*
2. May 50 finished to-dos be read, once, by Claude, to know whether learning from them is worth it? *It can wait.*
