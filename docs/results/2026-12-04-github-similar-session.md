# GitHub's similar-issues search: the session's share of the time (#476)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 16 GB, macOS 26.6.2
- **Network:** none: loopback only, against the fake MCP server
- **Tool:** [`similar_session.rs`](../../crates/hyperme-providers/tests/similar_session.rs)
  (`cargo test -p hyperme-providers --test similar_session -- --nocapture`)
- **Live calls:** none. Nothing reached GitHub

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

## To confirm live (not run)

#476 stays open until this runs. It is read only, and was not run here: a live call waits for the
0.3 coordinator's yes and the owner.

```bash
GITHUB=1 PAUSE_MINUTES=5 cargo run -p hyperme-providers --example linear_live_check
```

This signs in to Linear (the consent page, `read` only) and borrows the `gh` token for GitHub, as
PR 473's run did. For each tracker it prints:

1. Four searches on one kept client: `cold`, then three `warm`, each with its time and whether it
   was answered.
2. After a 5 minute pause on the same client, one more search, its time and whether it was
   answered. That tells whether the server still holds an idle session (fast), dropped it and
   rmcp opened a new one (about the cold time), or the search failed.
3. A probe by hand: whether `initialize` returns an `mcp-session-id`, the status of
   `notifications/initialized`, whether a GET for the event stream on that session is accepted
   (its status, and whether it is an event stream), and the DELETE's status.

Statuses, yes/no and timings only. With two trackers the pause runs twice, so the run takes
about 12 minutes more. `GITHUB_ONLY=1` skips Linear, but it runs GitHub's checks three times,
each with its own pause.

If the warm searches still miss 1.5 s, changing R-29's cut-off for GitHub is the owner's call.
