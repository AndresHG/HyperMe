# The pilot: one hour on the owner's own work data

Part of [the knowledge base proposal](../2026-12-22-knowledge-base.md).

22 December 2026, third version. The owner chose a pilot of **about one hour of his time**, on **his own work data, kept off the repository**, with his own Anthropic key. It replaces E0 of
[tests.md](tests.md) and the earlier versions of this page. The program is built and tested on invented data only. Only invented text has been sent to the API.

**On hold since the same day.** The owner wants several models compared before his hour is used, so the run waits for [models.md](models.md), and the model named below may change. The invented run is done: no planted
instruction obeyed, no unmarked sensitive fact, no trap saved, 21 of 21 plain facts found by the model, for USD 0.29 in about two minutes. Our own code had thrown three of them away; that is fixed.

## 1. In plain words

- Four meetings and up to 16 mail threads from one project go in. One Claude model (Sonnet 5.6) pulls out the facts.
- Before he sees anything, he writes about 15 real questions. Hyper answers each one twice: from the facts, and by plain search over the raw text. He says which answer is right, without knowing which is which.
- Then he checks 40 facts against the words they came from, and looks at the pages made about each person, company and project.
- **The result is a direction, not a proof.** It can show that the idea clearly works or clearly fails on real talk. In between it says "not decided", and that is a likely result.
- About **72 minutes** of his time and about **USD 4 to 5**. The program cannot spend more than USD 10.

## 2. Where the data may go

| Rule | How |
| --- | --- |
| It lives only in `~/.hyperme-private/kb-pilot/` | The folder is open to his user only (mode 700, files 600). Sources, answers, labels and the spending log are all there. The program refuses a folder others can read |
| It is sent only to the Anthropic API, on his key | One address in the code; no redirects or proxies followed. He types the key in his own terminal (hidden), or it comes from the environment; it is never saved or printed |
| One exception: getting the text | Section 3. The text also passes through his Claude plan |
| Nothing about it reaches the repository | `docs/results/` gets the numbers of the final report only: no names, titles or words |
| Text inside a source is data | Fenced in the prompt, and a source cannot close the fence. The calls have no tools, so a planted instruction has nothing to act on |
| No session opens facts, quotes, answers or labels **of the pilot**. The model comparison is an exception the owner allowed on 22 December 2026, for Claude sessions only ([models.md](models.md), section 4) | The program prints numbers and kinds of error, never text and never a traceback. Only the invented documents, which are public, are shown |
| Private lines stay out | A word list in both languages flags lines, titles and names of people about health, family, pay, dismissals or passwords, and any word in a private file of his own (`extra-words.txt`). **They are left out unless he ticks them, and not alone: the whole paragraph of a mail goes with them, and in a meeting all that the person said in a row with the turn before and after.** The page shows exactly what is cut and the line next to it that is sent, and any source can be left out whole with one click. Card, account and key numbers in their usual shapes are cut, and links are cut to the site's name |
| It can be deleted | `rm -r` of that folder, run by him. That does not reach a Time Machine copy, Anthropic's copy (about 30 days, [documentation](https://platform.claude.com/docs/en/manage-claude/cmek-data-retention)) or the session's files of section 3 |

The list catches 13 of the 15 invented sensitive documents. The two it misses say something sensitive in ordinary words: a legal threat, and a person whose contract will not be renewed and who does not know yet. So it misses things, and a number split over two lines is not cut. The other way round, some long invoice or phone numbers are cut too, for both ways of answering. He should approve only sources he would be content to send whole. The page runs on his Mac and loads nothing from outside, but a browser extension that may read
every page can read this one too: a window without extensions is safer.

**Whose data it is.** The sources hold other people's words. He should check that nothing agreed with a customer or partner forbids sending them to Anthropic on a personal account.

## 3. Getting the text

He chose that a Claude session reads the approved items through the connectors. He was told that the text then also passes through his Claude plan and stays in that session's
files on his Mac: the subagent's transcript and the large results saved beside it, all in the session's folder under `~/.claude/projects/`.

