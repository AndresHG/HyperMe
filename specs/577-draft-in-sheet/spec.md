# Mail Draft in the quick-sheet panel beside Hyper

**Status:** approved by the owner on 6 December 2026, in his words: "Spec 577 approved". The look
questions in section 8 still go to the style coordinator before the slices that draw the sheet.
**Issue:** [#577](https://github.com/AndresHG/hyperme/issues/577). **Size:** L by process: it changes
the pill panel's views and keys (an interface), moves a surface spec 507 builds on, and needs more
than one pull request. **Version:** 0.3, behind the 0.3 switch, like the Draft itself.
**Written against:** `master` at 3e89814 (PR 568 for #561, PR 578 for #545 and PR 584 for #536, all
merged), and the 0.2 PRs 593 (`hold_card_keys` reads the card on screen) and 594 (`show_card_as`
takes a `may` gate) as they merge; code is cited by function name, since those PRs move lines. First
drafted on 37afd1e.
**Traces to:** the owner, 6 December 2026: "the email draft should be open the same as the panel that
is opened when I click on the avatar"; his answers the same day, relayed by the 0.3 coordinator
(section 2). **Amends:** spec 381 R-18 (where the Draft shows), spec 391 R-24 and R-26 (who takes the
keyboard, what closes the panel). **Builds on:** spec 381 slice 4 (PR 470), issue #561 (PR 568).
**Affects:** spec 507 (the deep-run result lands in the Draft, section 9).

## 1. Problem and goal

Today a reply Draft (spec 381 slice 4) is a command card: `pill::Card::Command` with a `DraftView`,
in the pill panel under the view kind `card`, 360 pt wide at the card's place (`runtime.rs`
`show_card_as`, `pill.rs` `CARD_WIDTH`). The quick sheet is the same panel under the view kind
`sheet`, 420 × 520 pt beside Hyper (`sheet_panel::frame`). A Draft is long text the user reads,
edits and dictates into; the card's narrow, short shape suits a one-line ticket, not a reply.

**Goal:** a Draft opens in a panel shaped and placed as the quick sheet, beside Hyper, and keeps
every rule a Draft has today: nothing leaves the app before ↵ or a click on Save (spec 381 R-18),
the app sets the recipients (R-17), marks on links (R-19), mail as data (R-25), and #561's rules for
dictation and parking.

## 2. The owner's words (6 December 2026)

- "The email draft should be open the same as the panel that is opened when I click on the
  avatar."
- A dictation turns the avatar into the pill, and the panel stays.
- Dictated words go where the cursor is: into the draft only while he is editing it, otherwise to
  the app in front.
- After typing in its own form, the card stays click-only for now.

The last line has more than one reading; R-12 holds the proposed one and Q-3 offers him all three.

## 3. Words

- **Draft panel:** the pill panel showing a Draft card at the sheet frame. It is the view kind
  `card`, as every command card is (D-1); only its size and place differ.
- **Sheet frame:** the size and place `sheet_panel::frame` gives the quick sheet (420 × 520 pt,
  8 pt from Hyper, shrunk to fit the screen).
- **Edit form:** the Draft's form (`DraftView.editing`), as today.
- **Held keys:** keys the panel takes from the app in front without becoming key (`card_keys`).
- **Parked:** #561's word: a Draft set aside, with its step and what was typed, while something
  else uses the panel.
- **Typed:** a change recorded in the Edit form during this Draft (`card_draft_typed`), even if the
  form was then cancelled. It stays with the Draft through parking and restoring.

## 4. Requirements

Function names belong to section 7; the requirements say what the user sees.

### Where the Draft shows

- **R-1.** When a Draft starts, from any of its three entry points (the morning card's Draft
  button, a Reply task in Today, a draft asked in a Chat mail thread), HyperMe shall show it in the
  draft panel at the sheet frame beside Hyper.
- **R-1a.** While a Draft is being written or saved ("Writing a draft…", "Saving…"), HyperMe shall
  show those states in the draft panel too, so the panel never changes size between a Draft's
  states.
