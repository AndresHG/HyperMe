# What hears a voice: the run (#1384), 25 December 2026

The run of the plan in [docs/research](../research/2026-12-25-who-hears-a-voice.md), by its rule, written before
it. Tool: [`spikes/who-hears`](../../spikes/who-hears/README.md) at 9b25390. The owner's Mac (M1 Pro, macOS 26.6.2),
sound files only, no network during the run. The judging clips were heard once.

## In short

**By the rule, only the careful level passes**, so the owner chooses between it (recommended) and what there is today: no
meeting closes by itself for lack of a voice. The other two are out:

| | Careful level | `earshot` | Apple's classifier |
| --- | --- | --- | --- |
| Soft voices heard, all needed | 60 of 60 | 50 of 60 | 59 of 60 |
| Far voices heard, all needed | 60 of 60 | 44 of 60 | 59 of 60 |
| Starts with speech kept, all needed | 10 of 10 | 10 of 10 | 10 of 10 |
| Empty starts closed, 9 needed | 10 of 10 | 10 of 10 | 10 of 10 |
| Keys and music taken for a voice, not a limit | 80 of 80 | 43 of 80 | 12 of 80 |
| Limits | **passes** | out | out |

**What the careful level will not do.** It hears any sound that stands out, not voices:

- With keys or music on either side, an empty call never closes: 80 of 80 clips, and 10 of 10 starts with only typing.
- **In a real room it may hardly ever close.** The empty starts of this run had a steady made-up noise. In the far English
  clips, whose room is a real one, it said yes in the 5 seconds *before* anybody spoke in 26 of 30. In the far
  Spanish ones, whose room is made up, in 0 of 30. The other two said so in 1 of 30 each. This count by language was made
  after seeing the result: it changes no limit, but it is the most useful number here.
- For the same reason, its 30 of 30 far English voices do not show that it heard the voice: the room alone was enough.

These are the harmless mistakes: a meeting stays open. The costly one, closing on somebody, did not happen in any clip.

**The classifier was close**: it missed 3 of 200 clips, all English, a short turn, through the call's codec. One soft and one far
put it out, by the rule. No limit is moved for it. It took no typing for a voice, and 12 of 40 pieces of music, all of
them sung.

**What comes next, whatever he chooses:** the plan's last gate. On his first 10 calls it only writes down what it
would have done. At least one of them has to be a start with nobody that it would have closed; from the numbers above, that is the part
in doubt. If it never closes one, the choice is opened again.

## What went otherwise than planned

1. **One fault in reading files**, before any detector heard any of the test's sound: `afconvert` refuses `--mix` for a file that is
   mono already. Fixed in 9b25390, with a check in `dry` that failed before. Rule, limits, labels and levels are as they were.
2. **The labels** were compared with Apple's 303 before any of the test's sound was heard (fc370a8): the five are there.
3. **The classifier's cost was taken on a busy Mac.** One-minute load: careful level 3.4 to 5.8, `earshot` 2.3 to 5.3, classifier 3.5
   to 15.4 (a browser and builds of other sessions).
4. **Its repeat was discarded**, since a build began in its last minute (load 3.3 to 11.0). It gave 1.1% of a core and 126 MB
   at most, but **99 MB ten seconds after it was let go, against 48 before**; the first try gave 12 against 54. The limit
   is 10 MB more than before. So whether the classifier gives its memory back is not known. It is out in any
   case; this has to be measured again on a quiet Mac if it ever comes back.

## What the numbers cannot say

- None missed in 60 clips still allows up to 5% missed (one-sided, 95%), with 12 people in each language.
- Soft is speech turned down, not whispering. Far Spanish is made up. The real English is mostly not of native speakers.
- Nobody listened to the clips to check them.

## The judging, whole

`python3 -B run.py judge`, 13:52:30 to 13:54:57 UTC. 356 clips and starts.

### Yeses, by kind

| Kind | level | earshot | classifier |
| --- | --- | --- | --- |
| its line | 6 dB over the floor for 0.2 s of 2 | score 0.3 for 0.16 s of 1 | confidence 0.2 in a window of 3 s |
| normal | 40 of 40 | 40 of 40 | 40 of 40 |
| soft | 60 of 60 | 50 of 60 | 59 of 60 |
| far | 60 of 60 | 44 of 60 | 59 of 60 |
| noise | 40 of 40 | 40 of 40 | 39 of 40 |
| talk | 10 of 10 | 10 of 10 | 10 of 10 |
| keys | 40 of 40 | 3 of 40 | 0 of 40 |
| music | 40 of 40 | 40 of 40 | 12 of 40 |
| quiet | 0 of 30 | 0 of 30 | 0 of 30 |
| zeros | 0 of 10 | 0 of 10 | 0 of 10 |
| empty | 0 of 10 | 0 of 10 | 0 of 10 |
| typing | 10 of 10 | 10 of 10 | 0 of 10 |
| spain | 6 of 6 | 6 of 6 | 6 of 6 |
| Failures | 0 | 0 | 0 |
| Nothing (today) | no meeting is ever closed | no meeting is ever closed | no meeting is ever closed |

