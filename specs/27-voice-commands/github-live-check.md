# GitHub: the live check on your Mac

The GitHub part of 0.2: **Sign in with GitHub** ([#339](https://github.com/AndresHG/HyperMe/issues/339)), a ticket created by voice (spec 27 slice 7, AC-8), and GitHub issues as tasks (spec 92 slice 11, AC-6 and R-12, with your decisions D-5 and D-6). About 30 minutes, plus up to 30 minutes of waiting for a sync. Nothing here creates, closes or changes anything at GitHub without you pressing ↵ on a preview.

Part C needs the voice command wiring (spec 27 slice 6, PR B). Until PR B is merged, skip it.

## Before you start

1. **The build.** HyperMe from `master` at commit `200ee13` (PR 346) or later, installed with `scripts/bundle-macos.sh`; for Part C, a build that also has PR B. Quit the running HyperMe first. When it opens, macOS asks for your login password once, to let it read its keys: click **Always Allow**.
2. **The 0.2 preview switch:** Settings → General → turn on **Show advanced**, then Advanced → turn on **0.2 preview**, and restart HyperMe. GitHub is offered only with it on. The 0.2 preview row is gone (#497): skip this step.
3. **A test repository.** On github.com, create a new **public** repository, for example `hyperme-test`, under your own account. HyperMe asks only for public repositories unless you tick private ones, so use public here. Create four issues in it, each **assigned to yourself**, titled `Test A`, `Test B`, `Test C` and `Test D`.
4. **Revoke the earlier test sign-in**, if it is still listed: <https://github.com/settings/applications>, Authorized OAuth Apps, HyperMe, Revoke. The live check of 29 November left one there.

## Part A: Sign in with GitHub (#339)

1. Settings → Connectors → **+ Add connector**. **GitHub** is in the list, with "Sign in in your browser, or paste a token". Click **Set up**.
2. In "What do you call this account?", pick **Personal**.
3. In "What can Hyper reach?", leave **Issues in your public repositories** on and **Private repositories too** off. Read the wording of the private switch: it should say plainly that GitHub then lets HyperMe reach every private repository your account can see.
4. Click **Sign in with GitHub**. The dialog shows a code, and github.com/login/device opens in your browser.
5. Type the code there (or use **Copy code** and paste it), then approve **HyperMe**. GitHub's page should ask only for public repositories.
6. Back in HyperMe, the dialog says **Signed in as github:personal**, and a line for Issues. Click **Done**.
7. Open the account (Connectors → **GitHub · personal**). It should say it works. Fill in **Tickets go to** with `<your login>/hyperme-test` and press Tab.

Also try once, then sign in properly again:
- **Stop waiting:** start a sign-in, and press **Stop waiting** instead of typing the code. Nothing is added. Approving that code later on GitHub must not add the account either.
- **Paste a token instead:** this one is optional. Make a fine-grained token limited to `hyperme-test` with Issues: read and write (**Make one on GitHub** in the dialog opens the page), and paste it. A wrong token says GitHub did not take it, and nothing is saved.

## Part B: issues become tasks (spec 92 slice 11)

1. Open Home → **Today**. The four issues show as tasks (`Test A` to `Test D`), each noted `<your login>/hyperme-test#n`. The first sync runs right after sign-in; if they are not there yet, wait a minute and reopen Today.
2. **Closed at the source (R-12, AC-6):** on github.com, close `Test A`. Within 30 minutes (the sync runs every 30 minutes while you are at the Mac), `Test A` leaves Today as done.
3. **No longer yours:** on github.com, unassign yourself from `Test B` and leave it open. Within 30 minutes, `Test B` leaves Today as dropped, not done.
4. **Back again:** reopen `Test A` on github.com, still assigned to you. Within 30 minutes it is back on Today.

## Part C: a ticket by voice (spec 27 slice 7, AC-8), after PR B

1. In any app, select a sentence such as "The pill stays grey after waking the Mac".
2. Hold fn and say **"Hyper, create a ticket for this in GitHub"**, then let go.
3. A card shows **New issue in GitHub · personal**, with Repository `<your login>/hyperme-test`, a Title and the Text. Press **Esc**. On github.com, no new issue appears.
4. Do it again and press **↵**. The card shows the new issue's number. On github.com, exactly **one** new issue appears, assigned to nobody.
5. Say a repository by name: **"Hyper, create a ticket in hyperme test: try the dark mode"**. The card names `hyperme-test`. Press Esc.
6. Say a repository HyperMe doesn't know: **"Hyper, create a ticket in kernel: something"**. The card says there is no repository called that, and where to add it in Settings. Nothing is created.

## Part D: tick a GitHub task done (D-5)

1. On Today, tick `Test C` done. Below the list: **Close `<your login>/hyperme-test#3` in GitHub too?**
2. Press **Esc** (Not now). On github.com, `Test C` stays open, and on Today it stays done: you finished it in HyperMe, so a later sync leaves it done.
3. Tick `Test D` done, and this time press **↵**. On github.com, `Test D` is closed, as completed.
4. With an offer showing, open Settings (⌘,) and press ↵ on something there. The issue must not close: only keys pressed while the offer has focus count.

## Results

| # | Check | As described? | Notes |
| --- | --- | --- | --- |
| A1 | GitHub offered only with the 0.2 preview on (the 0.2 preview row is gone (#497): skip this row) | | |
| A2 | The private switch's wording is clear | | |
| A3 | Code shown, page opened, only public repositories asked for | | |
| A4 | Signed in; the account says it works | | |
| A5 | Stop waiting adds nothing, even after a late approval | | |
| A6 | (Optional) A pasted token works; a wrong one is not saved | | |
| B1 | Assigned issues appear on Today | | |
| B2 | Closed at GitHub: the task is done | | |
| B3 | Unassigned at GitHub: the task is dropped | | |
| B4 | Reopened at GitHub: the task is back | | |
| C1 | Esc on the ticket card creates nothing | | |
| C2 | ↵ creates exactly one issue, assigned to nobody | | |
| C3 | A repository said by name is picked | | |
| C4 | An unknown repository stops before anything is created | | |
| D1 | Not now leaves the issue open | | |
| D2 | ↵ closes the issue at GitHub | | |
| D3 | ↵ elsewhere (Settings) does not close the issue | | |

## When you are done

Delete `hyperme-test` on github.com, or keep it for the next check. To take HyperMe's access back: Connectors → GitHub · personal → **Disconnect**, then Revoke at <https://github.com/settings/applications>. HyperMe cannot revoke a GitHub sign-in itself: its GitHub app has no secret, by design.

## Going back to the installed 0.1 build

The installed 0.1 build stops at launch if `config.toml` holds a setting it doesn't know. Before you open it again, remove the lines listed in [config-rollback.md](../../docs/config-rollback.md), including a GitHub account's `default_repo` and `repos`.

## What to send back

The filled table, and anything that surprised you, in your own words. The session turns them into `docs/results/`, with the date, this Mac and the network. No issue titles or texts go there.
