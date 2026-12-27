# How we decide: evidence before a choice

How HyperMe chooses a model, a provider, a prompt, an algorithm, a library or an architecture.
The [build path](../CLAUDE.md#the-build-path) says how a change is built and tested; this page
says how the choice inside it is made. The architect and critic gates check it.

It exists because the owner had to ask for the same things again and again: look at the state of
the art, measure against a baseline, try more than one option, avoid bias, bring the whole
picture. The [comparison of 17 December 2026](research/2026-12-17-speech-and-cleanup-providers.md)
did this well; this page makes it the rule instead of one good report.

## How much evidence

The weight follows the cost of being wrong, not the size of the diff.

| Weight | When | What is needed | Where it is written |
| --- | --- | --- | --- |
| **Light** | Easy to undo, inside one module, no budget and no output quality at stake | What was looked for in this repository and outside it, and why this one | One line in the issue |
| **Middle, tuning** | Adjusting an existing prompt, threshold or rule that affects output quality or a budget (any other is light) | Before and after on the set that already scores it, or with no set, on the cases that prompted it and a few ordinary ones: the count, what got better and what got worse. No note, no architect. A paid run still needs his yes. A theme file may ask for more (reply and summary prompts: [the mail theme](themes/mail-calendar-connectors.md)) | The pull request, numbers in `docs/results/` |
| **Middle, building** | A new library, a new module or pattern, an approach other code will copy | A shortlist: the simplest thing that could work, what we already have, and at least one well-kept outside option. For each: source, licence, upkeep, weight. A small trial if it touches a budget | The issue, or the spec's "Prior art and reuse" |
| **Full** | Choosing or replacing a model, a provider or an algorithm whose output the user relies on; the prompt for a new job; an architecture or storage choice that is hard to undo; a change of the default model or provider | Every step below | A note in `docs/research/`, numbers in `docs/results/`, the outcome in the theme file |

A bug fix that restores agreed behaviour needs none of this. Neither does a choice already
decided in `CLAUDE.md`, a spec or a theme file: follow it, and reopen it only with new evidence.

**When it is due.** Before code: the use, the candidates, the baseline and the decision rule. The
numbers are due before the choice becomes the default or is given to the owner to choose; an
option added beside the default, off or selectable, may merge before them if it says so.

## The steps of a full decision

1. **Start from the use.** Who does what, how often, with what input, and what hurts most when it
   goes wrong. Then rank what matters **for this job**: accuracy, time, cost, privacy, weight. The
   order differs by job: catching a command is worth more time than cleaning a dictation is. If
   the owner has not given the order, ask him; do not assume it.
2. **Research first.** What the field uses today, from primary sources, with the date read. Look
   at how the best products do it. Check model names, prices and API shapes in the provider's
   current documentation, never from memory. Say which claims are a vendor's own.
3. **List the candidates.** At least three where the field offers them, always including what we
   have now and the simplest option (often plain code with no model). Do not leave one out in
   silence: name it and say why. A cheap model is tried with its reasoning levels, through the API
   the app would call and not only through a router, before it is called not good enough.
4. **Set the baseline and the reference.** They are two things:
   - the **baseline** is what the app does today, and doing nothing where that makes sense;
   - the **reference** is the best answer we can get with time and cost set aside: the owner's own
     correction, or a strong model checked by a person on a sample.

   A candidate is never the reference, and output that looks good is not a reference until it is
   checked. The reference must measure the same job: text that was transcribed **and** cleaned up
   cannot score transcription alone.
5. **Write the decision rule before the run**: the main measure, the margin that counts, the
   limits no candidate may break, and what happens on a tie. A rule changed after seeing results
   is said to be changed.
6. **Choose the data.** Real examples where they are allowed and make sense, invented ones for
   what is rare. Cover Spanish and English, short and long, easy and bad conditions. Keep apart
   the examples used to tune and the ones used to judge. The owner's real data goes to a provider
   only with his yes for that data and that provider, and never into this repository.
7. **Run it fairly**: same inputs, same settings, same conditions, in mixed order; enough repeats
   to see the variation; failures, refusals and timeouts counted, not dropped. Measure the whole
   path the user waits for, as well as the part being compared.
8. **Check for bias** (the list below), then have the critic read the note in a clean context. The
   architect has read the plan before the run.
9. **Bring the whole picture** (below). Then record the choice, what was rejected and why, and
   what would make us look again.

## Bias: what to check

- **Leaning reference.** Was it made by editing one candidate's output, or by the same model or
  family that judges? Say so, and use a second measure that does not share the lean.
- **Visible names.** A judge, model or person, sees outputs without names and in random order.
- **Too few examples.** Give the count and an interval. If the interval crosses zero, the answer
  is "these examples cannot tell them apart", not a winner. Say how many would be needed.
- **Tuning on the test.** A prompt or threshold adjusted on the judging examples is not proven.
- **Chosen subsets.** A subset picked after seeing the results is a hint, never the headline.
- **First idea.** Write the best case for the option you like least. If everything supports the
  first idea, look once more for what would sink it.
- **Numbers against use.** When the owner says it feels worse than the table shows, the table is
  missing something: find what it does not measure before defending it.

## Performance is part of every choice

Lightness and speed are what set HyperMe apart. Every full choice, and a middle one that can move a budget, says what it costs in
idle memory, idle CPU, time the user waits (median and 90th percentile) and app size, measured on
the built app when it touches a budget (`docs/BUDGETS.md`). Prefer plain code to a model where
plain code is as good. If the well-known library breaks a budget, bring the numbers to the owner
before writing our own.

The answer is also not a monument. Take the smallest thing that does the job, and explain in two
lines what is being built before building tooling or a simulator for it.

## Money and tokens

- Say what a paid run is for and roughly what it costs before it starts; the coordinator holds
  what the owner has already agreed to, in private notes, because it changes.
- The plan of a paid run lists, for each model, which key pays and roughly how much, before the
  owner's yes. `CLAUDE.md`, "Working rules", says what OpenRouter may pay for.
- References, labels and judging can be done by a strong model in a Claude session. The app's own
  keys are for runs where the app's real path, its speed or its cost is what is measured. A
  session says nothing about either of those two.
- Try it on a few examples first, then run the full set.

## What the owner gets

He chooses the default model or provider; any other question follows the classes of the
[decision queue](DECISION_QUEUE.md). Before he is asked about a full choice, he has, in plain words and on one page:

1. what is being decided and what it changes for him;
2. **one table with every candidate and every measure**: quality, time (median and 90th
   percentile), cost per unit and per month at his use, failures; the baseline and the reference
   are rows too;
3. what each measure means, in one line;
4. public benchmarks beside our own, with whose they are and when they were read;
5. what the numbers cannot tell, and what it would take to know;
6. a recommendation with its confidence, against the rule written before the run. "Cannot tell
   yet" is a valid one.

Never three numbers and a pick.

## Before calling it decided

- [ ] The use and the order of what matters are written down
- [ ] Sources are primary and dated
- [ ] The simplest option and today's behaviour are among the candidates
- [ ] The reference is not a candidate, and measures the same job
- [ ] The decision rule was written before the run
- [ ] Counts, intervals and failures are shown
- [ ] The bias list was gone through, and what remains is stated
- [ ] Cost in time, memory and money is in the table
- [ ] The outcome, the rejected options and what would reopen it are in the theme file
