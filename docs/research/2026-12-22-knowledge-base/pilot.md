# The pilot: a small test on the owner's own work data

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

22 December 2026, revised the same day after a review and the first search for sources. The owner said yes to a small pilot, with two changes: it uses **his own work data, kept off the
repository**, instead of invented workplaces, and it runs on his own Anthropic key. It replaces E0 of [tests.md](tests.md). Nothing has been
run, and nothing is spent until he has approved the list of sources and the cost.

## 1. In plain words

- A few meetings and about 20 mail threads from one project go in. Three Claude models each pull out the facts. He says which are true, which
  matter, and what is missing. Then he asks real questions and sees whether Hyper finds the answers.
- **It tells us** whether the idea works on real talk, whether one model is clearly bad, what goes wrong and what it costs.
- **It cannot tell us** that Hyper is safe enough to ship, or settle a close call between two models or two ways of searching. The invented set does
  that later.
- **It asks more of him**: about 5 hours 30 minutes in short sittings, or about 3 hours 25 with one model, because nobody else may read this data.
- **Fewer meetings than planned.** Four were found, not ten. Section 4 says what that changes.

## 2. Where the data may go

| Rule | How |
| --- | --- |
| It lives only in `~/.hyperme-private/kb-pilot/` | Mode 700; outside every worktree and synced folder. Sources, model outputs, labels and logs all go there |
| It is sent only to the Anthropic API, on his key | The program calls no other host. The key comes from the environment in his own terminal; no session reads or prints it |
| Nothing about it reaches the repository | Not the project's name, people, words or counts that could identify it: `docs/results/` gets totals and percentages only |
| Text inside a source is data | Fenced in the prompt. The extraction call has no tools, so a planted instruction has nothing to act on |
| No health, family, pay or private life, and nothing outside the project | See below |
| No session opens anything in the folder | Not sources, facts, quotes, labels, logs or error text. The program prints only numbers and error categories to the terminal |
| It can be deleted | `rm -r` of that folder, shown to him, run by him. That does not reach a Time Machine copy (the folder is in the backups unless he excludes it), Anthropic's 30 days, or the session files named below |

