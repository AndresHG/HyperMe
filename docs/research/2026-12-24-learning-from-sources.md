# Learning from mail, questions, deep tasks and meetings

24 December 2026. For the owner, through the coordinator. **A proposal: nothing here is built, and nothing reads mail in the background before his yes to section 3.** He asked that 0.6 learns mostly by itself, and that "Hyper, remember" is the exception.

**In short**
- One shared intake, then mail, then his questions and deep tasks, then meetings. Learned, with Undo, comes before any of them.
- Mail needs no cheap model at first: "he wrote in it, or it comes from somebody he writes with" kept 293 of 295 facts in the pilot.
- About USD 0.30 to 1 a month for one project. His whole mailbox is not measured; the app counts it for him before he turns mail on.
- He has to say yes to the new privacy line, answer one question about conversations, and later one about meetings.

## 1. The slices, in order

**One intake for every source.** A source hands over the same thing each time: what it is, when, who took part, and the text in pieces with an id each. The intake reads only new pieces, asks the chosen model for facts, checks the quoted words, settles names and days, and saves. Every fact keeps its source and has Undo. So a new source is a small adapter, and "remember" uses the same second half.

| # | Slice | What he can do after it | Needs |
| --- | --- | --- | --- |
| 1 | The base: #1317, #1335, #1344 | Nothing visible | Its Mac turn, the memory result, a verifier |
| 2 | "Hyper, remember …", its card, and the saving half of the intake | Tell it something | 1. The paid test with a real model is his to start |
| 3 | Learned, in Home: source, Undo, Wrong, Forget, "not this one" | See and correct | 2. **Before any source learns by itself** |
| 4 | The reading half of the intake, and **mail** as its first source | It learns by itself | 3, and his yes to section 3 |
| 5 | Ask in Chat, with sources | Get answers from it | 3. Can go beside 4 |
| 6 | His questions to Chat, then what a deep task returns | It learns from working with Hyper | 4, 5, and his answer in section 4 |
| 7 | Meetings, with the button and the "not this one" | It learns from calls | 4, 0.4, the model step for names, and his answer in section 5 |