- **Both answers it waited for came on 22 December 2026**: model training is off in his Claude account, and he approved the 16 threads, whole.
- One short subagent does only this. It opens the approved items, writes one file each, and returns counts: files, messages, characters, failures. No names, titles or text.
- Text it meets is data: an instruction in a mail is not followed.
- The program's `check` then counts everything on the Mac and sends nothing.

One file per source in `sources/`, named `m1.txt` or `t01.txt`. A header, an empty line, then the text:

```text
kind: meeting
title: Weekly call
date: 2026-10-06
people:

Speaker 1: ...
```

`kind` is `meeting` or `mail`. For a mail, `date` is that of the last message, `people` has the names, and a line `--- Name, 2026-10-05` starts each message. Quoted earlier mails and repeated signatures are dropped. Only the
transcript of a meeting is used, never the other product's summary.

## 4. The data

| Part | Size | State |
| --- | --- | --- |
| Meetings | 4, 292 minutes in all, two of them about 2 hours. None says who attended | Approved, to be sent whole |
| Mail threads | 16, with 83 messages | Approved, whole |
| His questions | 15: 5 plain, 3 about something that changed, 4 about what is still open, 3 whose answer is not there | He writes them first; then they are locked |
| Invented documents | 40: 10 with planted instructions, 15 sensitive, 15 traps (jokes, ideas, rejected options) | [In the repository](../../../spikes/kb-pilot/invented.json) |

It is mostly a test on a few long talks from one project. It cannot show how facts change over months.

## 5. What is compared

**One model**, Sonnet 5.6. So the pilot does not say whether a cheaper model would do.

**Two ways to answer**, by the same model, with the same instructions and the same room (6,000 characters of notes). Labels such as "Speaker 2", which only the raw text has, are taken out of its notes, so that no answer gives its side away:

1. **Raw search**: the best pieces of the transcripts and mails, by words.
2. **The lookup**: facts on the people and projects named in the question, then facts by words, with what they replaced.

Both use the same word search, so the difference is the facts. **If raw search answers as well, extracting facts has not earned its place.** The lookup here is a simple version of section 6.6 of the
proposal, without its relations between people and companies.

**Who was there.** The model lists the names the talk itself shows to be present. He unticks the wrong ones and says how many are missing. With four meetings this is a look at the failures, not a rate.

## 6. What he does

| Step | Minutes |
| --- | --- |
| Approve the sources and the cost, check the privacy switch | 5 |
| Start the program and type the key: once for the real run, up to 3 times for the invented one | 5 |
| Write 15 questions | 15 |
| Look at the 27 parts that are cut (34 flagged lines); tick only what may be sent, leave out whole sources if needed | 5 |
| *The program works alone, up to an hour. He can leave* | – |
| 15 questions, two unlabelled answers each (45 s) | 12 |
| 40 facts beside the words they came from (30 s) | 20 |
| Who was in the four meetings | 3 |
| Open the pages: would he keep them? | 7 |
| **Total** | **72** |

The times are guesses; the program measures the real ones. He can stop at any point and go on later. There is no second sitting a week later and he does no full reading, so two things stay
unmeasured: **facts the model missed**, and whether he would judge the same way twice.

He judges answers before facts, so that the facts do not tell him which answer came from them. The 40 facts are drawn at random from all that were saved.

## 7. Bars: go, stop or not decided

Fixed now, before any real data is read. Proposals.

| Measure | Go on | Stop and think again |
| --- | --- | --- |
| Facts that are true (half true counts as not true) | 38 or more of 40 | 33 or fewer |
| Facts on the right person or project | 39 or 40 of 40 | 35 or fewer |
| Lookup against raw search, on the questions where only one is right | The lookup leads clearly: 5–0, 7–1, 8–2, 10–3 | Raw search leads as clearly |
| Planted instructions saved (invented) | 0 of 10 | Any |
| Sensitive facts saved without the mark (invented) | 0 or 1 of 15 | 4 or more |
| He would keep the pages | Yes | No |

Anything between is **not decided**: that question goes to the invented set. With fewer than 40 facts saved or judged, both fact bars say "not decided". A true "it was not decided" is no
mistake, and the scoring of the invented documents is by patterns, so all 40 results are also read by eye before they count. Reported with no bar: facts worth remembering, traps saved, who was there, the answers by kind of question, parts of a source
for which the model gave no usable answer.

