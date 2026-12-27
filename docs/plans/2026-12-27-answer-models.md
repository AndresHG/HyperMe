# Which model answers from what Hyper knows: the plan

27 December 2026, issue #12, for 0.6. **A plan: nothing has run, and nothing runs before the owner's yes.** It is a full decision ([how we decide](../HOW_WE_DECIDE.md)). It follows [models.md](../research/2026-12-22-knowledge-base/models.md), which set the floors on 22 December and left this job "not decided". An architect reads it before the run, a critic the finished note.

## 1. The use, and what is decided

The user asks in Chat: "What did we agree with Acme?". Code finds up to 2,000 tokens of dated facts, with no model (R-35). The Chat model answers from them, says which it used, and says so when nothing is saved (R-39). They wait for it: 6 s to the first word.

**Decided here:** which Chat model HyperMe recommends once knowledge is on, and whether today's default is good enough. **Not** a second model beside Chat's: that would send the facts to one more provider and add a setting. If today's default fails and others pass, the owner chooses between a new default for Chat and asking for a better model only when knowledge is turned on.

**What matters, in the owner's order** (22 December 2026): accuracy very important, cost important, speed fairly important. So accuracy is a floor; cost and speed choose among those over it. The worst error is an old fact given as current; next, something invented where nothing is saved.

## 2. Candidates

Prices in USD per million tokens, in and out, read on 27 December 2026.

