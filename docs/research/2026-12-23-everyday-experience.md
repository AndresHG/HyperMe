# What would make HyperMe part of every day

> **Status, 24 December 2026: research only.** Nothing here is decided, and none of it is in any
> version. The owner has shelved the subject and will come back to it another day. One answer he did
> give: for now, "send it" does not press Return. The order, the proposals and the versions named
> below are this note's own.
>
> **Alerts were decided elsewhere.** This note was written before
> [spec 1291](../../specs/1291-alerts/spec.md) was approved (23 December 2026, not built yet). That
> spec, not this note, holds for the alert at the hour, "Remind me later", the pause, and to-dos that
> wait during a call. Sections 2.3, 5, 6 (row 5) and 7.5 and question 4 describe the state before it.

Research, 23 December 2026, on master `d8988a1` (0.3.3 released, 0.3.4 on its way). It looks at the product as its user lives it and ends with a ranked shortlist for the
owner. Not covered, because other threads have them: the phone app, meetings, deep runs, the
knowledge base, and Hyper's animations (spec 1276).

## 1. The finding

**The next gain in daily use is probably not another capability. It is that what HyperMe already
does gets found, and does not let you down at the moment you lean on it.**

- **It is not found.** The first-run guide teaches holding a key and never says "Hyper, …". No page
  lists what you can say.
- **It asks for one way of using your hands.** Holding a key is what is taught; the double tap is not,
  and the mouse cannot start a dictation into another app.
- **It lets you down at the edges.** A to-do due at 17:00 alerts at 16:50 and never at 17:00. After a
  restart HyperMe is not there until you open it. With no fallback speech provider set, a dropped
  network ends the recording and the rest is lost.
- **Part of this was already decided and never built** (section 5). That comes before new ideas.

The five new ideas (section 7), in order: let people tap instead of hold; teach commands by using one;
start a dictation with the mouse; turn a dictation into a to-do or a command; stay quiet in a call.

**Confidence.** High that the gaps exist: they were read in the code, though not run. Medium that
the first two ideas belong in the five. Low on the last three: they tie, one point above the next. **Cannot tell
yet** how people other than the owner behave: there are no other users to ask and no telemetry, by
decision.

## 2. A day with HyperMe as it is

**[C]** read in the code or docs at `d8988a1`; **[A]** my assumption. Nothing was run, and the
owner's data was not opened; the counts in 2.4 were already published in this repository.

### 2.1 Installing it, and the first ten minutes

| Moment | What the person wants | What happens | Where they may give up |
| --- | --- | --- | --- |
| Download and open | To see it work | About six actions, among them System Settings → Privacy & Security → Open Anyway, since the app is not notarised (decided) [C] | The security warning [A] |
| Permissions | To know why | Three: microphone, Accessibility, Input Monitoring [C] | The third one [A] |
| Keys | Not to need them | Two sign-ups (Speechmatics and Groq); both must pass Test; nothing can be tried first, and there is no skip [C] | **Most likely here** [A] |
| Try it | To feel it | One dictation in a box. "Click in the box, hold fn and say anything." [C] | |
| After Done | To know what next | The window closes. Home does not open. Nothing has said that Hyper takes commands, to-dos, mail or calendar [C] | They leave thinking it is a dictation app [A] |

### 2.2 The first week

- Commands are mentioned in one line of the sidebar, one line on Home and the empty lines of the
  quick sheet. The Commands page is a log of what you said, not a list of what you can say [C].
- Hold is the default. Hands-free exists (double tap within 400 ms) but the guide does not teach it,
  and no setting says "tap to start, tap to stop" [C].
- After a restart HyperMe does not start. No code registers it at login; `docs/UX.md` plans it [C].
  The key then does nothing, and nothing says why.

### 2.3 A normal day

