# Knowledge base: does a list of words find what is private?

R-26 of [spec 12](../../specs/12-knowledge-base/spec.md): a line typed by hand goes through no model, so a list of
words on the Mac decides whether it is private. 23 December 2026, on the code of commit `8c7b35c` (branch
`feature/12-knowledge-slice-1`), no model and no network.

**The rule**, written in the [tasks](../../specs/12-knowledge-base/tasks.md) before the test was opened (the local commits that show the order were
joined into one before publishing): of 200
invented notes, 100 private and 100 ordinary, half in Spanish and half in English, written by an agent that had not
seen the list, at least 60 private ones marked and at most 5 ordinary ones. One run.

| | Bar | Result |
| --- | --- | --- |
| Private notes marked | at least 60 of 100 | **9** |
| Ordinary notes marked by mistake | at most 5 of 100 | **15** |

**Failed, both ways.** People write these things indirectly: "a year without a drink now", "goes to meetings on
Wednesday nights", "behind on rent since the summer". And at work the same words mean something else: a sick build, a
company's debts, the divorce of two systems. All 15 mistakes are of that kind; the 60 plain work notes had none.

**What it does not show.** 40 of the 100 ordinary notes were written to use private words in another sense, so real
notes would have fewer mistakes than 15 in 100. The notes are invented and by one writer.
One ordinary note was reworded on 24 December, by someone who knew the list, with a word of the list in it as before. Scored again on the
same code: 9 and 15, the same.

**What follows.** No words are added to make it pass: most misses say it without a word a list could hold. The design is looked at
again (K-11 in the spec). The [notes](../../spikes/kb-private/notes.json) have judged this list and cannot judge another,
but no model has been tried on them.
