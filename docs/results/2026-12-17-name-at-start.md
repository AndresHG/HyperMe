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
- Routed means the dictation's trace holds a `router` span, which is written only in the command
  stages (`crates/hyperme-core/src/commands/stages.rs`). This counts the command key too, not
  only the name. A question asked by voice takes another path with no `router` span, and its
  own trace (11 in the store) carries no link to its dictation, so a dictated question is
  counted here as pasted. The routed counts are therefore a floor.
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
- Two of the three near forms are from 7 December, one from 8 December. Their words were not
  read.
- 17 of the 20 routed dictations do not begin with the name in the transcript. They came
  through the command key or through a heard form in the owner's own dictionary. His dictionary
  holds 20 entries, among them "Hyper" with 6 heard forms of his own and "HyperMe" with 3.
- A command lost to a form unlike the name (one reported on 8 December) cannot be counted this
  way: nothing in the words marks it.

## The rule for near forms, and its false positives

The rule (issue 1021, AC-3, `route.rs`, `sounds_like_name`): an optional opening h, j, k, g or c;
then ai, ay, ae, ei, ey, i or y; then p, pp, b or bb; then er, ers, ar, or, ir, ur or re. The
first word counts as the name only when a pause mark follows it or a greeting comes before it.

| Check | Matches |
| --- | --- |
| The owner's whole store (514 dictations): first words of the pattern's shape, not counting the pause rule | 3, all Spanish and pasted (the near forms above) |
| The same, among English dictations | 0 |
| `/usr/share/dict/words` (macOS, an old Webster list, 235,976 words) | 11 of the pattern's shape. Two are the name's own forms (hiper, hyper); the rest are excluded in code |
| LibreOffice hunspell `es_ES` (55,425 base words, 17 December 2026) | eibar, gibar, hipar: excluded in code |
| LibreOffice hunspell `en_US` (48,252) and `en_GB` (94,476) | cyber, gibber, gypper, hipper, Jaipur, kipper, Kippur (and "ipr", which the final pattern no longer matches): excluded in code |
| Found by the two reviews of PR 1022 | kyber, ciber, Kiper, Ibar, Ibor, Ipar, Iber, Hibor, Kaiber: excluded in code |
| Edit distance 1 from the name's forms, for comparison | 24 English words (piper, viper, wiper, hiker, hamper, harper, …) |
| Edit distance 2, for comparison | 418 English words (after, appear, diaper, cider, …) |

With the pause rule, 1 of the 3 near forms would have routed (a pause mark followed it); none
came after a greeting. Without the rule, all 3 would have. Decision card 1023 asks the owner
which to keep.

Whether the three Spanish near forms were meant as the name is not known: telling would mean
reading or hearing them, which the owner's yes did not cover. The hunspell lists hold base forms
only, so a plural of the pattern's shape could still be missing. The pause rule is the main
guard: a name-shaped word that opens an ordinary sentence has no comma after it. The router
reads only the first non-greeting word, and only in the first three words.