| Moment | What happens | Steps |
| --- | --- | --- |
| Morning | A card on weekdays, from 06:00 at first presence or at 09:30. Its times are not in Settings [C] | 0 |
| Dictating | Hold, speak, release. Median 562 ms from release to text (about 22 days, `docs/results/2026-12-21-perf-fluidity.md`) | 1 |
| A wrong word | Fixing it in the field is watched for up to 60 s and learned at the second time. By hand: History, the row's menu, Fix a word [C] | 5 to 6 by hand |
| "That should be a to-do" | No action on a dictation makes one. Say it again as a command, or copy and type it [C] | 4 or more |
| "It was for Hyper" | A command whose name was not heard is pasted as text. The other way exists ("Paste as text" on a card); this way does not [C] | Delete, and say it again |
| Paste it again | Menu bar → Paste last dictation. No shortcut [C] | 2 |
| Before a meeting | A card 2 minutes before, with Join [C] | 1 |
| A to-do with an hour | A card 10 minutes before; nothing at the hour; if you set it less than 10 minutes ahead, **nothing at all** [C] | |
| In a call, or sharing the screen | Cards appear as usual, above full-screen apps [C] | Close it in front of others |
| Evening | Nothing. A summary is designed and deferred by the owner [C] | |

The reminder behaviour follows spec 92 (R-22, "default 10 minutes before"), so it is a gap in the
spec, not a bug (`app/src-tauri/src/tasks/nudges.rs`: `at: due - DUE_LEAD`, kept only if `n.at > now`).

### 2.4 How much commands are used

`docs/results/2026-12-17-name-at-start.md` counted the owner's finished dictations over 14 days:
**375, of which 20 were routed as commands (about 5%)**. It calls the 20 a floor, since spoken
questions are counted elsewhere; 17 of them came by the command key or by forms in his own dictionary. Six more began with the name, or something close to it, and were
pasted. The window straddles the release of commands (0.2.0, 8 December), so 5% understates today.
It is one person, who knows every command, so
it **cannot show** that commands are hard to find.

What it may show is that people mostly want dictation. Section 9 takes that seriously.

### 2.5 A bad day

| What goes wrong | What happens [C] | What it costs |
| --- | --- | --- |
| The network drops while you speak | **With a fallback speech provider set**, it keeps listening and sends everything on release (`fallback.rs`, `State::Dropped`; spec 96, R-26). **Without one**, once a send fails, "Connection lost · Retry" and the microphone stops (`dictation.rs`). What came before is on disk. How long after the drop this happens was not measured | Without a fallback, the rest of your words |
| The network comes back | Nothing. You must remember, and press Retry | A forgotten dictation |
| The speech account has no credit | For AssemblyAI, the card says "Connection lost" | You look for the fault in the wrong place |
| The key is rejected | "Key rejected · Retry". Retry cannot fix it, and nothing opens the setting | Same |
| No text box in front | In another app I found no check: it says it pasted | Words seem to vanish; they are in History |
| Paste fails | A message with no retry; Paste last is in the menu | 2 steps, if you know |

## 3. What the field shows

Read on 23 December 2026. **[P]** the page itself was read; **[S]** seen only through a search
summary, so weaker. "Own claim" means the company says it about itself.

**First success**

