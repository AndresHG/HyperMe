# Mail recheck: why archived mail leaves 20 at a time, and what to do instead

Research for [#749](https://github.com/AndresHG/hyperme/issues/749), a thread of 0.3.1. No product
code. The coordinator decides from it; the fix is a later thread.

The owner's words on the issue (9 December 2026): "No lo sé. Este es un tema que no termino de
entender. Me gustaría que hicieras una investigación o comprobaras. Para mí no tiene sentido que
vayamos hilo a hilo comprobando. Considera tú cómo habría que hacer esto y decide."

## Verdict in short

- **He is right: reading thread by thread is not needed in his case.** After he emptied his
  inbox, the inbox search came back complete and empty. That alone proves that none of the 81
  threads is still in the inbox. HyperMe then read each thread anyway, 20 per sync. The read only
  decides whether a to-do closes as **done** (archived) or **dropped** (deleted, decision MT-12).
  A second ids-only search of the trash answers that question for all of them at once.
- **The 20 protects a real limit, but the wrong one.** Google's Gmail MCP server allows 5,000
  requests per day per Google Cloud project, and each user brings their own project (G-1). A
  search costs 10 requests and a thread read costs 1. So 20 reads cost 20 requests, and the two
  searches every sync already cost 20. Reads are the cheap part.
- **Recommendation:** when the inbox list is complete, close every missing to-do from the list
  in the same sync: done, or dropped if a trash search lists it. Read threads one by one only
  when the list is not complete (more than 250 inbox threads in the window, or threads held back
  for approval), with a higher cap of 50. Add one safety net: a to-do the sync closed comes back
  if a later inbox pull lists its thread again. After archiving 100 mails, all 100 to-dos leave at
  the next sync, with 30 requests instead of about 200 spread over two and a half hours.

## 1. How it works today

Source: `crates/hyperme-core/src/sync.rs` (`pull_mail`, the `'recheck` block, `MAIL_RECHECKS`,
`MAIL_RECHECK_PAGES`, `read_missing`) and `crates/hyperme-core/presets/google.toml` (the Gmail
`[[pull]]`), at f894aee.

Every 30 minutes, per Google account, the mail sync does this:

1. **The inbox pull.** One `search_threads` call:
   `in:inbox newer_than:7d -category:promotions -category:social -category:updates -category:forums`,
   one page of up to 50 threads (`pageSize = 50`, #694 AC-6). Each thread waiting for an answer
   gets a Reply to-do.
2. **Who is missing.** It collects every open Reply to-do whose thread that pull did not return,
   and every cached row still "waiting for you" that it did not return (#651 AC-1). A thread can
   be missing for two reasons: it left the inbox (archived or deleted), or it is still in the
   inbox but outside the pull (another tab, or older than the 50 newest).
3. **The recheck search.** One more `search_threads` over every inbox tab, back to the oldest
   missing to-do plus 7 days: `in:inbox newer_than:{days}d`, `view = THREAD_VIEW_IDS_ONLY`,
   following `nextPageToken` up to 5 pages of 50 (`MAIL_RECHECK_PAGES`). A missing thread that
   this search lists is still in the inbox and keeps its to-do, with no read.
4. **Reads.** Every missing thread the recheck search did not list is read with `get_thread`,
   at most 20 per sync (`MAIL_RECHECKS`), rotating so none waits for good. The read decides
   (`read_missing`):
   - any message still labelled `INBOX`: it stays waiting, with its real subject;
   - every message in `TRASH`, or not found: the to-do is **dropped**;
   - otherwise (archived): the to-do is **done**;
   - an answer it cannot read: left for a later sync.
5. **The log line.** One `mail recheck` line in `warnings.log` with counts only (#694 AC-4):
   `looked`, `listed`, `read`, `removed`, `failed`, `read_error`, `left`, `gave_up`.

### Why every missing thread is read, even when the list is complete

The history explains it:

- **#608** (6 December 2026) added the read: it was the only way to fix a to-do's title and
  to tell archived from deleted.
- **#651** (8 December 2026, the owner's button "Yes, within 30 minutes") added the ids-only
  inbox search. It assumed the read would be rare: "one thread read per to-do absent from that
  answer, which is a thread just archived or deleted, usually 0 to 2". The cap of 20 "guards
  against a mass archive; the rest wait for the next check" (AC-3).
- **Spec 381 R-3a** writes this down. It says that an empty inbox (inbox zero) still reads its
  to-dos.
- **#694 / PR 699** made an incomplete list read instead of stop silently.
- **PR 739** gave the sync job `get_thread` again. A job row saved before #608 had lost the tool,
  and the fake caller never applied the job's tool allowlist.

So the read never served as proof that a thread left the inbox. Once the list is complete, the
search proves that. The read serves only to choose done or dropped, and nobody revisited that
once mass archives showed up. In the owner's run (17:34 on 9 December, `looked=81 read=20
removed=19 left=62`), 61 threads that the complete, empty list had already cleared waited for
reads.

### When the list is "not whole"

The recheck list is treated as incomplete, and only then are unlisted threads unproven, when:

- a fifth page still has a `nextPageToken`, so more than 250 inbox threads fall in the window;
- the answer holds threads back for approval (`omittedContent`, spec 166);
- the answer has another shape, or the search fails (for example, a server that refuses
  `THREAD_VIEW_IDS_ONLY`).

An answer with no thread list and nothing held back is an empty inbox. Google documents this:
"An empty JSON object `{}` represents zero matching items, not an error" ([search_threads][st]).

### What the 20 protects, and whether that limit is real

The preset says `daily_units = 5000` and `units = { search_threads = 10, get_thread = 1, ... }`,
with the comment "Reported numbers ... these stay unverified". **Google's quota page confirms
them now** ([Gmail quota][quota], read 9 December 2026), under "Gmail MCP server quotas":

- "Per day per project (Standard Tier) | 5,000 requests". The day resets at midnight Pacific
  Time. The banner at the top says "per day, per project, per product". The calendar server has
  its own 5,000.
- "list_drafts and search_threads each count as 10 requests per call toward this daily limit,
  and all other listed tools count as 1 request per call." So `get_thread` costs 1.
- Per minute: "1,200,000 query cost units" per project, and "15,000 query cost units" per user
  per project. The page does not say how one MCP call maps to query cost units (unverified). If
  it maps like the REST API, a minimal `threads.get` is 40 units and a full one 120, so 100
  full reads in one minute would be 12,000 units.
- A higher limit needs "the internal-use exception for eligible internal projects or enrolling
  in the Scaled Tier". From 1 April 2027 the Scaled Tier is charged from the first request.

The project is the user's own: "G-1: the user's own Google Cloud client"
(`presets/google.toml`, `[setup]`). The limit is real, and each user has their own.

What one sync costs today, in requests:

| Part | Requests |
| --- | --- |
| Inbox pull (1 search) | 10 |
| Recheck search, 1 to 5 pages | 10 to 50 |
| Reads, up to 20 | 0 to 20 |
| **One sync** | **20 to 80** |
| **48 syncs a day** | **960 to 3,840** |

Summaries and drafts add a search (10) and reads (1 each) on demand. So the searches are what
eat the quota, not the reads. The worst sync allowed today (80 requests, every sync) would use
77% of the day.

## 2. What Gmail offers instead

All pages were read on 9 December 2026.

### Through the Gmail MCP server, as HyperMe calls it today

From the [configure guide][cfg] (tool reference) and the tool pages:

- **Tools.** There are 30 tools on `/mcp/v1`: `search_threads`, `get_thread`, `get_message`,
  `list_labels`, `list_drafts`, `get_draft`, `list_filters`, plus label, trash, spam, draft and
  send tools ([cfg]). No tool takes several ids at once. No tool lists by label id. No tool reads
  changes since a point (`historyId`). The message schema carries `historyId`, but no tool takes
  it.
- **`search_threads`** ([st]). Its inputs are `query` (Gmail search syntax, including `in:`,
  `label:`, `category:`, `newer_than:`, `OR`, `-` and parentheses), `pageSize` ("Default 20",
  "The maximum allowed value is 50"), `pageToken`, `includeTrash` (default false) and `view`.
  `THREAD_VIEW_IDS_ONLY` returns only ids and is "Useful when collecting thread IDs for batch
  operations". The output has `threads`, `nextPageToken` ("Present only if there are more
  results"), `resultCountEstimate` ("should be treated as a lower bound") and `omittedContent`.
  There is no `labelIds` argument, and "Label IDs such as `Label_123` match nothing".
- **`get_thread`** ([gt]). One `threadId`, and `messageFormat` = `MINIMAL`, `FULL_CONTENT`,
  `METADATA_ONLY` or `PLAIN_TEXT` (the default). Each message has `labelIds`, and drafts are left
  out. The recheck reads with the thread reader's `PLAIN_TEXT`, so it fetches bodies it never
  uses.
- **`list_labels`** ([ll]). No inputs. Each label has `threadsTotal`, `messagesTotal` and the
  unread counts. Whether `INBOX` is among them, with its counts, is not stated (unverified).
- **Quota**: section 1 above.

### Through the Gmail REST API: not reachable

- `users.threads.list` takes `labelIds[]` and `maxResults` ("defaults to 100. The maximum
  allowed value for this field is 500") and costs 10 units ([tl], [quota]).
- `users.history.list` gives label changes since a `startHistoryId` (`labelRemoved` and others)
  for 2 units. A history id "is typically valid for at least a week, but in some rare
  circumstances may be valid for only a few hours", and an expired one returns 404 and needs a
  full sync ([hl], [sync]).
- Batch: "limited to 100 calls in a single batch request", and "A set of n requests batched
  together counts toward your usage limit as n requests" ([batch]).

All of these are REST endpoints. HyperMe reaches Google only through its MCP servers, with no
integration code per service (CLAUDE.md, "Connectors go through MCP"). Using them would mean a
Gmail REST client in HyperMe, which has been decided against. They are listed for completeness,
not as options.

## 3. The options

The case for each option: 100 mails with open Reply to-dos, all archived at once, inbox now
empty. "Requests" are against the 5,000 a day.

**Costly failure:** a mail the user still needs disappears from "waiting for you" or Today. A
to-do that leaves late is a nuisance. A to-do that leaves wrongly is the real damage, and today
it does not come back on its own: `upsert_mirror` never reopens a closed task, and only a newer
message reopens it (#621, `reopen_arrived`).

### a. Trust a complete inbox list (no per-thread read)

When the recheck list is whole, every missing thread it does not list has left the inbox.
Close all of them in that sync. To keep MT-12 (archived = done, deleted = dropped), run one more
ids-only search, `in:trash newer_than:{days}d` with `includeTrash = true`: threads it lists are
dropped and the rest are done. If the trash search is not whole or fails, close the rest as done.
A deleted mail shown as done instead of dropped harms nothing. When the list is not whole, keep
today's reads.

- **What the user sees:** all 100 to-dos leave at the next sync, within 30 minutes, as R-3a
  promises.
- **Calls:** 10 (pull) + 10 (recheck, 1 page) + 10 (trash, 1 page) = 30 requests, in one sync.
  On a normal sync with nothing missing, there is no extra call (the recheck only runs when
  something is missing). When something is missing, it costs 10 more than today, but no reads.
- **What could go wrong:**
  1. Gmail search lags behind a label change. An archive that lags keeps a thread listed a
     little longer, which is safe. The unsafe case is a thread the search drops while it is
     still in the inbox. No documentation says this happens or does not (unverified).
  2. The `newer_than:{days}d` window. Gmail matches messages and returns their threads, so a
     thread whose only `INBOX` message is older than the window would not be listed. The window
     already reaches 7 days before the oldest to-do was made, so this needs a mail archived
     message by message. That is rare but possible (unverified how Gmail matches this exactly).
  3. Held-back threads. Already handled: anything held back makes the list not whole.
  Safety net for 1 and 2: a Reply to-do that **the sync** closed comes back when a later inbox
  pull lists its thread as waiting again. A wrong close then heals within one sync instead of
  staying wrong. To-dos the user closed keep #697's rule and come back only on a new message.
- **Size:** M. It changes the mail sync, spec 381 R-3a and the tests, and the safety net needs to
  know who closed a to-do (sync or user).
- **Data flow:** less than today. No thread is read, so no bodies come back. One more ids-only
  search goes to the same server with the same tool. Nothing new leaves the Mac.

### b. One search per batch of missing threads

This would be a search such as "these 50 thread ids". The Gmail MCP server has no batch tool
([cfg]). Gmail's documented search operators list nothing that matches a thread id ([st]).
`rfc822msgid:` matches a Message-ID header, which HyperMe does not keep, and it would be one id
per term. **Not reachable** with the tools as they are. If such an operator exists undocumented,
that would need a live check, and the answer to (a) makes it unnecessary.

### c. A higher cap, or no cap, on reads

- **What the user sees:** with a cap of 100, all 100 leave at the next sync. With no cap, a
  mass archive of 500 reads 500 threads in one sync.
- **Calls:** 10 + 10 + 100 = 120 requests for the 100 case. 500 reads is 520 requests, 10% of
  the day, in about a minute. Against the per-user limit of 15,000 query cost units a minute,
  100 full reads might come close to it, if MCP calls cost what REST calls do (unverified).
  Reading with `METADATA_ONLY` instead of `PLAIN_TEXT` would cut that by about three times on
  REST ([quota]: full content "consumes three times as many quota units").
- **What could go wrong:** nothing new for the costly failure, since reads are exact. The risk is
  quota: a backlog of big reads every sync can approach the daily limit, and the limit is shared
  with summaries, drafts and the calendar's own server (it has its own 5,000).
- **Size:** S (a constant and the read format).
- **Data flow:** unchanged, more of the same calls. With `METADATA_ONLY`, less (no bodies).

### d. Keep the cap, show "checking N more", or hide unconfirmed to-dos

- **What the user sees:** the same slow fall of 20 per sync (about two and a half hours for 100),
  with a line "checking 80 more". Hiding unconfirmed to-dos at once would make them disappear
  before anything has proven they left the inbox.
- **Calls:** the same as today.
- **What could go wrong:** hiding is the costly failure itself. When the list is not whole, a
  hidden thread may still be in the inbox, and it is gone from the screen until a read clears it.
  Marking without hiding is safe, but it only explains the slowness.
- **Size:** S to M (a count from core to Home and the card, design pass).
- **Data flow:** unchanged.

### e. Better options found

- **History-based sync** (`history.list`): the right tool on REST (2 units, only what changed),
  but not offered by the MCP server. **Not reachable** without REST code.
- **`list_labels` for the inbox count:** one request. `INBOX.threadsTotal == 0` would prove an
  empty inbox without paging. This is only useful if Google returns `INBOX` with counts, which is
  unverified, and (a) already gets the same proof from the recheck's first page, which is `{}`.
  Not needed.
- **The whole inbox, no window** (`in:inbox` with no `newer_than`): this removes risk a.2. It
  costs 10 a page, so it is cheap for a tidy inbox (one page, the same 10 as today) and up to 50
  for 250 threads. Past 250 the list is not whole and the windowed path takes over. Worth it as
  part of (a) if the live check of the window behaviour (L-4) is not done.

### Summary

| Option | 100 archived: leave after | Requests | Wrong-close risk | Size |
| --- | --- | --- | --- | --- |
| Today | ~2.5 h, 20 per sync | ~200 over 5 syncs | none (reads) | – |
| a. Trust a whole list + trash search + net | next sync | 30 | low, and healed by the net | M |
| b. Search by ids | – | – | – | not reachable |
| c. Cap 100 | next sync | 120 | none (reads) | S |
| d. Show "checking N" | ~2.5 h | ~200 | none (mark) / high (hide) | S–M |
| e. History | – | – | – | not reachable |

## 4. Recommendation

**Build (a), with the safety net, and the cheap part of (c) for the case (a) cannot cover.**

1. A complete inbox list is proof. Its missing threads close in the same sync, with no read:
   dropped if one ids-only trash search lists them, otherwise done. This is the owner's
   intuition, and it is what the list was already able to tell.
2. Reads stay only for a list that is not complete. There, raise `MAIL_RECHECKS` from 20 to 50
   and read with `METADATA_ONLY` (it must still give `labelIds`, subject, sender and date: live
   check L-5; until confirmed, keep `PLAIN_TEXT`). The worst sync is then
   10 + 50 + 10 + 50 = 120 requests. That only happens while a backlog lasts, on an inbox of more
   than 250 threads in the window.
3. The net: a Reply to-do closed by the sync reopens when a later inbox pull lists its thread as
   waiting again. This turns any search mistake from "gone for good" into "gone for one sync".
4. Not now: a "checking N more" line. With (1), the common case clears in one sync, and the
   not-complete case is rare. If the coordinator still wants it, it is a separate S on top.

Why not just (c)? It solves the speed for 100 but keeps thread-by-thread reading, which the owner
questioned. It spends 4 times the requests, and it still has a cap that a bigger archive hits.
(a) makes the cost flat, at 30 requests, whatever the number archived.

**Owner's word needed (cards for the queue, default and veto):**
- the net reopens a to-do the sync closed when its thread is back in the inbox (default: yes);
- a deleted mail whose trash search was incomplete closes as done instead of dropped
  (default: yes).

Spec 381 R-3a must be rewritten. It now says inbox zero "reads its to-dos" and gives the cap of
20.

### Acceptance criteria for the fix thread

All automatic, in `crates/hyperme-core/tests/mail.rs` with the shared `FakeGmail` (synthetic
threads, `example.test` addresses). The fake must keep applying the sync job's tool allowlist, as
`McpCaller` does (PR 739).

- **AC-1** Inbox zero clears in one sync: 100 open Reply to-dos, an inbox search answering `{}`.
  After one `pull_mail`, all 100 are closed and none is waiting. *Test:* the fake records zero
  `get_thread` calls and exactly three `search_threads` calls (pull, recheck, trash).
- **AC-2** A whole list with some threads still listed: of 30 missing, 10 are on page 2 of the
  recheck. Those 10 stay open with no read, and the other 20 close. *Test:* calls counted;
  states asserted per thread.
- **AC-3** Done or dropped: of the closed threads, those the ids-only `in:trash` search lists
  (`includeTrash = true`) are dropped and the rest are done. If the trash search fails, is held
  back or has more pages than the cap, all close as done and none is read. *Test:* three cases.
- **AC-4** A list that is not whole still never closes an unproven thread. With more than 5
  pages, held-back threads, another shape or a failed search, unlisted threads are read, at most
  `MAIL_RECHECKS` (50) per sync, rotating, and the read decides as today. *Test:* the existing
  #694 tests with the new cap, plus one with 120 unlisted threads cleared over 3 syncs.
- **AC-5** The net: a to-do the sync closed reopens when a later inbox pull lists its thread as
  waiting. A to-do the user closed does not reopen without a newer message (#697 unchanged).
  *Test:* two pulls, both cases.
- **AC-6** Quota: on a sync with nothing missing, there is no extra call beyond today's. The
  worst sync makes at most 10 + 5×10 + 10 + 50 = 120 requests by the preset's units. *Test:* sum
  of the fake's calls weighted by `units` from the preset.
- **AC-7** Regression of 0.3.0 (PR 739): the fake runs with the allowlist `sync::sync_jobs`
  builds, and with a stored job row saved before this change. Any tool the fix adds to the pull
  (none expected: the trash search is `search_threads`) is in the rebuilt allowlist, and a
  refused call is counted as failed in the `mail recheck` line, never silent. *Test:* the
  existing `an_archived_todo_closes_under_a_job_saved_before_the_recheck` pattern, run on the
  trash search path.
- **AC-8** The `mail recheck` line keeps counts only, with one new count for the trash search
  (for example `trashed=`), and no id, subject, sender or snippet. *Test:* the marker-word test
  of #694 AC-4, extended.
- **AC-9** No mail body is fetched by the recheck once L-5 confirms `METADATA_ONLY`. *Test:* the
  fake asserts the `messageFormat` sent on recheck reads.

## 5. What a live read-only check would settle

These cannot be checked without a call on a real account. One sitting would answer all of them.
Everything is read-only, uses a test account or the owner's with his yes, and runs no write tool.

- **L-0** (no Gmail call) The full `mail recheck` lines from the owner's 9 December syncs in
  `warnings.log`: confirm `listed=0` and `gave_up="no"`, meaning the recheck list was whole and
  empty. The quoted lines in #749 leave those two fields out. The lines hold counts only.
- **L-1** On an empty or small inbox, `search_threads` with `in:inbox newer_than:Nd`,
  `THREAD_VIEW_IDS_ONLY` and `pageSize = 50` answers `{}`, or a list without `nextPageToken`. PR
  699 left `pageSize = 50` and the ids-only view unchecked live.
- **L-2** `in:trash newer_than:Nd` with `includeTrash = true` and the ids-only view lists a thread
  just deleted, and does not list one just archived.
- **L-3** Archive a thread, then search `in:inbox` at once: is it still listed (safe lag), and
  is any inbox thread ever missing (unsafe)?
- **L-4** A thread whose only `INBOX` message is older than the window, with newer messages
  archived: is it listed by `in:inbox newer_than:Nd`?
- **L-5** `get_thread` with `messageFormat = METADATA_ONLY`, and `MINIMAL`: do messages carry
  `labelIds`, subject, sender and date?
- **L-6** In the Cloud console's quota page for the user's project (no call): the Gmail MCP daily
  count matches 10 per search and 1 per read.

Optional, only if (e)'s inbox count were wanted: does `list_labels` return `INBOX` with
`threadsTotal`?

## 6. Out of scope, noticed

- On 9 December the sync due at 18:04 ran at 18:34, 60 minutes after 17:34, after the installed
  copy was reopened at about 17:38 (#749 comments). A sync gap after relaunch breaks "within
  30 minutes" whatever the recheck does. It belongs to the scheduler, so it is a separate issue.
- The recheck reads with the thread reader's `PLAIN_TEXT` format, which fetches bodies only to
  throw them away (point 2 above).

## Sources

All read on 9 December 2026.

- [quota]: Gmail API usage limits, including "Gmail MCP server quotas":
  https://developers.google.com/workspace/gmail/api/reference/quota
- [cfg]: Configure the Gmail MCP server, tool reference:
  https://developers.google.com/workspace/gmail/api/guides/configure-mcp-server
- [st]: `search_threads`:
  https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads
- [gt]: `get_thread`:
  https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/get_thread
- [ll]: `list_labels`:
  https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/list_labels
- [tl]: REST `users.threads.list`:
  https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.threads/list
- [hl]: REST `users.history.list`:
  https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.history/list
- [sync]: Synchronizing clients with Gmail:
  https://developers.google.com/workspace/gmail/api/guides/sync
- [batch]: Batching requests: https://developers.google.com/workspace/gmail/api/guides/batch
- The tools index (`.../reference/mcp/tools_list`) answered 404. The tool names come from the
  configure guide.
- Repository: issues #608, #651, #694, #749; PRs 661, 699, 739; spec 381 R-3a;
  `docs/results/2026-11-27-google-live-check.md`.

[quota]: https://developers.google.com/workspace/gmail/api/reference/quota
[cfg]: https://developers.google.com/workspace/gmail/api/guides/configure-mcp-server
[st]: https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads
[gt]: https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/get_thread
[ll]: https://developers.google.com/workspace/gmail/api/reference/mcp/tools_list/list_labels
[tl]: https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.threads/list
[hl]: https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.history/list
[sync]: https://developers.google.com/workspace/gmail/api/guides/sync
[batch]: https://developers.google.com/workspace/gmail/api/guides/batch
