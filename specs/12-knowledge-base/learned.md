# The Learned page and its switches

For [the spec](spec.md), R-9 to R-15, R-21, R-22, R-26 and AC-33, and [the intake](intake.md), R-64 to R-70 and R-82 to R-90. Issue #12. 27 December 2026. **Design; no code before the owner has seen the mockups.** [Mockup](../../docs/ux/learned-page.html), with invented data: `#page`, `#sheet`, `#empty`, `#settings`, `#home`.

What is behind it is built and has no screen: the list, Undo, Wrong and the change of a link (`learned.rs`), what waits and its yes and no (`intake_store.rs`, `learning.rs`), learning from questions (`questions.rs`).

## 1. What the owner decides

| | Question | Proposed |
| --- | --- | --- |
| L-1 | An eighth section in Home, **Knowledge**? The sidebar takes no new one without his word (`docs/UX.md`) | Yes, the last one, so that no ⌘ key he knows changes. After Meetings if 0.4 brings one |
| L-2 | Undo and Wrong are two things. Both on every row? | Only **Undo** on the row. A click opens the fact, where Undo, Wrong and Forget each say what they do |
| L-3 | Where does he learn that something waits? | One line on the Home page, "4 facts wait for you · Review", as suggested words have, and the violet dot that Home has already. No notice on the bubble |

The pages of people, companies and projects are not in this: they are files he can open, and get their own design.

## 2. The page

- R-105. The section **Knowledge** shall show only while the knowledge base is on, which today is a build started with `HYPERME_KNOWLEDGE=1`. With it off nothing of this is on screen, in the settings or asked of the disk.
- R-106. It has two parts: **Waiting for you**, and what was learned, by day, the newest first, 50 at a time. With nothing waiting the first part is not there. Search looks in the words, the page's name and the exact words quoted, of both parts, on the Mac.
- R-107. **A row that waits** shows the fact, whom it is for, where it comes from and the exact words, whole. What it asks depends on why it waits, the first that applies:

| Why (`intake::Why`) | It asks |
| --- | --- |
| Nobody known has this name | "Who is Kim Sample?": **A person** · **A company** · **A project** · Discard. One answer frees every fact that waited for that name (R-66) |
| Not sure whom | "Which Alex?": the pages that fit now, with what tells them apart, three at most · **Someone else…**, a field over the names of all pages · Discard |
| May be private | the tag *Private*; **Keep private** · Discard |
| Somebody else says it of the user | "Somebody says this of you": **Keep** · Discard |
| Its page could not be written | "Its page could not be written": **Try again** · Discard |
| Shown first | **Keep** · Discard |

  A fact that waits for two things asks the second after the first: a private one never goes in by an answer about a name. When three or more of one source wait only to be shown, their group has **Keep all**; it never takes any other (R-66). The most important come first, then the oldest.
- R-108. **Two that disagree** (R-12) ask in the same part: "Which is right about Acme?", each with its date and who said it, and **Both**. The one not chosen goes to History as replaced. *Both* is kept, and the two are not asked about again.
- R-109. **A learned row** shows the time, the fact, its page and its source, and **Undo**. One that is not current has its words struck through and says *Replaced* or *Wrong*; it has no Undo. One that is private says so.
- R-110. **The fact, opened:** its words, its page and state; the exact words it comes from, who said them and when, and a link to the chat when it is still there; what it replaced; each name in it and the page it leads to, with "Not this one"; the private mark, which only here can be taken off (R-26). Then **Undo**, **Wrong** and **Forget…**, each with one line that says what will happen to this fact. Forget… is there when its card is built.
- R-111. **Nothing is done to words the user did not see.** Each action takes the fact with the words that were on the screen; when the page changed since, nothing is done, the row is read again and says "It changed meanwhile". After each action the list is read again. A place where a fact may still stand (`left`) is named.
- R-112. **Keep is the user's own yes and works with learning turned off**, since nothing leaves the Mac by it. (This replaces, for questions, the check of the source in `Learning::accept`; for mail, what is excluded is gone already, R-104.) If its chat was deleted meanwhile the row goes, with "Its chat was deleted" (R-90).
- R-113. A folder that cannot be opened, or that is not HyperMe's, shows its reason and **Show in Finder** in place of the list, and what waits stays. A page or a waiting fact that cannot be read is counted in one line, never left out in silence.
- R-114. Empty, it says how to begin: "Say “Hyper, remember that Alex prefers calls” and it shows here", and that learning from Chat is off, with a link to its settings.

## 3. Settings, Knowledge

