# Linear as a tracker: design

How [spec.md](spec.md) is built. Draft; the shapes marked "slice 1" are checked live before the
code that depends on them.

## Where it fits

```
Settings → Connectors ── "Sign in with Linear" ──► providers::oauth (discovery, registration,
        │                                            PKCE, resource, iss) ──► Keychain
        │ default team, spoken names                                 │
        ▼                                                            ▼
config.toml [connectors]                              mcp::RemoteServer (bearer, refresh)
        │                                                            ▲
        ▼                                                            │
commands::ticket::plan ── TicketPlan ── card ── ↵ ── actions::run_ticket ──► save_issue
sync::pull_issues ── sync:linear-linear job ─────────────────────────────► list_issues, get_issue
sync::close_offer ── card ── ↵ ──────────────────────────────────────────► save_issue (id, state)
```

Everything Linear-specific is in `presets/linear.toml`. Rust changes are generic: a sign-in kind
that discovers its endpoints, a few new preset keys, and the planner and the mirrors reading those
keys instead of assuming GitHub.

## What the OAuth module lacks

`crates/hyperme-providers/src/oauth.rs` today (spec 97): fixed `auth_url` and `token_url` from the
preset, the user's own client id (and optional secret) from the Keychain, loopback on
`127.0.0.1:<any port>`, PKCE S256, `state`, refresh with rotation, revoke. Linear needs:

| Missing | What it does | Where |
| --- | --- | --- |
| Protected resource metadata (RFC 9728) | From the `401`'s `WWW-Authenticate: resource_metadata=…`, or the well-known path under the server URL, find the authorization server and the resource id | new |
| Authorization server metadata (RFC 8414) | Read `authorization_endpoint`, `token_endpoint`, `registration_endpoint`, `revocation_endpoint`, `code_challenge_methods_supported`, `issuer` | new |
| Checks on what was discovered | Pinned issuer, `https://` on the issuer's host, S256 present (R-4) | new |
| Dynamic client registration (RFC 7591) | `POST register` with `client_name = "HyperMe"`, `redirect_uris = ["http://127.0.0.1/"]` (see "Loopback port"), `grant_types = ["authorization_code", "refresh_token"]`, `token_endpoint_auth_method = "none"`, `application_type = "native"` | new |
| A registered client kept per account | The client id (and a secret, should a server issue one) in the Keychain next to the refresh token | new |
| Resource indicator (RFC 8707) | `resource=https://mcp.linear.app/mcp` on the consent URL and every token request; the MCP authorization spec asks clients for it | `consent_url`, `token_request` |
| `iss` in the redirect (RFC 9207) | `Loopback::wait_for_code` reads `iss`; when the metadata says it is sent, a missing or different `iss` fails | `answer_redirect` |
| Resource checks (RFC 9728) | The `resource_metadata` link on the MCP server's host; the document's `resource` equal to the server URL | new |
| A refused client | `invalid_client` on a refresh or request marks the account "Sign in again"; registration happens only inside a browser sign-in, since a refresh token is bound to the client that got it | `refresh` caller |
| Endpoints at run time | `OAuthConfig` built from discovered metadata instead of `OAuthEndpoints` from the preset | `OAuthConfig::from_discovery` |

What stays: the loopback listener, PKCE, `state`, the refresh loop with rotation and the
concurrent-refresh retry, revoke with "may still be listed", redaction of secrets in `Debug` and
errors, the `ai.hyperme.connector` Keychain service. Google's and GitHub's sign-ins do not change:
the new parts run only for the new preset kind.

### Library or own code

The rules for 0.3 ask for well-kept libraries over home-grown low-level code. `rmcp`, already a
dependency at 3.12.0, has an `auth` feature (`rmcp::transport::auth`): `AuthorizationManager` with
`resolve_metadata` (RFC 9728 and RFC 8414, with resource checks), `register_client` (RFC 7591),
client ID metadata documents, PKCE, the code exchange, refresh, and a `CredentialStore` trait. It
brings the `oauth2` crate (MIT or Apache-2.0) and `async-trait`.

