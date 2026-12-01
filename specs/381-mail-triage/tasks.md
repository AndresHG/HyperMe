# Mail waiting for you, summaries in Chat, and draft-only replies: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, runs with the
0.3 preview switch off and on, and passes fmt, clippy and tests before it merges. Open one issue
per slice in the 0.3 milestone once the spec is approved. Nothing here starts before the owner
approves the spec; slice 1 writes no production code.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 | **Measure and check first.** Build the invented thread set (at least 30, Spanish and English, five injection attempts). Run the draft and summary prompts on the candidate answers models; record token counts, cost per request and latency in `docs/results/`. Read `create_draft`'s arguments on Google's `/mcp/v1` `tools/list`. Check the Gmail address that opens a thread in the right account. If a budget cannot be met, stop and bring numbers to the owner | AC-20, AC-21 (first numbers) | S | Spec approved |
| 2 | **Mail as data.** `sync::untrusted` with a random tag per request, for mail, the user's words, and earlier Chat turns and the last draft; the thread reader on `get_thread` with the interactive approver; no fallback provider for mail requests; existing callers keep passing their tests | AC-10, AC-12, AC-18 (routing half) | S | 1; 0.3 switch (preview-v0-3) |
| 3 | **The list and the morning card.** `order_waiting` (the hook), the three-part morning card, row counts that fit the screen (never below three), Reply on the mail part and on Reply tasks in Today, Reply opening Gmail; the morning card kept in Chat with the mail count only | AC-1 (card and Today half), AC-2, AC-3, AC-4, AC-5 (Reply and sidebar half), AC-16 (morning-card half) | M | 0.3 switch |
| 4 | **Draft.** The Draft button on the mail part and Reply tasks; the draft request builder with the memory slot, the email style, blanks, user's words apart from model turns, recipients set by the app (Reply-To, empty To), the reply fields in the preset's `create_draft` action, the card that always waits for ↵ (as `run_ticket`), link marks, ↵ once, the done card, drafts-off card; closing the card when the switch goes off | AC-1 (card-closing half), AC-5 (Draft half), AC-6 to AC-9, AC-11, AC-13 | M | 1, 2, 3; spec 27 slice 7 (merged) |
| 5 | **Summaries in Chat.** `summarize_mail` in the registry and keyword rows, the local finder (with #353's resolver if merged), the summary on the answer card and in a Chat thread with `mail_ref`, follow-ups that read the thread again with no tools, the `draft_reply` label in mail threads, "draft a response" through slice 4's card, the last draft in memory, Keep chats off, 14-day expiry by Chat's sweep and deletion on disconnect | AC-1 (registry half), AC-14, AC-15, AC-16 (mail-thread half), AC-19 | M | 2, 4; spec 271 slices merged |
| 6 | **Privacy, history and traces.** Command log rows without mail text, trace spans without mail text, the marker-word grep test, the Privacy section line | AC-17, AC-18 | S | 4, 5 |
| 7 | **Quality and the live check.** The invented set in `hyperme-quality`, 20 timed Drafts and 10 summaries on the owner's Mac, idle memory and CPU before and after, one Draft and one Chat draft by hand on the owner's account; numbers and steps only to `docs/results/` | AC-20, AC-21, AC-22 | S | 3, 4, 5 |

Slices 2 and 3 can run in parallel (slice 3 needs only the switch; slice 2 follows slice 1). Two independent reviews before merge for slices 4 and 5 (they create
something outside the app), as the 0.3 plan asks.
