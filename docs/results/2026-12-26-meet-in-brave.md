# Google Meet in Brave: what the call sensor sees (O-3)

26 December 2026, the owner's Mac, one real Google Meet call in Brave. `spikes/localmeet/watch.py` noted which app uses the microphone and which plays sound, and when, from macOS's notices and a reading every 100 ms. It opens no stream and records no sound. The owner did each step and marked it when he had finished it; the times are seconds from the start of the tool. One call, so one sample of each thing but the hang-up, which there are two of.

**In short.** A mute is not a hang-up: Meet in Brave keeps the microphone while it is muted, so R-14 needs no exception. At the hang-up the microphone goes off, and the sound about 1 second later. Brave uses both through `com.brave.Browser.helper`.

| Second | What he had just done | Microphone | Sound |
| --- | --- | --- | --- |
| 40.2 | The page before the call opens | off | on |
| 43.7 | | **on** | on |
| 44.6 | | off | on |
| 44.8 | | on | on |
| 44.9 | | off | on |
| 45.1 | | **on** | on |
| 82.3 | Joined the call | on | on |
| 102.6 | Talked for 10 s | on | on |
| 115.0 | Said nothing for 10 s | on | on |
| 131.7 | **Muted for 10 s** | **on** | on |
| 140.5 | Unmuted and talked | on | on |
| 144.2 | **Hung up** | **off** | on |
| 145.2 to 145.4 | | off | off, on, off |
| 150.6 | Joining again | off | on |
| 151.2 | | **on** | on |
| 163.1 | **Hung up for good** | **off** | on |
| 164.1 | | off | off, but for less than 0.1 s |

What follows for HyperMe (`meeting::tests::a_real_meet_call_ends_when_he_hangs_up` runs this call through the rules):

- "Transcribe?" comes by itself at second 48.7, 5 s after the page before the call has the microphone and sound, so before he joins, and goes at 68.7 with no answer. It does not come again in this call, not after he joined again 7 s later either (`the_card_comes_once_for_a_call`).
- The page before the call takes the microphone three times in 1.4 s, and lets go of it twice. Each gap is under R-14's 2 seconds, so it is one call and brings no card.
- He was back 7 s after the hang-up. That is longer than 2 s, so "Call ended" is up and stays, and only **Keep going** goes on (R-14). With no answer the recording ends 30 s after the hang-up, though he is in the call again; then "Transcribe?" comes for the call he is in (#1588).
- The end is the microphone, never the sound, as in slice 0.

Not measured: Meet in Chrome with a real call, other browsers, and sharing the screen.
