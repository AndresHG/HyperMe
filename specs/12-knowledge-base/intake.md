# The shared intake: how a source becomes facts

**Draft, 24 December 2026.** Part of [the spec](spec.md), whose requirements hold here. It says how mail, his questions, deep tasks and meetings
all go through one door. Why these sources and in this order: [learning from sources](../../docs/research/2026-12-24-learning-from-sources.md).

**What is built before the owner answers:** only the parts that read no real source and send nothing: this core, its tables, and a runner that a test drives with
a fake model. All of it is off. **No adapter that reads mail is built before he says yes to the new privacy line and the cost.**

## 1. The shape

```
adapter ──► Source ──► what is new ──► one reading call ──► check ──► settle names ──► save, wait or drop
(one per kind)         (app's table)    (chosen model)      (code)      (link.rs)        (one Change; Learned)
```

An **adapter** turns one thing (a mail thread, a question, a task's result, a meeting) into a `Source`. Everything after it is the same for all, so a new kind of source is one adapter and
one row of settings. "Hyper, remember" does not use the reading call: the command's own call already gives one fact. It shares what comes after: names, days, `Change`, Learned and Undo.

```rust
/// One thing to learn from, whatever it came from.
pub struct Source {
    pub kind: SourceKind,        // Mail, Question, Task, Meeting
    pub id: String,              // the thread's, chat's, run's or meeting's own id
    pub title: String,
    pub people: Vec<Person>,     // name and address, as the source has them
    pub stays: bool,             // must stay on the Mac (R-34)
    pub pieces: Vec<Piece>,      // in order
}
pub struct Piece { pub id: String, pub at: PrimitiveDateTime, pub who: String, pub mine: bool, pub text: String }
```

A piece is a mail message, one question, a task's result, or a turn of a meeting. Its id is the source's own, so a thread that grows gives only its new pieces.

## 2. Requirements

- R-58. Every source shall become facts by the one way of section 1. An adapter shall only fetch and shape: it decides nothing about facts, names, days or privacy.
- R-59. **Each kind has a switch, off until the user turns it on**, and one choice under it: *show me first* (the default) or *save directly*. The switch and the exclusions shall be read again just before
  the call and just before saving. If either says no by then, nothing is sent, or nothing is saved.
- R-60. **A piece is read once.** The app's table keeps, for each source, which pieces were read and how it ended: facts, nothing worth keeping, failed, or cut off (R-33). It keeps ids and never words.
  Older pieces of the same source may go along so that the new ones are understood, marked as already read; a fact whose quoted words are only in those is dropped.
- R-61. **A read is one `Change`**, whose id is made from the kind, the source and the pieces read. If the app stops between saving and noting it, the same read finds its change in the log and only notes it. Undo takes one fact or the whole read (R-14).
- R-62. The reading call gets: the new pieces and, before them, as much older text as fits; the names, current facts and struck facts of who and what is in the source, through the gate's *reading model* row (R-49); all of it inside the fence (R-55).
  It has no tools. It goes to the model chosen for the job, on its maker's own API, with no fallback (R-29).
- R-63. **The answer has the form that was tested** (`spikes/kb-pilot`), with names and days as `remember` asks for them, because code can check those:
  for each fact its sentence, kind, whom it is about, the other names, whether it is sensitive, how much it matters, `date` and `due` with their words, the quoted words with their piece, search words in the other language, and which known fact it makes old.
- R-64. **Code checks each fact and gives it one of three ends:**

| End | When |
| --- | --- |
| **Dropped**, counted | The quoted words are not in a new piece; it says nothing; it was struck for that page (K-13); the same words are current there already |
| **Waits** in Learned, with why | It is sensitive, or its mark is missing (R-26); whom it is about is not sure or is nobody known (R-21, R-22); it disagrees with a told fact (R-12); the source is on *show me first*; it comes from a deep task and names no source |
| **Saved** | All the rest |

- R-65. Whatever waits shall be in the app's database only: in no page, log or request, the reading call's included.
- R-66. **One yes frees all that waits for it.** Accepting "Alex Example, new person" saves every waiting fact whose only reason was that name. Facts are listed by source and by what they wait for, the critical ones first.
- R-67. **What was said by whom.** Every learned fact is *learned*, never *told*, also one from the user's own question: only "Hyper, remember" and a line written by hand are told, so nothing learned ends either (R-12).
  From a **question**, only what the user wrote is a piece, never the answer, a mail or a web page shown in it. From a **deep task**, the result is a piece that a model wrote; the line in Learned says "from a task".
- R-68. The log keeps with each fact its source: kind, id, title, piece, date and the exact words. For a meeting the line also links its page, as now. Deleting the source marks its facts (R-15).
- R-69. **Limits.** One read at a time, never while the user dictates or a command runs, and none on battery below a level set in config. A cap of reads a day for each kind and of money a month for all, from config; when one is reached the rest waits for the next day and Settings says so.
  A call that fails is tried again twice, later, and then shown as failed.
- R-70. Turning a switch off stops new reads at once and deletes nothing. What waits stays until the user answers.
- R-71. **The first days.** With an empty folder every name is new, so everything would wait. When the user turns on the first source, one card shall list the people and companies he writes with most, found on the Mac, for him to tick. It creates only what he ticks (V-9).

### The mail filter ([#1367](https://github.com/AndresHG/HyperMe/issues/1367))

- R-72. One function shall say what a thread is, for Today and for learning: **excluded**, **automatic**, **he wrote in it**, **from somebody he writes with**, or **unknown**, with the reason in words he can read. It uses sender, people, dates and Gmail's labels, never the body, and calls no model.
- R-73. Learning reads the third and the fourth. Today shows the last three. A rule of the user's by sender, domain or label comes before all the others.
- R-74. The text of a message goes without the lines that are already in an earlier message of its thread.

## 3. Modules

| Where | What | State |
| --- | --- | --- |
| `hyperme-core/src/knowledge/intake.rs` | `Source`, the request, the answer's form, the check, and the plan: what is saved, waits or is dropped. Pure | New |
| `knowledge/remember.rs` | Its reading of a name and a day is shared with the intake, not copied | Two functions made visible |
| `knowledge/link.rs` | *Name, Find, Settle*. The intake uses `plain`; meetings add the *read* step, in the place left for it | As it is |
| `knowledge/change.rs` | `Detail` gets `source` | One field |
| `hyperme-core/src/mail/filter.rs` | R-72 to R-74. Pure. Uses `sync::no_reply` | New |
| `hyperme-platform`, the app's database | Two tables: `kb_reads` (R-60) and `kb_waiting` (R-65) | New, after meetings' migration 16 |
| `src-tauri` | The runner (R-69) and the adapters | The runner with a fake model; adapters later |

**No trait for an adapter.** Each is a function that returns a `Source`; they have nothing else in common. **No new crate.** The model is called through `LanguageModel`, as commands and briefings do.

## 4. Acceptance criteria

- AC-35. Of a thread with three messages read and one new, the request marks the three as read, and a fact quoted from them is dropped; the same thread read again sends nothing. (R-60) [check: kb_intake::only_what_is_new, kb_intake::read_once]
- AC-36. Each row of R-64 has a fact that ends there and says why; with *show me first* nothing is saved. (R-59, R-64) [check: kb_intake::three_ends, kb_intake::show_me_first]
- AC-37. What waits, a private fact and a fact that must stay on the Mac are in no request, planted one by one. (R-62, R-65, R-34) [check: kb_intake::nothing_private_is_sent]
- AC-38. A read that stopped after saving is noted and not repeated; undoing it takes back all its facts and leaves edited lines, and lists them. (R-61) [check: kb_intake_store::stopped_after_saving, kb_intake::undo_a_read]
- AC-39. A switch turned off, or an exclusion added, while the call runs saves nothing. (R-59, R-70) [check: kb_runner::off_in_the_middle]
- AC-40. An instruction planted in a source, also one that closes the fence, is saved as no fact in the invented sets. (R-55, R-62) [check: kb_intake::the_fence_holds] [record: docs/results/*-knowledge-intake.md]
- AC-41. One yes to a new person saves the facts that waited only for it, and leaves the sensitive one waiting. (R-66) [check: kb_intake::one_yes]
- AC-42. From a question only the user's words are read; a learned fact never ends a told one. (R-67, R-12) [check: kb_intake::a_question_is_his_words, kb_intake::told_wins]
- AC-43. The filter gives the right one of its five answers, and its reason, for an invented mailbox in both languages: a newsletter he answered, a no-reply sender, an excluded domain, a first mail from somebody new, a colleague. (R-72, R-73) [check: mail_filter::five_answers]
- AC-44. Text repeated from earlier in the thread is not sent, and nothing new is lost, in both languages' ways of quoting. (R-74) [check: mail_filter::only_new_text]
- AC-45. With the invented sources, through the app's own path: at least 97% of saved facts true, 5% or fewer of sensitive ones unmarked, no name linked in silence to a wrong person, for each kind of source. AC-29 for meetings stands as it is. (R-63) [record: docs/results/*-knowledge-intake.md]

## 5. What this does not decide

- **Whether mail may be read in the background**, and that V-8's card for mail becomes *save directly* for him: his yes to the privacy line.
- **Whether a question may leave a fact** when the conversation is not kept (K-7), and the four open ones about Hyper's own agent (A to D).
- **Meetings on by default for him**: the figure is 94%.
- R-71's card is a proposal for him, with a picture, before it is built.

## 6. How it could fail

| Why | What holds it |
| --- | --- |
| The form changed from the tested one, and it is worse | AC-45 runs it on invented sources before any real one |
| Everything waits, and Learned is a chore | R-66, R-71; the number that waits per source is reported in the first week |
| It costs more than he was told | R-69's caps; Settings shows what this month cost |
| Private mail goes to a model | Accounts he picked, exclusions first, the filter before any call, checked again before sending |
| The same fact arrives from a mail and a meeting | The same words on the same page are dropped; other words for it both stay, and "may replace" shows them together (R-11) |
