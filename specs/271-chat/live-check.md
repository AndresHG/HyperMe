# Chat: the live check on your Mac

**Slice 6** of [tasks.md](tasks.md) (#315), for AC-13 and the card keys on the answer card.
About 25 minutes, and a few US cents of answers on your own key. Everything measured stays on
your Mac: traces hold numbers and model names only, never your questions or the answers.

## Before you start

1. **The build.** HyperMe from `master` at commit `aee6abc` or later (it has card keys, the answer
   card, the Chat page, and PR 363's ⌘R and Esc fixes), installed with `scripts/bundle-macos.sh`. Quit the running HyperMe
   first. When it opens, macOS asks for your login password once to let it read its keys: click
   **Always Allow**.
2. **The 0.2 preview switch:** Settings → General → turn on **Show advanced**, then Advanced →
   turn on **0.2 preview**, and restart HyperMe. The 0.2 preview row is gone (#497): skip this step.
3. **Keep timing traces** stays on (Settings → Privacy, on by default): the script reads them.
4. **Accessibility:** if System Settings asks again after the new build, allow HyperMe. Card keys
   need it.
5. In a terminal, in the repository folder, run:

   ```bash
   scripts/measure-questions.sh --start
   ```

How a question works: hold fn, say **"Hyper, what is the capital of Peru?"** (or any question),
and let go. The pill says "Question", then the answer card rises from it with the answer
streaming in. ↵ copies it, ⌘↵ pastes it where you were typing, ⌘O opens it in Chat, ⌘R asks
again, Esc closes it. If you type in your app first, the card says **Click to confirm** and the
keys go to your app.

## Part A: the card (about 11 questions)

| # | Try | Expected | OK? | Notes |
| --- | --- | --- | --- | --- |
| 1 | "Hyper, what's on today?" | The day card (your tasks and meetings), at once, no model | | |
| 2 | "Hyper, what's the capital of Peru?" then ↵ | Copied; the card closes; ⌘V pastes the answer | | |
| 3 | A question in TextEdit, then ⌘↵ | Pasted into TextEdit at the cursor; your clipboard is back after | | |
| 4 | A question in TextEdit, click into Notes, then the card's Paste | Not pasted: copied, and the card says another app is in front | | |
| 5 | A question, then within 30 s "Hyper, and of Chile?" | The same thread continues (check in Chat) | | |
| 6 | A question, then a plain dictation (no "Hyper") while the card shows | Pasted as usual; the card closes | | |
| 7 | A long question ("Hyper, list ten things to pack for a trip") | Four lines and "More in Chat ⌘O"; ⌘O opens Home at Chat | | |
| 8 | A question, then Esc while it streams | The card closes; the question is in Chat as cancelled, not in History | | |
| 9 | A question, then type a few letters in your app, then ↵ | ↵ goes to your app; the card says "Click to confirm" | | |
| 10 | Turn off Wi-Fi, ask a question | "Took too long" or the provider unreachable, with Retry and Paste as text | | |
| 11 | A question, then ⌘R; then turn off Wi-Fi and ⌘R again | The first ⌘R streams a new answer and Chat keeps only it; the second fails and Chat still shows the last answer | | |

## Part B: Chat in Home

Open Home (⌘↑ from the quick sheet), then Chat (⌘2). Check: your questions are there by day,
newest first; search finds one by a word, without accents; a follow-up typed in the field streams
its answer; Regenerate and Switch model… give a new answer; Delete asks once and removes the
thread. Turn off **Keep chats** in Privacy: Chat says "Chats are not kept". Turn it back on.

## Part C: 30 timed questions (AC-13)

```bash
scripts/measure-questions.sh --start
```

Ask 30 spoken questions, in Spanish and English, short and long, in any apps. Close each card
(Esc or ↵) before the next. Then run:

```bash
scripts/measure-questions.sh
scripts/measure-questions.sh --each
```

The target: key release to the answer's first word under **1.5 s** at the median.

## Part D: memory

With the 0.2 preview on and Chat used, leave HyperMe idle with Home closed and run
`scripts/measure-idle.sh` as for 0.1. Idle memory should be the same as before within 1 MB, and
idle CPU near 0%: no card holds keys, so no key tap exists.

## Going back to the installed 0.1 build

Before you open an older build again, remove the lines listed in
[config-rollback.md](../../docs/config-rollback.md) (`keep_chats`, `chats_retention_days`,
`[answers]`, `[commands.day]` and any others this build wrote).

## What to send back

The filled table, the outputs of the two commands in Part C, the idle numbers, and anything that
surprised you. The session turns them into `docs/results/`, with the date, this Mac and the
network.
