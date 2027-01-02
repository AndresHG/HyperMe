# The Learned page and its switches

For [the spec](spec.md), R-9 to R-15, R-21, R-22, R-26 and AC-33, and [the intake](intake.md), R-64 to R-70 and R-82 to R-90. Issue #12. 27 December 2026. **Approved by the owner on 28 December 2026, with L-1 to L-5 as proposed; the settings page shows in one place where Hyper learns from, approved the same day on its own mockup.** [Mockup](../../docs/ux/learned-page.html), with invented data: `#page`, `#all`, `#sheet`, `#empty`, `#settings`, `#settings-on`, `#home`. An architect, a critic and a design pass read the first version; what they found is in this one.

What is behind it is built and has no screen: the list, Undo, Wrong and the change of a link (`learned.rs`), what waits and its yes and no (`intake_store.rs`, `learning.rs`), learning from questions (`questions.rs`).

## 1. What the owner decided (28 December 2026)

| | Question | His answer |
| --- | --- | --- |
| L-1 | An eighth section in Home, **Knowledge**? The sidebar takes no new one without his word (`docs/UX.md`) | Yes, the last one, so that no ⌘ key he knows changes. After Meetings if 0.4 brings one |
| L-2 | Undo and Wrong are two things. Both on every row? | Only **Undo** on the row. A click opens the fact, where Undo, Wrong and Forget each say what they do |
| L-3 | Where does he learn that something waits? | One line on the Home page, "4 facts wait for you · Review", as suggested words have, and the violet dot that Home has already. No notice on the bubble |
| L-4 | After **Discard**, may the same words from another chat wait again? Today they do | No: the same words about the same page are not asked again |
| L-5 | The sentence he says yes to when he turns on learning from Chat (R-115) | The one in R-115 |

The pages of people, companies and projects are not in this: they are files he can open, and get their own design.

## 2. The page

- R-105. The section **Knowledge** and its page in Settings shall be there for everybody from 0.5, on a fresh install and after an update, with no switch (owner, 28 December 2026, "Sí, encendido"). Learning from Chat stays off until the user turns it on (R-116). Being there and being looked at send nothing and make no folder and no file (R-113): the folder is made at the first "Hyper, remember …", also when its card is then closed with nothing saved.
- R-106. It has two parts: **Waiting for you**, and what was learned, by day, the newest first, 50 at a time. With nothing waiting the first part is not there; with more than three it shows three and **Show all 5**. Search looks in the words, the page's name and the exact words quoted, of both parts and of all rows, on the Mac; *Keep all* then takes only the rows on screen.
- R-107. **A row that waits** shows the fact, whom it is for, where it comes from and the exact words, whole. What it asks depends on why it waits, the first that applies:

| Why (`intake::Why`) | It asks |
| --- | --- |
| Nobody known has this name | "Who is Kim Sample?": **A person** · **A company** · **A project**, without the last for a commitment |
| Not sure whom, or no name was given | "Which Alex?" or "Whose is this?": the pages that fit now, with what tells them apart and nothing private, three at most · **Someone else…**, a field over the names of all pages |
| May be private | the tag *Private* and "Not used in drafts or summaries" (R-81); **Keep as private** |
| Somebody else says it of the user | "Somebody says this of you": **Keep** |
| Its page could not be written | "Kept, not on its page yet": **Try again**. Discard here takes the yes back first, so that nothing is saved when the folder returns |
| Shown first | **Keep** |

  Each has **Discard**. The most important come first, then the oldest.
