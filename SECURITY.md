# Security

HyperMe handles microphone audio, text from other apps, and API keys for speech and language
model providers. Please report anything that could expose them.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting: the **Security** tab of this repository, then
**Report a vulnerability**. Please do not open a public issue for a security problem.

You will get an answer within a week. This is a spare-time project, so there is no bounty.

## What HyperMe promises

This is what HyperMe 0.5 does. Settings > Privacy names each service that yours uses.

- **Keys.** Provider keys and sign-ins are kept in the macOS keychain, never in files, logs or
  commits.
- **No telemetry.** HyperMe looks for updates only when you ask.
- **What stays on your Mac.** HyperMe keeps a copy of your dictations and chats, sound and text, and
  of your commands, with what it understood, such as a ticket's text: on by default, for 30 days
  unless you change it. Dictations and chats also have a size limit. If you turn History off,
  commands already kept stay for up to 30 days, and a dictation that fails keeps its sound for 24
  hours, so you can retry it. What is past its time is deleted the next time you dictate, ask Hyper
  something or start HyperMe. Dictations you correct and keep as ground truth stay until you delete
  them. HyperMe also keeps your to-dos, and copies of calendar events and of who writes to you, the
  subject and the first words of a mail. What you tell Hyper to remember, and what it learns if you
  turn that on, is kept in files in the folder `HyperMe` of your home folder until you forget it; what
  waits for your yes is in HyperMe's own files.
- **Meetings** are recorded only after your yes. The sound never leaves your Mac and is deleted after
  30 days by default. Sound that could not be turned into text stays until you delete the meeting,
  and so do its text and notes.
- **What leaves your Mac: sound.** What you say to HyperMe goes, as sound, only to the speech
  providers you set up. AssemblyAI also gets words from your dictionary.
- **What leaves your Mac: text.** It goes only to the services and accounts you set up: dictations,
  edits, commands and questions, with what they need, such as the text you selected; mail and calendar
  content, when a summary, an answer or a draft you ask for needs it; and a meeting's text, if a
  service writes its notes.
- **Learning from Chat** is off by default. When you turn it on, the questions of a chat that names
  somebody or something Hyper knows may go to the provider you chose for learning, with what Hyper
  knows about them and about you, except what is marked private.
- **Deep tasks** are off by default. One that you start gives the mail, and what it reads, to your own
  Claude Code and through it to Anthropic. Its web searches, the addresses it opens and what it asks
  your tool servers can leave your Mac too. Claude Code also keeps the conversation on your Mac.
- **Password fields.** A dictation does not start while macOS says that one has the focus.
- **Your yes.** In Google, GitHub and Linear, HyperMe creates or changes something only after you
  confirm it. It never sends mail; it only saves drafts. On a server you add yourself, you decide which
  tools run without asking.

The [changelog](CHANGELOG.md) lists each version's known limits, some of them on what is deleted.
Apart from those, a way to break any of these is a vulnerability, and so is a new way past one of
HyperMe's checks.
