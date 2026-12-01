# Mail triage and draft-only replies: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, runs with the
0.3 preview switch off and on, and passes fmt, clippy and tests before it merges. Open one issue
per slice in the 0.3 milestone once the spec is approved. Nothing here starts before the owner
approves the spec; slice 1 writes no production code.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 | **Measure and check first.** Build the invented thread set (at least 40, Spanish and English, five injection attempts). Run the triage and reply prompts on the candidate models; record verdict agreement, token counts, cost estimate and latency in `docs/results/`. Read `create_draft`'s arguments on Google's `/mcp/v1` `tools/list`. If a budget cannot be met, stop and bring numbers to the owner | AC-15, AC-16 (first numbers) | S | Spec approved |
| 2 | **Triage job and store.** `triage:gmail` after the pull, only new or changed threads, batches of 20, wrappers mail cannot close (`sync::untrusted` with a random tag), no tools, no fallback provider, the shape check, `mail_triage` with retention and disconnect, failure reporting; spec 97's existing uses of `sync::untrusted` keep passing their tests | AC-1 (job half), AC-2, AC-3, AC-4, AC-6, AC-7, AC-8 (triage half) | M | 1; 0.3 switch (preview-v0-3) |
| 3 | **Where triage shows.** The morning card's mail part, the second line and Draft reply on Reply tasks in Today, "Not sorted yet"; any further surface per MT-6 | AC-1 (UI half), AC-9, AC-23 | M | 2 |
| 4 | **Reply by voice.** `draft_reply` in the registry, the keyword rows, the local thread finder (with #353's resolver if merged), the thread reader on `get_thread` with the interactive approver, the draft request, recipients set by the app (R-18, including the account writing last), the reply fields in the preset's `create_draft` action, the card that always waits for ↵ (as `run_ticket`), link marks, ↵ once, the done card, drafts-off card; closing the card when the switch goes off | AC-1 (route half), AC-8, AC-10 to AC-13, AC-19 to AC-21 | M | 1; 2 (the wrapper); 0.3 switch; spec 27 slice 7 (merged) |
| 5 | **Draft reply from a task or the morning card.** The pill listening with the thread chosen (MT-8) | AC-22 | S | 3, 4 |
| 6 | **Privacy, history and traces.** The command log row without draft text, trace spans without mail text, the marker-word grep test, the Privacy section line, the AI models row per MT-2 | AC-14, AC-24 | S | 4 |
| 7 | **Optional, per the owner's answers:** new mail by voice (MT-7), summary of one thread (MT-9, AC-25), morning ready-made drafts (MT-5) | Their own AC, added to this spec when answered | M each | 4 |
| 8 | **Quality and the live check.** The invented set in `hyperme-quality`, 20 timed replies on the owner's Mac, idle memory and CPU before and after, one draft by hand on the owner's account; numbers and steps only to `docs/results/` | AC-5, AC-15, AC-16, AC-17, AC-18 | S | 3, 4, 5 |

Slices 2 and 4 can run in parallel after slice 1, except for the wrapper of R-28: slice 2 changes
`sync::untrusted`, and slice 4 uses it once merged. Slice 7 waits for the owner. Two independent
reviews before merge for slice 4 (it creates something outside the app), as the 0.3 plan asks.
