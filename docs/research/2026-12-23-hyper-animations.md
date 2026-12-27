# Hyper's animations: what there is, what others do (23 December 2026)

Input for the redesign of Hyper's movement. The ideas are in motion in
[`docs/ux/hyper-round-7.html`](../ux/hyper-round-7.html); what the owner chose is at the end, and the approved spec is
[spec 1276](../../specs/1276-hyper-moves/spec.md). The inventory was
read from the code at `94e4474`. The app was not run.

## What there is today

"Noticed" is my judgement from the size and length of the move, not a test.

| Moment | What Hyper does | How long | Noticed? |
| --- | --- | --- | --- |
| Waiting | Breath, blink, floating dot and hands, swaying scarf | loops of 3.6 s and 5.2 s | As life, not as a move |
| Waiting, now and then | One of: shake, lean left, lean right, hop of 6 units | 0.65 to 1.4 s, every 20 to 60 s | Barely |
| Pointer over it | Waves the left hand | 1.1 s | Yes |
| Dictating | Becomes the pill: red dot, 11 bars, countdown for the last 10 s | 0.35 s to change | Yes |
| Working | Looks up; the dot circles its head | one turn in 1.85 s, while it lasts | Yes |
| Done | Happy eyes, a hop, a yellow spark | hop 0.53 s, spark 1.43 s | Yes |
| Error | Worried face, a shake, the dot dims | shake 0.45 s | Yes |
| Panel opens | Turns to it and lifts a hand | 0.77 s, then holds | Yes |
| Something waits | Amber disc pops in and pulses three times, then stays | 9.6 s | The arrival, yes; the still disc is about 13 pt |
| Being dragged | Nothing | | |
| Reminder, meeting about to start | A card. Nothing on Hyper unless the card is missed, then the mark | | |
| To-do ticked, day cleared, long quiet | Nothing | | |

- **Mail symbol: never built.** The mark has four kinds: task, meeting, connector, other. Mail that
  needs an answer becomes a to-do, so it shows the tick.
- **To-do mark: built.** It means "new since you last looked at Today", not "you have to-dos". It
  goes when Today is shown. Whether it shows on the owner's Mac was not checked.
- **The hover label does not say "N waiting" yet.** The words are built and tested, but the only
  caller passes 0 (`app/src-tauri/src/bubble.rs:346`): the count was left for the waiting sources
  (slice 5). An unfinished piece, to go in this redesign's spec with the to-do mark.

## What others do

| Product | What its character does | Source |
| --- | --- | --- |
| notch-claude | Hammers while building; waves when it needs you; stomps and raises a flag when done; slumps on error; sleeps when out of tokens | its README, read |
| Buddy | Glances around while working; hops with a sound when it needs you, then a badge stays; smiles when done | purplelink.llc, read |
| Claude Pet | Moods that include thinking, needs you, done and napping | third-party listing, read |
| Codex Pets, Claude Code buddy, Petdex | Choosable pets; some face the pointer | search summaries only, pages not opened |

In this small set, none was seen showing mail, a reminder or a meeting arriving. That is a gap in what
I looked at, not proof that nobody does it.

## What keeps it from tiring

- Bartram, Ware and Calvert, "Moticons" (experiments of 12 and 14 students): a moving icon was missed
  under 2% of the time near and far; a colour change far from the eye was missed 25% of the time.
- The same paper: things that travel across the screen were rated the most distracting, growing ones
  next. Slow, small, anchored moves were noticed well and rated among the least distracting.
- Apple's Human Interface Guidelines, Motion: no motion on frequent actions, short feedback, always
  optional, never the only sign.

So: moves stay inside Hyper's own 96 pt window, the more often a thing happens the smaller its move,
and each arrival plays once.

## Not found

How often a rare move should play before it tires, and the idle cost of any of these products. The
first needs the owner's own days with it; ours will be measured in the native app.

## What the owner chose (23 December 2026)

On the page `docs/ux/hyper-round-7.html`, by button:

- The level of movement shown there.
- New mail: catches the letter. Reminder: rings a bell. Meeting soon: checks its watch. Longer work:
  types on its laptop.
- Writes down a new to-do, high five for one done, party at the end of the day, drops its dot when
  something fails.
- At rest: somersault, plays with its dot, falls asleep and wakes.
- With you: swings while dragged, pulls the panel out. **Not chosen:** following the pointer.
- An alert's words come in one speech bubble from Hyper, with the button, in place of today's card.
  The words come with the move, not after it.

His two conditions: it must fit the native Hyper, the native quick panel and the rest of HyperMe, and
stay light in memory and CPU, checked as each move is added.

When alerts fire, how far ahead and how they are set is another item, sent to the coordinator.

## The second look: the rest of HyperMe (23 December 2026)

He asked for three more things: moves for HyperMe's other features and for the roadmap; a bubble that
fits its words; and something that shows how long a card stays, as a small filling circle does in
Wispr Flow (his description, not checked in the app). Drawn on the same page. **He chose, by button:** the thin line for the time left; coffee, magnifying
glass, sign and book now; for 0.4, only the headphones.

Drawn, because each says something the user cannot see now:

| Moment | Move | Comes with |
| --- | --- | --- |
| The morning card | has a coffee | now |
| An answer needs the web | looks with a magnifying glass | with Chat's search: no answer can search yet |
| An action waits for an OK | holds up a sign | now |
| It learns a word or a fact | writes it in its book | words now, facts in 0.6 |
| A meeting is transcribed | headphones on, a steady red light | 0.4 |
| Meeting notes ready | shows the page | 0.4 |
| An agent works for the user | its dot goes on an errand and comes back | 0.4 and 0.5 |

Left out: pasting and editing text (too often, and today's hop is enough), changing a setting, an
update (rare, and it has its own notice), a lost connection (the dropped dot covers failures), spoken
answers and Linux or Windows (no design yet).

**The bubble.** The text keeps one size; the bubble grows up to 300 pt wide and two lines for each
part, then "…". The app sizes a card's window in Rust before the page draws the words
(`card_size`, `app/src-tauri/src/pill.rs`), so an estimate that is wrong cuts text or leaves a gap: the
spec has to say who measures the words, and test long, short, unbroken and Spanish ones.

**The time left.** An unanswered card leaves after 60 s and an answer after 30 s, and nothing on screen
says so. Three ways drawn: a circle in the bubble's corner (recommended then), a thin line (chosen), and a ring around Hyper. The ring reads as "Hyper is busy", so it is better kept for
work whose length is known. Moving it once a second is enough at that size, and it stops while
the pointer is on the bubble.

**After the reviews** he also chose, by button: an alert that comes during a dictation rises after it; the
sign only when something is stopped and he was not looking; the dot drops for anything he asked for that
fails, dictations included. The bubble was redrawn on the design tokens, with the time first in its title.