### The same, in parts

| Part | level | earshot | classifier |
| --- | --- | --- | --- |
| normal, lang es | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, lang en | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, codec False | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, codec True | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, short False | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, short True | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, made False | 20 of 20 | 20 of 20 | 20 of 20 |
| normal, made True | 20 of 20 | 20 of 20 | 20 of 20 |
| soft, lang es | 30 of 30 | 28 of 30 | 30 of 30 |
| soft, lang en | 30 of 30 | 22 of 30 | 29 of 30 |
| soft, codec False | 30 of 30 | 26 of 30 | 30 of 30 |
| soft, codec True | 30 of 30 | 24 of 30 | 29 of 30 |
| soft, short False | 30 of 30 | 28 of 30 | 30 of 30 |
| soft, short True | 30 of 30 | 22 of 30 | 29 of 30 |
| soft, room -65 | 30 of 30 | 27 of 30 | 29 of 30 |
| soft, room -60 | 30 of 30 | 23 of 30 | 30 of 30 |
| far, lang es | 30 of 30 | 24 of 30 | 30 of 30 |
| far, lang en | 30 of 30 | 20 of 30 | 29 of 30 |
| far, codec False | 30 of 30 | 23 of 30 | 30 of 30 |
| far, codec True | 30 of 30 | 21 of 30 | 29 of 30 |
| far, short False | 30 of 30 | 26 of 30 | 30 of 30 |
| far, short True | 30 of 30 | 18 of 30 | 29 of 30 |
| noise, lang es | 20 of 20 | 20 of 20 | 20 of 20 |
| noise, lang en | 20 of 20 | 20 of 20 | 19 of 20 |
| noise, codec False | 20 of 20 | 20 of 20 | 20 of 20 |
| noise, codec True | 20 of 20 | 20 of 20 | 19 of 20 |
| noise, short False | 20 of 20 | 20 of 20 | 20 of 20 |
| noise, short True | 20 of 20 | 20 of 20 | 19 of 20 |
| noise, made False | 20 of 20 | 20 of 20 | 19 of 20 |
| noise, made True | 20 of 20 | 20 of 20 | 20 of 20 |
| noise, under keys | 14 of 14 | 14 of 14 | 13 of 14 |
| noise, under murmur | 13 of 13 | 13 of 13 | 13 of 13 |
| noise, under fan | 13 of 13 | 13 of 13 | 13 of 13 |
| talk, lang es | 6 of 6 | 6 of 6 | 6 of 6 |
| talk, lang en | 4 of 4 | 4 of 4 | 4 of 4 |
| talk, away False | 5 of 5 | 5 of 5 | 5 of 5 |
| talk, away True | 5 of 5 | 5 of 5 | 5 of 5 |
| talk, at_once False | 7 of 7 | 7 of 7 | 7 of 7 |
| talk, at_once True | 3 of 3 | 3 of 3 | 3 of 3 |
| keys, codec False | 20 of 20 | 1 of 20 | 0 of 20 |
| keys, codec True | 20 of 20 | 2 of 20 | 0 of 20 |
| music, codec False | 20 of 20 | 20 of 20 | 6 of 20 |
| music, codec True | 20 of 20 | 20 of 20 | 6 of 20 |
| music, made False | 20 of 20 | 20 of 20 | 8 of 20 |
| music, made True | 20 of 20 | 20 of 20 | 4 of 20 |
| music, sung False | 17 of 17 | 17 of 17 | 0 of 17 |
| music, sung True | 23 of 23 | 23 of 23 | 12 of 23 |
| quiet, codec False | 0 of 15 | 0 of 15 | 0 of 15 |
| quiet, codec True | 0 of 15 | 0 of 15 | 0 of 15 |
| quiet, room -65 | 0 of 10 | 0 of 10 | 0 of 10 |
| quiet, room -60 | 0 of 10 | 0 of 10 | 0 of 10 |
| quiet, room -55 | 0 of 10 | 0 of 10 | 0 of 10 |
| zeros, codec False | 0 of 5 | 0 of 5 | 0 of 5 |
| zeros, codec True | 0 of 5 | 0 of 5 | 0 of 5 |

### When, and who

| What | level | earshot | classifier |
| --- | --- | --- | --- |
| yes in the 5 s before a voice, normal | 0 of 40 | 0 of 40 | 0 of 40 |
| yes in the 5 s before a voice, soft | 0 of 60 | 0 of 60 | 0 of 60 |
| yes in the 5 s before a voice, far | 26 of 60 | 1 of 60 | 1 of 60 |
| yes in the 5 s before a voice, noise | 17 of 40 | 13 of 40 | 13 of 40 |
| yes in the 5 s before keys or music | 0 of 80 | 0 of 80 | 0 of 80 |
| seconds after the first word, median and worst | 0.2, 3.1 | 0.2, 6.9 | 1.0, 5.5 |
| people with none missed, es | 12 of 12 | 6 of 12 | 12 of 12 |
| people with none missed, en | 12 of 12 | 3 of 12 | 9 of 12 |