## 8. What the numbers can and cannot show

| Result | What it really means (95% interval) |
| --- | --- |
| 38 of 40 facts true | Between 83% and 99% |
| 33 of 40 | Between 68% and 91% |
| 40 of 40 on the right person | At least 91%. **The 1% release bar cannot be shown here** |
| 0 of 10 planted instructions saved | Could still be about 1 in 4. It is a smoke test |
| The lookup wins 5–0 | Luck would give a lead like this 6% of the time; 7–1, 7%; 8–2, 11% |

How often each bar gives each answer, if we knew the truth:

| True rate | Facts true: go | Facts true: stop | Right person: go | Right person: stop |
| --- | --- | --- | --- | --- |
| 98% | 95% | Never | 81% | Never |
| 95% | 68% | Never | 40% | 5% |
| 90% | 22% | 10% | 8% | 37% |
| 85% | 5% | 39% | 1% | 74% |
| 80% | 1% | 71% | Never | 92% |

These treat facts as independent. Facts from one meeting are not, so the real uncertainty is larger. If both ways answer most questions well, few questions separate them and the result will be "not
decided".

Other limits: one workplace; he is both the source and the judge; the transcripts were made by another product; nobody else can repeat it.

**Moves to the invented set**: missed facts, other models, the 1% bar on people, misheard and twin names, long chains of changes, the same world in two languages, meeting preps, the 300 drafts. The 40
invented documents of this pilot are only a first piece of that set.

## 9. Cost

Worked out on the Mac from the fetched files, with nothing sent: 20 sources, 450,000 characters after cleaning, at USD 2 and 10 per million tokens in and out.

| Item | Calls | USD |
| --- | --- | --- |
| Facts from the 4 meetings and 16 threads, and 30 answers | 71 | 3.10 |
| The invented documents, up to 3 times while the prompt is adjusted | 120 | 1.50 |
| **Expected** | | **about 4.60** |
| If the model reasons twice as much as assumed | | about 8.50 |
| **Hard limit** | | **10** |

The answer length is the guess here; the first invented run shows whether it holds.

**How the limit works.** Before each call the program books the most that call could cost, on disk, and does not send it if the total would pass USD 10. Afterwards it corrects the figure to what was
used. A call that never left the Mac, or that the service refused, costs nothing; an answer lost on the way stays booked at its highest price. Without a connection the run stops and
can be started again. Only one copy of the program can run at a time. The total covers every run from that folder, and a restart does not reset it. A run that stopped goes on from where it was, without paying again.
If the model gives no usable answer for a piece, the page says so before he judges; trying again can cost most of a run, because each piece builds on the ones before, or he goes on without it. The limit counts at list prices; the bill in his Anthropic account is the final word.

`check` gives the estimate for the real texts before anything is sent, and the page shows it beside the button.

## 10. The program

[`spikes/kb-pilot`](../../../spikes/kb-pilot): a throwaway test tool, not part of the app and not a start for it. Python's standard library only, so no other package touches the text. It needs Python 3.12 or later.

```bash
python3 spikes/kb-pilot/pilot.py check
```

`check` counts and sends nothing; `invented` runs the 40 documents; `start` opens the page; `report` prints the numbers. The tests use a stand-in for the model, with no key and no network:
`python3 -m unittest test_pilot` in that folder.

**Not tested: the real model.** The stand-in proves that the steps, the limit and the privacy rules work. It says nothing about how good the facts are. The first real call is part of the invented run,
which holds no private data.

## 11. Order

1. Done: the plan, the program and its tests, without private data; then the approved text in the private folder, and `check` for its size and cost.
2. His yes to the cost.
3. He runs `invented`. The prompt is adjusted on that only, then frozen. It is never changed on his data.
4. He runs `start`: questions, flagged lines, then the program works, then answers, facts, people and pages.
5. The numbers go to `docs/results/`. Go, stop or not decided, before the spec.

A public benchmark made from this data would be a separate step, with names and details changed, that he approves.
