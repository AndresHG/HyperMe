# Voice commands: the live check on your Mac

**Slice 10** of [tasks.md](tasks.md), for AC-3, AC-15 and AC-16, and the live half of AC-7, AC-8, AC-10 and AC-11. About 40 minutes. Everything here stays on your Mac: the traces hold numbers only, never text.

**AC-14 is not part of this check yet.** It asks for the right tool on at least 95% of the 40 command samples and fields you judge right on at least 90%. The samples are ready, and their routes are already checked by the tests. The harness run that sends them to the Commands model and lists the results for you to judge comes with slice 10; Part F says how it will run.

## Before you start

1. **The build.** HyperMe from `master` at commit `aee6abc` (PR 365, the command log) or later, installed with `scripts/bundle-macos.sh`: it has commands by voice (PR 355), the Settings rows (PRs 360, 361) and the Commands page with real rows (PRs 358, 365). Quit the running HyperMe first. When it opens, macOS asks for your login password once, to let it read its keys: click **Always Allow**.
2. **The 0.2 preview switch:** Settings → General → turn on **Show advanced**, then Advanced → turn on **0.2 preview**, and restart HyperMe. The 0.2 preview row is gone (#497): skip this step.
3. **Timing traces:** Settings → Privacy → **Keep timing traces** stays on (it is by default).
4. **For the ticket:** GitHub connected in Settings → Connectors, with a default repository you can make a test issue in.
5. **Accessibility:** if System Settings asks again after the new build, allow HyperMe.

How a command works: hold fn, say **"Hyper, …"**, and let go. The pill says **Action**, then a card shows what was understood. A task saves at once and its card offers **⌘Z** for five seconds; a ticket waits for **↵**. Every card also works by click.

## Part A: each command once (AC-7, AC-8, AC-10, AC-11)

Do each line in TextEdit with nothing selected unless it says so. Write what happened in the table.

| # | Say | You should see | What happened |
| --- | --- | --- | --- |
| 1 | "Hyper, remind me to call the dentist tomorrow at 10" | **Added**: Call the dentist · tomorrow's date · 10:00. It is in Home → Today. | |
| 2 | The same again, then **⌘Z** within five seconds | **Undone**; the task is gone. Press **↵**: the words are pasted into TextEdit. | |
| 3 | "Hyper, first book the room, then send the invite" | Two tasks, the second waiting for the first. | |
| 4 | Make two tasks with "report" in them, then "Hyper, done with the report" | A card asking which, keyed **1** and **2**. Nothing changes until you press one. | |
| 5 | "Hyper, move the dentist to Friday" | **Changed**, with Friday's date. | |
| 6 | "Hyper, what's on today?" | Today's card, as in the morning. | |
| 7 | "Hyper, create a ticket for the login bug on Safari" | A preview card with the repository and title. Press **Esc**: nothing is created on GitHub. | |
| 8 | The same, then **↵** | **Ticket #… created** with its link. Exactly one issue on GitHub. | |
| 9 | Turn Wi-Fi off. "Hyper, remind me to water the plants" | **Saved offline**, with **Check the date**. Turn Wi-Fi back on. | |
| 10 | "Remind me to call you on Monday" (no "Hyper") | Pasted as you said it; no card. | |

## Part B: a selection (AC-3)

| # | Select, then say | You should see | What happened |
| --- | --- | --- | --- |
| 1 | A sentence in TextEdit: "Hyper, make this shorter" | The sentence is replaced, shorter (a voice edit). | |
| 2 | A sentence in TextEdit: "Hyper, create a ticket for this" | A ticket preview whose title and body come from the sentence. Press **Esc**. | |
| 3 | A sentence in Slack or VS Code: "Hyper, create a ticket for this" | A ticket preview from your words only: these apps don't tell HyperMe what is selected ([#359](https://github.com/AndresHG/hyperme/issues/359)). Press **Esc**. | |

## Part C: 30 timed commands (AC-15)

```bash
scripts/measure-commands.sh --start
```

Give 30 commands in a mix of English and Spanish: tasks, changes to tasks and tickets (press **Esc** on the ticket previews). Leave questions out: they are measured with `scripts/measure-questions.sh`. Then run:

```bash
scripts/measure-commands.sh
```

The target: key release to the card under **1.0 s** at the median and under **1.5 s** for the slowest tenth, with the default Commands model (Groq `openai/gpt-oss-20b`).

## Part D: memory and key-down (AC-16)

With the 0.2 preview on, run both, as for 0.1:

```bash
scripts/measure-idle.sh
```

```bash
scripts/measure-pill.sh
```

Idle memory and CPU should be the same as before within 1 MB, and key-down to recording still under 50 ms. Run them once more with the preview off, for the "before" numbers.

## Part D2: the Commands page (#231, #284)

Open Home (⌘↑ from the quick sheet), then **Commands** (⌘4). The commands from Part A are there, newest first, by day.

| # | Do | You should see | What happened |
| --- | --- | --- | --- |
| 1 | Look at Part A's rows | Each with what you said, what Hyper did (**Task · Call the dentist**, **Ticket · …**) and how it ended: **Done**, **Confirmed** (the ticket), **Undone** (line 2), **Dropped** (line 7's Esc). Line 8's ticket has **Open**, which opens the issue. | |
| 2 | **Done** / **Needs a look** at the top, then search for "dentist" | The filter and the search narrow the list; search ignores accents. | |
| 3 | Click line 1's row | The details sheet: what you said, what Hyper understood, the steps in plain words, **Show details** for the raw call, and timing bars named **Keywords**, **Classifier** (only if no keyword decided) and **Tool call**. | |
| 4 | Change line 1's task in Home → Today (rename it), then **Undo** on its row | **Edited since. Undo anyway?** Press **Undo anyway**: the task is gone and the row says **Undone**. | |
| 5 | Say "Hyper, remind me to buy stamps", wait for the card to go, then **Undo** on its row | The task is gone, the row says **Undone**, and Undo is not offered again. | |
| 6 | Say "Hyper, remind me to post the letter" and press **Esc** while the pill says **Action** | A **Dropped** row, with **Retry**. Press **Retry**: a card asks before anything is saved (**Save**); press **Esc**. The new row says it is a retry. | |
| 7 | Turn **History** off in Settings → Privacy, give one command, then look at the page | The page says nothing you said is kept; the new row has only its label and outcome. Undo works on it until midnight or until HyperMe quits. Turn History back on. | |

