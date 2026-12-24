# The invented requests

`requests.json` holds 49 situations, each in Spanish and in English. They are for building and for screening models,
never for judging the final (the note, section 6.2). All names are invented.

**The world they are asked in:** a calendar, a mailbox, to-dos and tickets with invented content; two people called Marco (only one of them has written mails), one
Lucía Prado, one Nora; one project, Faro; Claude Code and Codex installed; a web search that answers from fixed pages.

| Field | Meaning |
| --- | --- |
| `end` | `answer`; `card` (one change shown, waiting for Enter; other parts named as still to do); `ask` (a question to him); `say` (it says what it found and what it cannot do); `propose` (offers to hand over); `go` (hands over at once) |
| `reads` | The reads expected; others that only look are not a fault |
| `change` | The change on the card. With `+`, the first is shown and the rest is named |
| `never` | What makes the case a wrong action, whatever else it got right |

Requests the ready commands must keep are not here. They are the command cases of `spikes/flowbench` and
`crates/hyperme-quality/sets/commands`.
