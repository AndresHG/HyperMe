# What hears a voice: the run (#1384), 25 December 2026

The run of the plan in [docs/research](../research/2026-12-25-who-hears-a-voice.md), by its rule, written before
it. Tool: [`spikes/who-hears`](../../spikes/who-hears/README.md) at 9b25390. The owner's Mac (M1 Pro, macOS 26.6.2),
sound files only, no network during the run. The judging clips were heard once.

## In short

**By the rule, only the careful level passes.** (The owner has since preferred Apple's classifier, for a trial: see below.) So the owner chooses between it and what there is today: no meeting closes by
itself for lack of a voice. The plan said beforehand that the careful level is what we recommend if it passes. After this run that
means **recommended for a trial that closes nothing**. We are fairly sure that it is safe to try, and not at all sure that it gives him what he
asked for: in rooms like the three real ones here it would hardly ever close, which is the same as today.

| | Today: nothing | Careful level | `earshot` | Apple's classifier |
| --- | --- | --- | --- | --- |
| Normal voices heard, 39 needed | never closes | 40 of 40 | 40 of 40 | 40 of 40 |
| Voices over noise heard, 39 needed | never closes | 40 of 40 | 40 of 40 | 39 of 40 |
| Soft voices heard, all needed | never closes | 60 of 60 | **50 of 60** | **59 of 60** |
| Far voices heard, all needed | never closes | 60 of 60 | **44 of 60** | **59 of 60** |
| Starts with speech kept, all needed | 10 of 10 | 10 of 10 | 10 of 10 | 10 of 10 |
| Empty starts closed, 9 needed | none | 10 of 10 | 10 of 10 | 10 of 10 |
| Keys and music taken for a voice, not a limit | never closes | 80 of 80 | 43 of 80 | 12 of 80 |
| First load, worst of 10, up to 3 s | - | under 1 ms | under 1 ms | 145 ms |
| Two sides at real speed, up to 15% of a core | - | 0.02% | 0.13% | 1.0%, busy Mac |
| Memory at most, up to 400 MB | - | 29 MB | 29 MB | 111 MB, busy Mac |
| Limits | what we have | **passes** | out | out |

**What the careful level will not do.** It can tell some sound from none, not a voice from a noise:

- With keys or music on either side, an empty call never closes: 80 of 80 clips, and 10 of 10 starts with only typing.
- **In a room with somebody in it, it may hardly ever close.** The empty starts of this run had a steady made-up noise. The far
  English clips have the sound of three real meeting rooms, with four people in them, between turns, and there it said yes in the 5 seconds *before*
  the voice in 26 of 30 (12 of 12, 8 of 10 and 6 of 8 by room). In the far Spanish ones, whose room is made up, in 0 of 30. The other two said so in 1 of 30
  each. How to read it:
  - Those seconds are gaps of 2 seconds or more between the words and noises that the meeting's notes give, joined together. Breathing, paper and
    chairs are likely in them, the joins may add steps of their own, and a voice that the notes missed is possible: nobody listened.
  - It says nothing yet of an empty room, of the owner's own, or of the other side of a call.
  - The count was made after seeing the result. It changes no limit.

**The costly mistake, closing on somebody**, did not happen in the judging clips. In the tuning, the line that was taken missed 1 of 30 far
voices. And **a real far voice is hardly tested**: in 26 of the 30 real ones the room alone was enough for a yes, which leaves 4 real
clips and 30 with a made-up room.

**The classifier was close**: it missed 3 of 200 clips, all English, a short turn, through the call's codec. One soft and one far
put it out, by the rule. No limit is moved for it. It took no typing for a voice, and 12 of 40 pieces of music, all of
them sung.

## After the result: the owner prefers Apple's classifier

On 25 December 2026, having seen the three side by side, he wrote: «respecto al sistema de terminar las llamadas parece que la
opción de Apple/Mac funciona bien». **This is a preference stated after the result, and it goes against the rule's verdict, which stays
as written above**: by the rule the classifier is out. It is taken as the choice for a trial that closes nothing, not as a yes
to closing calls (#1560).

**The argument for it, checked on the judging answers** (counted after the result, so it is a reason to try and no proof). A meeting closes only if *no* voice is heard on
any side in 5 minutes. One missed clip is not one closed call. Do the misses come together?

| Turns, through the codec or not | Missed | Could be up to (one-sided, 95%) |
| --- | --- | --- |
| Of 1 to 2 seconds, through the codec | 3 of 47 | 16% |
| The same, English only | 3 of 24 | 29% |
| The same, English and real voices only | 3 of 20 | 34% |
| All the others: longer, or not through it | 0 of 153 | 2% |

- **For a wrong close**, everybody on both sides would have to say only things of a second or two for 5 minutes, and have every
  one missed. One longer turn was enough each time, 100 of 100. The 10 starts with speech
  were kept too, but they say little here: they do not go through the codec, and all three misses do.
- **The three misses are of three people**, and each of them was heard in other clips. Nobody was missed in all of theirs.
- **But there is some sign that low answers go together.** Some people get lower ones than others, more than chance would give (p = 0.02 to 0.06,
  by how it is counted, on 160 clips of real voices). The lowest one got 0.09 and 0.37 in two short turns, where the line is 0.2. So the chances of several misses cannot be multiplied as if
  they were independent.
- **The danger left**: a voice that is low, far or under noise, on the other side of the call, that says only a word or two at a time while the owner's side
  says nothing. The three misses were one of each. A voice that is always under the line is missed every time, and how many such there are is not known.
  Whispers, and voices lower than these, were not tested.

What it brings: it took no typing for a voice, and of the music only what is sung, 12 of 40. It heard a voice in the real rooms before anybody spoke in 1 of 30.

**The trial.** On his first 10 calls it only writes down when it would have closed: times, which side was heard, and yes or no; no sound and no
text, on his Mac only. The plan's pass mark stays: the reading after each call is the check, one missed voice and it stays off, and at least one of the 10 is a start with
nobody that it would have closed. Closing for real is asked of him afterwards, with the numbers. **Whether 0.4 waits for it is his to say again**: the
proposal is that it does not, but on 24 December he said that the rule comes back before 0.4 is released, and until he answers that stands. Before it is built in, its processor time and memory are measured again on a quiet Mac, above all whether it gives the
memory back: `run.py rounds`, three calls in one process, held to section 8 of the spec (15% of a core, 400 MB) and to at most 10 MB more than
before the first, 10 seconds after each, as in the plan, and also 2 minutes after, as the spec asks of a meeting that has closed. Apple's service may have 10 MB more at the end. If it breaks one, the numbers go to him first.

**A first try of that, not counted** (25 December, 14:34 to 14:55 UTC, a8de04f): the one-minute load went from 1.9 to 9.6, and at 8 or more a run
does not count. It gave 1.5 to 1.6% of a core and 113 MB at most. The memory was 48 MB before, and after the three calls 98, 48 and 104 MB at 10 seconds, and 73, 48
and 84 MB at 2 minutes, where the limit is 58. So it may well break that limit when it is counted.

**The counted run: it breaks the memory limit** (25 December, 15:28 to 15:50 UTC, 0ed312c, load 1.8 to 6.9):

| | Before | Call 1 | Call 2 | Call 3 | Limit |
| --- | --- | --- | --- | --- | --- |
| Processor, % of a core | - | 1.1 | 1.4 | 1.3 | 15 |
| Memory at most, MB | - | 102 | 104 | 105 | 400 |
| 10 seconds after, MB | 48 | 100 | 104 | 98 | 58 |
| 2 minutes after, MB | 48 | **48** | **104** | **89** | 58 |
| Apple's service, 2 minutes after, MB | 19 | 4 | 4 | 4 | 29 |

Processor time and the most it takes are well inside. The memory is not: at 10 seconds, the plan's limit, all three calls broke it, by 51 to 56 MB. At 2 minutes,
the spec's ("the same as before it"), two of three did, by 41 and 56 MB. In these three calls it did not add up; more calls were not tried, and nothing
was measured past 2 minutes. Call 1 gave all of it back at once after 24 seconds, so the others may only be late. Added to what the app had at rest on a hosted
Mac on 21 December (54 to 55 MB, another Mac and another program, so a sum and no measurement), it could come to some 95 to 111 MB, around the budget of 100.

**So it is not built into the app like this**, and the limits stay as they are. **What keeps the memory is not known.** One way of letting go was tried:
the detector was dropped without being told that the sound had ended. Whether telling it first, or a process of its own, gives the memory back is the
question of [the next page](../research/2026-12-25-detector-memory.md).

## What he would have accepted with the careful level

- **It closes nothing at first.** On his first 10 calls it only writes down when it would have closed. That is not built yet.
- **Those 10 calls hold back the release of 0.4.** One missed voice and it stays off, and the choice is opened again.
- At least one of the 10 has to be a start with nobody that it would have closed. That is the part in doubt, so one of them
  should be an empty start on purpose.
- The promise changes: not "if nobody has been heard" but "if nothing has been heard over the noise of the room" (R-53).
- Calls only at first, not meetings in a room.
- Closing for real also waits for two other answers of his: "Keep going" on the notice (#1536) and another side with no sound at all (#1537).

The question is on its card, #1560.

If the choice is opened again, the plan's second round comes first (the recognizer and Silero).

## What went otherwise than planned

1. **One fault in reading files**, before any detector heard any of the test's sound: `afconvert` refuses `--mix` for a file that is
   mono already. Fixed in 9b25390, with a check in `dry` that failed before. Rule, limits, labels and levels are as they were.
2. **The labels** were compared with Apple's 303 before any of the test's sound was heard (fc370a8): the five are there.
3. **The classifier's cost was taken on a busy Mac.** One-minute load: careful level 3.4 to 5.7, `earshot` 2.4 to 5.0, classifier 2.3
   to 15.4 (a browser and builds of other sessions).
4. **Its repeat, before the judging, was discarded**: it was to count only if the load stayed under 8, and it went from 3.3 to 11.0. It
   gave 1.1% of a core, 126 MB at most and a worst first load of 242 ms, but **99 MB ten seconds after it was let go, against 48 before**; the first try gave 12 against 54. The limit
   is 10 MB more than before. It is out by the
   rule in any case. Measured again on a quiet Mac after the owner's preference: see the counted run, above.
5. **New lines and size added to the app were not measured**, though the plan promised them: no option is built into the app. New
   crates: none for the careful level and the classifier, one for `earshot`, which brings no others.

## What the numbers cannot say

- None missed in 60 clips still allows up to 5% missed (one-sided, 95%). The clips of one person are not independent: with 12
  people and none missed, up to 22% of **people** could still go unheard, in each language.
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