**Proposal:** turn on `rmcp`'s `auth` feature and use it for discovery and registration, then hand
the endpoints and client to HyperMe's existing `OAuthClient` for the browser, the loopback, the
exchange and the refresh, which already carry HyperMe's Keychain, redaction and error rules and
their tests. Slice 1 checks that the two pieces fit (the manager can resolve and register without
owning the whole flow) and measures the build size and idle memory with the feature on. If they do
not fit, the fallback is the two RFC requests written in `oauth.rs` (about 150 lines with their
checks) on the `reqwest` and `serde_json` it already uses; the reviewer of slice 2 decides with the
numbers. Using `rmcp`'s whole flow instead was considered: it would mean a second token store and a
second refresh path next to Google's, which is the larger risk.

**Slice 1 (2 and 3 December 2026, [results](../../docs/results/2026-12-03-linear-live-check.md)):**
the pieces fit: `AuthorizationManager` resolved the metadata (34 to 76 ms) and registered (119 ms)
without owning the browser, exchange or refresh, which the spike did itself and which all worked
against Linear. Cost: +403,824 B on a stripped release binary (+7% of the spike), no idle memory
increase. But the feature brings `oauth2` 5.0.0 and with it `chrono` 0.4.45 (RUSTSEC-2026-0543,
unmaintained), which the workspace's `Cargo.toml` avoids on purpose. `cargo deny check` still
passes, because cargo-deny 0.22.1 flags an unmaintained crate only when it is a direct
dependency.

**Decision (coordinator review of slice 1, 3 December 2026):** the root `Cargo.toml` rejects
`chrono` as unmaintained, so the `rmcp` `auth` feature stays off. Slice 2 builds the fallback by
default: discovery (RFC 9728, RFC 8414) and registration (RFC 7591) written in the existing OAuth
module, `oauth.rs`, about 150 lines with their checks, on the `reqwest` and `serde_json` it
already uses, with no new crate. The proposal above is replaced. Bringing `chrono` back needs the
owner's yes, asked through the 0.3 coordinator with numbers, and only if the fallback proves
costly.

### Loopback port

HyperMe binds `127.0.0.1` on a port the OS picks, so the port differs at each sign-in. RFC 8252,
7.3 says the server must allow any port for a loopback redirect; Linear does not document it.
Slice 1 checked it.

**Result (2 and 3 December 2026):** Linear does not compare the port of a `127.0.0.1` redirect.

- **Token exchange, checked for the no-port registration only** (the live run, 3 December): a
  client registered with `http://127.0.0.1/` (no port) completed consent and the token exchange
  with a redirect on a port the OS picked.
- **Manual probes of the consent page** (2 December, `curl` by hand, not committed; no sign-in, no
  exchange): two throwaway registrations and seven `GET` requests to `/authorize`, where `200`
  means the consent page was served and `400` means the redirect was refused. Registered
  `http://127.0.0.1/callback` (no port): ports 50001 and 61234 gave `200`; path `/other` and
  host `evil.example` gave `400`. Registered `http://127.0.0.1:50001/callback`: ports 50001 and
  61234 gave `200`; `localhost:61234` gave `400`.

So Linear compares host and path, not the port. HyperMe registers `http://127.0.0.1/` once per Mac
and reuses it (R-5), and the redirect stays at the path `/`. The fallback (register at each
sign-in) is not needed.

## Keychain

Service `ai.hyperme.connector`, as today. For account `linear:<label>`:

