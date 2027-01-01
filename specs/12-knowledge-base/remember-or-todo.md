# "Hyper, remember …": a to-do or a fact

Part of [the spec](spec.md), for slice 1. **State: a yes for now, not final (owner, 28 December 2026: "dale de momento si, lo vemos
más adelante"). It is looked at again once he has used it.** So the decision is one function, `is_to_do`
(`crates/hyperme-core/src/knowledge/to_do.rs`), and its examples are one table (`crates/hyperme-core/tests/kb_to_do.rs`): a new rule changes
those two. There is no setting for it.

He said that "Hyper, remember …" may also be something left to do, and asked how the two are told apart. Today the
word leads one model call to two tools, `remember` and `add_tasks`, and nothing but the tools' descriptions says which.
The costly mistake is a to-do he counted on, filed as a fact: it never alerts. The other way round is cheap: a line in
Today that he sees and changes.

## The rule

| What is said | It is |
| --- | --- |
| Something **to do**: "remember to send the invoice", "recuerda llamar a Ana" | a to-do |
| Something the user or "we" **owe**: "that I have to …", "that we deliver the report on Friday" | a to-do |
| Something owed with **nobody named**: "que hay que mandar las actas" | a to-do, as the user's own |
| Anything else said to be **true**: how somebody is, what was agreed, what somebody else will do, what is past | a fact |

- R-132. When "remember", "don't forget", "recuerda", "acuérdate de", "no olvides" or "no te olvides de" is followed by what to do ("to" in
  English, an infinitive in Spanish, a day between them or not), only the to-do tools shall be offered to the model. It
  cannot become a fact.
  With no network it is saved as a to-do to check, as "remind me" is.
- R-133. Otherwise, when the words after the name start with one of those asks, both tools are offered, in the same one call, and
  their descriptions carry the rule above. **To any other command `remember` is not offered.** Offered to every command that no
  keyword decides, as at first, the model also made facts of plain sentences (the check of 29 December 2026).
- R-134. When the model answers `remember` with a commitment about the user, or with a day from today on about the user,
  code shall make it a to-do: its title is the user's own words after "remember that", not the model's sentence, and that day its
  day. The day may be either of the two a fact has: when it is due, or since when it is true, where a model may put it; today counts
  there only when it was said, and not of something plainly past. **What the user or "we" owe by the words they start with**
  ("I have to", "tengo que", "le debo") is a to-do whatever the model answers. **So is a day ahead that those first words make the
  user's or "ours"**, whoever the model says it is about: "our quote for Globex is due on the twelfth", "el jueves nos reunimos con …".
  What was agreed ("we agreed to start on Monday") and what somebody else will do ("I think Ana is back on Friday") stay facts.
  This was added after the second check of 29 December 2026, where 2 to-dos ended as facts. A third check the same day, on 34
  sentences not seen before, passed: 54 of 54 to-dos and 30 of 30 facts. The other commands were not measured again.
  So shall it be when the model answers `add_tasks` to "remember that …": one to-do with all the words. What R-132 finds
  keeps the to-dos the model made, which may be two ("remember to call Ana and buy bread").
- R-135. "Recuerda" and "remember" with something to do shall set a reminder as "recuérdame" and "remind me" do: with a
  day or an hour, it comes back then. Without either it is in Today and does not alert, as now.
- R-136. The card shall say which it is ("To-do" or "Remembered") and offer the other with one key, in the time Undo has.
  The change takes the first back and saves the other, or, if that cannot be saved, leaves the first and says so. Undo then takes
  back the one shown. No model call.
  - The change is always key 1. What a fact may replace follows, from 2 on.
  - While the card asks whose a fact is, the to-do stays; closing the card leaves it.
  - When a to-do comes back has its own line on the card, "Reminder Fri 1 Jan, 09:00": the title is all that was said, and a long
    one would hide it.
  - A fact taken back while a page cannot be read, or finished later, counts as gone: the to-do stays and the card says where the
    fact may still be.
  - A fact made a to-do: the user's own words, the same as its title above, and its day. When that day is the model's, worked out
    from words beside those it gave, the card says "Hyper worked out this day. Check it." (spec 27).
  - A to-do made a fact: the words after "remember that". It goes to the page of the one known name in them; with none
    or two the card asks whose it is (R-25). Nobody has judged whether it is sensitive, so it is private (R-26).
- R-137. "Remind me" and "recuérdame" stay to-dos, whatever follows.

**One sentence with both** ("remember that Ana is away and to call Luis") becomes one to-do with all its words. Two results from one
sentence are not built.

## Checks

- AC-100. Each form of R-132 offers no `remember`, in both languages; "remember that" offers both; a command that does not start
  with the ask offers no `remember`. [unit]
- AC-101. A `remember` answer that is the user's commitment, or the user's with a day ahead, becomes a to-do with that day; one of
  somebody else, or past, stays a fact. [unit]
- AC-102. "Hyper, recuerda llamar a Ana el jueves" is in the to-dos with a reminder on Thursday, and nothing is in the
  folder. [e2e::remember_something_to_do]
- AC-103. From each card one key makes the other; the first is gone from where it was, Undo leaves neither, and a save that fails
  leaves the first. [e2e::remember_the_other_way]

## Reuse

The router's keyword row and its two tools, "remind me"'s times (`commands/remind.rs`), `dates`, the to-do store, `remembering.rs`, the
command card's numbered choices and Undo. New: one small function for R-132, one for R-134, the change on the card.

## How it is judged

Tuning, middle weight ([HOW_WE_DECIDE](../../docs/HOW_WE_DECIDE.md)). **The rules below were written before any run.** Changed on
28 December 2026, still before any run: two arms are paid for and not three (B is read from C's calls), and rules 3 and 4 say how they are counted.

- **Set:** [remember.json](../../spikes/flowbench/remember.json), 102 invented sentences, half in each language: 42 to-dos, 30 facts, 12
  "remind me", 18 that only mention the word. 34 are only to judge (14, 10, 4 and 6); the other 68 are for writing the descriptions.
  They were the whole set of the first run, on 29 December 2026, which took neither arm; the new judging half was written by
  somebody who had not seen the change. Beside it, the 480 cases that already score the commands.
- **Arms:** A, today's commands, with no `remember`; C, the rule as built (R-132 to R-134); B, C without R-134, which is the tool the
  model itself chose in C's calls, so it costs nothing. Every case three times, A and C taking turns to go first, on the model
  Commands uses.
- **C is taken if, on the judging half:**
  1. no to-do ends as a fact in any run. One is a fail: the descriptions are changed and a **new** judging half is written;
  2. at most 2 of the 10 facts end as to-dos in most of their runs;
  3. no "remind me" moves, and no sentence that only mentions the word becomes a command that A left alone: one run of C is
     enough to fail, where A was the same in all three;
  4. on the 480 cases, C is at most 1 point under A, with the paired test shown, and the middle time is at most 5% over A's.
- If B passes the same four, B is taken without R-134: the smaller one.
- Reported: every error, which way it fell, by language and group; B beside C. A run with an ask missing or failed gives no verdict.
- `spikes/flowbench/judge/remember_rule.py` applies all this to the calls, so nobody reads the result by eye.

**What a small set can say:** no error in 14 judged to-dos does not prove there will be none. That is why R-132 is code, and why the
card says which it is.

**The run, for the owner to start:** Claude on Anthropic's own API, his key for our tests. The commands are in the
[bench's README](../../spikes/flowbench/README.md), section 9d. 582 cases, three times, in two arms: 3,492 calls,
about 1.60 USD, with a hard stop at 3 USD.
