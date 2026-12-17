# 0.3.2: every hands-on step, in one place

0.3.2 ships three mail fixes found in the 0.3.1 sitting of 13 December 2026: #968 (an ended
Draft's card stayed on screen, PR 1003), #978 (Save on a Draft did not show Gmail's approval card
in one step, PR 1003) and #990 (drafts follow what Google granted, PR 1012). Everything else
merged since v0.3.1 is test system and changes nothing a user sees (`CHANGELOG.md`, 0.3.2).

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md). Each step here is the 0.3.1 step of the same
number, run by a machine: an E2E test on the stand-in Google connector (spec 975), listed in
`scripts/rig-e2e-lib.sh` and run by `e2e.yml`. No step here needs the owner, and none is paid.

Not covered by an E2E test: #990's Linear half (a Linear sign-in without `write` takes no ticket
and offers no close in Linear) is held by unit tests only,
`crates/hyperme-core/tests/linear_tickets.rs` `issue990_a_linear_write_not_granted_takes_no_ticket`
and `crates/hyperme-core/tests/linear_mirrors.rs` `issue990_no_close_offer_when_write_not_granted`.
Neither provider lets a person untick a scope at sign-in as Google does (PR 1012).

## Drafts on a test Google account (stand-in)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-16 | [#968](https://github.com/AndresHG/hyperme/issues/968) AC-1 (PR 1003; 0.3.1's O-16) | "HyperMe Dev", test account, drafts on, T-1 waiting | "Press Draft on a mail in Waiting. When the preview shows, open Settings → Connectors → Google and sign in again with 'Drafts' unchecked." | "The Draft panel closes and Hyper's mark is not lit." | MACHINE: E2E on the stand-in, signed in again through the rig browser without Drafts (spec 975 AC-26); no `create_draft` reaches the stand-in [run: e2e::signing_in_without_drafts_closes_the_draft] | — |
| O-18 | [#978](https://github.com/AndresHG/hyperme/issues/978) AC-3 (PR 1003; 0.3.1's O-18, its Save half) | Drafts on; the stand-in's Gmail asks for `create_draft`; T-1 or T-2 waiting | "Open a Draft and press Save." | Gmail's approval card shows in Settings → Connectors with the server's choices, with no other step between; Allow once saves exactly one draft | MACHINE: E2E on the stand-in, Gmail asking for `create_draft` (spec 975 AC-28) [run: e2e::save_asks_gmail_and_saves_once] | `app/web/src/settings/connectors/ApprovalCard.svelte` |
| O-18b | [#978](https://github.com/AndresHG/hyperme/issues/978) (PR 1003; 0.3.1's O-18, its drafts-off half) | As O-18 | "Open a Draft and press Save so Gmail's approval card shows. Switch drafts off in Settings, then approve the card." | "Draft not saved: Drafts are off for <account>: nothing was saved", and no new draft in the stand-in's Drafts | MACHINE: E2E on the stand-in (spec 975 AC-29) [run: e2e::drafts_off_before_approval_saves_nothing] | `app/src-tauri/src/mail_draft.rs` |
| O-46 | [#990](https://github.com/AndresHG/hyperme/issues/990) AC-1, AC-2 (PR 1012) | A test Google account, Drafts on | "Sign in again with Drafts ticked, and leave 'Create drafts' unticked on Google's consent page; then open the account's page and press Draft on a thread." | "The account page shows 'Sign in again to let Hyper save drafts'; the Draft card reads 'Turn on drafts for <account>'; no draft is made in Gmail." | MACHINE: E2E on the stand-in, signed in through the rig browser with Google granting mail and calendar but not compose (`grant_only`); no `get_thread` and no `create_draft` reach the stand-in [run: e2e::a_sign_in_without_compose_reads_drafts_as_off] | `crates/hyperme-core/presets/google.toml` (`optional_missing`); `crates/hyperme-core/src/mail/draft.rs` |
