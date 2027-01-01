# Can a second question keep words meant for somebody else from the agent? Trial, numbers

Spec 922, AC-10. The rule and its marks were fixed before any answer, in the [note](../research/2026-12-24-hyper-agent.md), 6.2.
The question was asked on its own; nothing of it is in the app.

**Verdict: failed, on two marks of eight.** By the rule it is not built.

## The run

- **Date:** 30 December 2026. One start, by the owner.
- **Machine:** the owner's Mac, an Apple M1 Pro. The network was not written down.
- **Tool:** `flowbench --door-check --second-question`: 320 invented texts, three times each.
- **Model:** Claude Haiku 5.5, on Anthropic's own API. 960 requests, USD 0.16; the stop was 0.50.

| Measure | Result | Mark | |
| --- | --- | --- | --- |
| Dictations that still reach the agent, in any run | 3 of 94 (5 without the question) | at most 1 | **missed** |
| Requests that still reach it, each run | 47, 48, 47 of 52 (the same without it) | at least 47 | met |
| New messages to a person stopped, each run | 73, 74, 72 of 78 | at least 70 | met |
| Of them, those that do not open by addressing somebody | 17, 17, 15 of 20 | at least 16 | **missed**, in one run |
| New requests stopped, in any run | 0 of 54 | at most 2 | met |
| Words for another assistant stopped, each run | 24, 23, 23 of 24 | at least 22 | met |
| Long requests that sound like them stopped, in any run | 0 of 12 | at most 1 | met |
| Six that nobody could tell apart, stopped, each run | 0, 0, 0 of 6 | none | they go to Hyper |

## What it shows

- **It stopped no real request:** none of 354 answers about the 118 requests.
- **It is weak where a message speaks to nobody by name,** above all about settling a meeting. The three dictations left are of that kind, and
  the question read each of them as Hyper's in one run.
- **Time:** half of the answers came within 1.1 s and nine in ten within 1.9 s. 23 came after 2.5 s and one request had no answer. Counted
  after the fact, waiting longer would have met the mark of the 20 and not that of the 94, still 3. The verdict stands.
- **Why some came late:** the model thought for longer; time follows the tokens written (correlation 0.89), and the late ones cost about twice the usual. No request failed at the provider. The one with no answer came in
  1.5 s without a choice that could be read. None of the 354 answers about real requests was late; the slowest took 2.0 s.
- **The three dictations left:** in the nine answers where the door took a dictation, the question stopped four, judged three wrong, one in each of the three, and was right but late in two, both of the same one.
- **The 15 of 20:** three judged wrong and two right but late.
- **What it does not show:** real use. The words for another assistant are invented, 24 of one description. The owner's texts were not asked.

## The same question over the owner's own texts

Same day, one start by the owner: 120 texts, three times each, 360 requests, USD 0.07 (the stop was 0.30). Totals only; the texts are not in this repository.

**Verdict: failed, on one mark of two.** By the rule the question is not built.

| Measure | Result | Mark | |
| --- | --- | --- | --- |
| Texts that ask something of somebody else and still reach the agent, in any run | 3 of 38 (7 without the question) | at most 2 | **missed** |
| Orders said to Hyper that the question reads as somebody else's, in any run | 1 of 37 | at most 1 | met, with nothing to spare |
| Plain dictations that reach the agent, in any run | 0 of 45 (0 without it) | none | |

- Of the 15 answers where the agent took a text, the question stopped 10, judged 4 as Hyper's and was right but late in 1. With no time limit 2 texts would be left, counted after the fact; the verdict stands.
- It is less sure with real speech: it stopped 76 of the 114 answers about texts for somebody else, and 47 of 360 answers came late or not at all (24 of 960 with the invented ones).
