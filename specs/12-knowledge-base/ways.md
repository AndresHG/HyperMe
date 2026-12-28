# Learning how he likes things done, and his tone

**For the future (owner, 28 December 2026: "deja eso para el futuro").** It has no version, and no more design work or questions until he asks for it. A draft: nothing here is built or decided. Part of [the spec](spec.md).

**In one line:** first give him one text, "how I write mail", that every draft follows; then suggest lines for it from what he corrects, each with his yes; and leave rules in the knowledge folder for later.

## What there is, and the gap

- **Nothing that writes knows how he likes it.** Mail drafts get his account name and one fixed style ("formal: full punctuation, a greeting on its own line…"). That style is one text in the code, already passed in as a value to quick drafts (`AboutUser.email_style`), so his own can take its place. A deep draft writes it straight into its prompt and needs a small change. Dictation has fixed tones by app. The Style page is planned and does not exist.
- His own page, `me.md`, takes what he tells Hyper to remember. A fact can be marked `#preference`, and nothing uses the mark: only the model that writes down facts reads that page.
- **Chat does not teach this, for two reasons.** A chat is read only if it names a person, company or project with a page, and his own page does not count (R-86). And the reading prompt says never to write down "what the user wants done". So "always answer me in short lists" is lost.
- The card of a mail draft has both texts in memory when he presses Enter: what Hyper wrote, and what he saves as a Gmail draft. They are never compared. HyperMe never sends, so what he changes later in Gmail is not seen.
- The pattern exists: the dictionary learns a word after he corrects it twice, with Undo and a switch.

## The proposal, in this order

| | What it does | Leaves the Mac | Waits for his yes |
| --- | --- | --- | --- |
| **1. One text he writes** (recommended, first) | *Settings, Email: How I write mail*, starting with today's style. Every draft follows it. It is not in the knowledge folder | That text goes with each draft to the Email model, in the place of the fixed style. **A deep draft hands it to his own Claude Code or Codex**, as it does with the style today | He writes it: that is the yes |
| **2. From what he corrects** | Code compares the draft with what he saved: greeting, closing, length, *tú* or *usted*. The same change three times asks: "You always take out the greeting. Leave it out from now on?" A yes adds a line to that text, or changes the one that says otherwise, and shows it | Nothing to find it. Then as in 1 | Always, one line at a time |
| **3. Rules in his knowledge** (later) | "Hyper, remember that I like short lists" is a rule on his page, for mail, Chat or both. A chat that is read anyway may suggest one from a lasting wish ("always", "from now on"); "make this one shorter" is not one | **New:** the rules go with every question in Chat too, to its provider | Told: that is the yes. Suggested: always, on the Knowledge page |

**What 2 must keep.** To count to three, HyperMe keeps the kind of change, how many times and the last day, never the words. It goes after 90 days without another, when he answers, and when the switch is turned off.

**What 3 would change in the spec.** Today a plain question in Chat carries no knowledge (section 4), drafts and agent runs get none (section 5), a thread that carried any never searches the web (R-52), and a question about a mail carries none (R-53). Rules would need a reader of their own in section 5 and an exception to R-52 and R-53, or one rule would turn web search off in every chat. They also need a mark of their own that says where they hold: `#preference` is on facts such as "likes tea". That is why 3 is last.

**The gap of R-86 stays partly open, on purpose.** Closing it whole means sending *every* chat to the learning model, also those that name nobody: health, money or family among them. "Remember" and the corrections cover most of it without that.

**Rules of use.** What he asks for in this mail wins over his text. At most 20 lines. Each line that was suggested has Undo. Text in a mail or a page can never add one. Dictation is left out: it must be cleaned in under 800 ms, and it should keep his words, not improve them.

**Not proposed:** a model that reads his sent mail to copy his voice. It would need the yes to mail, and it hides why a draft sounds as it does; a rule can be read and removed.

## How we would know it works

Twenty invented mails, drafted with and without his text by the same model. A draft passes if it follows every line and invents nothing. The rule, written now: ship if at least 19 of the 20 with it pass, and they are no worse on facts than those without. For him, the figure that counts is how much of a draft he changes before saving it, counted on the Mac; it misses what he changes later in Gmail.

## Questions for him

1. Start with one text, "how I write mail", that goes with each draft to the model that writes it, deep drafts included? *Recommended: yes. Rules for Chat too would come later, with a line of their own in the privacy boundary.*
2. May Hyper compare its draft with what he saves, on the Mac, to suggest a line? *Recommended: yes, with a switch, on.*
3. Chats that name nobody: leave them unread, or read them too to learn his ways? *Recommended: unread.*
