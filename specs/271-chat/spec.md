# Chat: where spoken questions and their answers go

**Status:** approved by the owner, 29 November 2026 ("Approve all three"). Open questions CH-1 to
CH-5 answered by the owner the same day (Decisions). Slices: [tasks.md](tasks.md). A layout
amendment of the Chat page (L-1 to L-6, below) was approved by the owner on 6 December 2026
("I like this new renders … the drop down looks good … and the rest looks good").
**Issue:** [#271](https://github.com/AndresHG/hyperme/issues/271). **Size:** L (a new Home section,
a new store, a change to what leaves the Mac: today's tasks and calendar to the answers model).
**Version:** 0.2 ([RELEASES.md](../../docs/RELEASES.md)), behind the "0.2 preview" switch
([plan](../../docs/plans/2026-11-29-v0-2.md)); the 0.2 preview switch was removed on 4 December 2026 (owner: "the default code should be 0.2"), so Chat is always on.
**Traces to:** [PRD](../../docs/PRD.md) 7.2 (answers in a card from the pill, their own model,
switch model and regenerate), Q-11, section 8 ("A chat app" is a non-goal), section 9 (privacy);
spec [27](../27-voice-commands/spec.md) R-13 (read class), R-28, R-30, C-6 and slice 8; spec
[92](../92-daily-tasks/spec.md) R-20 and R-40; spec [96](../96-provider-settings/spec.md) (the
answers role); spec [98](../98-home-window/spec.md) (Home sections, R-5, R-22);
[UX.md](../../docs/UX.md), "The pill grows into cards" (answer card).
**Mockup:** [docs/ux/chat.svg](../../docs/ux/chat.svg) (the first layout); the layout of 5 December 2026 (approved 6 December) is [docs/ux/chat-page-redesign.html](../../docs/ux/chat-page-redesign.html).

## Problem

The owner decided on 28 November 2026 (spec 27, C-6) that "Hyper, what's on today?" and every other
spoken question are not commands of their own: they go to a **Chat** tab in Home, answered by the
answers model, and the answer pops up from the pill so it can be read without opening Home. Nothing
defines yet what that card shows, how it hands over to Chat, what Chat keeps and for how long, or
which of the user's own data (today's tasks and calendar) the answer may use and send to the
answers provider.