- R-118. **A row says what else a yes does.** A fact that ends another shows "Replaces: The launch is on 12 January"; one that contradicts another shows "Does not agree with: …". The yes carries those words too, and does nothing if they are no longer true. Such a row is never in *Keep all*.
- R-119. **An answer about a name is a yes to the row it was given on,** and to no other. The page is made if it is new, the fact is checked again on that page (words called wrong there, already there, a commitment on a project, about the user), and it is saved, unless it may be private: then the row asks that next. **Only "Who is Kim Sample?", for a name nobody has, passes on to the others that waited for that new name:** they get the page, are checked in the same way and go on waiting to be shown, now with **Keep all** when they are three or more. "Which Alex?" and "Whose is this?" settle their own row alone, since the next one may be another Alex. A row that turns out to be known already, or called wrong, goes and says so.
- R-108. **Two that disagree** (R-12) ask in the same part: "Which is right about Acme?", each with its date and who said it and **This is right**, and **Keep both**. The one not chosen goes to History as replaced. *Keep both* is remembered, and the two are not asked about again.
- R-109. **A learned row** shows the time, the fact, its page and its source, and **Undo**. One that is not current has its words struck through and says *Replaced* or *Wrong*; it has no Undo. One that is private says so. Undo works also after the page's own changes to that fact, a name corrected or the private mark taken off.
- R-120. **A wrong click can be taken back.** After an answer about a name, Wrong, a choice between two, *Keep both*, the private mark taken off, or Discard, the row stays where it was, says what was done and offers **Undo**, until the page is left. Undo of an answer brings the question back on every row it touched, and a page made by it goes if nothing else is on it; a fact of another row that got its own yes meanwhile stays, and the page with it. What was discarded is held by the app, not by the page, until then; if its chat was deleted meanwhile, Undo says so and brings nothing back (R-90). A Forget drops all that is held here ([its card](forget.md), R-130).
- R-110. **The fact, opened:** its words, its page and state; the exact words it comes from, who said them and when, and a link to the chat when it is still there; what it replaced; each name in it and the page it leads to, with "Not this one", and a name that leads nowhere, with "Say who"; the private mark, with what it does (R-81), which only here can be taken off (R-26). Then what can be done, each with one line that is true for this fact:
  - **Undo**: "Takes it back. “The launch is on 12 January” is current again." It does not wait again.
  - **Wrong**: "Crosses it out. These words are not learned again about Website redesign." When it had replaced another: "“The launch is on 12 January” does not come back; Undo does that."
  - **Forget…**, in red, when its card is built.
- R-111. **Nothing is done to words the user did not see.** Each action takes the fact with the words that were on the screen; when the page changed since, nothing is done, the row is read again and says "It changed meanwhile". After each action the list is read again. A place where a fact may still stand (`left`) is named.
- R-112. **Keep is the user's own yes and works with learning turned off**, since nothing leaves the Mac by it. This is for facts from questions only, and needs neither a model nor a limit; any other source keeps today's check until its adapter exists. In one turn on the folder: the chat is looked for, the fact is read again and compared with what was shown, and it is saved. If its chat was deleted the row goes, with "Its chat was deleted" (R-90); if History cannot be read, nothing is kept and the row says so. R-59 and AC-39 are amended with this.
- R-121. **What was kept is never out of sight.** The page finishes, when it opens and after each action, what a yes had left half done, with learning off too. Until it is on its page it is shown as "Kept, not on its page yet".
- R-113. A folder that cannot be opened, or that is not HyperMe's, shows its reason and **Show in Finder** in place of the list, and what waits stays. A page or a waiting fact that cannot be read is counted in one line, and so are the pages that are missing, by name: "The page of Acme is not in the folder; its facts are not used". Opening the section never makes the folder: when there is none, it is the empty page.
- R-114. Empty, it says how to begin: "Say “Hyper, remember that Alex prefers calls” and it shows here", and that learning from Chat is off, with a link to its settings.
- R-122. **Home's line** counts the facts that wait, from the app's own file. It leaves out two that disagree, which are found by reading the folder, and the page shows.

## 3. Settings, Knowledge

- R-115. A page of its own in Settings, with:
  - **Folder:** where it is, and Show in Finder.
  - **Model**: those of the user's own providers that can be used (R-83: a price, tools). None is chosen; the first line says "Choose one".
  - **Monthly limit**, in dollars, empty until the user writes it; what was spent this month. When it is reached, the line says so and when it goes on.
  - **Learn from what you ask in Chat**, off, and greyed until the two above are set. Off when *Keep chats* is off, and says why. Its text (L-5): "When a chat names somebody or something Hyper knows, all your questions in it go to Anthropic, private matters too, with what Hyper knows about them and about you, except what is marked private. Only chats that begin from now on. What comes of it waits for your yes." The privacy line behind it is the owner's (28 December 2026, "Sí, la apruebo"): "When the user turns on learning from Chat, the questions of a chat that names somebody or something Hyper knows may go to the provider they chose for learning, with what Hyper knows about them and about the user, except what is marked private."
