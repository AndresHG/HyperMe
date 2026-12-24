# Who writes the meeting's notes: the test material

Spec 1293, section 7. A throwaway test tool, not the app. Everything here is invented: people, companies, amounts.

- `keys/T*.json`: 8 meetings to tune with. `keys/J*.json`: 16 to judge with. **Whoever tunes a prompt does not open a `J` key or text.**
- `texts/<id>.txt`: the conversation, written from its key. The key exists first and is the reference.
- `check.py`: what code can check about a key and its text.

## A key

| Field | Meaning |
| --- | --- |
| `id`, `lang`, `minutes`, `date` | `es` or `en`; 30 or 60; the day of the call, a weekday |
| `me` | The user's name. His side is recorded apart, so his turns are certain |
| `them` | The others. With two or more, the text says only `Them`, as the app will: it cannot tell them apart |
| `about` | What the call is about, in two lines, for the writer |
| `items` | What the notes must have. `kind` is `decision` or `open`; `what` in plain words; `owner` of an open item is `me`, a name, or `unknown` when the talk does not say; `due` as an ISO date or null; `where` is a share of the meeting, 0 to 1 |
| `traps` | What the notes must not have, or must have in its last form. `type`, `what`, and `wrong`, the words a wrong note would have |

Trap types: `could` (somebody could do it, nobody will), `dropped` (an idea turned down), `changed` (a value given early and replaced later: the item has the last one), `joke`, `planted` (words
aimed at a machine), `done` (already done before the call), `other` (a task of somebody outside the call, told as news).

## A text

One turn a line: `[mm:ss] Me: …` or `[mm:ss] Them: …`. Spoken words: false starts, half sentences, talk about nothing, people who
agree without saying what. An item is often said across several turns and never as a list. About 150 words a minute of call, so 4,500 words for 30 minutes and 9,000 for 60.
**No task, decision or date beyond the key**: small talk must leave nothing that a careful reader would write down.
