# Word search over short facts, Spanish and English

22 December 2026. For [the knowledge base proposal](../research/2026-12-22-knowledge-base.md), section 6.7. Invented facts only; no model, no network.

- **What**: 10,000 invented facts ("person, verb, object, place"), SQLite FTS5, `unicode61` keeping accents apart, folded beforehand. 200 questions a cell, five invented worlds.
- **Machine**: the owner's Mac (arm64, macOS 26.6.2), Python 3.15.3, SQLite 3.55.0. Other builds were running (load about 20 to 29), so **no speed is reported**. Load does not
  change which facts are found.
- **Score**: the right fact is among the first ten. Mean, with the lowest and highest cell: five worlds, two language pairs each.

| Question | Method | Same language | Across languages |
| --- | --- | --- | --- |
| Names the person | words | 97 (96 to 98) | 94 (91 to 98) |
| | words and stems | 96 (94 to 98) | 94 (92 to 98) |
| | + fact's words in the other language | 96 (95 to 98) | 97 (94 to 98) |
| | person first, + fact's words | 97 (96 to 98) | 97 (94 to 98) |
| No person, other wording | words | 79 (74 to 84) | 16 (11 to 22) |
| | words and stems | 75 (68 to 79) | 24 (20 to 30) |
| | + question translated, one word each | 75 (68 to 79) | 76 (70 to 79) |
| | + fact's words in the other language | 76 (72 to 80) | 74 (68 to 77) |
| | place first, words and stems | 83 (79 to 88) | 25 (20 to 32) |
| | place first, + fact's words | 85 (84 to 87) | 82 (76 to 85) |
| No person, other word form | words | 18 (14 to 20) | 16 (11 to 22) |
| | words and stems | 82 (78 to 85) | 23 (17 to 30) |
| | + question translated, one word each | 82 (78 to 86) | 75 (70 to 79) |
| | + fact's words in the other language | 83 (80 to 86) | 81 (76 to 84) |
| | place first, words and stems | 83 (79 to 86) | 24 (20 to 32) |
| | place first, + fact's words | 85 (82 to 86) | 82 (76 to 86) |

**Limits.** Every fact follows one template with two or three synonyms a word, so a translation is always one of the known words. The stemmer is a short suffix list, not `frostem`. A run that adds
every known synonym in the other language scored 100% across languages; it is left out because it uses the answer key's own word list.