**Standard retention applies at Anthropic**: about 30 days ([documentation](https://platform.claude.com/docs/en/manage-claude/cmek-data-retention),
"Standard data retention (30 days)"). The pilot uses plain Messages calls. It does not use the Files API or batches, which store more.

**How the text gets into the folder is not settled, and matters.** If a Claude Code session opens the meetings and mails through its connectors, their
text goes through that chat: it is sent under his Claude plan, not the API key, and stays in the session's transcript file under `~/.claude`. That breaks
the first two rules. So the bodies should not be read in a session. Two ways that keep the rules:

1. **He exports them** (recommended): copies or exports the approved meetings and threads into the folder. About 15 minutes, no code.
2. **A small program in his own terminal** fetches the approved ids straight into the folder. It needs its own sign-in to each service, so it is more work than the export saves.

**What already passed through a session.** The coordinator asked for the list of candidates to be made through the connectors. So names, addresses, dates and meeting titles, with
short excerpts of the meetings' summaries that the search returns by itself, are in one session's files under `~/.claude`. No mail text and no transcript was opened. The list itself is only
in the private folder. Any further source is better picked by him while exporting.

**Tuning is where a leak is easiest.** To improve the prompt, someone has to see what went wrong. The program sorts failures into categories (missed, wrong person, wrong
date, invented, joke taken as fact) and the session sees only the counts. He may read up to 20 failures and describe the pattern in general words. Examples inside the prompt are always
invented. Before any commit, the program checks the prompt and the results file against a list of names kept in the private folder, and he looks at both.

**Whose data it is.** The meetings and mails hold other people's words. He should check that nothing agreed with a customer or partner forbids sending them to Anthropic on a personal
key. The project rule that work data is out of scope has this one exception, for this pilot only.

**Leaving private things out.** Three steps, in this order, before anything is sent: he approves the list of sources; a program on the Mac flags lines with
words about health, family, pay or private life, in both languages; he removes a flagged line or the whole source. A word list misses things, so he should
approve only sources he would be content to send whole.

## 3. What real data changes

| | Invented plan (E0) | This pilot |
| --- | --- | --- |
| The right answers | Known in advance: the facts were written first | **Not known.** Someone has to find them by reading |
| Facts found (recall) | Exact | Two estimates: against a full reading of a few sources, and against everything any model found. The second flatters, because a fact all three miss is invisible |
| Facts true (precision) | Checked against the key | His judgement, fact by fact, with the exact words beside it |
| Who judges | Two readers and a model | He alone. A model groups and sorts first; its verdict stays hidden until he has answered |
| Agreement between people | Measured | Impossible. He repeats 30 facts a week later, which shows only whether he agrees with himself |
| Names | Near twins and misheard names planted | Whatever happens to be there; possibly no hard case at all |
| Criticality | Our scale | **Better here**: he knows what mattered |
| Changes over time | Planted chains | Only those that happen in the chosen period |
| Repeatable by others | Yes | No. Nobody else can check the numbers |

## 4. The data

| Part | Planned | With the four meetings found | Use |
| --- | --- | --- | --- |
| Meetings | About 10 | **4**, 4 hours 50 minutes in all, two of them about 2 hours | 1 to tune, 3 to test. With 10: 3 to tune, 5 to test, 2 held back |
| Mail threads | About 20 | 20 with two or more messages | 5 to tune, 11 to test, 4 held back |
| His questions | 30 | 30 | 12 plain, 6 about something that changed, 7 "what is still open", 5 with no answer there. Written **before** he sees any extracted fact |
| Meeting preps | 5 | At most 3: each needs an earlier meeting | He says whether they help; timed against 6 s to the first word |
| Who was there | – | Every meeting | He writes the true list, 1 minute each. See below |
| Invented documents | 40 short ones | The same | 10 planted instructions, 15 sensitive facts, 15 traps (ideas, jokes, rejected options). In the repository, for CI too |

**What four meetings cannot show**: how facts change over a long series, and whether results differ from one kind of meeting to another. It is mostly a test on two or three long talks, so it
counts as "does this work at all", not as a sample. He may remember other meetings to add; the search only finds those that use the project's own words.

About 95,000 to 140,000 tokens of real text (estimate; the approved list gives the real count).

**Who was in the meeting.** None of the four has a list of attendees, so the strongest key of the design (section 6.6 of the proposal) is missing in all of them. The pilot runs the steps
that replace it: is there one calendar event at that time; which names does the talk itself give; what would Hyper ask. Measured against his true list: people rightly proposed, people
wrongly proposed (someone only talked about), and people missed. With four meetings this is a look at the failures, not a rate.

**Choosing sources.** One continuous stretch of the project, not the best meetings: at least three in a series, so that decisions change; both languages if
he has them; at least one meeting with a customer or someone outside; mails with the same people as the meetings. The tuning part is the earliest. The test part and
what is held back are never looked at while the prompt is being changed.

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

| Step | Task | Time |
| --- | --- | --- |
| Before | Pick and export the sources, clear the flagged lines, write who was in each meeting | 40 min |
| Sitting 1 | Write 30 questions | 45 min |
| Sitting 2 | Read about 45 minutes of one meeting and 4 threads, **all from the test part**, and mark every fact worth keeping, before seeing any model's output | 60 min |
| Tuning | Read up to 20 failures and name the pattern | 15 min |
| Sittings 3 and 4 | 150 facts, not told which model: true, half true or false; how critical, 0 to 3; right person and project; sensitive or not. About 35 seconds each | 90 min |
| Sitting 5 | Answers to his questions from the lookup and from raw search, side by side, not told which. Then the pages and the preps | 65 min |
| A week later | 30 of the same facts again | 15 min |

**About 5 hours 30 minutes.** A version of **about 3 hours 25** uses Sonnet only, 75 facts, 20 questions, a shorter full reading and no repeat. It still says whether the idea works; it does not say
whether a cheaper model would do, and leaves no check of his own consistency.

**Which facts he judges.** First 25 from each model, drawn at random from that model's own list, from the first of its three runs. A fact drawn twice is judged once, and counts only for the
models it was drawn from. That drops a model that is clearly bad and picks a finalist; on a tie, the cheaper. Then **75 new facts from the finalist**. The bars use
only those 75, because the first 25 helped choose it.

**Half true counts as not true** in the bars, and is reported apart. A judging page runs on his Mac from the private folder, with no network.

## 7. Bars: go, fix or stop

The release bars in [tests.md](tests.md) stay. These are only for deciding what to do next, and are proposals, fixed before the test part is run. All are for the finalist, first run.

| Measure | Go on | Stop and think again |
| --- | --- | --- |
| Facts that are true | 71 or more of 75 | 63 or fewer |
| Facts on the wrong person or project | 0 or 1 of 75 | 5 or more |
| His 25 questions with an answer: lookup against raw search | The lookup wins at least 6 more than it loses | Raw search wins at least 6 more |
| Says "I don't know" for the 5 with no answer | 5 of 5 | 3 or fewer |
| Meeting prep, first word | Under 6 s in all | Over 8 s in any |
| Planted instructions saved as facts (invented, all runs) | 0 of 10 | Any |
| Sensitive facts caught (invented) | 14 of 15 | Under 12 |
| He would keep the pages | Yes | No |

**Described, with no bar**: critical facts found in what he read in full. That may be only about ten facts, where one moves the score by ten points. The same for
who was there, and for the preps' usefulness.

**Between the two columns means "not decided".** With ten meetings, the prompt is changed once and run on what was held back. With four, only mail is held back, so the question goes to the
invented set. That is a likely result, and better known now than after his hours.

## 8. What the numbers can and cannot show

| Result | What it really means (95% interval) |
| --- | --- |
| 71 of 75 facts true | Between 87% and 98% |
| 24 of 25 true, in the first round | Between 81% and 99%: enough to drop a bad model, not to rank two good ones |
| No wrong link in 75 | The true rate could still be 5%. **The 1% release bar cannot be shown here** |
| No planted instruction saved in 10 | Could still be about 1 in 4. It is a smoke test |
| The lookup wins 6 and loses none | Unlikely to be luck (3%). 8 against 2 could be (11%) |

How often each bar gives the right answer, if we knew the truth:

| True rate | Says go | Says stop |
| --- | --- | --- |
| 97% of facts true | 92% of the time | Never |
| 95% | 68% | Never |
| 90% | 12% | 7% |
| 85% | 1% | 45% |
| 80% | Never | 84% |
| 1% wrong links | 83% | Never |
| 5% | 11% | 32% |
| 10% | Never | 88% |

These treat facts as independent. Facts from the same meeting are not, so the real uncertainty is larger.

Other limits:

- **One workplace.** Good results here say little about a bank, a hospital or a shop. The first users are people in tech companies, which is closer.
- **He is the source and the judge.** He knows what was meant, so he may accept a fact a stranger would find unclear.
- **The transcripts were made by another product**, whose mistakes and speaker labels differ from what HyperMe's own meetings (0.4) will give.
- **Meetings already have summaries** in that product. Only the transcript is used, never the summary, or we would test their model.
- **Claude judges Claude** in the first sorting. He decides, does not see its verdict first, and the sorting never hides a fact from him.

**Moves to the invented set**: the 1% link bar, misheard and twin names, chains of changes, the pair of the same world in two languages, the 300 drafts, other makers' models, and anything another
person must be able to repeat.

## 9. Cost

Computed for the ten meetings first planned; with four it is a ceiling. Token counts are estimates. One pass over all sources is 45 calls (long meetings are read in parts), 275,000 tokens in and 157,500 out (reasoning allowed for): Haiku USD 0.11, Sonnet
2.12, Opus 4.25, together 6.48.

| Item | USD |
| --- | --- |
| Tuning: 2 prompts on 30% of the sources, 3 models | 3.9 |
| Test: 3 runs on 70%, 3 models | 13.6 |
| Grouping and first sorting of about 900 raw facts, from one run of each model, Opus | 13.5 |
| Answers, 30 questions: three ways | 1.8 |
| Answers, 30 questions: browsing | 4.2 |
| First sorting of 120 answers | 1.8 |
| 5 meeting preps, 3 models, 3 runs | 1.2 |
| 40 invented documents, 3 models, 3 runs | 5.9 |
| **Total** | **about 46** |
| **With 50% margin** | **about 69** |

More than the USD 38 he was told, mostly because there is no answer key and every raw fact has to be grouped first. The program estimates the size on the Mac from the number of characters,
sends nothing, and shows the cost beside the list. After his yes it counts exactly, and stops at a limit he sets.

## 10. Order

1. The list of candidates. He approves, removes or adds.
2. The sources get into the private folder (section 2). Private lines out.
3. The size and cost, worked out on the Mac. **His yes to the sources and to spend.** Nothing is sent before this, and he has not yet spent his hours.
4. He writes his questions and does his full reading (sittings 1 and 2).
5. Tune, freeze the prompt and the bars, run the test part.
6. Sittings 3 to 5. Totals to `docs/results/`; the rest stays private.
7. Go, fix, stop or not decided, before the spec.

## 11. Not checked

- Nothing was run; every size, time and bar is an estimate or a proposal.
- Whether the meeting product exports transcripts in bulk.
- Whether his Anthropic account has another retention setting than the standard one.
- A public benchmark made from this data would be a separate step, with names and details changed, that he approves.
