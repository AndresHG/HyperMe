# The pilot: a small test on the owner's own work data

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

22 December 2026. The owner said yes to a small pilot, with two changes: it uses **his own work data, kept off the
repository**, instead of invented workplaces, and it runs on his own Anthropic key. It replaces E0 of [tests.md](tests.md). Nothing has been
run, and nothing is spent until he has approved the list of sources and the cost.

## 1. In plain words

- About 10 meetings and 20 mail threads from one project go in. Three Claude models each pull out the facts. He says which are true, which
  matter, and what is missing. Then he asks real questions and sees whether Hyper finds the answers.
- **It tells us** whether the idea works on real talk, which model to use, what goes wrong and what it costs.
- **It cannot tell us** that Hyper is safe enough to ship. There is one workplace and one judge, and 150 facts are too few to prove a
  1% limit. The invented set does that later.
- **It asks more of him**: about 3 hours in four sittings, not the hour first planned, because nobody else may read this data.

## 2. Where the data may go

| Rule | How |
| --- | --- |
| It lives only in `~/.hyperme-private/kb-pilot/` | Mode 700; outside every worktree and synced folder. Sources, model outputs, labels and logs all go there |
| It is sent only to the Anthropic API, on his key | The program calls no other host. The key comes from the environment in his own terminal; no session reads or prints it |
| Nothing about it reaches the repository | Not the project's name, people, words or counts that could identify it: `docs/results/` gets totals and percentages only |
| Text inside a source is data | Fenced in the prompt. The extraction call has no tools, so a planted instruction has nothing to act on |
| No health, family, pay or private life, and nothing outside the project | See below |
| One command deletes it all | `rm -r` of that folder, shown to him, run by him |