There is a tension to hold: the PRD lists "a chat app" as a non-goal ("HyperMe answers briefly and
acts; long conversations belong in a chat client"). Chat here is the record of short spoken
questions and a place to ask one or two follow-ups, not a general chat client.

## Goal

"Hyper, when is the dentist?" → within about a second and a half the pill grows into an answer
card with a few lines; ↵ copies, Esc closes, ⌘O opens the same exchange in Home → Chat, where it
can be continued by typing or by voice. Every question and answer is kept on the Mac under Chat's
own retention setting, which starts out matching dictation history, and nothing about today's tasks or calendar leaves the Mac
unless the question needs it.

## Words used here

- **Question:** a command routed to the `answer` tool (spec 27, R-7, R-8).
- **Answer card:** the card that grows from the pill with the answer (UX.md).
- **Thread:** one question, its answer and any follow-ups, shown together in Chat.
- **Day context:** today's open and done tasks (titles, times, state) and today's calendar events
  (title, start, end, names of those invited), read from the local task store and calendar mirror (spec 92 slice 11).
- **Answers model:** the model in the Answers row of AI models (spec 96; PRD Q-11).

## Requirements

EARS form. "The app" is HyperMe on macOS. Everything here is behind the 0.2 preview switch.

### The answer card

- R-1. When a command routes to `answer`, the pill shall name the route "Question" (spec 27, R-18)
  and then grow into the answer card, streaming the answer as it arrives.
- R-2. The answer card shall show up to four lines of the answer; a longer answer ends with "…
  More in Chat ⌘O". It shall show the model's name in small text, and the sources when a tool
  searched (PRD 7.2).
- R-3. The answer card shall take keys without taking focus from the app in front, as the other
  cards do: ↵ copies the answer, ⌘↵ pastes it at the cursor, ⌘O opens the thread in Home → Chat,
  ⌘R regenerates it, ⌘K lists these and **Switch model…** (PRD 7.2, Q-11), Esc closes the card.
- R-4. The answer card shall stay until Esc, a click elsewhere, or 30 s without a key or the
  pointer over it; it then shrinks back into the dot. The thread stays in Chat (R-9).
- R-5. While the answer card is open, a new dictation that starts with the name shall continue
  the same thread as a follow-up (CH-1). A dictation without the name pastes as usual and closes
  the card. *Amended 6 December 2026 (owner, issue 561; spec 391 R-26):* it leaves the card open, and its answer keeps streaming; the card closes, and its thread goes
  under R-20, when another card takes its place or it closes as usual.

### "What's on today?"

- R-6. When the question matches a **day question** row of the keyword table (spec 27, R-8b:
  "what's on today?", "what do I have today?", "¿qué tengo hoy?", "¿qué hay hoy?" and the others
  listed there), the app shall answer from local data without a model call: the card
  shows the same content as the morning card at that moment (spec 92, R-20), within 150 ms, and
  the thread in Chat holds it. A follow-up ("and tomorrow?", "move the dentist to Friday") goes
  to the model with the day context (CH-2).

### Chat in Home

- R-7. Home shall have a **Chat** section in the sidebar, second: Home, Chat, History, Commands,
  Dictionary, Insights, with ⌘1 to ⌘6 by position (⌘7 for Calendar in 0.3) (CH-4).
- R-8. Chat shall show threads newest first, grouped by day as History is (spec 98, R-10), each a
  row with the question's first line and the time; a click or ↵ opens the thread. Where the list
  sits is L-2 (layout amendment; before it, the list was a column with the thread on its right).
- R-9. Every question asked by voice shall be kept as a thread in Chat, whether or not ⌘O was
  pressed (CH-1), while Keep chats is on (R-19). The thread is the only place a question's text
  and audio are kept: questions make no history item (spec 27, R-28 as amended 29 November 2026),
  so History and the Commands page do not list them.
- R-10. An open thread shall have a field at the bottom, "Ask a follow-up", which also takes a
  dictation (hold Fn while the field has focus: the words go in the field, not pasted elsewhere),
  and ↵ sends it. A new thread starts from **New question** (⌘N).
- R-11. A thread shall carry at most 20 turns; at the limit the field says "Start a new question
  to keep going" (PRD section 8: short exchanges, not a chat client).
- R-12. Each answer in a thread shall offer Copy, Regenerate and Switch model (PRD 7.2), and the
  thread offers Delete (⌘⌫, asks once as History does).
- R-13. A search field shall find threads whose question or answer holds every word typed,
  ignoring case and accents, as History search does (spec 98, R-12).

### What the answer may use and send

- R-14. A question shall send to the answers provider only: the question, the earlier turns of
  the same thread, today's date and time zone, the dictionary line, the selection when the
  question uses it (spec 27, R-17), and the day context only under R-15.
- R-14a. The answer shall come in the language of the question, every time
  ([#971](https://github.com/AndresHG/hyperme/issues/971), owner, 17 December 2026). The app
  checks the question's own words (`lang::detect`, as a mail draft checks its thread's, spec 381
  R-16) and names that language in the rules' last line, so earlier turns, the dictionary or a
  tool's titles in the other language never set it. A question that asks for another language
  ("how do you say … in Spanish?") may still get it; one whose language cannot be told gets the
  rule without a name. Nothing new leaves the Mac: the line is made from the question already sent.
- R-15. The answers model shall get the day context only by calling a read tool `day_context`
  (date range: today, tomorrow or this week; at most 7 days). The app shall offer the tool only
  when the question holds a **day word** of the keyword table (spec 27, R-8b: today, tomorrow,
  this week, after lunch, calendar, meeting; hoy, mañana, esta semana, reunión and the others
  listed there) or the thread already used it (CH-2). The tool returns titles, times and states, and the names of the people
  invited to each meeting; never task notes, mail content, attendee addresses or event descriptions.
  The names are the owner's decision of 30 December 2026 ("Sí, solo nombres"), only when a question
  needs the calendar and only for the provider they chose: a guest with no name, or whose name holds or
  looks like an address or a phone, is only counted ("1 not named"), the user and the rooms are left out, at most eight are named and the
  rest counted, and the names go inside the same wrapper as the titles. Events kept by a version before
  this one still hold the user, by name, until the account's next sync that works. A day that Google withholds keeps its
  events for longer, and so does an account whose sync is off or that needs signing in again. Their address is never sent. For today it returns the tasks Today in Home holds (open ones
  with no day, or planned or due before today and not yet rolled over, as well as today's own),
  not only those planned or due today ([#902](https://github.com/AndresHG/hyperme/issues/902)).
- R-16. Web search shall be used only through a search connector the user added (an MCP server
  marked read). With none, the model answers from what it knows and says when a question needs
  current facts (CH-3).
- R-17. A question shall never run an outside or local write. A follow-up that asks for an
  action ("move the dentist to Friday") shall be routed again through the command router as if
  spoken alone, and its done or preview card shows in place of an answer.
- R-18. The answer text shall be treated as data: Chat renders it as plain text with line breaks
  and links, never as HTML (SPEC.md section 4).

### Storage and retention

- R-19. Threads shall be kept in the history database (`history.sqlite3`), in their own tables,
  under Chat's own retention setting (CH-5): **Keep chats** (on or off) and **for** 30 days or
  unlimited, beside the history settings (Settings → History). The defaults match dictation
  history's (on, 30 days). A change to history's setting does not change Chat's.
- R-19a. Threads shall count toward the history's size limit (default 1 GB); when it is reached,
  the oldest items go first, dictations and threads alike. Each button acts on one store, as each
  switch does: **Clear chats** deletes every thread with its audio; **Clear history** deletes
  dictations and commands and leaves threads alone, and says so under the button ("Chats are kept.
  Clear chats removes them.").
- R-20. A thread shall keep the audio of a spoken question until its answer arrives (so a dropped
  connection can retry it), and afterwards only while dictation history is on: audio on disk
  follows the history switch (PRD section 9). So while history is off and Keep chats is on,
  threads keep their text and drop each question's audio once it is answered. While Keep chats is off, the answer card shall work as above,
  no thread shall be kept after the card closes, and Chat shall say "Chats are not kept" with a
  link to the setting (CH-5).
- R-21. Deleting a thread shall delete its turns and any audio of its spoken questions.
- R-22. Chat shall read and write threads only through the app's commands; no thread text in the
  web view's storage (spec 98, R-24).

### Traces and failure

- R-23. Each question shall leave a trace (spec 182) of kind `question` with: route time, whether
  `day_context` was offered and called, time to first token, time to last token, tokens in and
  out, the model name, and the outcome (`answered`, `failed`, `cancelled`). No text.
- R-24. When the answers model fails or passes the deadline (default 6 s from release to first
  token), the card shall say what failed with Retry and Paste as text, as spec 27, R-20 and R-21
  do; the thread keeps the question and the failure. The deadline differs from a command's 4 s
  (spec 27, R-20) on purpose: a command's deadline ends at a finished card from a small, fast
  model, while a question's card is already showing "Question" (spec 27, R-18) and its deadline
  ends at the first streamed word from the answers model, usually a larger one (PRD 7.2). Both
  live in config.

### Budgets

- R-25. Release to first answer word on the card under 1.5 s at the median with the default
  answers model; "what's on today?" under 150 ms from release to card (R-6).
- R-26. Chat adds nothing to idle memory or CPU: the store is the history database, the section
  costs nothing while Home is closed (spec 98, R-2).

## Layout amendment (approved by the owner, 6 December 2026)

**Why:** the owner, 5 December 2026: the chat area was too small, and the list of chats stood as a
second full-height menu beside Home's sidebar ("menu after menu"). At 900 points the conversation
had about 370 points. Research and the options weighed:
[docs/research/2026-12-05-chat-page-layout.md](../../docs/research/2026-12-05-chat-page-layout.md);
preview: [docs/ux/chat-page-redesign.html](../../docs/ux/chat-page-redesign.html). This changes
where things sit, not what they do: R-1 to R-26 and AC-1 to AC-13 hold unchanged.

- L-1. Chat shall show no list column beside Home's sidebar. The header keeps the page title and
  holds, on the right, a **⋯** menu with **Delete chat…** (while a thread is open; it asks once,
  R-12, with red only on the confirming button), **Chats** and **New question** (⌘N, R-10).
- L-2. **Chats** shall open a popover under it holding the search field (R-13), focused, and the
  threads of R-8. ↑ and ↓ move along the rows, ↵ opens the row, a click opens a row; opening a
  thread, Esc, ⌘N, Tab out of it or a click outside closes the popover, and Esc gives focus back
  to **Chats**. ↵ right after typing waits for the search to finish. Closing it clears the search.
  For screen readers the search field is a combobox over a listbox of the rows.
- L-3. The open thread shall take Home's whole content area in one column, centred, at most 720
  points wide, with the newest turn in view when it opens and while an answer streams. Each turn
  keeps the look it shares with the quick sheet's Chat tab (spec 391, D-7).
- L-4. With no thread open (**New question**, or no threads yet), the column shall show "Ask Hyper
  a question" and the five newest threads grouped by day as in L-2, each row the thread's name
  and time (owner, 6 December 2026); **All chats…** opens the popover of L-2 when there are more.
- L-5. The field of R-10 shall sit pinned under the column: one line that grows to six as the user
  types, a send button, and the line "↵ to send · ⇧↵ for a new line · hold fn to dictate". The
  20-turn line of R-11 takes its place in a full thread.
- L-6. Page tests show Chat in light and dark at 900 by 600 (a thread, the list open), at 1400
  by 800 (a thread, New question) and at Home's minimum of 720 by 480 (the list open), and check
  that the column is wider than 600 points at 900 and 720 points, centred, at 1400, and that the
  list stays inside the window.

Rejected, with reasons in the research note: a collapsible history column (still a second menu
when open, hidden when closed) and chats nested under Chat in Home's sidebar (mixes navigation and
content, grows the shared sidebar).

## Acceptance criteria

*(fake)* runs in CI with local fakes; *(live)* is measured on the owner's Mac, numbers to
`docs/results/`.

- AC-1 *(fake)*: A question against a fake answers server streams into the card; ↵ copies, ⌘↵
  sends the text to the fake inserter, Esc closes, ⌘O opens Home at the thread. (R-1 to R-3)
- AC-2 *(fake)*: An answer of 12 lines shows 4 lines and "More in Chat ⌘O"; Chat shows all 12.
  (R-2)
- AC-3 *(fake)*: "Hyper, …" while the card is open adds a turn to the same thread; a dictation
  without the name pastes and closes the card. (R-5)
- AC-4 *(fake)*: Every day question row of spec 27 R-8b, in English and Spanish, with and without
  "¿" and "?", shows the day card with no request to the fake server (it fails the test if
  called), from a fixture of 10 000 tasks in under 150 ms; "what's on tomorrow?" (a day word, not a
  day question) goes to the server. (R-6)
- AC-5 *(fake)*: Ten questions make ten threads, newest first, grouped by day; search
  "dentista manana" finds the thread holding "dentista" and "mañana". (R-8, R-9, R-13)
- AC-6 *(fake)*: The 21st turn is refused with the line of R-11. (R-11)
- AC-7 *(fake)*: Against a test server, a question with no day words carries only the R-14 fields
  and no `day_context` tool; "what do I have after lunch?" and "¿tengo reuniones mañana?" offer
  it, and its result holds titles, times
  and guests' names but no task note, mail text or attendee address from the fixture. (R-14, R-15)
- AC-8 *(fake)*: With no search connector, no search tool is offered; with a fake read connector,
  it is. (R-16)
- AC-9 *(fake)*: "Move the dentist to Friday" as a follow-up shows the task done card and changes
  the task through the command path; the answers request offers no write tool. An answer holding
  `<img src=x onerror=…>` renders as text. (R-17, R-18)
- AC-10 *(fake)*: Threads follow Chat's retention: a thread past its days is removed with its
  audio, and the size limit removes the oldest items whether dictations or threads; changing
  history's days leaves Chat's unchanged; Clear chats removes threads and their audio, and Clear
  history removes neither; a question adds no row to the history items. With history off and Keep
  chats on, threads keep their text and no question audio remains after the answer; with
  Keep chats off, nothing is in the tables after the card closes and Chat shows the line linking
  to the setting. (R-9, R-19 to R-21)
- AC-11 *(fake)*: The trace of a question holds the R-23 fields and none of the fixture's texts
  (privacy grep of spec 182, AC-3, extended to questions). (R-23)
- AC-12 *(fake)*: A slow fake gives the failure card at the deadline with Retry and Paste as text;
  the thread keeps the question. (R-24)
- AC-13 *(live)*: 30 spoken questions on the owner's Mac: release to first word under 1.5 s at the
  median; idle memory unchanged within 1 MB with Chat on. (R-25, R-26)

## Non-goals (0.2)

- A general chat client: no attachments, files, images, projects, system prompts or personas.
- Answering over the user's files or documents (PRD section 8).
- Mail content in answers: email is 0.3 (spec 97); the day context holds no mail text.
- Spoken answers (PRD Q-14).
- Memory ("Hyper, remember …") or facts learned from chats (after 1.0).
- Sharing or exporting a thread.
- The quick sheet's Ask field (UX.md): it may later open a thread here; not part of this spec.

## Pre-mortem

It is three months later and Chat failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| Every question sent the whole task list and calendar to the provider | Day context only through a tool offered on day words, titles, times and guests' names only (R-15), AC-7 |
| "What's on today?" took two seconds and cost money, worse than the morning card | Answered locally with no model (R-6), AC-4 |
| Chat grew into a slow chat client nobody opens | 20-turn threads, no attachments (R-11, non-goals); the card is the main surface |
| An answer card stayed on screen and covered work | 30 s timeout and Esc (R-4) |
| A follow-up silently moved a task | Actions go through the command router and its done or preview card (R-17), AC-9 |
| An answer injected markup into Home | Plain-text rendering (R-18), AC-9 |
| A user who turned history off was surprised to find their questions kept | Chat's own Keep chats setting sits beside history's, and Chat says when chats are not kept (R-19, R-20), AC-10 |

## Questions answered by the owner

Asked on 29 November 2026 through the 0.2 coordinator; the recommendation is first.

| # | Question | Options | Answer |
| --- | --- | --- | --- |
| CH-1 | How the pop-up card and Chat connect | A: every question is saved as a thread; "Hyper, …" while the card is open is a follow-up; ⌘O opens the thread. B: only saved when you press ⌘O. C: card only, Chat is typed questions only | A (owner, 29 November 2026) |
| CH-2 | What of today's tasks and calendar an answer may use | A: "what's on today?" answered locally like the morning card (no model); other day questions get titles and times through a tool, only when the words are about the day. B: always send today's summary with every question. C: no day data to the model in 0.2 | A (owner, 29 November 2026). This settles spec 92 R-20 against spec 27 C-6: both hold, the morning card's content is the answer and the thread is kept in Chat (R-6) |
| CH-3 | Web search for answers in 0.2 | A: only through a search connector you add; otherwise answer from the model and say when it needs fresh facts. B: a built-in search provider (needs a key). C: none in 0.2 | A (owner, 29 November 2026) |
| CH-4 | Where Chat sits in the sidebar, which passes UX.md's five sections with Commands and Insights | A: allow six (seven with Calendar), order Home, Chat, History, Commands, Dictionary, Insights. B: Commands as a History filter and Insights on the Home page. C: A with Insights at the bottom | A (owner, 29 November 2026); UX.md's rule updated |
| CH-5 | How long threads are kept | A: same retention and switch as dictation history. B: kept 30 days even with history off. C: its own setting | C (owner, 29 November 2026), not the recommendation: Keep chats and its days, defaults matching history (R-19 to R-20) |

## Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | Questions go to a Chat tab, answered by the answers model, the answer pops up from the pill and continues in Chat | Owner, 28 November 2026, spec 27 C-6 |
| D-2 | Answers have their own model row, cheap and fast by default, switchable from the card with regenerate | Owner, PRD Q-11 |
| D-3 | Calendar content may go to the user's own model provider only when a question needs it (PRD G-3). Task titles and notes may leave the Mac as context for a spoken command or to the user's own language model provider (spec 92, R-40), so `day_context` sending task titles and states to the answers provider is allowed; this spec still sends titles only, never notes (R-15) | Owner, PRD G-3; spec 92 R-40 |
| D-4 | Short exchanges, not a chat client | PRD section 8 |
| D-5 | CH-1 to CH-5 as answered above | Owner, 29 November 2026 |
| D-6 | The Chat page layout of L-1 to L-6: the list of chats in a popover, the thread in one centred column. Approved: "the drop down looks good … and the rest looks good"; the recent chats by day, name and time | Owner, 6 December 2026 |
