# Changelog

All notable changes to HyperMe are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/) once there is a release.

## [Unreleased]

### Added

- "Hyper, remember that …" keeps a fact about a person, a company or a project in files on your Mac, in
  the folder `HyperMe` of your home folder. Something to do becomes a to-do, and one key on the card
  makes it the other.
- Knowledge, a page of Home: what Hyper knows, with Undo, Wrong and Forget. Forget shows first all that
  goes and what stays, then erases it from HyperMe's files on your Mac.
- Learning from Chat, off until you turn it on in Settings → Knowledge: what your questions say about
  people, companies and projects that Hyper knows goes to the provider you chose for it.
- "Let Hyper work things out", a switch in Settings → Voice commands, off by default. You can turn it on, but
  it does nothing until a model passes HyperMe's test, and none has been marked yet; the switch says so. With
  one, a request that no command fits goes to Hyper, who looks in your calendar, mail and to-dos, answers, and
  can prepare one to-do, event or reply, each only if you confirm it on its card. "Paste as text" on Hyper's
  card pastes your own words instead (#922).

### Changed

- When you dictate, Hyper's visor grows into the black pill and his eyes become two of its bars; when you
  finish they turn back into him. The bars rise with your voice and fall softly. With Reduce motion it is
  a plain fade (#1435).
- Chat about your day also gets the names of the people invited to your meetings, never their email
  addresses. Settings → Privacy says so (#922).
- On a mail draft, a long address, name or subject wraps and is read whole (#922).
- On macOS 27.3 and later, the walkthrough's permissions step, Setup check and the missing-permission
  card call the permission to paste by its new name, System & App Protection Override, and the first two
  say how to give it. HyperMe has not been tested on macOS 27.3 yet (#1550).

### Fixed

- What you delete from History now leaves all of HyperMe's files, usually about a second later; until
  now its words could still be read in a file beside History's own. This covers a dictation, a command
  or a chat you delete, what goes by age, by size or because you turned History off, and Reset stats.
  What you deleted before goes too, shortly after the first start. While that file is in use HyperMe
  tries again, and in rare cases a copy stays until its space is used again (#1438).
- A very short tap of the dictation key is cancelled as a tap also when the Mac stalls just as you let
  go. It could count as a dictation and be sent and pasted.
- A double tap starts hands-free also when the Mac stalls between the two presses. The second one could
  count as a new dictation, which ended as you let go.
- A reply's draft is no longer addressed to an address that holds a character nobody can see, and a
  card's title shows the sender's name without such characters.
- "Hyper, remind me of the budget at 5" puts off the to-do you already have, such as "Review the budget".
  It could add a second one and leave the first where it was. When it is not clear which one you mean,
  Hyper asks or adds a new one (#1291).
- The "Transcribe?" card of a call keeps its 20 seconds. A card that came up on its own meanwhile, such
  as the morning card, took its place, and HyperMe did not ask again in that call. Now it waits, and
  comes after (#1293).
- An Enter meant for the app you are typing in no longer answers a card that has just come up. In a
  card's first half second Enter, or the number of one of its choices, goes to that app, and you then
  answer the card with a click. A card that your own key draws again takes its keys at once. Without Input Monitoring, cards take clicks only.
- An event said with "9 p. m." is in the evening, and its card shows the year when it is not this one (#922).
- The card of Chat's answer goes on naming its keys while the answer is written and once it is there. The
  keys worked before too; only their names went away.

## [0.4.0] - 2026-12-31

HyperMe can turn a call into text and notes, with your yes, and the sound never leaves your Mac. It
also reminds you by voice, and can hand a reply's draft to your own Claude Code.

### Added

- Esc after you release the key can be undone: for 3 seconds the pill says "Cancelled · Undo", and a
  click brings the dictation back. If you don't click, it stays in History as cancelled, and Retry
  there gives you the words (#1486).
- Meetings: HyperMe can turn a call into text and notes. When a call starts in Chrome or Brave it
  asks "Transcribe?"; for any other call, press **Start meeting** in the menu. Nothing is recorded
  without your yes, and a red sign shows while it records. It stops 30 seconds after the call ends,
  unless you press Keep going, and when the Mac sleeps or locks. What is said after the call ends is
  then deleted, and up to the last 2 seconds before its end can be missing too. The sound becomes text
  on your Mac, never leaves it, and is deleted after 30 days, or sooner if you choose so in Settings → Meetings;
  sound that could not be read stays until you delete the meeting.
  Text and notes stay until you delete the meeting. The text goes to a service only if you press
  **Make notes** for it, on the meeting's page: your cleanup provider, or another one that you
  already use in HyperMe. Or choose Cloud in Settings to have your cleanup provider make the notes
  after each call. The Meetings page has the text, a summary, decisions and open items; yours also
  wait under your to-dos until you accept them. Needs macOS 26, your permission for the microphone
  and the Mac's sound, and Apple's speech model for the call's language, Spanish or English (#1293).
- Live text of a call: while HyperMe records, **Show live text** on the meeting's page shows what you
  and the others say, from the start of the recording; open the red sign to see the last words. It is made
  on your Mac only while you look, and is not kept: the text after the call is read again from the
  sound (#1293).
- Deep tasks, off by default: on a reply's card, **Deep task** gives the mail to your own Claude Code,
  on the account it is signed in with; it looks things up and writes a new draft. To turn it on, open
  Settings → Deep tasks, press **Check it**, add a folder and use the switch. The check tries your
  Claude Code on an invented project, to see that it only reads; HyperMe itself answers it, on your
  Mac, in place of the real model. HyperMe checks again by itself at the first deep task after Claude
  Code was updated or HyperMe was opened. In a deep task HyperMe allows Claude Code to read the folder
  you choose on its card and the web, and refuses files named like secrets, changes to files, commands,
  and tools whose name says that they send or change something. The draft is saved only when you press
  Enter. The tool servers you added to Claude Code for all projects start
  with it; the folder's own start only after your yes, asked again if their settings change. HyperMe
  can't see what any of them really do. A tool HyperMe doesn't know runs only if it says it only reads
  and you allow it. Up to the last three messages of the thread, your name, your words and what it
  reads go to Anthropic; web searches, the addresses it opens and what it asks a tool server can leave
  your Mac too. Claude Code also keeps the conversation on your Mac. Before it starts, its card says
  whether Claude Code reports a plan or a key; if it then reports the other kind, HyperMe stops it
  before it gets the mail. HyperMe can't tell one plan, or one key, from another (#507).
- "Hyper, remind me to call Ana on Thursday" adds a to-do that comes back then, and "remind me of the
  budget in half an hour" does the same with one you have, in English or Spanish; that one can go wrong,
  see Known limits. If two fit, Hyper asks which. After an alert, "remind me of it tomorrow" is enough
  (#1291).
- Settings → General → Alerts: how long before its time a to-do alerts, or not at all; whether
  meetings alert as in Google Calendar and 2 minutes before, only 2 minutes before, or not at all; and
  the hour meant by a day with no hour. A reminder you asked for always comes (#1291).
- **Pause alerts for 1 hour**, in Hyper's menu. What comes meanwhile shows when the hour ends, or when
  you press **Resume alerts** (#1291).

### Changed

- While you dictate, Hyper is now a black pill in its own place: a red dot, and white bars that follow
  your voice. Hands-free it is a little wider, with ✕ to cancel and ✓ to finish; beside a card or the
  quick panel it is narrower. With Hyper hidden, the pill at the bottom of the screen is as before
  (#1364).
- A to-do with a time now alerts twice: ten minutes before, as until now, and again at its time if you
  did not answer the first alert. A to-do you set with less than ten minutes left alerts at its time; it
  used to say nothing. If the Mac was asleep or HyperMe was closed at that time, the alert comes when it
  is back. An alert stays for a minute, and if you are away it waits and its minute starts when you come
  back; then only the mark on Hyper stays. During a call, or while HyperMe records a meeting, these alerts wait
  until it ends, for an hour at most. A to-do you finish, drop or move takes its alert with it
  (#1291).
- **Later** on an alert now asks when: in 30 minutes, 1 hour or 3 hours, tomorrow, Monday, or a day and
  time you pick. **Remind me later** offers the same for a to-do in Today, where it takes the place of
  Tomorrow, and in the quick panel (#1291).
- The card that says what Hyper did, with Undo, stays for 10 seconds, and longer while the pointer is on
  it (#1361).
- If the Mac was asleep when a meeting was about to start, its alert now comes when the Mac wakes,
  until the meeting ends, and says when it started. It used to be lost once the meeting had begun
  (#1291).
- The calendar is easier to read: each event is solid, in one of two colours by account, with white
  text; titles wrap where there is room, today's past events are pale, and in a wide window the hours
  start higher up. Events of earlier days keep their colour (#1363).
- In the calendar's Week view, an all-day event of several days is one bar across its days, not a block
  repeated in each (#1378).
- An account's page in Settings → Connectors is in groups: Account, Permissions, Calendar or Tickets,
  and Tools (#1362).
- Green, red and orange status text in Settings has more contrast, so it is easier to read (#1362).
- Hyper stops moving while the Mac sleeps, is locked or has its display off (#1276).
- In History's details, Space plays the recording when the player has the focus; ⌥Space is now
  only for the quick panel (#1493).

### Fixed

- Settings > Privacy now says that your commands are kept, with what HyperMe understood, and that
  AssemblyAI, if you use it for speech, gets words from your dictionary. Both were already so (#231,
  #1043).
- Some words that HyperMe removes from its files are now overwritten; they could still be read
  there. These are a dictionary word you remove, a to-do you take back with Undo, the old title of
  one you rename, and the copies of your calendar and mail that HyperMe replaces or that go when you
  disconnect an account. For dictations, chats and commands, see Known limits. What was removed
  before goes too, usually about a minute after the first start. Some words stay: a to-do you finish
  or drop keeps its words in the file; a word HyperMe learned by itself and you removed, or a
  suggestion you dismissed, stays in the list of words not to learn again; and in rare cases a copy
  stays until its space is used again (#1429, #1438, #1442).
- With a proxy set in the environment (`HTTP_PROXY`), text for a model or a connector on this Mac went
  to the proxy first. It now goes straight to the server on this Mac; signing in to such a connector
  still uses the proxy (#1407, #1452).
- A server that is slow to answer no longer holds back your alerts and the morning card. After five
  minutes HyperMe gives up on that update and goes on (#1291).
- A connected account said "Works" in green when one of its tools, set to Off or Ask before, had
  stopped its mail, calendar or issues. It now says so in orange, such as "Mail is not updating", with
  the reason beside that tool (#1362).
- With History open and empty, a new dictation shows at once (#1347).
- A search typed in History while the list was still loading could leave it blank; it is now always
  done (#1455).
- ⌥Space opens and closes the quick panel without typing a space, or replacing the text you had
  selected, in the app you are working in; it now opens the panel from a password field too (#1493).
- Copy on the card of an edited text keeps that text on the clipboard, even while another voice edit
  is starting (#1565).
- A voice command sends the text you have selected only when your words refer to it, such as "this",
  "this paragraph" or "lo seleccionado". If they might mean it, it stays on your Mac and the card
  says so. A ticket's or an event's preview and "Didn't understand" then offer "Include the selected
  text" (⇧↵), which runs the command again with it. An edit still sends it, and so do words over a
  selection that Hyper takes as an edit because no command fits (#1567).
- While HyperMe pastes a dictation, your iPhone and your other Macs are no longer offered it. What
  you copy still reaches them, also when HyperMe copies the words instead of pasting them (#1467).
- A password you copied is no longer offered to your iPhone and your other Macs after a dictation, if
  the app you copied it from marks it as private. Some password managers mark all you copy (#1473).

### Known limits

- In a call, "Transcribe?" may not come by itself, and HyperMe does not say so. If the card isn't there,
  press **Start meeting** in the menu (#1293).
- If you press **Start meeting** and HyperMe sees no call, it asks "Still in the meeting?" every 10
  minutes. With no answer in 30 seconds it stops, and what was said after the question is deleted.
- After a meeting, HyperMe keeps up to about 10 MB more memory than before it, until you restart it. In
  our test, three meetings in a row added less than 1 MB after the first one. We are looking for the
  cause (#1677).
- "Remind me of the budget in half an hour" can add a second to-do when you already have that one,
  instead of putting the reminder on it. The reminder is on the
  new one, so keep that one (#1291).
- On a very busy Mac, the row you are looking at in History can jump once while you scroll up fast.
  Nothing is lost (#1603).
- Our automatic tests do not cover live text in a real call, nor a meeting on a Mac that really goes to
  sleep (#1293).
- With History off, a dictation cancelled while a card or the quick panel is open cannot be undone
  (#1616).
- Words of a deleted dictation, chat or command can stay for a while in a file on your Mac, also when
  HyperMe deletes it because its days are over.
- If the Mac stalls just as you let go, a very short tap can count as a dictation.
- A deep task checks each web search and address for keys and refuses the ones it recognises, but it can
  miss some, so a key it comes across could still leave in an address or a search. It also looks there
  for text copied from what the task has read, and can miss some of that too.
- If you go back to 0.3.5 after opening 0.4.0, your to-dos don't show there. They are not lost: they
  are back when you open 0.4.0 again.
- If you end a meeting in the same instant the call ends, a moment said after the hang-up can stay in
  it; about 2 seconds at most (#1293).
- In a meeting, the others' sound can be lost for a while without HyperMe saying so: the red sign stays,
  and the finished meeting looks whole. We have only seen this on our test machines so far (#1630).
- HyperMe does not notice that nobody is speaking: a call left open and empty is recorded until you
  press Stop, or until it asks "Still in the meeting?", after two hours at most (#1293).
- HyperMe does not download Apple's speech model. If your Mac lacks the one for the call's language,
  the sound is kept but not turned into text (#1293). Sound that never became text is not deleted by
  age: it stays until you delete the meeting.
- Without headphones, what the others say may also appear as said by you (#1611).
- Notes of a long call do not fit in Groq's free plan, of 8,000 tokens a minute. Count on them for
  calls of up to about 10 minutes. From there to about 50 it depends on how much is said, and on
  whether Groq also counts the room kept for the answer, which it does not publish. A longer call
  does not fit. HyperMe then says so and keeps the text. If you have set up another service, for
  voice commands or as the language model, for example, you can make the notes with that one; with
  only Groq's free plan, there are no notes of a call that long yet (#1619). On that plan the notes
  of a short call may also lack a line, when Groq refuses the request that corrects its quote. The
  page says so, and you can make them again.

## [0.3.5] - 2026-12-25

The quick panel is a native Mac panel: it moves with Hyper, changes size and keeps it. A busy app now
has 2 seconds to take a dictation, and History no longer jumps when you scroll up fast.

### Changed

- The quick panel (a click on Hyper, or ⌥Space) is a native Mac panel. It stays open and moves with
  Hyper when you drag it, and changes size from its corner. Today and Waiting are now one tab, To do,
  so there are three: To do (⌘1), Chat (⌘2) and Dictations (⌘3). To do shows at most ten rows; the
  rest are in Home. Hyper stays where you left it. For this version only, the old panel is still
  there: quit HyperMe, then run `open --env HYPERME_NATIVE_PANEL=0 -a HyperMe`. It lasts until you
  quit HyperMe and open it as usual (#1049).
- After a dictation, what you had copied before comes back after 2 seconds; it was half a second.
  Until then, ⌘V pastes the dictation again. Something you copy yourself in those seconds stays
  (#1390).
- HyperMe now says it needs macOS 14.2 or later. It said macOS 13, but the program already used
  parts of macOS that older systems don't have, so there it should not have opened (#1477).

### Fixed

- A dictation could be missing from an app that was busy when it was pasted: the app read the
  clipboard after your earlier copy was already back. An app that stays busy for more than 2 seconds
  can still miss it; with history on, the words are in History (#1390, #1412).
- When the network got stuck during a dictation, letting go of the key or pressing Esc could do
  nothing until it came back, and after a long wait part of what you had said could be missing
  without a warning. Now the microphone stops at once. If the network is back within about ten
  seconds, what you said is pasted as usual. If it is stuck for longer, you can go on talking; after
  you let go, your fallback speech provider answers if you set one. If not, the dictation ends,
  sometimes after a wait, as "Connection lost · Retry", with all its sound kept for Retry (for 24
  hours if history is off) (#1481).
- With Hyper hidden, the first dictation after a start often ended as "Copied" instead of being
  pasted (#1266).
- A click or a key right after a key that closed a card or the quick panel, such as Esc, could get
  lost, and the mouse button could stay pressed (#1559).
- A fast flick up through History no longer makes the rows jump and come back (#1273).
- With history turned off, History loads the failed dictations 50 at a time as you scroll, not all
  of them at once (#1333).
- Undo on the Commands page takes away a to-do's first due time, day or note again; it used to stay
  (#1345).
- Settings > Privacy now says what a command or a question to Hyper sends, and to which provider or
  account. It said selected text goes only when you say "this"; it goes with any command, when the
  app in front says what is selected. What HyperMe sends has not changed (#1567).
- HyperMe starts macOS's own tools, such as the one that opens a link, in a stricter way (#1301).

### Known issues

- Opening the quick panel with ⌥Space also types a space into the app in front, as in 0.3.4. A click
  on Hyper does not (#1493).

## [0.3.4] - 2026-12-23

Long dictations: up to 5 minutes, with a countdown before the end, and pasted in paragraphs. To-dos
that come from GitHub or Linear open their issue, chats are no longer deleted early at launch, and
History and the calendar scroll more smoothly.

### Added

- A dictation may last 5 minutes; it was 2. In the last 10 seconds the pill counts down, with one
  soft sound at the start when the start and stop sounds are on; it stays silent if HyperMe mutes
  audio while you dictate and something is playing. A limit under 30 seconds has no countdown. A
  limit you had not changed moves to 5 minutes by itself; set your own in Settings → Advanced,
  "Maximum length (s)" (#1233).
- In Home, a to-do that comes from a GitHub or Linear issue has **Open**, which opens the issue's
  page in your browser (#1167).

### Changed

- A long dictation is pasted in paragraphs, broken where a sentence ends. Your words and
  punctuation stay as they were, and code editors and terminals are left alone (#1179).
- A long dictation waits a little longer for its cleaned text before it is pasted without cleanup:
  a quarter of a second more for each 100 words, and at most 3.25 seconds in all by default (#1233).
- With Speechmatics and OpenAI, a retry or a fallback of a long dictation is given more time before
  it fails: up to 4 and a half minutes for 5 minutes of speech; it was 30 seconds (#1233).
- GitHub and Linear to-dos show each service's own mark (#1167).
- The calendar scrolls with your fingers and settles on the hour; it used to jump an hour at a
  time (#1191).
- Switches, the first-run walkthrough, and the voice bars of the pill you see when Hyper is hidden
  move more smoothly. With Reduce motion on, the walkthrough no longer animates (#1190, #1194).

### Fixed

- In rare cases HyperMe could freeze at the end of a dictation, until you force-quit it (#1250).
- Chats older than 30 days were deleted each time HyperMe started, even with "Keep chats for"
  set to longer or without a limit. Chats already deleted cannot be brought back (#1183).
- Ticking off a to-do whose GitHub or Linear issue is already closed no longer offers to close it
  (#1138).
- History holds its place much better when you scroll up fast through a long list. Known issue: now
  and then the list can still make a small jump and come back (#1191, #1273).
- In Chat, a link at the end of a sentence no longer takes in the full stop (#1161).

## [0.3.3] - 2026-12-20

The first part of the owner's feedback list: voice commands pick their own model and catch more
ways the name is heard, speech expects English and Spanish, cleanup keeps working past a
provider's limit, AssemblyAI joins the speech providers, and Today's rows, History's correction
box, Home's window and the menus are fixed in the places listed below.

### Added

- AssemblyAI's streaming speech as a provider you may choose in Settings → Speech; Speechmatics
  stays the default. Your dictionary goes to AssemblyAI as key terms, and Settings says in one
  line what AssemblyAI may do with the audio, with a link to its data controls (#1043).
- Settings → Speech to text has a switch, "I dictate in English and Spanish", on by default:
  speech listens for those two languages. Turn it off if you dictate in others (#1025).
- "Commands have no key" has **Open Settings**, which opens the key box of the provider in use
  (#1037).

### Changed

- Voice commands now pick their model automatically; if you had set them to your default model,
  check Settings → Advanced (#1037). With a measured model, a command the keywords do not catch
  makes one request to that model instead of two, and pressing the command key gets it ready
  before you speak.
- A dictation that opens with a near form of the name ("Kyper, …", "Oye Hyber …") starts a
  command when a pause follows it or a greeting comes before it, and so does the full name as
  speech writes it ("Hyper-me", "Hyper me, …"); ordinary words of that shape stay dictation
  (#1021, #969).
- A task a command writes starts with a capital letter, unless its first word is a domain, a path
  or a file name, which stays as said (#1027, #1057).
- When the cleanup provider answers that its rate limit or quota is reached, the cleanup fallback
  cleans your text until the limit resets; with no fallback the text is pasted without cleanup,
  and one notice says so, with a way to set a fallback (#1036).
- Chat and the quick sheet's ask box answer in the language of the question, also after earlier
  turns in the other language (#971).
- Today's rows and the quick sheet's show a mail as "Sender · Subject", tag where each task
  came from (Mail, GitHub, Linear), and keep their buttons in place on hover and in a narrow
  window (#1029).
- In History, the correction box fits its text: at least 4 lines, growing to 10 as you type, then
  it scrolls; Save and Cancel stay in view at the bottom (#1050).
- Report a problem shows, for each dictation, when the sound output was muted and given back and
  what kind of output it was (for example Bluetooth at 24000 Hz), never its name, to find why the
  sound can stay quiet after a dictation (#1075).

### Fixed

- Clicking HyperMe in the Dock keeps an open Home as you left it, a correction included, and
  brings back a minimised Home (#1028).
- Home opens wholly on a display, also when it was last on a display that is gone or larger
  (#1061).
- A "⋯" menu stays inside the window, a row's menu opens under its button, a one-item menu draws
  no stray separator line, and a menu never shows at the window's corner (#1093, #1098, #1099,
  #1116).
- Today's "new" mark on Hyper and Home could stay off after launch when two reads of Today
  overlapped (#1134).
- Calendar blocks are always tinted; some could show untinted (#1130).
- Saving the key of a provider that is not in use, in Settings → Speech to text or Language model,
  keeps that provider on screen and shows "Works · answered in … ms"; before, the page blinked to
  the provider in use and back, and the line never showed (#1146).

## [0.3.2] - 2026-12-17

Three fixes to mail drafts, found in the 0.3.1 sitting: a Draft you switch off closes, Gmail's
approval card shows the first time you press Save, and an account whose sign-in did not grant
drafts shows Drafts as off.

### Changed

- When you untick drafts on Google's consent page, the account shows Drafts as off, and its page
  in Settings → Connectors says "Sign in again to let Hyper save drafts". A Draft for that account
  stops at "Turn on drafts for <account>" before anything is read from Gmail or sent to your
  model, and Privacy no longer lists drafts for it. Likewise, a Linear sign-in that did not grant
  writing takes no ticket ("Linear needs you to sign in again") and offers no "Close … in Linear
  too?" (#990).

### Fixed

- Switching drafts off for an account, for example by signing in again with Drafts unticked,
  closes the open Draft's card; before, the Draft ended but its card stayed on screen (#968).
- Save on a Draft shows Gmail's approval card in one step, also when Settings is still loading;
  before, the card could miss the page, and Save waited with nothing on screen (#978).

## [0.3.1] - 2026-12-13

The leftovers of 0.2 and 0.3: HyperMe says why when it cannot do what you asked, a tool you
switch off in Settings stops the background work that uses it, and mail, Today, Chat and the
microphone choice with Bluetooth headphones are fixed in the places listed below.

### Added

- At launch, when a permission dictation needs is off (for example Input Monitoring, as after
  an update), a card on Hyper names it, and **Fix** opens Settings → Setup check (#692).
- "HyperMe, …" starts a command as "Hyper, …" does. Typed in the quick sheet after the name,
  words that are no command go to Chat, without the name (#722).
- Settings → Connectors says when a tool set to Off or Ask before stops a sync ("Mail is not
  updating: search_threads is Off."), and the morning card and the day answer say "Mail is not
  updating: check its tools in Settings" in place of the count (#745).

### Changed

- A tool set to anything but Read in Settings → Connectors stops the background sync that needs
  it (#745).
- Switching drafts off for an account ends that account's open Draft, and nothing more of it
  reaches Gmail or your model (#639).
- With a display that has a microphone (such as a Studio Display) and the lid closed, HyperMe
  listens with the display's microphone before a Bluetooth headset's. A microphone that hears
  nothing hands the dictation to the next one, so its later words arrive, and the pill says
  "Mac mic silent · used <your headset>" in place of "Pasted". Settings → General's "Last
  dictation used" follows each dictation while the page is open (#723).
- When the model set for voice commands has no key and a cleanup fallback is set, commands run
  on the fallback: the command's words, with the time zone, the app in front, the dictionary line
  and any selection, go to that provider under your key for it. Each such command says "Read by
  the fallback model" in its steps. With no fallback set, nothing is sent (#868).
- A `config.toml` written by an older version gets this version's command words at load, so
  older installs reach the ticket, event and mail commands. A shipped command word you deleted
  from your file comes back (#869).
- A command that cannot reach its provider says "could not reach the commands host" (it said
  "tasks host") (#636).
- Mail you archive or delete in Gmail leaves "waiting for you" and Today at the next sync, all
  at once, instead of 20 every half hour. HyperMe reads mail one by one only when your inbox
  list could not be fully checked (#749).
- A mail whose to-do HyperMe closed because it left the inbox comes back when you move it back
  to the inbox. A to-do you closed yourself, in HyperMe or by replying in Gmail, still comes back
  only when someone writes again, and a draft you start is not someone writing (#703, #749).
- When the cleanup model's content filter or a refusal stops its answer early, or its answer
  stream closes before the end, HyperMe pastes what you said as it was heard instead of the
  partial text, and a voice edit leaves your selection as it was, as 0.3.0 already does when the
  answer reaches its length limit (#641).

### Fixed

- "Hyper, create a ticket in Linear" (or GitHub) with that tracker not connected, or its sign-in
  gone, shows a card that says so, and saves no to-do (#748, #869).
- A typed command whose Commands model has no key, with no fallback set, says why it was not
  done ("Commands have no key"), instead of going to Chat, which could answer as if it had done
  it. A question typed after the name still goes to Chat (#868).
- "Hyper, what's on today?" typed in the quick sheet gets the day answer, and Chat's "today"
  counts the to-dos of Today (#902).
- A to-do with no date shows in Today after the Mac's time zone moves west (#740).
- An answer card left on Thinking closes when you ask in Chat meanwhile, and a card closed late
  keeps its turn cancelled (#707).
- ⌘O on an answer card opens Chat at its thread even when it is older than the newest 200; its
  row leaves the list once you open another thread (#400).
- Quit asks to save a changed correction in History every time, not only when its reports arrived
  in order (#634).
- In History's details, the player's keys act only when no other sheet is on top, and Esc closes
  the sheet drawn on top (#374).

## [0.3.0] - 2026-12-09

HyperMe now helps with your mail and your calendar. The morning card lists the mail waiting for
your answer, newest first, and each one is a Reply task in Home's Today: **Reply** opens the thread
in Gmail, and **Draft** writes a reply you read before it is saved as a Gmail draft. HyperMe never
sends mail from your Google account. Ask Hyper about one thread in Chat, see your week in Home's
**Calendar**, add an event by voice behind a preview card, and file tickets in Linear as well as
GitHub. Mail and calendar content goes only to your own model provider, and only when you ask.

### Added

- Mail waiting for you, from your Google account: threads that wait on your answer, newest first
  on the morning card and as Reply tasks in Home's Today, with **Reply** (opens Gmail) and
  **Draft** (a draft-only reply after a preview). A mail that asks nothing gets "This mail needs
  no reply" (spec 381).
- Summaries of one mail thread, and questions about it, in Chat (spec 381).
- **Calendar** in Home, with week and day views, and calendar events by voice behind a preview
  card (spec 232).
- Linear as a tracker: "Sign in with Linear", and tickets by voice in Linear as in GitHub
  (spec 382).
- Mail, calendar events by voice and Linear are on for everyone. The 0.3 preview switch in
  Settings → Advanced is gone; a `[preview]` line left in `config.toml` is ignored (#675).
- A Google account connected for the calendar only shows "Sign in again to let Hyper read your
  mail"; its Sign in opens the sheet with mail ticked (#668).

### Changed

- A mail you close in HyperMe leaves "waiting for you", the morning card and "what's on today",
  and comes back only when someone writes in the thread again (#697).
- Mail archived or deleted in Gmail leaves "waiting for you", even on a busy inbox; after a large
  clean-up it can take a few syncs (#694).
- With Bluetooth headphones, HyperMe listens with the Mac's microphone, so the first word is no
  longer cut and your music keeps its quality, unless you picked the headset yourself or the lid is
  closed. A switch in Settings → General turns it off (#645).
- The quick sheet's ask box sends typed text straight to Chat; "Hyper, …" still runs a command
  (#617).
- When a ticket's card opens, the similar-issue search sends the ticket's title words to the
  tracker you file it in (GitHub or Linear), to list open issues like it (#675).
- Settings → Privacy says plainly that calendar and mail content goes to your own provider only
  when you ask (#698).
- A Linear preset file of your own needs `after_ticket = true` on its pull to sync after a
  ticket, as the built-in one does (#675).
- When the cleanup model's answer reaches its length limit, HyperMe pastes what you said as it was
  heard instead of the cut-off text, and a voice edit leaves your selection as it was. Before, the
  cut-off text was pasted (#638; this line was added after the release, in #641).
- A cleanup endpoint that answers with a redirect (307 or 308) now fails cleanup, so what you said
  is pasted as it was heard. Point HyperMe at the endpoint's final address (#638; this line was
  added after the release, in #641).

### Fixed

- Sheets keep the keyboard focus inside the topmost sheet (#662).
- A question asked right after another, or closed at once, no longer leaves an old answer on
  the new card (#596).
- Open to-dos with no date that arrived on an earlier day now show in Today, at the bottom,
  oldest first (#737).
- For Google accounts set up before 6 December 2026, mail archived in Gmail now leaves "waiting
  for you": the background sync takes this version's list of what it may read (#694).

### Updating from 0.2

With **Check for updates…**, macOS asks for your login password so the new version can read
HyperMe's saved keys: once for your provider keys, and once more if you connected Google or
GitHub. Click **Always Allow**; with **Allow** it asks again every time HyperMe reads them.

## [0.2.0] - 2026-12-08

HyperMe now does what you ask, not only what you say. Hold the same key and start with "Hyper":
"Hyper, remind me to call the dentist tomorrow at 10", "Hyper, what's on today?", "Hyper, make
this shorter", "Hyper, create a ticket for this in GitHub". Everything else is still dictation.
Mail, the calendar page and Linear are in the code but stay off: they ship with 0.3.

### Added

- Voice commands on the dictation key. A dictation that starts with "Hyper" (or "Hey Hyper",
  "Oye Hyper") is a command and is never pasted. Simple commands are matched on the Mac in English
  and Spanish; the rest go to your own language-model provider. Local actions, such as saving a
  task, happen at once with Undo; anything that creates something outside the app (a GitHub
  ticket) shows a preview card and waits for Enter.
- A to-do list in Home's **Today**: tasks with due dates, tasks that wait on other tasks, and a
  **Later** group. "Hyper, remind me to …" adds one, even offline. A morning card sums up the day,
  and a nudge comes shortly before a task with a due time.
- Voice edits of selected text: select text in any app and say "Hyper, make this shorter" or
  "Hyper, translate this to Spanish". The edited text comes back on a card; Enter replaces the
  selection, and nothing changes without it (#151).
- Short answers in a card: ask "Hyper, …" a question and the answer appears beside the pill.
- GitHub tickets by voice, after a "Sign in with GitHub": the card shows the title, body and
  repository before anything is created.
- **Chat** in Home: keep talking to Hyper in threads, typed or spoken, with your own model (#271).
- **Commands** in Home: every command you ran, what Hyper understood and what it did (#231).
- **Insights** in Home: words dictated, time saved, speaking speed, commands run and tasks done
  (#235).
- Hyper, the bubble: a small animated companion at the bottom of the screen that you can drag
  anywhere. Hover for its name, click for the quick sheet, right-click for a menu. It shows your
  voice level while you dictate and an amber mark when something waits for you (spec 391).
- The quick sheet: Today, Waiting, Chat and Dictations in tabs beside Hyper, with an ask box you
  can type or speak into, and a shortcut to open it. Settings → General → **Reset position**
  brings Hyper back to the bottom centre (spec 391).
- HyperMe now calls Anthropic, OpenAI and Groq each on its own API, with one entry per provider
  and a reasoning level per model. Your old settings move over on their own (spec 560).

### Changed

- Connecting Google asks only for your calendar. Mail access is asked for with 0.3, when HyperMe
  starts using it. An account you connected before keeps what it has; nothing is taken back (#667).
- Custom MCP servers: tools that send or post now start switched off until you turn them on
  (#570).
- Quitting asks before you lose a correction you have not saved in History (#375).
- The personal dictionary never overwrites a word it learned while you were editing (#373).
- Your own entries for "Hyper" add to the built-in mishearings instead of replacing them, with
  Spanish forms (#607).
- Dictating no longer closes an open quick sheet or card (#561).
- The first dictation after launch starts recording sooner: the microphone is prepared at launch
  once permission is granted, and the start sound plays off the dictation's own thread (#441).
- Ground truth: you can save an empty correction, for a dictation that only caught background
  voices (#378).

### Fixed

- A command card's Enter, ⌘Enter or digit key could freeze the app (#543).
- Card keys act only on the card on screen and the card they were read from (#545, #581, #582).
- Hyper stays where you drop it, inside the screen, and a move queued during a drag no longer
  lands after the drop (#518, #590).
- At launch, Hyper waits for a screen instead of leaving an empty bead (#602).
- Commands typed in the ask box that time out now leave a trace and a log line (#617).

### Known issues

- With a Bluetooth microphone such as AirPods, the microphone starts late and the first words of
  a dictation can be cut, so a "Hyper" command may be typed as text instead of run. A wired or
  built-in microphone is not affected. The fix comes in the next version (#645).
- This build is not notarised by Apple. The first time you open it, macOS blocks it: open it once
  from System Settings → Privacy & Security → **Open Anyway**. If you update from 0.1 with
  **Check for updates…**, this step is not needed, but macOS asks once for your login password so
  the new build can read HyperMe's provider keys.

## [0.1.0] - 2026-12-03

The first release: dictation as good as Wispr Flow, on your own keys. On the owner's 50 samples
the default pipeline needs 9.1 edits per 100 characters against Wispr Flow's 11.6
([results](docs/results/2026-11-27-cleanup-levels.md)). Voice commands, the to-do list, Chat,
Insights and mail are already in the code but stay off: they ship with 0.2 and 0.3.

### Added

- History in day cards with the whole text, Play, Copy and Correct on hover, and the details in a
  sheet with the audio bar and stage bars per dictation (#226, #298).
- Correct for ground truth: fix a whole dictation in History and keep it, with its audio, as a
  sample the quality harness scores new models against. Samples stay on the Mac (#267, #372).
- Settings → Diagnostics: latency per stage and provider and recent errors, from the local trace
  store; **Report a problem** builds a bundle you preview before attaching it to an issue; crash
  files are kept on the Mac (spec 200). Nothing leaves the Mac.
- Tone per app, and list and paragraph formatting: the cleanup style follows the app you type
  into (#219).
- The personal dictionary learns from your fixes in the pasted field, and the Dictionary page
  shows one row per word with its misspellings beside it (spec 93).
- Fallbacks for speech and cleanup, with a notice after three in a row; OpenAI streaming speech as
  a provider; Privacy lists every provider set, fallbacks included (spec 96).
- A new look: Home in Wispr Flow's layout with a Today section, History and Dictionary as their
  own sidebar items, Settings as a sheet inside Home, native window chrome and the macOS design
  system, light and dark.
- Microphone handling (#221). Settings → General lists the microphones; move one up to prefer
  it. Each dictation uses the first preferred microphone that is connected, else the system
  default, and a remembered microphone that is not connected waits in the list. If the
  microphone in use goes away mid-dictation, recording moves to the next one and the dictation
  goes on. "Mute audio while dictating" (on by default) mutes the Mac's output while you talk,
  after the start sound, and gives it back as it was before the stop sound. Nothing polls.

### Changed

- Speechmatics sessions are always closed properly; when the plan is busy HyperMe says so plainly
  and falls back at once (#367).
- ⌘Q on a HyperMe window closes the window and keeps HyperMe running (#299).
- Config, database, keychain and file work moved off the main thread; `config.toml` is read once
  and reloaded on change, and unknown keys are kept with a warning (#286, #287, #333).
- The first dictation after launch no longer starts Core Audio on key-down, about 89 ms on the
  owner's Mac: HyperMe starts it on a short-lived thread at launch (#250).

## [0.1.0-alpha.1] - 2026-11-27

### Fixed

- The keychain asked for your login password after every rebuild or update, once per key. All of
  a service's keys now share one keychain item (one prompt per update for builds without a Team
  ID), and `scripts/bundle-macos.sh` signs local builds with a free Apple Development
  certificate when there is one, so rebuilds stop asking (docs/RELEASING.md).

- The pill at rest showed a dark square with a row of white dots instead of the bead: the bead's
  view was sent at launch before the page had loaded and was lost, so the page kept its warm-up
  recording bars. The page now draws nothing until a view arrives and asks for the current view
  (`pill_view`) once its listeners exist.

### Changed

- `scripts/release-macos.sh --unsigned --publish` now uploads a draft release: with no Apple
  Developer account for now (owner, 27 November 2026), releases are signed with the local identity
  and not notarised. Publishing needs "HyperMe Local Signing", so grants survive updates, and a
  clean tree; the draft's notes say how to open an app that is not notarised.

### Added

- Local server for cleanup (issue 129, slice 7 of `specs/96-provider-settings`): any
  OpenAI-compatible server on this Mac (Ollama, LM Studio, `mlx_lm.server`), with no key and no
  `Authorization` header. Picking it in Settings looks on ports 11434, 1234 and 8080 at once and
  offers the servers that answer with their models; another address can be typed. The address is
  kept in `cleanup.endpoint`, the model menu lists that server's models, and the hint says it
  runs on this Mac and nothing leaves it for cleanup. It keeps the same deadline and raw-text
  fallback as any other cleanup.
- The hint line under each provider role (issue 128, slice 6 of `specs/96-provider-settings`):
  the monthly cost for the user's talking time, the same figure onboarding shows; the latency
  the project measured with a link to the result, or "Speed not measured"; and with the timing
  log on, the user's own median over their last 50 dictations on that provider. Onboarding's
  talking-time choice is saved as `dictation.talking_minutes_per_day` (default 30).
- Test checks the key and the model (issue 127, slice 5 of `specs/96-provider-settings`): the
  cleanup Test has the chosen model clean one word through the same request a dictation sends,
  so a wrong model fails Test. A rejected key, a model that does not exist (in OpenAI's, Groq's
  and Google's shapes) and no network each get their own message, which never holds the key.
  Dictation errors gain the same "model was not found" message.
- Models from the key (issue 126, slice 4 of `specs/96-provider-settings`): opening a role's
  model menu lists the models the provider's key offers (`GET /models`), the catalogue's first,
  without embeddings, speech and image models (`hide_models` in the catalogue). The list is
  cached for the session. When listing fails, the menu keeps the catalogue's models and says so
  in one line. A model name can always be typed.
- Settings → Providers, "Show advanced" (issue 125, slice 3 of `specs/96-provider-settings`):
  one table of roles, each with a provider menu (recommended first), a model field with the
  catalogue's models, the reasoning effort the model takes, the key state with an inline key
  field, Test, "Get a key", and Reset to recommended. A provider picked without a key is not
  saved: the role keeps the one it has until the new key passes Test. "Add a custom endpoint…"
  writes an OpenAI-compatible entry to `config.toml`. New catalogue entries, each checked
  against the provider's docs on 26 November 2026: OpenAI, OpenRouter, Google Gemini and
  Anthropic. Mockup: `docs/ux/providers-advanced.svg`.
- Switching providers without a restart (issue 124, slice 2 of `specs/96-provider-settings`):
  `hyperme-providers::any` has one client enum per role (`AnySpeech`, `AnyCleanup`) and one
  `resolve` path that builds the providers a config names, used at launch, after a change in
  Settings and by Test. The engine reads its providers from a `watch` channel once on key-down,
  so a change reaches the next dictation and never one in progress. A provider that cannot be
  built yet (no key) leaves the one in use running. The timing log's provider names follow a
  switch.
- A provider catalogue (issue 123, slice 1 of `specs/96-provider-settings`): what each provider
  is (protocol, endpoint, key page, roles, models with dated prices and measured latency) lives
  in `default-providers.toml`, built into the app, and `[speech]` and `[cleanup]` name only a
  provider and a model. `config.toml` may add a provider or replace a built-in one with a
  `[providers.<name>]` section; an unknown protocol is an error naming the file, line and the
  protocols that exist. Files written before keep working unchanged, their endpoints and prices
  overriding the catalogue's. The cost estimate reads catalogue models.
- `crates/hyperme-quality`, the quality harness (issue 99): replays a set of saved dictations
  through the app's own state machine and providers and scores the pasted text against the
  owner's corrected texts (zero-edit, edits per 100 characters, internal names), with flowbench's
  definitions. `import` copies done dictations from the history into a set. Audio and texts stay
  in the set folder; the results file holds numbers only.
- Releases made on the owner's Mac (`scripts/release-macos.sh`, `docs/RELEASING.md`): Developer ID
  signing with the hardened runtime, notarisation, a DMG, and a signed update with its
  `latest.json`; `--unsigned` for a trial run without an Apple account. **Check for updates…** in
  the menu-bar menu checks and installs signed updates with Tauri's updater, only when clicked.
- A Cargo workspace at the root and `crates/hyperme-core`, starting with the config file:
  `config.toml` with the owner's defaults, written on first launch, with errors that name the
  file and line or the key, and a refusal of any key-like field (keys live in the keychain).
- The dictation state machine in `hyperme-core`, with every provider and device behind a trait:
  hold to record, tap and Esc to cancel, maximum length, finalize then paste, short dictations
  without cleanup, raw text after the cleanup deadline or a cleanup error.
- `crates/hyperme-providers` with Speechmatics streaming, ported from flowbench: audio in chunks
  of at most 100 ms, explicit finalize, no expected language, and errors that name the provider
  and never the key.
- OpenAI-compatible cleanup in `hyperme-providers` (Groq first): warm-up on key-down, streamed
  text, prompt v4, the frontmost app's name, and the raw transcript at the deadline or on error.
- `crates/hyperme-platform` with microphone capture (`cpal`): mono, resampled to 24 kHz, 20 ms
  frames to the state machine. Start latency measured in `docs/results/`.
- The dictation hotkey: hold Fn (default), Right Option or a chord, and Esc to cancel, through a
  listen-only macOS event tap.
- Paste at the cursor through the clipboard, restored afterwards unless something else changed
  it; no recording while a password field has focus; the frontmost app's name for the cleanup.
- Provider keys in the macOS keychain, behind the `SecretStore` trait.
- The dictation history: each dictation's audio written to disk while it is captured, a SQLite
  index, retention and a size limit; Retry of a failed dictation from its saved audio; start and
  stop sounds behind a trait.
- `app/`: the Tauri 2 menu-bar app with no Dock icon, and the pill as a non-activating panel at the
  bottom centre. Idle memory of the empty shell measured in `docs/results/`.
- The app runs the dictation: config and keychain keys, the real providers and devices, the
  pill's states with a live level meter and Retry, and the menu with Paste and Copy last
  dictation; soft system sounds for start and stop.
- The Settings window: setup check, general, shortcuts, providers with keys saved straight to the
  keychain and a Test button, privacy and history, advanced values and the config file, with
  search. Changes save at once to `config.toml`, keeping its comments.
- The first-launch walkthrough: welcome, microphone with a live level, Accessibility and Input
  Monitoring that turn green by themselves, both keys tested, and a first dictation with its
  timing; it opens at launch while anything it sets up is missing. Its keys step guides to the
  recommended pair with "Get a key" buttons, a monthly cost estimate worked out from prices in
  `config.toml`, and a quiet way to other providers in Settings.
- A local HyperMe.app: `scripts/bundle-macos.sh` builds and installs it, signed with a local
  identity from `scripts/create-signing-identity.sh` so permissions survive rebuilds. The
  permission buttons now ask macOS to add the row, and a run from a terminal names that
  terminal as the app to switch on.
- Permissions in the walkthrough: macOS's dialog is shown once per button, Input Monitoring is
  detected by creating the hotkey tap, and "Relaunch HyperMe" restarts the app on the same
  screen when a grant needs it. Opening HyperMe while it runs shows the walkthrough or Settings.
- A redesigned walkthrough: system typography, one main button per screen, key fields with their
  status inline, a segmented cost choice with one clear number, light and dark.
- The timing log: one line of stage timings per dictation in `~/Library/Logs/HyperMe/timing.tsv`
  when timing is on, numbers only, in flowbench's columns; `examples/timing_summary.rs` gives
  AC-10's median and 90th percentile, and `scripts/measure-idle.sh` measures AC-19.
- `spikes/flowbench`, a command-line speed test for dictation: upload against streaming,
  several speech and cleanup providers, stage timings, a quality score against gold texts.
- Phase 0 results in `docs/results/`: Speechmatics (EU) with Groq cleanup reaches a median of
  429 ms and a 90th percentile of 595 ms from key release to cleaned text on 50 samples.
- Project documents: spec, roadmap, research, pitch, contributing rules, security policy, code
  of conduct, issue and pull-request templates, CI.
- Licence: MIT OR Apache-2.0.
- `spikes/localmeet` and its results: local speech and language models for meeting notes on
  the owner's Mac, with a proposed on-device design for phase 5 in `docs/ROADMAP.md`.
- The pill's new look (U-14 to U-16): while you talk, white level bars on the dark capsule ripple
  out from the centre with your voice; after you let go they settle into a line with a violet
  light running along it until the text lands. Done, raw text and nothing heard show the line in
  their colour. Reduce motion drops the ripple and the running light, and nothing is drawn while
  the pill is hidden.
- Fixed: in the walkthrough, a key typed and saved with Test now shows "Testing…" and then its
  result. Saving a key never told the walkthrough, so the field cleared and nothing happened. A
  key not typed yet no longer shows as "Not working".
- The pill rests as a small still glass bead at the bottom centre (U-13, brought forward by the
  owner), and grows into the pill when you dictate; "Show while idle" in Settings > General
  turns it off. The pill's window is transparent, so no white rectangle shows around it, and its
  label and voice sit in the exact centre.