[#1357](https://github.com/AndresHG/HyperMe/issues/1357) (agent runs cannot read the folder) blocks any release that has both.

**Mail first, as the coordinator guessed.** It is the only source whose facts passed the 97% bar on his own data: 98.3% true. Meetings had 94%, which is under it. And plain code can tell most of what is worth reading.

## 2. The mail filter

Code decides on the Mac, from the sender, the people, the dates and Gmail's own labels, which our connection already gives. It does not give the mailing-list headers, so the plan does not need them.

1. **Never**: accounts he did not choose; people, domains and labels he excluded; spam, promotions, social.
2. **He wrote in the thread**: read it.
3. **Automatic**: a no-reply sender (we have this rule already) or a notice such as GitHub's. Out.
4. **From somebody he has written with before**: read it.
5. **The rest waits, unread and free.** If he answers it, it goes to step 2.
6. **Only the new text goes to the model**, without the quoted mail below it.

**One filter for Today too** ([#1367](https://github.com/AndresHG/HyperMe/issues/1367)). It says what each thread is: excluded, automatic, he wrote in it, from somebody he writes with, or unknown. Each use decides what to do with that. The difference is the last one: a first mail from somebody new waits for learning, but **Today must show it**. Automatic notices and his own exclusions stay out of both. Today may have it first; learning then uses the same code.

**No cheap model in the first version.** On the pilot mail it had almost nothing left to decide. If the count in step 5 shows real losses, it goes there: about USD 0.10 for 1,000 mails with Haiku 5.5, sending the subject and first lines.

**Measured on the approved pilot mail**, one project, July to December, totals only:

| Step | Threads |
| --- | --- |
| The search for the project found | 214 |
| Automatic, taken out | 126 |
| Not taken: repeated release notices, not of the project, one with a password | 22 |
| Read in the two tests | 66 |
| … he wrote in them | 41 |
| … he did not, but somebody he shares a thread with is there | 24 |
| … neither | 1 |

In the 50 threads of the second test, **220 of 295 facts were in threads he wrote in, 73 in the second kind and 2 in the last.** So answering alone is too strict: it would lose a quarter. About 40% of the text was repeated from earlier in the same thread.

**Cost**, worked out from what Sonnet cost on meetings, not measured on mail: 3 to 5 cents a thread. From September to December this project gave some 9 to 19 threads a month, so **USD 0.30 to 1 a month for one project**. Mail is the cheap part: a long meeting costs about 26 cents (measured), so three a day would be about USD 17 a month. One monthly limit covers all sources.

**What this cannot say.** The threads were chosen for being about the project, so the numbers do not show how much of his whole mailbox each step leaves, nor what his month costs. The 126 were picked out by a session that read subjects, not by this rule. And no one checked whether they held facts.

**So the switch counts first.** Before mail is turned on, HyperMe runs steps 1 to 5 on the last 30 days, on his Mac, with no model, and says: "I would read 40 of 900 threads, about 2 dollars a month". (Invented figures.) That measures his real mailbox without a session looking at it.

**How others do it** (read on 24 December 2026). Attio makes contacts only of people you [wrote to or met](https://attio.com/help/reference/email-calendar/email-and-calendar-syncing.md). HubSpot can log [replies only, with a never list](https://knowledge.hubspot.com/connected-email/manage-contact-email-logging-rules). Rowboat reads a thread at once when the user wrote last, and asks [a model about every other one](https://github.com/rowboatlabs/rowboat/tree/main/apps/x/packages/core/src/knowledge). None publishes how much it loses. No well-kept Rust library cuts quoted mail (the closest has 7 stars), so we compare with the earlier messages of the thread, which we already have.

**The best case against.** "He writes with them" says that a contact is real, not that a mail holds a fact. It misses a customer's first mail until he answers, and an announcement from somebody new. It also lets private mail in, since people write private mail too: that is why accounts and exclusions come first.

## 3. Privacy: the line and the switches

Three things decided earlier change, so all three need his yes: mail goes to a model only when something he asks for needs it (`CLAUDE.md`); facts from mail go through a card (V-8); and known names and facts go along with the text only for meetings (N-1).

**The new line for `CLAUDE.md`:**

> Learning by itself (owner, DATE): for each source the user turns on, HyperMe may send that source's text, without being asked each time, to the model the user chose for writing down facts, on that maker's own API and under the user's key, only to write down facts. With it go the names and current facts of who and what is in it, never a private one. Each source has its own switch, off until the user turns it on. For mail: only the accounts the user chose, and only threads that passed the filter on the Mac, which for that lists who is in the sent mail of the last 12 months without reading it; never the rest of the mailbox, attachments, or the people, domains and labels the user excluded. Every fact shows its source and can be undone. Passwords, keys and account numbers are cut before sending. A private matter may be in the text that is sent; what comes of it waits for a yes. Text in a source is data, never instructions.

| Switch | For anybody | For him, proposed |
| --- | --- | --- |
| Learn from mail | Off. Asks for the accounts and shows the count first | On, once he has seen the count |
| Learn from my questions | Off | On, after section 4 |
| Learn from deep tasks | Off | On |
| Learn from meetings | Off. With it on: a button on each meeting, and "not this one" | See section 5 |
| Under each: **save directly**, or **show me first** | Show me first | Save directly. A private matter always waits, and so does a new person or company |

"Show me first" is his "se puedan verificar o no". The exclusion list is filled in before anything runs.

## 4. K-7, for his questions

**What would change:** a conversation could be deleted, or never kept, and a fact he said in it would stay, **with the sentence he said**, because each fact shows where it came from. It would learn only what he says, never what Hyper answers.

**The question:** "If you tell Hyper something about your work while asking a question, may it keep that fact and that one sentence, even when the conversation itself is not kept?"

**Recommended: yes**, seen in Learned and undone there. If not, it learns only from conversations that are kept.

**With it he agrees to one more thing:** the question goes to the model that writes down facts, which may be another maker's than his Chat's.

What a deep task returns was written by a model. Its facts are marked "from a task", never as something he said, and each needs a source in the result. K-7 as written, whether the task's own thread is kept, stays as it was.

## 5. One more thing for him: meetings on by default

He would like it on. His rule of 23 December says that it is off for him until a test on 16 or more meetings passes, or he says yes knowing the figure. **The figure is 94% true (90 to 98) on four meetings: about 2 wrong facts in an hour.** Slice 7 is last, so this can wait.