- **R-2.** The draft panel shall show the same set of states as the Draft card today (writing,
  read first, the preview, the Edit form, saving, saved, drafts off, failed with Retry, nothing
  saved), with the same words. Their layout is the style coordinator's (section 8).
  *Amended 8 December 2026 (owner, by button through the General Coordinator: "Yes, say so";
  #654, spec 381 R-15 as amended):* a tenth state, **no reply needed**: the reply's title (#652),
  the line "This mail needs no reply" in `--color-label` at the top of the middle, no Save, and
  Close alone in the bottom bar (`card_draft_close` with its serial). Like saved and nothing
  saved, it holds its keys for at most 60 s (R-12a) and keeps the linger (R-14).
- **R-3.** When a Draft starts while the quick sheet is open, the draft panel shall take the
  sheet's place in the panel (spec 391 R-53, as for a command card).
- **R-4.** The draft panel's size and place shall be the sheet frame for Hyper's current place,
  including after Hyper is dragged (R-17).
- **R-4a.** The draft panel shall not be resizable while the sheet is not (spec 391 slice 3b).

### One Draft at a time

- **R-5.** When a Draft is asked for while another Draft is being written, shown or parked, HyperMe
  shall bring the existing Draft back (or its "Writing a draft…" state) instead of starting the new
  one, with a line saying a draft is already open (Q-7).
- **R-5a.** HyperMe shall never drop a parked Draft to park another one.

### Dictation and the cursor (#561's rules, unchanged)

- **R-6.** While a dictation runs, the draft panel shall stay on screen, and Hyper shows the
  dictation pill.
- **R-7.** When a dictation starts while the Edit form holds the keyboard, its words shall go into
  the form at the cursor of the focused field.
- **R-7a.** When a dictation starts while the Edit form does not hold the keyboard, its words shall
  go to the app in front.
- **R-7b.** While a field of the panel holds the keyboard or the panel is key, words meant for the
  app in front shall be only copied, never pasted.
- **R-7c.** When a Draft finishes writing while a dictation runs, HyperMe shall park it and show it
  when the dictation ends; it shall not be lost or turned into a notice.
- **R-7d.** When a Draft finishes writing while another card than its own "Writing a draft…" state
  is on the panel (a ticket card he is answering, say), HyperMe shall park it rather than replace
  that card, and show it when the panel is free.
- **R-7e.** A Draft parked by R-7c or R-7d holds no keys when it shows (as R-8c): it appeared while
  he was doing something else.

### Parking and coming back

- **R-8.** When anything else takes the panel while a Draft shows (a "Hyper, …" command card,
  another card, the quick sheet), HyperMe shall park the Draft, whether it shows its preview or its
  Edit form, with what was typed.
- **R-8a.** When the panel is free again, HyperMe shall show the parked Draft in the draft panel,
  in its Edit form if it was open, refilled with what was typed.
- **R-8b.** When a Draft is parked, HyperMe shall release the keyboard holder before the next
  surface takes the panel.
- **R-8c.** When a parked Draft comes back, HyperMe shall not give its Edit form the keyboard (the
  form takes it again only after a click), and the draft panel shall hold no keys for the rest of
  that Draft (R-12).
- **R-8d.** At every moment at most one field of the panel shall hold the keyboard.
- **R-8e.** While a Draft is parked, Hyper shall show its waiting mark until the Draft comes back
  or ends (Q-5).
- **R-8f.** While a Draft shows or is parked, cards that rise on their own (the morning card,
  alerts) shall wait, and a held card shall rise when the Draft ends, or when the panel is free
  with no Draft shown or parked (amended after the critic of slice 1, 7 December 2026, section
  14). Amended again by [spec 1291](../1291-alerts/spec.md), R-6, in the spec the owner approved on
  23 December 2026 but not named in the question he answered. Once its slice 2 is
  built, a meeting's alert at its join moment takes the place of a parked Draft, or of one left
  untouched (no key, click or pointer) for 2 minutes with its Edit form closed. The Draft comes back after it as R-8a to R-8c say, with every typed word. With the Edit form open the
  meeting waits with only the mark. To-dos and calendar reminders keep waiting in every case.

### Keys and focus

- **R-9.** The Edit form shall take the keyboard only after a click on it or on Edit.
- **R-9a.** The ask box (on the sheet) and the Edit form (on the draft panel) shall never hold the
  keyboard together (spec 391 R-24 extended).
- **R-10.** While the preview shows, the Draft has not been typed in nor parked, and it has been on
  screen for less than 60 s since it first appeared, the draft panel shall hold the Draft's keys (↵ saves when To is set, ⌘K opens More, Esc drops) without becoming key (Q-3, Q-6).
- **R-11.** While the Edit form holds the keyboard, ⌘↵ shall apply and Esc shall cancel the form,
  and the panel shall hold no other keys.
- **R-12.** Once the Draft has been typed in, has been on screen for 60 s, or has been parked and
  restored, the draft panel shall hold no keys for the rest of that Draft; Save, Edit, More and Drop
  work by click (the owner's "click-only for now"; Q-3).
- **R-12a.** Every state the draft panel shows (read first, writing, saving, saved, failed, drafts
  off, nothing saved, no reply needed) shall hold its keys (↵, Esc) for at most 60 s from when it appeared; after
  that it is click-only too.
- **R-13.** Every save, by ↵ or by a click on Save, shall go through the action gate and the
  confirmation step, as today.
- **R-13a.** Every key answer and click on the draft panel shall act only on the Draft it was read
  under: when another card has taken the panel since, it shall do nothing (#545).

### What closes it

- **R-14.** While the draft panel shows a Draft (its preview or Edit form) or its writing or saving
  state, it shall not close on a timer (Q-6). The other states (read first, saved, failed, drafts
  off, nothing saved, no reply needed) keep today's linger: they hold no text to lose.
- **R-14a.** The draft panel shall not close on a click outside it or when another app comes to
  the front.
- **R-15.** The draft panel shall close when the Draft is saved, after the saved state's linger.
- **R-15a.** The draft panel shall close when the Draft is dropped (Esc while keys are held, or
  Drop).
- **R-15c.** When the "Writing a draft…" state is closed (Esc while its keys are held, or a click),
  HyperMe shall end that Draft: the write's result, when it comes, is discarded and nothing shows.
  When R-7c has already parked that Draft's result behind the writing state, closing the writing
  state drops the parked Draft too.
- **R-15b.** The draft panel shall close when drafts are switched off for the account, or the 0.3
  switch is turned off; a parked Draft is dropped then too.
- **R-16.** When the user clicks Hyper while the draft panel shows, HyperMe shall park the Draft and
  open the quick sheet; when the sheet closes, the Draft comes back (Q-1).
- **R-17.** When the user drags Hyper while the draft panel shows, the draft panel shall move with
  Hyper to the sheet frame at its new place (Q-4).
- **R-18.** When a Draft ends, the panel shall close and leave Hyper at rest; it shall not reopen
  the sheet (Q-2).

### Other cards and privacy

- **R-19.** Ticket, event, voice-command and answer cards shall stay at the card's size and place.
- **R-20.** The move shall add no new store of Draft text: the typed text stays in memory, and logs,
  traces and the command log hold no Draft text beyond spec 381 slice 6.

### Budgets

- **R-21.** The move shall add no always-on work: no job, thread, timer or process lives while no
  Draft is shown or parked. The only new timer is the 60 s key window's, armed while a draft panel
  state holds keys and dropped when it ends, is parked or holds keys no more.
- **R-22.** With the 0.3 switch on and no Draft open, idle memory and CPU shall be unchanged within
  noise (1 MB, near 0%).
- **R-23.** Each slice's pull request shall report the change in the app's binary size.

## 5. Acceptance criteria

*(pure)*: a Rust unit test of a pure function named in section 7. *(fake)*: a Rust test with the
fake connector and approver used by `mail_draft.rs`'s tests. *(page)*: a Playwright page test with
the mock. *(live)*: the owner's check on the installed app.

- **AC-1** *(pure)* `card_frame` gives the sheet frame for a view with `sheet_frame` set, at every
  Draft state including "Writing…" and "Saving…", and `CARD_WIDTH` at `card_origin` for a ticket,
  event or voice-command view. (R-1, R-1a, R-4, R-19)
- **AC-2** *(page)* Each of the nine Draft states renders in the draft panel with the same words as
  today (the `pill-draft-card` steps, moved). (R-2)
- **AC-3** *(pure)* With the sheet open, showing a Draft view ends the sheet (one close reported).
  (R-3)
- **AC-4** *(pure)* `draft_request` with a Draft being written, shown or parked returns BringBack
  with the existing Draft (or its writing state) and the line; with none, Start. `park` with the
  slot already full keeps the parked Draft (never reached under R-5; asserted in tests). (R-5, R-5a)
- **AC-5** *(pure)* With a Draft panel up: `dictation_panel` keeps it; `latch` with the form holding
  the keyboard returns the form, otherwise the app; `words_go` for the app while the form holds the
  keyboard is Clipboard, never Paste. (R-6, R-7, R-7a, R-7b)
- **AC-6** *(pure)* `on_ready` for a finished Draft during a dictation, or with another card on the
  panel, returns Park, and the parked Draft is marked restored (no keys); after the dictation, with
  that Draft's "Writing a draft…" state still on the panel, `after_kept_panel`'s pick replaces it
  with the parked Draft; `notice_waits` lets that one case through. (R-7c, R-7d, R-7e)
- **AC-6a** *(fake)* The whole path through the runtime: a Draft's write starts and its "Writing a
  draft…" state shows; a dictation starts; the write finishes and the Draft is parked; the dictation
  reaches Idle; the Draft shows in the draft panel with its step held and no keys. A second run with
  a ticket card on the panel when the write finishes: the ticket card stays, the Draft is parked,
  and shows when the ticket card ends. (R-7c, R-7d, R-7e)
- **AC-7** *(pure)* `parked_draft` parks a Draft in preview (form empty) and one in its Edit form
  (form refilled), keeping `typed`; each replacement path (command card, another card, the sheet
  opening) calls it before the step is taken. (R-8, R-8a)
- **AC-8** *(pure)* Park a Draft whose form holds the keyboard, open the sheet, give the ask box the
  cursor, close the sheet, restore the Draft: the holder is EditForm, Nobody, AskBox, Nobody, and
  Nobody after the restore until a click; never two at once. (R-8b, R-8c, R-8d, R-9a)
- **AC-9** *(pure)* The waiting-mark rule reports the parked Draft's key while it is parked, and not
  once it is restored or ended. (R-8e)
- **AC-10** *(pure)* `holds_rising` is true while a Draft view shows or a Draft is parked, and false
  otherwise; a held morning card rises when the Draft ends (saved, dropped, drafts off), or when the
  panel is free with no Draft shown or parked, never over the card that parked it. Once
  spec 1291 slice 2 is built, a meeting's alert at its join moment is the exception R-8f gives; its
  AC-11 proves it. (R-8f)
- **AC-11** *(pure)* `Card::keys` for a Draft view: preview, not typed, under 60 s, To set: ↵, ⌘K,
  Esc; To empty: no ↵; form open: none; typed (also typed then cancelled, also restored with
  `typed`): none; typed then applied with ⌘↵: none; restored, Edit, then ⌘↵ with no change: none;
  60 s on screen: none; restored after a park, untyped: none. Every
  other `sheet_frame` view (read first, writing, saving, saved, failed, drafts off): its keys before
  60 s, none after. (R-8c, R-10, R-11, R-12, R-12a)
- **AC-12** *(fake)* Save by click and by ↵ each reach the draft write through the gate exactly
  once; a second click while saving sends nothing. (R-13)
- **AC-13** *(fake)* A key answer or click read under a Draft's serial, arriving after a command
  card took the panel, does nothing: no save, no drop, no edit on the command card. (R-13a)
- **AC-14** *(pure)* No linger timer is started for a Draft's preview or Edit form or its writing or
  saving state; the read-first, saved, failed, drafts-off and nothing-saved states keep today's
  linger. Outside and an app switch leave a Draft; Esc (held), Drop, saved, drafts off and the
  switch off each close it once, and the switch off also empties the parking slot. Closing the
  writing state, then letting the fake write finish, shows nothing and leaves the slot empty; so
  does closing it after the result was already parked behind it. (R-14,
  R-14a, R-15, R-15a, R-15b, R-15c)
- **AC-15** *(pure)* `on_click` with a Draft view returns ParkAndOpenSheet; closing that sheet
  brings the Draft back; `place_current` after a drag gives the sheet frame at the new place.
  (R-16, R-17, R-4)
- **AC-16** *(pure)* After a Draft ends the view is rest, whether or not the sheet was open before.
  (R-18)
- **AC-17** *(fake)* Spec 381 slice 6's marker-word test, extended to a Draft shown in the draft
  panel, parked and restored, finds the marker in no log, trace or command-log row. (R-20)
- **AC-18** *(live)* On the owner's Mac with the 0.3 switch on: a Draft from the morning card opens
  beside Hyper at the sheet's size; a dictation with the form open writes into the draft, one with
  it closed pastes into the app in front; "Hyper, add a task …" parks the draft and brings it back
  with its edits; Save by click saves in Gmail. Steps and yes/no only to `docs/results/`.
- **AC-19** *(manual, each slice)* Idle memory and CPU with the 0.3 switch on and no Draft open,
  against master before the slice, within 1 MB and near 0%; the binary size change in the pull
  request. (R-21, R-22, R-23)

## 6. Prior art and reuse

| Need | Reused | Changed |
| --- | --- | --- |
| Panel, view kind | The pill panel and the `card` view kind with all of #561's rules | Nothing: a Draft stays a `card` (D-1) |
| Size and place | `sheet_panel::frame`, `place_sheet` | `card_frame` picks the sheet frame for a view with `sheet_frame` set; `place_current` keeps it after a drag |
| Draft states and save | `mail_draft.rs`'s steps and view builders, `CommandView`, `DraftView`, `card_command_main`, the action gate and confirmation | The view builders set `sheet_frame`; nothing in the save or generation path |
| Dictation target | `sheet_panel::latch`, `words_go`, `Target::EditForm`, `to_field`, `PASTING` (#561) | None |
| Parking | `pill::parked_draft`, `Shared.parked_draft`, `park_draft`, `after_kept_panel`, `card_draft_typed` | Parks a preview Draft too; called also where the sheet opens and where a finished Draft meets a running dictation; one Draft at a time |
| Cards that rise on their own | The hold while the sheet is open, `rise_held` | Held also while a Draft shows |
| Keys | `Card::keys`, `card_keys`, `KeyHolder::EditForm` | `typed` and the 60 s key window on `DraftView` |
| Linger | `CARD_LINGER_MS`, its exemption for an open form | No linger for a `sheet_frame` view |
| Serials | #545 (PR 578): every card key carries its card's serial and acts only while `CardSlot::answers` holds; the Draft's buttons (`card_command_main`, `card_draft_edit`, `card_draft_apply`, `card_draft_edit_cancel` and the rest) already pass the command serial to `CommandSlot::take_for` or `step_for_mut` | Only the Drop click still calls the serial-less `card_dismiss`; the draft panel's Drop passes the command serial instead. A restored Draft is a new card show, so `CardSlot::show` makes every key read before the park stale |
| Waiting mark | `waiting_mark` (spec 391 R-31), with Home's sidebar dot following the whole mark (#536, PR 584) | A parked Draft reports under the key `draft:<thread id>`, so it lights Home's dot too |
| Page | `Card.svelte`'s draft markup and Edit form | The draft branch moves into `DraftPanel.svelte`, rendered by `Card.svelte` for a `sheet_frame` view |

No library is involved: this moves an existing surface to another size and fixes the paths that
lose a Draft.

## 7. Design sketch

- `CommandView` gains `sheet_frame: bool`, set by every `mail_draft` view builder, including the
  "Writing…" and "Saving…" notices (`show_command_notice` passes it through).
- A pure `pill::card_frame(view, place, area)` returns the sheet frame for `sheet_frame` views and
  today's card rect otherwise; `show_card_as` and `place_current` use it.
- `pill::parked_draft` parks any Draft step (preview or form); the form is filled only when editing.
  It is called in `arm_command_card`, in `show_card_as` for another card, in `show_when` before
  `card_replaced` clears the card (the sheet opening, by click or shortcut), and when `arm_command_card` meets a running dictation with a
  `Step::Mail` (instead of turning it into a notice).
- A pure `mail_draft::draft_request(writing, shown, parked) -> Start | BringBack` enforces one Draft
  at a time. `writing` is a flag set under the same lock as the `draft_request` check, when the
  request comes in (not when the write starts: `start` spawns `first()` before `write()`), and
  cleared whenever the write's result is delivered: armed, parked (R-7c, R-7d), failed, or
  discarded by its cancel mark (R-15c). So two quick presses cannot both pass (second confirmation,
  N1), and a parked result never leaves the flag set for good (third confirmation, W2).
  `park` never replaces a parked Draft, and the re-park after a refused restore never overwrites
  the slot.
- `DraftView` gains `typed: bool`; `CommandView` gains the 60 s key window (`keys_until`, in
  milliseconds, set when the view first holds keys, never reset by a restore). `Card::keys` returns
  none for a Draft view once `typed`, restored, or past the window. `parked_draft` carries `typed`
  and marks the Draft restored: a restored Draft holds no keys for the rest of that Draft (R-8c).
  The park in `arm_command_card` for a Draft that finishes during a dictation or over another card
  marks it restored too (R-7e).
- Every rebuild of a Draft's view carries `typed`, restored and `keys_until` over from the view it
  replaces: `card_draft_apply` rebuilds through `mail_draft::rebuilt` and `card_view` and then
  `end_edit` holds the card's keys again, so without this ⌘↵ would give the preview its keys back.
  ⌘↵ also sets `typed` (second confirmation, B-new; R-12).
  The window applies to every `sheet_frame` view, so the read-first, writing, saving, saved, failed and drafts-off states are bounded too
  (R-12a). A one-shot timer, armed when such a view first holds keys and dropped when it ends or is
  parked, declares the card's keys again at 60 s, so the tap is released then and not at the next
  key press (R-12, R-21).
- `sheet_panel::on_click` gains `Click::ParkAndOpenSheet` for a Draft view.
- `holds_rising(view, card, parked)` is true for the sheet, for a Draft's `sheet_frame` card, and
  while the parking slot is full. `rise_held` runs today only from `hide_as` when the sheet ended;
  it also runs when a Draft ends (saved after its linger, dropped, drafts off, the switch off) and
  when the panel is free with no Draft shown or parked, never when a park leaves a "Hyper, …" card
  on the panel.
- The restore after a dictation has a trigger: today a dictation that ends with a card on the panel
  gets `Change::Keep` from `dictation_panel`, which does nothing, and `after_kept_panel` runs only
  from `hide_as` and `settle_when`'s bead path. So when the dictation reaches `Status::Idle` and the
  card on the panel is still the parked Draft's own "Writing a draft…" state, the `Keep` branch calls
  `after_kept_panel`, and `notice_waits` lets that case through instead of stopping for every
  `card` view. The restore goes through `show_card_as` with PR 594's `may` gate, checking that the
  panel is empty or the parked Draft's own writing state is on it (R-7c; architect confirmation A5,
  second confirmation). Empty counts because a dictation's message (such as "nothing heard") can
  replace the writing state, and `hide_as` then calls `after_kept_panel` with nothing on the panel
  when that message's linger ends; a gate on the writing state alone would park the Draft again
  every time (third confirmation, W1).
- A Draft that finishes while another card is on the panel (R-7d) is parked in `arm_command_card`
  instead of replacing that card; it shows when the panel is next free, through the same
  `after_kept_panel` path.
- Closing the writing state (R-15c) sets a cancel mark that `write`'s result checks before arming its
  card; the result is then dropped like a refused step. The mark belongs to its request (it carries
  that request's id, and a new request makes a mark of its own instead of resetting the old one), so
  a closed write can never reappear beside a newer Draft, the only path to two Drafts. When the
  writing state is closed after R-7c has already parked its result, the close drops that parked
  Draft as well, so it does not rise later (third confirmation, W3).
- The linger is skipped only for a Draft's preview and Edit form and its writing and saving states;
  the other `sheet_frame` states keep it.
- `switch_changed` also clears `Shared.parked_draft` when `closes_on_switch_off` holds.
- The waiting mark gets a parked Draft under the key `draft:<thread id>` and the kind of a card
  left without an answer.
- Serials (re-read on 65b8a9b, after PR 578): key answers already carry their card's serial, and
  every Draft button but Drop already passes the command serial. The draft panel's Drop calls a
  serial-taking dismiss (as `dismiss_card(app, Some(serial))` does for Esc) instead of `card_dismiss`.
- The rule "the form is on a card, never on the sheet" (`pill.rs` `KeyHolder`) stays true.

## 8. Look questions for the style coordinator

The look is the style coordinator's. This spec does not decide any of these:

1. The draft panel's chrome: a title row (account, "Reply to …"), a close button, or the sheet's
   frame with no title.
2. The order and placement of the account, To, subject, text, and Save, Edit, More and Drop at
   420 pt; how they read as buttons once the panel is click-only (R-12), and how ↵ and ⌘K hints show
   while keys are held (R-10).
3. The Edit form at 420 pt: field sizes, how To, Subject and the text share the height, and where
   "Show all" scrolls.
4. The writing, saving, saved, failed and drafts-off states at the sheet's size.
5. How the waiting mark looks for a parked Draft, if the owner wants one (Q-5 decides whether).
6. The dictation pill beside the open draft panel: alignment and spacing (R-6).
7. The change from the morning card to the draft panel, and to a parked command card and back: a
   cut or a movement.
8. The marks of spec 381 R-19 ("from the mail", "not from you or the mail") at the panel's width.
9. The line of R-5 ("a draft is already open").
10. Light and dark, and the tokens test, for the new component.


### The style coordinator's answers (7 December 2026)

These are defaults taken by the style coordinator on 7 December 2026, not the owner's picks. Slice 3
is built on them, and the owner judges them in the live check (AC-18). One rule holds under all ten:
the draft panel is drawn as the quick sheet, not as a wider pill card (the owner: "open the same as
the panel that is opened when I click on the avatar"). `DraftPanel.svelte` takes `QuickSheet.svelte`'s
frame and tokens (the `scheme-dark` scope: `--color-content-bg`, `--color-label`, `--color-separator`,
`--color-control-*`), not `Card.svelte`'s `--color-pill-*` ones. The frame styles are shared with the
sheet (one class or a small shared component), never copied, so slice 3b's changes reach both.

1. **Chrome.** The sheet's frame as it is: `--radius-sheet`, `--color-content-bg`, the inset 1 px
   `--color-separator` line and the same `rise`. A header where the sheet has its date row
   (padding `--space-3 --space-4 0`) holds the card's title in `--text-title3` semibold, on one line
   with an ellipsis. Under it is the account, in `--text-subheadline` and `--color-label-secondary`.
   A 1 px `--color-separator` line runs below the header. There is no close button: Drop in the
   bottom bar is the one way to end a draft, and a ✕ would not say whether it drops or sets aside.
2. **Order, top to bottom.**
   - The header, then To and Subject as two 20 pt lines with today's 56 px label column. The label
     is `--text-subheadline` secondary, the value `--color-label`, and "empty" `--color-orange-text`.
   - Then the text, then the marks block (answer 8), then the note line (answer 9), then the bottom
     bar.
   - The text edge is 16 pt (`--space-4`) everywhere, as D-17 2A.
   - The text takes all the height left (`flex: 1; min-height: 0`) and scrolls in place, with a
     20 px line height. Blanks look as today: `--color-accent-soft` behind, `--color-accent-text`.
   - Nothing is clipped, so the panel does not use the row clamp (`text_rows`) and does not draw
     "Show all". R-2 asks for the states and their words, not for Show all. More keeps Open in Gmail.

   **Bottom bar.**
   - Border-top 1 px `--color-separator`, padding `--space-2 --space-4`, buttons at
     `--control-height` with `--radius-control`.
   - Save comes first: accent fill with `--color-on-accent`, or no accent and a tertiary label
     when disabled, as PR 591. Then Edit and More, with border `--color-control-border`,
     background `--color-control-bg` and label `--color-label`. Drop sits alone at the right edge
     (`margin-left: auto`), in the same plain style.
   - Every button has a fill and a border at all times, so they read as buttons with or without keys.

   **Key hints.**
   - They are never inside the buttons. A hint that leaves a button after 60 s would resize it and
     move its neighbours just as he goes to click.
   - While keys are held, one hint sits at the right of the note line, in `--text-subheadline` and
     `--color-label-secondary`: "↵ Save · ⌘K More · esc Drop". "↵ Save" is left out while To is
     empty.
   - When the keys are released the hint fades out (opacity only) and nothing moves.
3. **Edit form.**
   - The same header.
   - To and Subject each have a 56 px label and an input at `--control-height-large` (28 pt), with
     the ask box's field look: 1 px `--color-control-border` and `--color-fill`. On focus the border
     turns `--color-accent` and the focus ring shows. Rows are 8 pt apart.
   - The textarea takes all the remaining height and scrolls inside itself, with a 20 px line height,
     the same field look and no resize handle. The form never scrolls as a whole.
   - One 20 pt error line under the textarea, in `--color-red-text`, is always reserved, so the form
     never jumps.
   - Bottom bar: Apply (accent) and Cancel. "⌘↵ Apply · esc Cancel" sits at the right of the note
     line for as long as the form holds the keyboard (R-11).
4. **States.**
   - Every state keeps the same frame, header and bottom bar, so only the middle changes.
   - The state's words sit at the top of the middle area on the 16 pt edge, never centred, so the
     preview arriving does not shift the eye.
   - Writing and Saving: `--color-label-secondary`, still text, no spinner (nothing animates at
     rest), and the bar buttons disabled in the PR 591 style. While saving, the preview stays on
     screen under the words if the view still has it.
   - Saved, nothing saved, and no reply needed (#654): `--color-label`.
   - Failed: `--color-red-text`, up to two lines, with Retry as the accent button.
   - Drafts off: `--color-label-secondary`, with its button as a plain one.
   - Read first: its question in `--color-label`, with its yes as the accent button.
5. **Waiting mark for a parked Draft** (Q-5: the mark). It is the existing amber mark with the plain
   dot (`HyperWaiting.other`): no new icon and no Swift change. A mail icon would be a new drawing,
   left for his later look round.
   - The mark stays still when he parked the draft himself.
   - It plays the one-time moment only when a Draft finished while he was elsewhere (R-7c, R-7d),
     which is the existing "moment per arrival" rule. This touches the 0.2 side's wiring and is
     agreed with the 0.2 coordinator in slice 3.
6. **Dictation pill beside the open panel.** Exactly as with the quick sheet since PR 568. The panel
   keeps its frame, 8 pt from Hyper's resting place, and does not move or resize when Hyper becomes
   the pill.
7. **Changes between surfaces.** The frame cuts, then the content rises. The panel takes its new
   size first, then the new content plays the sheet's one `rise` (with Reduce motion, the 120 ms
   fade). There is no size morph between the morning card and the draft panel, nor to a parked
   command card and back. The same rule applies every time the panel shows.
8. **The marks of spec 381 R-19.** They sit in a block pinned between the text and the note line,
   not inside the scrolling text: he must see what is not his before saving, and scrolling must not
   hide it.
   - A 1 px `--color-separator` line runs above the block.
   - Each mark takes one 20 pt line with an ellipsis, in `--text-subheadline`: the marked piece in
     `--color-orange-text` and its words in `--color-label-secondary`.
   - Warnings follow in the same block, in `--color-orange-text`.
   - At most four lines (80 pt) show, then the block scrolls by itself. With no marks there is no
     block.
9. **The R-5 line** ("a draft is already open"). It goes in the note line above the bottom bar,
   where the sheet has its note line (D-17 3A/4A). It is left-aligned, one line, in
   `--text-subheadline` and `--color-label-secondary`. The line takes no height when it is empty and
   no hint shows. It shares the line with the key hints (note left, hints right) and has
   `role="status"`, so VoiceOver reads it.
10. **Light and dark, and the tokens test.** The panel is dark in both appearances, as the sheet
    (spec 391 R-15): `color-scheme: dark` and the `scheme-dark` scope.
    - `DraftPanel.svelte` joins the tokens test, with only tokens for colour, spacing, radius and
      type. The 20 px text line is a named leading token.
    - There is one screenshot test each, at 420 × 520, for the preview, the Edit form and one state.

The style coordinator glances at the slice 3 pull request before it merges. None of this needs a
test copy.

## 9. Effect on spec 507 (deep runs)

Spec 507 lands the deep-run result in "the Draft card" (R-32) and puts its ask card in the pill
panel. After this spec the result lands in the draft panel, and an ask card that takes the panel
parks the Draft (R-8). Spec 507's R-4 ("⌘↵ Deep draft on the Draft card") is on the preview, while
keys are held (R-10); after 60 s or typing, it needs a button, as Save does (R-12). Spec 507 is
amended when it is built, not here.

## 10. Pre-mortem

It is three months later and this failed. Why?

| Failure | Answer |
| --- | --- |
| A stray click outside lost a half-edited reply | R-14a, AC-14 |
| A draft left on screen closed after a minute and its applied edits were gone | R-14, AC-14 (Q-6) |
| A "Hyper, …" card or a click on Hyper threw away a draft that was still in preview | R-8, R-16, AC-7, AC-15 |
| A second draft dropped the first one's edits | R-5, AC-4 |
| The morning card took the panel and the draft was lost | R-8f, AC-10 |
| The reply finished writing while he dictated, and it was gone | R-7c, AC-6 |
| ↵ typed in Slack saved a draft he never edited, minutes after it opened | R-10, R-12, AC-11 (the 60 s key window) |
| A draft set aside came back on its own and took ↵ while he typed elsewhere | R-8c, AC-11 |
| "Read this thread?" left on screen read the thread when he pressed ↵ in another app | R-12a, AC-11 |
| A second draft asked while the first was still writing dropped the first one's edits | R-5, R-5a, AC-4 |
| A draft that finished while he dictated stayed hidden behind "Writing a draft…" | R-7c, AC-6a |
| ⌘↵ on his edits gave the draft its keys back, and ↵ in Slack saved it | R-12, AC-11 |
| A draft he had closed while it was writing appeared later over a ticket card | R-7d, R-15c, AC-6a, AC-14 |
| He could no longer Esc a draft away | R-10 within 60 s; Drop otherwise (Q-3 offers the readings) |
| Words meant for Slack went into the draft, or into Slack while the form was open | R-7 to R-7b, AC-5 |
| A ticket card opened at the sheet's size | R-19, AC-1 |
| The panel jumped between card size and sheet size while writing and saving | R-1a, AC-1 |
| A parked draft rose after the 0.3 switch was turned off | R-15b, AC-14 |
| The ask box and the Edit form both thought they held the keyboard | R-8b to R-8d, AC-8 |
| Deep runs (507) built on the old card and had to be redone | Section 9 |
| The sheet's code changed under the 0.2 coordinator's work | Section 14, the collision check |

## 11. Slices

| # | Slice | Proves | Reviews |
| --- | --- | --- | --- |
| 1 | Pure rules: `card_frame`, `sheet_frame` on the views, `draft_request`, `parked_draft` for preview Drafts, `on_click`'s park, `holds_rising`, keys with `typed` and the 60 s window, the linger rule, the waiting-mark key, one holder through park and restore | AC-1, AC-4, AC-6 (pure), AC-9, AC-10 (`holds_rising`), AC-11, AC-14 (linger), AC-15 (`on_click` and the drag frame); AC-7's `parked_draft` half. AC-3 and AC-5 stay proved by existing tests: `sheet_panel::each_close_cause_closes_the_sheet_once` (a `card` view ends the sheet) for AC-3; `sheet_panel::the_target_is_the_field_holding_the_keyboard_at_the_first_status`, `sheet_panel::words_go_to_the_latched_target_and_never_into_the_panel` and `pill::a_dictation_leaves_the_sheet_or_a_card_on_the_panel` for AC-5 | Two (keys and dictation) |
| 2 | Wiring in `runtime.rs` and `mail_draft::card_view`: show, park on every path, restore at the sheet frame, the switch-off rule, save by click, Drop by its serial (key answers carry theirs since PR 578) | AC-6a, AC-7 (every path), AC-8, AC-10 (the rise), AC-12, AC-13, AC-14 (close once, switch off, R-15c), AC-15 (the sheet's close restores), AC-16, AC-17 | Two (keys and dictation) |
| 3 | Page: `DraftPanel.svelte` from `Card.svelte`'s draft markup, the style coordinator's look, page tests moved | AC-2 | One |
| 4 | Live check on the owner's Mac, through the screen queue | AC-18 | — |

Slices 1 and 2 stay out of the draft generation code (`mail_draft::write`, the request builder, the
provider calls), which spec 560 slice 1b changes.

## 12. Decisions and open questions

### How the owner is asked

First, how a draft behaves if every proposal below is taken:

1. A draft opens beside Hyper, in the same panel as the quick panel and at its size.
2. It stays until you save it or drop it: it never closes on its own or on a click elsewhere.
3. For its first minute on screen, Enter saves and Esc drops; after that, or once you have typed
   in it, you use the buttons.
4. Dictating while you edit it writes into the draft; otherwise your words go to the app in front.
5. A "Hyper, …" request or a click on Hyper sets the draft aside, with Hyper's waiting mark, and
   brings it back with your edits when that is done; from then on you use its buttons.
6. Dragging Hyper moves the draft with it.
7. Asking for a second draft brings back the open one and says so; saving or dropping closes the
   panel.

Then one question: **all as proposed, or change some?** The alternatives below are shown only for
the ones he wants to change. Line 4 is his own answer of 6 December and is not asked again. Lines
2, 3, 5, 6 and 7 are Q-6, Q-3, Q-1 with Q-5, Q-4, and Q-7 with Q-2.

**The owner's answer (6 December 2026):** "All as proposed", chosen by button in the 0.3
coordination session after he was shown the seven lines above word for word. So Q-1 to Q-7 take
their proposals: Q-1 (a), Q-2 close the panel, Q-3 (a) with (d), Q-4 moves with Hyper, Q-5 the
waiting mark, Q-6 stays until saved or dropped, Q-7 brings back the open one. He then approved
the spec the same day, typing in the spec session: "Spec 577 approved".

| # | Decision | Why |
| --- | --- | --- |
| D-1 | A Draft stays a `card` view and takes the sheet frame; no new view kind | Every #561 rule matched on `card` (about ten places in Rust and the page) holds unchanged; only size, place, linger, parking and rising cards need a Draft check (architect pass, finding 8). The first draft's `draft` view kind and a page inside the sheet were both rejected |
| D-2 | Only the Draft moves; other command cards stay cards | The owner named the email draft; one-line cards fit the card's size |
| D-3 | A 60 s key window bounds held keys | A panel that no longer closes on a timer must not hold ↵ and Esc across every app for minutes (critic, finding 2); 60 s is today's exposure |

**Questions for the owner** (behaviour, his to decide; each has a proposal the spec is written to):

- **Q-1.** Clicking Hyper while a draft shows: (a) set the draft aside and open the quick panel,
  then bring the draft back when it closes (proposed); (b) set the draft aside with the waiting
  mark, without opening the quick panel; (c) do nothing.
- **Q-2.** After a draft is saved or dropped: close the panel (proposed), or go back to the quick
  panel if it was open before?
- **Q-3.** Proposed: for the first minute Enter saves and Esc drops; after that, or once you have
  typed in it, you use the buttons. "After typing in its own form, the card stays click-only for
  now" can mean:
  - (a) once you have typed in the draft, Enter, ⌘K and Esc stop acting on it until it ends; you
    click Save, Edit, More and Drop (proposed, with (d));
  - (b) only that the form gets the keyboard back by a click, never by itself; Enter and Esc still
    save and drop while the form is closed;
  - (c) the draft never takes keys at all; everything is a click, from the start;
  - (d) with (a): Enter, ⌘K and Esc work only in the draft's first minute on screen, so Enter typed
    in another app minutes later never saves it.
- **Q-4.** Dragging Hyper while a draft shows: the draft moves with Hyper (proposed), or closes like
  the quick panel?
- **Q-5.** While a draft is set aside for a "Hyper, …" card, should Hyper show its waiting mark
  (proposed), or stay quiet as it does today?
- **Q-6.** A draft left on screen: stay until you save or drop it (proposed), or close after a
  minute as today, losing it?
- **Q-7.** Asking for a second draft while one is open or set aside: bring back the open one and
  say so (proposed), or replace it?

## 13. Non-goals

- Resizing the draft panel (spec 391 slice 3b); issue #494 (a sheet opened already slid jumps on
  the first grip move) is a known issue the shared frame will inherit and whose fix it shares, not
  a dependency.
- Keeping a Draft across a restart: a shown or parked Draft and its typed text live in memory only
  (R-20) and are lost if HyperMe quits.
- A Draft button in the quick sheet's Today tab.
- Moving ticket, event or answer cards.
- Any change to what the Draft says, who it goes to, or how it is saved.

## 14. Design review

### The 0.2 coordinator's collision check (on 0bffbb4)

No rule misread; the reading of R-53 matches how command cards work. Each note and its answer:

| # | Note | Answer |
| --- | --- | --- |
| 1 | Issue #545 (key answers carry the serial they were read under, `take_for(serial)`) lands first; a "Hyper, …" card can take the panel between a key and its action | R-13a and AC-13. #545 merged in PR 578 (on 65b8a9b): keys carry their card's serial and the Draft's buttons the command serial; slice 2 adds only Drop's (section 7) |
| 2 | PR 572 (R-50 docs) is open on `specs/391-dot-quick-sheet/spec.md`; this spec's amendments to R-24 and R-26 touch the same file | Text only. The amendments are written into spec 391 when slice 1 lands, on whatever master holds then; this spec does not edit spec 391 now |
| 3 | Parking must release the key holder before the sheet or command card takes it, and restoring must never take it back; add a pure test | R-8b and R-8c, AC-8 (park, sheet, restore leaves one holder) |
| 4 | Slice 3b (#494: a sheet opened already slid jumps on the first grip move) is not in progress; reusing the frame inherits that bug and its fix | Known issue, not a dependency: the draft panel is not resizable until slice 3b (R-4a), and #494's fix applies to both through the shared frame |
| 5 | Spec 560 slice 1b moves the email role to native clients, likely in `mail_draft.rs`'s generation path | This spec's slices stay out of the generation code (`mail_draft::write`, the draft request builder, the provider calls). Slice 2 touches only `mail_draft::card_view`, the Draft's step flag (`typed`) and `runtime.rs`'s card wiring |
| 6 | Does a parked Draft show Hyper's waiting mark (spec 391 R-31)? Today #561 parks silently | Proposed: yes (R-8e, AC-9), asked as Q-5 |

### Architect pass (clean context, on a08fbcd): REVISE, BLOCK on findings 1 to 5

| # | Finding | Answer |
| --- | --- | --- |
| 1 | High: the 60 s card linger closes a Draft and drops its step, applied edits included | R-14 (no timer, Q-6), AC-14; the linger starts only for views without `sheet_frame` |
| 2 | High: parking covers only an open Edit form, and only when one card replaces another; the sheet opening drops the Draft | R-8 parks preview and form; `parked_draft` changed and called in `show_when` too; AC-7, AC-15 |
| 3 | High: one parking slot, so a second Draft silently drops the first | R-5, one Draft at a time, `draft_request`, AC-4, Q-7 |
| 4 | High: cards that rise on their own are held only while the sheet is open | R-8f, `holds_rising`, AC-10 |
| 5 | High/medium: a Draft that finishes writing during a dictation becomes a notice and is lost | R-7c, parked instead, AC-6 |
| 6 | Medium: "Writing…" and "Saving…" have no step, so the panel would jump sizes | R-1a; `sheet_frame` on the view, not the step; AC-1 |
| 7 | Medium: the 0.3 switch off misses a parked Draft | R-15b, AC-14 |
| 8 | Medium: a new view kind is not the smallest change (about ten `card` matches; `place_current` would shrink it after a drag) | D-1 revised: a Draft stays `card` with the sheet frame; `card_frame` used by `place_current`; AC-15 |
| 9 | Low/medium: `typed` cannot live on the step; the buffer is cleared on apply and restore | `typed` on `DraftView`, carried by `parked_draft`; AC-11 |
| 10 | Low: name the entry points without a serial | Re-read on 65b8a9b: only the Drop click lacks a serial (section 7, slice 2) |
| 11 | Low: the waiting mark works by a card's key; a parked Draft has none | Key `draft:<thread id>` (section 7), AC-9 |
| 12 | Low: a restart loses a shown or parked Draft | Section 13 |

### Critic pass (clean context, on a08fbcd): REVISE

| # | Finding | Answer |
| --- | --- | --- |
| 1 | High: R-14 removes the 60 s linger without asking | Q-6, proposal stated |
| 2 | High: a long-lived panel holds ↵ and Esc across every app | The 60 s key window (R-10, R-12, D-3), AC-11, pre-mortem row; Q-3 (d) |
| 3 | High: Q-3 offers one reading | Q-3 now offers (a), (b), (c) and (d) in plain words; R-12 stays the proposal until he answers |
| 4 | High: parking today only parks an open form | As architect finding 2 |
| 5 | Medium: the waiting mark asked of two owners | Q-5 decides whether; look question 5 only how |
| 6 | Medium: R-2 fixed the layout order | R-2 limited to the set of states and their words; order in look question 2 |
| 7 | Medium: ACs labelled pure test runtime; a page test cannot catch held keys | Pure functions named (`card_frame`, `draft_request`, `Click::ParkAndOpenSheet`, `holds_rising`); runtime parts are *(fake)* or slice 2's review; the page-test ↵ clause dropped |
| 8 | Medium: requirements not single or not EARS; function names in requirements | R-1a, R-4a, R-7a to R-7c, R-8a to R-8f, R-9a, R-13a, R-14a, R-15a, R-15b split out; names moved to section 7 |
| 9 | Medium: "typed" undefined | Defined in section 3 (any recorded change, even if cancelled, kept through parking); both cases in AC-11 |
| 10 | Low: "R-19" in the look questions meant spec 381's | Fixed |
| 11 | Low: *(fake)* undefined | Defined in section 5 |
| 12 | Low: Q-1 misses "set aside without opening the sheet" | Q-1 (b) |
| 13 | Low: #545 still open | #545 merged in PR 578; sections 6, 7 and 11 re-read on 65b8a9b |

### Architect confirmation pass (clean context, on e5a341a, code at 65b8a9b): REVISE, BLOCK on A3, A5, B1

Asked only whether findings 1 to 5 are closed and whether the revision opened a new way to lose a
Draft or hold keys too long. Findings 1, 2 and 4 closed; 3 and 5 not; three new ways found. All
answered in this revision:

| # | Finding | Answer |
| --- | --- | --- |
| A2 | Parking "before the command is taken" in `show_when` can fall after `card_replaced` has cleared the card, and the step is dropped | Section 7: parked before `card_replaced`; covers the sheet's shortcut too |
| A3 | A second Draft asked while the first is still writing passes `draft_request`; the later park evicts the first with its edits; the re-park after a refused restore can overwrite too | R-5 counts a write in flight; R-5a; `writing` flag and a `park` that never replaces (section 7); AC-4 |
| A4 | A held morning card rises only when the sheet ends, not when a Draft ends | Section 7: `rise_held` also on a Draft's end and on a park by the user's own action; AC-10 |
| A5 | A Draft finished during a dictation stays parked behind a frozen "Writing a draft…" state | Section 7: `after_kept_panel` replaces the Draft's own writing state with it; AC-6 |
| B1 | The read-first, saved, failed and drafts-off states got `sheet_frame` and lost the linger, holding ↵ and Esc with no limit ("Read this thread?" read by ↵ typed in Slack); R-15 contradicted AC-14 | R-12a: every draft panel state holds keys for at most 60 s; R-14: only a Draft and its writing and saving states skip the linger; AC-11, AC-14, two pre-mortem rows |
| B2 | A restored untyped preview took ↵, ⌘K and Esc again for 60 s, on a timer, while he typed elsewhere | R-8c, R-10, R-12: a restored Draft holds no keys for the rest of that Draft; AC-11; owner summary line 5 |

Two fields holding the keyboard at once: none found (`set_view` releases the Edit form at every
change, and a restore does not give it back).

### Second architect confirmation pass (clean context, on 2684e2b, code at 3e89814): BLOCK on A5 and B-new

A3 and B1 closed. Each remaining finding and its answer:

| # | Finding | Answer |
| --- | --- | --- |
| A5 | Nothing runs the restore: a dictation ending with a card on the panel gets `Keep`, which does nothing; `after_kept_panel` runs only from `hide_as` and the bead path; `notice_waits` stops for every `card` view; the writing state has no linger and no buttons, so the parked Draft stays hidden until the sheet opens | Section 7: the `Keep` branch calls `after_kept_panel` at `Status::Idle` when the writing state of the parked Draft is on the panel, and `notice_waits` lets that case through; AC-6a *(fake)* runs the whole path |
| B-new | ⌘↵ on the Edit form rebuilds the view through `mail_draft::rebuilt` and `card_view` and holds its keys again, so `typed`, restored and `keys_until` reset and the preview takes ↵, ⌘K and Esc for 60 s; ↵ in Slack then saves | Section 7: every rebuild carries the three flags and ⌘↵ sets `typed`; AC-11 adds "typed then applied" and "restored, Edit, ⌘↵ with no change" |
| N1 | `writing` set when the write starts lets two quick presses both pass, since `start` spawns `first()` before `write()` | Set under the `draft_request` lock when the request comes in (section 7); AC-4 |
| N2 | A Draft that finishes during a dictation is parked in `arm_command_card`, not through `parked_draft`, so it is not marked restored | R-7e; section 7 marks it there too; AC-6 asserts no keys |
| N3 | On master today: Esc on "Writing a draft…" does not stop the write; the Draft later appears holding keys and can replace a ticket card he is answering | This spec fixes both: R-15c (closing the writing state ends the Draft, its result discarded) and R-7d (a finished Draft never replaces another card; it parks), with R-7e (no keys); AC-6, AC-6a, AC-14. Lands in slice 2 |

### Third architect confirmation pass (clean context, on e13331f, code at a2087632): CLOSED, no new blockers

A5 and B-new closed; N1 to N3 handled. Three non-blocking gaps, worded in:

| # | Gap | Answer |
| --- | --- | --- |
| W1 | The restore gate "the writing state is still the card on screen" strands a Draft when a dictation's message ("nothing heard") replaced the writing state: after its linger `hide_as` calls `after_kept_panel` with an empty panel, and the gate parks the Draft again every time | Section 7: the gate is "the panel is empty, or the parked Draft's own writing state is on it" |
| W2 | `writing` cleared only "when its card is armed" stays set for good after an R-7c or R-7d result is parked | Section 7: cleared whenever the result is delivered (armed, parked, failed, or discarded by the cancel mark) |
| W3 | The cancel mark must belong to its request, or a new request resets it and a closed write reappears beside the new Draft; a close after R-7c parked the result must drop that parked Draft | R-15c's second sentence; section 7: a mark per request, and a close drops a parked result |

### Critic of slice 1 (clean context, PR 633, 7 December 2026)

Two independent reviews of slice 1: one MERGE, one FIX FIRST. Each finding and its answer:

| # | Finding | Answer |
| --- | --- | --- |
| S1 | A parked Draft's mark was in Today's group, so the look at Today when the sheet opens after a click park cleared it (R-8e) | A group no look clears (`Group::Parked`); `parked_mark` uses it |
| S2 | A quiet key was dropped by any read, so a read already in flight used it up and the moment played | A quiet key goes only once a read holds it |
| S3 | `runtime::park` still replaced a parked Draft, a live path now that previews park (R-5a) | `park` goes through `pill::park_into` |
| S4 | ⌘↵ rebuilt the view without its flags, a live path | `card_draft_apply` wraps it in `pill::draft_rebuilt(old, new, true)` |
| S5 | `Card::answer` did not check the window, so only a timer stood between ↵ and a save | `answer` takes the time and answers only keys `keys` holds then |
| S6 | `rise_held` on a park by a "Hyper, …" card would show the morning card over the card he just asked for | R-8f and AC-10 amended: held cards also wait while a Draft is parked, and rise when the Draft ends or the panel is free with no Draft shown or parked; `holds_rising` takes `parked` |
| S7 | `on_ready`'s caller could tell the writing state from the saving state only by its title | `CommandView.working` names the step; `is_writing` reads it |
| S8 | Slice 1 claimed AC halves it does not prove | Section 11 lists only what each slice proves; AC-8 and AC-16 move to slice 2's runtime tests |

The architect pass is closed. The owner answered section 12 on 6 December 2026 ("All as
proposed"). He approved the spec on the same day, in his words: "Spec 577 approved". The
look questions in section 8 still wait for the style coordinator.

**After the answers:** both passes' findings are answered above. Q-1 to Q-7 take their proposals
(section 12). The owner approved the spec on 6 December 2026 ("Spec 577 approved"); the look questions
wait for the style coordinator.