- R-116. Turning it on writes `since` with this moment; off removes it, and what waits stays (R-70). **Whatever makes the switch show off removes `since`**: another model or provider, the limit emptied, *Keep chats* turned off. It never comes on again by itself. The setting and `since` are written in one write, so that no question goes to a provider the user did not agree to. The yes names the provider and the model on the screen, and is refused if the file has others by then. A `since` written by hand in a form that cannot be taken out makes the change an error. **Off is written before anything waits for the folder, and no request begins after it**; one already sent is not called back, and nothing of it is saved.
- R-117. When learning stopped by itself, the page says why in one line: the month's limit, today's 50 reads, the key refused, or the model gone. Also when the limit is less than one answer may cost, in any month, and when the provider's key was taken away. A refusal is told only of the provider and model that gave it. When it cannot be read whether learning is on, the page says so and shows no switch. The month and the day, and a missing model and a switch that is off, are told apart, which today they are not.
- **Where Hyper learns from is one compact place, not a pile of switches** (owner, 28 December 2026): Chat, Mail, Meetings, with room for to-dos. The row of Chat is the switch above. Mail's row shows and cannot be turned on: no mail is read, listed or counted before his answer to OPEN 1 (`sources.md`). Meetings only shows its state, since learning is turned on where meetings are. The words of Chat's row (L-5) show from the moment there is a model and a limit, so before the switch is turned on. Until meetings can teach, their row says *Not yet* too. Drawn in the [mockup](../../docs/ux/learned-page.html), `#settings`, `#settings-on` and `#settings-later`; **approved by the owner on 28 December 2026** ("Sí, me vale"), for this place in Settings only: not learning from mail or to-dos, nor turning on learning from meetings. To-dos has its row, *Not yet*, from the first version. What to-dos would bring is in [todos.md](todos.md).
- `Privacy` gets the same line about the questions and the provider, as it has for each other use.

## 4. How it is made

- **The logic is in `hyperme-platform/src/knowledge_page.rs`**, tested on Linux: the questions and their order, the actions, the reasons, the rules of the switch, search. The app's file, `app/src-tauri/src/knowledge_page.rs`, holds the commands, the turn on the folder (`remember_card::TURN`), the clock and the places, and no rule. One Svelte page, `home/Knowledge.svelte`, and one for settings, `settings/Knowledge.svelte`.
- **Reused:** `Sheet`, `Button`, `groupByDay`, the search field and rows of Commands, `home://refresh`; the questions of the remember card, `Asked::whose` and `what_is` (three pages, twins told apart, nothing private), made general so that both use them; `merge::new_page`; `learned::{list, undo, wrong, relink}`.
- **Three deliveries**, each reviewed and checked alone:

| | What | Why in this order |
| --- | --- | --- |
| A | The functions, with their tests on Linux. Nothing calls them | Where a fact could be lost or let out |
| B | The page and Home's line | What waits can be seen and corrected |
| C | The settings page and Privacy's line | Last, so that nobody can turn learning on before they can see what waits |