- Superhuman's former head of growth: optional checklists and tooltips did nothing; a full-screen
  step with a good default raised completion of a set-up step from 30% to over 98%, and practising
  in a safe inbox worked. Own claim. [P]
  ([First Round Review](https://review.firstround.com/superhuman-onboarding-playbook/))
- People stop exploring voice assistants early. Press reports of Amazon's internal documents say 15
  to 25% of new Alexa users were inactive in their second week in some years, and that people find
  the features they will use within about three hours. Amazon called the figures wrong or old. [S]
  ([Bloomberg, 2021](https://www.bloomberg.com/news/articles/2021-12-22/amazon-s-voice-controlled-smart-speaker-alexa-can-t-hold-customer-interest-docs))
- A study of why people leave smart speakers unused names poor discoverability and a wrong idea of
  what they can do among four causes. [S] ([arXiv 2306.05741](https://arxiv.org/pdf/2306.05741v1.pdf))

**What brings people back, and what drives them away**

- Wispr Flow asked its critics what was wrong and over 700 answered. It did not publish the answers.
  The press names three subjects: the bar covering buttons, reliability, and cleanup that changed
  words nobody asked it to touch. [P]
  ([Digital Trends, 29 July 2026](https://www.digitaltrends.com/computing/wispr-flow-asked-its-haters-what-was-wrong-and-more-than-700-people-answered/))
- When a dictation fails, Wispr keeps the audio, but recovering it on the desktop is by hand; its
  page does not say whether it keeps recording. [P]
  ([docs](https://docs.wisprflow.ai/articles/2503460374-retry-failed-transcriptions)) Its iPhone
  notetaker does transcribe offline recordings on reconnecting (19 November 2026). [P]
  ([what's new](https://wisprflow.ai/whats-new))
- Handy, the most used open-source app in our list: one idea with 12 votes is a shortcut
  to paste the last transcript; an older one asks for separate keys for tap and hold (8).
  VoiceInk has two requests for a double tap (6 and 5). Small counts, and people who file issues are
  not typical. [P] ([Handy 1379](https://github.com/cjpais/Handy/discussions/1379),
  [Handy 170](https://github.com/cjpais/Handy/discussions/170),
  [VoiceInk 531](https://github.com/Beingpax/VoiceInk/issues/531),
  [VoiceInk 450](https://github.com/Beingpax/VoiceInk/issues/450))
- Correcting costs more than dictating: a Microsoft paper of 2003 says users spent much more time on
  corrections than on dictating new text. Recognition was far worse then. [S]
  ([Larson and Mowatt](https://www.microsoft.com/en-us/research/uploads/prod/2021/06/Larson-Mowatt-2003-speech-error-correction-the-story-of-the-alternates-list.pdf))
- In a Hacker News thread about Handy, the reasons not to dictate were being overheard, corrections,
  and slow starts on Bluetooth. [P] ([thread](https://news.ycombinator.com/item?id=46628397))

**Being proactive without being a nuisance**

- Five days with 15 developers: 52% engaged with a suggestion made at a natural break, and 62% of
  those made in the middle of a task were dismissed. [P for the abstract, S for the 15]
  ([arXiv 2601.10253](https://arxiv.org/abs/2601.10253))
- 18 developers in a lab: proactive help was faster than asking, and also disrupted; showing that the
  assistant was present reduced the disruption. [P] ([arXiv 2502.18658](https://arxiv.org/abs/2502.18658))
- Both are about coding. That they carry over to a card about a meeting is my inference.

**Rituals**

- A review says most people who leave Sunsama had stopped doing its morning ritual, not found it
  broken. One reviewer, no data. [P] ([Dupple](https://dupple.com/tools/sunsama)) It argues against
  making HyperMe depend on a daily ceremony, and is mild support for leaving the evening summary
  deferred.

**Products that failed**

- Humane's pin was withdrawn within a year; commentators point to weak basics with nothing to fall
  back on. Rewind was wound down when Meta bought its maker. [S]
  ([Engadget](https://www.engadget.com/ai/the-humane-ai-pin-debacle-is-a-reminder-that-ai-alone-doesnt-make-a-compelling-product-190119112.html),
  [TechCrunch](https://www.techcrunch.com/2025/12/05/meta-acquires-ai-device-startup-limitless/))
  The lesson I take, as opinion: the basic act must work every time before the assistant matters.

**When typing hurts**

- Vendors that sell to people with sore hands say holding a key is itself the problem. They sell the
  alternative. [S] ([Voibe](https://www.getvoibe.com/resources/best-dictation-software-for-rsi/))
- Wispr offers three ways without holding: a shortcut, a double tap, and a click on its bar. [P]
  ([docs](https://docs.wisprflow.ai/articles/6391241694-use-flow-hands-free)) HyperMe has the double
  tap and does not teach it.
- One person ended 145 dictations with "press enter": 106 worked (73%). [P]
  ([Prommer, 19 October 2026](https://prommer.net/en/productivity/wispr-flow-press-enter/))
- I found few first-hand accounts. This is the thinnest part of the evidence.

## 4. Jobs nobody covers well

1. **From something said to something done.** Dictation apps end at the paste, to-do apps start at a
   form. HyperMe holds both and does not join them.
2. **Trusting that what you said exists.** The audio is already on the Mac as you speak, so HyperMe
   can promise more than a cloud-only app, and half of it is built (the fallback).
3. **Knowing when to be quiet.** An app above every other app is the one that can embarrass you.
4. **Going back to something said days ago.** History finds dictations, not chats or commands. The
   knowledge base (0.6) is the right home for this.
5. **Coming back after an interruption.** Real, and I found no evidence that a card helps.

## 5. Already decided or asked for, and missing

These are not new ideas and are not in the ranking. They cost little, and I would suggest them first.

| What | Where it was decided | State |
| --- | --- | --- |
| Open at login | `docs/UX.md`, Settings → General, phase 1 | No code; no open or closed issue found |
| A shortcut for Paste last dictation | `docs/UX.md`, menu, ⌃⌥V, phase 1 | In the menu, with no shortcut; no issue found |
| "Pause Hyper for 1 hour" | Spec 92, R-23; `docs/UX.md` | **Built and tested in the core; nothing in the app calls it**. Now in spec 1291, R-61 |
| A "what's new" card | `docs/UX.md` | Not built |
| Keep listening when the network drops, **without** a second provider | Spec 96, R-26, decided it for people with a fallback | A repair, S or M: the same behaviour, then the present Retry |
| Remind me later; managing alerts | The owner's feedback, items 57 and 60 | Now in spec 1291, approved, not built |

For items 57 and 60, two facts from this walk: today nothing alerts **at** the hour, and a to-do set
less than ten minutes ahead never alerts. "Remind me in five minutes" is a likely first thing to
try, and it fails in silence.

Findings that support the plan: the name being missed (#892); Hyper trying what no command fits
(#922), since a dead end after "Hyper, …" teaches people not to try again. That contradicts nothing
decided. One mild tension: 0.4 to 0.6 each add things to find, before finding things is solved.

## 6. The ideas, scored

### The rule

Written before the scores, though I already had most of the ideas in mind, so it is not blind.

`score = how often × what is at stake + 2 × evidence + 2 × fit − cost`

- **How often**, for someone who uses it daily: 4 many times a day, 3 daily, 2 weekly, 1 monthly.
  A one-off that decides whether a person stays counts as 3. Something that matters every time but
  to few people counts as 2.
- **At stake**: 3 lost words, or cannot use it; 2 several steps, or trust; 1 a nicety.
- **Evidence**: 3 the gap read in the code and an outside source that does not sell the remedy; 2 one
  of the two; 1 reasoning.
- **Fit**: 2 HyperMe does it better for being fast, local, open or above every app; 1 any product could.
- **Cost**: S 0, M 3, L 8.
- **Gates**: an idea that reverses a decision, or is already planned, is listed but cannot be in the
  five. An idea that may touch a budget says so. A tie goes to the higher stake.

The critic's pass found that three first scores broke this rule (the mouse start, words safe, try before
any key). They were corrected, not the rule. It changed the five: the mouse start came in, words safe went
out.

### The table

Speed, memory and privacy are "none" unless said. None sends anything new out of the Mac.

| # | Idea | Who, how often | O×S | Ev | Fit | Cost | Score | Weight and privacy | Needs | Fits | Proved wrong if |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | **Baseline: only the roadmap** | Everyone, from 0.4 | – | – | – | – | – | As planned | – | 0.4 on | New users find and keep using commands without help |
| 1 | Tap to talk, chosen at set-up | Few people, every time: sore hands, long dictations | 2×3 | 3 | 1 | S | **14** | None; must not delay key-down | Amends the owner's U-3 (double tap) | 0.3.x | Those who try it go back to holding |
| 2 | Teach commands by using one | Every new person, once | 3×2 | 3 | 1 | S | **14** | None | – | 0.3.x | People who did the step use commands no more than others after a week |
| – | "Send it" presses Return | Chat and AI prompts, daily | 3×2 | 3 | 1 | S | 14, gated | None | Owner's rule on sending | Declined for now (owner, 24 December 2026) | People turn it off after a wrong send |
| 3 | Start a dictation with the mouse, from Hyper | Few people, every time | 2×3 | 3 | 1 | M | **11** | None at rest | Keeping the app's focus; amends spec 391, R-3 | 0.4 | Focus cannot be kept reliably |
| 4 | Turn a dictation into an action | Daily, assumed | 3×2 | 2 | 2 | M | **11** | None at rest; a command's usual model call | Typed commands (exist) | 0.3.x or 0.4 | Nobody uses the menu item in two weeks |
| 5 | Quiet in a call | People with meetings, daily | 3×2 | 3 | 1 | M | **11** | A cheap check, to be measured | 0.4 call detection | 0.4 | Something held was missed and mattered |
| 6 | "Summarise this" answers instead of replacing | Weekly | 2×2 | 2 | 1 | S | 10 | None | – | 0.3.x | People wanted the text replaced |
| 7 | Say so when there was nowhere to paste | Weekly | 2×3 | 2 | 1 | M | 9 | A focus read per paste; may slow release to text | Trial for false alarms | 0.3.x | It warns when the paste worked |
| 8 | Plain words for account errors, with a button to the setting | Monthly | 1×2 | 2 | 1 | S | 8 | None | – | 0.3.x | Nobody meets these errors after the first week |
| 9 | Words safe: keep listening, and bring the text back by itself | Everyone, rarely; how rarely is unknown | 1×3 | 2 | 2 | M | 8 | Watches the network only while something waits | – | 0.3.x | A month of traces shows almost no drops |
| 10 | "Give me my exact words" for the last dictation | Weekly | 2×2 | 2 | 1 | M | 7 | None; raw text is kept already | – | 0.4 | Undo AI edit is hardly used |
| 11 | One search over all I said | Weekly | 2×2 | 1 | 2 | M | 7 | An index on disk | Knowledge base | 0.6 | People search only dictations |
| 15 | Try it before any key | Every new person, once | 3×3 | 2 | 1 | L | 7 | **On-device speech may break the memory budget** | Decision on local speech | Later | People arrive with keys ready |
| 12 | Fix the last word in place | Daily | 3×2 | 3 | 1 | L | 6 | A model call; risk of editing the wrong text | Research first | Later | Typing the fix is faster |
| 13 | "Where was I" after an interruption | Daily | 3×1 | 2 | 1 | M | 6 | None | – | Later | Cards are dismissed unread |
| – | Evening close in one line | Daily | 3×1 | 2 | 1 | M | 6, gated | None | Deferred by the owner | – | It is dismissed unread within two weeks |
| 14 | What I spent this month | Monthly | 1×1 | 2 | 1 | M | 4 | None | Provider usage data | Later | Nobody looks twice |

### How firm the order is

Two tests on the ungated ideas. **Weights**: every mix of evidence ×1, ×2, ×3; fit ×0, ×1, ×2; and M/L
costs of 2/5, 3/8, 4/10 (27 mixes; ties for fifth count as in). **Random**: 20,000 runs in which each of
how often, stake and evidence stays (half the time) or moves one step up or down, seed 1.

| Idea | In the five, weights (of 27) | In the five, random (%) |
| --- | --- | --- |
| Teach commands by using one | 27 | 90 |
| Tap to talk, chosen at setup | 27 | 89 |
| Turn a dictation into an action | 19 | 60 |
| Quiet in a call or while sharing | 27 | 53 |
| Start with the mouse from Hyper | 27 | 48 |
| Selection: summary as an answer | 19 | 46 |
| Say when there was nowhere to paste | 3 | 27 |
| Words safe when the network drops | 0 | 20 |
| Plain words for account errors | 0 | 20 |

So 1 and 2 are firm **under this rule**; 3, 4 and 5 are not much ahead of number 6. The tests move my own
judgements, so they show how sensitive the order is, not whether it is true. Two scores turn on things I do
not know: words safe would tie for third (11) if the network dropped weekly instead of monthly; and
number 4's "daily" is assumed. I lowered number 4's evidence from 3 to 2 after reading the counts in 2.4.

## 7. The five

Contents are invented. None changes what leaves the Mac, and none sends anything.

### 7.1 Tap to talk

1. The guide's Try it step asks how you want to talk: "Hold the key" or "Tap to start, tap to stop".
2. With tap, one press starts, another stops, and Esc cancels, as now.
3. The choice is in Settings → Shortcuts.

```
 How do you want to talk?
 (•) Hold the key while I speak
 ( ) Tap to start, tap again to stop
     Easier on your hands, and for long dictations
```

- **Smallest version**: the setting, and one line in the guide.
- **What comes close**: hands-free by double tap, with its 5-minute limit and countdown.
- **How we would know**: two or three people whose hands hurt use it for a week. We have none yet.
- **Risk**: a stray tap opens the microphone. It must show clearly and be silent when nothing is said.
  A tap key that must wait for a possible second tap would break key-down, so for
  whoever picks it, tap replaces the double tap. That amends the owner's decision U-3, so it is his to say.

### 7.2 Teach commands by using one

1. After the first dictation, the guide shows one more step: "Now ask Hyper for something."
2. Hold the key and say "Hyper, add a task: water the plants". The real card appears, with Undo.
3. Under it, four things to say, and "See everything you can say".
4. Later, at most one tip a week, when it fits: after a dictation that begins "remind me to…",
   "Next time, start with Hyper and I'll add it." It can be turned off. The words are already here, so
   nothing new is read or sent.

```
┌ Now ask Hyper for something ───────────────┐
│  Hold fn and say:                          │
│  "Hyper, add a task: water the plants"     │
│   ┌──────────────────────────────────┐     │
│   │ ✓ Added · Water the plants  Undo │     │
│   └──────────────────────────────────┘     │
│  You can also say…                         │
│   · "Hyper, what's on today?"              │
│   · "Hyper, make this shorter"             │
│                          Skip     Done     │
└────────────────────────────────────────────┘
```

- **Smallest version**: steps 1 to 3. No tips.
- **What comes close**: the Try it step, the to-do card with Undo, the example line in the sidebar.
- **How we would know**: watch five new people. Do they give a command, unprompted, the next day? On
  one's own Mac, Insights already counts commands.
- **What it changes**: `docs/UX.md` keeps the guide to dictation until a later phase brings a "what's new"
  card. This changes that, and the same step could be that card's first use for people already here.
- **Risk**: one more step in a guide that is already long; so it can be skipped.

### 7.3 Start with the mouse

1. You are writing in any app. You rest the pointer on Hyper and a small microphone appears beside it.
2. You click it. Recording starts, and the window you were in keeps the cursor.
3. The pill has ✕ and ✓, as in hands-free today. ✓ pastes where you were.

```
        ( Hyper )  🎙 Dictate
  ● 0:12   ▂▅▃▆▂        ✕   ✓
```

- **Smallest version**: the microphone on hover, starting today's hands-free.
- **What comes close**: hands-free and its ✕ and ✓, whose clicks never take focus; the quick sheet's
  microphone, which writes only in its own box.
- **How we would know**: a rig check that the text lands in the app that was in front; then the same
  people as 7.1, for a week.
- **Risk**: it amends approved behaviour. Spec 391, R-3, says what resting on Hyper does: a hint after 400 ms
  ("Hold Fn to talk · Click to open"). It must fit the new native panel
  and spec 1276, not add to them.

### 7.4 Turn what you said into an action

1. You dictated "I need to send Leo the budget before Friday" into a note.
2. Right-click Hyper, or the row in History: "Make it a to-do", "Make it a ticket", "It was for Hyper".
3. The usual card appears, filled in. A to-do has Undo; a ticket waits for Enter, as now.
4. The text already pasted stays where it is, and the card does not claim otherwise.

```
 Last dictation
 "I need to send Leo the budget before Friday"
 ─────────────────────────────
  Paste again              ⌃⌥V
  Make it a to-do
  Make it a ticket…
  It was for Hyper
```

- **Smallest version**: "Make it a to-do" and "It was for Hyper", in both menus.
- **What comes close**: typed "Hyper, …" already runs a command from text; "Paste as text" is the same
  door the other way.
- **How we would know**: on the owner's Mac, a count of how often each is used in two weeks.
- **Risk**: two menus are still a detour. If it is used, a key right after pasting is the next step.

### 7.5 Quiet when it should be

Spec 1291 has since decided this for to-dos (R-60: they wait, one hour at most; meetings do not). What
follows is the idea as it was before.

1. You are in a call. A to-do's alert and the morning card wait; Hyper only shows its small mark.
2. The next meeting's card still appears, because that one is about calls.
3. When the call ends, one card: "While you were in your call: 2 things."

```
 In a call                After it
   ( Hyper • )    →     ┌ While you were in your call ───────┐
   no cards             │ · 16:50  Send the budget to Leo    │
                        │ · New mail waiting for you: 1      │
                        └────────────────────────────────────┘
```

- **Smallest version**: hold cards while in a call and show them as one after. It waits for 0.4. "Pause Hyper
  for 1 hour" (section 5) is the part that can come before.
- **What comes close**: the core's pause already holds cards and gives them back as one.
- **How we would know**: a sitting with a real call; and the owner says whether something held mattered.
- **Limits**: I found no public way to know that the screen is being shared, and hiding a window from
  capture is reported broken on recent macOS ([Apple forum](https://developer.apple.com/forums/thread/792152)) [S].
  Reading the Mac's Focus needs a permission, and a developer reports it fails without a special
  entitlement ([Apple forum](https://developer.apple.com/forums/thread/856012)) [S]. So the signal is "in a call", which
  0.4 has to detect anyway, and sharing without a call is **not** covered.

## 8. What to drop or simplify

There is no usage data, so the reason is what each one costs or promises, not that nobody uses it.

| What | Why | Proposal |
| --- | --- | --- |
| Two timing switches in Privacy | They read as the same thing | One |
| "Correct for ground truth" and its pair in every History menu | A tool for improving HyperMe, shown to everyone | Show it only when a switch in Advanced is on |
| Service addresses, minimum hold, short-dictation words | Only useful when something is wrong; already behind "Show advanced" | Leave them there; add no more like them |
| The command model being set in Advanced | It is not where you set commands | Move it to its own page |
| The Commands page | A log, under a name that promises a list | Open with what you can say; the log below |
| Insights as its own section | Pleasant, and not a daily job. Wispr has just built one, so the case is weak | Leave it; add nothing |
| Words that promise what is not there: cleanup levels in the README, "clear history" in Privacy, an old hint in Dictionary, an old name for Hyper in General, 0.3.0 in the README | Each costs trust | Correct them now |

## 9. The case against this note

- **The strongest one.** Perhaps commands are few because people want dictation. Then ideas 2 and 4 polish
  a side road, and the better investment is dictation itself: fewer wrong words, and the slow tail of
  release to text (21.3% took over 800 ms in the 7 days to 21 December, 47 dictations,
  `docs/results/2026-12-21-perf-fluidity.md`). I cannot rule this out: the brief looked for gaps in
  the experience. **If only one thing can be done, that may beat all five.** Starting the microphone
  sooner is a weaker rival: in the same days no start took over 150 ms, and
  `docs/research/2026-12-22-mic-start.md` found no way to go faster without lighting the orange dot.
- **Ideas 1 and 3 help the same few people**, and the rule scores them apart. If they are not a public the
  owner wants to speak to, both drop, and "summarise this" and "nowhere to paste" move up.
- **Reliability is an argument, not a count.** I do not know how often the network drops for anybody.
- **Tap to talk** rests on few, partly commercial sources and no person I can name.
- **A better guide does not remove the wall before it**: two sign-ups and a security warning. If people
  leave there, idea 2 reaches nobody. That is why it is the first further research line.

**Bias list** (`docs/HOW_WE_DECIDE.md`). Leaning reference: competitor blogs were left out, except where
marked. Visible names: I scored my own ideas knowing which they were. Too few examples: one user's
counts, and votes in single and double digits. Tuning on the test: one score was changed after reading
a count, and three after the critic; both are said. Chosen subsets: only the votes that touch these ideas are cited; the most
voted idea in Handy is another one, transcribing a file (62). First idea: the case above. Numbers
against use: the owner lives with this daily, and his feeling outranks the table.

**What would reopen it**: five new people watched; a month of local traces on dropped connections; or
the owner saying that one of these does not matter to him.

## 10. Further research, ranked

1. **The first ten minutes, with five people who are not the owner.** Where do they stop? *Unlocks*:
   whether to work next on keys, on permissions or on teaching.
2. **On-device speech as the first try and the safety net.** Can Apple's recogniser give a keyless first
   dictation and cover a dropped network, inside the memory budget and in Spanish? *Unlocks*: ideas 9
   and 15 at full size, and whether "no local models for dictation" should be looked at again.
3. **Correcting by voice or with one key.** How long does fixing a word take today, and can HyperMe
   change text in another app without ever touching the wrong place? *Unlocks*: idea 12.
4. **A day without a keyboard.** With people whose hands hurt: what stops them after the dictation?
   *Unlocks*: ideas 1 and 3, "send it", and whether this is a public we speak to.
5. **When to speak up.** Which signals on a Mac are cheap and allowed (a call, full screen, a pause in
   typing), and what does each cost at rest? *Unlocks*: the rules for alerts (items 57 and 60, idea 5).

## 11. Questions only the owner can answer

1. Do the missing pieces of section 5 go first, in the next 0.3.x?
2. May "send it", at the end of a dictation, press Return in the app in front? It would be off by
   default and never in mail. It bends "nothing leaves without Enter". **Answered: not for now**
   (owner, 24 December 2026).
3. May "tap to start, tap to stop" replace the double tap for those who choose it (it amends U-3)?
4. In a call, may Hyper hold everything except the next meeting? **Answered for to-dos** by spec 1291,
   R-60 (one hour at most).
5. Is making HyperMe good for people whose hands hurt a goal, or a welcome side effect?
