# GitHub's similar-issues search: the session's share of the time (#476)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 16 GB, macOS 26.6.2
- **Network:** loopback for the fake; the owner's home connection for the live run (not measured)
- **Tool:** [`similar_session.rs`](../../crates/hyperme-providers/tests/similar_session.rs)
  (`cargo test -p hyperme-providers --test similar_session -- --nocapture`)
- **Live calls:** one read-only run against GitHub and Linear (section "Live run")

## What was asked

PR 473's live check measured GitHub's similar search at 1,914 to 2,161 ms in all 4 runs, over
spec 382 R-29's 1.5 s cut-off. Each call there opened a new MCP session. How much of that is
opening the session, and does the app open one per search?

## The app opened a new session for every search

`run_similar` (`app/src-tauri/src/voice_commands.rs`) built a new `RemoteServer` through
`tasks::account_server` for each search, so each search opened its own session. A new client
also forgets that the server refused `server/discover`, so it asks again every time (R-1a).

## The breakdown on the fake

A device-flow account, as GitHub's, on the fake server in its older mode (it knows `initialize`,
refuses `server/discover`). Every request is held 100 ms, standing in for one round trip to a far
server, so the counts show as time.

| Search | Time | HTTP requests | JSON-RPC messages |
| --- | --- | --- | --- |
| Cold (new client) | 429 to 432 ms | 5 | `server/discover` (refused), `initialize`, `notifications/initialized`, `tools/call` |
| Warm (same client), 3 runs, 2 test runs | 104 to 105 ms each | 1 | `tools/call` |

So a cold search costs about 4.3 round trips and a warm one 1. Opening the session is about
three quarters of a cold search's requests.

A kept session the server has dropped (HTTP 404 on its session id) does not break the kept
client: rmcp opens a new session within the same search and it is answered (test
`a_dropped_session_is_opened_again`).

## What that suggests for GitHub (an estimate, not measured)

If GitHub's round trips cost about the same, 1.9 to 2.2 s over about 4.3 round trips is roughly
450 to 500 ms each, and a warm search would take about 0.5 s, within the 1.5 s cut-off. That
holds only if GitHub's search call is not much slower than its `initialize`, which was not
measured: the live check timed whole searches only. Two limits stay either way:

- The first search after HyperMe starts (or after a new sign-in) is still cold, so that card may
  still show "Could not check for similar issues".
- A warm session only helps while GitHub keeps it. How long GitHub keeps an idle session was not
  measured.

## The change

The app now keeps one search client per account, connector, server and address
(`hyperme_providers::mcp::KeptServers`, used by `tasks::search_server` and `tasks::search_with`).
It serves GitHub's and Linear's searches alike. Rules, each tested against the fake
(`similar_session.rs`):

- each search after the first reuses the open session (`a_warm_client_searches_in_one_request`);
- a search that fails or is skipped drops its client, so the next starts with a new one
  (`a_failed_search_drops_the_kept_client`);
- a client unused for 10 minutes is dropped, which ends its session, so no session or event
  stream stays open while nobody searches (`an_idle_kept_client_is_dropped_and_its_session_ended`,
  with a short idle time);
- a new sign-in or a disconnect drops the account's clients
  (`clients_are_kept_per_key_and_forgotten_by_account`).

## Live run (4 December 2026)

Run from master at `b16b4fc` (PR 492 merged), on the machine above, over the owner's home
connection (not measured). Read only: Linear signed in with the `read` scope and was disconnected
at the end (its own token revoked, its own Keychain items gone); GitHub used the `gh` token in
memory. Nothing was created or changed, and the installed app was not touched.

```bash
CARGO_INCREMENTAL=0 GITHUB=1 PAUSE_MINUTES=5 cargo run -p hyperme-providers --example linear_live_check
```

### Searches on one kept client (R-29: 1.5 s)

| Tracker | Cold | Warm (3 runs) | After 5 min idle | All answered |
| --- | --- | --- | --- | --- |
| GitHub | 1,795 ms | 1,002, 1,058, 994 ms | 1,381 ms | yes |
| Linear | 212 ms | 100, 120, 132 ms | 924 ms | yes |

GitHub's one-off similar search (a new client, as before PR 492) took 1,705 ms in the same run.

### How each server holds a session

| Tracker | `initialize` | `mcp-session-id` returned | `notifications/initialized` | GET event stream | DELETE |
| --- | --- | --- | --- | --- | --- |
| GitHub | 200 | yes | 202 | 405, not an event stream | 204 |
| Linear | 200 | no | not probed (no session) | not probed | not probed |

### What it shows

- **GitHub, warm:** about 1.0 s, within 1.5 s in all 3 runs. Keeping the client saves about
  0.8 s per search. The fake's estimate of about 0.5 s for a warm search was too low: GitHub's
  search call itself takes about 1 s.
- **GitHub, cold:** 1.7 to 1.8 s, still over 1.5 s. The first search after HyperMe starts, after
  a new sign-in, or after 10 idle minutes (the kept client is dropped) still shows "Could not
  check for similar issues".
- **GitHub, after 5 idle minutes:** 1.38 s, answered, within 1.5 s. GitHub keeps sessions
  (it returns `mcp-session-id`); this one run cannot tell whether that session was still held or
  a new one was opened.
- **GitHub refuses the GET event stream (405).** So a kept GitHub client holds no open stream
  while idle; only the session id is kept.
- **Linear is stateless:** no `mcp-session-id`, so there is no session to keep or end. Every
  search was well within 1.5 s; the slower one after the pause (924 ms) still is.

If the first, cold GitHub search must also meet 1.5 s, that needs either a change to R-29's
cut-off for GitHub (the owner's call) or opening the client before the search is needed.

## Opening the session while the ticket is planned (fake only)

After the live run (PR 500), the cold search was the one left over 1.5 s. The app now opens the
kept search client of the one account a ticket most likely goes to (the tracker or team named,
else the default or the last used) as soon as the router is sure of the ticket row (a ticket
keyword at the start of the words, or the classifier's answer), while stage 3 fills the ticket
in and it is planned (`Stages::understand_noting`, `similar::likely_target`,
`KeptServers::warm`; owner, 4 December 2026, spec 382 R-32a). The same
kept client, the 10-minute idle drop and the drop on failure apply to it.

On the fake, with every request held 100 ms and the plan standing in at 600 ms
(`a_warm_up_during_the_plan_leaves_the_search_one_round_trip`):

| | Time |
| --- | --- |
| Opening the session, alongside the plan | 603 ms (the plan's own time) |
| The search after the plan | 107 ms, 1 request |
| Release to answer | 711 ms |
| A cold search after the plan, as before | about 1,030 ms |

A search that starts while the opening is still under way waits for that session and opens no
second one (`a_search_during_the_warm_up_opens_one_session`). An opening that fails, or one
with no cached token (nothing is sent), keeps no client (`a_failed_warm_up_drops_the_client`);
one never searched is dropped after the idle time (`an_unused_warm_up_is_dropped_when_idle`).

What it suggests live (an estimate, not measured): GitHub's cold opening took about 0.8 s of the
1.8 s, which now overlaps the plan, so the first search would cost about the warm 1.0 s,
provided the plan takes at least as long as the opening. A ticket keyword further on in the
words ("create a ticket for …") is not sure, so that phrasing opens nothing early and its first
search stays cold. A session opened for a ticket that is then dropped, or that goes to another
tracker, is ended after 10 idle minutes. No live call was made.