| Item | Holds |
| --- | --- |
| `linear:<label>` | The refresh token (as Google's) |
| `linear:<label>#client` | JSON: `issuer`, `client_id`, optional `client_secret`, `registered_at`, and the `resource`, `token_endpoint` and `revocation_endpoint` the sign-in checked (named like `<account>#refresh` in `mcp.rs`) |

The client id is not a secret in a public client, but it belongs to one Mac's registration and is
kept with the token so a disconnect removes both. Nothing about sign-in goes into `config.toml`.

Slice 2 keeps the checked endpoints with the client so a refresh after a restart, and a
disconnect, need no discovery. A kept client is used only when its issuer equals the pinned one
and its endpoints are on that issuer's origin; otherwise it counts as none and the next sign-in
registers anew. Every sign-in still discovers (R-3) and replaces the kept endpoints with what it
found. `invalid_client` on a refresh or a code exchange removes the client item, so the account
shows "Sign in again" and that sign-in registers (R-5). Built in `oauth/discovery.rs`; the
fake OAuth server in `tests/fake_oauth` plays the discovered server.

## The preset

```toml
# presets/linear.toml (sketch; tool names from tools/list, 1 December 2026; shapes checked in slice 1, 3 December)
id = "linear"
name = "Linear"
kind = "discovered-oauth-mcp"     # new: endpoints found at sign-in (RFC 9728, RFC 8414)
issuer = "https://mcp.linear.app" # pinned (R-4)
tools_verified = false
preview = "v0_3"                  # new form; `true` still means v0_2 (GitHub)
unlisted = "off"                  # new; a tool no list names is off, not ask (R-12)
forbidden_tools = ["merge_*"]

[[servers]]
id = "linear"
label = "Your Linear issues"
url = "https://mcp.linear.app/mcp"
scopes = ["read"]
optional_scopes = { write = ["write"] }
optional_labels = { write = "Create issues, and close them when you tick them done" }

[[actions]]
tool = "save_issue"
server = "linear"
ticket = true
plan_only = true                                     # #390: the router never gets save_issue itself
needs = "linear.write"                                # the setup switch, saved as `<server>.<scope>` (slice 5 fix)
title = "New Linear issue"
enter = "Create issue"
destination = { label = "Team", args = ["team"] }   # new; GitHub's default is Repository, ["owner", "repo"]
text_arg = "description"                             # new; default "body"
mentions = "@"                                       # new; the card names who Linear will notify (R-34)
created = { url = "url", identifier = "id" }         # new; default html_url|url and the number.
#   UNCONFIRMED until slice 7: list_issues and get_issue carry the key in `id` and have no
#   `identifier`, but the save_issue answer is not checked live (slice 7 records it).
fields = [["title", "Title"], ["description", "Text"], ["labels", "Labels"]]

[[pull]]
server = "linear"
tool = "list_issues"
args = { assignee = "me", includeArchived = false, limit = 100,
         fields = ["uuid", "id", "title", "url", "updatedAt", "statusType", "assigneeId"] }
over = { arg = "state", values = ["unstarted", "started"] }   # new; "to do" and "in progress" (L-3)
cursor = { arg = "cursor", next = "cursor", more = "hasNextPage" }  # new; paths checked in slice 1
list = "issues"                                     # checked in slice 1
fields = { id = "uuid", identifier = "id", title = "title", url = "url", updated = "updatedAt",
           assignees = "assigneeId" }
mirror = true
check_tool = "get_issue"
check_id = "id"                                     # new; GitHub keeps owner, repo, issue_number
check_args = { fields = ["uuid", "statusType", "assigneeId"] }
done = { field = "statusType", done = ["completed"], dropped = ["canceled", "backlog", "triage"] }  # new; any other value is left
close_tool = "save_issue"
close_id = "id"                                     # new
close_args = { state = "completed" }
me = { tool = "get_user", args = { query = "me" }, path = "id" }   # new; path checked in slice 1
untrusted = true                                    # new; R-26
into = "issues"

[tools]
read = ["list_issues", "get_issue", "list_teams", "get_team", "get_user", "list_users",
        "list_projects", "list_issue_labels", "list_issue_statuses"]
ask = ["save_issue", "save_comment"]
off = ["delete_*", "share_*", "unshare_*", "save_project*", "save_document", "save_milestone",
       "save_release*", "save_status_update", "save_home_*", "save_issue_label", "retire_*",
       "restore_*", "create_*", "prepare_*", "mark_notification", "extract_images"]
```

`includeArchived`, `limit` and `fields` are not strings: `Pull.args` changes from
`BTreeMap<String, String>` to TOML values, with the `{now}` placeholders still filled in strings.
Existing presets parse unchanged.

## Registry changes

Slice 3 named the identifier paths `identifier`, not `key` as first sketched: the preset check
refuses any key named `key` (or ending in `_key`) as a likely secret (`looks_like_secret`). The
sketches here use the new name; slice 5b's `[actions.similar]` fields do too.

All in `crates/hyperme-core/src/registry.rs`; each new key has a default that reproduces today.

- `Kind::DiscoveredOauthMcp` and `Auth::Discovered { issuer }`: no endpoints in the preset.
- `Connector.preview: bool` becomes `Preview { None, V0_2, V0_3 }`; the preset key accepts `true`
  (V0_2, GitHub as today) or `"v0_3"`. Every place that offers or uses a connector asks
  `allowed(v0_2, v0_3)`: today's filters (`connector_settings.rs` line 413,
  `app/src-tauri/src/connectors.rs` lines 265, 699, 986), and newly `trackers()` and
  `with_tickets` in `commands/ticket.rs`, `sync_jobs` and `close_offer` in `sync.rs`, and the
  connector tool list. A Linear account left in the config with the switch off is then inert
  (R-1). Since `v0_3` implies `v0_2` (0.3 plan), a V0_3 preset needs both. *Since
  the 0.2 preview switch was removed on 4 December 2026 (owner: "the default code should be 0.2"): `Preview { None, V0_3 }`, `allowed(v0_3)`, and `true` or `"v0_2"` in a preset parse
  as no switch.*
