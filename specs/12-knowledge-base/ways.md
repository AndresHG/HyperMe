# Learning how he likes things done, and his tone

**Draft, 28 December 2026. Design only: nothing here is built or decided.** Asked for by the owner through the coordinator. Part of [the spec](spec.md).

**In one line:** keep "how you like things" as a few short rules on his own page, let Hyper use them when it writes for him, and learn new ones from what he corrects, each with his yes.

## What there is, and the gap

- **Nothing that writes reads anything about him.** Mail drafts have one fixed style ("formal: full punctuation, a greeting on its own line…"). Dictation has fixed tones by app. The Style page is planned and does not exist.
- His own page, `me.md`, takes what he tells Hyper to remember. A fact can be marked `#preference`, and nothing uses the mark: only the model that writes down facts reads that page.
- **Chat does not teach this, for two reasons.** A chat is read only if it names a person, company or project with a page, and his own page does not count (R-86). And the reading prompt says never to write down "what the user wants done". So "always answer me in short lists" is lost.
- The card of a mail draft has both texts in memory when he presses Enter, what Hyper wrote and what he sent. They are never compared.
- The pattern exists: the dictionary learns a word after he corrects it twice, with Undo and a switch.

## The proposal, in this order

| | What it does | Leaves the Mac | Waits for his yes |
| --- | --- | --- | --- |
| **1. He says it, Hyper uses it** | "Hyper, remember that I close my mails with *Un saludo*" becomes a rule on his page. Drafts and Chat follow it | **New:** those rules go with each draft to the Email model, and with each question to the Chat model. Only rules, never other facts, and none marked private | He said it: that is the yes |
| **2. From what he corrects** | Code compares the draft with what he sent: greeting, closing, length, *tú* or *usted*. The same change three times asks: "You always take out the greeting. Leave it out from now on?" | Nothing to find it. Then as in 1 | Always, one rule at a time |
| **3. From Chat** | In a chat that is read anyway, a lasting wish ("always", "from now on", "I prefer") may be written down as a rule. "Make this one shorter" is not one | Nothing more than today | Always, on the Knowledge page |

**The gap of R-86 stays partly open, on purpose.** Closing it whole means sending *every* chat to the learning model, also those that name nobody: health, money or family among them. "Remember" and the corrections cover most of it without that.

**Rules of use.** What he asks for in this mail wins over his rules, and his rules win over the fixed style. A rule says where it holds: mail, Chat or both. They are at most 20 lines, are seen and changed on the Knowledge page and in the files, and each has Undo. Text in a mail or a page can never make a rule. Dictation is left out: it must be cleaned in under 800 ms, and it should keep his words, not improve them.

**Not proposed:** a model that reads his sent mail to copy his voice. It would need the yes to mail, and it hides why a draft sounds as it does; a rule can be read and removed.

## How we would know it works

Twenty invented mails, drafted with and without the rules by the same model. A draft passes if it follows every rule and invents nothing. The rule, written now: ship if the drafts with rules follow at least 19 of 20 and are no worse on facts than those without. For him, the figure that counts is how much of a draft he changes before sending, counted on the Mac.

## Questions for him

1. May his rules go with each draft and each question in Chat to the provider he uses there? *Recommended: yes. It needs a line in the privacy boundary.*
2. May Hyper compare its draft with what he sent, on the Mac, to suggest a rule? *Recommended: yes, with a switch, on.*
3. Chats that name nobody: leave them unread, or read them too to learn his ways? *Recommended: unread.*
