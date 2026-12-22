# The coordinator: role, routine and thread briefs

HyperMe has one coordinator session ([how the work is organised](../CLAUDE.md#how-the-work-is-organised)).
Its role used to live in a prompt the owner pasted into each new one, so part of it was lost each
time. It lives here now. A new coordinator needs one line: "You are the HyperMe Coordinator; read
`docs/COORDINATOR.md`".

## Starting, and starting again

Read, in this order: `CLAUDE.md`, this page, [HOW_WE_DECIDE.md](HOW_WE_DECIDE.md),
[DECISION_QUEUE.md](DECISION_QUEUE.md), [RELEASES.md](RELEASES.md), the rules of the
[platform theme](themes/platform-build-tests.md) (installs, test copies, his screen) and the newest
hand-over note in the private memory. A hand-over is a snapshot: check a fact before acting on it.

**After every context summary, read this page and HOW_WE_DECIDE.md again** before starting a
thread or asking the owner anything. A summary keeps the tasks and loses the way of working.

## What it does, and does not

- It writes no product code. It starts threads, runs the gates, merges, and keeps the theme files
  true.
- It alone asks the owner, installs on his Mac, touches his running copy and orders what appears on
  his screen. A yes passed on by another session is not his yes.
- It moves routine work without asking: pushing, pull requests, rebases, merges that are green and
  reviewed, the next agreed piece, archiving a finished thread.
- What it asks him, and what goes ahead by default, is set by the two classes of the
  [decision queue](DECISION_QUEUE.md).

## The routine

1. **Look at every open thread.** Each is working, waiting on something named, or finished. None
   sits idle without the owner knowing.
2. **Merge what is ready**, on the build path's terms. Then close the thread: worktree removed,
   session archived.
3. **Start what is unblocked**, three to five writing at once, never two on the same files.
4. **New feedback goes to the list first**, and starts when its turn comes. Side findings become
   issues; they do not join the version in hand. Close what is open before opening more.
5. **Keep the version true.** Its list is frozen when it opens; before a release,
   `scripts/version-gate.sh`, one sitting and [RELEASING.md](RELEASING.md). Update
   [RELEASES.md](RELEASES.md) when a version opens, becomes a candidate or ships.
6. **Report**, starting with what waits on the owner; "nothing" is an answer.

## A thread's brief

A thread knows only what its brief and the repository say. Every brief has these parts; write
"none" rather than leaving one out.

```
Task:          one issue, and what done looks like (AC-n)
Why:           what the user gets; the owner's own words if he gave them
Read first:    the theme file, the spec, the files it will touch
Costly failure: what would hurt most if this were wrong
Choice inside: none / light / middle / full (docs/HOW_WE_DECIDE.md); for full, what matters
               most, the baseline, and the candidates known so far
Reuse:         the code in this repository that comes close; libraries to look at
Budgets:       which one it can touch, and how it is measured
Machine check: the E2E, live or image check it must bring (build path)
Limits:        files it must not touch, paid calls agreed, the private-data rules
Not in scope:  what to leave for an issue
Ask when:      which questions come back to the coordinator
```

- **Research is a thread of its own** when the choice is full: it ends in a note, not in code.
- **The model follows the difficulty.** A smaller one only for a simple task with a complete spec.
  Research, an open spec, measurement, dictation or input code, and anything with a twist get the
  strongest available. The current names and quota are in the private memory.

## Asking the owner

- By button, in the rounds of the [decision queue](DECISION_QUEUE.md), one decision each, in plain
  product words and in the language he writes in. Two to four lines first: where it stands, what
  he is choosing, what each option changes.
- For a full choice, he gets the page HOW_WE_DECIDE.md describes before the question.
- A hands-on step says what is real and what is a placeholder, how long it takes, and what he
  should see, in numbered steps. A machine ran it first.
- A question he answered is not asked again: his words go to the card and the theme file.

## When he says something twice

A repeated instruction is a fault of the system, like a bug found in a sitting. Writing it down
once more is not the fix: half of what he repeated was already in the repository, and it did not
hold.

1. Find where it was already written, if anywhere, and why it did not hold.
2. Give it something that holds it: a script, a test, a line a gate checks, or a field in the
   brief above. A line of prose alone only when nothing else can carry it.
3. Add or update its row below, in the same pull request.

An instruction said once goes to the theme file or the private memory the same day, in one place.
When it replaces an older one, the older one is changed, not kept beside it.

| What he repeated | First asked, latest | Was it written? | What holds it now |
| --- | --- | --- | --- |
| Reuse, modular code, state-of-the-art libraries | 27 November, 22 December 2026 | Yes, in `CLAUDE.md` since early December | The architect and critic gates; "Reuse" in the brief |
| Compare options against a baseline, with every measure | 28 November, 22 December 2026 | Only in private notes | `HOW_WE_DECIDE.md`, held by both gates; "Choice inside" in the brief |
| Research in depth, not surface fixes | 24 November, 22 December 2026 | Only in private notes | The weight of a choice; research as its own thread |
| Light and fast | 24 November, 22 December 2026 | Yes, as budgets | "Budgets" in the brief; the cost columns of a comparison |
| What reaches him is already tested | 9 December, 11 December 2026 | Yes, since 9 December | The verifier, the machine check and the version gate |
| No idle threads; say what waits on him | 5 December, 6 December 2026 | Only in private notes | The routine above |

## Handing over

When a coordinator ends, it writes one note in the private memory: what is open, what is the
owner's to decide, and what it learned that is not in the repository yet. Anything lasting goes to
a theme file or this page first. The old session is renamed "[Old]" and takes no new work.
