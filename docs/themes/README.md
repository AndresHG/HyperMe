# Themes: the context of each big area, in a file

HyperMe is built by one coordinator session and short threads
([how we build](../research/2026-12-08-how-we-build.md), adopted by the owner on 8 December 2026).
No session is kept alive to remember an area. What a session needs to know about an area is in
its theme file here, so any thread can pick a theme up and none has to be asked.

| Theme | File |
| --- | --- |
| Dictation and speech | [dictation-speech.md](dictation-speech.md) |
| Commands and the router | [commands-router.md](commands-router.md) |
| Hyper, the panel and the look | [hyper-panel-look.md](hyper-panel-look.md) |
| Mail, calendar and connectors | [mail-calendar-connectors.md](mail-calendar-connectors.md) |
| Tasks and Home | [tasks-home.md](tasks-home.md) |
| Platform, build and tests | [platform-build-tests.md](platform-build-tests.md) |
| Deep runs and agents | [deep-runs-agents.md](deep-runs-agents.md) |
| Meetings | [meetings.md](meetings.md) |
| Knowledge base | [knowledge-base.md](knowledge-base.md) |

## The fixed sections

Every theme file has these six sections, with these headings, in this order
(`scripts/check-structure.sh` checks it):

1. **What it is**: the area in a few lines, what belongs to it and what belongs to a neighbour.
2. **Decisions**: what the owner decided, each with its date and his words where they are
   recorded, and a link to where it is written in full.
3. **Rules**: how work in this area is done, where no spec or check says it yet.
4. **Open questions**: what is not decided or not verified, each with its issue, its card in
   the [decision queue](../DECISION_QUEUE.md), or the document that records it as open.
5. **Budgets**: the numbers the area must keep, and how each is measured.
6. **Links**: its specs, research, results and open issues.

## How a theme file is kept

- **A map, not a second spec.** One to two screens. Link to the spec, the issue or the script;
  do not copy it. If a section grows, the detail belongs in a spec, a script or a test.
- **A rule lives in one theme file.** If two themes need it, one holds it and the other links.
  Rules for every area stay in [CLAUDE.md](../../CLAUDE.md).
- **Where a rule can be a check, make it a check** and replace the line here with a link to it.
- **A thread reads the theme file and its issue, does the work, and updates the file in the
  same pull request**: a decision made, a question answered, a rule learned.
- **The owner's answer goes in with its date and his words**, so no question is asked twice.
- **No private text**: no real mail, transcript, name or employer, here as anywhere in the
  repository. Examples are invented.

## The owner's feedback list

The owner's feedback list is kept in the coordinator's private notes (the memory note named
`owner-feedback-notepad`), outside this repository on purpose: it holds his own words, and the
repository is public. He started it on 17 December 2026; the coordinator hands its items out in order. A theme file
may name an item on it, never copy it. A thread that needs an item asks the coordinator.

The gates that read these files are defined in [`.claude/agents/`](../../.claude/agents):
architect, critic, design and verifier.
