# Linear as a tracker: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, and passes fmt,
clippy and tests before it merges. Open one issue per slice in the 0.3 milestone when the spec is
approved. Every slice is behind `preview::v0_3`, with a test for each state of the switch.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 | Live check and spike, no production code: with a throwaway Linear workspace, the owner approving one consent, record discovery, one registration, whether a loopback redirect on a new port is accepted, `iss`, `resource`, a refresh, revocation at the published endpoint, and the answer shapes of `list_issues` (cursor, list path, `query` search and its latency), `get_issue` and one `save_issue` in a test team (not checked live, checked later: the owner chose no test issue, 3 December 2026; slice 7 records the answer from its live ticket); try `rmcp`'s `auth` feature for discovery and registration and measure build size and idle memory with it on. Results to `docs/results/` (numbers and key names only) and into design.md | the shapes the rest relies on | S | none |
| 2 | Sign-in: discovery, checks, registration, `resource`, `iss`, client and token in the Keychain, "Sign in again" on a refused client, the write switch's scope, revoke; fake OAuth server extended | AC-3, AC-4, AC-5, AC-6 (consent half), AC-7 | M | 1 |
| 3 | Registry: `Preview` levels asked everywhere a connector is used, the discovered kind, the new action and pull keys with GitHub defaults, typed pull arguments, `linear.toml`, golden files of GitHub's behaviour first | AC-1, AC-2 (registry half), AC-8 | M | 1 |
| 4 | Settings → Connectors: the Linear sheet, teams and spoken names, account row | AC-6 (sheet), AC-10 (settings half) | M | 2, 3 |
| 5 | Tickets: the planner on destinations, the schema rule, "in Linear", last used from the command history (adds an account column) and its flag on the card, `created` keys; end to end against the fake server | AC-2, AC-6 (no ticket half), AC-9, AC-10, AC-11, AC-22 | M | 3 |
| 5b | Similar issues: `[actions.similar]` in both presets, query cleaning, the search task beside the card with its 1.5 s cut-off, effective tool access, `call_tool_cached` (no refresh on the search), the empty-title skip, a new search after ⌘K, the list on the card, nothing with the switch off | AC-17, AC-18, AC-19, AC-20, AC-21 | M | 5 |
| 6 | Mirrors: cursor and `over` pages, `uuid` keys, `get_user("me")`, `get_issue` checks, untrusted titles, the close offer, the job | AC-12, AC-13, AC-14, AC-15, AC-16 | M | 3 |
| 7 | Live check on the owner's account with the switch on: sign-in, a ticket in a test team with similar issues shown, a mirror, a close; GitHub tickets (named, last used) and mirrors re-checked; record the `save_issue` answer shape (confirm `created.identifier = "id"`, fix the fake) and run the `OR` search test (R-30), both deferred from slice 1 | the gate's first day | S | 4, 5, 5b, 6 |

Slices 2 and 3 can run in parallel; 5 and 6 can run in parallel once 3 is merged. Two reviews for
slices 2, 5, 5b and 6: they sign in, write outside the app, or send the title out before ↵ (5b) (0.3 plan, "Review and merge").

**Before any slice but 1:** the 0.3 preview switch (`preview::v0_3`, session preview-v0-3) and the
0.3 plan (`docs/plans/2026-12-01-v0-3.md`, branch `docs/v0-3-plan`) must be on `master`. On
1 December 2026 neither was merged.

Slice 1 needs the owner once: a Linear workspace for tests (a free one with an invented team) and
one approval on Linear's consent page. Nothing from the owner's real workspace is read or kept.