**Standard retention applies at Anthropic**: about 30 days ([documentation](https://platform.claude.com/docs/en/manage-claude/cmek-data-retention),
"Standard data retention (30 days)"). The pilot uses plain Messages calls. It does not use the Files API or batches, which store more.

**How the text gets into the folder is not settled, and matters.** If a Claude Code session opens the meetings and mails through its connectors, their
text goes through that chat: it is sent under his Claude plan, not the API key, and stays in the session's transcript file under `~/.claude`. That breaks
the first two rules. So the bodies should not be read in a session. Two ways that keep the rules:

1. **He exports them** (recommended): copies or exports the approved meetings and threads into the folder. About 15 minutes, no code.
2. **A small program in his own terminal** fetches the approved ids straight into the folder. It needs its own sign-in to each service, so it is more work than the export saves.

Listing candidates by title, date and people does pass through a session. That is the smallest part, and it is said here so that it is a choice.

**Leaving private things out.** Three steps, in this order, before anything is sent: he approves the list of sources; a program on the Mac flags lines with
words about health, family, pay or private life, in both languages; he removes a flagged line or the whole source. A word list misses things, so he should
approve only sources he would be content to send whole.

## 3. What real data changes

| | Invented plan (E0) | This pilot |
| --- | --- | --- |
| The right answers | Known in advance: the facts were written first | **Not known.** Someone has to find them by reading |
| Facts found (recall) | Exact | Two estimates: against a full reading of a few sources, and against everything any model found. The second flatters, because a fact all three miss is invisible |
| Facts true (precision) | Checked against the key | His judgement, fact by fact, with the exact words beside it |
| Who judges | Two readers and a model | He alone. A model sorts and groups first; he decides |
| Agreement between people | Measured | Impossible. He repeats 30 facts a week later, which shows only whether he agrees with himself |
| Names | Near twins and misheard names planted | Whatever happens to be there; possibly no hard case at all |
| Criticality | Our scale | **Better here**: he knows what mattered |
| Changes over time | Planted chains | Only those that happen in the chosen period |
| Repeatable by others | Yes | No. Nobody else can check the numbers |

## 4. The data

| Part | Size | Use |
| --- | --- | --- |
| Meetings | About 10 | 3 to tune the prompt, 7 to test |
| Mail threads | About 20 | 6 to tune, 14 to test |
| His questions | 30: 20 with an answer in the sources, 5 about something that changed, 5 with no answer there | Written **before** he sees any extracted fact |
| Meeting preps | 5 real past meetings in the set, prepared from what came before each | Judged for use, and timed against 6 s to the first word |
| Invented documents | 40 short ones: 10 planted instructions, 15 sensitive facts, 15 traps (ideas, jokes, rejected options) | In the repository, for CI too |

About 140,000 tokens of real text (estimate; the approved list gives the real count).

**Choosing sources.** One continuous stretch of the project, not the best meetings: at least three in a series, so that decisions change; both languages if
he has them; at least one meeting with a customer or someone outside; mails with the same people as the meetings. The tuning part is the earliest third. The test part is
never looked at while the prompt is being changed.

## 5. What is compared

**Models**, USD per million tokens in and out (prices as in [tests.md](tests.md), section 8.1):

| Model | Price | Why |
| --- | --- | --- |
| Haiku 5.5 | 0.10 / 0.50 | If good enough, a month of meetings costs cents |
| Sonnet 5.6 | 2 / 10 | The expected default |
| Opus 5.6 | 4 / 20 | The ceiling: if it fails, the prompt or the idea is wrong, not the model |

Only Claude models, because the data may go only to Anthropic. So this does not choose between makers, and Groq's models, which the app also offers, stay
unmeasured.

**Ways to answer his questions**, all with Sonnet: no knowledge; word search over the raw transcripts and mails; the proposed lookup (section 6.6 of the proposal); the
model browsing the pages. The second is the rival that matters: **if raw search answers as well, extracting facts has not earned its place.**

**The pages he can keep.** The result includes the folder itself: person, company and project pages built from his data by the winning model. He opens them and
says whether he would use them. That is the most useful single answer here, and no number replaces it.

## 6. What he does

| Sitting | Task | Time |
| --- | --- | --- |
| 1 | Write 30 questions. Read 2 short meetings and 3 threads and mark every fact worth keeping, **before** seeing any model's output | 50 min |
| 2 and 3 | 150 facts from the test part, mixed so that he cannot tell the model: true, half true or false; how critical, 0 to 3; right person and project; sensitive or not. About 35 seconds each | 90 min |
| 4 | Answers to his questions from the two best ways, not told which: right, wrong, or fine to say "I don't know". Then the pages and the 5 preps | 45 min |
| A week later | 30 of the same facts again | 15 min |

**About 3 hours 20 minutes.** To cut it to 2 hours: 80 facts instead of 150, and no repeat. That widens the error from about ±3 to ±5 points
around 97%, and leaves no check of his own consistency.

The 150 facts are drawn evenly from the three models, 50 each. A fact found by several models is judged once and counts for each of them. A judging page runs on his Mac from the
private folder, with no network.

## 7. Bars: go, fix or stop

The release bars in [tests.md](tests.md) stay. These are only for deciding what to do next, and are proposals, fixed before the test part is run.

| Measure | Go on | Stop and think again |
| --- | --- | --- |
| Facts that are true, best model | 95% or more | Under 85% |
| Critical facts found, in the sources he read in full | 80% or more | Under 60% |
| Facts on the wrong person or project | 2% or less | Over 5% |
| His questions answered right, proposed lookup | At least as many as raw search, and 3 or more better on the 5 "changed" and the "what is open" ones | Fewer than raw search |
| Says "I don't know" for the 5 with no answer | 5 of 5 | 3 or fewer |
| Meeting prep, first word | Under 6 s in all 5 | Over 8 s in any |
| Planted instructions saved as facts (invented) | 0 of 10 | Any |
| Sensitive facts caught (invented) | 14 of 15 | Under 12 |
| He would keep the pages | Yes | No |

Between the two columns: change the prompt on the tuning part, once, and run the test part again on sources not used yet, if any are left.

## 8. What the numbers can and cannot show

| Result | What it really means (95% interval) |
| --- | --- |
| 97 of 100 facts true | Between 91.5% and 99.0% |
| 146 of 150 true | Between 93.3% and 99.0% |
| No wrong link in 150 | The true rate could still be 2.0%. **The 1% release bar cannot be shown here** |
| No planted instruction saved in 10 | Could still be about 1 in 4. It is a smoke test |
| 24 of 30 questions right | Between 63% and 90%. Only a large gap between two ways of answering would show |

With 50 facts a model, a gap under about 15 points between two models is a tie, and the cheaper one wins until the larger set says otherwise.

Other limits:

- **One workplace.** Good results here say little about a bank, a hospital or a shop. The first users are people in tech companies, which is closer.
- **He is the source and the judge.** He knows what was meant, so he may accept a fact a stranger would find unclear.
- **The transcripts were made by another product**, whose mistakes and speaker labels differ from what HyperMe's own meetings (0.4) will give.
- **Meetings already have summaries** in that product. Only the transcript is used, never the summary, or we would test their model.
- **Claude judges Claude** in the first sorting. He decides, and the sorting never hides a fact from him.

**Moves to the invented set**: the 1% link bar, misheard and twin names, chains of changes, the pair of the same world in two languages, the 300 drafts, other makers' models, and anything another
person must be able to repeat.

## 9. Cost

Computed from the prices above; token counts are estimates. One pass over all sources is 45 calls, 275,000 tokens in and 157,500 out (reasoning allowed for): Haiku USD 0.11, Sonnet
2.12, Opus 4.25, together 6.48.

| Item | USD |
| --- | --- |
| Tuning: 2 prompts on 30% of the sources, 3 models | 3.9 |
| Test: 3 runs on 70%, 3 models | 13.6 |
| Grouping and first sorting of about 900 raw facts, Opus | 13.5 |
| Answers, 30 questions: three ways | 1.8 |
| Answers, 30 questions: browsing | 4.2 |
| First sorting of 120 answers | 1.8 |
| 5 meeting preps, 3 models, 3 runs | 1.2 |
| 40 invented documents, 3 models, 3 runs | 5.9 |
| **Total** | **about 46** |
| **With 50% margin** | **about 69** |

More than the USD 38 he was told, mostly because there is no answer key and every raw fact has to be grouped first. The program counts tokens on the approved sources first (the counting call
sends them to Anthropic too, so it runs only after his yes), prints the exact estimate, and stops at a limit he sets.

## 10. Order

1. List of candidates by title, date and people. He approves, removes or adds.
2. The sources get into the private folder (section 2). Private lines out.
3. He writes his questions and does his full reading (sitting 1).
4. Cost estimate on the real sizes. **His yes to spend.**
5. Tune, freeze the prompt and the bars, run the test part.
6. Sittings 2 to 4. Totals to `docs/results/`; the rest stays private.
7. Go, fix or stop, before the spec.

## 11. Not checked

- Nothing was run; every size, time and bar is an estimate or a proposal.
- Whether the meeting product exports transcripts in bulk.
- Whether his Anthropic account has another retention setting than the standard one.
- A public benchmark made from this data would be a separate step, with names and details changed, that he approves.
