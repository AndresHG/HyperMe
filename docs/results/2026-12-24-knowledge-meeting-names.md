# Which way finds who a name means

24 December 2026. Rules: #1344, its rules for names as at `b10646b`. Invented meetings only, Claude Sonnet in sessions, one run each, no paid run. Nothing on time or cost.

**What was asked.** Which of three ways is built. It is a choice between designs and proves no rate of error.

**How.** 15 invented meetings of 930 to 1,118 words, 8 in Spanish and 7 in English. An address book of 45 pages, with five first names shared by two people. 163 facts with 189 names: 128 are a page and the talk settles which, 53 are somebody without a page, many with a first name or surname that a page has, and 8 the talk leaves open. The writer fixed who each name means and did not know the ways; the readers did not see it, which their list of opened files confirms.

**The rule, written first.** A way with a silent link to the wrong person is out, unless its design is mended and passes on new meetings. Then the simplest with 0.5 needless questions a meeting or fewer.

| | 1. Today's rules | 2. Whole names and the words that say which | 3. The model picks among the pages that fit |
| --- | --- | --- | --- |
| **Silent links to a wrong person** | **12** | **1** | **0** |
| Right links, of 128 | 74 | 105 | 128 |
| Needless questions, a meeting | 4.0 | 2.3 | 0 |
| The 8 open ones: asked | 8 | 8 | 8 |
| Calls to a model beyond the one that writes the facts | 0 | 0 | 1 |
| Sent beside the meeting | nothing | nothing | the name and one line of each page that fits |

- **Way 3 is the one for meetings.** Code finds the pages that fit, the model picks one, "somebody else" or "not sure", and copies the words that settle it. Code accepts only a page it offered, with words that are in the talk.
- **Way 1's 12** are what the verifier had found: a cousin, a new colleague or "Mr Brooks, no relation" linked to the page of that name.
- **Way 2's one** is a first name whose surname nobody said, with nothing copied to say it was another person.
- Way 2, with way 3 only for its questions, keeps that one wrong link.

**The code that was built, on the same meetings** (24 December, 20:40, `b0f1153`). The table above was worked out by a script from the answers. The real code of way 2, which is the step a command uses, gives:

| | Way 2, as built |
| --- | --- |
| Silent links to a wrong person | 1, the same one |
| Right links, of 128 | 98 |
| Needless questions, a meeting | 2.8 |
| The 8 open ones: asked | 8 |

It asks a little more than the script. The fix of that evening, for a longer page name over a short one, moved one right link to a question (99 before). Way 3's own step is not built yet.

**What this does not show**

- 189 names without a wrong link only says that the true rate is probably under 2%.
- The meetings are invented and clean: names are spelled well and no voice is mistaken for another. Real ones are harder.
- One writer, one model, one run. The call in the app is one request, not a session.
- Everybody in the address book has a good line. A page with a poor one gives the model less.
