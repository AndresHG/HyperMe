# Voice edits: the live check on your Mac

**Slice 5** of [tasks.md](tasks.md), for AC-12, AC-17 and AC-18. About 30 minutes. Everything here stays on your Mac: the timing log holds numbers only, never text.

## Before you start

1. **The build.** HyperMe from `master` at commit `c44a23b` (PR 326) or later, installed with `scripts/bundle-macos.sh`. Quit the running HyperMe first. When it opens, macOS asks for your login password once, to let it read its keys: click **Always Allow**.
2. **The 0.2 preview switch:** Settings → General → turn on **Show advanced**, then Advanced → turn on **0.2 preview**, and restart HyperMe.
3. **The timing log:** Settings → Privacy → turn on **Timing log**.
4. **Accessibility:** if System Settings asks again after the new build, allow HyperMe.
5. In a terminal, in the repository folder, run:

   ```bash
   scripts/measure-voice-edits.sh --start
   ```

How an edit works: select some text, hold fn, say **"Hyper, make this shorter"** (or any change), and let go. The selection is replaced. One ⌘Z brings the original back.

## Part A: one edit in each app (AC-12)

Before you start, copy a word of your own (⌘C), so you can check that your clipboard comes back. Then do **one edit in each app below, in this order**. Pick a paragraph of 20 to 60 words. After each edit, press ⌘Z once, then paste (⌘V) somewhere harmless to see what your clipboard holds.

| # | App | Replaced? | One ⌘Z gives the original? | Clipboard is your word? | Notes |
| --- | --- | --- | --- | --- | --- |
| 1 | TextEdit | | | | |
| 2 | Notes | | | | |
| 3 | Mail (a new draft) | | | | |
| 4 | Safari (a text box, such as a search field or comment box) | | | | |
| 5 | Chrome (the same kind of box) | | | | |
| 6 | Slack (message box) | | | | |
| 7 | VS Code (a text file) | | | | |
| 8 | Google Docs, in Chrome | | | | |
| 9 | Terminal (select text at the prompt) | | | | |

Also try once: select text on a web page that you can't edit. You should get a card with the edited text and a **Copy** button, not a replacement. Press ↵ without typing anything first: the card closes and the edited text is on your clipboard (paste it with ⌘V to check). Do it again and press Esc: the card closes and nothing is copied. If you type before pressing a key, the card says **Click to confirm**, and the keys go to your app.

When you are done, run this and paste its output under the table:

```bash
scripts/measure-voice-edits.sh --each
```

It lists your edits in order (1 = TextEdit, and so on). It shows how each selection was read: `ax` means the app told HyperMe directly; `copy` means HyperMe had to copy it with ⌘C.

## Part B: 30 timed edits (AC-17)

```bash
scripts/measure-voice-edits.sh --start
```

Do 30 edits of up to 100 words each, mixed across the apps above. Use different instructions: shorter, more formal, translate to English or Spanish, turn into a list, fix the grammar. Then run:

```bash
scripts/measure-voice-edits.sh
```

The target: key release to replaced under **1.0 s** typically, and under **1.5 s** for the slowest tenth, when the app answers directly (`ax`). The `copy` path may add up to 150 ms.

## Part C: memory (AC-18)

With the 0.2 preview on, leave HyperMe idle and run `scripts/measure-idle.sh` as for 0.1. Idle memory and CPU should be the same as before, within 1 MB.

## Part D (optional, about 2 US cents): the quality score (AC-9)

With your Groq key in the terminal as `GROQ_API_KEY`, run:

```bash
cargo run --release -p hyperme-quality -- edit --set crates/hyperme-quality/sets/edits --out docs/results/2026-11-30-voice-edits.md
```

It runs 32 invented edits. It writes each selection and result into `crates/hyperme-quality/sets/edits/edit-texts-<date>.md`, which is never committed. Read them, and fill in the "Right?" column of the summary.

## Going back to the installed 0.1 build

The installed 0.1 build stops at launch if `config.toml` holds a setting it doesn't know. Before you open it again, remove the lines listed in [config-rollback.md](../../docs/config-rollback.md). Builds from issue 327 on keep and ignore such settings.

## What to send back

The filled table, the outputs of `--each` and of the last command in Part B, the idle numbers, and anything that surprised you. The session turns them into `docs/results/`, with the date, this Mac and the network.
