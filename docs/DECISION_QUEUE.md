# The decision queue

Every question for the owner is a card in one queue, so it survives any session, is asked once,
and is asked by one session only. Adopted on 8 December 2026
([how we build](research/2026-12-08-how-we-build.md), sections 3.3 and 8.1).

## A card

A card is an issue with the label `needs decision`, opened from the **Decision card** form
(`.github/ISSUE_TEMPLATE/decision.yml`). It holds:

- **The question**, in plain product words: what the user would see or what HyperMe would do.
  No crate, licence or code words. One decision per card.
- **Where it stands**: one or two lines, so the card reads on its own.
- **The options**, two to four.
- **The recommended default**, and why.
- **The class**: blocking, or default and veto.
- **The cost if the default is wrong**: what would have to be undone, and how long that takes.
- **The owner's answer**, in his words, with the date. Empty until he answers.

The title starts with the class: `Blocking: …` or `Default: …`.

An agent cannot fill the form from the command line. It opens the card with
`gh issue create --label "needs decision"`, a title that starts with the class, and a body
with the same headings as the form. Issues that carried the label before 8 December 2026 keep
their titles until they are next touched.

## Two classes

**Blocking.** The work waits for his answer. Anything that changes what the product does,
that cannot be undone, that leaves the app, or that touches privacy, money, his running copy
or his data.

**Default and veto.** The thread applies the recommended default, writes on the card what it
did, and goes on. He sees the card in the next round and can overturn it. This class is for
wording, look details inside the design system, sizing, and the order of work.

If a thread is not sure which class a question is, it is blocking.

## Rounds

- Only the coordinator asks the owner. A thread that has a question opens a card and goes on
  with the rest of its work.
- The coordinator asks in rounds of **at most four or five cards**, each **by button**, ranked
  by how much the answer changes and how unsure the default is. Blocking cards come first.
- A round starts with a short summary of where things stand, then the cards.
- There are two rounds a day, at 9:00 and 19:00 (the owner, 8 December 2026). Anything that
  blocks a release still comes at once.

## After the answer

1. His words and the date go into the card, and into the theme file in
   [`docs/themes/`](themes/README.md) under "Decisions". A relayed or summarised yes is not
   his answer.
2. If the answer changes a spec, the spec's Decisions get it too.
3. The card is closed. A default-and-veto card is closed once he has seen it in a round.
4. A veto reopens the work as a new issue that links the card.

## Cards opened on 11 December 2026

- Blocking: [#922](https://github.com/AndresHG/hyperme/issues/922), [#923](https://github.com/AndresHG/hyperme/issues/923), [#924](https://github.com/AndresHG/hyperme/issues/924) (what Hyper does with a request no
  ready-made command fits).
- Default and veto: [#926](https://github.com/AndresHG/hyperme/issues/926), [#927](https://github.com/AndresHG/hyperme/issues/927); [#944](https://github.com/AndresHG/hyperme/issues/944) and [#945](https://github.com/AndresHG/hyperme/issues/945), default
  accept (two approved images of the look check).
- Noted beside them, not a card: [#943](https://github.com/AndresHG/hyperme/issues/943), the blue controls. On the owner's Mac the real
  app draws the selected radio in the accent colour, as the coordinator saw on 11 December 2026
  in the test copy's Settings → Language model; the approved images hold system blue.

## Cards opened on 19 December 2026

- Default and veto: [#1118](https://github.com/AndresHG/hyperme/issues/1118), the quick panel's list jumps, not glides, to keep
  a grown mail row in view (spec 1049, sections 5.6 and 5.8).
- Default and veto: [#1119](https://github.com/AndresHG/hyperme/issues/1119), Shift-Return reaches the app in front unless a
  mail row in the quick panel is selected (spec 1049, section 5.6).
- Default and veto: [#1122](https://github.com/AndresHG/hyperme/issues/1122), the quick panel's GitHub and Linear rows show a plain glyph, not the companies' logos (spec 1049, slice 3's design pass).
- Default and veto: [#1123](https://github.com/AndresHG/hyperme/issues/1123), the next event is a plain row with the time as its note (spec 1049, slice 3's design pass).
- Default and veto: [#1124](https://github.com/AndresHG/hyperme/issues/1124), the GitHub offer sits on its own line under the ticked row (spec 1049, slice 3's design pass).
- Default and veto: [#1125](https://github.com/AndresHG/hyperme/issues/1125), notes such as due today are grey, not coloured (spec 1049, slice 3's design pass).
- Default and veto: [#1126](https://github.com/AndresHG/hyperme/issues/1126), the red error line has no Retry button (spec 1049, slice 3's design pass).

## What is not a card

- Routine steps: pushing, opening a pull request, rebasing, removing a worktree.
- The go to install or to stop his running copy: that is his own typed line in the
  coordinator's session, each time ([themes/platform-build-tests.md](themes/platform-build-tests.md)).
- His own feedback list, which starts on his word.
