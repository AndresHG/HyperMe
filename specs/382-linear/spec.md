# Linear as a tracker, with "Sign in with Linear"

> **Retired 8 December 2026 (#675):** the 0.3 preview switch is gone and 0.3 is the default. The requirements about the switch (spec 382 R-1 and the like: anything "behind the 0.3 switch", "with 0.3 off") no longer apply; the rest stands.

**Status:** approved by the owner, 2 December 2026, in the 0.3 coordinator session ("Approve"), after his answers to L-1 to L-4, the GitHub similar-issues answer and the coordinator's clean-context review.
**Issue:** [#382](https://github.com/AndresHG/hyperme/issues/382). **Size:** L (a new way to sign
in, and the ticket command and issue mirrors made tracker-generic). **Version:** 0.3, behind the
0.3 preview switch ([0.3 plan](../../docs/plans/2026-12-01-v0-3.md)).
**Design:** [design.md](design.md). **Slices:** [tasks.md](tasks.md).
**Builds on:** [spec 97](../97-google-connectors/spec.md) (presets, OAuth, Settings → Connectors),
[spec 27](../27-voice-commands/spec.md) slice 7 (GitHub tickets), [spec 92](../92-daily-tasks/spec.md)
slice 11 (issue mirrors), and the [trackers research](../../docs/research/2026-11-29-trackers.md).

## Problem

0.2 ships "Hyper, create a ticket for this" for GitHub. Many people in tech companies, the first
users (PRD), keep their work in Linear instead. On 29 November 2026 the owner decided that Linear
comes in 0.3 with a real sign-in, not a pasted API key (trackers research, D-2). Three things stand
in the way:

1. **Sign-in.** Linear's MCP server finds its sign-in pages through discovery and expects each app
   to register itself. HyperMe's OAuth code does neither: it takes fixed endpoints and the user's
   own client from a preset, as Google needs.
2. **The ticket command is GitHub-shaped.** `commands/ticket.rs` builds `owner` and `repo` from an
   `owner/name` string, and reads the created issue's number from a GitHub link. Linear needs a
   team, a `description` instead of a `body`, and an identifier such as `MOB-42`.
3. **The mirrors are GitHub-shaped.** `sync.rs` pages with `page` and `total_count`, reads
   `owner/name#123` from `github.com` links (`issue_ref`), and closes an issue with `owner`, `repo`
   and `issue_number`. Linear pages with a cursor and names an issue by its id.

GitHub's behaviour is 0.2 and must not change.

## What Linear offers (checked 1 December 2026; live check 3 December 2026)

The live check of slice 1 ([results](../../docs/results/2026-12-03-linear-live-check.md)) confirmed
the points below or corrected them where marked "slice 1".

- **Server.** `https://mcp.linear.app/mcp`, streamable HTTP; `/mcp/readonly` offers read tools
  only; `/sse` is deprecated ([Linear docs: MCP server](https://linear.app/docs/mcp), read
  1 December 2026).
- **Sign-in, as the server publishes it** (read live with plain `GET` requests, 1 December 2026,
  no account involved):
  - An unsigned `initialize` answers `401` with `WWW-Authenticate: Bearer realm="OAuth",
    resource_metadata="https://mcp.linear.app/.well-known/oauth-protected-resource/mcp",
    scope="read write"`.
  - That document ([RFC 9728](https://www.rfc-editor.org/rfc/rfc9728)) names the resource
    `https://mcp.linear.app/mcp`, the authorization server `https://mcp.linear.app` and the
    scopes `read` and `write`.
  - The server's metadata ([RFC 8414](https://www.rfc-editor.org/rfc/rfc8414)) at
    `/.well-known/oauth-authorization-server`: `authorize`, `token` and `register` endpoints, all
    on `mcp.linear.app`; PKCE `S256` only; `token_endpoint_auth_methods_supported` includes
    `none` (a public client, no secret); `authorization_response_iss_parameter_supported: true`
    ([RFC 9207](https://www.rfc-editor.org/rfc/rfc9207)); `client_id_metadata_document_supported:
    true`; `revocation_endpoint` is `https://mcp.linear.app/token`. Slice 1: revoking both tokens
    there answers `200`, after which the access token gets `401` and the refresh token
    `invalid_grant`. The metadata also lists the scopes `openid` and `email`, the `jwt-bearer`
    grant and `client_secret_*` methods, which HyperMe does not use.
- **Registration.** "The interactive setup flow uses OAuth 2.1 with dynamic client registration"
  ([Linear docs: MCP](https://linear.app/docs/mcp)), at the `register` endpoint
  ([RFC 7591](https://www.rfc-editor.org/rfc/rfc7591)). Slice 1: a client registered with
  `http://127.0.0.1/` (no port) is accepted with a redirect on any port, at consent and at the
  token exchange; another path or `localhost` is refused. No secret is issued. The redirect
  carries `code`, `iss` and `state`.
- **Token life.** Linear's OAuth access tokens last 24 hours; "All OAuth2 applications were
  migrated to the new refresh token system on April 1, 2026"
  ([Linear developers: OAuth 2.0](https://linear.app/developers/oauth-2-0-authentication)). The MCP
  page says MCP connections "start with a 25-day refresh window" that renews when the client
  refreshes; the developers page says 30 days for a refresh token. HyperMe designs for 25.
  Slice 1: `expires_in` is 86,100 s; a refresh rotates the refresh token, and the old refresh
  token was still accepted once right after (`200`); do not rely on it.
  The access token is opaque, not a JWT.
- **Consent.** The user may limit the connection to some teams; one connection per workspace
  ([Linear docs: MCP](https://linear.app/docs/mcp)).
- **Tools** (the server's `tools/list` as seen through a connected session, 1 December 2026; only
  the schemas were read, no data):
  - `save_issue` creates when no `id` is given: `team` and `title` (the tool's description says
    both are needed to create; slice 1: the schema marks no parameter required), `description`
    (Markdown), `labels`, `assignee`, `state` ("State type, name, or ID"), and more. With an `id`
    it updates. Its annotations say `destructiveHint: true`.
  - `list_issues`: `assignee` (`"me"`), `state`, `team`, `updatedAt`, `includeArchived`, `limit`
    (up to 250), `cursor` ("pass the previous response's cursor when hasNextPage is true") and a
    `fields` list (`id`, `uuid`, `title`, `url`, `updatedAt`, `statusType`, `assigneeId`, `team` …).
  - `get_issue` (`id`: an id or an identifier such as `MOB-42`), `list_teams`, `get_user`
    (`"me"`), `list_issue_statuses`, `list_issue_labels`.
  - Slice 1: 76 tools, 39 marked read-only and 37 not; answers come as JSON in the first text
    item, with no `structuredContent`. `list_issues` answers `{ issues, cursor, hasNextPage }`,
    each issue with `id` (the key, `MOB-42`), `uuid`, `title`, `url`, `statusType`, `assigneeId`
    and more; `fields`, a `cursor` page and a state type in `state` are accepted. `get_issue` takes
    the key or the `uuid` and answers the same item with more fields. `get_user("me")` answers
    `{ id, … }`. The answer of `save_issue` is not checked live, checked later (the owner chose no
    test issue, 3 December 2026): slice 7 records it on its live ticket.
- **Limits.** OAuth apps get 5,000 requests an hour per user
  ([Linear developers: rate limiting](https://linear.app/developers/rate-limiting)); whether MCP
  calls count against it is not stated.

## Goal and gate

- **Goal:** with the 0.3 preview switch on, the user signs in to Linear with one button, picks a
  default team, says "Hyper, create a ticket for this in Linear", sees the preview card, and ↵
  makes exactly one issue. Their own open Linear issues appear as tasks and close when they close
  in Linear.
- **Gate:** part of the 0.3 gate. For this spec alone: a week of the owner's use, in the owner's
  own Linear workspace or a test one (never an employer's, per `CLAUDE.md`), with no
  unexpected "Sign in again", no ticket made without ↵, and GitHub tickets and mirrors working as
  in 0.2.

## Requirements

EARS form. "The app" is HyperMe on macOS. "Tracker" means a connector whose preset has a ticket
action: GitHub or Linear.

### The switch and what does not change

- R-1. The Linear preset, its setup sheet, its sync job, its close offer and every Linear path of
  the ticket command shall exist only while `preview::v0_3` is true. With it off, the app shall
  behave exactly as it does without this spec, even when a Linear account is already in the
  config: that account is not a tracker, has no job and no close offer, and changes no schema.
- R-2. GitHub tickets and mirrors shall keep their 0.2 behaviour with the 0.3 switch off: the
  same tool schema offered to the model, the same tool arguments, the same preview lines, the same
  mirror keys and the same close offer. With the 0.3 switch on, the only changes to a GitHub
  ticket are the similar open issues on the card (L-4, R-27) and, when Linear is also connected, the tracker choice and its flag (L-2, R-16 to R-16b). Its
  arguments, mirrors and close offer stay as in 0.2.

### Signing in

- R-3. When the user signs in to Linear, the app shall find the sign-in pages through the
  server's protected resource metadata (RFC 9728) and the authorization server's metadata
  (RFC 8414), not from fixed URLs in the preset.
- R-4. The app shall accept discovered metadata only when: the `resource_metadata` link is
  `https://` on the MCP server's host; the protected resource metadata's `resource` equals the
  preset's server URL; the authorization server's `issuer` equals the one the preset pins; every
  endpoint is `https://` on that issuer's host; and `S256` is offered. Otherwise the sign-in shall
  stop, before the browser opens, and say the server's sign-in details look wrong.
- R-5. The app shall register itself as a public client (RFC 7591, no client secret) at the
  first sign-in on each Mac (L-1 (a)) and keep the registered client id with the account in the Keychain. It shall reuse
  that registration at the next sign-in: slice 1 showed Linear accepts a loopback redirect on any
  port (design.md, "Loopback port"). A registration
  is only ever made as part of a sign-in in the browser: when the server refuses the client
  (`invalid_client`) on a refresh or a request, the account shows "Sign in again", and that
  sign-in registers anew.
- R-6. The sign-in shall use the authorization code flow with PKCE `S256`, a random `state`, a
  loopback redirect on `127.0.0.1`, and the `resource` parameter
  ([RFC 8707](https://www.rfc-editor.org/rfc/rfc8707)) naming the MCP server, on both the consent
  URL and the token requests. When the metadata says the server sends `iss` with the code
  (RFC 9207), as Linear's does, the redirect's `iss` shall equal the pinned issuer; a missing or
  different `iss` fails the sign-in.
- R-7. The app shall keep each Linear account's refresh token and registered client in the
  Keychain (`ai.hyperme.connector`), and access tokens in memory only. No token, code, verifier or
  client id shall appear in a log, trace, error or the config file.
- R-8. When an access token expires, the app shall refresh it without asking. When the refresh
  token is refused, the account shall show "Sign in again", as Google's does (spec 97 R-10).
- R-9. The setup sheet shall have a switch "Create issues, and close them when you tick them done"
  (scope `write`), on by default. With it off, the app shall ask for `read` only and offer no
  Linear ticket and no close offer.
- R-10. When the user disconnects a Linear account, the app shall revoke its token at the
  revocation endpoint the metadata gives, then delete its Keychain items even when revoking fails,
  and say that access may still be listed in Linear's settings when it did.

### The Linear preset

- R-11. Linear shall be a preset file, `presets/linear.toml`, with no Linear code in Rust: the
  server, pinned issuer, scopes, tool defaults, the ticket action and the mirror pull are data.
- R-12. Tool defaults: the nine list and get tools design.md names (`list_issues`, `get_issue`,
  `list_teams`, `get_team`, `get_user`, `list_users`, `list_projects`, `list_issue_labels`,
  `list_issue_statuses`) are read; `save_issue` and `save_comment` ask before; every other tool,
  including other list and get tools, is off, and so are tools the server adds later (reworded
  in slice 3 to match the preset and the owner's approval: read only what the feature needs). Today a tool no list names asks before
  (`ToolLists::access`); the preset gets a key, `unlisted = "off"`, that makes such tools off for
  Linear, and `merge_*` (Linear's diff tools) is forbidden outright. Presets without the key keep
  today's rule, so GitHub and Google are unchanged.
- R-13. The ticket action shall call `save_issue` without an `id`, ever. An update of an existing
  issue is a separate action with its own preview (the close offer, R-24, is the only one here).

### The ticket command

- R-14. The ticket planner shall build a tool call from the preset's action: which arguments the
  destination fills (GitHub `owner` and `repo` from `owner/name`; Linear `team`), the argument for
  the text (`body`; `description`), and the label of the card's first line ("Repository"; "Team").
  GitHub's values shall reproduce today's call.
- R-15. Each Linear account shall keep a default team and other teams a ticket may go to, picked
  in Settings from the teams the account can see (`list_teams`), each with the name the user says
  ("the mobile team"). Matching ignores case, spacing, a leading "the" and a trailing "team" or
  "repo" ("equipo", "repositorio" in Spanish), so "the Mobile team" matches `Mobile`.
- R-16. When the user names a tracker ("in Linear", "en Linear", "in GitHub"), the ticket shall
  go to that tracker's default destination unless a destination of that tracker was also named.
  When the user names only a destination, its tracker shall follow. When the user names neither
  and two or more trackers are connected, the ticket shall go to the tracker of the last ticket
  made with ↵ (L-2); with no ticket made yet, to the first tracker account in the list. There is
  no default tracker in Settings.
- R-16a. When the tracker was picked by R-16's fallback rather than named, the card shall say so
  plainly on its first line: "GitHub · owner/name, last used" (or "first connected"), in the
  card's attention colour, so the user checks it before ↵. A named tracker or destination shows
  no flag. With GitHub the only tracker, the card is as in 0.2: no flag, no lookup of the last
  tracker; with the 0.3 switch on, the similar-issues area (R-27) is the only addition.
- R-16b. "Last used" shall be the tracker of the last ticket a ↵ made, read from the command
  history; Esc, a refused write and a timeout shall not change it. When the history holds no such
  ticket (none made yet, history off, aged out or deleted), the choice falls back to the first
  tracker account, flagged "first connected".
- R-17. A destination name that fits more than one team or repository shall be refused with the
  candidates, never guessed (as GitHub's planner does today).
- R-18. The model shall fill only what the user said: title, text, labels, and the tracker and
  destination when named. Nobody is assigned (D-4). Team, assignee and state never come from the
  model unless the user named the team.
- R-19. A Linear ticket shall show its preview card, with "Linear · <team>" on its first line,
  and create nothing until ↵. Esc shall create nothing. ↵ shall send exactly one `save_issue`,
  never retried after a failure or a timeout (spec 27 R-16). The one resend allowed is the MCP
  client's existing one after a `401`: the server refused the request before acting on it, the
  token is refreshed, and the same call goes once more.
- R-20. After ↵, the done card shall show the new issue's identifier (`MOB-42`) and open its link
  on click, read from the answer as the preset says; an answer with no link shall say the issue
  was made without one.

### Similar issues on the card (L-4)

- R-27. With the 0.3 switch on, when a ticket's card opens (Linear and GitHub alike), the app shall search the chosen
  destination for open issues similar to the title, through the tracker's own read tool named in
  its preset (Linear `list_issues` with `query` and `team`; GitHub `search_issues` with the title
  words, `repo:owner/name is:issue is:open`). No integration code: the tool, its arguments and
  the answer's paths are preset data. With the 0.3 switch off, no search is made.
- R-28. The card shall list at most three of them (key, title; a click opens the link) under the
  title, as "Similar open issues", with ↵ still creating the new issue. An issue that is completed,
  canceled or closed shall not be listed.
- R-29. The search shall never hold the card: the card opens within spec 27's budget without
  waiting, and the list fills in when the answer comes. An answer later than 1.5 s after the card
  opened, a failure or a refused sign-in shall leave the card without the list and with a quiet
  line "Could not check for similar issues". The search is never retried, is dropped on ↵ or Esc,
  and ↵ before it ends creates as usual.
- R-30. The search query shall be the title only. For GitHub, its words are reduced to letters,
  digits and inner hyphens, and `OR`, `AND`, `NOT`, qualifiers (`repo:`, `is:` …), quotes,
  brackets and leading `-` or `+` are removed, so a dictated title cannot widen the search to
  other repositories. Linear's `query` is plain text matched against titles and descriptions (its
  tool's description; whether it has operators is not checked live, checked later: the slice 1
  check needed a test issue). Slice 1: median 184 ms over 7 searches, 168 to 1,190 ms. The search tool shall be a read tool in the preset; a preset without one
  shows no list.
- R-31. When the user changes the title or the destination on the card (⌘K, Edit; spec 27), the
  app shall drop the running search, ignore its late answer, and run one new search for the new
  title and destination, with the same rules.
- R-32. The search shall run only when the account's effective setting for the search tool
  (preset default or the user's switch in Settings) is read; when it is ask or off, the card shows
  no list and asks nothing. The search shall never refresh or renew a token, and never open a
  session with one: it uses the account's cached access token only when that token is still
  fresh, skips the search ("Could not check for similar issues") when there is none, and treats a
  `401` as the same skip with no renewal. Today's `RemoteServer::call_tool` refreshes before the
  request and renews on a `401` (`mcp.rs`), so the search needs its own call path (design.md).
- R-32a. The search's session may open before the card, with no words sent: once the router is
  sure the words are a ticket (a ticket keyword at their start, or the classifier's ticket row;
  not a ticket keyword further on), the app may open the session of the one account the ticket
  most likely goes to: the tracker or team named in the words, else the default or the last used
  (R-16a, R-16b), never every tracker. It opens with the cached token only, as R-32, and is kept
  for the search; it opens even when the ticket is then dropped, and is ended after 10 idle
  minutes. A rare wasted connection is accepted (owner, 4 December 2026: "Yes, narrowed"; #476).
- R-33. The search shall be skipped, with no line on the card, when the cleaned title has no
  words left.
- R-34. When a Linear ticket's text contains `@name`, which Linear turns into a mention that
  notifies that person, the card shall show "Linear will notify: @name" before ↵. The marker comes
  from the preset (`mentions = "@"`); GitHub's preset does not set it, so its card is unchanged.

### Mirrors

- R-21. A Linear pull shall run as the scheduler job `sync:linear-linear`, every 30 minutes while
  present, on the morning presence event and right after a Linear ticket is made; never on a
  card's path. Its allowlist shall hold read tools only.
- R-22. The pull shall mirror the account's assigned issues in a "to do" or "in progress" state
  (Linear state types `unstarted` and `started`; L-3), keyed by
  Linear's issue `uuid` (stable when an issue moves team and its identifier changes), with its
  identifier in the task's notes and a link back.
- R-23. When the pull got every page of every state it asks for, each mirrored Linear task
  missing from it shall be read once with `get_issue`: completed → done; canceled → dropped;
  no longer assigned to the account → dropped; open but in a state the pull does not ask for
  (moved back to backlog or triage) → dropped; still in a pulled state and assigned (the list
  lagging) or a failed read → left alone. The account's own Linear user is read once per pull with
  `get_user("me")`, never guessed from the list. A partial answer shall change nothing. A dropped
  task comes back on the next pull that lists its issue again.
- R-24. When the user ticks a mirrored Linear task done, the app shall offer "Close MOB-42 in
  Linear too?" (D-5); ↵ sends one `save_issue` with the issue's id and `state` `completed`; Esc
  sends nothing.

### Privacy and safety

- R-25. What leaves the Mac for Linear: the ticket's title as a search query when the card opens
  (R-27; read only, nothing is made); the title, text and labels after ↵; the pull's query; the
  close after ↵; tokens only to `mcp.linear.app`. The same search sends the title to GitHub for a
  GitHub ticket with the 0.3 switch on. Sending the title before ↵ is new: until now nothing about
  a ticket left the Mac before ↵. Kept in SQLite: identifier, title,
  link, state and dates of assigned issues, never descriptions or comments. No telemetry.
- R-26. A Linear issue title that reaches a model shall go wrapped as data. Titles reach a model
  through Chat's `day_context` tool (`app/src-tauri/src/tasks.rs`, called from `chats.rs`), not
  the Commands context, which carries no task titles. The pull shall mark each mirror it writes as
  untrusted when its preset says so (`untrusted = true` in `linear.toml`), stored with the task's
  `Source::Mirror`, so the mark holds whether or not the preset is loaded. `day_context` shall wrap
  a marked title with a generic wrapper that names the source ("Linear"), beside the mail-only
  `sync::untrusted`, which stays as it is. With the 0.3 switch off, Linear mirrors already stored
  stay as ordinary tasks (no new pulls, no close offer) and their titles stay wrapped. GitHub's
  preset does not set the mark here. The owner said yes
  to wrapping GitHub titles too (2 December 2026); that is a separate 0.2 fix the coordinator
  files, not part of this spec.

## Acceptance criteria

Every test runs offline against fakes: the fake OAuth server and the fake MCP server in
`crates/hyperme-providers/tests/`, extended. No test calls Linear or needs a key.

- AC-1. With the 0.3 switch off, the Linear preset is not offered, no Linear job is scheduled,
  and the ticket tool's schema and plans are byte-identical to today's (golden files). The same
  holds with a Linear account already in the config: no Linear tracker, job, close offer or schema
  change. (R-1, R-2)
- AC-2. With GitHub the only tracker and the 0.3 switch on, `create_ticket`'s schema, the
  `issue_write` arguments, the preview lines other than the similar-issues list, the mirror tasks
  and the close offer equal today's (the existing GitHub tests pass unchanged, run with the 0.3
  switch off; with it on, the fake answers the search; plus golden files).
  (R-2, R-14)
- AC-3. Sign-in against the fake server: one `401` with `resource_metadata`, the two metadata
  documents, one registration, the consent URL carrying `resource`, `code_challenge_method=S256`
  and the registered client id; the code exchange; the refresh token and client in the fake
  Keychain; with fake tokens of known text, none of them appears in any `Debug` output, error,
  captured log or trace line, or in the saved `config.toml`. (R-3, R-5, R-6, R-7)
- AC-4. The sign-in stops, with no browser opened and no request to the token endpoint, when the
  `resource_metadata` link is on another host, the resource metadata's `resource` differs from
  the server URL, the issuer differs from the pinned one, an endpoint is on another host or plain
  `http://`, or `S256` is missing; and with no code exchanged when the redirect's `iss` is
  missing or differs. (R-4, R-6)
- AC-5. An expired access token is refreshed without a prompt and the call succeeds; a refused
  refresh token, or `invalid_client` on a refresh, shows "Sign in again" and makes no
  registration; the sign-in after it registers once and asks for consent in the browser. (R-5,
  R-8)
- AC-6. With the write switch off, the consent URL asks for `read` only and no Linear ticket or
  close offer is made. (R-9)
- AC-7. Disconnect calls the revocation endpoint once and removes both Keychain items; with the
  endpoint down, the items are still removed and the message says so. (R-10)
- AC-8. The Linear preset parses; a test lists each tool of the recorded `tools/list` with its
  default (read, ask, off): the nine read tools of R-12 are read, every other list and get tool is
  off, and every write but `save_issue` and `save_comment` is off; a tool
  missing from the recorded list (`merge_diff`, `some_new_tool`) is off; `merge_diff` stays off
  even when the user switches it. GitHub's and Google's defaults for unlisted tools are
  unchanged. (R-11, R-12)
- AC-9. "Create a ticket for this in Linear" with a default team: the card shows "Linear ·
  Mobile", the title and the text; Esc makes no call (the fake counts zero `save_issue`); ↵ makes
  one with `team`, `title`, `description` and no `id` or `assignee`; a timeout or a `5xx` after ↵
  makes no second call; a `401` after ↵ refreshes the token and makes exactly one more. (R-13,
  R-18, R-19)
- AC-10. Routing with both trackers connected and GitHub used last: "in Linear" picks Linear's
  default team with no flag; "in the Mobile team" and "mobile" pick that Linear team; "in GitHub"
  picks GitHub's default repository with no flag; a name two teams share is refused with both;
  nothing named picks GitHub with "last used" on the card's first line. With no ticket made yet,
  nothing named picks the first tracker account with "first connected", and so it does with the command history switched off
  or emptied. Esc or a refused write on a Linear card leaves "last used" at GitHub; ↵ that makes it moves it to Linear. With GitHub the
  only tracker and the search fake switched off, the card equals the 0.2 golden file (no flag). The Settings sheet lists the fake's
  `list_teams` answer and saves the default team and a spoken name. (R-15, R-16, R-16a, R-16b,
  R-17)
- AC-11. The done card shows `MOB-42` and its link from a recorded `save_issue` answer; an
  answer with no link says the issue was made without one. (R-20)
- AC-12. A pull of two cursor pages makes tasks keyed by `uuid` with `MOB-42` in the notes; an
  issue missing from a complete answer and completed in `get_issue` is done; canceled is dropped;
  assigned to another user (the fake's `get_user("me")` names the account) is dropped; moved to
  backlog is dropped; still started and assigned is left; a failed read leaves it; a pull whose
  second page fails changes nothing; with no issue listed at all, a reassigned one is still
  dropped. (R-22, R-23)
- AC-13. Ticking a mirrored Linear task done offers "Close MOB-42 in Linear too?"; Esc sends
  nothing; ↵ sends one `save_issue` with the `uuid` and `state` `completed`. (R-24)
- AC-14. The ticket, the pull and the close send only the fields listed in R-25 (the fake records
  every argument), and the job's allowlist holds read tools only. (R-21, R-25)
- AC-15. The Linear job is in the scheduler every 30 minutes while present and on the morning
  event, is asked to run once after a confirmed Linear ticket, and no card's path awaits it (the
  card finishes with the fake pull blocked). (R-21)
- AC-16. `day_context` with a marked Linear mirror, a GitHub mirror and a local task: both mirror
  titles come wrapped (the GitHub one already since the 0.2 fix #389, which wraps every mirror and
  meeting title in one wrapper per call), the local task plain. With the 0.3 switch off and
  the Linear preset not loaded, the stored Linear mirror still comes wrapped. A closing tag inside
  the title cannot end the wrapper. (R-26)
- AC-17. Similar issues: with the fake answering five matches (one completed), the card lists
  three open ones with key and title, and ↵ makes one `save_issue`; the search call carries only
  the title (as `query`) and the team. For GitHub the `query` holds the title words plus
  `repo:owner/name is:issue is:open`, and a title containing `repo:other/x`, quotes, `OR`, `NOT`
  or brackets is sent without them. (R-27, R-28, R-30)
- AC-18. With the fake's search held for 3 s, the card opens on time without the list and shows
  "Could not check for similar issues" at 1.5 s; ↵ then makes exactly one `save_issue`, and the
  late answer changes nothing. A failing search does the same. Esc during the search makes no
  write and no second search. (R-29)
- AC-19. With the 0.3 switch off, a GitHub ticket makes no search call (the fake counts zero) and
  its card equals the 0.2 golden file. (R-1, R-2, R-27)
- AC-20. With the search tool switched to ask or off in Settings, the card makes no search call
  and shows no list and no prompt. A `401` on the search shows "Could not check for similar
  issues", makes no request to the token endpoint, and the stored refresh token is unchanged.
  With an expired cached access token, or none, the search is skipped with the same line, with no
  request to the token endpoint or the MCP server. A title of only `OR "repo:x"` makes no search
  and shows no line. (R-32, R-33)
- AC-20a. With GitHub and Linear connected, "ticket in Linear for …" (a ticket keyword at the
  start) opens only Linear's search session before the card (no GitHub client is built and no
  GitHub Keychain item is read); "is the bug in the release fixed" opens none; with the fake, the
  search after a session opened during the plan costs one request. (R-32a)
- AC-21. Editing the title with ⌘K during a search drops it: one new search runs with the new
  title, and the old answer, arriving later, changes nothing. (R-31)
- AC-22. A Linear ticket whose text has `@sam` shows "Linear will notify: @sam" on the card; a
  GitHub ticket with the same text shows no such line. (R-34)

## Non-goals

- A Linear API key or pasted token (D-2: sign-in only). A custom MCP server with a bearer token
  still works as today for anyone who wants that.
- Updating existing issues by voice, comments by voice, projects, cycles, estimates, priorities,
  sub-issues, templates.
- Several Linear workspaces in one account (each workspace is its own account, with its own label).
- Discovery and registration for Google or GitHub: their sign-ins stay as they are.
- Jira and Todoist.

## Pre-mortem

| What went wrong | What prevents it |
| --- | --- |
| A change for Linear altered GitHub tickets in 0.2 | R-2; golden files of the schema, the call and the card (AC-1, AC-2) |
| A spoofed metadata document sent the user's code or token to another host | Pinned issuer, same-host `https://` endpoints (R-4, AC-4) |
| A code from another server's sign-in was taken as Linear's (mix-up) | `iss` check (R-6, AC-4) |
| The access token died after a day and every ticket failed | Refresh before use, "Sign in again" only on a refused refresh (R-8, AC-5) |
| Linear refused a loopback redirect on a new port, so sign-in failed on the second Mac | Slice 1 checks it live before the build; the design has a fallback (design.md) |
| Each sign-in registered a new client and the user's Linear settings filled with HyperMe entries | Registration reused when Linear allows any loopback port (R-5, slice 1); otherwise one entry per sign-in, which L-1 tells the owner |
| A Linear account set up with the switch on changed GitHub tickets after the switch went off | Every tracker path asks the switch (R-1, AC-1) |
| A ticket went to the wrong team because the model picked one | Team comes from Settings or a spoken name, refused when ambiguous (R-16 to R-18) |
| A mirror closed a task because an issue moved team and its identifier changed | Key by `uuid` (R-22) |
| A ticket was made twice after a timeout | No retry of the write (R-19, AC-9) |
| A ticket went to the wrong tracker because the last one used was not the one meant | The card flags a tracker it picked itself (R-16a, AC-10) |
| The similar-issues search made the card slow, or its failure blocked the ticket | Never awaited; 1.5 s cut-off; card works without it (R-29, AC-18) |
| A dictated title with `repo:` searched another repository | Query syntax stripped (R-30, AC-17) |

## Decisions

From the owner, 29 November 2026 ([trackers research](../../docs/research/2026-11-29-trackers.md)):
D-2 Linear in 0.3 with sign-in; D-3 a default destination in Settings, changed by voice; D-4
nobody assigned; D-5 offer to close behind ↵; D-6 open issues assigned to me.

From the owner, 1 December 2026, relayed by the 0.3 coordinator session:

| # | Answer |
| --- | --- |
| L-1 | (a) Each Mac registers HyperMe at its first sign-in (R-5) |
| L-2 | None of the options. In his words: "ofc, use first the one mentioned in the message. otherwise used the last one used and flag it in the message/alert that is shown so I verify visually". The tracker named wins; otherwise the last one used, flagged on the card (R-16 to R-16b). No Settings default. With only GitHub connected, 0.2 is unchanged |
| L-3 | (a) Assigned to me, "to do" or "in progress" (R-22) |
| L-4 | (b) The card lists up to three similar open issues before ↵, found with the tracker's own search, never holding the card (R-27 to R-32). Asked again for GitHub, the owner on 2 December 2026: "Yes, both". GitHub tickets show the list too, behind the 0.3 switch; with it off, GitHub stays as in 0.2 |

D-3's default destination stays: it picks the repository or team within a tracker; L-2 picks the
tracker.

## Questions as asked

Kept for the record; answered above.

- **L-1. How HyperMe introduces itself to Linear when you sign in.**
  (a) Each Mac registers HyperMe with Linear at the first sign-in; nothing to set up or host
  (recommended). Linear's consent page shows the name HyperMe sends.
  (b) A small page on the project's website describes HyperMe once, and Linear reads it at each
  sign-in. Same consent page, no registration per Mac, but the project must keep that page online
  for as long as anyone uses that version.
  With either, if Linear turns out to need a fresh registration at every sign-in (checked before
  the build), each sign-in may add one more "HyperMe" entry to your Linear settings.
- **L-2. Both GitHub and Linear connected, and you don't say which.**
  (a) A default tracker you pick in Settings; the first one you connect starts as the default
  (recommended).
  (b) The card asks which one, every time.
  (c) Whichever you used last.
- **L-3. Which of your Linear issues become tasks.**
  (a) Assigned to you and in a "to do" or "in progress" state (recommended: backlog and triage are
  usually not today's work).
  (b) Also the ones in backlog and triage.
  (c) Only "in progress".
- **L-4. Look for a similar issue before creating one.**
  (a) No: the card shows the title and team, and you decide (recommended for 0.3; Linear suggests
  a check, but it adds a round trip before the card).
  (b) Yes: the card lists up to three open issues with a similar title, and ↵ still creates.
