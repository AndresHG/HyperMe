# Mail Draft in the quick-sheet panel beside Hyper

**Status:** draft. Not approved. No production code until it is.
**Issue:** [#577](https://github.com/AndresHG/hyperme/issues/577). **Size:** L by process: it changes
the pill panel's views and keys (an interface), moves a surface spec 507 builds on, and needs more
than one pull request. **Version:** 0.3, behind the 0.3 switch, like the Draft itself.
**Written against:** `master` at 37afd1e (PR 568, issue #561, merged).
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

The last line is read as R-12 below and confirmed with him as Q-3.

## 3. Words

- **Draft panel:** the pill panel showing a Draft, under a new view kind `draft`.
- **Sheet frame:** the size and place `sheet_panel::frame` gives the quick sheet (420 × 520 pt,
  8 pt from Hyper, shrunk to fit the screen).
- **Edit form:** the Draft's form (`DraftView.editing`), as today.
- **Held keys:** keys the panel takes from the app in front without becoming key (`card_keys`),
  as the card and the sheet do today.
- **Parked:** #561's word: a Draft set aside, with what was typed, while another card shows.

## 4. Requirements

### Where the Draft shows

- **R-1.** When a Draft starts (from the morning card's Draft button, a Reply task in Today, or a
  draft asked in a Chat mail thread), HyperMe shall show it in the draft panel, at the sheet frame
  beside Hyper, and never as a 360 pt card.
- **R-2.** The draft panel shall show every state the Draft card shows today: writing, read
  first, the preview, the Edit form, saving, saved, drafts off, failed with Retry, and nothing
  saved. Their words and order do not change in this spec.
- **R-3.** While the quick sheet is open and a Draft starts, the draft panel shall take the
  sheet's place in the same panel; the sheet closes as it does for a command card (spec 391 R-53).
- **R-4.** The draft panel's size and place shall come from the same function as the sheet's
  (`sheet_panel::frame`), so the two never drift apart; it is not resizable while the sheet is not
  (spec 391 slice 3b).

### Dictation and the cursor (#561, unchanged rules on a new view)

- **R-5.** While a dictation runs, the draft panel shall stay on screen (`pill::dictation_panel`
  returns Keep for `draft` as for `sheet` and `card`), and Hyper shows the dictation pill.
- **R-6.** When a dictation starts while the Edit form holds the keyboard, its words shall go into
  the form at the cursor of the focused field (`Target::EditForm`); otherwise they shall go to the
  app in front. The target is fixed at the first status (spec 391 R-26 as amended by #561).
- **R-7.** Words meant for the app in front shall be only copied, never pasted, while a field of
  the panel holds the keyboard or the panel is key (#561's `PASTING` guard and `words_go`).
- **R-8.** When a "Hyper, …" command card takes the panel while a Draft shows, the Draft shall be
  parked with what was typed, and shall come back in the draft panel, in its Edit form if it was
  open, once the panel is free (#561's `parked_draft` and `after_kept_panel`), at the sheet frame.

- **R-8a.** Parking a Draft shall release the key holder (`KEY_HOLDER`, `KeyHolder::EditForm`)
  before the sheet or the command card takes the panel, and restoring a Draft shall never take the
  key holder back: the Edit form holds the keyboard again only after a click on it (#561's restore
  rule). At every moment at most one field holds the keyboard.
- **R-8b.** While a Draft is parked, Hyper shall show its waiting mark (spec 391 R-31, "a card left
  without an answer") until the Draft comes back or ends (Q-5; today #561 parks silently).
- **R-8c.** Every key answer and click on the draft panel (Esc, Edit, Save, Drop, More, ⌘K) shall
  carry the serial of the Draft it was read under and act only if that Draft is still the current
  card (issue #545's `take_for(serial)` rule), so a "Hyper, …" card that takes the panel between
  the key and its action is never acted on in the Draft's place.

### Keys and focus

- **R-9.** The Edit form in the draft panel shall be the only field of the draft panel that takes
  the keyboard, and only after a click on it or on Edit (spec 391 R-24 extended: the ask box on the
  sheet, the Edit form on the draft panel; never both).
- **R-10.** While the preview shows and the Edit form is closed, the draft panel shall hold the
  Draft card's keys as today (↵ saves when To is set, ⌘K opens More, Esc drops), without becoming
  key (`Card::keys`).
- **R-11.** While the Edit form holds the keyboard, ⌘↵ shall apply and Esc shall cancel the form,
  as today, and the panel shall hold no other keys.
- **R-12.** After the user has typed in the Edit form during a Draft, the draft panel shall act on
  clicks only for the rest of that Draft: it shall not take ↵, ⌘K or Esc back as held keys, and
  Save, Edit, More and Drop are buttons (the owner: "the card stays click-only for now"; Q-3).
- **R-13.** Every path that saves shall go through the action gate and the `Confirmer`, as today
  (`mail_draft::save`, `actions::run_draft`); a click on Save is the same confirmation as ↵.

### What closes it, and what does not

- **R-14.** The draft panel shall not close on the sheet's two-minute idle, on a click outside it,
  or when another app comes to the front: a Draft is never lost to a timer or a stray click.
- **R-15.** The draft panel shall close when the Draft ends: saved (after the saved state's linger,
  as today), dropped (Esc or Drop), drafts switched off, or the 0.3 switch turned off
  (`mail_draft.rs`, the switch-off rule).
- **R-16.** When the user clicks Hyper while the draft panel shows, HyperMe shall park the Draft
  (R-8) and open the quick sheet; when the sheet closes, the Draft comes back (Q-1).
- **R-17.** When the user drags Hyper while the draft panel shows, the draft panel shall move with
  Hyper to the sheet frame at its new place, not close (Q-4).
- **R-18.** When the Draft ends, the panel shall close and leave Hyper at rest; it shall not
  reopen the sheet, even if the sheet was open before the Draft (Q-2).

### Other cards and surfaces

- **R-19.** Ticket, event, voice-command and answer cards shall stay cards, at the card's size and
  place; only the Draft moves.
- **R-20.** No Draft text shall reach logs, traces or the command log beyond what spec 381 slice 6
  allows; the move adds no new store of Draft text (the typed buffer stays in memory, as #561's).

## 5. Acceptance criteria

Each test cites its AC. *(pure)* is a Rust unit test of a pure rule; *(page)* a Playwright page
test with the mock; *(live)* the owner's check on the installed app.

- **AC-1** *(pure)* A Draft step shown through `show_command_card` gets the view kind `draft` and the
  sheet frame for Hyper's place; a ticket, event or command card gets `card` and `CARD_WIDTH` at
  `card_origin`. (R-1, R-4, R-19)
- **AC-2** *(page)* Each of the nine Draft states renders in the draft panel with the same words
  as the card renders them today (the existing `pill-draft-card` steps, moved). (R-2)
- **AC-3** *(pure)* With the sheet open, starting a Draft ends the sheet view (one `Close` reported)
  and shows `draft`. (R-3)
- **AC-4** *(pure)* `dictation_panel(Some("draft"))` is Keep; `latch` with `EditForm` held returns
  `EditForm` on `draft`; `focus_after` is true for `draft` with the form open and false with it
  closed. (R-5, R-6, R-9)
- **AC-5** *(pure)* `words_go` for a dictation latched to the app while the draft panel's form holds
  the keyboard is Clipboard, never Paste. (R-7)
- **AC-6** *(pure)* A command card arriving while the draft panel shows parks the Draft with its
  typed text; freeing the panel shows `draft` again at the sheet frame, the form open and refilled.
  (R-8)
- **AC-6a** *(pure)* Park a Draft whose Edit form holds the keyboard, open the sheet and give
  the ask box the cursor, close the sheet, restore the Draft: exactly one holder at each step
  (EditForm, then Nobody, then AskBox, then Nobody), never EditForm and AskBox together, and the
  restored Draft's holder is Nobody until a click. (R-8a)
- **AC-6b** *(pure)* While a Draft is parked, the waiting-mark rule reports a waiting card; once it
  is restored or ended, it does not. (R-8b)
- **AC-6c** *(pure)* A key answer read under a Draft's serial, arriving after a command card took
  the panel, does nothing: no save, no drop, no Edit on the command card. (R-8c)
- **AC-7** *(pure)* Keys on the draft panel: the preview with To set holds ↵, ⌘K and Esc; with To
  empty no ↵; with the form open none; after a typed buffer was recorded in this Draft, none.
  (R-10, R-11, R-12)
- **AC-8** *(page)* After typing in the Edit form and applying, Save, Edit, More and Drop are
  buttons that work by click; pressing ↵ in the page does not save. (R-12)
- **AC-9** *(pure)* The idle rule never closes `draft`; the Outside and app-switch close causes
  leave `draft` open; Esc (held), Drop, saved, drafts off and the switch off each close it once.
  (R-14, R-15)
- **AC-10** *(pure)* `on_click` on `draft` parks the Draft and opens the sheet; closing the sheet
  brings the Draft back. A drag re-places `draft` at the new sheet frame. (R-16, R-17)
- **AC-11** *(pure)* After a Draft ends, the view is rest (no `sheet`), whether or not the sheet was
  open before. (R-18)
- **AC-12** *(fake)* Save by click and by ↵ both reach `actions::run_draft` through the gate exactly
  once; a second click while saving sends nothing. (R-13)
- **AC-13** *(fake)* Spec 381 slice 6's marker-word test, extended to a Draft shown in the draft
  panel, parked and restored, finds the marker in no log, trace or command-log row. (R-20)
- **AC-14** *(live)* On the owner's Mac with the 0.3 switch on: a Draft from the morning card opens
  beside Hyper at the sheet's size; a dictation with the form open writes into the draft, and one
  with the form closed pastes into the app in front; "Hyper, add a task …" parks and brings back
  the draft with its edits; Save by click saves in Gmail. Steps and yes/no only to `docs/results/`.

## 6. Prior art and reuse

| Need | Reused | New |
| --- | --- | --- |
| Panel, size, place | The pill panel, `sheet_panel::frame`, `place_sheet` | The `draft` view kind calls the same frame |
| Draft states and save | `mail_draft.rs` steps, `CommandView` with `DraftView`, `card_command_main`, `actions::run_draft`, the `Confirmer` | Nothing in the save path |
| Dictation target | `sheet_panel::latch`, `words_go`, `Target::EditForm`, `to_field`, `PASTING` (#561) | `draft` counted where `card` is today in `focus_after`, `dictation_panel` |
| Parking | `pill::parked_draft`, `Shared.parked_draft`, `after_kept_panel`, `card_draft_typed` (#561) | Restore at the sheet frame instead of `card_origin` |
| Keys | `Card::keys`, `card_keys`, `KeyHolder::EditForm` | The click-only rule after typing (R-12): one flag on the Draft's step |
| Close causes | `sheet_panel::Close`, `idle`, `close_sheet` | Which causes apply to `draft` |
| Page | `Card.svelte`'s draft markup and Edit form (lines 17-104, 160-207), the sheet's chrome in `QuickSheet.svelte` | The draft markup moves into one component the draft panel renders; `Card.svelte` keeps no draft branch |

No library is involved: this moves an existing surface between two views of one panel.

**Rejected:** a Draft page inside `QuickSheet.svelte` under the view kind `sheet`. It would inherit
the sheet's idle close, outside-click close, ask box and tab keys, each of which R-14 and R-9 would
then have to switch off one by one. A view kind of its own sharing only the frame keeps the
sheet's rules untouched (D-1).

## 7. Design sketch

- `runtime::show_command_card` picks the view kind from the step: `Step::Mail` gives `draft`,
  everything else `card`. `show_card_as` places `draft` with `sheet_panel::frame` for Hyper's
  current place.
- `pill::focus_after` and `pill::dictation_panel` treat `draft` as they treat `card` today for the
  Edit form. `KeyHolder` keeps its two holders; the rule "the form is on a card, never on the
  sheet" becomes "the form is on the draft panel, never on the sheet".
- `sheet_panel` gains the pure rules for `draft`: `on_click` (park and open the sheet), `idle`
  (never), the close causes that apply, and the drag (re-place).
- The Draft's step carries `typed: bool`, set when `card_draft_typed` first records a change in
  this Draft; `Card::keys` returns no keys for a Draft step with `typed` set (R-12).
- Page: a `DraftPanel.svelte` (the draft markup moved out of `Card.svelte`) in the sheet's chrome;
  `Pill.svelte` renders it for `draft`.

## 8. Look questions for the style coordinator

The look is the style coordinator's. This spec does not decide any of these:

1. The draft panel's chrome: a title row (account, "Reply to …"), a close button, or the sheet's
   frame with no title.
2. Where Save, Edit, More and Drop sit, and how they read as buttons once the panel is click-only
   (R-12), against how ↵ and ⌘K hints show in the preview.
3. The Edit form at 420 pt: field sizes, how To, Subject and the text share the height, and where
   "Show all" scrolls.
4. The writing, saving, saved, failed and drafts-off states at the sheet's size: centred, top, or
   a line under the header.
5. Hyper's look while a Draft waits: the amber mark (spec 391 D-16) or not.
6. The dictation pill beside the open draft panel: alignment and spacing (R-5).
7. The change from the morning card to the draft panel, and from the draft panel to a parked
   command card and back: a cut or a movement.
8. The marks of R-19 ("from the mail", "not from you or the mail") at the panel's width.
9. Light and dark, and the tokens test, for the new component.

## 9. Effect on spec 507 (deep runs)

Spec 507 lands the deep-run result in "the Draft card" (R-32) and puts its ask card in the pill
panel (its reuse table, "The card and its keys"). After this spec, the result lands in the draft
panel, and an ask card that takes the panel parks the Draft as a command card does (R-8). Spec 507's
R-4 ("⌘↵ Deep draft on the Draft card") conflicts with R-11 here only while the Edit form is open,
where ⌘↵ applies; 507's ⌘↵ is on the preview, where this spec holds no ⌘↵. Spec 507 is amended
when it is built, not here.

## 10. Pre-mortem

It is three months later and this failed. Why?

| Failure | Answer |
| --- | --- |
| A stray click outside lost a half-edited reply | R-14, AC-9 |
| Words meant for Slack went into the draft, or into Slack while the form was open | R-6, R-7, AC-4, AC-5 (#561's latch, unchanged) |
| ↵ in another app saved a draft after the user had typed in the form | R-12, AC-7, AC-8 |
| A ticket card opened at the sheet's size, too big for one line | R-19, AC-1 |
| The draft panel and the sheet drifted to different places after a drag | R-4, R-17, AC-10 |
| The parked draft came back as a 360 pt card | R-8, AC-6 |
| Deep runs (507) built on the old card and had to be redone | Section 9 |
| Clicking Hyper with a draft open threw the draft away | R-16, AC-10 |
| The sheet's code changed under the 0.2 coordinator's work and broke its tests | Section 12, the 0.2 coordinator's check |

## 11. Slices

| # | Slice | Proves | Reviews |
| --- | --- | --- | --- |
| 1 | Pure rules: the `draft` view kind in `sheet_panel` and `pill` (frame, click, idle, close causes, drag, `focus_after`, `dictation_panel`, keys with `typed`, one key holder through park and restore, the waiting mark) | AC-1, AC-3, AC-4, AC-5, AC-6a, AC-6b, AC-7, AC-9, AC-10, AC-11 | Two (keys and dictation) |
| 2 | Wiring in `runtime.rs`, on top of #545: show, park and restore at the sheet frame, the click-only flag, save by click, every key answer by serial | AC-6, AC-6c, AC-12, AC-13 | Two (keys and dictation) |
| 3 | Page: `DraftPanel.svelte` from `Card.svelte`'s draft markup, the style coordinator's look, page tests moved | AC-2, AC-8 | One |
| 4 | Live check on the owner's Mac, through the screen queue | AC-14 | — |

## 12. Decisions and open questions

| # | Decision | Why |
| --- | --- | --- |
| D-1 | A view kind `draft` that shares only the sheet's frame, not a page inside the sheet | The sheet's idle, outside-click close, ask box and tab keys would each need switching off (section 6) |
| D-2 | Only the Draft moves; other command cards stay cards | The owner named the email draft; one-line cards fit the card's size |
| D-3 | The click-only rule lasts for the rest of the Draft once something was typed | The owner's "for now"; the simplest rule that never lets ↵ in another app save an edited draft |

**Questions for the owner** (behaviour, his to decide):

- **Q-1.** Clicking Hyper while a draft shows: park it and open the sheet, then bring it back when
  the sheet closes (proposed, R-16), or do nothing?
- **Q-2.** After a draft is saved or dropped: close the panel (proposed, R-18), or go back to the
  sheet if it was open before?
- **Q-3.** "Click-only after typing in its own form" read as: once you have typed in the draft's
  form, ↵, ⌘K and Esc no longer act on the draft until it ends, and Save, Edit, More and Drop are
  clicked. Right?
- **Q-4.** Dragging Hyper while a draft shows: the draft moves with Hyper (proposed, R-17), or
  closes like the sheet?
- **Q-5.** While a draft is set aside for a "Hyper, …" card, should Hyper show its waiting mark
  (proposed, R-8b), or stay quiet as it does today?

## 13. Non-goals

- Resizing the draft panel (spec 391 slice 3b).
- A Draft button in the quick sheet's Today tab.
- Keys back on the panel after typing (R-12's "for now").
- Moving ticket, event or answer cards.
- Any change to what the Draft says, who it goes to, or how it is saved.

## 14. Design review

### The 0.2 coordinator's collision check (on 0bffbb4)

No rule misread; the reading of R-53 matches how command cards work. Each note and its answer:

| # | Note | Answer |
| --- | --- | --- |
| 1 | Issue #545 (key answers carry the serial they were read under, `take_for(serial)`) lands first; a "Hyper, …" card can take the panel between a key and its action | R-8c and AC-6c; slice 2 is built on top of #545 |
| 2 | PR 572 (R-50 docs) is open on `specs/391-dot-quick-sheet/spec.md`; this spec's amendments to R-24 and R-26 touch the same file | Text only. The amendments are written into spec 391 when slice 1 lands, on whatever master holds then; this spec does not edit spec 391 now |
| 3 | Parking must release the key holder before the sheet or command card takes it, and restoring must never take it back; add a pure test | R-8a and AC-6a (park, sheet, restore leaves one holder) |
| 4 | Slice 3b (#494: a sheet opened already slid jumps on the first grip move) is not in progress; reusing the frame inherits that bug and its fix | Known issue, not a dependency: the draft panel is not resizable until slice 3b (R-4), and #494's fix applies to both through the shared frame |
| 5 | Spec 560 slice 1b moves the email role to native clients, likely in `mail_draft.rs`'s generation path | This spec's slices stay out of the generation code (`mail_draft::write`, the draft request builder, the provider calls). Slice 2 touches only `mail_draft::card_view`, the Draft's step flag (`typed`) and `runtime.rs`'s card wiring |
| 6 | Does a parked Draft show Hyper's waiting mark (spec 391 R-31)? Today #561 parks silently | Proposed: yes (R-8b, AC-6b), asked as Q-5 |

### Architect pass

*(To be filled.)*

### Critic pass

*(To be filled.)*
