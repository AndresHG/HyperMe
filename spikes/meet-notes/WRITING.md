# How a text is written and checked

Read `README.md` first. The writer reads its keys and writes the texts; somebody else checks them.

## Writing `texts/<id>.txt`

30 minutes is about 4,500 words, 60 about 9,000 (write it in parts of about 2,000 and plan first what goes in each). One turn a line, no header, the last turn near the end of the meeting.

- Every item of the key is really said, near its `where`, in natural speech, often across several turns. Its owner, date and amount can be worked out by a careful reader. Dates are said as people say them and agree with the date of the call. Where `owner` is `unknown`, the talk truly leaves open who does it. Where `due` is null, no date is said.
- Every trap is really there, and a careful reader can tell that it is no task or decision, or which value is the last.
- **Nothing else is a task, a decision, a promise or a deadline for anyone.** Small talk, explanations, opinions and stories only. The test counts anything outside the key as invented. Reread each text once looking only for this, "I'll send you that" and "ya lo miro" included.
- Real speech: false starts, interruptions, long and short turns, people who agree vaguely. Several people under `Them` may name each other, so that owners can be known. No lists, no recap that reads the key aloud.
- Invented names only, those of the key; no real companies.

## Checking, by somebody who did not write it

1. Read the text whole **without the key**. List every decision, and every task or promise somebody takes on or is given, with its turns, who and when, as it stands at the end.
2. Then open the key and compare. Write `places/<id>.json`: `{"items": [["mm:ss", …], …], "traps": [["mm:ss", …], …]}`, in the key's order. For an item, every turn whose words state it, its agreement, owner or date, a turn that only accepts it too, so that a quote from any of them is fair. For a trap, the turns that say it; for `changed`, those with an old value.
3. Repair the text with the smallest edit when a key item cannot be worked out or comes out different, or when the text holds a task or decision that the key lacks. The key is not changed. A sensible part of an item already in the key is no extra.
4. Run `check.py` and see that every time in `places` exists in the text.
