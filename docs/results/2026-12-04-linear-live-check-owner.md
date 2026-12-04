# Linear and GitHub read-only live check on the owner's account (spec 382, slice 7)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 16 GB, macOS 26.6.2
- **Network:** not measured; latencies below include it
- **Tool:** [`linear_live_check`](../../crates/hyperme-providers/examples/linear_live_check.rs)
  (`cargo run -p hyperme-providers --example linear_live_check`, `GITHUB=1` for GitHub). One full
  run, then three GitHub-only runs (`GITHUB_ONLY=1`) after a fix to the check itself (below)
- **Accounts:** the owner's own Linear workspace (he approved the consent page) and his GitHub
  account through the `gh` command line's token, held in memory only
- **Switch:** the 0.3 preview switch on, in the check's own config (in memory)

Read only. The owner chose no test issue: nothing was created, changed or closed in Linear or
GitHub. The Linear sign-in asked for the `read` scope only (the write switch off, R-9), and every
call went through an allowlist of the presets' read tools. Yes/no, key names, state type names and
timings only: no team, user, issue or workspace data.

## Keychain isolation

| Check | Result |
| --- | --- |
| The installed app's accounts (read by hand from its `config.toml`) | Google only: no Linear and no GitHub account, so no `linear:*` item of the owner's existed |
| The app's Keychain layout | every entry under `ai.hyperme.connector` lives in one shared item (`HyperMe keys`, `hyperme-platform/src/keychain.rs`). A second process writing it reads, changes and rewrites that whole item, so a test copy with another label could still overwrite the installed app's entries |
| What the check used instead | its own service, `ai.hyperme.livecheck`, one item per account (`linear:livecheck`, `linear:livecheck#client`); the app's service is never read or written |
| macOS Keychain prompt (seen by hand) | none |
| Items left after the run | none (`security find-generic-password -s ai.hyperme.livecheck`: not found) |

## Sign-in (the app's own path)

| Check | Result |
| --- | --- |
| `setup::sign_in_discovered`: discovery, registration, consent, exchange | yes, 16.7 s including the owner's click |
| New client registered | yes |
| Scopes granted | `read` |
| Refresh token and client in the Keychain after sign-in | yes, yes |
| `setup::account_auth` from the Keychain (the path after a restart) | yes |
| `tools/list` on a `read` grant | 39 tools, all `readOnlyHint=true`: Linear hides the write tools (`save_issue` among them) from a read-only grant (76 tools on a `read write` grant in slice 1) |
| Every tool the check and the mirror call is read-only | yes |
| Disconnect (`setup::disconnect_discovered`): revoked at Linear | yes, 1,040 ms |
| Revoking could affect the installed app | no: it has no Linear sign-in, and the check's token belongs to its own registered client |

Linear may still list "HyperMe" among the owner's authorized applications. He can remove it in
Linear's settings.

## `list_teams`

| Check | Result |
| --- | --- |
| Answer keys | `{ teams, hasNextPage }`; each team `{ createdAt, displayName, icon, id, key, name, parentId, updatedAt, visibility }` |
| Input keys | `ancestorTeam`, `createdAt`, `cursor`, `includeArchived`, `limit`, `orderBy`, `parentTeam`, `query`, `updatedAt` |
| Output schema | none |
| Latency, no arguments | 754 ms |
| `cursor` in the answer when `hasNextPage` is false | no (the key is absent) |
| `limit` 1: one team, `cursor` present, `hasNextPage` true | yes, yes, yes |
| Page 2 with that `cursor` | accepted, one team, a different team |
| Settings' team list (`connector_settings::destination_choices`) | ok, 160 ms, the same number of teams as `list_teams` (the count is compared, not the teams), `more` false |

The preset's `cursor = { arg = "cursor", next = "cursor", more = "hasNextPage" }` matches.

## The ticket planner, 0.3 on (no card, nothing sent)

Linear and GitHub accounts both in the check's config, `ticket::plan_with`:

| Named | Last used | Goes to | Flag |
| --- | --- | --- | --- |
| Linear | none | Linear | none |
| GitHub | none | GitHub | none |
| none | Linear | Linear | "last used" |
| none | GitHub | GitHub | "last used" |
| none | none | Linear (first in the list) | "first connected" |
| GitHub | Linear | GitHub | none |

A Linear plan calls `save_issue` with no `id` (R-13): yes. That all rows match R-16 to R-16b is read by hand from the printed rows.

## Similar issues (R-27 to R-30)

Linear: `similar::search` and `RemoteServer::call_tool_cached`, a title copied in memory from an
open issue of one of the owner's teams.

