# Slices: a stand-in mail and calendar connector for the test rig

Spec: [spec.md](spec.md). Each slice is one pull request into `master`, independently mergeable,
smallest useful first. None starts until the owner has approved the spec. Each follows the build
path (CLAUDE.md): tests first citing their `AC-n`, a clean-context review, and the verifier against
each `AC-n` it names. Slices 2 to 6 touch the rig build, which the live dictation path does not use,
so one review each. Slice 4 changes which browser `connectors.rs`' sign-in commands use, so its
review is told the costly failure "a real sign-in goes somewhere other than the system browser, or
the rig browser is reachable without an accepted scenario". Linear (O-21, O-22) is not here: #979.

| # | Slice | Criteria | Runs on | Size | Needs |
| --- | --- | --- | --- | --- | --- |
| 1 | **Move the fake into `crates/hyperme-standin`.** `tests/fake_mcp` becomes the crate, behaviour unchanged; every test that includes it by path depends on it instead (the providers' tests, `mail_privacy_tests.rs`, the app's task tests); rmcp's and hyper's server features move with it. Add the seed, the record (JSON lines, `GET /rig/calls`), accounts by token, the forbidden marks read from the preset, and the Google tools answered from the seed. Useful alone: the real sync and Draft code get tests against a Google-shaped server with a record, on Linux | AC-1 to AC-7, AC-11 | Linux | M | — |
| 2 | **OAuth end points and scripts.** The sign-in page, token and revoke end points with `grant_only` (no short refresh expiry); delay, fail and approval scripts on any tool; `approvals.rs` moved onto the stand-in, plus the one-draft check | AC-8 to AC-10 | Linux | M | 1 |
| 3 | **The rig connects it, and the tool switches.** Scenario `[google]`; the stand-in started in `rig::prepare` on a fresh port, refused if it cannot start; accounts added with `add_account`; one registry function and the preset moved there (7.3); invented client and tokens in the in-memory keychain; restart as R-15 says; the release checks extended (features); the packet capture with its self-check added to `rig-e2e.sh`. E2E: M-2 to M-6 (AC-18 to AC-22), with pulls through `connectors_review`. Measures the E2E time and the added compile time and records both (spec section 8) | AC-12, AC-13, AC-15, AC-15a, AC-16, AC-17 to AC-22, AC-32 | Mac Rust, E2E | M | 1 |
| 4 | **Drafts, approvals and the sign-in.** The rig browser for every sign-in under a scenario (7.4) and `/rig/marks` (R-16); E2E for M-11's state, M-12, O-17, O-18 (both halves, AC-29 in its own start), O-19. AC-28 is also run once against 76c44b2 and the result recorded (#978). The #968 test (AC-26) lands with #968's fix, failing first; if the fix has not started, this slice adds the test to the run as a known fault only in the way spec 671's tags allow (`pins #968`), never as a skip | AC-14, AC-16a, AC-23, AC-25 to AC-30 | Mac Rust, E2E | M | 2, 3 |
| 5 | **Cut by the owner, 16 December 2026: not built.** **A slow answer for #970.** Per-task model ids in the rig's first config, the cleanup stand-in's delay by model and its request count (R-8a); E2E for O-20. AC-25's `rig-email` count needs this slice: if slice 4 lands first, slice 4 carries the model ids and the count | AC-9a, AC-31 | Mac Rust, E2E | S | 3 (only for the scenario format) |
| 6 | **Cut by the owner, 16 December 2026: not built (#1013).** **The bubble's click in the live job.** The live check that clicks the bubble after `create_draft` Off and reads its capture | AC-24 | Live | S | 4 |

## Order and parallel work

- 1 first. Then 2 and 3 can run in parallel (2 is in the crate, 3 in the app and scripts); 5
  follows 3 (it edits the same files).
- 4 needs 2 and 3. 6 needs 4.
- One writer per area at a time: slices 3, 4 and 5 all edit `rig.rs` and `scripts/rig-e2e-lib.sh`,
  so they run one after another, never in parallel.

## Files each slice touches

- 1: `crates/hyperme-standin/**` (new), `crates/hyperme-providers/tests/**` (imports), `app/src-tauri/src/mail_privacy_tests.rs` and the app's tests that include the fake, `crates/hyperme-providers/Cargo.toml`, `app/src-tauri/Cargo.toml` (dev-dependencies), `Cargo.toml` (workspace member), `deny.toml` if it lists crates.
- 2: `crates/hyperme-standin/**`, `crates/hyperme-providers/tests/**`.
- 3: `app/src-tauri/src/rig.rs`, `app/src-tauri/src/connectors.rs` and `tasks/` (the one registry function), `app/src-tauri/Cargo.toml` (optional dependency under `rig`), `app/src-tauri/tests/release_build.rs`, `scripts/release-symbols.sh` and its test, `scripts/rig-e2e.sh`, `scripts/rig-e2e-lib.sh`, `scripts/test-rig-e2e.sh`, `rig/google/**`, `docs/results/<date>-rig-mail-standin.md`, `docs/themes/platform-build-tests.md`. `e2e.yml` only if the measured time passes 6 minutes (spec section 8), and then with the "ci-mac-report" thread told.
- 4: `rig.rs`, `rig/browser.rs` (new), `rig/google.rs`, `connectors.rs` (the browser under a scenario, all three sign-ins), `main.rs` (the rig-only app handle in `setup`), `runtime.rs` (one rig-only accessor for the parked slot), `crates/hyperme-standin/src/record.rs` (each call's `requestState` and choice, for AC-28), the E2E scripts, `docs/results/<date>-rig-mail-standin.md` (AC-28 on 76c44b2). Slice 4 landed before slice 5, so it carries R-8a's model ids and `/rig/requests` count; slice 5 keeps the delay by kind and AC-9a. AC-26, AC-28 and AC-29 are written in slice 4 and seen red without #968's and #978's fixes (`docs/results/2026-12-14-rig-mail-standin.md`); PR 1003, which fixes both, lists them in the run (coordinator, 15 December 2026).
- 5: `rig.rs` (the cleanup stand-in and the first config's model ids), the E2E scripts.
- 6: `scripts/rig-live.sh`, `scripts/rig-live-lib.sh`, `scripts/test-rig-live.sh`, `rig/live-checks.txt`.

Never touched by these slices: `scripts/version-gate.sh`, `scripts/hands-on.sh`,
`scripts/release-macos.sh` (the "gate-honest" thread's), and `.github/workflows/` reporting and the
morning report (the "ci-mac-report" thread's).

## Not a slice

- Re-tagging 0.3.1's steps to `[run: e2e::…]`: the audit's fix item 1.
- The fixes of #968 and of the Save fault (#978): their own issues, each starting from this spec's check.
- Linear (O-21, O-22): #979.
- The feedback rule (spec section 9) in `CLAUDE.md` and `CONTRIBUTING.md`: the coordinator's, after
  the owner's answer on the decision card.
