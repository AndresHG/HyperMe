# The stand-in Google connector in the E2E run: time and compile cost (spec 975, slice 3)

Measured 13 December 2026 (UTC) on GitHub-hosted `macos-26` runners (the `e2e.yml` job "End to end
(macos-26)"), loopback only for the app. Spec 975, section 8, rule 1: if the Google block passes 6
minutes, it moves to its own job behind a path filter.

## The E2E step (`scripts/rig-e2e.sh`)

| Run | Tests | Step time |
| --- | --- | --- |
| master 49169137832 | 5 | 41 s |
| master 49171685701 | 5 | 53 s |
| master 49174645057 | 5 | 53 s |
| PR 998 49178702363 (613532b) | 11, all ok | 70 s |
| PR 1007 49670366960 (1c565b9), three starts (slice 4) | 15: 12 ok, the three below not ok | 147 s |

The five Google switch tests and the end check add about 20 to 30 s, including the packet capture's
3 s start and the end check's 2 s wait. The Google block is well under 6 minutes, so it stays in the
one E2E job (rule 1 does not apply).

## The rig build ("Build the rig build with the driver")

| Run | Build |
| --- | --- |
| master 49169137832 | 72 s |
| master 49171685701 | 160 s |
| master 49174645057 | 160 s |
| PR 998 49176655798 (fff8d38) | 149 s |
| PR 998 49178702363 (613532b) | 130 s |

`hyperme-standin` and rmcp's server half add no time that stands out from the cache's own spread
(72 to 160 s on master).

## Slice 4: #968 and #978 reproduced (15 December 2026, UTC)

PR 1007's run 49670366960 (head 1c565b9, merged with master at dbdaffd) ran the Drafts tests in
three starts of the app. Three are red on the code without PR 1003, each on the fault its issue
reports:

| Test | AC | Result without PR 1003 |
| --- | --- | --- |
| `signing_in_without_drafts_closes_the_draft` | AC-26, O-16 | not ok: the sign-in without Drafts went through the rig browser and the config lost `gmail.drafts`, but the Draft's card stayed (#968) |
| `save_asks_gmail_and_saves_once` | AC-28, O-18 | not ok: Save opened Home, which stayed at `#home` with no approval card (#978) |
| `drafts_off_before_approval_saves_nothing` | AC-29, O-18 | not ok: as AC-28, on the same Save (#978) |

**AC-28 against 76c44b2.** Not run on 76c44b2 itself: that commit has no Google rig, so no start
of it can reach Save. `git diff --stat 76c44b2 dbdaffd` is empty on the files the Save and its
approval go through (`app/src-tauri/src/approvals.rs`, `mail_draft.rs`, `settings.rs`,
`app/web/src/home/settings.svelte.ts` and `app/web/src/settings/`), so the code AC-28 reaches is
76c44b2's, and the run above stands for it: #978 reproduces.

The three are written in `scripts/rig-e2e-lib.sh` and left out of the run's list; PR 1003 (the fixes
of #968 and #978) lists them. The other four slice 4 tests passed on the same run:
`create_draft_off_ends_a_parked_draft` (AC-23), `draft_with_drafts_off_asks_to_turn_them_on`
(AC-27), `account_off_while_writing_ends_the_draft` (AC-25) and
`drafts_off_for_one_account_keeps_the_other` (AC-30).