| Check | Result |
| --- | --- |
| Search made, arguments | yes, `{ fields, limit, query, team }` |
| Latency, 5 runs | median 396 ms, 309 to 1,483 ms |
| Answered within the 1.5 s cut-off | 5 of 5 (the slowest by 17 ms) |
| Issues on the card | 2 in the last run (the count is printed per run, not checked against the limit of 3 or the open states) |
| The issue the title came from is listed | yes |

GitHub: the same path, a title from an open issue of the project's own public repository.

| Check | Result |
| --- | --- |
| Search made, `search_issues` with title words, `repo:`, `is:issue is:open` | yes |
| Answer | `structuredContent` present; `{ incomplete_results, items, total_count }` |
| Issues on the card | 3 |
| Latency, 4 runs | 1,914 to 2,161 ms: **over the 1.5 s cut-off every time**, so a real card would show "Could not check for similar issues" for GitHub |

### The `OR` test (R-30)

Two words from the team's issue titles, each in some titles and never both in one title. Counts
from `list_issues` with `query`, across the workspace, `limit` 250:

| Query | Result, compared |
| --- | --- |
| `A OR B` | fewer than `A` alone; exactly as many as `A B` |
| `A or B` | the same as `A OR B` |

`OR` is not an operator in Linear's `query`: it does not widen the search to the union of two
words, and it acts like the plain two-word query. A two-word query also found issues that hold only
one of the words, so the matching is loose: not every word is required. R-30's reading holds: for
Linear, the title can go as plain text, and a dictated "OR" cannot reach beyond the team named in
`team`.

## The mirror (read only)

`sync::pull_issues` with the preset's pull, into a store that keeps nothing:

| Check | Result |
| --- | --- |
| Pull | ok, 469 ms, assigned open issues found, every one mapped, none skipped (pages per state not measured) |
| `get_user("me")` has an `id` | yes |
| `statusType` values in the pull | `started`, `unstarted` |
| Every `assigneeId` equals `get_user("me").id` | yes |
| `list_issues` with `state` `completed`, `canceled`, `backlog` | accepted, answers `statusType` with that same value |
| `list_issues` with `state` `triage` | accepted, no issue listed (its value not seen) |
| `get_issue` with the check fields, assigned issue | `{ assigneeId, id, statusType, uuid }` |
| `get_issue` with the check fields, unassigned issue | `assigneeId` present and `null` (in `list_issues` too) |

So R-23's lookup sees an unassigned issue as `assigneeId: null`, not as a missing key, and the
close value `completed` is a real state type name. Whether `save_issue` takes `state = "completed"`
was not checked (no write).

### GitHub mirror

| Check | Result |
| --- | --- |
| `search_issues` answer | `{ incomplete_results, items, total_count }` |
| Item keys | `assignee`, `assignees`, `author_association`, `body`, `comments`, `created_at`, `field_values`, `html_url`, `locked`, `milestone`, `number`, `reactions`, `repository_url`, `state`, `title`, `updated_at`, `user` |
| Item has `id` | **no** |
| `sync::pull_issues` | ok, issues 0, mirrors written 0, skipped 1 (each of the account's assigned issues) |

The GitHub preset keys mirrors by `id` (`fields = { id = "id", … }`), which GitHub's
`search_issues` no longer sends. Every assigned issue is skipped, so **GitHub mirrors mirror
nothing**. A skipped item also marks the answer incomplete, so no mirrored task is closed either
(from reading `sync.rs`, not observed).
This is a 0.2 regression from a change on GitHub's server (the preset says its shape was checked on
29 November 2026). Seen with the `gh` token, not the app's device-flow token. The answer's shape
should not depend on the token, but this is unverified. Not fixed here.

## Known limit of the check

The check's Keychain store calls the `security` tool with the value on its command line (`-w`), as
`google_live_check` does. So the refresh token and the client entry are briefly visible to
`ps` on this Mac while that command runs. The app itself uses the Keychain API, not this tool.

## Not checked (no test issue)

- **`save_issue`'s answer shape stays unconfirmed:** the preset's
  `created = { url = "url", identifier = "id" }` and the fake server in tests are left as they are.
  No issue was created, and on a `read` grant Linear does not even list `save_issue`, so its schema
  was not seen either.
- A ticket made with ↵, the done card, the close offer and `save_issue` with `state = "completed"`.
- R-23's `get_issue` path inside the pull (the check's store held no earlier mirrors).

## A mistake in the check itself, fixed

The first run's planner rows and its GitHub similar search sent no `tracker` argument. So "in
GitHub" fell back to the first tracker (Linear), and Linear's search arguments went to GitHub's
server, which refused them. The check now passes `tracker` as the model would, and the rows and
GitHub numbers above come from the corrected runs.
