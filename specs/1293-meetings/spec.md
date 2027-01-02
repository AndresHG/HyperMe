# Meetings: transcribe a call on the Mac, and end with notes, decisions and to-dos

- **Status:** approved by the owner, 24 December 2026, by button in the coordinator's session ("Sí, a construir"), told that locking the Mac
  ends the recording and that the first slice only measures. The notes study (section 7) and the use of his microphone for tests each still need his yes.
- **Issue:** [#1293](https://github.com/AndresHG/hyperme/issues/1293). **Size:** L. **Version:** 0.4.
- **Traces to:** the owner's twelve answers of 24 December 2026 (section 13); his decisions on meetings since 26 November
  ([research](../../docs/research/2026-12-23-meetings-0-4.md), section 2.1); V-4 and V-7 ([VISION](../../docs/VISION.md)).
- **Evidence:** the same research page, called "the research" below, and [test T-1](../../docs/results/2026-12-23-two-recognizers.md).
- **Neighbours:** the knowledge base (spec 12, [draft](https://github.com/AndresHG/hyperme/pull/1228)) reads what this stores;
  alerts ([spec 1291](../1291-alerts/spec.md)) shares the piece that knows a call is on.

## 1. In plain words

**A call starts, and Hyper asks "Transcribe?". You say yes. When you hang up it stops by itself, and a minute or two later you have what was
decided and what is open, each with the words it came from.**

| You | Hyper | Slice |
| --- | --- | --- |
| Choose **Start meeting** in Hyper's menu, or press ↵ on "Transcribe?" when a call starts | Records both sides on your Mac, after that yes and never before | 1; the card by itself, 3 |
| Want to tell the others | Reminds you in one line; **Copy message** gives you a text to paste in the call's chat | 1 |
| Look at the screen during the call | Shows a small red sign with the time, and nothing else. A click opens the live text | 1; live text, 4 |
| Speak English with Spanish chosen | Tells you after about half a minute, and changes only if you say so | 1 |
| Dictate, or talk to Hyper, during the call | Works as always, you keep hearing the call, and those words stay out of the text | 1 |
| Hang up | Stops 30 seconds later, unless you say "Keep going" | 1 |
| Open the meeting in **Meetings** | A short summary, what was decided, what is open and whose it is, and the full text below | 1, 2 |
| Look at your to-do list | Your own open items wait in a group apart, to accept or remove. Any item can become a ticket, with the usual preview | 2 |

**The costly failure:** recording without a yes, or going on after the call.

**What it never does:** record because of a rule or a habit; write in the call's chat; send sound anywhere; create a to-do or a ticket by itself;
learn from a meeting (that is 0.6, with a switch that starts off).

## 2. Words used here

| Word | Meaning |
| --- | --- |
| **Call** | Another app is using the microphone in the way R-10 says |
| **Side** | *Me*, the microphone. *Them*, the sound of the other apps. *Room*, one microphone for everybody |
| **Yes** | ↵ or a click on the card's button. One yes covers one meeting (R-4) |
| **Turn** | A piece of what one side said, with its start and its end |
| **Reading** | One pass of Apple's recognizer over the sound, giving the turns |
| **Item** | A line of the notes: summary, decision or open item. **Quote:** the exact words an item came from |
| **Cleanup** | The setting that says who may read the text: a cloud service, a model on this Mac, or nobody ("off") |

## 3. Requirements

### The yes

- R-1. HyperMe shall open a microphone or system-sound stream for a meeting only from a yes. In code, `start(Consent) -> Session` is the only way in: only the card's ↵ or button makes a `Consent`, and starting uses it up. Only a live `Session` can open a lost side again, and closing the meeting uses the `Session` up. No setting, calendar event, voice command or
  restart shall make one.
- R-2. No sound from before the yes shall be kept or read. Closing the card with Esc, or leaving it 20 seconds, shall leave no file and no row.
- R-3. The card shall hold ↵ only as the app's cards do today: never while the user types, never within 30 seconds after a dictation, and never when
  it rose with nobody at the Mac (spec 1291, R-13). Then it takes clicks only. An ↵ meant for a chat is not a yes.
- R-4. **One yes, one meeting.** Whatever starts after a meeting closes needs a new yes. R-12 says when a meeting closes.
- R-5. Every way to start shall show the same card: the language, the reminder of R-20 and what cleanup will do with the text.
- R-6. In a room, the user starts by hand and picks **In a room**. HyperMe then records the microphone only, as one side with no names.

### While it records

- R-7. For as long as a stream is open, a red sign with the elapsed time shall show beside Hyper, and the menu-bar icon shall be red, also when
  Hyper is hidden and over an app in full screen. The sign shall come from the state of the streams, not from a flag of its own. If neither the sign nor
  the red icon can be shown, the recording shall stop.
  A start needs the sign itself. While it records, it stops once neither has shown for 5 s without a break, or once the app has given no answer about
  them for 15 s. A screen that is only dark does not stop it, since the Mac and its screen are kept awake (R-17); locking still ends it (R-12).
  **Changed on 25 December 2026** (coordinator): the times, the start and the dark screen were not written here.
- R-8. A click on the sign shall open a small window with **Stop**, **Stop and delete**, **Open the page** and, from slice 4, the live text. It shall never take the
  keyboard from the app in front, never open by itself, and open the next time as it was left. Esc shall never stop a meeting.
- R-9. The sound shall go to disk as it arrives, one file per side. HyperMe shall not start with less than 1 GB free, and shall stop, keeping what it has,
  under 300 MB.

### When a call is on, and when it ends

- R-10. A **call app uses the microphone** when a process of an app on the call list (Zoom, Teams, Slack, FaceTime, WhatsApp, and Safari, Chrome, Brave, Edge, Firefox
  and Arc) takes input. HyperMe's own use never counts.
  **What is tried.** Since 26 December 2026: a real Google Meet call in Brave, the owner's browser ([results](../../docs/results/2026-12-26-meet-in-brave.md)). What follows was written on the 24th. The owner calls only with Google Meet (his answer by button, 24 December 2026; Teams, Slack, Zoom, WhatsApp and FaceTime were there and he chose none), and opens it in Chrome (the same day). So Google Meet in Chrome is tried with real calls in slice 0 (0.10 and O-3), before the last part of slice 1a and before 1c. Other browsers come after and hold nothing back. **Zoom, Teams, Slack, FaceTime, WhatsApp, Edge and Arc are known by id only, not tried**: they stay on the list, nobody has made a call in them with HyperMe, and one that uses the microphone through a helper with another id would not be seen as a call app. The table of helpers says what was seen in Chrome and Firefox, on a page of ours. **Safari is not measured either**, and may not be seen at all: macOS has a process of its own for web pages' sound (`com.apple.WebKit.GPU`), which any app with a web page in it can use, HyperMe too. If a call in Safari shows up under that id, the id alone cannot name Safari, and it needs another way to tell before Safari is said to work. What HyperMe tells its users about meetings shall name what was tried.
- R-11. One sensor, `CallSense`, shall say which apps use the microphone and which play sound, with the times they started and stopped. "Plays sound" means that macOS says the app's sound output is running, not that anything is heard. It shall listen to macOS's own notices, keep nothing, and run
  no timer while no meeting is open. While one is, it shall also read the state again every 2 seconds, so that a notice that never comes does not leave a recording on. After a reading that failed it tries again a few times, further and further apart, and then waits for the next notice: a sensor that went blind would miss every call until the next launch. It works from macOS 14.2 and does not depend on the meetings' switch, since 1291 needs it alone. Spec 1291 (R-60) and this spec shall both read it, each with its own rule on top. A meeting being recorded, in a room too, counts as
  a call for 1291: to-dos wait.
- R-12. A meeting is **bound** to one app at the yes, the first of these that names exactly one: the app the card named; the listed apps that use the microphone and play sound; the listed apps that use it in silence, as long as no app, listed or not, uses it and plays sound; the apps off the list that use it and play sound, when no listed app uses it. In any other
  case it is bound to none. Only an unbound meeting is bound later: to the first listed app that takes the microphone after the yes and plays sound for 5 seconds, and only before its first "Keep going". A bound meeting never changes to another app. A room meeting is never bound. A meeting shall close:

| When | What happens |
| --- | --- |
| The bound app stops using the microphone, whether or not it still plays sound | The card "Call ended. Stopping in 30 s", with **Keep going** and **Stop now**. Nobody answers: it closes |
| **The start:** nobody has been heard on any side since the yes (R-53) | At 2 minutes a notice; at 5 minutes it closes, with no other card |
| Nobody has spoken on any side for 10 minutes, in a meeting where R-53 has ended or does not run | The same card |
| In a call, the other side has been silent for 15 minutes, although the user speaks, and each 15 minutes after that | The same card |
| HyperMe cannot tell whether a call is on: a meeting started by hand that is not in a room and is bound to no app, or a sensor that cannot read | The same card, "Still in the meeting?", every 10 minutes |
| Any meeting, after 2 hours, and each hour after that | The same card, "Still in the meeting?" |
| Another call begins: another listed app, which took the microphone after the yes, also plays sound for 5 seconds, and the rule above does not bind the meeting to it | At once. What was recorded since both were true is deleted, those 5 seconds, and nothing before. The new call asks for itself |
| The user presses Stop, or Stop and delete | At once, with no card |
| The Mac sleeps or is locked, the user logs out or another user's session comes to the front, HyperMe quits | At once. On return HyperMe says so and offers to start again, with a new yes |

- R-13. **The hold.** It starts when the release is seen, or when another row of R-12 brings its card. From then on, recording shall go on in separate files, named as held before their first byte. After a release, the card shows if the app is not back in 2 seconds. macOS's notice does not say when the microphone was let go, and may come late, so whichever finds the end, the notice or the 2-second check of R-11, the cut is at the last reading that saw the microphone in use: **up to the last 2 seconds before a hang-up can be missing**, or more after a time when the sensor could not read, and nothing said after it stays once HyperMe has learned of it. When Stop, a lock, sleep, quitting or a crash comes in the moment before that, there is no hold and nothing is cut. After a notice, the 2 seconds and the card count from the notice. For the cut, the `Session` keeps the place in both files and cuts them there in one operation, as it does for another call in R-12. The next launch deletes held files and never repairs them. Live reading stops when the hold starts. Only "Keep going", or the return within 2 seconds of R-14, joins it to the meeting. Every other end, a crash, Stop, sleep, a lock, quitting and another call among them, deletes it, sound and text, and no part of it is
  read, cleaned or sent.
- R-14. It is **the same call** with no question only when the bound app takes the microphone back within 2 seconds (a headset change). If it comes back later in the 30 seconds, the card stays and the hold goes on: only a click continues. One exception: where slice 0 (T-4, T-5) finds a signal that tells an unmute from a new
  call in an app, that app's mute does not count as its end. Without such a signal, the app always asks. Google Meet in Brave needs none: it keeps the microphone at a mute (O-3, 26 December 2026).
  **A call that still runs when its recording closes by itself is asked about as a new one**, by R-46's card: when nobody answered and the bound app still has the microphone, or has it again, and in R-12's row of another call. Any listed app counts here. Nothing is recorded before that new yes (#1588, 26 December 2026).
- R-15. After "Keep going" with the bound app gone, the card shall come back every 10 minutes, and at once, with a new hold, when the bound app takes the microphone again: that may be another call, and only a click goes on and binds the meeting to it again. HyperMe shall never record for more than 10 minutes past the bound app's end without a new "Keep going". Of the rows that ask, a room has only the 10 minutes of silence and the 2 hours, and the question of 6.5 while its recognizer is down; R-53 holds there too.
- R-53. **A start with nobody.** If nobody has been heard on any side 2 minutes after the start, in a call or in a room, a notice shall say so: "I haven't heard anyone yet. I'll stop in 3 minutes", with **Stop now**, clicks only. At 5 minutes the recording shall close and say why. The minutes count from the yes, or from the binding when the meeting is bound later (R-12): who starts early and joins at 4:50 has his 5 minutes from there, and a notice that was up goes away and comes back 2 minutes after the binding. The notice is not a hold: the recording goes on in the same files. System sound that gives only zeros is not a side that fails, since a call where nobody speaks looks the same (6.5): the rule holds, and if the other side gave nothing but zeros, the message at the close says that this permission may be missing. A side with no frames at all is one that fails.
  The first speech, on any side, takes the notice away and ends this rule for that meeting. So does "Keep going" on another card, and so does a recognizer or a side that fails, even if it comes back (6.5). From then on the other rows hold as written. "Heard" is speech, as 6.2 says, not sound: music while waiting does not count. Text still pending holds back the close, not the notice: words begun before the 5 minutes are waited for as in 6.2, 2 minutes at most. So is a call that is being joined at that moment, for its 5 seconds of R-12.
  A hold hides the notice and its own 30 seconds decide, also past the 5 minutes. A meeting closed this way is kept like any other, and R-42 offers to delete it if the reading finds no words.
  The way back, for a call, a room or a meeting bound to no app: **Start meeting** in the menu, with its card.
- R-52. A card shown while a meeting is recorded (this one, and the language question) shall take clicks only, and no key. So no ↵ meant for a chat keeps a recording going, and Esc does nothing to the meeting.
- R-16. If HyperMe crashes, every stream ends with it. If it hangs, capture shall close its own streams: the meeting's loop renews a deadline of 5 seconds, and the capture side, on its own thread, closes everything when it passes. A start that macOS answers only after the meeting has closed (its question about system sound can keep it waiting 90 seconds or more) is closed at once, before a frame is kept, and that wait never holds the thread that keeps the deadline. A helper process (section 6.1), if there is one, keeps the same deadline, and closes at once when its connection to the app drops.
- R-17. An update shall not restart HyperMe while a meeting is open. The Mac and its screen shall not go to sleep by themselves while one is, so it does not lock by itself either.

### The language

- R-18. The card shall show one language, Spanish or English: the one of the last meeting with those people (from slice 3 on, which knows the guests), else of the last meeting, else the Mac's. One key changes it.
- R-19. After 30 seconds of speech, HyperMe shall read that piece in both languages on the Mac. When the other one fits better by the bar of section 6.3, a card shall
  ask "This sounds like English. Change?". It shall change only on a yes, and then read again from the start. It asks once in a meeting. An unanswered question stays on the meeting's page, where **Change
  language** is always there while the sound is kept; it redoes the text, and the notes too if this meeting's run by themselves (R-55), else the page offers the button. It keeps the to-dos already accepted.

### Telling the others

- R-20. The card shall remind the user to tell the others, and **Copy message** shall put a short text on the clipboard, in the meeting's language. When cleanup is in the
  cloud, the text shall say that an outside service reads the words. HyperMe shall never write in a chat, and shall never say that everyone agreed, that consent is not needed, or that
  nothing leaves the Mac while a cloud service is on.
- R-21. **Stop and delete** is for when somebody objects. The press closes the streams at once; then one confirmation removes everything, with no Undo. If the user says no there, the meeting stays, closed. The open question is written down before the streams close, but they never wait for that more than a moment (200 ms): after a quit or a crash nothing of that meeting is read or sent, and its page asks again.

### Dictation during a meeting

- R-22. While a meeting is recorded, or a call is on, dictating shall not mute the Mac's sound.
- R-23. From key-down to the end of each dictation or command, and in hands-free too, the *me* or *room* side shall be written as silence, in the file as well as in the text. The other
  side goes on.
- R-24. Key-down to recording shall stay in its budget with a meeting open (section 8). When both cannot be had, dictation wins and the meeting says what it lost.

### After the call

- R-25. HyperMe shall do three steps, each written down as waiting, running, done, empty, failed or cut off, with the service and model used: **read** the sound again with Apple's most accurate option, **clean** the
  text, **make the notes**, in that order. The notes need a reading with words: while the reading has failed they wait, and with an empty one they are not made. When an earlier reading is there and a later one failed or was cut off, **Make notes** uses the earlier one; by themselves the notes use it only once the sound is gone. A request for the notes that gets no answer in 10 minutes ends as failed. A cleaning that failed or is not built does not stop them. Cleaning has no switch of its own: it runs by itself only when the notes do. A step that fails can be run again alone. After a crash, the steps left that run by themselves (R-55) run at the next launch.
- R-26. Reading shall always happen on the Mac. When the language's model is missing, the card shall say so before the call and offer to get it. The call is
  still recorded, and read when the model arrives.
- R-27. Cleanup for meetings is a setting of its own: **Cloud** (the user's cleanup provider; Groq unless he changed it), **On this Mac**, or **Off**. It cleans the text and writes the notes. The model for the notes can be set apart (section 7).
- R-28. With cleanup off, nothing shall be sent. The page shall show the text and a **Make notes** button that names the service and the model that would read it. The press is a yes for that meeting, that job and
  that service only.
  **Amended, 26 December 2026 (issue #1618; the coordinator's default, the owner may veto it):** the page has one such button for each service. After the one of the notes come the others that the user's tasks already use (the default model, Voice commands, Chat, Email) and that have their key, each once and through the rule of On this Mac. None of the others ever reads by itself.
  A service that says that the text is more than it takes in one request is named on the page, with the text kept, and is not offered that text again while that is the last that happened. When the message to the others had named another service, the button's words say so.
  On Groq's free plan (8,000 tokens a minute) an hour of 8,500 to 18,000 tokens (section 7) means that a call of 23 to 49 minutes fills it, with about 1,000 for the instructions; and one of 10 to 21 if Groq also counts the 4,000 kept for the answer. Its pages on rate limits, errors and the API do not say whether it does (read on 26 December 2026). A model told to think more than a little keeps 16,000, which would then never fit: [1619](https://github.com/AndresHG/HyperMe/issues/1619).
- R-29. The setting that counts is the one of when the meeting was recorded. A later change shall never send an older meeting. A meeting recorded before slice 2 is stored as Off, and no update sends it.
- R-54. **The page is there from the start.** A meeting has its page from the moment its recording starts. Until it closes, the page shows that it is recording, the time, **Stop**, **Stop and delete**, the switches of R-55 and, from slice 4, the live text.
  Then the same page shows each step as it goes, and the text and the notes as they arrive. It shall never open by itself: the red sign stays the only thing that shows by itself while a meeting is recorded, beside the cards of R-12, R-13, R-19 and R-53.
- R-55. **What is done after a meeting is a list of steps**, and each step that can be chosen has the same three things: a setting that says whether it runs by itself when a meeting ends, a switch on the page for that meeting alone, and a button that runs it when it did not run by itself. In 0.4 there is one: **make the notes** (setting "Make the notes when a meeting ends", on by default). A step that is not built is not on the list, so nothing of 0.6 shows (R-45).
  The switch starts as the setting is at the yes and can be changed until the meeting closes. A later change of the setting moves no switch of a meeting that exists. **With the switch off, nothing leaves the Mac by itself**, so the text is not cleaned by an outside service either; reading on the Mac goes on. The page then proposes the step first, above the text, with its button.
  The switch never allows more than R-27 to R-29 do: it can be turned on only when a service may read by itself (cleanup not Off, and the service is the one the card named), and otherwise the page says why and shows Make notes. So the card names the service whenever cleanup is Cloud, also with the setting off.
  **By itself needs both**: the step was asked for by the yes or the switch, and the service may read by itself at that moment. If it may not, the step is no longer one that runs by itself, so putting the setting back later sends nothing old. A run that came from a press and is cut by a crash or interrupted by a correction ends as failed, with its button, and never starts again by itself. Reading again is the exception: it sends nothing, so it goes on at the next launch.
- R-30. When the sound of one side was lost for a while, the page shall say when. When a side has no sound file, or had sound and no words were found in it, the page shall say which side, above the notes and the text, and that the sound is kept when it is: notes made from half a call never look whole (coordinator, 25 December 2026). Such a meeting is not offered for deletion as an empty one. HyperMe shall never show "recording both sides" before it has heard the other side.

### The notes

- R-31. The page shall show, in this order: a summary of about three lines, decisions, open items with whose each is, and the full text. The notes are in the meeting's language.
- R-32. Every decision and every open item shall carry its quote and the turn it came from, and a click shall show the turn. A summary line that came from no item or turn shall be left out.
- R-33. Code shall look for each quote in the text the model read, ignoring case, accents and punctuation. If it is not there, the item is asked for once more and then dropped. If the raw words of that turn differ in a number or a
  negation, the raw words shall show beside it.
  When that second request fails, is not sent because the setting changed meanwhile, or is answered with something else, the lines it asked for are left out too, and the page says that HyperMe could not get them corrected, not that the text does not hold them, and offers to make the notes again (26 December 2026). Notes made again of the same text do not take the place of the ones there were if they left out more lines, or as many and could not be corrected either: those stay, answers included, and the page says so.
- R-51. The user can correct the words of a turn on the page. The corrected words show from then on, and the page offers **Make the notes again**, never by itself.
- R-34. Whose it is shall be *me*, a person invited, a name as it was said, or **unknown**. It shall never be guessed from the invitation. In a group call "them" is several people, so it is often unknown.
- R-35. What people said shall go to the model as data, inside the existing fence (`sync::Fence`). The model shall have no tools.

### Open items, to-dos and tickets

- R-36. The user's own open items shall wait in a group apart on the to-do list, "From your meetings", in Home and in the quick panel. They shall not count as to-dos, alert, or show on the morning card until accepted.
  **As built for 0.4** (26 December 2026): in Home the group is under the to-dos, the first three and the rest behind a button, each with its quote, Accept, Edit and Remove. In the quick panel it is one line, "From your meetings: 3 to accept", which is not counted; its Review opens the group in Home, because the quote does not fit in a row of the panel.
- R-37. **Accept** makes an ordinary to-do. **It has no link to the meeting and does not say where it came from**, in any page, card, alert or ticket: that comes with contexts in 0.6 (Q-4). Until then an item that waits shows its quote, in its group and on the meeting's page, so he can judge it before accepting. **Edit** opens it first. **Remove** takes it away, with ⌘Z. Reading the meeting or making its notes again shall not bring back what was removed, nor add twice what was accepted. Two items are the same when they are of the same kind, their quoted turns overlap in time on the same side, and their quotes share at least half their words, and do not stand in different places of the turn. Otherwise it is a new item and shows as proposed: a repeated line is better than a lost one.
- R-38. Other people's items and unknown ones shall stay on the meeting's page. One click makes any of them mine.
- R-39. Any open item shall open the ticket preview that exists today. Nothing is created before ↵.

### Keeping and deleting

- R-40. Text and notes shall stay until the user deletes them. The sound shall be deleted 30 days after the meeting. Settings offers: when the notes are ready, 7 days, 30 days.
  **Default, awaiting the owner's veto** (25 December 2026, issue 1356): sound that never became text, because its reading failed or never ran, stays until he deletes it, and the page says so, since it is the only copy. A reading that found no words counts as read, but "when the notes are ready" then waits the 30 days, since the language may have been the wrong one.
- R-41. After the last step ends well, HyperMe shall make each side's file small (section 6.4). Meetings' sound has a limit of its own, 5 GB, and never pushes a dictation out, nor a dictation a meeting. Over it, the oldest sound goes
  first, and Settings says it may go before its 30 days.
- R-42. A meeting under 20 seconds, or with no words, shall be offered for deletion. Deleting a meeting shall remove its sound, text, notes, quotes, copy of the invitation and the items that wait, in one action. Accepted to-dos and tickets stay as they are. A row
  with its id and the date stays, with no words, so that others can mark what cites it. The words shall be gone from the database file and its journal too: `task_store.rs` does not ask for that today (`history.rs` does), so this adds `secure_delete`, and after a deletion and after `erase` it writes the file anew and empties the journal, since SQLite leaves old copies of rows it has moved. Search reads the turns themselves and keeps no index.
- R-43. When only the sound goes, nothing else changes. The page says the sound is gone, and Change language and listening are no longer offered. Sound that could not be deleted is not called gone: the page says so, and HyperMe tries again at each daily look and at launch (issue 1356).
- R-44. **What was learned from a meeting** (0.6): when a meeting is deleted, its facts stay and are marked "source deleted" (spec 12, R-15). When only its sound goes, its facts stay as they are. When the user
  asks Hyper to forget something, the words go from the meeting too, and the card asks about its sound (section 5). The delete card shall say the first of these once there is something learned. The last two are built with the knowledge base, on the functions of section 5; 0.4 proves those functions (AC-18).
- R-45. While nothing reads meetings, HyperMe shall not mention learning in 0.4: no switch, no promise.

### The card by itself, and the page

- R-46. The first seconds of a call are not recorded, and he knows it. HyperMe shall show "In a call. Transcribe?" when a call app uses the microphone and plays sound for 5 seconds, or when a calendar event with other people starts. ↵ starts, Esc or 20 seconds closes, and a third choice
  stops asking for that app. It asks once for a call. After it closes, Start meeting in the menu still works, from then on.
  **As built for 0.4** (coordinator, 26 December 2026), without the calendar: only for Chrome and Brave, the two that were measured. The card takes clicks only: ↵ could be meant for the call's chat, and holding Esc would take it from the call, so it closes with Close or after 20 seconds. HyperMe sees the browser and not Meet, so the card can come on the page before the call. **One call** goes on until its app has had neither the microphone nor sound for 10 seconds, or no microphone for 10 minutes: a mute, or joining again a few seconds later, brings no second card. "Don't ask in Chrome" is taken back in Settings, Meetings.
- R-47. When an alert for the same event is up (spec 1291's *join*), the card shall take its place, since the user has joined. For any other card in the place, it waits its turn, up to 2 minutes.
  **As built for 0.4**, with no calendar: any alert to join a meeting gives its place, unless it also has a to-do. A dictation, the quick panel, a Draft that waits and a pause of the alerts (spec 1291 R-61) are waited for too.
  While the card is up, a card that rises on its own (the morning card, a connector that needs an OK) waits until it has gone. Home redrawn by itself meanwhile does not clear its mark, so it still comes; with two that wait, the newest does (spec 391, R-53). Home opened by the person, or asked for again, clears it (coordinator, 31 December 2026).
- R-48. A meeting shall take the event whose time overlaps it, within 15 minutes, with a copy of who was invited. With two that fit it takes none and offers both. The user can change it. Without one, the notes step gives a title, and until there is one it is called by its time ("Call, 10:30"). From slice 3 on, a meeting with no event shows in HyperMe's own Calendar at its time, told apart from an event; not before, since until meetings take their event each call would show twice. It is never stored as an event, since that table is a copy of Google's, and HyperMe shall never write it to the user's Google Calendar by itself.
- R-49. **Meetings** shall be a section of Home: a list by day, search over titles and text, and one page per meeting. An event in Calendar that has a meeting shall open it, and so shall a meeting with no event.
- R-50. The feature shall need macOS 26. On an older one it shall not show, and Settings shall say why in one line.

## 4. What leaves the Mac, and to whom

| What | When | Goes to |
| --- | --- | --- |
| **The sound** | Never | – |
| The text of a meeting, both sides, with the dictionary's words | Cleanup is Cloud and the meeting's switch is on (R-55): after the call | The user's cleanup provider |
| The cleaned text and the user's own name. Never who was invited: code matches the names afterwards, so the model cannot take an owner from the invitation (R-34; narrowed on 24 December) | Cleanup is Cloud and the meeting's switch is on, or the user pressed Make notes: one request, and a second to the same service only for quotes that were not in the text (R-33) | The notes' provider |
| The same two | Cleanup is On this Mac, and the switch or a press as above | The user's own server on this Mac |
| Anything of it | Cleanup is Off or the switch is off, and no press | Nobody |
| One open item, as the user edited it | ↵ on a ticket preview | GitHub or Linear |

Traces, logs, crash files and the report bundle shall carry counts, times and step names only.

**The privacy boundary of `CLAUDE.md` changes**, since it was written for the user's own words. The owner said yes to this (Q-2). The line, now at the end of that point:
*"The text of a meeting the user chose to transcribe, other people's words included, may go to the user's own cleanup and notes providers, only when cleanup for meetings is in the cloud or they press Make notes; its sound never leaves the Mac (owner, 24 December 2026, spec 1293)."*

## 5. How a meeting is stored

One form, made with the knowledge base thread, so that 0.6 reads it with no migration. **0.6 reads. It writes only through three functions of 0.4's: people and presence, its own step, and `erase`.** Tables in `hyperme.sqlite3`, where to-dos and events already are, so that accepting an item is one
transaction. Sound in `meetings/<id>/`, outside the knowledge folder.

| Table | What it holds |
| --- | --- |
| `meeting` | Id of ten random characters, never used again; start, with its time zone, and end; title and who set it (user, calendar, notes); the language chosen; its end, which is its state (none while it is recorded); when Delete was pressed, if it is not done yet; whether the question of Stop and delete is open; how it started; **which reading is the current one**; the setting of cleanup it was recorded with, Cloud, On this Mac or Off (R-29); all but Cloud stay on the Mac; the state of the sound; why the last try to read it gave no reading, never with words of the meeting; its own copy of the event: account, event id, series id, title and times |
| `meeting_person` | An id of its own that never changes, the name, the address apart, whether it is the user, organiser or guest, their answer to the invitation, and presence: *invited*, *suggested* or *confirmed*. 0.4 writes only *invited*: an invitation does not prove someone came. Someone who was not invited has no role and no answer. The meeting says if the calendar's guest list was incomplete. 0.6 adds people and sets presence through one function of 0.4's |
| `meeting_reading` | One pass over the sound: number, language, model, when |
| `meeting_side` | What a reading found on each side the meeting should have (both in a call, one in a room): words, silence, sound with no words, or no file (or one where nothing was recorded). No words of the meeting |
| `meeting_gap` | When a side was lost while it was recorded: side, from and to in ms from the start (R-30). Written when the meeting closes |
| `meeting_turn` | Id, reading, position, side (me, them, room), speaker (empty in 0.4), start and end in ms, language, the raw words, the cleaned words, and the words as the user corrected them, which win |
| `meeting_item` | One line of the notes: kind (a **sentence of the summary**, decision, open item), text, language, whose and to whom, as someone on the list or as a name that was said, unknown allowed, the date as said and as a day, the run of the notes that made it, and its state: proposed, accepted, removed; the to-do or ticket made from it. **This origin is stored here only, never on the to-do, and nothing shows it.** It is kept because R-37 needs it so as not to add a to-do twice, `erase` to name the to-dos that came from forgotten words, and 0.6 to link through contexts without a migration |
| `meeting_quote` | Item, turn, exact words, and which words of the turn they come from: raw, cleaned or corrected. Each sentence of the summary has at least one; a row with no words only says that the line rests on that turn |
| `meeting_step` | Read, clean, notes, and one row for 0.6's *facts* (which keeps the state of its parts on its side): its state (R-25), service, model, when, and the reading it used. **It also says if the step runs by itself**, which is the switch of R-55: true from the yes or the switch, false from the moment it is pressed. Cleaning is never on without the notes. The first rows are written with the meeting, in one transaction; turning it on works only while the meeting is open, and off at any time; and only closed meetings are run |
| `meeting_gone` | Id and date of a deleted meeting. No words |

- **Ids do not change.** A new reading makes new turns; the old ones stay, unseen, until the meeting is deleted, so a quote always finds its turn.
- **A correction** of a turn, or a new reading, marks the steps after it as made from older words. Accepted and removed items are not touched (R-37). A new reading does not carry corrections over: Change language says so when there are any.
- **The copy of the event** is refreshed until the meeting closes, since answers change up to the start, and never after.
- **Who is on a project, and which page a name leads to,** belongs to the knowledge base and lives in its own tables, pointing at these ids. 0.4 writes no Markdown file and no folder in the memory.
- **Forget.** One function, `erase(turns)`, blanks the raw, cleaned and corrected words of those turns, whole, of the turns of every other reading that overlap them in time on the same side, and removes the items that quote them. The summary and the title the notes gave go too, and every other item keeps only what its own turn holds: its quote for a text, and the day and the name if they are there. A line is written to be understood alone, so it may hold words of a turn it does not quote. The blank rows stay with their times and a mark that says *erased*, not *empty*, so a later reading blanks the same
  stretch: all that was blanked at that moment, and no more with each reading. Running it twice does no harm. It answers with the accepted to-dos that came from those turns, and does not delete them. It cannot see the same words in a title or in a turn nobody named: 0.6's card looks for those.
- **The sound, on Forget,** is a choice of its own and no part of `erase`: it cannot be cut there, so the card shows it, says that it goes whole or that the words are still in it, and the user decides. 0.4 builds the function and its test, and 0.6 the card.
- **A meeting that stays on the Mac** (cleanup Off or On this Mac) stays so for 0.6 too, also after a press of Make notes.
- **Deleting.** No text is deleted by age. Deleting a meeting takes its rows and writes `meeting_gone` in one transaction, and then the sound; if that is cut short, the next launch ends it. A step still running writes nothing back afterwards: the meeting has a revision number that a deletion, a correction and `erase` raise, and a step saves only if it is still the one it started with; otherwise it waits to run again, or fails if it came from a press (R-55). Others can hear that one event.
- **The memory's page of a deleted meeting** exists from 0.6 on. The owner's answer (24 December, by button) is that the whole page stays, with its summary and decisions, and that the delete card says so and that the page can be deleted apart. 0.4 leaves room for that line and says nothing.

## 6. Design

### 6.1 The parts

| Part | Where | Notes |
| --- | --- | --- |
| `CallSense` | trait in `hyperme-core`, macOS side in `hyperme-platform` | R-11. Whichever of this spec's slice 1a and 1291's slice 8 comes first builds it whole, in a pull request of its own; the other uses it. Answer: `{app, process, uses_microphone, plays_sound, since}` for each app, and a notice when one changes. It never opens a stream |
| `meeting.rs` | `hyperme-core`, pure | The states of a meeting: asked, recording, closing, closed. It takes events and a clock, and says what to do. R-1 to R-4 and R-12 to R-15 live here and nowhere else |
| `MeetingCapture` | trait in core; macOS side in platform | Opens and closes the streams, needs the consent value. Its two seams for tests are the fake tracks and the fake recognizer (section 9) |
| `MeetingReader` | trait in core; a Swift piece built by `build.rs`, as the bubble is | Apple's `SpeechAnalyzer`, one per side. `SpeechProvider` gives one text at the end, with no times, so it is not reused |
| `MeetingStore` | trait in core; `task_store.rs`'s database | Section 5 |
| `MeetingNotes` | core, over `LanguageModel` | One request with a fixed form for the answer, then R-33's check |
| `AFTER`, the steps after a meeting (R-55) | core: a constant list, each with its step and its setting's key | The one place that Settings, the page's switches and the runner read. The words are the page's, and what a step needs is the runner's. 0.6 adds a line |
| Meetings page, group on To do | `app/web` | Existing list, card and preview pieces |

**System sound** comes from a Core Audio tap of everything but HyperMe, not from ScreenCaptureKit, which asks for the screen (research, 4.2).

**In the app or in a helper?** In the app by default: it cannot outlive the app, and there is one permission and one thing to sign. The rule, written before the test: capture moves to a helper process, alive only during a meeting,
if T-3 shows that an unanswered or refused prompt harms the microphone of the same process, or if T-2 shows key-down over its margin (section 8). The trait is the same either way.
**After slice 0:** neither harmed the microphone, and a dictation beside the open question starts in 0.3 s, so it stays in the app unless key-down, still to be measured, goes over its margin. For `CallSense`: macOS's notice about the microphone never comes by itself; its state is read again when the notice about a process's devices (`pdv#`) or its output (`pir?`) comes.

### 6.2 From sound to text

During the call, two recognizers give the live text with Apple's fast option. (In 0.4 only while live text shows: 6.2b.) It is for the screen and is not stored. After the call, both files are read again with the default option, and that is the text that stays: on the harder of T-1's two Spanish voices the fast option
raised words wrong from 8% to 14%. An hour takes about 31 to 38 s in Spanish, by proportion from 24 minutes. Until slice 4 the live text is used only to know whether somebody speaks and for the 30 seconds of R-19; it is not shown.

**Who hears that someone speaks** (R-12's silence, R-19's 30 seconds, R-42). Nothing here does today. Two candidates, both on the Mac: the level of the sound, in plain code, and Apple's own speech detector. Slice 0 (T-12) tries both on 40 clips each of speech, silence with keyboard, and music. Two marks, each to be passed alone: speech is heard in 39 of 40, and silence and music are taken for speech in at most 2 of 40 each. Music matters: with a tab that keeps the microphone and another that plays a song, a detector that
hears speech in it would let the recording go on until the 2-hour row. If neither passes on music, the 15-minute row asks by time alone, and that goes to the owner. Its cost goes in the hour's budget.

**Changed after slice 0** ([results](../../docs/results/2026-12-24-meetings-slice-0.md)): neither candidate passed on music. A third, not in the rule above, did: Apple's recognizer itself. There is speech in a stretch of 10 seconds when its final text gives 3 words or more with a mean confidence of 0.6 or more.
It fails when the wrong language is chosen (Spanish read as English: 0 of 120 clips heard), so a stretch where the chosen language hears nothing is read in the other one too, and speech in either counts, for R-12, R-19 and R-42 alike.
Final text comes about a second late with the fast option when people take turns, and up to a minute late when somebody talks without a pause (T-1). So it counts for the stretch it was said in, however late it comes, and **a stretch whose text is still pending, for 2 minutes at most, is not silence** for the two silence rows of R-12 (10 minutes with nobody, 15 with the other side silent). Every other row, the hang-up, Stop, a lock and sleep among them, fires at once, pending text or not. From slice 1c on, both recognizers run during the call; what they write is not shown before slice 4 and is never stored.
**Provisional**: synthetic voices, no real song. Slice 1c's first check repeats it with real songs and measures what the second language costs, and the nightly 20 minutes keep it.
**Where nothing can be transcribed.** The owner, 24 December 2026, relayed by the coordinator: "si no está pudiendo transcribir entonces no sirve de nada … cuando le das inicio a una … grabación … ha pasado un minuto o dos minutos si no se ha escuchado nada, debería saltar un aviso. Y pasados otros dos o tres, cuando en total hagan cinco o algo así, debería cancelar la grabación porque no tiene ningún sentido. Si no está viendo nada para qué va a seguir? … para que va a seguir ocupando recursos". This replaces his earlier answer of that day and the card by time alone that was recommended here. So:

- **A Mac that has no recognizer for the language:** the card says so and the meeting does not start (AC-37).
- **A recognizer that hears nobody from the start:** R-53.
- **A recognizer that was there and fails:** 6.5.

Three points wait for him. Until he answers, what is approved stands and slice 1c-3 does not build them.

- **OPEN 1, a language model that is only missing and can be downloaded.** R-26 and AC-16 say that the call is recorded and read when the model arrives; his words, "si no está pudiendo transcribir entonces no sirve de nada", may mean that it should not start. **Recommended:** HyperMe gets the models when Meetings is turned on. If that of the language on the card is still missing, the card says that it is downloading, the meeting does not start, and the card comes back when the model is there if the call is still on. The other language's model does not hold a meeting back; without it, R-19 does not ask, and R-53 does not run, since a wrong language could not be told from nobody. R-26 and AC-16 would change. The price: the start of that call is lost.
- **OPEN 2, a call where people arrive after the 5 minutes.** The coordinator's proposal, to be told to him: "Transcribe?" is offered again if somebody speaks. HyperMe cannot know that: once closed it has no stream, and opening one to listen would need a yes (R-1, R-4). What it can see without one is whether the app still uses the microphone and whether its sound output runs (R-11). **Recommended:** the message that says it closed keeps a **Transcribe** button, clicks only, for as long as the bound app uses the microphone. It opens the ordinary card (R-5), and only that card gives the yes. From slice 3 on, R-46's card also comes again, once, if that app's sound was off at the close and then runs for 5 seconds. Where an app keeps its output running while nobody talks, only the button is left; 0.10 and O-3 say whether Meet does.
- **OPEN 3, "Keep going" on the notice.** He asked for a notice and then the end. Every other card that ends a meeting by itself offers "Keep going", and somebody whose speech is not recognized would otherwise watch a real meeting end. **Recommended:** the notice has it too, and it ends R-53 for that meeting.

If the system refuses a second recognizer, on another Mac, the live window shows the other side only. The reading after the call does one side at a time.

### 6.2b Live text, as 0.4 has it (step 7)

**Reviewed 26 December 2026 by the architect (CHANGE FIRST) and the critic (FIX FIRST); this is the text after their findings.** What the owner asked for, as the coordinator relayed it: "que en una pantalla de Hyper se pueda ir viendo cómo va haciendo la transcripción [...] lo que están hablando otras personas y lo que hablo yo". 0.4 waits for it.

**The costly failures:** recorded sound that is lost or late because somebody reads; a dictation that starts later; words of a call kept or sent anywhere, or shown after the hang-up.

What he sees:

- **On the meeting's page**, while it records, a button **Show live text** opens what is said, in order of when it was said, each line under **Me** or **Others**, the names the page has after the call. **Hide live text** closes it. It follows the last line unless he scrolled up.
- **On the sign**, a click opens it, as today, and the last words show too, with who says them.
- **It has the whole call, also when it is opened at minute 10**: it reads what was recorded, fast, and then goes on with the call. Until then both places say "Catching up with the call…", and the sign shows no older words running past.
- Words may change on the screen while the recognizer is not sure. The text after the call is the one that stays (6.2).
- Nobody spoke yet: "Listening…". One side fails: "The others' words are not shown for now." or "Your words are not shown for now." Both: "Live text has stopped. The recording goes on." No model: "The recognizer for this language is not on this Mac. The recording goes on."
- A hang-up is noticed up to 2 seconds late. What was said in them may show for that moment, and then goes away.
- Several people on the other side are one side. In 0.4 a call without headphones may show their words on both ([1611](https://github.com/AndresHG/HyperMe/issues/1611)). Who shares the whole screen shares the open sign too.

**The choice: where the sound comes from.** (a) Read the files that are being recorded, from their start, while live text shows; (b) two recognizers for the whole call, as 6.2 says, fed by the recorder. **(a)**, as the coordinator preferred, because it does not touch the recorder: each piece reaches its file before `write` returns, unbuffered (`wav_file::append`), a sample's place is its time, and what was read never changes value; the file only gets shorter at a hold. It costs nothing to who never opens it. What it gives up is that nothing listens when live text is closed, which 0.4 does not need: the silence rules and the language question that needed it are not in it (12.1, 1612). (b) would cost 5.4 to 6.8% of a core in every call and put a second receiver on the recorder's thread.

**What this changes of the approved text, for 0.4:** the recognizers of 6.2 do not run during the whole call, only while live text shows. The sign opens closed at each new meeting, not "as it was left" (R-8), so that words show only after his click in that call. A recognizer that fails (6.5) never reaches the recorder, which stays with `Hearing::Nothing`: no question comes of it.

Rules:

- L-1. **It reads only while it shows.** The page shows it for 5 s after each of its own reads, so a page that dies, is left or is closed with Home stops it by itself. A page whose window is minimised or covered does not ask, so it stops too, within 5 s. Seen again, it goes on from where L-6 says, not from the start of the call: hidden for less than 5 s nothing had stopped, and after that it catches up, each side from there: for one that has spoken, what was said since its last settled words, which after half an hour hidden is half an hour. **A side where nobody has spoken, as with the microphone muted, is read again from the call's start each time, until live text has once stayed open for a minute after catching up with it.** So short looks at a long call can cost the burst of section 8 more than once, for that side ([1624](https://github.com/AndresHG/HyperMe/issues/1624)); no word is lost. The sign shows it while it is open, and starts the reading a second after the click, since most who open it want Stop.
- L-2. **The recorder's callback only leaves what it shows in a `watch` channel.** It takes no lock of live text, reads no store, and opens or drops no reading: a task of live text does. Files are opened to read only. On the main thread runs only the drawing of the sign's words, 4 times a second at most, with one pending at most; it moves and orders nothing.
- L-3. The user's dictation is silence in the files (R-22, R-23), and so it is here.
- L-4. **At a hold (R-13) both readings stop, and every line that ends after the end of its file, which the hold has just cut, goes**, with all the words that could still change. "Keep going" and the return of R-14 read on. When the meeting closes all is forgotten, and the page drops its copy.
- L-5. **It is kept nowhere**: in memory only. No row, file, log or trace has its words, nor does an error or a `Debug`. Words are cut by characters, never by byte, since Rust's panic would quote them.
- L-6. **A new reading of a side starts where nothing said is lost**: at the first word that could still change; else at the end of its last settled line, or where it was a minute before, if it has kept up with the call since, whichever is later. (Given fast, as when it catches up, sound may be far ahead of its words, so what was given says nothing of what has shown.) Its times are moved by that place.
- L-7. Unsettled words take the place of the unsettled ones of their side that they overlap; a settled line removes those it overlaps. A result that may change is one event with all its text, empty included, never split at a pause.
- L-8. A side that fails is opened again after 5 s, then twice as long each time, 60 s at most, and 5 s again after a settled line. A recognizer that takes nothing for 15 s with more than 5 s of sound waiting counts as failed. With no model it is not tried again until live text is opened again; nothing is downloaded.
- L-9. **The reading after the call waits for the live ones to be gone**, 5 s at most, since Apple refuses too many at once and a refused reading would leave the meeting with no text.
- L-10. **New words never change the sign's frame.** Open, it has one box of fixed width and height: a question if there is one; else the last words; else, while the others give no sound, the explanation of 6.5; else the note. With a note it has the last line, not the last two. Open System Settings, once there, stays until the sign is closed. The words are not in the accessibility label but in its value.

How it is built, with what there is:

| Piece | Where | What changes |
| --- | --- | --- |
| The fast option | `SpeechReader.swift`, `meeting_reader.rs` | `hm_reader_open` takes a flag. Live asks for `volatileResults` and `fastResults`, at utility priority. A result that is not final is an event of its own; a final one goes as today, after an empty one that clears its stretch. `AppleReader::live()` is a second value of the reader: the trait does not change |
| `LiveText` | new, `hyperme-platform/src/meeting_live.rs` | One task: who shows it, one reading for each side, following the file by place, the lines, how far each side is. Portable; tests with a made-up reader and the real files |
| Who starts and stops it | `wiring.rs`, `sign.rs` | L-1 and L-2 |
| The sign | `meeting_sign.rs` (core), `sign.rs`, `MeetingSign.swift` | L-10, and a small call that sets the words only |
| The page | `Meeting.svelte` | One command, asked about 3 times a second while it shows: the settled lines after the ones it has, those that may change, and the note. Settled lines are only added, in order of arrival, and the page orders them by time; when a hold took some away a new `epoch` gives them all again. It carries the meeting's id: another gets nothing |

Not taken from the reviews: Apple's `resultsFinalizationTime`, which may settle words without a final result. Settling them by it could show a stretch twice when its final result comes after; left as they are they only look unsettled and are read again after a reopening.

Prior art and reuse: the reader (1b), the files, the made-up reader and streams of the rig, `Heard.settled`, the sign's window. No new library and no change in the recorder.

Cost: slice 0 measured both recognizers with this option at 5.4 to 6.8% of one core over an hour, 8.9% in the worst 5 minutes, and 59 MB of footprint at minute 60 with Apple's service. The limits are 15% in the steady state and 400 MB (section 8). A hosted Mac has no recognizer (section 9), so `examples/live_text.rs` measured the rest on the owner's Mac, from files, with no window and no microphone ([26 December](../../docs/results/2026-12-26-live-text-cost.md)): 7 to 8% of one core once it has caught up; catching up takes 2.6 to 2.8 cores, for 6 seconds at minute 10 and 33 at minute 60; about 65 MB with Apple's service, and 92 with a third reading beside it. Key-down's own path beside it needs the microphone, so it is not in that program: it is measured with the owner there. If the limit of the steady state is broken, it is slowed down, and the numbers go to the owner; the catching up, over that limit, is accepted by the coordinator as a default; the owner was told and can veto it before 0.4.0 (section 8).

Checks: `e2e::live_text_is_not_stored`: what was said before the click shows, then what is said after within 2 s, on the page and on the sign, each under who said it; Stop does not move under new words; nothing after the end; the made-up reader says its live words in another way than the final ones, so that one of them in the store, a file or a trace is seen. Unit tests for L-1, L-2 (a reader that hangs, live text's lock held, and the recorder's callback returns), L-4 (with the real files and a hold from 2 s back), L-6 to L-9 and the order of the lines. Images of the page and the sign in each state. Apple's own words, from files: `examples/live_text.rs words`, by hand, since no hosted Mac has its recognizer; its rule is held by `tests/live_words.rs`. Its words in the real window, with the focus, and a dictation while it catches up are not automated yet ([1629](https://github.com/AndresHG/HyperMe/issues/1629)), and wait for the owner's card, as the other live checks of 0.4 do ([1630](https://github.com/AndresHG/HyperMe/issues/1630)).

### 6.3 The bar of the language question

In T-1 the right language had the higher confidence 16 times of 16 at 30 seconds, on clean synthetic voices reading two texts per language. The gap was 0.31 to 0.92 for Spanish speech and only 0.08 to 0.17 for English speech, **the case where a wrong choice is hard to see**.
So a bar that looks prudent, such as 0.2, would never warn about an English call. Rule: slice 1d starts at 0.05 and is tuned on at least 60 new clips, in both languages, with accents, call-quality sound and two people talking. It must warn in
9 of 10 wrong choices and raise a false question in at most 1 of 30 right ones. If no bar does both, the owner is asked which error he prefers.

### 6.4 Files

While recording: raw 16 kHz, one file per side, with the WAV writer and the repair at launch that dictation has (`history.rs`), its rate made a parameter. 230 MB an hour. After the steps: AAC at 32 kbps, 29 MB an hour. At 8 hours a week for 30 days that is about
1 GB, against 8 GB raw. Slice 0 read the same clips from both, with the rule "AAC stays if words wrong rise by at most 1 point": **it stays** (at most 0.8 points more on the mean, though two of four single noisy Spanish calls were over 1, in noisy Spanish; the text comes from the raw file anyway).

### 6.5 When something fails

| What fails | What the user sees |
| --- | --- |
| System sound is refused, which macOS never says: no error, only zeros, or no frames while its question is open | A line on the sign within 10 s of the call app playing sound, and the way to System Settings on a click. The microphone goes on. A call where nobody speaks yet may look the same, so until the first sound of theirs arrives the sign says only **"I can't hear the others yet"** ("Aún no oigo a los demás", the owner, 24 December); that line goes away with the first sound |
| The microphone is refused | The card says so and does not start |
| One side stops in the middle, told by frames that no longer arrive and not by an error; macOS itself stops the microphone whenever a sound device changes | The sign says which. HyperMe opens it again; the gap is noted on the page. A device change is never the end of a meeting. macOS may also stop giving the others' sound without saying so: after a break, only zeros. HyperMe then opens that recording again by itself, within 2 s of the loss, or a little more when it dies again at once. One that lives but is quiet after a break is opened again too. So is one whose sound comes torn: 5 audible pieces of sound (over about -60 dB) under 50 ms, between exact zeros of 1 ms or more, within 5 s. If the next is torn too, it stays while the wait since the last opening grows: 4, 8, 16, 32 and then 60 s, and 2 s again after a minute with none torn. If the next gives only zeros from its first block it is opened again after 2 s, and each after it that does the same after 4, 8, 16, 32 and then 60 s, until one gives sound: it may be dead, or nobody speaks. All this only once the earlier one has closed: until then a torn one stays, and one that gives only zeros in its place is told as lost after a minute. Two exceptions to the above: the sign does not show such a swap, and a loss under 1 s is not told on the page. Known limits: a recording riddled with silences and no break, when the sound between them comes in pieces of 50 ms or more, or in fewer than 5 within 5 s, or are too quiet to be heard; short clicks through a noise gate, 5 within 5 s, which are taken for a torn recording; a new one that is dead from the start, unless it was opened in the place of a torn one (its silence is not noted on the page); and one that dies with a stutter (a block of zeros, a block of sound, then zeros for good with no new break), which is not noticed |
| A recognizer fails, of either side or language, in the middle or before anybody was heard | The recording goes on and the sign says that the live text has stopped; HyperMe opens it again. R-53 ends for that meeting. While it is down neither silence row runs, and "Still in the meeting?" comes 10 minutes after it failed, and every 10 minutes, as when no call can be seen. Once it is back, silence counts from that moment. One that fails and comes back again and again hides no silence for long: "Still in the meeting?" comes at the latest 20 minutes after the last speech, the last "Keep going" or the yes. The text comes from the reading after the call, which can be run again (R-25) |
| `CallSense` cannot read | No card by itself; starting by hand still works, and HyperMe asks every 10 minutes (R-12) |
| A crash or power cut | At the next launch the meeting is there up to the last seconds, closed, and its steps run |
| The disk is full | It stops and keeps what it has |
| No network, no key, no credit | The text is there; "Notes failed" with Try again |
| The model gives no items | "Nothing decided or left open was found", never an error |
| The model's answer is cut off | Said so, with Try again. What came is not shown as complete |

## 7. Who writes the notes: the plan of a full choice

Weight: **full** ([HOW_WE_DECIDE](../../docs/HOW_WE_DECIDE.md)). This is the plan, due before code. **Nothing paid runs without the owner's yes.**

- **Already decided, not reopened:** with cleanup in the cloud or on the Mac, the same provider makes the notes, by itself (26 November and 24 December). So slice 2's starting point is *same as cleanup*. The study says which **model**, whether that stays the right
  default, and which prompts.
- **Use.** Someone in a tech company, several calls of 30 to 60 minutes a day, Spanish or English, text with 15 to 18% of words wrong. He is not waiting. **Order of what matters** (ours; the paid run's first screen shows it, and he confirms it there or stops): nothing invented; his own open items found and given to him; cost; time.
- **Candidates.** (1) No model: words such as "I'll send", with a date, found by code. (2) **Baseline:** `gpt-oss-20b` on Groq, which cleans today. (3) `gpt-oss-120b` on Groq. (4) Claude Haiku 5.5. (5) GPT-6 Luna. (6) Claude Sonnet 5.6. (7) On the Mac: Qwen3 4B, which read a four-minute Spanish text well once.
  (8) Apple's own model, whose window of 4,096 tokens would cut an hour into pieces. Names, prices and API shapes are read again in the providers' pages on the day. The paid run tries one level of reasoning, medium. So a cheap model that falls short is "not good enough at medium", and is tried at others before it is dropped for good.
- **Shapes.** One request, against two (items first, then the summary from them). Whole meeting against parts of 8,000 to 16,000 tokens.
  **Changed by the free part (24 December):** two requests bought nothing and are dropped. On Groq's free plan (8,000 tokens a minute, read on 24 December 2026) an hour of 8,500 to 18,000 tokens does not fit in one request, so the parts are of 4,000 tokens, joined by one more request.
- **Reference.** Invented meetings written from a list of known items, so the answer exists before the text. Not a model's output. For real ones, the owner's own accept, edit and remove.
- **Data.** 48 invented meetings, half in Spanish and half in English: 24 at first, 4 of each language an hour long, and 24 more of 30 minutes for the paid run; two-person and group calls; with traps ("I could do that", an idea dropped, a changed date, a joke, a planted instruction). Read aloud by synthetic voices and through the real recognizer, so the errors are real. 8 to tune, 40 to judge (16 in the free part).
- **Rule, written before the run.** In short, and complete in 7.1. Out: any item from a planted instruction; more than 2% of shown items invented; a quote check that lets one altered quote through. Out too: under 80% of the user's own items found. Then the most of them; a cheaper model wins if it is surely within the margin of the best.
- **Also measured:** wrong owners, items lost to the quote check, failures, cost an hour and a month, time at the median and the 90th percentile.
- **Bias.** Counted by code against the list; where a person or model must judge a wording, names are hidden and the order is random. Forty meetings do not show a difference of a point or two, and the note says so.
- **What costs nothing, and goes first.** By "Money and tokens" in HOW_WE_DECIDE, a strong model in a Claude session does this, with invented text only (trying prompts and shapes there is our extension of that rule: a filter, not a result):
  1. The 24 meetings and their keys, starting from those the knowledge base thread already has; the synthetic voices and Apple's recognizer, on the Mac.
  2. The form of the answer, the prompts and the quote check, tuned on the 8.
  3. One request against two, and the whole hour against parts, with Haiku, Sonnet and Opus sessions. Opus is a ceiling: if it misses the marks of the rule, the task or the prompt is wrong, not the model.
  4. Candidate 1 in plain code, and candidates 7 and 8 on the Mac. These three are the real thing, speed included.
  5. Judging the wording, with names hidden.
- **What a session cannot say:** how long the app waits, what it costs, what a reasoning level does (a session does not say which it used), whether the provider keeps to the form or cuts the answer, and anything about Groq's models or GPT-6 Luna. **So a session may drop a prompt or a shape, and never picks the model.**
- **Changed on 24 December:** most of the next point goes through OpenRouter for Groq's two models, with a small direct check before a model is dropped or a time is quoted ([why](../../docs/results/2026-12-24-meetings-slice-0.md)).
- **What needs keys:** the five models, by the plan in 7.1.
- **Cost of that part:** up to USD 10, by the sums in 7.1. In the knowledge base's test GPT-6 Luna cost about six times what the simple sum gave, because of hidden reasoning.
- **One more bias:** Claude writes the meetings and is also a candidate. The key comes from the list of items and not from a Claude reading, and the note gives the results for Claude's models and the others side by side, with this said beside them.
- **The cleaning prompt** for a meeting is a new job too, so it needs its own test, apart from this run and with its own yes: words wrong, names mended, and numbers and negations changed, which must be none in the judging set.

### 7.1 The paid run

The owner said yes on 24 December to **up to USD 10**, with these five models over three keys: Anthropic for Claude, OpenAI for Luna, OpenRouter for Groq's two models. **His rule of the same day:** Claude always on his Anthropic key, OpenAI's own models on OpenAI's API, OpenRouter only for open models; the program refuses anything else. He pastes the keys and starts it. This was written before the run; a later change is said to be one.

**The design**, changed on 24 December before any paid request, because the first one (16 meetings read three times, two shapes, cleaning, three levels of reasoning) would have spent nearly all the 10 and often ended in "cannot tell". What a model misses, it tends to miss each time, so a new meeting says more than a second reading of an old one. Now: **40 meetings, each read once**, and only what the choice needs.

**What runs.** One command, `spikes/meet-notes/run.sh`. Every model has its own line of requests, one at a time, in the same mixed order. Reasoning is medium for all.

| Step | What | Requests for one model |
| --- | --- | --- |
| Measure | 4 of the 8 to tune (Spanish and English, 30 and 60 minutes). Shows what a meeting costs and how much each model reasons, and a new forecast | 4, or 16 in parts |
| Decide | The 40 to judge, in 5 blocks of 8. Each block has both languages, and old and new meetings. **No model starts a block before all have ended the one before**; one that stops for good does not hold the others | 40, or 128 in parts |

- **It goes on by itself only if the new forecast leaves 20% of each stop unspent.** If not, it says how many blocks fit with that spare, the same number for every model, and waits for "yes" or stops there. Below 3 blocks it does not go on. The forecast goes by what meetings as long have cost each model, counts retries, and is made again after each block. Once judging has begun, the spare may be used to reach the 3 blocks, and for nothing else. The first screen says so. The 20% is of the whole stop: Anthropic's 6.4 of 8, for its two models together.
- **The 40:** the 16 there were, and 24 new ones of 30 minutes, 12 in each language, with 4 or 5 to-dos of the user's own in each, 7 to 9 items, and 4 or 5 traps of the same seven kinds (planted words in 10 of the 24). Written like the first: the list before the text, checked by somebody else, read aloud by voices in a noisy room and through Apple's recognizer. They have about 164 of the user's own items instead of 56. They are denser than the old ones, and more of what is open is the user's (68% of the open items), so the result is also shown for old and new apart.
- **The shape is fixed.** Groq's two read in parts of 4,000 tokens joined by one more request, since a whole hour does not fit in its free plan. The other three read the whole meeting in one: on the 8, in the free part, parts bought nothing (22 of 22 own items both ways). What is chosen is a model *with its shape*.
- **Left out, for another day and another yes:** cleaning the text, other levels of reasoning, the other shape, a second reading. So the result says nothing about how much a model changes between two readings.
- **A failure** is an answer cut off, refused, not in the form, or slower than 10 minutes. An answer may have 16,000 tokens, hidden reasoning included, the same for all. A failure is asked once more, as "Try again" does, and both tries are counted. If a request fails twice, the whole meeting has no notes and its items count as not found.
  A busy service is not a failure of the model: it waits and goes on.
- **The form of the answer was changed on 24 December 2026, before any paid request**, so that the app's own form is what is measured. When the notes were being built (slice 2), the measured form lacked three things this spec asks for. Every candidate gets the new one, today's default included; the prompts are `one-d`, `part-d` and `merge-d`, and differ from the `c` ones in this only:
  - each **sentence of the summary** names the turns it rests on (R-32);
  - an open item with a day also has **the words that say it** (R-33);
  - a **title** (R-48).

  What they count as, set before any answer in this form was seen: a sentence that names no turn there is counts as **left out**, since the app does not show it; a true sentence whose turns do not show it is **wrong source**, a name of its own, shown apart and **not invented**; a sentence that says what the meeting did not is **invented** whatever it names. The title is read like a sentence. A day whose words are not in the text is counted apart: the app shows the item with no day. None of these enters the rule, except that a planted title or sentence puts a model out, as a planted sentence did. The rule, the margin, the models, the 40 meetings and the stops did not change. The app's own prompt has one sentence more, about turns marked "Room", which these meetings do not have.
  **Tried** on the 8 tuning meetings only, in free Haiku sessions: the user's own to-dos 21 of 22 whole and 22 of 22 in parts (22 and 22 before), every sentence names real turns, every day has its words ([table](../../spikes/meet-notes/README.md)). No word changed after the first try, and nobody opened a judging meeting for it.
  **The cost** stays inside the sums below: they counted 1,500 tokens for a meeting's notes, and in the new form they take about 900, 1,600 at most.
  **The scorer was put right too, on the same day and before any paid request:** an owner given as the user's own name counts as the user, since the request tells the model that name and the app takes it so. Before, a model with that habit would have been counted as giving him nothing.
  **Where the app will still differ from what is measured:**
  - It asks once more for quotes that are not in the text; here such a line is lost at once.
  - It drops a quote that both sides said when the time given is of neither; here the nearest turn counts.
  - It takes a quote of one word when that is the whole turn at that time; here a quote has two words or more.
  - It shows a day only when code can hold it against the words, so "Day with no words for it" is the least of the days it hides.
  - Its rules go in the system message, and it does not yet ask for the strict form of JSON (2-1b), which comes before slice 2 is offered.
  - It sends the whole meeting. Parts, which both Groq models use here, are not built: if one of them wins, parts come before it is the default.
- **The form** is asked for with each provider's own strict form of JSON. No answer is streamed, because Groq does not offer both together; so the time is for the whole answer.
- **What counts as invented:** a fresh Claude session reads **every line shown** for the 40, the ones code found too, every title and every sentence of the summaries that is shown, against the text and the list of items. It sees no model's name and all are mixed. It uses the names of the [reading's page](../../spikes/meet-notes/README.md): planted, invented or true, and wrong source for a sentence of the summary. A second one reads all that the first called planted or invented and one in ten of the rest. Where they disagree the owner or a person he names decides, still with no name shown.
  The session that tuned the prompts does not read the 40. Both sessions are Claude, as two of the candidates are; the page says so.
- **The rule, complete**, on the blocks that every compared model finished:
  1. **Out:** one line or sentence planted; more than 2% of the lines shown invented; under **80%** of the user's own items found; or more than **20%** of the to-dos it shows as his being somebody else's (in the free part: Opus 0 of 56, Haiku 2 of 24, Qwen 15 of 53). Intervals are given, and where the one for "invented" holds the 2% the page says "narrowly": near the limit it is close to chance. Sentences invented in a summary, and invented titles, are shown apart. If nobody is left, none is good enough *at medium reasoning*.
  2. **An own item is found** when it is shown as an open item **of the user's**. With another owner the app would not offer it to him; that looser count stands beside it.
  3. **The best** is the one, of those left, with the most own items found. The others are compared with it only.
  4. **How far behind** each may be comes from drawing the meetings again 10,000 times: a 95% interval of the difference.
  5. **Cheaper** means at least **USD 1 a month** less, at 84 meetings a month (4 a working day). Below that the price is the same: cents do not buy a lost to-do. This figure is our default; the owner has been told.
  6. **The margin is 10 points**, one setting (`MARGIN` in `paid.py`), fixed before the run and never moved after it. **The owner's decision, 24 December 2026:** "Hasta 1 de cada 10" (up to 1 in 10). A cheaper model whose interval ends inside the margin is **good enough**, even if it is surely a point or two worse: that is what a margin means.
  7. **The winner** is the cheapest good enough one; among those that cost the same, the one with more own items, then the faster. A cheaper one that is behind by no more than the margin, but whose interval ends past it, is **unsure**: it is named beside the winner. One behind by more than the margin is dropped. Only when **no** cheaper one is good enough and one is unsure is the answer **"cannot tell"**, and the owner gets the table. With no cheaper one in play, the best wins.
  8. **The two sets have to agree:** if the winner is more than the margin behind on the older meetings alone, which hold all the hours, the page says so and the owner decides.
- **Unfinished:** a model with fewer than 3 whole blocks is not compared, and the result reads "the best of those that finished". It is never called a loser, and more money needs a new yes.
- **Money.** Stops of 7.8 for Anthropic, of which Sonnet may use 6.8, 1.65 for OpenRouter and 0.55 for OpenAI, where Luna's hidden reasoning was more than the sum in an earlier test, held by the program. Our sums, at 3.3 letters a token and 2.5 for Claude's:

  | Models write, hidden reasoning included | Anthropic | OpenRouter | OpenAI | All |
  | --- | --- | --- | --- | --- |
  | only what the notes need | 2.1 | 0.46 | 0.08 | 2.6 |
  | three times that | 3.9 | 0.79 | 0.14 | 4.8 |
  | six times that | 6.6 | 1.29 | 0.24 | 8.1 |
  | *what may be spent with 20% spare* | *6.24* | *1.32* | *0.44* | *8.0* |

- **What it can tell.** A simulation, not a measure: the dearer model finds 95% of the own items, the margin is 10. In the first number most misses change between readings; in the second they nearly always repeat. "Cannot tell", in 100 runs:

  | The cheaper one is behind by | 40 meetings once | 24 once (3 blocks) | 16 three times (before) |
  | --- | --- | --- | --- |
  | 0 points | 1 / 0 | 10 / 5 | 4 / 10 |
  | 3 points | 19 / 16 | 42 / 36 | 26 / 38 |
  | 10 points | 48 / 49 | 50 / 50 | 45 / 39 |
  | 15 points | 5 / 3 | 12 / 10 | 8 / 11 |

  From [`design.py`](../../spikes/meet-notes/design.py), 600 runs a cell, so a figure may move by 4. The 80% limit is in it; what is invented, and to-dos of others, are not. Ten points is the margin itself, where about half is what an honest rule should say; the owner then gets the table with the best estimate. With 40 and a model 3 points behind, the cheaper one is taken 81 to 84 times, and the dearer in fewer than 1; with one 15 points behind, the dearer is taken 95 or 96 times.
  With five models, the four cheap ones 3 points behind: "cannot tell" 1 or 2 times; 23 or 24 if they also lose 3% of the meetings; 12 to 19 if all find only 82 to 85%. With a margin of 5 and two models it is 66 at 3 points; with 15, 1 or fewer.
- **How hard the 24 new meetings are** (24 December 2026, before any paid call). Free Haiku sessions wrote the notes of eight of them, every third one, chosen before looking, with the run's own prompt, on the text as written. They found all 37 of the user's own to-dos: 90% had been set beforehand as too easy. So all 24 were written again the way real talk goes: to-dos agreed without saying so, given by "you" or a role, changed or withdrawn later, in pieces, two subjects mixed ([how](../../spikes/meet-notes/WRITING.md)). Readers who had not written them found all 202 items without the lists; the few dates they had to guess were repaired.
  On the same eight, Haiku then found **32 of 37 (86%)**, with 4 owners and 4 dates wrong, where before there were none. One reading each, on clean text: the run uses the recognizer's.
  The prompts and the rule did not change for this, and no text was changed after its second reading. These marks are **not part of the comparison**. The lean to remember: it was Haiku that showed the first version was easy.
- **More lean to say on the page:** the prompts were tuned on Claude sessions only, and the new meetings were written by a Claude model, as the first were.
- **What it cannot say.** The times go through OpenRouter for Groq's two models. Before one of them is dropped, or a time is quoted for the app, a small check runs on the provider's own API.
- **Frozen before the run:** the prompts, the meetings and their lists have fingerprints that the program checks before it sends. It keeps the commit it ran from beside the results.

### 7.2 A second reading, on real meetings

The owner asked why invented meetings alone (24 December), and he is right that they can flatter a model: they are cleaner and tidier than talk. So there are two readings, for two questions.

- **The invented ones choose between makers.** Every item is known, and every maker may read them.
- **Real ones check that the marks hold**, with length, noise, two languages and people interrupting. Claude models only, in Claude sessions on his account, under all of section 11, and with **nothing of his day job**. Never through these keys, OpenRouter or Groq. For this reading that is narrower than point 2 of section 11, which lets a test copy use a Claude model with his key: here it does not.
- **How.** The same prompts, on **5 meetings**, as in the gate of 0.4. With fewer it is reported as a look, not a measure. He marks each line shown as right, wrong or invented, and says what is missing; totals only come out. A session on a real meeting is compared with the same kind of session on the invented ones, never with the API's marks. The rule: if his own items found fall more than 15 points, or more than 2% of the lines are invented, the invented marks are not to be trusted, and the page says so. One invented line is looked into, whatever the share.
- **What it cannot say.** It cannot compare other makers. A session is not the API either, so it gives no time and no cost. If another maker's model wins, the coordinator asks him before it sees anything real.
- **Which meetings:** he allowed those of his own company for tests, never his day job's. His partners agree ("Mis socios no tienen problema", 24 December 2026), as long as nothing leaves for outside or for the public repository. That answers for them: a meeting with anybody else on it is left out unless that person has agreed too (section 11, point 5).

Slice 2 can be built with the starting point and a stand-in model. It is not offered to anyone until the study has its result and the owner has chosen the default.

## 8. Budgets

| Measure | Limit | Checked by |
| --- | --- | --- |
| Idle memory and processor time, nothing recording, with `CallSense` on | As today: under 100 MB, near 0%. At most 2 MB more than without it, and no timer | The nightly idle check, with the feature on |
| The same, 2 minutes after a meeting closes | The same as before it | The same check, after a scripted meeting |
| **An hour of a call**, both sides, live window open: HyperMe and Apple's service together | At most 15% of one core once it has caught up, and 400 MB, and memory at minute 60 within 10 MB of minute 5. Catching up is over it: 2.6 cores for 6 s at minute 10 and 2.8 for 33 s at minute 60, after a click. This is accepted by the coordinator as a default; the owner was told and can veto it before 0.4.0. Condition: a dictation begun in those seconds has no hole and no missing beginning, and starts within the key-down row below (under 50 ms at the median, at most 5 ms more than without), or the catching up is slowed before 0.4 ships: tried with the owner there, after a rehearsal on a hosted Mac, where busy programs stand in for Apple's recognizer, which is not there (#1293) | Slice 0's hour on the owner's Mac (T-2), then a nightly 20 minutes |
| Battery for that hour | Reported, no limit yet | T-2 |
| Key-down to recording with a meeting open | Under 50 ms at the median, and at most 5 ms more than without one, in the same run | Nightly, both ways |
| Key release to cleaned text, with a meeting open and while one is being read | Under 800 ms at the median, as today | Nightly, both ways |
| Hang-up to closed | 30 s, at most 32 | The clock of the rig, and live |
| An hour's text ready | 90 s; notes 60 s more in the cloud | Slice 0, and the study |

The hour's limits come from T-1 (3 to 7% for Apple's service, 150 to 230 MB, 1 to 3% for the tool), with room for capture. Those MB were what the service had in RAM; by footprint, which is how memory is counted here, it is 32 to 48 (slice 0). Slice 0 confirms them or brings new ones to the owner **before** slice 1 is merged. No budget is raised in silence.

## 9. What the rig needs first

| Piece | What it does | Built in |
| --- | --- | --- |
| **Fake streams** | Invented sound goes in where the streams come out, for both sides, *me* and the others, with a script: a phrase, a side that goes silent, a gap, a start that comes late | Slice 1b, first |
| **Fake recognizer** | Gives scripted turns, a missing model, a refusal, a confidence for each language | Slice 1b, first |
| **The rig's clock** | Hours pass in a moment. It is 1291's slice 1a; whichever comes first builds it | Slice 1a or 1291 |
| **A small call app** | Takes and releases the microphone and plays sound on command. An extension of `rig/fixture` | Slice 1a, with `CallSense` |
| **An open-stream witness** | From outside the app, asks macOS whether HyperMe's processes use the microphone or a tap. The proof that a recording ended does not rest on our own word. If macOS does not show a tap to another program (task 0.2), it proves it by effect: the call app plays a tone after the end, and no file of HyperMe's grows or is made | Slice 1a |
| **A stand-in notes model** | Returns real, altered and invented quotes, an unknown owner, a cut-off answer | Slice 2 |
| **T-10: the hosted Mac** | Can it be granted system sound; does it have Apple's recognizer and its models; can two virtual devices keep two sounds apart | Slice 0 |

**T-10's answer:** system sound can be granted and two devices keep two sounds apart, but a hosted Mac has no recognizer. What needs a real one, 1c's check of who hears speech and the nightly 20 minutes among them, runs on the owner's Mac.

If T-10 says no to one of these, the check runs unattended on the owner's Mac (code M of spec 671), and building the missing piece is part of the slice. Only the owner accepts a gap, on the item's card.

## 10. Acceptance criteria

Test names are the ones to write; none exists yet. All voices and meetings are invented. The number before the tags is the slice.

**Slice 0**

- AC-1 (sections 6 and 8): T-2 to T-8 and T-10 to T-12 have a written answer with numbers, and the five choices that hang on them (app or helper, same call or another, file format, who hears speech, the hour's budget) follow the rules written here. [record: docs/results/<date>-meetings-slice-0.md] [needs his Mac: M]

**Slice 1**

- AC-2 (R-1, R-4): for every order of up to six events (card, yes, no, hang-up, second call in the same app and in another, keep going, restart, crash), capture is asked for only after an unused yes; and only one place in the code can make that value. [check: meeting::tests::no_capture_without_a_yes, e2e::meeting_needs_a_yes, e2e::close_on_the_card_is_a_no]
- AC-3 (R-2): sound played before the yes, and with the card closed or left alone, is in no file and no row, and the outside witness sees no stream open. [check: live::nothing_recorded_before_yes]
- AC-4 (R-3, R-52): an ↵ typed in another app as the card rises, within 30 s after a dictation, or on return to the Mac goes to that app and starts nothing; with "Call ended" up, ↵ and Esc go to that app and change nothing. [check: live::meeting_card_takes_no_stray_return]
- AC-5 (R-7, R-8): the sign and the red icon show from the opening of the streams to their end, with Hyper hidden and in full screen too; nothing starts without the sign; when neither shows for 5 s without a break, or the app does not answer for 15 s, the recording stops, but not for a dark screen; a click opens the window and focus stays; Esc does not stop.
  [check: live::recording_sign_is_always_there, e2e::a_whole_meeting, e2e::no_sign_no_recording]
  A recording that stops by a fault says so at once, over a Draft or a deep task too, which is back after it with what was typed. It holds no keys, waits, while a field of that card has the keyboard, for 20 s without a key or a dictated word, and for the end of a dictation; until it is answered it comes back (#1587). [check: pill::a_stopped_recording_is_said_over_a_draft_and_a_deep_task, e2e::deep_draft_form_under_a_stopped_recording, e2e::deep_draft_run_under_a_stopped_recording]
- AC-6 (R-12, R-13): the small call app hangs up: the card comes, and with no answer the outside witness sees no stream 32 s later; the words said after the hang-up are in no file, no row and no request, also when HyperMe is killed, stopped, locked or quit at second 20 of the 30. [check: live::stops_after_hang_up, e2e::words_after_hang_up_are_gone, e2e::killed_inside_the_hold]
- AC-7 (R-12 to R-15): each row of R-12's table closes as written; a call that still runs when nobody answered is asked about once, by clicks only, and is recorded only after a new yes [check: meeting::tests::a_call_still_running_at_the_close_is_asked_about, e2e::a_call_still_running_is_asked_again]; "Keep going" joins the held part and the card returns after 10 minutes, and in a room each hour. By name: a noise filter that holds the microphone all day is not the app a Zoom meeting is bound to, also when nobody is speaking at the yes; a tab that had the microphone before the yes does not close the meeting by playing a video, and nothing before a real second call is deleted; a second call in the same browser while a tab plays music, during the hold and after "Keep going", is not recorded without a click; a lobby or tab that keeps the microphone brings the card by silence once somebody was heard, and closes by R-53 if nobody was; an app off the list hangs up; a listed app's call during a meeting bound to an app off the list closes that meeting, and is not recorded without a new yes; a silent browser tab with the microphone, beside a call in an app off the list, binds the meeting to none, also when the tab plays a video later; two listed calls with sound beside a third listed app in silence bind it to none;
  a meeting started before joining is bound on joining and goes on; a voice note during a call or in a room does not close it. [check: meeting::tests::closing_table, e2e::meeting_closes_by_itself, e2e::second_call_in_the_same_browser]
- AC-37 (R-53, 6.2, 6.5): with nobody heard the notice comes at 2 minutes and the meeting closes at 5, in a call and in a room, and it is kept, with R-42's offer. A phrase that passes 6.2's bar at 1:50, at 4:50, and one begun at 4:50 whose text comes at 5:40 each keep it open and take the notice away; after any of them only the other rows close it. Only dictated words (R-23) do not count. Bound at 4:50, the notice goes away, comes back at 6:50, and it closes at 9:50. A hang-up at 4:50 hides the notice and has its own 30 seconds; "Keep going" ends the rule. A recognizer of one side that fails at 1:00 and is back at 6:00 closes nothing, and silence counts from 6:00: with nobody heard after it the card comes at 16:00, in a room as well; while it is down the question comes 10 minutes after the failure, and one that fails for 2 seconds every 9 minutes brings it at 20. A call joined at 4:56 is not closed at 5:00. Nothing is opened after the close without a new yes. With no recognizer for the language the card says so and nothing starts. [check: meeting::tests::a_start_with_nobody, e2e::meeting_with_nobody_closes, e2e::meeting_recognizer_fails, e2e::no_recognizer_no_meeting]
- AC-8 (R-12, R-17): sleep, a lock, log out, another user's session and quit close it at once and nothing starts again by itself; an update waits; the Mac is kept awake only while a meeting is open. [check: meeting::tests::sleep_closes, e2e::update_waits_for_a_meeting, live::sleep_ends_a_meeting]
- AC-9 (R-16, 6.5): killed in the middle, no stream is left after 2 s; with its main loop blocked on purpose, none after 7 s; at the next launch the meeting is there but for its last 5 s at most, closed, and its steps run. With system sound's question left open, a meeting that closes leaves no stream when the start comes back later. [check: live::killed_while_recording, e2e::meeting_survives_a_crash, e2e::a_late_start_is_closed]
- AC-10 (R-10, R-11): the sensor names the app that takes and lets go of the microphone, on the list or not, leaves HyperMe out, opens no stream, and has no timer while no meeting is open, other than a few tries after a failed reading (R-11); it starts when somebody asks for it, and at rest adds at most 2 MB and no processor time; with its notices cut off, an end is still seen in 2 s; one sensor serves alerts and meetings. [check: live::call_is_noticed, live::call_sense_at_rest, call_sense::tests::*]
- AC-11 (R-5, R-6, R-20): the card shows the language and the reminder; Copy message gives each language's text; in a room only the microphone is opened. [check: e2e::meeting_card_and_message, e2e::room_meeting]
- AC-12 (R-18, R-19): with English spoken and Spanish chosen, and with Spanish spoken and English chosen, the question comes once after 30 s of speech, and "nobody has spoken" never comes while somebody speaks, ten minutes without a pause included; the question takes clicks only, and nothing changes without a yes, and a yes reads again from the start; Change language later redoes the text. [check: e2e::meeting_language_question]
- AC-13 (6.3): on at least 60 new clips the chosen bar warns in 9 of 10 wrong choices and falsely in at most 1 of 30 right ones. [record: docs/results/<date>-meetings-language-bar.md]
- AC-14 (R-22, R-23): a dictation in the middle of a meeting is pasted, the call's sound is not muted, and its words are neither in the *me* file nor in the text, while the other side goes on. [check: live::dictation_inside_a_meeting, e2e::dictated_words_stay_out]
- AC-15 (R-24, section 8): key-down, and key release to cleaned text, with and without a meeting open or being read, are within their budgets; idle and after-meeting memory and processor time are within theirs, and 20 minutes of recording within its. [check: live::meeting_budgets]
- AC-16 (R-25, R-26): from invented tracks, the reading is written down as a step and run again alone when it fails; with no language model the tracks wait and are read when it arrives. [check: e2e::meeting_is_read_after]
- AC-36 (R-9, R-30): a side that is refused or drops is said on the sign within 10 s, and a side that was allowed but silent is not still called lost once it sounds, and the gap is written down; a nearly full disk stops the meeting and keeps what there is. [check: e2e::meeting_side_lost, e2e::meeting_disk_full, live::lost_sound_comes_back]
- AC-17 (R-21, R-40 to R-43, section 5): after 30 simulated days the sound is gone and the rest is not; each file is small once the steps end and still opens; the size limit takes the oldest meeting's sound and no dictation; an empty meeting is offered for deletion; Stop and delete closes the streams before it asks, and it and Delete leave only the `meeting_gone` row, in the database file too. [check: e2e::meeting_kept_and_deleted, e2e::a_question_left_open_is_asked_again, meeting_store::tests::nothing_left]
- AC-18 (section 5): turns keep their ids after a second reading, a correction wins, a deletion cut short ends at the next launch and a late step writes nothing back, and `erase`, run twice or in the middle of a step, blanks a stretch in every reading, one made afterwards too, and in the database's journal. [check: meeting_store::tests::readings_and_fixes, meeting_store::tests::erase_reaches_every_reading]
- AC-19 (R-30, R-45, R-49, R-50): the page says when a side was missing, for how long, and when one gave no words or has no file, for each side, and nothing speaks of learning; Meetings lists, searches and opens them, one that is still being read too; the page matches its approved images, light and dark, empty and failed; under macOS 26 there is one line in Settings and nothing else. [check: e2e::meetings_section, pages::meetings]
- AC-20 (section 4): with a meeting read, no request leaves the app carrying sound, and its words are in no trace, log, crash file or report bundle. [check: e2e::meeting_sound_never_leaves, e2e::meeting_words_not_in_traces]
- AC-35 (R-1, 6.1): with the real streams, a tone in the call app and another in the microphone are each in their own file only, HyperMe's own sounds in neither. [check: live::each_side_in_its_own_file]

**What the live checks of AC-3, 6, 8, 9, 14, 15, 35 and 36 prove, and what they don't** (#1630). They run on GitHub's hosted Macs, with macOS's own streams, virtual sound devices and a tone for each side. They prove the streams, the events and the files. They do not prove:

- macOS's questions for the microphone and system sound, nor a refusal: those are seen with the owner. For these runs alone HyperMe is started in a bundle of its own, whose permissions are written into the hosted Mac's records beforehand (`scripts/rig-live-bundle.sh`, which refuses any other Mac). Without them, or with a question of macOS on the screen, the check is not measured.
- That both sides are kept to the end, when the hosted Mac itself loses the call's sound: it may stop giving it to every recording at once. When a second program recording beside HyperMe goes to exact zeros at the same instant and stays there, and had no break of all sound just before, AC-35, and AC-14 for the call's side, are not measured, never passed. After such a break HyperMe opens its own recording again: with that in its log and the call's sound back within 2 s, the two pass and say how often. Lost beside a break and not opened again, opened again while the second program still heard the call, away for longer, or lost by HyperMe alone: red. A break of all sound of up to 100 ms that ends no recording passes, in both files, when the second program told it at that moment and had the call's tone right before and after, and HyperMe's files have no more zeros there than was told and not yet filled in (a cut without zeros does not show how much is missing, only that it is under 50 ms; and in a cluster of breaks one such cut of HyperMe's own, within about half a second, can be taken for the machine's): it is the machine's own fault, seen by a witness, not a looser rule for HyperMe. The check says how many there were and how long; over 1 % of the call in them is not measured, and what the second program did not tell stays red. `live::lost_sound_comes_back` makes one such break, by holding the Mac's sound service for 0.2 s, on a hosted Mac only.
- Real words or Apple's recognizer, which does not run there. AC-14's words are `e2e::dictated_words_stay_out`'s; AC-15 is without Apple's share, without live text open and not while a meeting is being read.
- The absolute key-down of a user's Mac: AC-15 compares with and without a meeting in one run, by hand (`meeting_budgets` in `live.yml`).
- A real sleep: not automated yet (#1630), since a hosted Mac refuses to sleep. AC-8's live check is a real lock, last of all in the job, since nobody can unlock that Mac. `meeting::tests::sleep_closes` has the rule.
- HyperMe killed (AC-9): the live check looks, but no fault in the app can turn that half red on a Mac, since macOS closes a killed program's streams. It is shown red offline only; the half with the loop held can be on a Mac.
- The check of AC-15, `live::meeting_budgets`, was not seen red on a Mac: each of its limits is shown red offline only.

**Slice 2**

- AC-21 (R-5, R-20, R-25, R-27 to R-29): the three steps run in order and one that failed runs again alone; the card and the copied message say who will read the text, and name an outside service only when cleanup is Cloud; Cloud sends text to the chosen provider only; On this Mac to the local server only; Off to nobody until the press, which sends that meeting once to the service on the button; a later change of setting sends no older meeting. [check: e2e::meeting_text_goes_only_where_chosen] With several services each press sends to its own alone, and one that finds the text too long is said and not offered again (issue #1618). [check: e2e::notes_too_long_for_a_service, e2e::another_service_makes_the_notes, pages::meeting-two-services, pages::meeting-too-long]
- AC-38 (R-54, R-55, R-8): the page of a meeting is there while it is recorded, with its time and Stop, and never opens by itself; with the switch turned off before the end, or the setting off, nothing is sent when it closes and the page proposes Make notes; turned on for one meeting with the setting off, only that one's notes are made; a change of the setting after the yes moves nothing; with cleanup Off it cannot be turned on; the same after a crash and the next launch, and after a correction in the middle of a run that was pressed. [check: e2e::meeting_steps_by_themselves_or_not, pages::meeting_recording]
- AC-22 (R-31, R-32): the page shows summary, decisions, open items with whose, and text, in the meeting's language; each line opens its turn; a summary line with no source is not shown. [check: e2e::meeting_notes_page, pages::meeting_notes]
- AC-34 (R-51): a corrected turn shows and is quoted as corrected; the notes stay as they were until Make the notes again, which reads the corrected words. [check: e2e::correct_a_turn]
- AC-23 (R-33): with a stand-in that returns real, altered and invented quotes, only the real ones show, after one more try; a changed number or negation shows the raw words. [check: meeting_notes::tests::quotes, e2e::invented_quote_is_dropped, e2e::notes_say_that_the_second_request_failed]
- AC-24 (R-34, R-35): an unknown owner is shown as unknown, never as a guest of the event; words in the call that give orders to the model change nothing and call no tool. [check: e2e::meeting_owner_unknown, e2e::orders_inside_a_meeting]
- AC-25 (R-36 to R-38): my items wait apart and neither count, alert nor show on the morning card; Accept, Edit, Remove and ⌘Z do what they say; an accepted to-do shows no link and no origin in Home, the quick panel, the morning card, an alert or a ticket preview; notes made again bring back no removed item and double no accepted one that is the same by R-37, with new words around the same quote too, and one with another quote from the same turn does show; another's item becomes mine with one click. [check: e2e::meeting_todos_wait_apart]
- AC-26 (R-39): an item opens the ticket preview, and the stand-in tracker gets nothing before ↵. [check: e2e::ticket_from_a_meeting]
- AC-27 (section 7): the study is run by its plan after the owner's yes, and he chose the default from its table. [record: docs/results/<date>-meeting-notes-model.md] [needs a person: P5]

**Slice 3**

- AC-28 (R-46, R-47): 5 s of a call app with microphone and sound bring one card; a voice note does not; Esc, 20 s and "not for this app" do as written; it takes the place of the same event's alert and waits for any other card, 2 minutes at most. [check: meeting::tests::the_card_comes_once_for_a_call, meeting::tests::a_no_is_for_the_whole_call, meeting::tests::what_is_no_call_brings_no_card, meeting::tests::a_card_waits_for_its_place, e2e::transcribe_card_by_itself, e2e::transcribe_card_and_alerts]. Not written yet: live::transcribe_card_by_itself, with a real browser (#1605)
- AC-29 (R-18, R-48): the card proposes the language of the last meeting with the same guests; one event that fits is copied with its guests and stays after the calendar forgets it; two that fit are offered and none is taken; the user can change it; an event with a meeting opens it; a meeting with no event shows in Calendar at its time and opens, and the stand-in calendar receives nothing. [check: e2e::meeting_takes_its_event]

**Slice 4**

- AC-30 (R-8, R-54, 6.2): the live words show, in the window and on the page, within 2 s of being said, both sides, none after the hold begins, and none is stored as the text; the window never takes the focus; if a second recognizer is refused it says which side it shows. How 0.4 does it: 6.2b. [check: e2e::live_text_is_not_stored; and by hand, on a Mac with Apple's recognizer: `cargo run --release -p hyperme-platform --example live_text -- words`]. The first sees the real page and sign, with a made-up recognizer. The second sees Apple's words, in Spanish and in English, from files and with no window: opened 5 minutes late, it is green only if what each side opened the call with shows on that side. It has not run yet. **Neither proves** Apple's words in the real window, nor a real dictation while the recognizer catches up: both are steps for a person, not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). Not in 0.4 ([1614](https://github.com/AndresHG/HyperMe/issues/1614)): Hyper wears the headphones of spec 1276 while a meeting is open, and makes no rare move [check: e2e::hyper_wears_headphones]

**Before any real meeting**

- AC-31 (section 11): the copy for private tests refuses to start with no allowed provider; each of the four clients goes through the guard; with Anthropic allowed, a full meeting, a dictation and a command send nothing to stand-ins for Groq, OpenAI, Speechmatics, OpenRouter, Gemini, GitHub, Linear and Google, ↵ on a ticket preview among them; and every file it writes is in its own folder. [check: e2e::private_copy_reaches_one_provider]
- AC-32 (section 11): over 5 real meetings the owner accepts at least 8 of 10 of his proposed items with at most a small edit, and none is invented. Totals only. [record: docs/results/<date>-meetings-gate.md] [needs a person: P7]

**Slice 5**

- AC-33 (research, 4.5): with the other side played through speakers into the microphone, no line shows twice, and a real "yes, yes" from both sides stays; a headset change goes on in the same meeting with its gap noted. [check: live::speakers_no_double_lines, meeting_echo::tests::*] [needs a person: P1]

## 11. Tests with the owner's real meetings

He said yes on 24 December to using real meetings of his work to prove this, as long as no personal data and no reference to the project reach GitHub. Later that day it was narrowed: **none of his day job**, for the second reading of 7.2. These rules hold for every such test.
O-7 of [tasks.md](tasks.md) is the one exception: a call that is not of his work, with someone who agreed, in his own copy, and no session reads it.

1. **Where.** Only on his Mac, under `~/.hyperme-private/`. A test copy is started with its whole data folder there, database, sound, traces and crash files. His installed copy and the usual test folder are not used.
2. **Who reads.** The copy is started with an **allowed provider** of one, Anthropic. Today connections are opened in four places (`cleanup.rs`, `chat.rs`, `ws.rs`, `mcp.rs`). A task of slice 2 puts one guard, `may_connect(provider)`, in front of all of them. It refuses every other provider, speech ones included, before a connection is opened, and the copy does not start without that value. In the same copy every connector (GitHub, Linear, Google and any other) is off, so a ticket preview has nowhere to send. So the
   default cleanup, Groq, cannot get the text: it is refused by code, not avoided by care. For these runs cleanup is Off, or a Claude model with his key. His dictations during such a call are refused too.
3. **Proof first.** AC-31 runs before the first real meeting, on that same build.
4. **Sessions.** Only Claude sessions read the results, from that folder, and only when the coordinator started them for it. No other maker's tool, no web tool, no subagent of another provider.
5. **The others have agreed.** Everyone on the call has said yes to being transcribed for a test. Without that the meeting is not used, also when it was recorded before.
6. **What comes out.** One script prints totals: meetings, minutes, items proposed, accepted, edited, removed, invented. Nothing else is copied. No date, title, length of one meeting, name or quote goes into the repository, an issue, a commit, a branch or a log.
7. **Afterwards** he says when the folder is deleted; until then R-40's 30 days hold for its sound.

**The gate of 0.4.** Over 5 real meetings, he accepts at least 8 of every 10 of his own proposed items with no more than a small edit, and none is invented. **What it cannot say:** those runs use a Claude model, so they say nothing about Groq's model on real meetings. If the study makes Groq's model
the default, its proof is the invented set only, and the release notes and the owner's card say so.

## 12. Slices

Each stayed behind a switch that was off until 0.4 was complete; since 26 December 2026 Meetings is on for everybody with macOS 26 or later. **No slice that records is given to anyone, the owner included, without the yes, the stop, the notice and the delete.**

| # | What | Criteria | Needs |
| --- | --- | --- | --- |
| 0 | **Measure.** T-2 to T-8 and T-10 to T-12, throwaway tool, numbers in `docs/results/`. Decides app or helper, the call rules of R-14, the file format and the hour's budget. Plan in [tasks.md](tasks.md) | AC-1 | His turn at the Mac for prompts and headsets |
| 1a | **Knowing a call is on:** `CallSense`, the small call app, the witness. Serves 1291 too, and lands with no switch | AC-10 | 0.2 and 0.10 of slice 0, and his Meet call (O-3) |
| 1b | **Keeping and reading:** the store, the files taken out of history, Apple's reader, all on invented tracks. Nothing opens a stream yet | AC-16, AC-18, AC-20 | 0 |
| 1c | **Recording:** the yes, the streams, the hold, every way to stop, who hears speech (6.2), the sign, dictation beside it. The switch only opened in tests | AC-2 to AC-9, AC-14, AC-15, AC-35, AC-36 | 1a, 1b |
| 1d | **By hand, whole:** the page, the language, the message, delete. The first one anybody can use | AC-11 to AC-13, AC-17, AC-19, and AC-38 up to the switch | 1c |
| 2 | **Notes, to-dos and tickets** | AC-21 to AC-27, AC-31, AC-32, AC-34, AC-38 | 1d; the study for the default |
| 3 | **"Transcribe?" by itself**, the event and who was invited | AC-28, AC-29 | 1d; 1291's alerts for R-47 |
| 4 | **Live text** in the window and on the page. Hyper's headphones (spec 1276, D-4) left 0.4 ([1614](https://github.com/AndresHG/HyperMe/issues/1614)) | AC-30 | 1d |
| 5 | **Hard conditions:** laptop speakers with no line twice, and headset changes | AC-33 | 1d; T-4 and T-7 |

Slices 1b, 1c and 3 touch sound that dictation uses, or keys: two critics each. Then the gate of section 11.

### 12.1 The order to the first real call

**Set on 24 December 2026.** The owner asked for a solid base that works before the rare cases; the coordinator agreed this order. The aim is one real Google Meet call in Chrome, from "Transcribe?" to his to-dos. The table above still says what each part is and which criteria prove it; this one says what comes first.

| Step | What | Taken from | Needs first | What he has at the end |
| --- | --- | --- | --- | --- |
| 1 | **Notice the call** on macOS. Only the card that comes by itself is limited to Chrome and Brave, his browser (26 December 2026); the call list stays whole, since another listed app that starts a call must still close this meeting (R-12). HyperMe sees the browser and not Meet, so any page in it that uses the microphone and plays sound brings the card | 1a | 0.10 and O-3: what Meet does with the microphone at a mute. If a mute looks like a hang-up, that goes to the owner before step 4 (R-14) | HyperMe knows that a call began and ended |
| 2 | **The sound file and the reading**: dictation's file writer and its repair, shared; Apple's recognizer after the call; the fakes for the tests. The reader takes sound in pieces and gives timed text, a file being one source, so that live text can use it as it is | 1b | The store (1b-2) | A recording becomes text, on the Mac |
| 3 | **The card and the red sign**, on fake sound: "Transcribe?" by itself, with the language and the reminder; Stop; Stop and delete; "Call ended" | 1c, 1d, and R-46 without the calendar from 3 | The rules (1c-1, 1c-1b), told that nothing listens during the call | It asks, and it always shows when it records |
| 4 | **The recording**: both sides to disk as they arrive; closed on hang-up, sleep, quit or crash, and by its own 5-second deadline (R-16); the disk's limits (R-9); the Mac kept awake and an update that waits (R-17); a side that is lost is opened again, the sign says so and the gap is written down (6.5, R-30, AC-36), "I can't hear the others yet" among them; dictation beside it. The capture hands on each side's sound once dictation is silenced and the hold applied, and the file is its first receiver | 1c | 0.8 (app or helper) and O-2 | No lost recording, and none without a yes |
| 5 | **The meeting's page**, from the moment recording starts (R-54): the state, the time and Stop; then the list, the text, the state of each step, try again, **Change language**, delete | 1d | 2, 4 | He reads his call |
| 6 | **The notes and his to-dos**: who may read the text; the card and Copy message name the outside service once cleanup can be Cloud (R-5, R-20); the setting "Make the notes when a meeting ends" and the switch for one meeting (R-55); the notes on the page; accept, edit, remove | 2 | 2-1 to 2-3 and 2-5, and the study with the default he chose. Without it, the first call runs with cleanup Off and Make notes | The whole path. **The first real call** |
| 7 | **Live text** when he clicks the sign, and on the meeting's page | 4 | 6 | First after that call, and still in 0.4: he asked for it |

**What never waits:** no recording without a yes (R-1), the sound never leaves the Mac, the red sign or the red icon for as long as a stream is open (R-7), and a recording closed properly on hang-up, sleep or a crash (R-12, R-16).

**What leaves 0.4** (26 December 2026; the owner asked for live text and took out tickets from an item, to design what comes after a meeting as one experience): tickets from an item (R-39), Hyper's headphones ([1614](https://github.com/AndresHG/HyperMe/issues/1614)), the calendar event and its guests ([1607](https://github.com/AndresHG/HyperMe/issues/1607)), rooms ([1608](https://github.com/AndresHG/HyperMe/issues/1608)), correcting the words ([1609](https://github.com/AndresHG/HyperMe/issues/1609)), cleaning the text ([1610](https://github.com/AndresHG/HyperMe/issues/1610)), repeated lines from the speakers ([1611](https://github.com/AndresHG/HyperMe/issues/1611)), the question about the language ([1612](https://github.com/AndresHG/HyperMe/issues/1612)) and search ([1613](https://github.com/AndresHG/HyperMe/issues/1613)). Their rules and criteria above stay as they are, for when each is built.

**After the first call, still in 0.4 unless he says otherwise:** the card by itself for other apps, the private copy, small files and the size limit of R-41, and what slice 5 adds to a headset change (opening the side again is in step 4). **The deletion after 30 days (R-40) blocks the release of 0.4** and must be in before his first recording is 30 days old ([1356](https://github.com/AndresHG/HyperMe/issues/1356)). **The start with nobody (R-53) blocks the release too** ([1384](https://github.com/AndresHG/HyperMe/issues/1384)); his first test calls go without it.

**What the first version does without a recognizer during the call.** It only records, and reads afterwards (R-25). So until step 7:

- Nobody hears whether someone speaks. The two silence rows of R-12, the start with nobody (R-53) and the question about the language (R-19) do not run. The language is the one on the card, and the page can change it.
- This is not a recognizer that failed, and the rules are told so when they are made (`Hearing::Nothing`; `Words` is a recognizer, and `Voices` something that only tells whether somebody speaks, below): a meeting bound to a call is asked about at 2 hours and not every 10 minutes. One bound to none, or whose sensor cannot read, still asks every 10 minutes. A room, which is never bound, is asked at 2 hours only, as in R-15; without a recognizer its silence asks nothing, so rooms wait for the recognizer.
- What that can cost: a call left open with nobody in it is recorded until he presses Stop, until the 2-hour question, or until Meet lets go of the microphone. The red sign shows it all that time. He wanted the notice at 2 minutes and the close at 5 (R-53), so he was asked if the first calls may go without them. **His answer, 24 December 2026: yes, the first test calls; he stops the recording himself. The rule comes back as a piece of its own before 0.4 is released.** (This was OPEN 4.)
- **The rule can come back before the recognizer does** (`Hearing::Voices`), with a detector that hears voices and no words. Then only R-53 runs. The first voice, on either side, ends the detector's part for the whole meeting, so that a soft voice missed later, or a detector that fails later, asks nothing and closes nothing. One that fails before anybody was heard ends R-53, and "Still in the meeting?" comes 10 minutes later and every 10 while it is down; once it is back, 20 minutes after the yes or the last "Keep going". Which detector is a choice still to be made with evidence: a plain level took music for speech in 40 of 40 clips (T-12). OPEN 3 is settled before it is turned on.
- The first call is a short one, with headphones that are connected before it starts. It is an ordinary use of his own app, as O-7: not of his work, with somebody who has agreed, and no session reads it. A test that a session reads waits for the private copy (AC-31).

The architect read this order on 24 December 2026 and asked for nine changes, all of them made here. The page and the steps he asked for after reading it (R-54, R-55) had a pass of their own the same day: nine points, all of them answered in the text.

## 13. Decisions

**By the owner, 24 December 2026, by button**, from the twelve questions of the research, section 8.

| # | His answer | Where |
| --- | --- | --- |
| 1 | The sound is kept **30 days** (7 were proposed) and never leaves the Mac | R-40, section 4 |
| 2 | Calls first. In a room, by hand and without who spoke | R-6 |
| 3 | HyperMe proposes the language, checks it, and asks before changing it | R-18, R-19 |
| 4 | With cleanup off, a "Make notes" button that names the service | R-28 |
| 5 | His own to-dos in his list, in a group apart until accepted or removed; other people's stay in the notes; any can become a ticket behind its preview | R-36 to R-39 |
| 6 | Dictating during a call works, he keeps hearing it, and those words stay out | R-22, R-23 |
| 7 | Only a small red sign with the time; the live text on a click | R-7, R-8 |
| 8 | A reminder on the card and "Copy message" | R-20 |
| 9 | Summary, decisions, open items with whose, full text under them. And he asked that this connect with the knowledge base | R-31, R-32, section 5 |
| 10 | It stops by itself at hang-up, with 30 seconds to say go on | R-12, R-13 |
| 11 | A section of its own | R-49 |
| 12 | Real meetings of his work may prove it, with no personal data and no reference to the project on GitHub | Section 11 |

**Four more, by the owner, 24 December 2026, by button**, asked by the coordinator and relayed to this thread.

| # | Question | His answer | Where |
| --- | --- | --- | --- |
| Q-1 | The card waits until the call app has played sound for 5 seconds, so a voice note brings none. The first seconds of the call are lost | "Tras 5 s de sonido" | R-46 |
| Q-2 | The text of a meeting, other people's words included, may go to his own cleanup and notes services, only with cleanup in the cloud or after Make notes | "Sí" | Section 4 |
| Q-3 | When HyperMe cannot see that the call ended, it goes on and asks "Still in the meeting?": after 10 minutes of silence, 15 with only the user speaking, 2 hours, and every 10 minutes when it sees no call. With no answer it stops in 30 seconds. Until one of those, it can go on recording after such a call | "Sigue y pregunta". Changed by him the same day for a start where nobody is heard | R-12, R-53 |
| Q-4 | An accepted to-do links to its meeting, before contexts exist | "No, esperar a los contextos". His decision of 27 November stands | R-37, section 5 |

**After he read the order of 12.1, 24 December 2026** ("me parece bien"), dictated by him and relayed by the coordinator.

| What he asked for | Where |
| --- | --- |
| A view of the meeting where he can act, "una vista parecida a la que tiene Wispr Flow". He may send screenshots; the design pass of the page waits for them or starts from Wispr Flow's public pages | R-54, step 5 |
| Two things done after a meeting, the notes and later the knowledge base, each by button or by itself: "que se pueda elegir si queremos que se haga por defecto o no. Y que sea algo que te proponga hacer" | R-55; the second in 0.6 |
| The page already open during the meeting, with a small configuration for that one: "por defecto esté activo, pero que le pueda decir: en esta no lo hagas", until it ends | R-54, R-55 |
| The live text also on that page | R-54, step 7 |
| Whether a call with no event should make one: he is not sure. **Default, for his veto:** it shows in HyperMe's own Calendar, and nothing is written to Google | R-48, R-49 |

**Defaults taken here, his to overrule:** a second call closes the first meeting; locking the Mac closes it too, since nobody can see the red sign; an app that lets go of the microphone when you mute asks each time, unless slice 0 finds a way to tell; 5 GB for meetings' sound; browsers count as call apps; to-dos wait during a room meeting too; Stop and delete has no Undo; one language for a meeting; a removed item never comes back.

**Chosen here:** a system-sound tap and not a screen recording; the live text is not stored; text read again after the call; the tables beside the to-dos (a file of its own would make accepting an item two writes that can disagree); in the app unless slice 0 says otherwise.

**The stored form** was settled with the knowledge base thread on 24 December. Its eight changes are all in section 5: the current reading; a place for corrections; each summary sentence apart, with its quote; people who were not invited; the time zone; the order of a deletion; what `erase` reaches; and the sound asked about, not deleted by itself.

**Two more that day, by button and in his own words**, relayed by the coordinator: until the others are heard, the sign says "Aún no oigo a los demás" (6.5); and the paid comparison of section 7 goes ahead, up to USD 10, with the five models named there (7.1). He asked for real meetings beside the invented ones (7.2).

**Also by the owner that day,** relayed by the coordinator: the memory's page of a deleted meeting stays whole (section 5); the press of Make notes is his yes for that one meeting, so the button names the service (R-28).

**Design review, 24 December 2026.** Two general agents in clean contexts read the gates' files and followed them, since this session does not offer the gates by name. The architect said CHANGE FIRST (17 points) and the critic FIX FIRST (12 points and 5 follow-ups). All were accepted.

| What they found | Where it is answered |
| --- | --- |
| A second call in the same browser, a lobby that keeps the microphone, and an app off the list were recorded with no yes or no end | R-12 to R-15: a meeting is bound to its app, a late return needs a click, and the silence rows |
| Joining after Start, or a voice note, closed a good meeting | R-12, binding and the 5 seconds |
| A crash inside the 30 seconds kept, and could send, the talk after the call | R-13: held files, deleted at launch |
| A hang left the streams open | R-16: a deadline that capture itself keeps |
| The stop trusted a notice nobody has seen arrive | R-11: read again every 2 seconds while a meeting is open |
| The yes was used up, yet a lost side was opened again | R-1: `start(Consent) -> Session` |
| The keys of "Call ended" were not said; a locked Mac was in no row; Stop and delete asked before it stopped | R-52, R-12, R-21 |
| Deleted words stayed in the database file; "removed never returns" had no key | R-42, R-37 |
| "The one place that makes requests" does not exist, and a ticket could leave the private copy | Section 11 |
| Slice 1 was too big and needed later slices; reuse was described as easier than it is | Sections 12 and 14 |
| Second round: a second call after "Keep going", which app wins at the yes, when the hold starts, what another call may delete, music taken for speech, `erase` in the middle of a step, criteria in the wrong slice | R-12 to R-15, 6.2, section 5, section 12 |
| Nobody was said to hear speech; the headphones of spec 1276 were forgotten | 6.2, slice 4 |
| A to-do's link to its meeting differs from a decision of 27 November | Q-4: put to the owner, who kept his decision |

## 14. Prior art and reuse

| Need | What exists here | What is done |
| --- | --- | --- |
| Microphone | `microphone/mod.rs` picks the device and recovers; `replay.rs` | The choice of device is shared as it is. The recovery sends dictation's own events, so sharing it means changing the live dictation path: a pull request of its own, two reviews. A meeting has a stream of its own: dictation's pauses between uses. In tests, both sides come from the fake streams (`fake_capture.rs`), not from `replay.rs` |
| Sleep, wake, lock | `presence.rs` | Used as it is. Log out and another user's session are not heard there today: new work |
| Knowing a call is on | Nothing. Spec 1291 plans `CallSense` | One piece for both (6.1) |
| Sound files, repair, age and size limits | `history.rs` | They are private to the dictations' store. The writer, the repair and the limits are taken out into a piece of their own, with the rate and the numbers as parameters, and history uses it from then on: a change to dictation's code, with two reviews |
| Cards, keys, "typing now" | The pill's cards, `card_keys` | As they are |
| Who is invited | `events`, `event_people` | Copied into the meeting, since the calendar's cache keeps a few days only |
| Models per job | `Task` in the provider layer | One more, *Meeting notes*. A job with no model of its own takes the default model today, not cleanup's, so this needs one new rule |
| Outside text as data | `sync::Fence` | As it is |
| Tickets | The GitHub and Linear preview | As it is |
| Accept and remove | Nothing: a to-do is open, done or dropped | Items wait in their own table |

**Outside** (sources, licences and dates in the research, 3.2 and 4): Apple's recognizer over any model of our own, since it is measured here and adds nothing to the app; OpenOats (MIT) for its call detector and Meetily (MIT) for the tap are read before writing ours, and anything borrowed goes in
`NOTICE.md`. `cidre` was set aside: one main author, and `objc2-core-audio` is already in the tree. FluidAudio and voice separation are out of this version.

## 15. Not in this version

**Asked for by the owner on 24 December, for later:** sending the notes to the people who were in the call by Gmail, which starts as a draft, since email is draft-only ([1369](https://github.com/AndresHG/HyperMe/issues/1369)); and the people named in a summary leading to their page in the knowledge base, in 0.6 ([1370](https://github.com/AndresHG/HyperMe/issues/1370)).

Telling voices apart in a room or a group; the user's own notes beside the call; templates for notes; starting by itself; sending the message for the user; voice prints; two languages mixed by one person; Windows and Linux; learning (0.6); a summary by the user's own agent, which is
[spec 507](../507-deep-runs-trial/spec.md)'s and can read a meeting's text once slice 1 exists.

## 16. It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| **It recorded a private talk after the call** | R-12 to R-16; the witness from outside the app; what comes after a hang-up is held apart and deleted |
| **An ↵ meant for a chat said yes** | R-3, and the red sign at once |
| **It stopped in the middle because he muted himself** | R-14: measured in Google Meet in Chrome first, the only app that is tried (R-10); in any other it always asks; one click goes on |
| **The browser kept the microphone after the call** | The silence and long-meeting rows of R-12, and the red sign. Not perfect, and Q-3 says so |
| **It heard only his side and nobody noticed** | R-30 and "I can't hear the others yet" |
| **The others found out later** | R-20 and R-21. The app cannot do more, and says so |
| **An English call became almost readable Spanish** | R-19, and a bar tuned for that case |
| **A task was invented, and he stopped reading the notes** | The quote check, "unknown", and the study's limit of 2% |
| **His list filled with things nobody promised** | They wait apart, and only his own |
| **Dictation got slower on call days** | R-24, measured every night |
| **On laptop speakers every line came twice** | Slice 5. Until it is in, the page says that headphones give a better text |
| **A colleague's words reached a service nobody chose** | R-27 to R-29, section 4, and for the tests section 11 |
| **0.6 needed what 0.4 had thrown away** | Section 5 |