- **What A adds** (it also changes R-66 and AC-41 of the intake, which said that one yes saves the others: for facts that are shown first it does not):
  - *Settle on this page* (core): sets the page, takes away only the question about the name, and repeats the checks that need a page. Today `is_whom` and `accept` repeat none, and `accept` takes away *Private* too. What the fact may replace is not known for a name without a page; then both stay.
  - Keep for a fact from a question, without model, price or limits, and with an unreadable History as a no; what else a yes does, sent along (R-118); `finish` for the page, and the list of what has a yes and is not written yet (R-121); Discard of such a one.
  - "Keep both" as a settled pair in the log; the private mark taken off, as a `Change`; words discarded, kept as a mark (L-4); putting back what was discarded; a list that leaves out settled pairs taken back.
  - Undo that follows the page's own later changes (today `undo_fact` compares with the first line and says "Edited since").
  - For the list: what a fact replaced, whether its chat is there, how many pages could not be read and which are missing.
  - The reasons of R-117.
  - One write of the settings for R-116 (Settings' `save` writes one key a call). *Keep chats* is turned off from Privacy, by `settings_set("history", …)`: that write removes `since` too.
- **The words cross to the page** and stay in it only while it is open. No word goes to a log or a trace (R-79): errors name the kind only.
- **Cost:** nothing while the page is closed but one count when Home opens. The page reads the folder's log and all its pages for each opening and action. **Measured on Linux with 10,000 facts before B is written;** over 200 ms, the list gets an answer of its own first.
- No new crate.
- **Not here, and where:** two copies the user edited differently (R-16; until then the page shows the words of the fact's own page), the question "deleted, or still syncing?" with its answer (R-7; here only the line of R-113), and the suggestion to mark a typed line private (R-26, before any draft uses facts): with the pages of people, companies and projects. Forget: its own card.

**Not chosen:** a tab in History (History is what he said, this is what is true; mixing them hides what waits); two lists with a switch between them (what waits would be behind a click); a card on the bubble for each fact (he asked to be left alone while he works).

## 5. Acceptance criteria

- AC-73. On a fresh install, and after an update with the settings and the chats of before: the section and the settings page are there, learning from Chat is off, nothing is sent, no folder and no file is made by looking, and no key known before changes. (R-105, R-113) [check: kb_page::a_fresh_install, kb_page::an_update, home::sections_list_only_what_exists; e2e::knowledge_on_a_fresh_install, e2e::knowledge_after_an_update]
- AC-74. One waiting fact of each kind asks what R-107 says, and each answer does it; a private one is saved private and by no answer about a name, nor by *Keep all*. (R-107) [check: kb_page::each_why, pages::knowledge]
- AC-75. With facts made by the path of the questions: "A person" for a new name makes one page and saves the fact of that row; the others of that name wait to be shown, with that page. "Which Alex?" answered on one row leaves the question on the other rows that say Alex. Words called wrong on a page, given to it by an answer, are not saved; a private one asks; a commitment is not offered a project. (R-66, R-119) [check: kb_page::one_answer_for_the_name, kb_page::checked_again_on_its_page]
- AC-86. A fact that ends another, or contradicts one, says so on its row and is not in *Keep all*; if the other changed meanwhile, Keep does nothing. (R-118) [check: kb_page::says_what_it_replaces, pages::knowledge]
- AC-87. An answer about a name, Wrong, a choice between two, *Keep both*, the private mark taken off and Discard are each taken back by their Undo, and all is as before. (R-120) [check: kb_page::a_wrong_click]
- AC-88. The folder goes away between the yes and the write: the fact is shown as kept and not on its page yet, and is saved, once, when the folder is back, with learning off. Discarded while it is away, it is never saved. (R-121) [check: kb_page::kept_and_not_yet_there]
- AC-89. The private mark taken off: only then is a fact whose words are not on the list of private words among those that may be sent; one whose words are on it stays out, and the page says so. (R-26, R-110) [check: kb_page::no_longer_private]
- AC-76. Two that disagree: choosing one ends the other, *Both* keeps both, and neither is asked about again after a restart. (R-108) [check: kb_page::which_is_right]
- AC-77. Undo brings back what was replaced; Wrong strikes, and the same words from another chat are not learned again for that page. Undo works after "Not this one" and after the private mark is taken off. Each line says what then happens. The page shows it without being opened again. (R-109, R-110) [check: kb_page::undo_and_wrong, kb_page::undo_after_our_own_change, e2e::knowledge_page]
- AC-78. The page's file is edited between the list and the click: nothing is written, and the row shows the new words. (R-111) [check: kb_page::changed_meanwhile]
- AC-79. Learning is off and Keep is pressed: saved, with no request. The chat is deleted, or History cannot be read, and Keep is pressed: not saved, and said. A fact from another kind of source is not saved with learning off. (R-112) [check: kb_page::keep_when_off]
- AC-80. A foreign folder, a page that cannot be read, a missing page and a broken waiting fact each show their line; with no folder, none is made. (R-113) [check: kb_page::says_what_it_cannot_read, pages::knowledge]
- AC-81. The switch cannot be turned on without a model and a limit; on, it writes this moment; another model, the limit emptied and *Keep chats* off each turn it off, and putting them back does not turn it on; at no moment does the file hold the new model with the old `since`. The text is the one approved, with the provider's name. Turned off while the folder is stuck, it is in the file at once, and a read that waits or has connected sends nothing. (R-115, R-116) [check: kb_page::the_switch, pages::knowledge_settings, knowledge_page::off_waits_for_nothing, kb_questions::off_with_the_folder_stuck, kb_questions::off_while_the_folder_is_read, e2e::learning_settings]
- AC-82. The key refused and the limit reached each show their reason in Settings. (R-117) [check: kb_page::why_it_stopped]
- AC-83. In the app, on the test rig: a question teaches, Home says that something waits, Keep saves it on its page, Undo takes it off. [check: e2e::knowledge_page]
- AC-84. No planted word of a fact, a quote or a name is in the app's log after all of these. (R-79) [check: kb_page::no_words_in_the_log]
- AC-85. The page, the opened fact, the settings and the empty page look as approved, light and dark, at 900 × 600 and wider; all is reached by keyboard. **Not done: that each control of the settings shows that it has the keyboard; moved to 0.6, [#1707](https://github.com/AndresHG/hyperme/issues/1707).** (AC-33) [check: pages::knowledge, pages::knowledge_settings, pages::knowledge-by-keyboard]
- AC-90. Discarded words are not asked again for that page from another chat, and are kept as a mark, never as words. (L-4) [check: kb_page::not_asked_again]
