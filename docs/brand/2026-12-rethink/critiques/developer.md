# Critique: a developer, the first audience

Fresh context, 11 December 2026. Given only the rendered page (round 1) and the role: a working
engineer on a Mac who has used Wispr Flow and Superwhisper. Recorded unedited.

---

Review as the target reader (a developer on a Mac who has used Wispr Flow and Superwhisper). I read only the six images. Nothing was written to disk.

**1. Lines and pitches**

- **A, "Say it to Hyper. Done."** I would not click from a Hacker News title: it tells me there is a named helper, not what the thing is. In a README I would keep reading only because of "files the ticket, drafts the reply" and "open source, on your own keys". Star: maybe. To a colleague: "an open-source Wispr Flow with a little robot that also files tickets". Eye-roll: "a small helper called Hyper at the bottom of your screen", and "Meet Hyper".
- **B, "One key. Say it. Done."** I would click and star. It is the only pitch with a mechanism (hold a key), a number (under a second) and a safety promise ("shown to you before anything is sent"). To a colleague: "hold a key, talk, and you get clean text or a GitHub ticket; open source, your own keys". Eye-roll: three-word staccato taglines are everywhere, and "light" is unproven. If "under a second" is not true in the installed app, I will hold it against you.
- **C, "The open-source voice copilot for your workday."** I would scroll past. "Copilot" and "workday" are noise words in 2026. The body is fine, the headline is four category words. To a colleague: "an open-source Wispr Flow". Eye-roll: "copilot".

**2. The character**

As the logo, it makes me slightly less likely to install and clearly less likely to recommend at work: a smiling robot face says consumer chatbot, and it does look like EVE from WALL·E. Inside the app, as a small bubble that never interrupts, I like it. The glossy 3D render is toy-like. The flat A1 version is the sticker I would put on a laptop. The Go gopher, Ferris and Octocat work because they are mascots beside a plain logo, never the menu-bar icon. That is B's arrangement.

**3. Marks in my menu bar**

- **Keep: B1 Done pill.** It is quiet and legible at 16 px, and reads as "done". The toggle-switch resemblance is tolerable. **C2 Speed inside** is acceptable but anonymous.
- **Tolerate: A1.** At 16 px it reads as a person glyph or an egg.
- **Hide:**
  - **A2:** a smiley staring at me all day, and it turns into a pig snout when small.
  - **A3:** the Pac-Man ghost.
  - **B2:** a funnel or upside-down Wi-Fi sign.
  - **B3:** a record button; I would think something is recording my screen.
  - **C1:** looks like every dictation app's waveform, and like a voice memo.
  - **C3:** the copy/duplicate sign.

**4. The spoken name**

I will not say "Hyper, ..." aloud in an open office, and never "Hey Hyper"; that feels like talking to Alexa at work. I want a key and silence, with the name optional at home. "Hyper" collides in my head with the Hyper terminal, the Rust `hyper` crate (awkward for a Rust project), Hyper-V, the Hyper key in Raycast and Karabiner, and HyperWhisper, which is the same category. Make the command key the headline and the name the extra.

**5. Missing from all three**

- Measured latency, with the method (p50 and p95, on the installed app).
- Which speech and model providers, and whether a local or offline model works. "Your own keys" tells me it is cloud; say so plainly.
- What leaves my machine, and that there is no telemetry.
- Cost: a rough dollars-per-month figure on my own keys, against Wispr's subscription.
- Idle memory and CPU, and that it is Rust and native, not Electron.
- Accuracy on code terms and identifiers, and whether it works in terminals and editors.
- A ten-second GIF and a `brew install` line.
- The licence, and that there is no account.

**Ship: B**, with the B1 mark, and Hyper kept as the mascot inside the app and on stickers.

**To the owner:** Lead with the key, a measured number and "nothing sent without your OK", and let people discover the robot after they install it, because I star tools and I mute mascots.
