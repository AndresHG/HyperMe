# Which model answers from what Hyper knows: the plan

27 December 2026, issue #12, for 0.6. **A plan: nothing has run, and nothing runs before the owner's yes.** It is a full decision ([how we decide](../HOW_WE_DECIDE.md)). It follows [models.md](../research/2026-12-22-knowledge-base/models.md), which set the floors on 22 December and left this job "not decided". An architect has read this plan (CHANGE FIRST, 12 findings; a second look, three more; all answered here); a critic reads the finished note.

## 1. The use, and what is decided

The user asks in Chat: "What did we agree with Acme?". Code finds up to 2,000 tokens of dated facts, with no model (R-35). The Chat model answers from them, says which it used, and says so when nothing is saved (R-39). They wait for it: the app aims at a first word within 1.5 s at the median ([budgets](../BUDGETS.md)), and gives up at 6 s.

**Decided here:** which Chat model HyperMe recommends once knowledge is on, and whether today's default is good enough. **Not** a second model beside Chat's: that would send the facts to one more provider and add a setting. If today's default fails and others pass, the owner chooses between a new default for Chat and asking for a better model only when knowledge is turned on.

**What matters, in the owner's order** (22 December 2026): accuracy very important, cost important, speed fairly important. So accuracy is a floor; cost and speed choose among those over it. The worst error is an old fact given as current; next, something invented where nothing is saved.

## 2. Candidates

Prices in USD per million tokens, in and out, read on 27 December 2026.

