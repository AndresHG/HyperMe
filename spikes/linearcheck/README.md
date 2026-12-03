# linearcheck

Throwaway live check of Linear's MCP sign-in for HyperMe ([spec 382](../../specs/382-linear/spec.md),
slice 1). Not production code; nothing in the app depends on it.

In one run it does:

1. An unsigned `initialize`, to read the `401` challenge.
2. Discovery (RFC 9728, RFC 8414) and one dynamic client registration (RFC 7591) through `rmcp`'s
   `auth` feature, registering `http://127.0.0.1/` with no port. Then HyperMe's own checks (R-4).
3. The consent page in the browser, with the redirect on a port the OS picks, PKCE `S256`, `state`
   and `resource`; reads `iss` from the redirect.
4. The code exchange, `tools/list`, `list_teams`, `get_user("me")`, `list_issues` (paging, `fields`,
   state type, `query` search timed seven times), and `get_issue` by identifier and by `uuid` on an
   issue the workspace already has. Read tools only: no write tool is called (the owner chose no
   test issue, 3 December 2026).
5. One refresh (is the refresh token rotated? is the old one still accepted?), then revocation of
   both tokens at the published endpoint, and checks that both are dead.

It prints yes/no, numbers, key names, tool schemas without descriptions, and the shape of each
answer with every value replaced by its type. Tokens, the code, the verifier and the client id
stay in memory and are never printed or written.

`spikes/linearcheck` has its own workspace: it is outside CI and the `cargo deny` checks.

Use a throwaway Linear workspace, never a real or an employer's one. From this folder:

```bash
cargo run --release
```

`cargo run --release -- --discover-only` stops after step 2: no registration, no browser.

Results: [docs/results/2026-12-03-linear-live-check.md](../../docs/results/2026-12-03-linear-live-check.md).
