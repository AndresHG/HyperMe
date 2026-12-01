# Calendar section and calendar events by voice: slices

Each slice is one pull request into `master`, test first, citing the `AC-n` it proves, behind the
0.3 preview switch with a test for each state. No slice starts before the owner approves the
revised spec. Part A (A1 to A5) and part B (B1 to B4) are independent once A1 has merged; B3 needs
only A1's range read for clashes.

Reviews (0.3 plan, "Review and merge"): one clean-context review for part A slices; **two
independent reviews for B2, B3 and B4**, which change what is asked of Google or write outside the
app.

| # | Slice | Proves | Touches | Size | Needs |
| --- | --- | --- | --- | --- | --- |
| A1 | **Range model and reads.** `hyperme-core::calendar`: events and tasks by local day, order, overlap columns, now line position, week maths. `sync::fetch_range` (the preset's `list_events` mapping for any range, no write to the cache). Range query on the cache and task store. Pure Rust plus the fake MCP server | AC-2, AC-3, AC-4 (positions), AC-11 | `crates/hyperme-core/src/{calendar,sync}.rs`, `crates/hyperme-platform/src/task_store.rs` (read query only) | M | 0.3 switch (preview-v0-3) |
| A2 | **Commands and Day view.** `calendar.rs` commands (`calendar_range`, `calendar_view_get/set`, `calendar_refresh`), the fetched-range slot with its sequence number and 300 ms wait, the seventh sidebar item behind `v0_3`, the Day view, now line, details popover, task actions reused from Today, the no-account, loading, failed, offline and sign-in states; typed bindings; screenshots light and dark with invented data | AC-1, AC-3 (UI), AC-5, AC-6, AC-7, AC-8, AC-10 | `app/src-tauri/src/{calendar,home}.rs`, `app/web/src/home/Calendar*.svelte`, `Sidebar.svelte`, `lib/bindings.ts`, `app/ui-tests` | M | A1 |
| A3 | **Week view.** Day heads with today marked, the all-day and task strip, the hour grid with blocks and overlap columns, the now line in today's column, scroll to 07:00, D and W, keys of R-22a; screenshots | AC-2 (UI), AC-4 (UI), AC-9 | `app/web/src/home/CalendarWeek.svelte` | M | A2 |
| A4 | **Measure.** Footprint before, open on Calendar after 20 weeks of moving, after close, five cycles; ⌘7 to rows; range query numbers. Into `docs/results/` (numbers only) | AC-11 (Mac), AC-12 | `docs/results/` | S | A3 |
| B1 | **Live check (no production code).** On the owner's account, by hand: which calendar write scope `create_event` on `/mcp/v1self` accepts (`calendar.events.owned` first, then `calendar.events`), its input schema, its answer (id, link), behaviour with a time zone. Names and shapes only into `docs/results/` | informs R-32 | `docs/results/` | S | owner's approval of the spec |
| B2 | **Preset, sign-in and Settings.** The `calendar.events_write` feature asked with the calendar while 0.3 is on; `update_event`, `respond_to_event`, `delete_event` to `off`; the `create_event` action with `needs`; "Default for events" on an account row; the "Sign in again to let Hyper add events" line for older accounts; setup sheet and Privacy text | AC-17, AC-19 | `crates/hyperme-core/presets/google.toml`, `crates/hyperme-core/src/{registry,connector_settings}.rs`, Settings → Connectors and Privacy pages | M | B1 |
| B3 | **The event plan.** `commands::event`: the built-in `create_event` tool, keywords in English and Spanish, fields from the model, dates resolved by `dates.rs` with the disagreement line, 30-minute default, account from label or default, no guests, clashes from the cache or one read; the `Preview` | AC-13, AC-14, AC-18 (plan half) | `crates/hyperme-core/src/commands/{event,keywords,tools,route}.rs` | M | B2, A1 |
| B4 | **Card and write.** `Step::Event` in `voice_commands.rs` on the ticket path (gate, `Confirmer`, `WRITE_LIMIT`, never retried), the done card with Open, the event put in the cache from the answer, retry from Commands with its warning, offline line; generalise `run_ticket` only if the ticket tests pass untouched. Then the live check of AC-20 | AC-15, AC-16, AC-18, AC-20 | `app/src-tauri/src/voice_commands.rs`, `crates/hyperme-providers/src/actions.rs`, pill card | M | B3 |