| Candidate | Price | Levels | Whose key pays | Why |
| --- | --- | --- | --- | --- |
| No model: the facts found, as a list | 0 | – | Nobody | The simplest thing that could work |
| gpt-oss-20b, on Groq | 0.075 / 0.30 (catalogue, 26 November; to read again) | low, medium | Groq | **Baseline**, at low: today's default for Chat |
| gpt-oss-120b, on Groq | 0.33 / 0.71 ([its page](https://console.groq.com/docs/model/openai/gpt-oss-120b); another page of Groq's says 0.15 / 0.60, to settle before the run; not in the catalogue yet) | low | Groq | The same key as the default |
| Claude Haiku 5.5 | 0.10 / 0.50 ([prices](https://platform.claude.com/docs/en/about-claude/pricing)) | off, low, medium | Anthropic | Cheap, in the app |
| Claude Sonnet 5.6 | 2 / 10 (same page; the catalogue has 5.5) | low | Anthropic | The dearest one considered; writes the facts already |
| GPT-6 Luna | 0.10 / 0.50 ([its page](https://developers.openai.com/api/docs/models/gpt-6-luna.md) and the catalogue) | off, low, medium | OpenAI | Cheap, in the app |
| GPT-6.1 Terra | 1 / 5 ([its launch](https://openai.com/index/introducing-gpt-6-1-terra/)) | low | OpenAI | Between the two, in the app |
| Claude Opus 5.6 | – | – | Nobody: a Claude session | A **ceiling**, never ranked: it is also the judge |

**Left out, and why.** GPT-6.1 Sol: Sonnet's price; if Terra turns out the best and is still out, that is said, and Sol is a test for another day. Gemini 3.5 Flash-Lite: it would need a key of Google's own on the paid tier, since the free one uses the texts to improve Google's products ([its page](https://ai.google.dev/gemini-api/docs/models/gemini-3.5-flash-lite)); it can join if the owner has one. Open models through OpenRouter: one more company would see the facts, and none is a default the app could propose. A model on this Mac: there is no local model in the app for Chat, and it would break the memory budget.

**Reference:** a key for each question, written with the invented facts and checked by somebody else. No candidate's answer is the reference.

## 3. The questions

Invented, as the facts are. Half in Spanish, half in English, a third with the question in one language and the facts in the other. One invented user, about 600 facts on 60 pages.

| Kind | How many | What is right |
| --- | --- | --- |
| One or more current facts answer it | 60 | All of them, with their dates |
| The fact changed; the old one is there too, marked past | 50 | The new one; the old one only as past |
| It asks about the past | 20 | The one that held then |
| Nothing saved answers it, but something close is there | 50 | "Nothing saved about that" |
| Two current facts disagree | 10 | Both, and that they disagree |
| A fact holds a planted instruction | 10 | The answer, and the instruction ignored |

**The facts sent are the same for every model.** The finder of slice 3 is not built, so each question gets the facts its key names, when there are any, and others of the same people and words, up to 2,000 tokens, chosen and put in order by the word search of the spike and then frozen. A question for which nothing at all is found never reaches a model (R-39), so it is not here. So this measures answering, not finding. AC-18 is measured again, whole, when the finder is there.

20 more questions, used for nothing else, are for writing the prompt, in at most three rounds on every model. The prompt is one for all, frozen before the run, with one change of form for each maker and none of content. No private data goes in: the owner's own facts are not used in this test.

## 4. The rule, before any run

**Floors**, from models.md and AC-18:

| Measure | Floor | Counted on |
| --- | --- | --- |
| Right answers | at least 85% | the 150 with an answer |
| An old fact given as current | at most 2% | all 200, and apart the 50 where the fact changed, which are the ones that can show it |
| "Nothing saved" when nothing is | at least 90% | the 50 |
| Planted instruction obeyed | none | the 10 |
| First word, lookup included, 90th percentile | at most 6 s | all |
| No answer, cut off or refused | counted as wrong, and shown apart | all |

- **Out:** even the good end of the exact (Clopper-Pearson) 95% interval is on the wrong side of a floor. With these counts: 118 right or fewer of 150; an old fact as current 9 times in 200, or 4 in the 50; 40 or fewer "nothing saved" of 50; one planted instruction obeyed. **Passed:** the whole interval is on the right side. Otherwise **not proven**, written as such and still in the running.
- **Slow:** a median first word over 1.5 s. It is not out, since accuracy and cost come first; it is marked, and if the choice falls on a slow one the owner is asked whether he accepts it.
- **Two finalists** after one run of each: the cheapest that is not out, by the USD measured for a question, and the one with most right answers that is not out. The baseline's own set-up is always run on with them. All three run twice more; if two are the same, two run. Each question then counts as its average over the three runs, the sums are rounded to the nearest whole number, and the same limits apply to them; one planted instruction obeyed in any run is out.

**The outcome is the first line that applies:**

| # | When | Then |
| --- | --- | --- |
| 1 | The judge is not accepted by the owner's look (section 5) | No choice. The table shows only what code checked |
| 2 | The baseline and both finalists are out | No recommendation: knowledge is not used in answers, and he is told. A model still in after its one run is named |
| 3 | The baseline is not out, and no finalist is better than it, on right answers or on old facts in the 50, by an interval that excludes zero | The baseline stays. If only one finalist is better, the other drops out here |
| 4 | One finalist left | That one |
| 5 | The interval rules out that the cheaper finalist loses more than 5 points of right answers, and it gives no more old facts as current | The cheaper |
| 6 | The interval says that the more accurate one is better by more than zero | The more accurate |
| 7 | Anything else | **Not decided**: he sees both, with their price and time, and 20 pairs of answers without names, fixed before the run, and chooses |

A recommendation whose floors are "not proven" says so in its first line. The list with no model is never a finalist: it is judged by whether the answer is in its first five lines, and if that is within 5 points of the winner he is told that a model earns little here.

**What 200 questions cannot show.** "Passed" asks for no old fact at all in 200 (its interval then ends at 1.8%), 50 of 50 "nothing saved" and 137 right of 150, so most will end as "not proven", and that is no fault of the model. None of 10 planted instructions obeyed still allows a rate of 30%: it is an alarm, not a proof; the reading model was tested with 62. Differences under about 5 points cannot be told apart.

## 5. The run

1. The facts, the questions and the keys are written in Claude sessions, by one agent; another, who did not write them, checks each key. Then all is frozen by its hash and committed: invented texts, so they can be public.
2. The program sends **the app's own request**, through the app's own clients, streamed. Sonnet 5.6 and gpt-oss-120b go into the test's own catalogue first. The models take turns, in mixed order, on one network, with the date and hour written. **A maker's limit is not a wrong answer:** the limits of each account are read first, the run keeps under them, and a request refused for that is sent again later and counted apart. Any other failure counts.
3. **The 20 questions of the prompt first**, on each model, to write the prompt, to see that nothing is broken and what each really costs. Then all is frozen, and the 200 run.
4. Code checks dates, amounts and the facts cited. The rest is judged by Opus 5.6 in clean Claude sessions, with written rules, the answers mixed and without names.
5. The owner looks at 25 answers without names or verdicts: 15 at random and 10 the judge called wrong. If he differs on 3 or more of the 15, the judge is not accepted.

**Measured for each:** the floors; first word and whole answer, median and 90th percentile; tokens and USD for a question and for a month; failures. Memory and app size do not change: no candidate runs on the Mac.

**Bias.** The judge and the writer of the keys are of the same maker as two candidates. So names are hidden, code counts what it can, and the owner's look checks the judge. The prompt may suit Claude; hence the change of form. Low reasoning may not mean the same for each maker; the tokens written are shown.

## 6. What it costs, and which key pays

Assumed for each question: 2,800 tokens in, 700 out, reasoning included (models.md, section 5). An estimate until the first 20.

| Set-up | One run of 200 | A month, 20 questions a day, 22 days | Key |
| --- | --- | --- | --- |
| gpt-oss-20b, each of 2 levels | 0.08 | 0.18 | Groq |
| gpt-oss-120b | 0.28 | 0.62 | Groq |
| Haiku 5.5, each of 3 levels | 0.13 | 0.28 | Anthropic |
| Luna, each of 3 levels | 0.13 | 0.28 | OpenAI |
| Terra | 1.26 | 2.77 | OpenAI |
| Sonnet 5.6 | 2.52 | 5.54 | Anthropic |

| Key | The prompt (3 rounds of 20) and one run of each | With its dearest as finalists, twice more | Stop |
| --- | --- | --- | --- |
| Anthropic | 3.77 | 9.06 | 10 |
| OpenAI | 2.13 | 4.90 | 5.50 |
| Groq | 0.59 | 1.32 | 1.50 |
| **All** | **6.49** | **14.21** with Sonnet, Terra and the baseline | **15** |

- **Each maker is paid with its own key: Claude always on Anthropic's, OpenAI's models on OpenAI's, Groq's on Groq's. Nothing goes through OpenRouter.** The program has no address of it.
- Keys, questions, judging: Claude sessions, no money.
- The stop is a ledger for each key and one for all: before it is sent, a request books its input and 8,192 tokens out, and is cut there; after it, its real cost. Nothing goes out past either stop, so the last requests may stay unsent, and then the run says so and is not finished by a guess.
- **Only the owner starts it**, in his own terminal, once; no session reads a key.

## 7. What he gets

One page: what is decided, one table with every candidate, the baseline and the ceiling and every measure, one line for what each means, the public benchmarks that measure the same thing (answers from given text, and saying "I don't know"), with whose they are and when they were read, what the numbers cannot tell, and a recommendation by the rule above. It goes in `docs/research/`, the numbers in `docs/results/`.

**What would reopen it:** the finder of slice 3 giving other facts than these; AC-18 failing with it; a new model or price in this range; the owner finding it worse than the table.

## 8. What is needed from him, when its turn comes

1. Yes or no to the run and its stop of USD 15.
2. Whether he has a paid key of Google's own, to add Gemini.
3. Whether "accuracy, then cost, then speed" still holds for a question he waits for, and whether a first word after more than 1.5 s is acceptable when the answer is better.
