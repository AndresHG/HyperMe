# Chat: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, and passes fmt,
clippy and tests before it merges. Every surface sat behind the 0.2 preview switch until it was removed (#497,
4 December 2026). Issues are
linked in the table, in the 0.2 milestone.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 (#310) | Thread store: thread and turn tables in `history.sqlite3`, the app commands that read and write them, Keep chats and its days in Settings → History, Clear chats, the shared size limit, delete with audio, question audio kept only while history is on, the `question` trace kind | AC-10, AC-11 | M | none |
| 2 (#311) | Day rows and the local day answer: the day question and day word rows of spec 27 R-8b in the keyword table, a day question answered from the morning card's content with no model call, kept as a thread | AC-4 | S | 1; spec 27 slice 3 (#278) |
| 3 (#312) | The answers request: streaming from the answers provider with only the R-14 fields, `day_context` offered on day words and returning titles, times and states only, a search connector used only when the user added one, actions routed back through the command router, the 6 s deadline and the failure card | AC-7, AC-8, AC-9 (routing half), AC-12 | M | 1, 2; spec 27 slice 4 (#279) |
| 4 (#313) | The answer card at the pill: four lines and "More in Chat ⌘O", the keys (↵, ⌘↵, ⌘O, ⌘R, ⌘K, Esc), 30 s close, a follow-up by name while the card is open; when the card closes it calls `card_closed`, so with Keep chats off no thread outlives its card (R-20, AC-10). Lands together with spec 27 slice 8 (#283), which hands questions to it | AC-1, AC-2, AC-3 | M | 3 |
| 5 (#314) | Chat in Home: the sidebar entry second with ⌘2, threads by day, search, the follow-up field with voice, the 20-turn limit, Copy, Regenerate, Switch model, Delete, answers rendered as plain text, "Chats are not kept" when Keep chats is off | AC-5, AC-6, AC-9 (render half), AC-10 (page line) | M | 1, 3 |
| 6 (#315) | Live check on the owner's Mac: 30 spoken questions, release to first word, idle memory with Chat on; numbers to `docs/results/` | AC-13 | S | 4, 5 |

In the app, slice 3 offers no search connector yet: the core offers and runs a search
connector's read tools (AC-8), but the app can call a connector's tool only once spec 27 slice 7
(#282) brings that path; search joins the answers there. The answers model's default
(`[answers]` in config, a cheap and fast hosted model) was accepted by the coordinator on 29
November 2026 and can be changed in Settings.

Slice 1 can start now. Slices 4 and 5 can run in parallel once slice 3 has merged.
