# Linear MCP sign-in: live check (spec 382, slice 1)

- **Date:** 3 December 2026 (discovery, port probes and the `rmcp` measurements on 2 December)
- **Machine:** Apple M1 Pro, 16 GB, macOS 26.6.2
- **Network:** not measured; latencies below include it
- **Tool:** [spikes/linearcheck](../../spikes/linearcheck/README.md), one run, a throwaway Linear
  workspace; the owner approved the consent page
- **Server:** `https://mcp.linear.app/mcp`, `linear 1.0.2`, MCP protocol `2025-06-18`

Yes/no, numbers and key names only. No workspace, team, user or issue data is recorded.

## Sign-in

| Check | Result |
| --- | --- |
| Unsigned `initialize` | `401`, challenge carries `resource_metadata` |
| Discovery through `rmcp` `auth` (RFC 9728, then RFC 8414) | yes, 34 ms (76 ms on 2 December) |
| `resource` equals the server URL | yes |
| `issuer` equals the pinned `https://mcp.linear.app` | yes |
| All endpoints `https://` on the issuer's host | yes |
| PKCE `S256` offered | yes |
| `authorization_response_iss_parameter_supported` | yes |
| `revocation_endpoint` path | `/token` (same URL as the token endpoint) |
| Registration through `rmcp` `register_client` (RFC 7591) | yes, 119 ms |
| Client secret issued | no (public client) |
| Redirect parameters | `code`, `iss`, `state` |
| `state` matches | yes |
| `iss` present and equal to the issuer | yes |
| Registered `http://127.0.0.1/` (no port), redirect on a port the OS picked | accepted at consent and at the token exchange |
| Token exchange on a new port | checked for the no-port registration only (this run) |
| Manual consent-page probes, 2 December (`curl` by hand, not committed; no sign-in, no exchange) | 2 registrations, 7 requests: no port registered, ports 50001 and 61234 served (`200`); port 50001 registered, ports 50001 and 61234 served (`200`); path `/other`, host `evil.example` and `localhost` refused (`400`) |
| A new registration needed per sign-in | no: one registration per Mac can be reused |
| Code exchange | `200`, 305 ms |
| Exchange answer keys | `access_token`, `expires_in`, `refresh_token`, `resource`, `scope`, `token_type` |
| `token_type` | `bearer` |
| `expires_in` | 86,100 s (23 h 55 min) |
| `scope` granted | `read write` |
| Access token is a JWT | no (opaque, 86 characters) |
| `mcp-session-id` header on `initialize` | no |
| Bad token on the MCP server | `401` |

## Refresh and revocation

| Check | Result |
| --- | --- |
| Refresh with `resource` | `200`, 181 ms, same answer keys as the exchange |
| Refresh token rotated | yes |
| New access token differs and works | yes, yes |
| Old refresh token used again after rotation | `200`, no error (the answer's keys were not recorded) |
| Current access token still works after that reuse | yes |
| Revoke the refresh token at `/token` | `200` |
| Revoke the access token at `/token` | `200` |
| Access token 3 s after revocation | `401` |
| Refresh token after revocation | `400 invalid_grant` |

Tokens not revoked in this run: the first access token (superseded by the refresh) and whatever
the reused refresh token's `200` answer issued. They lived only in the process's memory, which has
exited. The spike now revokes every superseded token. To be sure, the authorization
"HyperMe live check" should be revoked in the throwaway workspace's Linear settings.

## Tools

`tools/list`: 76 tools. Every tool carries `readOnlyHint`, `destructiveHint`, `idempotentHint` and
`openWorldHint`.

- Read tools (`readOnlyHint=true`): 39, among them `list_issues`, `get_issue`, `list_teams`,
  `get_team`, `get_user`, `list_users`, `list_projects`, `list_issue_labels`,
  `list_issue_statuses`, `get_issue_status`, `list_comments`, `get_workspace`.
- Write tools (`readOnlyHint=false`): 37, among them `save_issue`, `save_comment`, `save_project`, `save_document`,
  `save_milestone`, `save_status_update`, `save_issue_label`, `create_issue_label`,
  `retire_*`/`restore_*` labels, `delete_comment`, `delete_attachment`, `delete_status_update`,
  `share_issue`, `unshare_issue`, `share_document`, `unshare_document`, `prepare_file_upload`,
  `prepare_attachment_upload`, `create_attachment`, `create_attachment_from_upload`,
  `mark_notification`, `save_home_section`, `save_home_pin`, `delete_home_resource`,
  `save_release`, `save_release_note`, and code review tools (`save_diff_comment`,
  `resolve_diff_thread`, `delete_diff_comment`, `submit_diff_review`, `update_diff`,
  `merge_diff`). `whoami` is marked not read-only.
- `save_issue`: no required parameter in the schema (`team` and `title` are not marked
  required); `destructiveHint=true`; it also takes `patch`, `addLabels`, `removeLabels`,
  `template`, `links`.
- `get_issue`: `id` required; `fields` takes `uuid`, `statusType`, `assigneeId` and more.
- `get_user`: `query` required.
- `list_issues`: no required parameter; `limit` default 50, maximum 250; `orderBy` `createdAt` or
  `updatedAt` (default); `query`, `state`, `team`, `assignee`, `cursor`, `fields`.

## Answer shapes

All tool answers came as the first text item, JSON; `structuredContent` was absent.

| Call | Shape |
| --- | --- |
| `list_teams` | `{ teams: [ { id, key, name, displayName, icon, visibility, parentId, createdAt, updatedAt } ], hasNextPage }` |
| `get_user("me")` | `{ id, name, displayName, email, avatarUrl, isActive, isAdmin, isGuest, status, teams: [ { id, key, name } ], createdAt, updatedAt }` |
| `list_issues` | `{ issues: [ … ], cursor, hasNextPage }`; each issue has `id` (the key, `ABC-1`), `uuid`, `title`, `url`, `status`, `statusType`, `assignee`, `assigneeId`, `team`, `teamId`, `labels`, `priority { name, value }`, `updatedAt` and more |
| `list_issues` with `fields` | only the fields asked: `id`, `uuid`, `title`, `url`, `updatedAt`, `statusType`, `assigneeId` |
| `list_issues` page 2 with `cursor` | accepted |
| `list_issues` with `state = "unstarted"` (a state type) | accepted |
| `get_issue` by key | the `list_issues` item plus `attachments`, `documents`, `stateHistory` |
| `get_issue` by `uuid` | accepted |
| `save_issue` | not checked live, checked later (owner: no test issue, 3 December 2026) |

## Search (`list_issues` with `query`)

| Measure | Result |
| --- | --- |
| Runs | 7, one team, `limit` 10 |
| Median | 184 ms |
| Min to max | 168 to 1,190 ms (the first run) |
| Hits | 10 |

The `OR` test needed the test issue and was not run.

## `rmcp` `auth` feature (2 December)

| Measure | Without | With | Change |
| --- | --- | --- | --- |
| Spike binary, release, stripped | 5,645,920 B | 6,049,744 B | +403,824 B (+7%) |
| Idle resident memory, one sample each | 7,456 KB | 6,048 KB | no increase (noise) |
| Discovery and registration fit HyperMe's own flow | | yes: `AuthorizationManager` resolved and registered without owning the browser, exchange or refresh | |
| New crates | | `oauth2` 5.0.0 and its tree, including `chrono` 0.4.45 (RUSTSEC-2026-0543, unmaintained) | |
| `cargo deny check` | pass | pass | cargo-deny 0.22.1 flags unmaintained crates only when they are direct dependencies |