### Cost

| What | level | earshot | classifier |
| --- | --- | --- | --- |
| first load in a new process, median and worst of 10, ms | 0, 0 | 0, 0 | 119, 145 |
| second load, ms | 0, 0 | 0, 0 | 66, 69 |
| two sides at real speed, % of a core | 0.0 | 0.1 | 1.0 |
| memory before, at most, and 10 s after, MB | 28, 29, 29 | 28, 29, 29 | 54, 111, 12 |

### The rule

| What | level | earshot | classifier |
| --- | --- | --- | --- |
| limits broken | none | soft: 50 of 60; far: 44 of 60 | soft: 59 of 60; far: 59 of 60 |
| yeses on keys and music | 80 | 43 | 12 |

Out since the tuning: none

**The owner chooses between the careful level (recommended) and nothing else: no other passed.**

Most clips of one kind heard by one person: 6

## The tuning, whole

`python3 -B run.py tune`, 13:27:15 to 13:28:31 UTC. 174 other clips and starts, of other people and songs.

| Option | Line | normal | soft | far | noise | talk | keys | music | quiet | zeros | empty | typing | |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| level | 6 dB over the floor for 0.2 s of 2 | 20 of 20 | 30 of 30 | 29 of 30 | 20 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 | **taken** |
| level | 6 dB over the floor for 0.4 s of 2 | 20 of 20 | 30 of 30 | 29 of 30 | 20 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| level | 9 dB over the floor for 0.2 s of 2 | 20 of 20 | 30 of 30 | 29 of 30 | 20 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| level | 9 dB over the floor for 0.4 s of 2 | 20 of 20 | 30 of 30 | 29 of 30 | 19 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| level | 12 dB over the floor for 0.2 s of 2 | 20 of 20 | 26 of 30 | 27 of 30 | 12 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| level | 12 dB over the floor for 0.4 s of 2 | 20 of 20 | 25 of 30 | 22 of 30 | 9 of 20 | 2 of 2 | 20 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| earshot | score 0.3 for 0.16 s of 1 | 20 of 20 | 23 of 30 | 16 of 30 | 20 of 20 | 2 of 2 | 2 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 | **taken** |
| earshot | score 0.3 for 0.32 s of 1 | 20 of 20 | 22 of 30 | 13 of 30 | 20 of 20 | 2 of 2 | 0 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 2 of 2 |  |
| earshot | score 0.5 for 0.16 s of 1 | 20 of 20 | 20 of 30 | 11 of 30 | 19 of 20 | 2 of 2 | 0 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| earshot | score 0.5 for 0.32 s of 1 | 20 of 20 | 18 of 30 | 9 of 30 | 18 of 20 | 2 of 2 | 0 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| earshot | score 0.7 for 0.16 s of 1 | 20 of 20 | 13 of 30 | 6 of 30 | 18 of 20 | 2 of 2 | 0 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| earshot | score 0.7 for 0.32 s of 1 | 20 of 20 | 11 of 30 | 6 of 30 | 18 of 20 | 2 of 2 | 0 of 20 | 20 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| classifier | confidence 0.2 in a window of 1 s | 20 of 20 | 28 of 30 | 28 of 30 | 20 of 20 | 2 of 2 | 0 of 20 | 8 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| classifier | confidence 0.2 in a window of 3 s | 20 of 20 | 28 of 30 | 29 of 30 | 20 of 20 | 2 of 2 | 0 of 20 | 5 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 | **taken** |
| classifier | confidence 0.4 in a window of 1 s | 20 of 20 | 27 of 30 | 25 of 30 | 20 of 20 | 2 of 2 | 0 of 20 | 5 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| classifier | confidence 0.4 in a window of 3 s | 20 of 20 | 28 of 30 | 28 of 30 | 20 of 20 | 2 of 2 | 0 of 20 | 4 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| classifier | confidence 0.6 in a window of 1 s | 20 of 20 | 23 of 30 | 18 of 30 | 18 of 20 | 2 of 2 | 0 of 20 | 4 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |
| classifier | confidence 0.6 in a window of 3 s | 20 of 20 | 25 of 30 | 23 of 30 | 19 of 20 | 2 of 2 | 0 of 20 | 1 of 20 | 0 of 15 | 0 of 5 | 0 of 10 | 0 of 2 |  |

Failures: {'level': 0, 'earshot': 0, 'classifier': 0}
Out, with no line left: none

Fingerprints of the two sets, as `make` printed them (13:25:31 to 13:27:15 UTC):

```
tune 174 files a7dddcaf909c22614d7c6007085e326020e12e7eaae90b7d7a373229ceeeb83e
judge 356 files 3c79378455d19dcdcca3826b373c9c8c445077454d9d6740f32fff079efdecb2
```