- `Action`: `destination` (label and argument names; default `Repository`, `["owner", "repo"]`
  split on `/`), `text_arg` (default `body`), `created` (paths; default `html_url|url` and the
  number from the link).
- `Pull`: `over`, `cursor`, `check_id`, `close_id`, `done`, and a `key` field path. Without them
  the GitHub path runs as today (`page_arg`, `total_count`, `issue_ref`).
- A check at load: a `ticket` action whose `needs` is off for an account is not a tracker for that
  account (R-9).

## Accounts and destinations

`AccountEntry` keeps `default_repo` and `repos` for GitHub, untouched. Linear adds:

```toml
[[connectors.accounts]]
connector = "linear"
label = "work"
features = ["linear", "linear.write"]
default_destination = "MOB"
destinations = [{ id = "MOB", name = "Mobile" }, { id = "WEB", name = "Web", said = "website" }]
```

`id` is the team key Linear accepts as `team`; `name` comes from `list_teams` at setup; `said` is
the user's spoken name when it differs.

**Which tracker (L-2).** There is no default tracker setting. The planner takes, in order: the
tracker named in the words; the tracker of a named destination; the tracker of the last ticket
that ↵ made; the first tracker account in the list (today's choice). "Last ticket made" is read
from the command history that spec 27 slice 9 already writes (`SqliteHistory::log_command`): the
newest ticket row that ended confirmed. "First connected" means the first account in the order of
`[[connectors.accounts]]` (the order they were added) that is on, is a tracker and has a default
destination, which is how `pick` chooses today (`ticket.rs`). The log has no account column today
(`crates/hyperme-platform/src/history/commands.rs`), so slice 5 adds one. The log can be switched
off, aged out or rows deleted; then there is no "last used" and the choice falls back to the first
tracker account, flagged "first connected" (R-16b). So Esc, a refused write and a timeout never change it (R-16b), and no new
store is needed. The last two steps set `TicketPlan.picked`: `Named`, `LastUsed` or `First`.
With only GitHub connected the planner never reads the history and `picked` is `Named` or
`First` with no flag, so the 0.2 card is unchanged.

## The ticket planner

`commands/ticket.rs` becomes generic over a `Destination { tracker, account, id, names, label }`
list built from the accounts:

- GitHub accounts give one destination per repository, names `owner/name` and `name`, as `pick`
  matches today.
- Linear accounts give one per team, names the key, the team name and `said`.

`pick` then works on that list: the same squash, the same refusal of a shared name. For Linear
destinations it also drops a trailing "team" or "equipo" before matching; GitHub's matching keeps
today's rules (only a leading "the"), so 0.2 is unchanged. A named
tracker ("Linear") narrows the list to that tracker's destinations before matching, and with no
destination named takes that tracker's default.

**The tool schema.** With GitHub the only tracker, the schema stays byte-for-byte today's
(`title`, `body`, `repo`, `labels`), so 0.2 is unchanged (R-2, AC-1, AC-2). With a Linear account
on, `repo` is replaced by `destination` ("the repository or team, only when the user named one")
and `tracker` (an enum of the connected trackers' names) is added when there are two or more. The
schema is built from the accounts, so a user who only has Linear sees `destination` and no
`tracker`.

The call: `fixed` arguments, then the destination's arguments (`team = "MOB"`), `title`, the text
under `text_arg`, labels when said. The card's first line is `"<tracker> · <destination name>"`
for a Linear destination; GitHub's stays `("Repository", "owner/name")`.

`created()` reads the preset's `created` paths; `Created` gains `key: Option<String>` for
`MOB-42`. GitHub's number and link read as today.

## The mirrors

`sync::pull_issues` keeps its shape and reads the new keys:

- **Pages.** With `cursor`, it calls until `more` is false, passing `next` back, up to
  `MAX_PAGES`; complete when the last page said no more. With `over`, it runs the pages once per
  value and is complete only when every value was. GitHub's `page_arg` and `total_count` path is
  untouched.
- **Keys.** The task's reference is `fields.id` (`uuid`); its notes are `fields.identifier` (`MOB-42`)
  when the preset has one, else `issue_ref` as today.
- **Missing issues.** `check_id` sends the stored reference as one argument (`id`) instead of
  `owner`, `repo` and `issue_number`. The answer is read with `done`: a `done` value finishes the
  task as done, a `dropped` value drops it, and a state outside `over.values` (back in backlog)
  drops it too; GitHub's `state` reading stays the default.
- **Who "me" is.** With `me = { tool = "get_user", args = { query = "me" }, path = "id" }` in the
  pull, the job reads the account's user once per pull (a read tool, in the allowlist) and
  compares it with `assigneeId`. Without `me`, GitHub keeps `own_login` as today.
- **Untrusted titles.** `untrusted = true` on the pull stores a mark with each mirror it writes
  (a field on `Source::Mirror`, kept in the task store). Since the 0.2 fix #389, `day_context`
  wraps every mirror title and every meeting title, marked or not, inside one wrapper made for the
  call (`sync::Fence`: a tag with a random part checked absent from the titles), with a note that
  says once the titles are data. So a Linear mirror is wrapped with the switch off and the preset
  not loaded (R-26). The stored mark is kept for other uses; GitHub's pull sets it in
  `github.toml`. Outside `day_context`, `untrusted_text(source, text)` wraps one text and names
  its source.
- **Close offer.** With `close_id`, the arguments are `close_args` plus the stored reference; the
  question uses the notes' key: "Close MOB-42 in Linear too?". The offer needs the account's write
  feature (R-9).

## Settings → Connectors

With the 0.3 switch on, the add menu offers Linear:

1. **Sign in with Linear**: one sheet with the write switch (on), then the button. The browser
   opens Linear's consent page; the sheet waits, with Cancel. Failures name the step in plain
   words: "Linear's sign-in details look wrong" (R-4), "Linear did not accept HyperMe" (a refused
   registration), "Sign-in timed out".
2. **Teams**: the sheet lists `list_teams` with a default pick and a "say it as" field per team.
3. The account row then shows the label, the default team, "Sign in again" when needed, and
   Disconnect.

No "default tracker" row (L-2): the card shows the choice instead. The design follows
`docs/DESIGN.md` and reuses the GitHub sheet's parts.

## The card

```
┌──────────────────────────────────────────────────────┐
│ New Linear issue                                     │
│ Linear · Mobile · last used          (attention ink) │
│ Title   Crash when the upload sheet closes           │
│ Text    The sheet closes and the app quits …         │
│ Similar open issues                                  │
│   MOB-31  Upload sheet crash on close         ↗      │
│   MOB-17  Crash after cancelling an upload    ↗      │
│ ↵ Create issue     Esc Cancel     ⌘K More            │
└──────────────────────────────────────────────────────┘
```

The flag ("last used", "first connected") appears only when the tracker was not named (R-16a),
in the token for attention text from `tokens.css`. The similar list takes the space of up to three
rows when it arrives; until then nothing is reserved, so a card with no match does not jump.
Invented example.

## Similar issues (L-4)

A new optional table on the ticket action, data only:

```toml
# linear.toml
[actions.similar]
tool = "list_issues"
args = { query = "{title}", team = "{destination}", limit = 10,
         fields = ["id", "title", "url", "statusType"] }
list = "issues"                         # checked in slice 1
fields = { identifier = "id", title = "title", url = "url", state = "statusType" }
open = ["triage", "backlog", "unstarted", "started"]

# github.toml (used only with the 0.3 switch on; owner, 2 December 2026: "Yes, both")
[actions.similar]
tool = "search_issues"
args = { query = "{title_words} repo:{destination} is:issue is:open", perPage = 10 }
list = "items"
fields = { key = "number", title = "title", url = "html_url", state = "state" }
open = ["open"]
```

- `{title}` is the title as the card shows it (Linear's `query` is plain text); `{title_words}`
  keeps only words of letters, digits and inner hyphens and removes `OR`, `AND`, `NOT`, `word:`
  qualifiers, quotes, brackets and `-` or `+` prefixes, so a dictated title cannot reach another
  repository (R-30). `{destination}` is the picked team key or `owner/name`.
- The registry refuses a `similar` tool that is not read in the preset, and the planner checks the
  account's effective access (`Connector::access`, which includes the user's switches) before each
  search (R-32).
- **A call path that never refreshes.** `RemoteServer::call_tool` goes through `send`, which asks
  `AccountAuth::token()` (refreshing an expired token first) and `renew()` after a `401`
  (`crates/hyperme-providers/src/mcp.rs`). The search instead uses a new
  `RemoteServer::call_tool_cached`: it takes `AccountAuth::cached()` (the in-memory access token
  if `is_fresh()`, else `None`, never touching the store or the token endpoint), returns "skip"
  with no token, sends with that token (opening the MCP session with it too, if none is open), and
  returns "skip" on a `401` without calling `renew()`. So aborting the search at 1.5 s, on ↵ or on
  Esc can never cut a refresh that rotates Linear's refresh token. A fresh token is usually cached:
  the pull job and the last ticket keep it warm; when it is not, the card simply shows no list.
- When the cleaned title has no words left, no search is made and no line is shown (R-33).
- In the app, the card opens first; the search runs as a separate task with a 1.5 s timeout from
  the moment the card opens (R-29). Each search carries the card's id and an edit count; its result
  reaches the card only if both still match and the card is not confirmed or dropped. ↵, Esc or an
  edit (⌘K) aborts the task; an edit starts one new search (R-31). No retry.
- Items whose `state` is not in `open` are dropped; the first three are shown in the server's
  order.
- **Budget.** Spec 27 keeps its release-to-card budget: the search is not on that path. The list
  has 1.5 s after the card opens; past that the card shows "Could not check for similar issues".
  Linear's search latency, measured in slice 1: median 184 ms over 7 searches, 168 to 1,190 ms
  (the first). The median is well under 1 s, so the 1.5 s cut-off stands.
- **What leaves the Mac.** The title, before ↵, to the tracker the ticket goes to (R-25). Nothing
  is written.
- Adding `[actions.similar]` to `github.toml` is gated on the 0.3 switch in code (the planner
  ignores it with the switch off), so 0.2 builds make no search (AC-19).

## Failure modes

| Failure | What the user sees |
| --- | --- |
| Discovery fails (offline, 5xx) | "Could not reach Linear. Try again" on the sheet; nothing stored |
| Metadata fails a check | "Linear's sign-in details look wrong", no browser opened |
| Registration refused | "Linear did not accept HyperMe" with the server's error code only |
| Consent denied or closed | "Sign-in did not finish", as Google's |
| Refresh refused | Account row "Sign in again"; ticket command says "Sign in to Linear again in Settings" |
| No tracker, no default team, unknown or shared team name (Linear) | Linear's own texts ("Pick a default team for tickets in Settings → Connectors → Linear", "No team called …"); GitHub's 0.2 texts in `ticket.rs` stay word for word |
| `save_issue` refused after ↵ | The card shows the server's first 200 characters; no retry |
| Timeout after ↵ | "No answer in 30 s; check Linear before you ask again: it may have been made" |
| Similar-issues search slow, failed or signed out | Card without the list, "Could not check for similar issues"; ↵ works |
| Rate limit (`429`) on a pull | The job backs off as spec 97 slice 10 does; cards are not affected |

## Test plan

- `tests/fake_oauth`: add the two metadata documents, a `register` endpoint, `iss` in the
  redirect, `resource` checks, and switches that make each check of R-4 fail.
- `tests/fake_mcp`: a Linear mode with `save_issue`, `list_issues` (cursor pages), `get_issue`,
  `list_teams`, answer shapes recorded in slice 1 (answers as JSON in the first text item, no
  `structuredContent`), and a counter of writes. The `save_issue` answer was not checked live,
  checked later (no test issue, owner, 3 December 2026): slice 7 records it from its live
  ticket and fixes the fake's shape then.
- Golden files of GitHub's schema, call, card and close offer, written from `master` before any
  change (AC-1, AC-2).
- Unit tests in `registry.rs`, `commands/ticket.rs` and `sync.rs` for each new key, and one per
  default proving the GitHub path.

## Dependencies

- `rmcp` feature `auth` (proposed): `oauth2` and `async-trait`, both MIT or Apache-2.0. Measured in
  slice 1: +403,824 B, no idle memory increase, and `chrono` comes back through `oauth2`, so it
  stays off; slice 2 uses the fallback (see "Library or own code").
- Nothing else new.
