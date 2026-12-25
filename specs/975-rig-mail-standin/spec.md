# A stand-in mail and calendar connector for the test rig

**Status:** approved by the owner, 13 December 2026, by button in the coordinator's session: "Aprobada, que empiece (Recomendado)" (as the coordinator relayed it). Architect and critic passes answered (section 15). Slices 1 to 3 merged (#986, #988, #998); slice 4 in review (#1007). Slices 5 and 6 cut by the owner on 16 December 2026 ("podemos saltarnos el 5 y el 6", as the coordinator relayed it): AC-9a, AC-24 and AC-31 are not built; slice 4 is the last. Slice 4 keeps R-8a's model ids and request count, which AC-25 reads.
**Issue:** [#975](https://github.com/AndresHG/hyperme/issues/975), for #953. **Size:** L. It adds a
module to the rig build, it changes what the rig build's connector layer talks to, and it needs
more than one pull request.
**Builds on:** [spec 671, the test rig](../671-test-rig/spec.md) (the rig build, R-27, AC-6, AC-26
to AC-28), [spec 166, Gmail approvals](../166-gmail-approvals/spec.md),
[spec 381, mail triage](../381-mail-triage/spec.md) and #639 (Drafts switched off for an account,
PR 822).
**Slices:** [tasks.md](tasks.md).
**Theme:** [platform, build and tests](../../docs/themes/platform-build-tests.md); also
[mail, calendar and connectors](../../docs/themes/mail-calendar-connectors.md).

## 1. Problem

The audit of 12 and 13 December 2026 (PR 972, `docs/research/2026-12-12-audit-test-system.md`,
fix item 5) found that the rig's end-to-end run reaches nothing that needs a connector. Its scenario
has speech and cleanup stand-ins and no mail or calendar account. So every step about mail, Drafts,
Gmail's approval card, a connector's tool switches or a Google sign-in goes to the owner, or to the
coordinator clicking on his Mac while he is away.

In 0.3.1 that was twelve steps of `docs/results/0-3-1-hands-on-steps.md`, each on the test copy with
the test accounts and each marked `[person: P4]` because of a tool limit and not because of his own
account:

| Step | What it checks | Why it went to the owner |
| --- | --- | --- |
| M-2, M-4, M-5, M-6 | A tool switched to Off or Ask before shows its line on the connector's page | the tool's mode is a `<select>` the desktop tools could not work |
| M-11 | A parked Draft ends when `create_draft` is switched Off | the same `<select>`; the settings-file way restarts the copy |
| M-12 | An account switched off while "Writing a draft…" shows ends the Draft, and nothing reaches the model | a switch faster than the desktop tools act |
| O-16, O-17 | Signing in again with Drafts unticked closes an open Draft; Draft then says "Turn on drafts for <account>" | a Google sign-in |
| O-18 | Save shows Gmail's approval card; with Drafts switched off before the approval, nothing is saved | a Google sign-in, and Gmail's approval set to ask |
| O-19 | With two accounts, Drafts off for A leaves B's Draft open | a second Google account |
| O-21, O-22 | A Linear ticket shows its preview and is not created on Esc; an expired Linear sign-in shows "Linear needs you to sign in again" | a Linear sign-in, and a voice command |

