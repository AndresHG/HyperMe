# Mail, calendar and connectors

## What it is

The accounts HyperMe connects to and what it does with them: Google (Calendar and Gmail), GitHub
and Linear as trackers, and any MCP server the user adds. Mail waiting for you with Reply and
Draft, summaries of one thread in Chat, draft-only replies, the Calendar section of Home and
calendar events by voice, and the approvals a connector server asks for. All of it goes through
one MCP client (`rmcp`); there is no integration code per service. Mail is 0.3, on for everyone
since PR 696 merged on 8 December 2026 ([#675](https://github.com/AndresHG/hyperme/issues/675), closed): the
`[preview] v0_3` switch is retired, and a stale `[preview]` line is read and ignored.

Not here: the panel a Draft opens in ([hyper-panel-look.md](hyper-panel-look.md)), task mirrors
from trackers ([tasks-home.md](tasks-home.md)), and deep reply drafts
([deep-runs-agents.md](deep-runs-agents.md)).

**0.3.0 is published** (9 December 2026, 17:17 CET; tag v0.3.0 on 1ad7d11; checklist
[#716](https://github.com/AndresHG/hyperme/issues/716)). How it got there:

1. 8 December 2026: PR 696 (#675), PR 727 and PR 728 (version and changelog) merged; a first
   build from cd8e14c.
2. 8 to 9 December 2026, the sitting on that build: most steps passed. Step 8b showed Today
   hiding open undated to-dos from earlier days; his button answer **"Fix in 0.3.0 overnight"**
   led to #737, PR 738 (3e8ad26). Step 9 failed: archived mail stayed, because `scheduler::seed`
   kept a saved job's old tool list without `get_thread`; his answer **"Yes, same build if
   small"** led to PR 739 (fab1f1d). PR 746 put both fixes in the changelog; the final build is
   from 1ad7d11.
3. 9 December 2026, 16:45 to 17:15, the re-check on 1ad7d11, with the owner at the Mac. All
   nine steps passed: test copy; install; AirPods at launch (#486); older to-dos back in Today
   (46 mail to-dos: 11 from 27 to 28 November, 14 from 5 to 8 December, 21 from that day); card
   against Today; AirPods back from the case (#486); a command; archived mail leaving (he emptied
   his inbox, and the 17:04 sync read 20 and removed 20, with no read error); and the Linear
   ticket, after he signed in to Linear.
4. His word on the gate, given in the General Coordinator session: "Ok, lo tenemos entonces todo
   ya. Cuáles son los siguientes pasos? Vamos a publicar ya la tres." Confirmed in the 0.3
   coordinator session: "Sí, publica ya". The tested files were published without a rebuild.
   The downloaded assets match `SHA256SUMS`, and the update endpoint serves 0.3.0's
   `latest.json`.
5. Update path, checked live: a test copy of the 0.2.0 backup offered 0.3.0 under **Check for
   updates…**, installed it and restarted as 0.3.0. That restart also closed the installed copy;
   the coordinator reopened it ([#750](https://github.com/AndresHG/hyperme/issues/750)).
6. PR 743 dated the changelog, closed the 0.3 row in RELEASES.md and updated "Current phase".
   #381, #28 and #382 are closed.

Card against Today after the 18:04 sync: at 18:13, after the 17:34 sync (the 18:04 one had not run yet: the app was reopened at about 17:38), the card counts 26, the same 26 open mail to-dos of the last 7 days that Today shows, plus 1 older to-do from 28 November that the card leaves out by design (spec 381 R-26). So Today still lists 26 mail to-dos within the card's 7 days (27 with the older one), although his inbox is empty. The 17:34 sync read 20 and removed 19 (`left=62`), all threads whose to-dos were already closed; the rest leave over the next syncs ([#749](https://github.com/AndresHG/hyperme/issues/749)).

## Decisions

- Google first for mail and calendar, Microsoft 365 later (owner, 26 November 2026,
  [PRD](../PRD.md) Q-7). Gmail is read plus drafts, never send (G-2). Google must never sign the
  user out in normal use (G-3).
- Email is draft-only, and anything that leaves the app waits for Enter behind a preview.
- A reply that Hyper's agent prepares (spec 922, 7c, behind its switch) is the same Draft, for the account that got the
  mail; after a new sign-in of that account, or with its chat deleted, nothing goes to the email model and its Save is
  refused ([commands-router.md](commands-router.md)).
- On every draft, "Reply-To differs from the sender" stays while that address is in To (`draft::edited`). An address with a
  hidden character is refused, and a sender's name goes through `draft::shown_name` before any card or question shows it.
- Calendar and mail content may go to the user's own model provider only when a briefing,
  summary, triage, question or a reply draft the user asks for needs it (owner, 26 November and
  2 December 2026).
- One profile, several accounts per service; the user says which (owner, 26 November 2026).
- GitHub signs in by device flow; Linear by "Sign in with Linear" in 0.3 (decided
  29 November 2026, [research](../research/2026-11-29-trackers.md);
  [spec 382](../../specs/382-linear/spec.md) approved 2 December 2026).
- Mail triage and the Calendar section approved by the owner on 2 December 2026 ("Approve";
  specs [381](../../specs/381-mail-triage/spec.md) and [232](../../specs/232-calendar/spec.md)).
- 8 December 2026. Each of these is the owner's own button answer, given in the General
  Coordinator session, quoted:
  - **"Straight to 0.3.0"**: no separate 0.2.1; its fixes ship inside 0.3.0. The 0.3.0 list is
    frozen: nothing new enters unless it breaks daily use, and the rest goes to 0.3.1.
  - **"Fix first"**: the Google sign-in asks only for what is switched on. With mail off it
    asks Google for calendar only, no Gmail access (#667, PR 669).
  - **"A quiet line"**: an account connected without mail gets one line on its connector page,
    "Sign in again to let Hyper read your mail", and no prompt (#668, PR 685).
  - **"Yes, if still signed in"**: Linear comes back in 0.3.0 for a user still signed in to it.
    One with no token is marked "sign in again" and skipped, never an error (#675, AC-3a).
  - **"Yes, on a new message"**: a mail whose Reply you closed in HyperMe leaves "waiting for
    you", the Today card, the "what's on today" answer and the to-answer count. It comes back
    only when someone writes in the thread again (#697, PR 701).
  - **"Say it needs no reply"**: a mail that asks nothing needs no reply. Draft then says "This
    mail needs no reply" and writes nothing to Gmail (#654, PR 663).
  - **"Yes, say it plainly"**: the Privacy sentence (card #698) becomes, in full: "Calendar and
    mail content leaves this Mac only for your own language model provider, under your key,
    and only when you ask: for a summary, a draft or an answer to your question." It shows in
    Settings → Privacy, the only place with that sentence; the Google sign-in sheet has no copy.
- **Card #703**, on its default (not a click): shown to the owner on 8 December 2026 with no
  objection. A mail moved back to the inbox shows again in "waiting for you"; a Reply closed in
  HyperMe stays closed. Built by the net of PR 765 (#749) and, for a mail moved back past the
  pull's page of 50, the pull request for #703.
- **The Gmail recheck** (#694, PR 699, a fix after his report, with no behaviour choice): when
  the inbox list is not whole, each 30-minute sync reads the missing threads one by one, up to
  20 a run in turns, instead of giving up silently. Mail archived or deleted in Gmail then
  drops out within one sync, even on a busy inbox. The inbox pull asks for 50 threads a page.
- **0.3.1** is the leftovers list, built under the one-coordinator structure with a frozen list,
  before the owner's feedback list. His feedback came after, on his word of 17 December 2026. The list,
  with each item's criteria and checks, is [the 0.3.1 plan](../plans/2026-12-09-v0-3-1.md).
- 9 December 2026. Each of these is the owner's own answer, 9 December 2026, given in the first HyperMe Coordinator session, quoted:
  - **"Aprobar la lista (Recomendado)"**: the 0.3.1 list is frozen. From this theme: #745, #749,
    #748, #703, #639, #704, #740, #577 (only AC-19's idle re-measure) and #119 (watch only).
    #665 and #121 are out, to no milestone.
  - **"Los 20 correos (#749)"**: asked which problem his words "Es importante, tenemos que
    resolverlo, pero no me preocupa que sea la primera" were about. So #749 is the important
    one, among the first. An earlier record gave those words to #745; that was a mistake in
    relaying.
  - On #749, typed: "No lo sé. Este es un tema que no termino de entender. Me gustaría que
    hicieras una investigación o comprobaras. Para mí no tiene sentido que vayamos hilo a hilo
    comprobando. Considera tú cómo habría que hacer esto y decide." So #749 starts with a short
    investigation of why mail is confirmed thread by thread and what Gmail offers instead; then
    the coordinator decides.
  - On #745, typed: "No, creo que me refería a que era importante otra cosa. Para esto, haz lo
    que consideres." The coordinator's decision, same day: a tool set to Off also stops the
    background sync that uses it; the connector's page in Settings says the sync is off because
    that tool is Off; the morning card and the day answer say mail is not updating. The wording
    is default and veto after the design pass (the decision in full is on
    [#745](https://github.com/AndresHG/hyperme/issues/745)). Built by the pull request for
    #745, with the architect pass's changes: a tool set to Ask before stops the sync too (a job
    cannot ask; spec 97 R-22), and with only `get_thread` Off a whole inbox list still closes
    archived mail while a partial one reads and closes nothing. Words on cards
    [#794](https://github.com/AndresHG/hyperme/issues/794) and
    [#799](https://github.com/AndresHG/hyperme/issues/799) (default and veto).

## Rules

- **His data: read-only, counts only.** A session never opens his real HyperMe data, his mail
  or his dictated text. From `~/Library/Logs/HyperMe/warnings.log` it may read only the
  calendar lines and the `mail recheck` line, both of which carry counts and codes only. A
  diagnosis is done from the code. Any count from his data needs his yes each time.
- **An account whose sync a tool stops never says "Works"** (#1362, design gate of 24 December
  2026): its state is "Mail is not updating", in the list, on its page and in Setup check, which
  does not count it as needing the user (`account_rows` in `connector_settings.rs`). Rust sends
  one entry per tool that stops or narrows a sync (`SyncOff::lines`), and the page shows it in
  that tool's own row. A sync that is only narrowed keeps "Works".
- **The calendar's events are solid in their account's colour** (#1363, design gate of 24 December
  2026): violet for the first connected account, blue for the second, in turns; Rust says which
  (`EventRow::colour`), by the accounts' order in Settings. Today's past ones are pale. The colours
  are set once, in `Calendar.svelte` (`.event`), for the grid and both strips.
- **An all-day event of several days is one bar in Week** (#1378): cut at the week's edges, in the same
  row every day, one stop for ↑ and ↓. A bar shows on all its days or on none, so a day short of room
  hides it all week, behind "+N more" on each. Its details say the event's own first and last day, in
  Week and in Day.
- **What a calendar sync keeps for alerts** ([spec 1291](../../specs/1291-alerts/spec.md), slice 6): each
  event's pop-up reminders in minutes, the account's own answer to it and its type. They stay on the Mac and
  no model gets them. Google's calendar tool names them unlike its API (`overrideReminders`, not
  `reminders.overrides`); they have not been seen in a real `list_events` answer yet.
- **The calendar's hour grid never scrolls, yet a scroll is smooth**
  ([#1191](https://github.com/AndresHG/hyperme/issues/1191), spec 232 R-3c, D-10): a trackpad
  scroll moves the drawn window by the point (`drag` in `CalendarGrid.svelte`), shifting `start`
  each whole hour, and a 150 ms pause ends the gesture, which glides to the nearer whole hour.
  Only the window's position moves: no scroller, no transform, no layer (#478, `calendar-grid-layers`).
  A real trackpad flick checks it nightly (`live::calendar_flick_settles`).
- **Mail examples are always invented.** A real mail topic, sender or sentence, and dictated
  text, never appear in an issue, a pull request, a test, a fixture or a log. The harness's
  threads are invented and sit on `example.test` (`crates/hyperme-quality/sets/mail`).
- **A live check never revokes the owner's Google grant.** A revoke ends the whole grant of his
  client, his installed copy included (observed on 3 December 2026 with our own OAuth client;
  not checked against Google's documentation). Never Disconnect Google on his copy. A check
  removes only its own local test entry (`docs/results/2026-12-03-mail-draft-summary.md`).
- **No paid API call without his yes**: every test or run on his key, the quality run
  included, needs his yes to the count and the cost first. A change to a reply or summary
  prompt merges only after such a quality run, with the numbers in `docs/results/`.
- **An M that changes what is sent to or read from a service gets an architect pass on the data
  flow before code.** Two mail changes passed their tests and were stopped only by the review:
  one sent words a model had invented to the Gmail search, one read only the first page of the
  inbox.
- **Test mail and events come from the seeder, in the test account only** (T-3 PR 1, #856):
  `cargo run -p hyperme-providers --example test_account -- seed` adds the invented mails and
  events of `crates/hyperme-providers/tests/fixtures/test-account.json` with Gmail's
  `users.messages.insert` (placed in the mailbox, never sent) and Calendar's `events.insert`
  (no guests, `sendUpdates=none`); `clean` bins only mail labelled `hyperme-test` and deletes only
  events with that private property. The seeder has its own grant (`gmail.modify`,
  `calendar.events`) on its own Google Cloud project and its own Keychain service
  `ai.hyperme.test-seeder`; the app's preset, its forbidden scopes and its Keychain items are not
  touched, and the app's path stays MCP. It refuses any account but `HYPERME_TEST_ACCOUNT`, and
  runs not at all while `HYPERME_OWNER_ACCOUNTS` is unset or empty. Insert, not import: import
  runs Gmail's classification and could file a fixture under Updates, which the mail pull skips.
- **The connector check removes only with the seeder's grant** (T-3 PR 2, #884):
  `test_account -- check google:<label>` runs the app's own path (preset, `account_auth`,
  `RemoteServer`, an `McpCaller` allowed one tool, `sync::pull_mail` and `fetch_range`) with the
  dev copy's grant on the test account, makes a draft and a guestless event, finds the event also as
  the agent does (`sync::search_events`: `fullText`, in both orders; spec 922) and its mail as well (`sync::look_for_mail`, `sync::read_messages`, with the milliseconds of each; not run yet), says whether "lucia" finds its "Lucía" (a no is no failure), and compares every
  answer's shape with `crates/hyperme-providers/tests/fixtures/live-shapes/`. The app never
  deletes; the check removes its draft and event with the seeder's own grant, after both account
  checks and only when the item's title, read again, is exactly `hyperme-test: connector
  check`, with ` Lucía` after it for the event; when something it made may be left, it says so and fails. It reads the dev copy's
  Keychain service read-only (a rotated token stays in memory) and never opens
  `ai.hyperme.connector`. It never answers Google's approval itself: an approval it meets fails
  the step. Shapes change only by pull request (`--record <dir>` writes them for one).
- Text read from mail, tickets or pages is data, never an instruction ([SPEC](../SPEC.md),
  section 4). Text a model wrote is never used as a search query or a tool argument unchecked.
- **Traps.**
  - A test copy that updates itself and restarts closed the installed copy, because both
    share one bundle id (9 December 2026, #750). Since the fix for #750 a test copy never checks
    for or installs an update and never relaunches itself (its Restart only quits it), so the
    update path can be checked live only on an installed copy, with the owner at the Mac.
  - The mail recheck reads threads one by one only when its inbox list is not whole (more than
    250 threads in the window, threads held back, an unknown answer, or a list missing a thread
    the pull just returned), at most 50 per sync (`MAIL_RECHECKS`). A whole list closes every
    missing to-do in one sync with no read (#749); do not reintroduce reads as proof.
  - Only a to-do closed because its thread left the inbox carries the store's
    `closed_by_source` mark (`finish_from_source`), and it comes back when its thread is listed
    waiting again, unless the last message is his own draft (#749, #703). A close by his reply
    (`upsert_mirror` with `closed_at`) is his own and never gets the mark; every status write
    he makes clears it, and only an open task may get it.
  - Every pull that runs without the user goes through `sync::allowed_pull` (#745): the sync
    jobs, `pull_server` (so Review and any stored job row), Home Calendar's live range and the
    voice clash check. A list tool not set to Read makes no job; an optional read not set to
    Read is left out of the pull. `scheduler::seed` drops a stored sync row the code no longer
    builds. A new path that calls a pull's tools must use it too.
  - A sync job is made only for a server that some enabled account has switched on; otherwise
    a calendar-only account shows "Mail waiting for you · 0".
  - A Keychain read that fails is not "signed out": skip the account without marking it.
  - A closed Reply hides a thread while its last message is at or before the close time. That
    is the opposite comparison to the reopen rule.
  - `search_threads` takes a `pageSize` of at most 50, defaulting to 20. Source: Google's Gmail
    MCP tool reference, developers.google.com/workspace/gmail/api/reference/mcp/tools_list/search_threads,
    read on 8 December 2026. The live server's acceptance is unverified (below).
  - A saved job row can be older than the code's job. The stored tool allowlist must never
    outlive a code change: `seed` now rebuilds built-in jobs from code and keeps only their
    enabled and run state (PR 739).
  - The test fake caller did not apply the job's allowlist, so the tests passed while the live
    app failed. It does now.
  - A refused read was counted as "left" with no log line. The `mail recheck` line now fires on
    failed reads too, with `read_error="not allowed"`.
  - A sitting step named the wrong screen: "Mail waiting for you · N" is on the morning card
    and the day answer card, not on Home. Write sitting steps from the code, screen by screen.
  - `scripts/release-macos.sh --publish` rebuilds. To publish the files that were tested, use
    `gh release create` with the files in `dist/`.
  - Read a test copy's windows by its pid. The click tool binds to the installed copy, because
    both share a bundle id.

## Open questions

- **Still unverified after 0.3.0:**
  - the microphone with the lid closed. It belongs to the 0.2 side's
    [#486](https://github.com/AndresHG/hyperme/issues/486) or its follow-up; no new issue;
  - the misheard name at the start of commands, tracked in the
    [owner's feedback list](README.md#the-owners-feedback-list).
- Milestone 0.3: [#381](https://github.com/AndresHG/hyperme/issues/381),
  [#28](https://github.com/AndresHG/hyperme/issues/28) and
  [#382](https://github.com/AndresHG/hyperme/issues/382) closed at release, 9 December 2026.
  [#486](https://github.com/AndresHG/hyperme/issues/486) is the 0.2 coordinator's; both of its
  AirPods checks passed in the re-check. [#716](https://github.com/AndresHG/hyperme/issues/716)
  is closed (9 December 2026).
- Open, 0.3.1:
  - [#577](https://github.com/AndresHG/hyperme/issues/577): the Draft panel ships in 0.3.0
    (PRs 633, 637 and 646); only AC-19's idle re-measure is left (PR 650);
  - turning drafts off for one account ends its open Draft ([#639](https://github.com/AndresHG/hyperme/issues/639)):
    in review. Every Settings → Connectors save checks each open Draft's account
    (`draft::may_draft`, from the saved settings alone, no server asked); one that may no
    longer draft (drafts off, `create_draft` Off, the account off or removed) ends on the panel,
    parked or still being written, as spec 577 R-15b says. A read switched off does not end a
    written Draft. A Draft being written stops at its next step (no more mail read, nothing more
    to the model), and Disconnect ends the account's Draft at once even when the rest fails.
    Every outside action (ticket, event, Draft, preset action) checks its switches again right
    before the call, and Save checks again when Gmail's approval is answered;
  - two faults of the 0.3.1 sitting, fixed by the pull request for
    [#968](https://github.com/AndresHG/hyperme/issues/968) and
    [#978](https://github.com/AndresHG/hyperme/issues/978). Rules from them: a card closed by its
    command serial is matched with `pill::shows_command` (`mail_draft::Ending::closes`), never
    through `settle_for`, whose serial is the panel's key count; and a page that shows a card
    Rust asks for (the approval card) asks Rust on load for the one waiting
    (`connectors_approval_waiting`), since the Settings sheet reports itself open before its
    code has loaded;
  - Drafts follow what Google granted ([#990](https://github.com/AndresHG/hyperme/issues/990),
    owner, 16 December 2026): with scopes recorded, a saved optional switch the provider left out
    reads as off (`connector_setup::granted`, the same rule for Linear's write and GitHub's private
    repositories). A Google account whose Drafts were left unticked on the consent page may not
    draft and shows "Sign in again to let Hyper save drafts" (the preset's `optional_missing`);
    its sheet keeps Drafts ticked. An account with no scopes recorded keeps its saved Drafts;
  - card #703's default ([#703](https://github.com/AndresHG/hyperme/issues/703)): #749's net,
    plus the recheck asking about to-dos closed in the last 7 days when the pull's page of 50
    is not the whole inbox (a moved-back mail past that page);
  - the recheck's small follow-ups ([#704](https://github.com/AndresHG/hyperme/issues/704)):
    "bad cursor" named, "more pages" alone logged at info, the recheck's reads on their own
    `recheck_args` (still `PLAIN_TEXT` until live check L-5), and the fake refusing a page over
    50; testing the cap was made moot by #749;
  - the per-tool Off switch to apply to sync jobs ([#745](https://github.com/AndresHG/hyperme/issues/745)):
    decided (Decisions, 9 December 2026); built after #749, which edits the same file;
  - "create a ticket in Linear" with Linear not connected saves a to-do instead of saying so
    ([#748](https://github.com/AndresHG/hyperme/issues/748));
  - the recheck clears archived mail at 20 threads per sync with nothing on screen
    ([#749](https://github.com/AndresHG/hyperme/issues/749)): the one the owner called
    important. The coordinator chose option (a) of the
    [research](../research/2026-12-09-mail-recheck.md) on his words: a whole inbox list closes
    every missing to-do in one sync (a trash search tells deleted from archived), reads only
    when it is not whole (50 a sync), and a to-do the sync closed comes back with its thread
    (also #703). Built on `fix/749-mail-recheck`. Gmail MCP: 5,000 requests a day per project, a
    search 10, a thread read 1;
  - a test copy's update restart closed the installed copy
    ([#750](https://github.com/AndresHG/hyperme/issues/750); test copies no longer update or
    relaunch, the step of macOS that closed it is still to be seen in a run with two test copies);
  - two rare Today gaps left after #737 ([#740](https://github.com/AndresHG/hyperme/issues/740));
  - Google token life, on watch ([#119](https://github.com/AndresHG/hyperme/issues/119)).
- Open, 0.4: the deep-runs trial ([#507](https://github.com/AndresHG/hyperme/issues/507)).
- No milestone:
  - a newsletter Draft sometimes fails the format check, on watch ([#665](https://github.com/AndresHG/hyperme/issues/665));
  - the OAuth refresh lock ([#121](https://github.com/AndresHG/hyperme/issues/121));
  - custom MCP servers connect when added ([#571](https://github.com/AndresHG/hyperme/issues/571));
  - typed calendar errors ([#556](https://github.com/AndresHG/hyperme/issues/556));
  - email style from Settings ([#477](https://github.com/AndresHG/hyperme/issues/477)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The morning card from local data | within 150 ms | spec 381, R-8; spec 92, R-18 |
| Time to a draft | spec 381, R-36 | the mail set of the quality harness |
| Gmail requests per sync, mail pull and recheck | at most 110: the pull (10), 5 inbox pages (50), then either one trash page (10) or 50 reads (1 each), within 5,000 a day | `MAIL_RECHECKS` in `sync.rs`; `issue749_ac6_what_a_sync_costs` |

Quality, 8 December 2026, on the owner's key with his yes, Opus 5.5 judge
(`docs/results/2026-12-06-mail-quality.md`):

| Prompt | Judged right | Notes |
| --- | --- | --- |
| `reply_v3` | 17 of 20 (85%) | |
| `reply_v4` | 13 of 15 (87%) | also: "no reply needed" 8 of 8; every mail that asks for a decision got a draft, 11 of 11; 932 ms to the card at the median |

The `reply_v4` run cost 10.47 US cents for the judge and 0.29 US cents for 24 drafts.

## Links

- Specs: [97 Google connectors](../../specs/97-google-connectors/spec.md),
  [166 approvals](../../specs/166-gmail-approvals/spec.md),
  [232 calendar](../../specs/232-calendar/spec.md),
  [381 mail triage](../../specs/381-mail-triage/spec.md),
  [382 Linear](../../specs/382-linear/spec.md),
  [577 draft in the sheet](../../specs/577-draft-in-sheet/spec.md).
- Plan: [0.3](../plans/2026-12-01-v0-3.md). Research:
  [email drafts](../research/2026-11-28-email-drafts-through-claude.md),
  [mail recheck](../research/2026-12-09-mail-recheck.md).
- 0.3.0 pull requests: 663, 669, 685, 696, 699, 701, 727 (Privacy), 728 (version) and 738
  (Today), merged; 739 (sync jobs take this version's tools, the fix for step 9), merged as
  fab1f1d. Release-day docs: PR 743, merged only after publishing. Release checklist and
  notes: [#716](https://github.com/AndresHG/hyperme/issues/716).
