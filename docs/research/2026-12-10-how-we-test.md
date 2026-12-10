# How we test HyperMe (research, 10 December 2026)

Research, adopted in part: the owner's decisions are in the last section and override anything above them.

## What we have

From `specs/671-test-rig/` (spec, tasks), `.github/workflows/ci.yml`, `docs/results/2026-12-09-rig-probe.md`, `docs/results/sittings-ledger.md` and the platform theme.

**Running today:** Rust unit and engine tests on Linux and macOS (made-up clock); command tests through `tauri::test`; a fake MCP server and fake OAuth server on loopback (`crates/hyperme-providers/tests/fake_mcp`, `fake_oauth`) and golden files for cleanup providers; old-config fixtures (`config-before-560.toml` and others); the quality harness (`crates/hyperme-quality`: text sets in CI, the owner's samples on his yes); the replay microphone (rig slice 1, merged) that models a late start; page tests in Playwright on **WebKit, on Linux, with mocked commands**, which skip the 112 approved images (`--ignore-snapshots`); the bubble's off-screen renders (Swift, 108 references) compared in the Mac job; the ledger tool (slice 3).

**Probed, not built:** rig slice 5 showed a free hosted Mac runner can record from a virtual microphone (BlackHole), post keys and clicks that land in another app, read another app's field through Accessibility, create the hotkey's event tap and capture windows; the WebdriverIO driver reaches Home, Settings and the pill. Slices 2 (nightly budget report), 4 (images on the runner), 6 (rig build), 7 (end to end) and 8 (nightly live job) are not started.

**What the faults say.** The owner found two bugs in 0.3.0: Today hid older to-dos (a missing unit test), and archived mail never left (PR 739) because the test fake did not apply a rule the real service applies, and a saved job from the old version outlived the code. That is a **fake that drifted from the real service** plus an **update fault**. In 0.2 the worst was #645, Bluetooth microphones cutting first words: **real hardware**, with the numbers already in the traces but nothing watching. In 0.3.1 so far, reviews and the verifier caught 106 faults and the owner 0; many were "a check that ran nothing reads as passed".

| Fault reaching the user | Caught today? |
| --- | --- |
| Wrong text pasted | Logic: yes (engine, harness). Into a real app: **no** (slice 8, planned) |
| Key not heard | **No**; no test uses the real event tap. #692's message is unit-tested |
| First words cut | Modelled delays: yes (replay). Real headset: **no**. No nightly watch (slice 2 not built) |
| Wrong window or focus | **No**; only the owner's `gate-391` run |
| Overlay looks wrong | Bubble drawing: yes. Pages: images exist but **not compared in CI**. Native window frame: **no** |
| Card ignores a click or key | Page logic with mocks: yes. Real commands and windows: **no** (slice 7) |
| Draft, event or ticket created wrongly outside | Our logic against fakes: yes. A fake that differs from Google, GitHub or Linear: **no** |
| Data lost on update or quit | Config migration: yes. Previous release updated to the new build with real data: **no** |
| Permission missing after update | **No** real check |
| Slow or heavy at idle | Only `measure-idle.sh`, by hand |
| Provider API changed | **No**; fakes and golden files cannot notice. `speechmatics_live` by hand only |
| Crash | Nothing watches for one |

## What others do

- **Tauri** says its own `tauri-driver` does not support macOS (no driver for its web view); the macOS route is WebdriverIO with a WebDriver server embedded in a debug build, or CrabNebula's paid driver ([Tauri](https://v2.tauri.app/develop/tests/webdriver/)). It reaches web pages only, not native windows; our probe confirmed it.
- **Hosted Mac runners** ship with permission grants written into the system's permission databases (TCC) per program: bash gets Accessibility and Screen Recording among others, and the Microphone grant goes to the runner's own agent, not to bash ([runner image script](https://github.com/actions/runner-images/blob/main/images/macos/scripts/build/configure-tccdb-macos.sh)). That is why live tests work there (our probe recorded from a virtual microphone on such a runner). An open dictation app runs live microphone tests this way, with a virtual input and generated sound ([AssemblyAI blurt PR 411](https://github.com/AssemblyAI/blurt/pull/411)).
- **Device-management profiles** cannot grant Microphone or Screen Recording, only deny them ([Meraki](https://documentation.meraki.com/Platform_Management/SM_-_Endpoint_Management/Design_and_Configure/Profiles_and_Settings/Privacy_Preferences_Policy_Control_(PPPC)_on_macOS_with_Systems_Manager), [ManageEngine](https://www.manageengine.com/mobile-device-management/help/profile_management/mac/mdm_mac_pppc.html)); no help to us.
- **Virtual Macs:** Apple's licence allows two macOS guests at once ([Eclectic Light](https://eclecticlight.co/2023/09/14/current-limitations-on-macos-virtual-machines-running-on-apple-silicon-macs/)); audio in a guest is only partly supported and host audio devices are not passed through ([Parallels](https://kb.parallels.com/en/128867)). Tart is FSL-1.1, free except for a competing product ([licence](https://github.com/cirruslabs/tart/blob/main/LICENSE)). A guest has its own permissions, keychain and real first-launch prompts; a real microphone inside one is unverified.
- **Comparable apps mostly do little UI testing (read from each project's public files on 10 December 2026; the Handy and Maccy lines were not re-checked by the reviewer).** Espanso: unit tests and Clippy on Linux and Mac ([ci.yml](https://github.com/espanso/espanso/blob/dev/.github/workflows/ci.yml)). Rectangle: unit tests. Hammerspoon: Xcode tests on `macos-15`. Maccy: about 25 XCUITest cases driving the real menu-bar app (hotkey, search, copy); no CI workflow found running them ([tests](https://github.com/p0deje/Maccy/blob/master/MaccyUITests/MaccyUITests.swift)). Handy (open Tauri dictation app): Rust tests on Linux, Playwright on Chromium, and **a test build posted on every pull request for people to try** ([workflows](https://github.com/cjpais/Handy/tree/main/.github/workflows)). Only blurt was found testing the real microphone path end to end.
- **Google accounts:** an OAuth client in "Testing" gives refresh tokens that expire after 7 days (except when the only scopes asked are name, email and profile, which is not our case), with at most 100 test users (the limit of 100 was not re-checked) ([Google](https://developers.google.com/identity/protocols/oauth2), [audience](https://support.google.com/cloud/answer/15549945)). Google has no free general Workspace sandbox; a free Gmail account is the practical test account ([forum](https://discuss.google.dev/t/is-there-a-free-workplace-account-for-developers/49266)). Gmail quotas (6,000 to 15,000 units per user per minute; sources disagree) are far above a nightly check ([quota](https://developers.google.com/workspace/gmail/api/reference/quota)). Whether Google flags a scripted account: unverified.
- **Mutation testing:** `cargo-mutants --in-diff` mutates only code a pull request changed ([docs](https://mutants.rs/pr-diff.html)), the machine version of what the verifier now does by hand.
- **An AI agent driving the screen:** clicks can miss and Anthropic advises a VM ([docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/computer-use-tool)). Good for exploring, not as a gate.

## What I recommend

The plain answer: **unit tests are not enough. Four things are missing: driving the real app on a clean Mac; checks against the real services with test accounts; an update test; and a short, fixed pass by the owner for what only a person can judge.** The rig spec covers the first; the other three are new.

"Where" below: **runner** is a free hosted Mac runner; **his Mac at night** is a test copy with its own data folder and the test accounts, run only when he is not using the Mac and after issues 750 and 788 are merged (decision 5).

| # | Layer, in one sentence | Catches what lower layers cannot | Needs | Where, how often | Run time | Status |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Unit, engine, page and render tests (exists) | Logic | nothing new | runner, every pull request | about 10 min | Add: page images compared on the Mac runner (slice 4); `cargo-mutants --in-diff` for the verifier |
| 2 | **Real app on a clean Mac**: a rig build driven through its pages, then a live job that presses the key, plays sound into a virtual microphone, pastes into a small test app and captures windows | Key not heard, wrong focus, paste, cards that ignore clicks with real commands behind them, native look, idle growth | free hosted runners | runner nightly; also his Mac at night | 5 to 35 min | Slices 6 to 8. Add: a 2-hour soak in the nightly job (a dictation a minute, memory growth, any crash file is red) |
| 3a | **Connectors with test accounts**: a real draft, event, GitHub issue and Linear ticket created, read back and deleted | Google, GitHub or Linear changed; a fake that drifted (PR 739) | the project's test accounts (decisions 1 to 3) | runner nightly; his Mac at night | about 5 min | **Missing**. Each real answer recorded refreshes the matching fake's test |
| 3b | **Real providers**: speech and model calls on a short generated clip | A provider changed its API or model names | his existing plans and credits; an approximate cost brought before each run (decision 4) | when a change touches provider code, and before a release; never nightly | about 2 min | **Missing** |
| 4 | **Update test**: install the previous release, fill it with test data, update to the new build, check data, saved jobs, settings and the permission message | Data lost on update, stale saved state, the #692 case | the previous release's files | runner, before a release and on changes to storage or update code | about 15 min | **Missing** |
| 5 | **Release rehearsal in a virtual Mac**: first launch with fresh permission prompts and keychain, the real self-update, then an AI agent explores for 20 minutes and files what it finds | First-run prompts, the real updater, signing changes | Tart (free), about 50 GB of disk and 8 GB of memory while running (estimate) | his Mac, once per release candidate | about 1 hour | **Decided later** (decision 5). Spec D-7 rejects VMs; this would be a release-only exception |
| 6 | **Nightly budget report** from his own traces (slice 2) | Real-hardware slowness such as #645 | approved (spec Q-2) | his Mac, nightly; timings only | under 10 s | Not started; do early |
| 7 | **The owner's 15 minutes** per version, from a list the ledger prints | How dictation feels, his headset, taste | him | his Mac, once per version | 15 min | Limited to spec codes P1, P3, P6 |

**Costs:** runners 0 USD while the repository is public ([GitHub billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)); test accounts free (whether Linear's free plan is enough is unverified); provider runs only on change and before release, on his existing plans, with the cost shown first.

**Main risks:** flaky nightly runs (the spec's quarantine); leaked tokens (test accounts only, never on pull requests); runs on his Mac colliding with his copy (only when idle, after 750 and 788).

**Not worth it for one person:** a self-hosted Mac mini or paid VM services (Anka); device-management profiles; XCUITest for the whole app; an AI judge of screenshots as a gate; `proptest` beyond the router and parsers; emulating a Bluetooth headset.

**Order of work:**
1. Slice 4 and #764 (CI uploads its reports).
2. Slice 2.
3. Test accounts created, then layer 3a on the runner.
4. Layer 3b as a hand-started job with its cost estimate.
5. Slices 6 and 7.
6. Layer 4.
7. Slice 8 with the soak.
8. After 750 and 788 merge: layers 2 and 3a also on his Mac at night.
9. `cargo-mutants` for the verifier.
10. Layer 5, if the owner says yes later.

## The owner's decisions (10 December 2026, by button in the coordinator session)

His answers are translated summaries, marked as such; the quoted phrases are translations.

1. **Test accounts of the project's own** (a new free Google account, a GitHub test repository, a free Linear workspace). *Translated summary:* yes. He creates them; the coordinator gives the steps.
2. **Google sign-in for tests.** *Translated summary:* the coordinator's default stands, open to his veto: a separate Google Cloud project, so the sign-in does not expire weekly. Confirm it works on the first try.
3. **Where the test accounts' keys live.** *Translated summary:* both places. In GitHub secrets, used only by scheduled or hand-started jobs on `master`, never by pull requests; and on his Mac, "so that you can test locally and in the cloud" (translated).
4. **Paid calls to real providers.** *Translated summary:* nothing periodic for now ("something that runs every night, in principle the idea is not to spend; if it makes sense we look at it", translated). Real-provider checks run when a change touches that code and before a release, on his existing plans and credits, to spend as little as possible. The coordinator brings an approximate cost with the plan before any paid run. So layer 3 is split: the connectors part (3a, free) may run nightly; the providers part (3b) runs on change and before release, never nightly.
5. **The virtual Mac.** *Translated summary:* decide later; he asked why his own Mac cannot simply be used. *The coordinator's answer, not the owner's words:* it can and will be: for runs of a test copy with its own data folder and the test accounts, when he is not using the Mac and after issues 750 and 788 are merged. What his Mac cannot give: a first launch with fresh permission prompts (his are already granted, and system dialogs are his to click), and runs while he works (synthetic keys and clicks land wherever the focus is, and two copies would listen to the same dictation key). Hosted runners cover the daily runs. The virtual Mac is only for the first-launch and real-update rehearsal.