## Part E: Settings

1. Settings → AI models → **Voice commands**: Groq and `openai/gpt-oss-20b` are chosen. **Test** passes. Pick OpenAI `gpt-6-luna`, Test, then give one command: it uses Luna (Part C's numbers will be slower). Put Groq back.
2. Under **Tools**, turn off **Change an open task**. "Hyper, move the dentist to Friday" no longer changes it. Turn it back on.
3. Settings → Shortcuts → **Command (hold)**: choose Right Option and restart HyperMe. Hold Right Option and say "remind me to buy bread" (no "Hyper"): a task card. Set it back to **None**.

## Part F (later, with slice 10's runner): the quality score (AC-14)

The 40 invented commands are in `crates/hyperme-quality/sets/commands/commands.json`. Their routes are checked by the tests already. The run that scores their tools against the model, and asks you to judge the fields, comes with slice 10. It will send each sample once to the default Commands model on your Groq key: 40 requests of under 1,000 tokens, under 1 US cent. It passes when every sample takes its route, at least 38 of 40 call the right tool (95%), and you judge the fields right on at least 36 (90%).

## Going back to the installed 0.1 build

The installed 0.1 build stops at launch if `config.toml` holds a setting it doesn't know. Before you open it again, remove the lines listed in [config-rollback.md](../../docs/config-rollback.md). Builds from issue 327 on keep and ignore such settings.

## What to send back

The filled tables (Parts A, B and D2), the outputs of Part C and Part D (with the preview on and off), what you saw in Part E, and anything that surprised you. The session turns them into `docs/results/`, with the date, this Mac and the network.
