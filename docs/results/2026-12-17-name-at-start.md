# The name at the start of a dictation, before issue 1021 (17 December 2026)

Counts from the owner's History on his Mac, read-only, with his yes of 17 December 2026 ("solo
cuentas": counts only). No transcript text or audio was printed, copied or kept. The counting
scripts ran from a scratch folder outside the repository and are not committed, since they read
his store.

- Machine: MacBook Pro, Apple M1 Pro, macOS 26.6.2
- Store: `~/Library/Application Support/HyperMe/history/history.sqlite3`, opened with
  `mode=ro`. Finished dictations (`state = 'done'`) only.
- Window: the last 14 days held dictations from 3 to 15 December 2026; the whole store goes
  back further.
- The words read: the speech transcript (`transcript`, before the dictionary), its first word
  after the greetings the router skips ("hey", "oye", "hola" and the rest), folded to lower case
  without accents.
- Routed means the dictation's trace holds a `router` span, which is written only when a
  dictation goes on as a command (`crates/hyperme-core/src/commands/stages.rs`). This counts
  the command key too, not only the name.
- Language: the language Speechmatics reported.

## Dictations and routing, last 14 days

| Language | Dictations | Routed | Pasted |
| --- | --- | --- | --- |
| English | 226 | 10 | 216 |
| Spanish | 142 | 10 | 132 |
| Other (ca, gl, it, ru, ur, yue) | 7 | 0 | 7 |
| All | 375 | 20 | 355 |

Seven dictations (1.9%) came back in a language that is neither English nor Spanish.

## The first word, last 14 days

| First word | English, routed | English, pasted | Spanish, routed | Spanish, pasted |
| --- | --- | --- | --- | --- |
| "Hyper" or "HyperMe" | 2 | 2 | 1 | 0 |
| A built-in misheard form (Háiper, Hiper, Jaiper, Aiper, Hayper) | 0 | 0 | 0 | 1 |
| A near form the new rule catches (issue 1021, AC-3) | 0 | 0 | 0 | 3 |

- The three dictations that began with the name or a built-in form and were pasted are all
  from 6 and 7 December 2026, before 0.2.0 (8 December). Each had words after the name.
- Of the three near forms, two have the same shape: a k, g or c sound, then "y…per", one edit
  from "hyper". They are from 7 December. The third is from 8 December.
- 17 of the 20 routed dictations do not begin with the name in the transcript. They came
  through the command key or through a heard form in the owner's own dictionary. His dictionary
  holds 20 entries, among them "Hyper" with 6 heard forms of his own and "HyperMe" with 3.
- A command lost to a form unlike the name ("Bert, what's on today?", 8 December) cannot be
  counted this way: nothing in the words marks it.

## The rule for near forms, and its false positives

The rule (issue 1021, AC-3, `route.rs`, `sounds_like_name`): an optional opening h, j, k, g or c;
then ai, ay, ae, ei, ey, i or y; then p, pp, b or bb; then er, ers, ar, or, ir, ur, re, r or rs.

| Check | Matches |
| --- | --- |
| The owner's whole store (514 dictations): first words the rule adds | 3, all Spanish and pasted (the near forms above) |
| The same, among English dictations | 0 |
| `/usr/share/dict/words` (macOS, 235,976 words), words of the pattern's shape | 11. Two are the name's own forms (hiper, hyper); the other 9 are excluded in code (cypre, gibber, giber, gipper, gypper, jibber, jipper, kibber, kipper), as is "hipper" |
| Edit distance 1 from the name's forms, for comparison | 24 English words (piper, viper, wiper, hiker, hamper, harper, …) |
| Edit distance 2, for comparison | 418 English words (after, appear, diaper, cider, …) |

Whether the three Spanish near forms were meant as the name is not known: telling would mean
reading or hearing them, which the owner's yes did not cover. No Spanish word list was available
on the Mac, so Spanish collisions were checked only against the dictionary's own words and by
hand. The router reads only the first non-greeting word, and only in the first three words.
