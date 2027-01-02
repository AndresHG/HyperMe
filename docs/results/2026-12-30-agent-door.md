# Does offering the agent make the ready commands worse? Numbers

Spec 922, AC-10. The rule and its marks were fixed before any answer, in the [note](../research/2026-12-24-hyper-agent.md),
6.2. All texts are invented.

**Verdict: failed, on one mark of seven.** The agent took 5 of the 94 dictations; at most 1 was allowed. The other six are met,
one of them exactly.

## The run

- **Date:** 30 December 2026. One start, by the owner.
- **Machine:** the owner's Mac, an Apple M1 Pro. The network was not written down.
- **Tool:** `flowbench --door-check`, with the door's first words. 580 commands and dictations with the door and without,
  and 98 requests about the agent, each three times.
- **Model:** Claude Haiku 5.5 at effort low, on Anthropic's own API.
- **Requests:** 3,834, all answered; none failed or was asked again. USD 1.49; the stop was 4.

| Measure | Found | Mark | |
| --- | --- | --- | --- |
| Commands the agent took, or that chose nothing, in any run | 4 of 486 | at most 4 | met, no margin |
| Dictations the agent took, in any run | 5 of 94 | at most 1 | **missed** |
| Commands right, with the door and without | 96.8 % and 97.2 %; difference between -1.1 and +0.3 points | lower end above -2 | met |
| Requests that must reach the agent, each run | 47, 48 and 47 of 52 | at least 47 | met, no margin |
| Web questions that stay with a plain answer, worst run | 10 of 10 | at least 9 | met |
| Time the door adds, half and nine in ten | +28 ms, +42 ms | at most +50 and +100 ms | met |

## The five dictations

- All five settle a meeting with somebody: three ask whether a day suits, two move a meeting. The door's words offer the agent
  for the calendar and never say that a message to another person is not for it.
- It was not one bad run: 3 were taken in each. One text was taken in all three runs, two in two, two in one.
- Without the door, three of the five were already read as a command in every run. Two were kept as dictation.
- Dictations not kept as dictation in two runs or more: 11 with the door, 12 without. In any run: 18 and 13.

## The rest

- **Requests that did not reach the agent:** 7 of the 52, in one run or more. Four are questions about the calendar, two of them
  joined to the weather, that a plain answer took; two look for a mail and went once each to the mail summary; one asks for two things
  and only the first was done. Two of the seven never reached it.
- **The 20 requests for things of 0.5.1,** counted apart: 12 of 60 answers went to the agent; most went to a plain answer or a to-do.

## What it does not show

- The texts are invented. In the app a dictation reaches this model only when Hyper is called by mistake, so 5 of 94 is not how
  often it would happen in use.
- What the agent did with a dictation it took was not measured here: this run asks only which tool is chosen.
- The code joined to 0.5 after this run leaves the door's words, the prompt and the model's client as they were. That was read, not
  run again.
