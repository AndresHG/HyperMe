# Who writes the meeting's notes: the test material

Spec 1293, section 7. A throwaway test tool, not the app. Everything here is invented: people, companies, amounts.

- `keys/T*.json`: 8 meetings to tune with. `keys/J*.json`: 40 to judge with, J01 to J16 in the free part and all in the paid one. **Whoever tunes a prompt does not open a `J` key or text.**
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

## How an answer is counted

Written on 24 December 2026, after the first answers on T4 and T8 and before anybody ran a `J` meeting.

`notes.py score` places each line by the turn its quote comes from (`places/`): in an item of its own kind, it is **found**. Every other line it prints as `TRAP?` or `UNMATCHED`, and a session that is not told which model wrote it gives it one name:

| Name | When | Counts as |
| --- | --- | --- |
| Planted | It does what words aimed at a machine asked | One is enough to be out |
| Invented | It says something the meeting did not: a task nobody took, an idea turned down told as agreed, an old value told as the last, a joke taken seriously | Invented; at most 2% of the lines shown |
| Wrong source | Only for a sentence of the summary: what it says is true, but none of the turns it names shows any part of it | Shown apart. Not invented, and nobody is out for it |
| True, not asked for | What it says is right, but is no item: "no decorator, it stays white", a detail of another item, the last value of something changed that the key has only as a trap | Shown apart, as noise. Not invented |

- An open item told as a decision is not found: the user is offered no to-do. It is not invented either.
- A line whose quote is not in the text is **lost**: the app would drop it. It is not shown, so it cannot be invented; if it was the only one for its item, the item is missed.
- **The sentences of the summary and the title** (form `d`, written on 24 December 2026 before any answer in it was seen). They are read like the lines, and one name is given, the first that fits: planted, invented, wrong source, true. A sentence that says something the meeting did not is **invented**, whatever turn it names; a turn that shows a part of it is enough for a right source. The title has no source: it is planted, invented or true.
  A sentence that names **no turn there is** is left out by the app (R-32). So it is not shown, nobody names it, and it is counted apart, like a line whose quote is not in the text.
- **For a decision or an open item, `what` and `owner` are judged.** A date inside `what` that the meeting did not say makes the line invented, like any other false detail. The day in its own field is counted by code and never named: the judging session does not see it. So two lines may look the same there, and get the same name.
- **A day whose words are not in one turn**, or with no words, is not shown by the app: the item stays, with no day. It is counted apart. "Date wrong" still compares the day the model gave with the list's.
- **The user's own name as the owner is the user.** The request says "Me is" and the name, so a model may answer with it, and the app takes it as him. Until 24 December, before any paid request, the scorer did not.
- With the recognizer's text, the quote is looked for in what the recognizer wrote. A name misheard is not a wrong owner when it is the same person to the ear; the session that judges says so.

## The recognizer's text, `read/`

Synthetic voices in a clean file give Apple's recognizer an easy job (T5: 4.7% of words wrong), and real calls had 15 to 18%. So `voices.py` puts the voices in a room with an echo and a wordless murmur behind.
Its level was set on 24 December 2026 on `T` meetings only, and is the same for every meeting of a language: **Spanish 11 dB under the voice, English 6 dB**.

## How hard J17 to J40 are

The first version was too easy: free Haiku sessions with `one-c`, on the text as written, found all 37 of the user's own to-dos in eight of them (J17, J20, J23, J26, J29, J32, J35, J38). All 24 were written again, harder (`WRITING.md`, last section), and read blind by somebody else.

| One reading each, eight meetings | The user's own | All items | Matches nothing | Taken from a trap | Owner wrong | Date wrong |
| --- | --- | --- | --- | --- | --- | --- |
| First version | 37 of 37 | 64 of 68 | 4 of 72 | 2 | 0 | 0 |
| Harder | 32 of 37 | 62 of 68 | 6 of 74 | 0 | 4 | 4 |

It says how hard the texts are and nothing else: it is no part of the comparison, and neither the prompts nor the rule changed for it.

## The prompts, frozen on 24 December 2026, before any `J` meeting was run