In the owner's sitting of 13 December he found three faults in exactly this area: an open Draft that
stays open after signing in again with Drafts unticked (#968, step O-16), Save not showing Gmail's
approval card in one step (not explained yet, #978), and an answer card too fast to check by
hand (#970, step O-20). The first and the third have no machine check today; the second has no
reproduction.

O-21 and O-22 (Linear) are listed above for completeness; they are not in this spec (#979, see AC-32's
note).

The owner's rule (9 December 2026) is that what reaches him was run by a machine first. His feedback
list comes next, and many of its items will be in this area.

## 2. Goal

A local MCP server in the rig build that the rig connects as its Google connector, on loopback, with
no network and no secret. It holds invented threads, drafts and events; it can be told to answer
slowly, to fail, to ask for Gmail's approval as Google does (spec 166), and to grant a sign-in with a
feature unticked; and it records every call it received, so a check can say what was sent and, as
important, what was not.

With it, the end-to-end run on a hosted Mac runs the steps above through the app's own code, and the
hands-on list loses them. The same stand-in gives #968 and #970 their checks, and gives the Save
fault (#978) a check that may or may not reproduce it: AC-28 says how that is told apart.

## 3. Two corrections to the brief

1. **There is no end-to-end run on Linux.** The brief asked which checks run "in the offline
   end-to-end job on Linux". The app crate does not build on Linux (its modules are macOS-only; the
   audit's #956 is the same fact), so the end-to-end run is `e2e.yml` on a hosted Mac. It is offline:
   loopback only, no key, no account. What runs on Linux, on every pull request at no Mac cost, is the
   stand-in's own tests and the tests of `hyperme-core` and `hyperme-providers` that drive the real
   MCP client, sync and Draft code against it (section 8).
2. **#970 is not a connector fault.** The answer card is fast because the cleanup stand-in answers
   at once. Its check needs a delay on the existing cleanup stand-in, not the new one. It is in this
   spec because the brief asked for it and the scripting is alike (R-8a), and it is a slice of its
   own (tasks.md, slice 5).

## 4. Words

- **The stand-in**: the new loopback MCP server (and its small OAuth end points) that plays Google.
- **The record**: the list of everything the stand-in received, in order.
- **The seed**: the invented threads, drafts and events the stand-in starts with, from the scenario.
- **A script**: a rule in the scenario that changes how the stand-in answers one tool (delay, fail,
  ask for approval) or a sign-in (grant less than asked).
- **The rig browser**: what the rig build uses in place of the system browser for a sign-in. It
  fetches the stand-in's sign-in page and follows its one redirect to the app's own loopback
  address, as a person clicking "Allow" would.
- **E2E**: `scripts/rig-e2e.sh` in `e2e.yml`, on a GitHub-hosted Mac (spec 671 slice 7).
- **Live**: `scripts/rig-live.sh` in `live.yml`, the nightly job on a hosted Mac (spec 671 slice 8).
- **Linux**: `ci.yml`'s Rust jobs on Linux, every pull request with code.

## 5. Requirements

### The stand-in

- R-1. The stand-in shall serve Google's Gmail and Calendar MCP tools that HyperMe's Google preset
  names (`crates/hyperme-core/presets/google.toml`, `[tools]`, `[[pull]]`, `[[actions]]`) over
  rmcp's streamable HTTP server, with Google's stateless lifecycle (`server/discover`; `initialize`
  refused), as `tests/fake_mcp` already does with `start_stateless`.
- R-2. It shall answer each tool from the seed, in the shapes committed in
  `crates/hyperme-providers/tests/fixtures/live-shapes/`, and shall hold those shapes for every tool
  that has a committed file. A tool with no committed shape answers in the shape of Google's
  reference as the preset's comments quote it, and is listed as such (no silent drift: PR 739's
  class).
- R-3. It shall keep the seed's changes for the run: a draft it creates is listed by `list_drafts`
  and counted; a draft is never sent.
- R-4. When a call names a tool the Google preset forbids (its `forbidden_tools`, read from the
  preset itself, and anything `hyperme_core::registry::send_like` calls a send), the stand-in shall
  answer an error and shall mark the call `forbidden` in the record. The list is never written out a
  second time in the stand-in (architect 8).
- R-5. The stand-in shall record every HTTP request it receives: the time, the method and path, the
  HTTP status it answered, the JSON-RPC method, the tool name and arguments, the account the bearer
  token belongs to, and whether a script changed the answer. It shall never record a token's value.
- R-6. The record shall be readable while the app runs, at `GET /rig/calls` on the stand-in's port
  (JSON lines), and shall be written to `<logs_dir>/google-standin.jsonl` as it grows, so a check
  reads it after a restart or a crash.
- R-7. The stand-in shall listen on `127.0.0.1` only, on a port it picks, and shall have no HTTP
  client among its dependencies, so it cannot open a connection of its own.
- R-8. A script shall be able to: delay a tool's answer by a number of milliseconds; fail a tool's
  next N calls with HTTP 503 or with a tool error; answer a tool's next N calls with Google's
  `approval_choice` form (`resultType: "input_required"`, an `inputRequests` map, a `requestState`,
  as spec 166 describes), completing the call when it is sent again with the same `requestState` and
  `ALLOW_ONCE`, and ending it as an error result with `DENY_ONCE`.
- R-8a. The existing cleanup stand-in shall know a request's kind by the `model` it names, because
  the rig's first config gives each role and task a model id of its own: `rig` for cleanup,
  `rig-commands`, `rig-chat` and `rig-email` for the three tasks (`Task::ALL`:
  `crates/hyperme-core/src/config/sections.rs:294`). Chat covers the quick sheet's box and spoken
  questions, so the answer card of a spoken question is `rig-chat`. A scenario may delay one kind's
  answers, and the stand-in shall count the requests of each kind, readable at
  `GET /rig/requests` (critic 4).
- R-9. The stand-in shall play Google's OAuth end points for the preset's `auth_url`, `token_url` and
  `revoke_url`: the sign-in page answers at once with a redirect to the `redirect_uri` the app sent,
  with a code and the app's `state`; the token end point answers an access token, a refresh token and
  `scope`, the scopes granted, and never a `refresh_token_expires_in`: an expiry of 7 days or less
  makes the app treat the client as "in Testing" and remove it (`setup.rs:31`; architect 9). By
  default it grants what was asked; a script `grant_only` grants a subset, as a person unticking a box
  on Google's consent screen does. A revoke is recorded and, as at Google, ends that refresh token;
  nothing else changes (slice 2: the moved OAuth server already did this, and older tests rely on it).
- R-10. The stand-in shall serve one or more accounts, each with its own token and seed, so a check
  can tell which account a call was made for.

### The rig build

- R-11. When a scenario has a `[google]` section, the rig build shall start the stand-in before the
  connector layer starts, and shall add to the scenario's first `config.toml` one Google account per
  `[[google.accounts]]` entry by calling `connector_setup::add_account` itself, with the features the
  scenario names and the `granted_scopes` they imply (architect 9). If the stand-in cannot start, the
  scenario is refused (exit 2): no run goes on with Google's real addresses (critic 7).
- R-12. Under such a scenario, the Google preset the app loads shall be the built-in one with only
  its five addresses (the Calendar and Gmail servers, `auth_url`, `token_url`, `revoke_url`) moved to
  the stand-in. Every other line of the preset (tools, modes, scopes, pulls, forbidden tools, actions)
  shall be the shipped one. Every place in the app that builds the connector registry shall do it
  through one function, and the move shall happen only there (architect 2).
- R-13. Under such a scenario, the rig build shall put an invented OAuth client and, for each account
  marked signed in, invented tokens into the scenario's in-memory keychain (`KeychainStore::in_memory`,
  spec 671 6.1) before the connector layer reads them.
- R-14. Under such a scenario, every sign-in shall go through the rig browser: Google's
  (`connectors.rs:876`), Linear's discovered sign-in (`:932`) and GitHub's device page (`:1111`). The
  rig browser may fetch only the stand-in's address and the app's own loopback redirect and refuses
  any other, so Linear and GitHub sign-ins fail under a scenario and never open a real browser
  (architect 5). GitHub's device flow asks GitHub for a code before it opens its page, so under a
  scenario its page is refused first and GitHub is never asked (slice 4). `Browser::open` is synchronous and the app's listener accepts only after it
  returns, so the rig browser makes its fetches on a task of its own and returns at once
  (architect 3).
- R-15. The stand-in shall take a fresh port at each start: its addresses live only in the loaded
  registry, never in `config.toml`, so nothing in the config names them (architect 1, critic 7). A
  restart within one run shall: start the stand-in again from the scenario's seed (drafts made before
  the restart are gone); append to the record file, after a line that marks the start; fill the
  in-memory keychain again (R-13); and keep the config as it was, `granted_scopes` from an earlier
  sign-in included, so a test that restarts reads the account as the user left it.
- R-16. The rig build shall answer, at `GET /rig/marks` on the cleanup stand-in's port beside
  `/rig/keychain-calls`, the state the bubble draws from: whether Hyper's mark is lit and whether a
  Draft is parked. It reads the waiting mark's current state and the parked slot behind
  `runtime::lock`, never works them out a second time. The stand-in starts in `rig::begin`, before
  Tauri exists, so the app handle reaches it through a rig-only `OnceLock<AppHandle>` set in the
  app's `setup`; before that it answers 503 (architect 7).
- R-17. Everything in R-11 to R-16 shall exist only in a build with the feature `rig`, and run only
  under a scenario `rig::begin` accepted, which it accepts only on a GitHub-hosted macOS runner
  (spec 671 AC-27).

### Never in a release, and no real data

- R-18. No release build shall contain the stand-in, the rig browser or rmcp's server half: the
  release tree check and the symbol check of spec 671 AC-6 shall fail if any is there. The tree check
  reads features (`cargo tree -e features -i rmcp`), since a crate-name listing does not show rmcp's
  `server` feature (architect 12).
- R-19. The seed shall hold invented data only, written in the repository as fixtures under
  `rig/google/`, with `example.com` and `example.org` addresses. No scenario shall read a real
  mailbox, a real account's token or the keychain items `ai.hyperme.connector` and
  `ai.hyperme.connector.dev`.

## 6. Acceptance criteria

Where each runs: **Linux** (every pull request with code, no Mac minutes), **Mac Rust** (`ci.yml`'s
macOS Rust job, already paid), **E2E** (`e2e.yml`, hosted Mac, offline), **Live** (`live.yml`,
nightly, hosted Mac). Section 8 gives the Mac minutes.

### The stand-in (Linux)

- AC-1. A client on the stateless lifecycle lists every tool of the preset's `[tools]` read list, its
  `create_draft`, `create_event` and `list_drafts`; `initialize` is refused with "Method not
  supported" (R-1). Linux. [check: standin::lists_the_preset_tools]
- AC-2. Each stand-in answer for a tool with a committed live shape matches that shape, from a seed
  of three threads, one draft and two events; every committed shape has a stand-in answer (R-2). The
  existing `fake_shapes_match_live` reads the stand-in's answers, not a second copy. Linux.
  [check: fake_shapes_match_live]
- AC-3. The Google preset's mail and calendar pulls, run by the real sync code
  (`hyperme-core` sync with `hyperme-providers::mcp::RemoteServer`) against the stand-in seeded
  with the T-1 and T-2 threads of the steps file (invented) and two events, store two waiting
  threads and two events; the record shows `search_threads` and `list_events` and nothing else
  (R-1, R-2, R-5). Linux. [check: standin::the_preset_pulls_store_the_seed]
- AC-4. A `create_draft` call adds one draft that `list_drafts` then lists; no call sends (R-3).
  Linux. [check: standin::a_draft_is_kept_and_never_sent]
- AC-5. A call to each name in the preset's `forbidden_tools`, and to a send-like name, answers an
  error and is marked `forbidden`; a `send_message` through the app's own MCP client never reaches the
  stand-in at all (spec 166 AC-11) and the record shows no line for it (R-4). Linux.
  [check: standin::forbidden_tools_are_refused_and_marked]
- AC-6. Every request appears once in the record, in order, with status, method, tool, arguments
  and account; no line holds a bearer token's value; the file and `GET /rig/calls` agree (R-5, R-6).
  Linux. [check: standin::every_request_is_recorded_once]
- AC-7. The stand-in's listener is on `127.0.0.1`, and `cargo tree -p hyperme-standin -e normal`
  lists no HTTP client crate (`reqwest`, `hyper`'s `client` feature, `ureq`) (R-7). Linux.
  [check: standin::listens_on_loopback_only, standin::has_no_http_client]
- AC-8. Scripts: a 2,000 ms delay on `get_thread` delays its answer by at least 2,000 ms and no
  other tool's (on the real clock: a paused clock fires the client's own timeouts while loopback IO
  is in flight, slice 2); `fail = 2` gives two 503s then a normal answer; an approval script answers
  `input_required` with a Google-shaped form of four choices, completes on the same `requestState`
  with `ALLOW_ONCE`, and ends with an error result on `DENY_ONCE`; each scripted answer is marked in
  the record (R-8). Linux. [check: standin::scripts_change_only_their_tool]
- AC-9. The round trip itself (two calls, the second carrying `requestState` and `ALLOW_ONCE`) is
  already held by `crates/hyperme-providers/tests/approvals.rs`, which moves onto the stand-in in
  slice 1 and is not tested twice (critic 10). What is new: after that round trip, the stand-in's
  seed holds exactly one new draft and `list_drafts` lists it (R-3, R-8). Linux.
  [check: standin::an_approved_draft_is_kept_once]
- AC-9a. *(Not built: slice 5, cut by the owner on 16 December 2026.)* The cleanup stand-in answers each kind of request by its model id: a scenario delay on
  `rig-chat` delays a Chat request and not a cleanup, command or draft request, and
  `GET /rig/requests` counts each kind (R-8a). Mac Rust. [check: rig::tests::the_cleanup_stand_in_knows_each_kind]
- AC-10. The OAuth end points: the app's own `sign_in_account` with the stand-in's browser seam
  asks for `gmail.readonly` and `gmail.compose`; by default both are granted and saved as
  `granted_scopes`; with `grant_only = ["gmail.readonly"]` only that one is saved (R-9). Linux.
  [check: standin::a_sign_in_grants_what_the_script_says]
  Slice 2 found that the first draft of this criterion was wrong: it also said "and the account's
  Drafts read as off". The app did not do that then: `connector_setup::granted` took a saved Drafts
  switch as granted, whatever Google granted. The owner decided on 16 December 2026 that such an
  account reads Drafts as off, with "Sign in again to let Hyper save drafts" (#990, PR 1012). That
  rule is checked by `standin::issue990_a_sign_in_without_compose_reads_drafts_as_off`, not by this
  spec.
- AC-11. Two accounts with their own tokens: calls made for each carry that account in the record,
  and each sees only its own seed (R-10). Linux. [check: standin::accounts_are_kept_apart]

### The rig build (Mac Rust)

- AC-12. A scenario with `[google]` writes one account per entry into the first `config.toml`, with
  the named features; the loaded registry's Google preset equals the shipped one except for its five
  addresses, which are the stand-in's (R-11, R-12). Mac Rust.
  [check: rig::google::tests::the_google_preset_is_moved_and_nothing_else]
- AC-13. Under that scenario the keychain holds the invented client and tokens and the real-Keychain
  count stays 0 (R-13, spec 671 AC-26). Mac Rust. [check: rig::google::tests::a_google_scenario_is_sealed]
- AC-14. The rig browser fetches the stand-in's sign-in page and the app's redirect, and refuses
  `https://accounts.google.com/...` and any address that is not one of those two (R-14). Mac Rust.
  [check: rig::tests::the_rig_browser_goes_nowhere_else]
- AC-15. A restart starts the stand-in on a new port from the seed, appends a start line to the
  record file, refills the in-memory keychain, and keeps the config's accounts and `granted_scopes`;
  a stand-in that cannot bind refuses the scenario with exit 2, and the registry is never built with
  Google's real addresses under a scenario (R-11, R-15). Mac Rust.
  [check: rig::google::tests::a_restart_starts_the_google_stand_in_afresh, rig::google::tests::no_stand_in_no_run]
- AC-15a. No app code outside the one registry function calls `connector_settings::registry` or
  `Registry::load`: a source test lists the call sites, as `main.rs`' own source tests do (R-12).
  Mac Rust. [check: rig::google::tests::one_registry_builder]
- AC-16. A rig build without a scenario, or with one off a hosted runner, starts no stand-in (R-17).
  Mac Rust. [check: rig::tests::a_scenario_needs_a_hosted_runner]
- AC-16a. Under a scenario, Linear's and GitHub's sign-ins go to the rig browser and fail with its
  refusal; none calls `SystemBrowser` (R-14). Without a scenario there is no `/rig/marks` (R-16,
  R-17). Mac Rust. [check: rig::tests::no_real_browser_under_a_scenario, rig::tests::marks_need_a_scenario]
- AC-17. A release build holds no stand-in, no rig browser and no rmcp server code: the release
  tree check (with `-e normal,features -i rmcp`: the stand-in is a dev-dependency, which turns rmcp's
  server on in test builds only) fails on the stand-in's crate and on rmcp's `server` feature, and the symbol check fails on their symbols (R-18). Mac Rust and the release rehearsal.
  [check: release_build::no_rig_in_a_release, scripts/test-release-symbols.sh]

### Steps run end to end (E2E, hosted Mac)

Each test names its actions and the texts it asserts (spec 671 design 10.3), so a steps file can tag
the step `[run: e2e::<test>]`. Every one of them also asserts the record's end state: no `forbidden`
line. A test that asserts a call was **not** made also asserts that the pull or action that would
have made it **did** run (the record shows its other calls), so an empty record never passes
(critic 1).

**Running a pull now.** Pulls run every 30 minutes (`crates/hyperme-core/src/sync.rs:25`), and
switching a tool starts none. The account page's Review ("Ask again") runs the server's pulls at
once through `connectors_review` (`app/src-tauri/src/connectors.rs:1243`); the E2E tests call that
command, as the page does, wherever they need a pull (architect 4).

- AC-18. **M-2.** On Settings → Connectors → Google → Tools, the driver sets `search_threads` to Off
  through its `<select>`: the top of the page says "Mail is not updating" and the tool's own row
  "Mail is not updating while this is Off." (#1362); then `connectors_review` on the account's calendar and mail: the record
  shows that review's `list_events` and no `search_threads`. Then back to Read: both go, and the
  top says "Works". E2E.
  [check: e2e::mail_tool_off_shows_its_line]
- AC-19. **M-3** (from #953). With `search_threads` Off, `sheet_ask` "Hyper, what's on today?":
  the day answer's mail line reads "Mail is not updating: check its tools in Settings". E2E.
  [check: e2e::the_day_answer_says_mail_is_not_updating]
- AC-20. **M-4.** `search_threads` set to Ask before: the top says "Mail is not updating" and
  the tool's row "Mail is not updating while this is set to Ask before."; back to Read, the line goes. E2E. [check: e2e::mail_tool_ask_before_shows_its_line]
- AC-21. **M-5.** `get_thread` Off: the top still says "Works" and the tool's row "On a busy inbox,
  archived mail may stay in HyperMe while this is Off."; back to Read, the line goes. E2E. [check: e2e::thread_read_off_shows_its_line]
- AC-22. **M-6.** `list_events` Off: the top says "Calendar is not updating" and the tool's row
  "Calendar is not updating while this is Off."; back to Read,
  the line goes; a `connectors_review` while it is Off shows that review's `search_threads` in the
  record and no `list_events`. E2E. [check: e2e::calendar_tool_off_shows_its_line]
- AC-23. **M-11, the state.** A Draft on the seeded T-1 thread opens (`tasks_draft`), its preview
  card shows the cleanup stand-in's words, and is parked (a typed question's card takes the panel,
  `sheet_ask`, as spec 577 R-8 parks it; no page command parks a Draft, slice 4); `/rig/marks` says
  parked and lit. `create_draft` set to Off through its `<select>`: within 5 s `/rig/marks` says not
  parked and not lit. E2E.
  [check: e2e::create_draft_off_ends_a_parked_draft]
- AC-24. *(Not built: slice 6, cut by the owner on 16 December 2026; M-11's bubble click stays in his pass, #1013.)* **M-11, the bubble.** The same, with a real click on the bubble after the switch (the live
  job's gesture helper): no Draft card opens, and the bubble's capture has no lit mark. Live.
  [check: live::a_click_after_drafts_off_opens_no_draft]
- AC-25. **M-12.** `get_thread` scripted slow (4,000 ms). Draft on T-2; while the card reads
  "Writing a draft…", the driver switches the account off on its page. The card closes within 2 s
  and no Draft card appears in the next 10 s; the record shows the one `get_thread` and no
  `create_draft`; `GET /rig/requests` shows no `rig-email` request (R-8a). This is M-12's "the read
  had started" branch; its "before the read" branch stays with the unit tests of PR 822 and #827.
  E2E. [check: e2e::account_off_while_writing_ends_the_draft]
- AC-26. **O-16 and #968.** A Draft's preview card is open on T-1. The driver signs the account in
  again from its page with Drafts unticked (the sheet's own command, through the rig browser). The
  Draft card closes and `/rig/marks` says not lit; the record shows the sign-in and no
  `create_draft`. This test is written first in #968's fix and fails before it. E2E.
  [check: e2e::signing_in_without_drafts_closes_the_draft]
- AC-27. **O-17.** After AC-26, Draft on T-1 again: the card reads "Turn on drafts for rig" and the
  stand-in receives no `get_thread` for it. E2E. [check: e2e::draft_with_drafts_off_asks_to_turn_them_on]
- AC-28. **O-18, Save with approval, and #978.** Drafts on; `create_draft` scripted to ask once. Draft
  on T-1, then the card's Save: Gmail's approval card shows with the server's choices in its order,
  with no other step between Save and the card; the driver answers Allow once; the card reads saved;
  the record shows two `create_draft` calls, the second with the first's `requestState` and
  `ALLOW_ONCE`; the seed holds one new draft. Slice 4 also runs this test once against the sitting's
  candidate, 76c44b2, and records the result. If it is green there, it has not reproduced #978: O-18's
  Save half is not tagged as run by this test alone, and stays a live or person step until a
  check reproduces the fault (critic 3). E2E. [check: e2e::save_asks_gmail_and_saves_once]
- AC-29. **O-18, Drafts off before the approval.** In a start of its own (AC-28's start has used its
  one ask; critic and architect 11). As AC-28, but the driver switches Drafts off on
  the account's page while the approval card shows, then answers Allow once: the card reads "Draft
  not saved: Drafts are off for rig: nothing was saved"; the record shows one `create_draft` (the
  ask) and no second; the seed holds no new draft. E2E.
  [check: e2e::drafts_off_before_approval_saves_nothing]
- AC-30. **O-19.** Two accounts, A and B, each with a waiting thread. A Draft on B is open; Drafts
  switched off for A: B's Draft card stays and `/rig/marks` still says lit; the record shows no
  `get_thread` and no `create_draft` for A after the switch (A's mail and calendar stay on, so other
  reads for A are allowed; critic 9). E2E. [check: e2e::drafts_off_for_one_account_keeps_the_other]
- AC-31. *(Not built: slice 5, cut by the owner on 16 December 2026; O-20 stays in his pass, #970.)* **O-20 and #970.** The cleanup stand-in scripted to wait 6,000 ms on `rig-chat` (R-8a). A
  scripted dictation (the speech stand-in's transcript "Hyper, how many days are in a leap year?")
  opens the answer card. The test first asserts the card was seen on "Thinking…" for at least 1 s
  (so the delay did reach it; critic 4); then, while it shows, `sheet_ask` sends a typed question to
  Chat. The card closes within 2 s and is never left on Thinking or Streaming; the Chat thread's
  answer arrives. E2E. [check: e2e::a_chat_question_closes_a_thinking_card]
- AC-32. **No sign of a real account.** At the end of every E2E run with `[google]`: the record has no
  `forbidden` line, the app opened no connection beyond loopback, and the real-Keychain count is 0.
  The packet capture is not in the E2E run today (it is in `scripts/rig-app-start.sh`): slice 3 adds
  it to `rig-e2e.sh`, with the same `capture-works` self-check, so a capture that saw nothing reads
  red, never green (critic 5). E2E. [check: e2e::the_google_stand_in_saw_nothing_forbidden]

O-21 and O-22 (Linear) are not in this spec: Linear's discovered sign-in refuses `http://` outside a
test-only feature, and O-22's mark needs the mirror sync run on demand. Both passes found no design
here that holds; they are #979, which builds on this spec's crate (critic 6, architect 6).

## 7. Design in short

### 7.1 Where it lives: one crate both tests and the rig share

`crates/hyperme-providers/tests/fake_mcp/` (422 lines) is already rmcp's streamable HTTP server
behind a small hyper server, with scripted answers, a 503 switch, a delay, approval scripts and a
list of every message. The app's tests include it by path. Writing a second server for the rig
would duplicate it.

So slice 1 moves it, unchanged in behaviour, into a new workspace crate
**`crates/hyperme-standin`** (`publish = false`), whose public API is the fake's: `FakeMcp`
(renamed `StandIn`, with a type alias for the old name), `google::answer`, the scripts. The
providers' and app's tests depend on it as a dev-dependency; the rig build depends on it as an
optional dependency behind `rig`. rmcp's `server` and `transport-streamable-http-server` features,
and hyper's `server`, move with it: today they are dev-dependencies of both crates; afterwards they
are dependencies of `hyperme-standin` only. Nothing in a release build depends on it (AC-17).

The crate gains what the rig needs: a seed (threads, drafts, events per account) the Google tools
answer from (R-2, R-3), the record as JSON lines (R-5, R-6), the OAuth end points (R-9) and accounts
by token (R-10). The answers for the four tools with committed shapes come from the same functions
`fake_shapes_match_live` reads (AC-2). It depends on `hyperme-core` to read the preset's forbidden
list and `send_like` (R-4); that makes no cycle as long as no `hyperme-core` test depends on the
stand-in, so the tests that drive core's sync against it live in `hyperme-providers` (architect 8).

Slice 1's moves include every file that includes the fake by path today:
`crates/hyperme-providers/tests/*.rs`, `app/src-tauri/src/mail_privacy_tests.rs:45` and the app's
tests under `app/src-tauri/src/tasks/` (architect 12).

### 7.2 The scenario

```toml
[google]
seed = "rig/google/two-threads.toml"     # invented; in the repository
[[google.accounts]]
label = "rig"
features = ["gmail", "gmail.drafts", "calendar"]
signed_in = true                         # tokens in the in-memory keychain at start
[[google.scripts]]                       # any number, in order
tool = "create_draft"
approval = 1                             # ask once, then complete; AC-29 runs in a start of its own
[[google.scripts]]
tool = "get_thread"
delay_ms = 4000
[[google.scripts]]
sign_in = "grant_only"
scopes = ["https://www.googleapis.com/auth/gmail.readonly"]
[cleanup]
text = "Thanks, Thursday at one works."
[[cleanup.scripts]]                      # R-8a on the existing stand-in
model = "rig-chat"                       # rig, rig-commands, rig-chat or rig-email
delay_ms = 6000
```

A test that needs another script starts the app with another scenario, as `rig-e2e.sh` already
restarts it. Scripts are read once at start: no endpoint changes them while the app runs, so a test
cannot leave a script behind for the next.

### 7.3 Moving the Google preset to the stand-in

The registry does not let a presets folder replace `google` (`REPLACEABLE` in
`crates/hyperme-core/src/registry.rs` holds only `linear`), and that rule stays. Today the app builds
the registry in more than one place: `settings_registry` and `connectors_view` in `connectors.rs`
(`:471`, with a fallback at `:462`), and `tasks::registry` (`tasks/mod.rs:89`), which the commands,
the pulls and the quick sheet call. Slice 3 makes them all call one function in `connectors.rs`
(`app_registry`), and only that function calls `connector_settings::registry`; AC-15a holds that no
other app code does (architect 2). Under a scenario, `app_registry` calls
`rig::rehome_google(&mut registry, &addresses)`, which replaces the five addresses on the loaded
preset and nothing else. The call is under `#[cfg(feature = "rig")]` and `rig::scenario().is_some()`.
Hooking the move into `hyperme-core`'s `connector_settings::registry` instead (the critic's
suggestion) was weighed and not taken: core has no `rig` feature, and adding one would put a test
seam into the crate every release builds. The text replacement the tests already do
(`app/src-tauri/src/tasks/tests.rs`, `needs_ok_registry`) is the model; AC-12 holds that every other
field is unchanged.

### 7.4 The sign-in

`connectors_sign_in` passes `&hyperme_providers::oauth::SystemBrowser` to `setup::sign_in_account`.
`Browser` is already a trait (`crates/hyperme-providers/src/oauth.rs:213`). Under a scenario the
command passes `rig::Browser`. `Browser::open` is synchronous, and `sign_in_detailed` binds its
listener, calls `open` (`oauth.rs:663`) and only then accepts the redirect, so `rig::Browser::open`
spawns a task and returns at once (architect 3). The task makes one GET to the authorization address
(which must be the stand-in's), reads the 302 it answers, and makes one GET to its `Location` (which
must be the app's own `127.0.0.1` redirect). Nothing else changes: the app's PKCE, state check, token
exchange and `add_account` run as for Google. The OAuth client the sign-in reads is the invented one
in the in-memory keychain (R-13). Linear's discovered sign-in and GitHub's device page get the same
`rig::Browser` under a scenario, which refuses their addresses: under a scenario no sign-in reaches
a real browser (R-14). The device flow's `connectors_device_start` asks GitHub for a code before
it opens the page, so under a scenario it checks the page with the rig browser's rule first and
refuses before any request leaves (slice 4).

### 7.5 Reading what the user would see

The driver reads the pages as it does today (Settings is inside Home; the card is the pill's page).
Two things are native and not in a page: Hyper's mark and the bubble's click. `/rig/marks` (R-16)
reads the mark's state for E2E, on the cleanup stand-in's port, which already answers
`/rig/keychain-calls` for the same reason, through a rig-only `OnceLock<AppHandle>` set in `setup`
(the stand-in starts before Tauri does); the real click and the drawn mark are the live job's
(AC-24), which already finds the bubble and clicks it for its focus check
(`scripts/rig-live-lib.sh`, `bubble_centre`).

Tool modes are a web `<select>` (`ConnectorPage.svelte:236`), which the driver sets with a `change`
event as it sets Privacy's (`scripts/rig-e2e-lib.sh`, `a_setting_reaches_the_config`). Its native
pop-up is not opened: what the steps check is what the choice does, and the choice goes through the
page's own handler and `connectors_set_tool`.

### 7.6 What the record proves that a page cannot

A page shows what the app says; the record shows what it did. AC-18 and AC-22 check that a tool
switched Off is not called; AC-25 that the model was never asked; AC-27 that a Draft with Drafts off
reads nothing; AC-28 and AC-29 the exact calls of an approval. A reviewer of a feedback item should
expect both halves in its E2E test.

### 7.7 Today's seven machine steps, and what these slices change

The 0.3.1 steps file (`docs/results/0-3-1-hands-on-steps.md`, totals) tags seven steps MACHINE:
M-1, M-3, M-7, M-8, M-9, M-10 and M-14. They run on the owner's Mac with the desktop tools, which
act in the background: there a click on the bubble is taken as a drag, and the menu-bar menu needs
full-screen control (the coordinator, 13 December 2026). So none of the seven runs unattended
today. What slices 3 to 6 change:

| Step | What it needs | After slices 3 to 6 |
| --- | --- | --- |
| M-3 | The ask box, with `search_threads` Off | Unattended: AC-19 runs it end to end on a hosted Mac through `sheet_ask`, the command the box calls. No bubble click |
| M-1 | The menu-bar menu, a native menu | Unchanged. A menu-bar menu is a live check (section 9's table), which these slices do not add |
| M-7, M-8, M-9, M-10 | A typed ask and a model's answer; no Google account | Unchanged. They would need the cleanup stand-in to script a command or Chat answer, which no slice here adds; they belong to the audit's fix item 1 (tasks.md, "Not a slice") |
| M-14 | A Settings button that quits the copy | Unchanged. An E2E test could press it and see the process end; also the audit's fix item 1 |
| M-11's bubble half (an owner step, not one of the seven) | A real click on the bubble | Unattended in the nightly live job (AC-24, slice 6), which runs on a hosted Mac whose session the gesture helper owns, so the desktop tools' background click does not apply |

So these slices make one of the seven unattended (M-3). The other six need the audit's fix item 1
(M-7 to M-10 and M-14 as E2E tests) or a live check (M-1), and this spec adds neither.

## 8. Where each check runs, and what it costs

| Runner | Criteria | Cost |
| --- | --- | --- |
| Linux (`ci.yml`) | AC-1 to AC-11 | no Mac minutes; seconds |
| Mac Rust (`ci.yml`) | AC-9a, AC-12 to AC-17 | inside the existing Mac Rust job; under a minute |
| E2E (`e2e.yml`) | AC-18 to AC-23, AC-25 to AC-32 | see below |
| Live (`live.yml`) | AC-24 | one click and one capture in the nightly; under a minute a night |

**E2E Mac minutes.** Today the run takes about 4 Mac minutes for five tests (the audit, section 1),
most of it the build. The new tests reuse that build. By slice:

- Slice 3 (M-2 to M-6, AC-18 to AC-22): one start of the app with the seed and five page checks;
  estimated 1 to 1.5 minutes.
- Slice 4 (Drafts, AC-23, AC-25 to AC-30): six tests in three starts (approval script, slow read,
  two accounts); estimated 2 to 3 minutes, of which 4 s is AC-25's scripted delay.
- Slice 5 (#970, AC-31): one start with a 6 s delay; under 1 minute.

The scripted waits add about 25 s in all (AC-23 5 s, AC-25 4 s and 10 s, AC-31 6 s); a pull on
demand (`connectors_review`) takes a second or two against loopback. The rig build also compiles
`hyperme-standin` and rmcp's server half, which slice 3 measures and records beside the run's time
(architect 13).

So about **4 to 6 more Mac minutes per push** of a pull request that touches the app or crates,
taking the run from about 4 to about 8 to 10. With three to five writing threads that is
noticeable in the queue (audit, section 5). Two rules hold it:

1. Slice 3 measures the real time on its pull request and writes it into
   `docs/results/<date>-rig-mail-standin.md`. If the Google block passes 6 minutes, it runs as its
   own job in `e2e.yml` only when the pull request touches `crates/hyperme-core/src/{mail,sync,
   connector_*}`, `app/src-tauri/src/{mail_*,connectors,tasks}*`, `crates/hyperme-providers/src/
   {mcp,actions,oauth}*`, the Google preset, or the stand-in; and always on `master`.
2. `e2e.yml` belongs to the rig's threads; "ci-mac-report" owns workflow reporting, so the slice
   that adds a job hands that thread the job's name for the morning report and changes nothing of
   its files.

## 9. A rule for the feedback list

The owner's feedback list comes next (after 0.3.1). This rule is what each of its items brings, so
that "what reaches the owner is already tested" holds item by item. It is written to be applied by
a thread that has not read this spec. It amends the build path, which is the owner's, so it goes to
him as a decision card (section 13) before it is added to `CLAUDE.md` and `CONTRIBUTING.md`; until
then, threads apply it as a default.

**For each item that changes what the user sees or what HyperMe does, the pull request brings a
machine check of the running app for every line below that fits** (an item reached through a
setting but seen on the bubble needs both an E2E test and a live check, as this spec's M-11 does;
critic 2):

| The behaviour is reached through | The check | Where |
| --- | --- | --- |
| A page, a Tauri command, a setting, a typed or scripted ask, a scripted dictation, a connector (the Google stand-in) or a model's answer (the cleanup stand-in) | an E2E test in `scripts/rig-e2e-lib.sh`, citing the item's `AC-n`, asserting the words on screen **and** what the stand-ins received or did not receive | `e2e.yml`, on the pull request (if the Google block is filtered by paths, section 8, the item's files are under that filter, or the filter is widened in the same pull request) |
| A native window, the bubble, a drag, a menu-bar menu, focus, a paste into another app, real key events | a live check in `scripts/rig-live.sh` | `live.yml`, nightly; the item is not called done until one scheduled night is green |
| How a page looks | a page test with an approved image, and the design pass on the machine's images | `pages-look.yml` |
| Logic with no new behaviour on screen (a parser, a rule) | unit tests only | `ci.yml` |

And, without exception:

1. **A tool limit is never a reason.** If the check cannot be written because the rig cannot reach
   the behaviour (no stand-in for that service, a script the stand-in lacks, a native control), the
   thread opens a rig slice for it and builds it first. Only if the owner, on the item's decision
   card, accepts the item without it may the item reach him with its hands-on step reading "not
   automated yet, #<issue>" (never a P-code; the audit's fix item 1). That escape is his choice, not
   the thread's (critic, follow-up 5; card #976).
2. **Only spec 671's P1 to P7 skip a machine** (the closed list in
   [`specs/671-test-rig/spec.md`](../671-test-rig/spec.md), section 6: real audio hardware, first
   permission prompts, taste, the owner's own accounts, a paid run on his keys, the week of daily
   use, an app that needs a licence), and the step that skips names its code.
3. **A fault the owner found gets the check that would have found it**, failing first, in the fix's
   pull request; its row in `docs/results/sittings-ledger.md` names that check.
4. **The item's hands-on step is tagged `[run: e2e::<test>]` or `[run: live::<check>]`**, so the
   version gate's R-1 reads the machine's verdict, not a person's.
5. **A Google, Linear or GitHub behaviour checked against the stand-in is also covered by the live
   connector check** (`examples/test_account.rs check` in `crates/hyperme-providers`, run by hand
   for now and by `live-connectors.yml` once #881 is decided; T-3 PR 2 of
   `docs/plans/2026-12-10-test-system.md`) when the item changes what is sent to the service (a new tool, new
   arguments, a new scope): the stand-in proves the app's side, only the real service proves the
   service's.

## 10. Prior art and reuse

What exists, what is reused, and what is new:

| Piece | Where it is | Used how |
| --- | --- | --- |
| The rig build, its scenario, guard and sealed folders | `app/src-tauri/src/rig.rs`; spec 671 6.1 | Extended with `[google]`; the guard, folders and in-memory keychain unchanged |
| Loopback speech and cleanup stand-ins written into the first config | `rig.rs`, `stand_ins` | The pattern for the Google stand-in (started in `prepare`, on loopback); unlike them it takes a fresh port at each start, since its addresses are not in the config (R-15); the cleanup stand-in gets per-task model ids, the delay script and a request count (R-8a) |
| `/rig/keychain-calls` on the cleanup stand-in's port | `rig.rs` | The place for `/rig/marks` (R-16) |
| The fake MCP server: rmcp's streamable HTTP server behind hyper, scripts, 503s, delays, approvals, every message recorded | `crates/hyperme-providers/tests/fake_mcp/mod.rs`, used by the providers' and app's tests | **Moved into `crates/hyperme-standin`** and generalised; not copied (7.1) |
| Google-shaped answers held to committed live shapes | `tests/fake_mcp/google.rs`, `tests/fake_shapes.rs`, `tests/fixtures/live-shapes/` | The stand-in's answers come from them (AC-2) |
| The fake OAuth server and the fake Google REST API | `crates/hyperme-providers/tests/fake_oauth`, `fake_google` | `fake_oauth`'s token answers are the model for R-9; `fake_google` serves the REST seeder, not MCP, and stays where it is |
| The `Browser` trait of the OAuth sign-in | `crates/hyperme-providers/src/oauth.rs:213` | `rig::Browser` implements it (7.4) |
| Moving the Google preset's addresses | `app/src-tauri/src/tasks/tests.rs`, `needs_ok_registry` | The same replacement, on the loaded preset, under a scenario (7.3) |
| Setting a `<select>` through the driver | `scripts/rig-e2e-lib.sh`, `a_setting_reaches_the_config` | The tool-mode switches (AC-18 to AC-23) |
| Restarting the app within a run, reading the store with `sqlite3` | `scripts/rig-e2e-lib.sh` | Tests that need another scenario start it again |
| Clicking the bubble and capturing it | `scripts/rig-live-lib.sh`, `bubble_centre`, the look captures | AC-24 |
| A typed command or question through the router | `sheet_ask` in the E2E run | AC-19, AC-31 |
| A pull on demand, as Review on the account page runs it | `connectors_review` (`connectors.rs:1243`) | AC-18, AC-22 |
| Packet count of a run | `scripts/rig-app-start.sh` | AC-32 |

**Libraries.** rmcp 3.12 (already in the tree) has the server half; nothing else is needed. The
other options looked at: `wiremock` (an HTTP mock; it would mean writing MCP's JSON-RPC and
streaming by hand, which rmcp already does correctly, and it is a new crate), and running Google's
own server (impossible offline). No new crate.

## 11. Non-goals

- **Proving Google's side.** The stand-in proves what HyperMe sends and how it reacts. Whether
  Google still answers that way is the live connector check's job (T-3 PR 2, #881), and the shapes
  file is how the two stay together.
- **A real Google sign-in page, consent screen or browser.** The rig browser follows one redirect.
- **The steps that are truly the owner's**: his headset (P1), first permission prompts (P2), his
  own accounts and installed app (P4: O-28 to O-30, O-38, O-44, W-1, W-2), taste (P3).
- **A model choosing the right command.** The cleanup stand-in answers what the scenario says; the
  model's choice stays with the quality harness.
- **Linear (O-21, O-22).** Its own spec, #979.
- **GitHub as a tracker.** GitHub's device sign-in and tools could get a profile later; not here.
- **Fixing #968 or the Save fault (#978).** This spec gives them their checks. The fixes are their own
  issues, each starting from the failing check (AC-26, AC-28).
- **Re-tagging 0.3.1's steps.** That is the audit's fix item 1, another thread's. This spec gives
  the tests the tags will name.

## 12. Privacy and safety

- **Never in a release.** The stand-in is a crate only `rig` (and tests) depend on; the release
  tree and symbol checks fail on it and on rmcp's server half (R-18, AC-17). `bundle-macos.sh` and
  `release-macos.sh` never pass `rig`.
- **Never on the owner's Mac.** A scenario is accepted only on a GitHub-hosted macOS runner (spec 671
  AC-27); without one, nothing of this starts (AC-16). This thread never runs it locally.
- **No real data.** The seed is invented, in the repository, with `example.com` and `example.org`
  addresses (R-19). The in-memory keychain starts empty and gets only invented values (R-13); the
  real Keychain is never called (AC-13, AC-32). The stand-in records no token's value (R-5).
- **No network.** The stand-in listens on loopback and connects nowhere (R-7); the rig browser goes
  only to the stand-in and the app's redirect (R-14); AC-32 counts packets.
- **Draft-only still holds, and is checked.** The stand-in has no send tool; the forbidden names are
  refused and marked (R-4), and every E2E run asserts none was called (AC-32).
- **Loopback end points under a scenario.** `/rig/calls` and `/rig/marks` answer any local process.
  They exist only under an accepted scenario on a hosted runner, where the WebDriver server already
  runs any script in any page (spec 671 7.1), so they add no reach that is not already there.

## 13. Decisions and open questions

### Decided in this spec

- **One crate shared by tests and the rig** (7.1), over a second server in `rig.rs`: the fake
  already does most of it, and CLAUDE.md says never duplicate.
- **The preset is moved, not replaced** (7.3): only five addresses change, so the tools, modes,
  scopes and forbidden list under test are the shipped ones.
- **The real sign-in code runs** (7.4), through the existing `Browser` trait, so #968's path (a
  sign-in with Drafts unticked) is the real one.
- **Scripts are fixed at start** (7.2): no endpoint changes the stand-in while the app runs.
- **E2E over live** wherever a page or command reaches the behaviour; live only for the native click
  (8).

### For the owner (a decision card)

- **The feedback rule (section 9)** amends the build path. Card #976: "Default: every
  feedback item that changes what you see brings a machine check of the running app". Default: apply
  it from the first feedback item; cost if wrong: a few rig slices built before items that turn out
  not to need them.

No behaviour of HyperMe changes in this spec: no question about what the user sees.

## 14. Pre-mortem

It is three months later and this failed. Why?

| Why | Answer in this spec |
| --- | --- |
| The stand-in drifted from Google and the checks were green on behaviour Google no longer has | Shapes held to the committed live ones (AC-2); the live connector check is the other half (rule 5 of section 9) |
| A test passed because the stand-in was too kind: it never asked for approval, never failed | Scripts are per test and the record proves the script ran (AC-8, AC-28) |
| The rig code leaked into a release | Release tree and symbol checks (AC-17) |
| E2E grew to 20 Mac minutes and threads waited an hour | Measured in slice 3, split by paths past 6 minutes (section 8) |
| Tests went green by reading the page while the app still sent the call | Record assertions in every E2E test (7.6, AC-18, AC-25, AC-29) |
| The sign-in seam let a test copy on a person's Mac sign in without a browser | The rig browser exists only under an accepted scenario, which needs a hosted runner (R-14, R-17, AC-16) |
| Two tests shared a stand-in and one's script broke the other | One scenario per start; scripts fixed at start (7.2) |

## 15. Design review

Two passes on 13 December 2026, each in a fresh context. This session does not offer the project's
gates by name, so each was a general agent told to read its gate file (`.claude/agents/architect.md`,
`.claude/agents/critic.md`) and follow it. The critic was told the costly failure: "a step reaches
the owner that a machine could have run (a check green without exercising the behaviour, or a
stand-in too kind to reproduce the fault), or rig code or a sign-in seam reaches a release build or
the owner's Mac". Neither saw the other's answer.

### Architect: CHANGE FIRST, four musts

| # | Finding | Answer |
| --- | --- | --- |
| 1 (must) | R-15 and AC-15 read Google's addresses from `config.toml`, which never holds them; the state of a restart is not said | R-15 rewritten: a fresh port at each start, addresses only in the loaded registry; what a restart does to the seed, the record, the keychain and `granted_scopes` is listed; AC-15 tests it |
| 2 (must) | More places build the registry than 7.3 named (`connectors_view`, `tasks::registry`) | R-12 and 7.3: one app function, `app_registry`, the only caller of `connector_settings::registry`; AC-15a, a source test, holds that |
| 3 (must) | `Browser::open` is synchronous: two fetches inside it hang the sign-in | R-14 and 7.4: the rig browser spawns its fetches and returns at once |
| 4 (must) | AC-18 and AC-22 wait for a pull that runs every 30 minutes | The account page's Review command, `connectors_review`, runs the pulls on demand; the tests call it (section 6, "Running a pull now") |
| 5 | Linear's and GitHub's sign-ins still use `SystemBrowser` | R-14: every sign-in gets the rig browser under a scenario, which refuses their addresses; AC-16a |
| 6 | Linear has no sign-in design | Linear leaves this spec: #979 (also critic 6) |
| 7 | `/rig/marks` needs the app handle; the stand-in starts before Tauri | R-16: a rig-only `OnceLock<AppHandle>` set in `setup`, 503 before; it reads the mark's current state |
| 8 | The forbidden list is written out a second time | R-4: read from the preset and `send_like`; the crate depends on `hyperme-core`, tests of core's sync stay in `hyperme-providers` (7.1) |
| 9 | A short refresh-token expiry removes the client; R-11 should call `add_account` | R-9 and R-11 changed accordingly |
| 10 | AC-7 names no way to catch an outbound connection | AC-7 narrowed: loopback listener, and no HTTP client among the crate's dependencies |
| 11 | AC-28 and AC-29 in one start need two asks | AC-29 runs in a start of its own |
| 12 | `mail_privacy_tests.rs` includes the fake too; the tree check must read features | Both added (7.1, R-18, AC-17) |
| 13 | The minutes leave out the compile time of the new crate | Section 8: slice 3 measures and records it |

### Critic: FIX FIRST

| # | Finding | Answer |
| --- | --- | --- |
| 1 | "The next pull sends no X" passes when no pull ran; AC-34 needs the mirror sync | Pulls run on demand (`connectors_review`), and every "not called" assertion also asserts the same pull's other call (section 6); AC-34 left with Linear (#979) |
| 2 | "First line that fits" lets an item skip its live check; where P1 to P7 and "T-3 PR 2" are; "every pull request" against the path filter | Section 9: "every line that fits", P1 to P7 named with their source, the live connector check named by file, the filter rule stated |
| 3 | AC-28 may be green on the very candidate where the owner saw the Save fault | #978 opened; AC-28 runs once on 76c44b2; if green there, O-18's Save half is not retagged on it alone |
| 4 | "Per kind of request" undefined; AC-31 may pass on a card never on Thinking | R-8a: the kind is the model id (`rig`, `rig-commands`, `rig-chat`, `rig-email`); AC-31 first asserts at least 1 s on "Thinking…"; AC-9a |
| 5 | The packet count is not in the E2E run | AC-32: slice 3 adds the capture to `rig-e2e.sh` with its `capture-works` self-check |
| 6 | Linear has no requirement; O-21's GitHub half has no AC | Linear leaves this spec: #979, which carries both halves |
| 7 | The port in the config; what if the stand-in fails to start | R-11 and R-15 (as architect 1); a stand-in that cannot start refuses the scenario |
| 8 | The review warning sits on slice 2, which does not touch `connectors.rs`; slice 3 claims `/rig/marks` | tasks.md: the warning moves to slice 4; the `/rig/marks` half of AC-16 is now AC-16a in slice 4 |
| 9 | AC-30's "no call for A" breaks on any pull of A | AC-30 asserts no `get_thread` and no `create_draft` for A |
| 10 | AC-9 repeats `approvals.rs` | AC-9 keeps only what is new (one draft kept); the round trip stays with the moved `approvals.rs` |
| Follow-ups | M-12's "before the read" branch; AC-23's "no `create_draft`" cannot fail; AC-7's method; hooking core's registry; rule 1's escape | AC-25 names #827 for the other branch; AC-23's line dropped; AC-7 narrowed; core hook weighed and not taken (7.3: core has no `rig` feature); the escape is the owner's choice and on card #976 |