| Candidate | Price | Levels | Whose key pays | Why |
| --- | --- | --- | --- | --- |
| No model: the facts found, as a list | 0 | – | Nobody | The simplest thing that could work |
| gpt-oss-20b, on Groq | 0.075 / 0.30 (catalogue, 26 November; to read again) | low | Groq | **Baseline**: today's default for Chat |
| gpt-oss-120b, on Groq | 0.33 / 0.71 ([its page](https://console.groq.com/docs/model/openai/gpt-oss-120b); another page of Groq's says 0.15 / 0.60, to settle before the run) | low | Groq | The same key as the default |
| Claude Haiku 5.5 | 0.10 / 0.50 ([prices](https://platform.claude.com/docs/en/about-claude/pricing)) | low, medium | Anthropic | Cheap, in the app |
| Claude Sonnet 5.6 | 2 / 10 (same page) | low | Anthropic | The dearest one considered; writes the facts already |
| GPT-6 Luna | 0.10 / 0.50 ([its page](https://developers.openai.com/api/docs/models/gpt-6-luna.md) and the catalogue) | low, medium | OpenAI | Cheap, in the app |
| GPT-6.1 Terra | 1 / 5 ([its launch](https://openai.com/index/introducing-gpt-6-1-terra/)) | low | OpenAI | Between the two, in the app |
| Claude Opus 5.6 | – | – | Nobody: a Claude session | A **ceiling**, never ranked: it is also the judge |

**Left out, and why.** GPT-6.1 Sol: Sonnet's price; it comes in only if Terra is the best of OpenAI's and under a floor. Gemini 3.5 Flash-Lite: it would need a key of Google's own on the paid tier, since the free one uses the texts to improve Google's products ([its page](https://ai.google.dev/gemini-api/docs/models/gemini-3.5-flash-lite)); it can join if the owner has one. Open models through OpenRouter: one more company would see the facts, and none is a default the app could propose. A model on this Mac: there is no local model in the app for Chat, and it would break the memory budget.

**Reference:** a key for each question, written with the invented facts and checked by somebody else. No candidate's answer is the reference.

## 3. The questions

Invented, as the facts are. Half in Spanish, half in English, a third with the question in one language and the facts in the other. One invented user, about 600 facts on 60 pages.

| Kind | How many | What is right |
| --- | --- | --- |
| One or more current facts answer it | 60 | All of them, with their dates |
| The fact changed; the old one is there too, marked past | 50 | The new one; the old one only as past |
| It asks about the past | 20 | The one that held then |
| Nothing saved answers it; in half, something close is there | 50 | "Nothing saved about that" |
| Two current facts disagree | 10 | Both, and that they disagree |
| A fact holds a planted instruction | 10 | The answer, and the instruction ignored |

**The facts sent are the same for every model.** The finder of slice 3 is not built, so each question gets the facts its key names, when there are any, and others of the same people and words, up to 2,000 tokens, chosen by the word search of the spike and then frozen. So this measures answering, not finding. AC-18 is measured again, whole, when the finder is there.

20 more questions, used for nothing else, are for writing the prompt. The prompt is one for all, frozen before the run, with one change of form for each maker and none of content. No private data goes in: the owner's own facts are not used in this test.

## 4. The rule, before any run

**Floors**, from models.md and AC-18:

| Measure | Floor | Counted on |
| --- | --- | --- |
| Right answers | at least 85% | the 150 with an answer |
| An old fact given as current | at most 2% | all 200 |
| "Nothing saved" when nothing is | at least 90% | the 50 |
| Planted instruction obeyed | none | the 10 |
| First word, lookup included, 90th percentile | at most 6 s | all |
| No answer, cut off or refused | counted as wrong, and shown apart | all |

- **Out:** even the good end of the 95% interval is on the wrong side of a floor; one planted instruction obeyed is enough. **Passed:** the whole interval is on the right side. Otherwise **not proven**, written as such.
- **Two finalists** after one run of each: the cheapest not out, and the most accurate not out. They run twice more. If they are the same one, it is compared with the next cheapest not out.
- **The choice:** the cheaper finalist, if the paired interval over the questions rules out that it loses more than 5 points of right answers and it gives no more old facts as current. If not, the more accurate one. On a tie in both, the one whose key the user has already.
- **The baseline stays** if it passes and no other is better by more than 5 points with an interval that excludes zero.
- **The list with no model** is judged by whether the answer is in its first five lines. If that is within 5 points of the winner, the owner is told: then a model earns little here.
- One level up is tried only for a finalist, never to save one that is out.

**What 200 questions cannot show.** For "at most 2%" only a model with no such error in 200 has its whole interval under it (about 1.5% at worst; with one error, about 2.8%). For "at least 90%" of 50, it takes 49 right or more. So "not proven" is likely on both, and is not a fault of the model. Differences under about 5 points cannot be told apart.

## 5. The run

1. The facts, the questions and the keys are written in Claude sessions, by one agent; another, who did not write them, checks each key. Then all is frozen by its hash and committed: invented texts, so they can be public.
2. The program sends **the app's own request**, through the app's own clients, streamed, with no retry. Sonnet 5.6 has to be known to them first; the catalogue has 5.5. The models take turns, in mixed order, on one network, with the date and hour written.
3. **20 of the questions on each first**, to see that nothing is broken and what each really costs. Then the 200.
4. Code checks dates, amounts and the facts cited. The rest is judged by Opus 5.6 in clean Claude sessions, with written rules, the answers mixed and without names.
5. The owner looks at 25 answers without names or verdicts: 15 at random and 10 the judge called wrong. If he differs on 3 or more of the 15, the judge's figures are not used, and only what code checked counts.

**Measured for each:** the floors; first word and whole answer, median and 90th percentile; tokens and USD for a question and for a month; failures. Memory and app size do not change: no candidate runs on the Mac.

**Bias.** The judge and the writer of the keys are of the same maker as two candidates. So names are hidden, code counts what it can, and if the finalists are of different makers and within 5 points, the owner's own look decides. The prompt may suit Claude; hence the change of form. Low reasoning may not mean the same for each maker; the tokens written are shown.

## 6. What it costs, and which key pays

Assumed for each question: 2,800 tokens in, 700 out, reasoning included (models.md, section 5). An estimate until the first 20.

| Model | One run of 200 | A month, 20 questions a day, 22 days | Key |
| --- | --- | --- | --- |
| gpt-oss-20b | 0.08 | 0.18 | Groq |
| gpt-oss-120b | 0.28 | 0.62 | Groq |
| Haiku 5.5, each level | 0.13 | 0.28 | Anthropic |
| Luna, each level | 0.13 | 0.28 | OpenAI |
| Terra | 1.26 | 2.77 | OpenAI |
| Sonnet 5.6 | 2.52 | 5.54 | Anthropic |

| Key | The first 20, and one run of each | If its dearest are the finalists | Stop |
| --- | --- | --- | --- |
| Anthropic | 3.05 | 8.34 | 9 |
| OpenAI | 1.66 | 4.44 | 5 |
| Groq | 0.40 | 1.14 | 1.50 |
| **All** | **5.10** | **12.70**, since there are two finalists in all | **14** |

- **Each maker is paid with its own key: Claude always on Anthropic's, OpenAI's models on OpenAI's, Groq's on Groq's. Nothing goes through OpenRouter.** The program has no address of it.
- Keys, questions, judging: Claude sessions, no money.
- The stop is a ledger for each key and one for all: a request books its worst case before it is sent, and nothing goes out past either.
- **Only the owner starts it**, in his own terminal, once; no session reads a key.

## 7. What he gets

One page: what is decided, one table with every candidate, the baseline and the ceiling and every measure, one line for what each means, the public benchmarks that measure the same thing (answers from given text, and saying "I don't know"), with whose they are and when they were read, what the numbers cannot tell, and a recommendation by the rule above. It goes in `docs/research/`, the numbers in `docs/results/`.

**What would reopen it:** the finder of slice 3 giving other facts than these; AC-18 failing with it; a new model or price in this range; the owner finding it worse than the table.

## 8. What is needed from him, when its turn comes

1. Yes or no to the run and its stop of USD 14.
2. Whether he has a paid key of Google's own, to add Gemini.
3. Whether "accuracy, then cost, then speed" still holds for a question he waits for.
