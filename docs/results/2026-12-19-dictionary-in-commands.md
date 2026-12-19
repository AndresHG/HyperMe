# A personal dictionary in the joined commands call (#1115)

AC-14's re-measure (`docs/results/command-split-real-path.md`) found that with ten dictionary terms,
the joined call missed two Spanish asks in a mail thread on every run. This note looks for the
cause and tries two prompt changes, all within the owner's USD 2 for the measurement.

## The run

- **Date:** 19 December 2026, after AC-14's runs.
- **Machine:** MacBookPro18,3 (Apple M1 Pro, 16 GB, macOS 26.6.2), on Wi-Fi. Run at low priority.
- **Tool:** `spikes/flowbench --split` on master ac0a81c, with the variants below built on top
  of it and not committed. A 300 ms pace, and a hard cap per run (`--cap-usd`).
- **Model:** Claude Haiku 5.5 at "low", joined, the catalogue's scored setup.
- **Cases:**
  - **In a mail thread:** `thread.json`, 60 cases × 3 runs = 180 asks, with the R-1b thread line.
  - **Outside a thread:** `commands.json`, `routing.json` and `wide.json`; the 441 cases left to
    stage 2, run once.
- **Dictionary:** the app's line, built by `dictionary::live`, so the built-in name "Hyper" is always in it.
  - **"Name alone":** "Hyper" only.
  - **"Ten tech terms":** `spikes/flowbench/dictionary-ten.txt`, made-up names plus common tech words.
  - **"Ten neutral names":** ten made-up names with no tech words.
- **Right, reply drafts and the paired test:** as in `docs/results/command-split-real-path.md`.

## The two asks

| Case | Expected | What joined did when it missed |
| --- | --- | --- |
| `w-thr-es-18` (opens a GitHub ticket, with no ticket word in it) | `create_ticket` | `answer`, with the whole ask as the question |
| `w-thr-es-22` (a task for before Monday, with no task keyword in it) | `add_tasks` | `just_dictation` |

## The prompt variants, in a mail thread (180 asks each)

| Prompt | Dictionary | Right | Reply drafts | Misses (case × runs) | p90 (ms) |
| --- | --- | --- | --- | --- | --- |
| Master | Name alone | 180 | 90 / 90 | none | 1,795 |
| Master | Ten tech terms | 174 | 90 / 90 | es-18 ×3, es-22 ×3 | 1,928 |
| A: a sentence saying the list is only for spelling | Ten tech terms | 174 | 90 / 90 | es-18 ×3, es-22 ×1, en-17 ×1, es-16 ×1 | 1,950 |
| B: the dictionary line before the rule for dictation | Ten tech terms | 177 | 90 / 90 | es-18 ×3 | 1,841 |
| B | Name alone | 177 | 90 / 90 | es-18 ×2, en-17 ×1 (invalid call) | 1,834 |
| B | Ten neutral names | 172 | 89 / 90 | es-18 ×3, es-22 ×2, es-2 ×1, es-17 ×1, es-16 ×1 | 1,909 |

**Paired, B against master:**
- With ten tech terms: 3 asks right only with B, 0 only with master (p = 0.25).
- With the name alone: 0 asks right only with B, 3 only with master (p = 0.25).

**What it shows:**
- **Neither variant is a fix.** A changes nothing. B gains three asks with ten terms but loses three with the name alone.
- **The pull is not the tech words.** Neutral names pull at least as much (172).
- **The pull is not where the line sits.** B moves the line and es-18 still misses.
- **Any list of names tips the same few Spanish asks.** None of them holds a ticket or task keyword.
- **The effect is small at this size.** Every comparison here is between 172 and 180 of 180. Only master's own two runs differ at p < 0.05 (p = 0.031, in AC-14's note).
- **Nothing was changed.** The prompt stays as it is on master.

## Outside a mail thread, ten tech terms (441 asks, run once)

| Run | Right / 441 | p90 (ms) |
| --- | --- | --- |
| Catalogue run, 18 December (no dictionary line), run 1 | 415 | 2,028 (all three runs) |
| AC-14, 19 December (name alone), run 1 | 416 | 1,948 (all three runs) |
| This run (ten tech terms) | 419 | 1,921 |

**Paired, ten terms against each:**
- Against the catalogue run: 3 asks right only in it, 7 only with ten terms (p = 0.34).
- Against AC-14's run: 2 asks right only in it, 5 only with ten terms (p = 0.45).

**What it shows:** outside a thread, ten terms do not make commands worse.

## Spend

| Run | USD |
| --- | --- |
| AC-14 (`docs/results/command-split-real-path.md`) | 0.6863 |
| A, ten tech terms | 0.0708 |
| B, ten tech terms | 0.0684 |
| B, name alone | 0.0681 |
| B, ten neutral names | 0.0700 |
| Outside a thread, ten tech terms, run once | 0.1802 |
| **Total of the owner's USD 2** | **1.1438** |

Spend is at the catalogue's list prices.