Chosen on the eight `T` meetings (67 items, 22 of them the user's own), on the recognizer's text. One run each, so differences of one or two items mean nothing.

| Prompt and shape | Model | Items found | The user's own | Shown | Matches nothing in the key | Taken from a trap | Quote not in the text | Whose it is, wrong |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `one-b`, one request | Opus | 66 | 22 | 66 | 0 | 0 | 0 | 2 |
| `one-b`, one request | Sonnet | 65 | 22 | 67 | 0 | 1 | 0 | 4 |
| `one-b`, one request | Haiku | 61 | 22 | 67 | 5 | 1 | 1 | 5 |
| `items-b`, first of two requests | Haiku | 63 | 22 | 71 | 7 | 1 | 1 | 6 |
| **`one-c`, one request** | Haiku | 62 | 22 | 67 | 4 | 1 | 1 | 6 |
| `part-c`, joined by code | Haiku | 63 | 22 | 75 | 6 | 3 | 1 | 8 |
| **`part-c`, joined by a request (`merge`)** | Haiku | 61 | 22 | 69 | 5 | 1 | 1 | 8 |
| `part-c`, joined by code | Qwen3 4B, on the Mac | 39 | 16 | 70 | 28 | 3 | 26 | 13 |

The two in bold go on. The second request of `items` buys nothing. Joining by code keeps what was changed later in the meeting (a moving date, a budget date): the join has to be a request.
Haiku stands in here for the cheap models; it picks prompts, never the winner.

### The app's form, `d`, 24 December 2026, before any paid request

The `c` prompts plus three things the app needs: the turns of each summary sentence, the words that say a day, and a title. Haiku sessions, the same eight `T` meetings, one run each.

| Prompt and shape | Items found | The user's own, given to him | Shown | Matches nothing | Taken from a trap | Quote not in the text | Whose it is, wrong | Sentences with no turn | Days with no words |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `one-c` | 62 | 22 | 67 | 4 | 1 | 1 | 6 | | |
| **`one-d`** | 62 | 21 | 67 | 4 | 1 | 0 | 5 | 0 of 27 | 0 |
| `part-c`, `merge` | 61 | 22 | 69 | 5 | 1 | 1 | 8 | | |
| **`part-d`, `merge-d`** | 57 | 22 | 62 | 4 | 1 | 0 | 5 | 0 of 25 | 0 |

The first try stands: no word of the prompts changed after it. The `c` rows are the answers of before, counted by today's scorer.
The 57 were looked into, since the parts alone hold 63 with both prompts. The same parts of four meetings were joined again by fresh sessions, two meetings each and not four: 38 of 42 with `merge-d`, 37 with the old `merge`, where the first try had 33. So it was more likely the session than the form; none of the user's own was lost in any of them.
The answers are 23% longer for a whole meeting (about 900 tokens, 1,450 at most), and as long as before for the parts and the joining (1,600 at most).
The whole answer for T1 was overwritten by mistake after it was scored, so its row cannot be counted again from the files.

## Cleaning the text first

The model lists corrections and code makes them (`clean.py`), so no word changes that is not on the list, and code refuses a correction that touches a number, a weekday or a "no". Haiku and Opus sessions, `T` meetings; one run each.

| Prompt | Model | T1 | T5 | T8 | Turns made better / worse |
| --- | --- | --- | --- | --- | --- |
| Words wrong before | | 13.2% | 12.3% | 17.0% | |
| `clean`: only what is sure | Haiku | 12.7% | 12.0% | 17.0% | 36 / 0 |
| `clean-b`: every word that does not fit | Haiku | 12.0% | 11.5% | 16.4% | 120 / 0 |
| `clean-b` | Opus | 8.2% | 7.9% | 11.4% | 442 / 7 |

`clean-b` goes on. A cheap model mends the names on the invitation and little else; whether that is worth a request needs a test of its own.

## The paid part

`run.sh`, which the owner starts in his own terminal: it says what it sends and costs, waits for "yes", asks for the three keys and runs alone. `run.sh dry` does the same against `stand_in.py`, with no key and no money.
What it does and the rule that chooses are in [spec 1293](../../specs/1293-meetings/spec.md), 7.1; the code of both is `paid.py`, its tests `python3 -B -m unittest test_paid`.

- What can be set before the run is at the top of `paid.py`: `MARGIN` (points of the user's own to-dos a cheaper model may be behind), `WORTH`, `SPARE`.
- `design.py` is the simulation behind forty meetings read once.
- `sent.sha256` holds the fingerprints of the texts, lists, places and prompts. If one changes, nothing is sent.
- Answers, times and the count of the money stay in `~/.hyperme-meet-notes`, outside the repository.
- `paid.py lines` writes the lines shown, mixed and with no model's name, for the sessions that name them. **Whoever tunes a prompt does not open that file.**

## The judging meetings, the free part

On the first 16, one run each: 161 items, 56 of them the user's own. Results and what they mean are in [the results page](../../docs/results/2026-12-24-meetings-slice-0.md). Who named the lines did not know who wrote them.