- R-115. A page of its own in Settings, only when R-105 holds, with:
  - **Folder:** where it is, and Show in Finder.
  - **Model**: those of the user's own providers that can be used (R-83: a price, tools). None is chosen; the first line says "Choose one".
  - **Most a month**, in dollars, empty until the user writes it; what was spent this month. When it is reached, the line says so and when it goes on.
  - **Learn from what you ask in Chat**, off, and greyed until the two above are set. Its text says what goes, to whom by name, that private matters in it go too, that only chats begun from now on are read, and that what comes of it waits. Off when *Keep chats* is off, and says why.
- R-116. Turning it on writes `since` with this moment; off removes it, and what waits stays (R-70). Choosing another model or provider while it is on turns it off, because the user said yes to a text with the other name in it.
- R-117. When learning stopped by itself, the page says why in one line: the month's limit, today's 50 reads, the key refused, or the model gone.
- Mail has no row before the owner's yes (`sources.md`, OPEN 1).
- `Privacy` gets the same line about the questions and the provider, as it has for each other use.

## 4. How it is made

- One Rust file of commands, `app/src-tauri/src/knowledge_page.rs`, that calls what is there and shapes it for the page; one Svelte page, `home/Knowledge.svelte`; one settings page, `settings/Knowledge.svelte`. Reused: `Sheet`, `Segmented`, `Button`, `groupByDay`, the search field and rows of Commands, `home://refresh`, Settings' `save`.
- Commands: the page (`waiting`, `rows`, `more`, `unreadable`), one fact, keep, keep all, discard, who, which is right, undo, wrong, not this one, private off, and the settings page's own. Each works outside the async threads and holds the folder's turn (`remember_card::TURN`) only while it reads or writes.
- To be added in what is there: what waits with its question worked out (names looked up when shown, R-66); "Both" as a settled pair in the log; the private mark taken off, as a `Change`; the reasons of R-117, which `questions.rs` knows and does not keep.
- **The words cross to the page** and stay in it only while it is open. No word goes to a log or a trace (R-79): errors name the kind only.
- **Cost:** nothing while the page is closed but one count of what waits, read from the app's own file when Home opens. The page reads the folder's log once for each opening and action. To be measured on Linux with 10,000 facts: under 200 ms, else the first 50 are read alone.
- No new crate.

**Not chosen:** a tab in History (History is what he said, this is what is true; mixing them hides what waits); two lists with a switch between them (what waits would be behind a click); a card on the bubble for each fact (he asked to be left alone while he works).

## 5. Acceptance criteria

- AC-73. With the switch off: no section, no settings page, no line on Home, no file made or read. (R-105) [check: pages::knowledge_off; kb_page::nothing_when_off]
- AC-74. One waiting fact of each kind asks what R-107 says, and each answer does it; a private one is saved private and by no answer about a name, nor by *Keep all*. (R-107) [check: kb_page::each_why, pages::knowledge]
- AC-75. "A person" for a new name makes one page and saves every fact that waited only for it, in one Undo for each read. (R-66, R-107) [check: kb_page::one_yes_frees_the_name]
- AC-76. Two that disagree: choosing one ends the other, *Both* keeps both, and neither is asked about again after a restart. (R-108) [check: kb_page::which_is_right]
- AC-77. Undo brings back what was replaced; Wrong strikes, and the same words from another chat are not learned again for that page. The page shows both without being opened again. (R-109, R-110) [check: kb_page::undo_and_wrong, e2e::knowledge_page]
- AC-78. The page's file is edited between the list and the click: nothing is written, and the row shows the new words. (R-111) [check: kb_page::changed_meanwhile]
- AC-79. Learning is off and Keep is pressed: saved, with no request. The chat is deleted and Keep is pressed: not saved, and said. (R-112) [check: kb_page::keep_when_off]
- AC-80. A foreign folder, a page that cannot be read and a broken waiting fact each show their line. (R-113) [check: kb_page::says_what_it_cannot_read, pages::knowledge]
- AC-81. The switch cannot be turned on without a model and a limit; on, it writes this moment; another model turns it off. The text names the provider. (R-115, R-116) [check: kb_page::the_switch, pages::knowledge_settings]
- AC-82. The key refused and the limit reached each show their reason in Settings. (R-117) [check: kb_page::why_it_stopped]
- AC-83. In the app, on the test rig: a question teaches, Home says that something waits, Keep saves it on its page, Undo takes it off. [check: e2e::knowledge_page]
- AC-84. No planted word of a fact, a quote or a name is in the app's log after all of these. (R-79) [check: kb_page::no_words_in_the_log]
- AC-85. The page, the opened fact, the settings and the empty page look as approved, light and dark, at 900 × 600 and wider; all is reached by keyboard. (AC-33) [check: pages::knowledge, pages::knowledge_settings]
