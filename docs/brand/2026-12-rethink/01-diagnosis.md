# 1. Diagnosis: what the brand is today, and why it sits uneasily

10 December 2026. Part of the [brand rethink](README.md). The owner asked for it in his own words:
he likes the title HyperMe, feels something is missing for the pitch, finds that "Hyper" does not
work very well when he says it, and finds the icon ugly ("it looks like a sperm cell"). He likes
the character and its daily animations. This page says what is there and why each of those
feelings has a cause. It proposes nothing; the proposals are in [03-directions.md](03-directions.md).

## The short version

The brand was made in three layers on three dates, and they no longer agree:

| Layer | Made | Says |
| --- | --- | --- |
| The pitch ([docs/PITCH.md](../../PITCH.md)) | 25 November 2026, before any app existed | A category: "the open-source voice copilot for your workday", argued against Wispr Flow |
| The logo ([docs/brand/README.md](../README.md)) | 26 November 2026 | Speed: the pill moving fast, with trails |
| The character (`Hyper.swift`, `docs/ux/hyper.html`) | 3 to 5 December 2026 | A small friendly helper that lives at the bottom of the screen |

The character was built from the logo (the pill stood up, the dot above its head, the two trails
as a scarf), and then it became the part of the product the owner sees and likes every day. The
logo and the pitch never caught up. So the thing he likes is in neither of them, and the thing in
both of them (speed against Wispr Flow) is no longer what the product at 0.3 is mostly about.

## The pitch

**What it says.** One line: "HyperMe: the open-source voice copilot for your workday." A 30-second
pitch that opens with Wispr Flow, and "three things to say every time": fast; light and open; more
than dictation, later.

**What is true at 0.3.** The pitch page is dated 25 November and still speaks of a product that
"starts with dictation" with the rest "planned". Since then 0.1 (dictation), 0.2 (voice commands
and the to-do list) and 0.3 (mail and calendar) were released ([docs/RELEASES.md](../../RELEASES.md)).
The README's status block ("Pre-alpha. There is no release to install yet") is also from before
0.1. The claims ledger still marks "one key for everything" as not earned, though the router of
spec 27 ships. The pitch undersells the product that exists.

**What a stranger would repeat after ten seconds.** Most likely: "an open-source Wispr Flow". That
is the dictation-only line, it is borrowed from a competitor, and it describes the smallest part of
what 0.3 does. The headline itself gives nothing to repeat: "open-source", "voice", "copilot" and
"workday" are four category words. None is a picture, a verb or a name.

**What is missing.** Four things, in order of weight:

1. **A verb and a moment.** The project's own working phrase is "voice to done" (the first lines of
   `CLAUDE.md`), and the README has the best sentence the project owns: "Dictation apps turn voice
   into text. HyperMe aims to turn voice into an outcome." Neither is in the pitch. The pitch names
   a category; it never says what happens when you hold the key.
2. **The character.** The pitch, the README and the logo never show or name Hyper. A person who
   reads all three would be surprised to find a small animated helper in the product. It is the
   most distinctive thing HyperMe has (see [02-field.md](02-field.md)), and it is unused.
3. **A meaning for the name.** "HyperMe" is a promise in two words: me, faster. The old tagline
   that said so ("You, amplified.") was dropped on 25 November and nothing replaced it, so the
   name is never explained.
4. **Its own ground.** The pitch is argued against Wispr Flow line by line. That was right for a
   speed test; it makes HyperMe sound like the cheaper copy of something else.

## The name

**Written.** "HyperMe" is distinctive enough to search for, was unclaimed on crates.io, npm and as
a GitHub repository name on 25 November 2026 (PITCH.md), and the owner likes it. The wider check
of 10 December is in [02-field.md](02-field.md).

**Spoken.** The assistant is addressed as "Hyper". Four things make that harder than it looks:

1. **It is two different words in his two languages.** In English it is "HY-per" (/ˈhaɪpər/). In
   Spanish the same letters are "híper" (/ˈipeɾ/, as in *hipermercado*), and a Spanish speaker
   who says it the English way says "jáiper". He dictates in both languages, one language per
   dictation, so inside a Spanish sentence the name is a foreign word that the recogniser must
   spell from sound.
2. **Recognisers do not hear it as a name.** The code keeps a list of the forms speech engines
   write for it: "Háiper", "Hiper", "Jaiper", "Aiper", "Hayper"
   (`crates/hyperme-core/src/dictionary.rs`, `name_term`). The comment there adds that "Piper" was
   also heard and is left out because it is a real name. Issue 607 records what this cost: in the
   owner's own last seven days of Spanish dictations before 7 December, the one that began with
   the name was written "Jaiper", was not a known form, and was pasted as text instead of run as a
   command. The list has been extended since; it is a patch on the symptom.
3. **Its first sound is the weakest in both languages.** English /h/ is a breath; Spanish has no
   /h/ and writes it as a "j" or drops it ("Aiper"). A name that starts with its least audible
   sound gives the recogniser the least to hold on to.
4. **It is an everyday English word.** "Hyper" is an adjective ("he's hyper today") and a prefix
   ("hyper-focused"). The router only looks at the first three words, which keeps most of these
   out, but a dictation that begins "Hyper-focused on the release, …" begins with the name.

The same issue names a fix at the source that was not built: the speech provider can be given the
name as a custom word with its sounds, so that it writes "Hyper" in the first place. HyperMe sends
none today. So part of "it does not work very well" is engineering that is known and not done,
and part is the word itself.

**What else is called Hyper.** `CLAUDE.md` already requires the full name in public text because
plain "Hyper" is taken (PITCH.md names the Hyper terminal and the `hyper` Rust crate). The list
checked on 10 December is in [02-field.md](02-field.md).

**Do the product name and the spoken name pull apart?** Less than it feels. The code already treats
them as a pair: the program is HyperMe, the character in the bubble is named Hyper (`Hyper.swift`
opens "Hyper, the HyperMe companion"), and since issue 722 both words start a command. What is
missing is that nobody is ever told. No screen, no line of the pitch and no image says "this is
Hyper". So "Hyper" reaches the user as half of the product's name used as a command word, not as
somebody's name. A product whose helper carries the first half of its name is a known pattern
(Duolingo's owl is Duo); it works when the helper is introduced.

There is also a way to give a command without saying any name: the router takes a command key
(`route(transcript, command_key, selection)` in `crates/hyperme-core/src/commands/route.rs`).
The spoken name is one of two doors, and the brand only ever shows that one.

## The logo

![The current mark](../hyperme-icon-light.svg)

**What it was meant to say.** Speed and lightness: "the overlay's pill moving fast, with its dot as
the eye, and two short trails behind it" ([docs/brand/README.md](../README.md)). It won over
eleven other marks in three rounds, all of them abstract (a person, a wave turning into a tick, an
H and a dot, task rows, chevrons, a comet, a sunrise, an orb).

**Why it reads as it does to him.** Three things in the drawing add up to a small swimming
creature, and none of them alone is the fault:

1. **One dot, off centre, in a rounded body.** A single dot near the front end of a rounded shape
   reads as an eye or a nucleus, and makes the shape a head. The brand notes call the dot "the
   eye" themselves.
2. **Streaks behind it that get shorter and fainter.** Speed lines behind a head are a tail. They
   taper (120 then 90 units long, 40% then 25% opacity), which is how a tail is drawn.
3. **A direction of travel.** Head to the right, tail to the left: it is going somewhere.

A round head, one dot and a tapering tail is the drawing of a tadpole, a comet or a sperm cell. At
small sizes it gets worse, not better: in the 16-pixel menu-bar template the two trails are two or
three pixels each and merge into one wisp behind an oval with a hole in it. Without the trails the
same pill with one dot reads as a toggle switch in the "on" position, which is the mark's second
misreading and no more ownable.

The lesson for any new mark: **no round thing with a long thing behind it**, and **two eyes, not
one**, if there is to be a face at all. Commas, quotation marks and comets fail the same way.

**What is worth keeping.**

- **The capsule.** It is the real shape of the product (dot, pill, card, sheet are one shape at the
  bottom centre of the screen, [docs/UX.md](../../UX.md)). A mark built on it is honest.
- **Hyper violet**, `#7C5CFF`, already the app's accent token and the tile colour.
- **The dot.** It is the bubble at rest and the light on the character's head.
- **The idea that the mark is a thing you see on screen**, not a symbol of a category. That was the
  right instinct of 26 November; the character is now the better thing to point at.

What to drop: the trails behind the body, and the single eye.

**One more inconsistency.** The product shows three different marks today: the speed pill (app
icon, menu bar, README), five voice bars on a violet tile (the first screen of the walkthrough,
`app/web/src/onboarding/Welcome.svelte`, `--brand-mark` in the tokens), and the character (the
bubble). A person who installs HyperMe meets all three in the first minute.

## The character and its animations

The bubble today is Hyper: a small standing capsule with a dark visor, two violet eyes and a smile,
a violet dot floating above its head, two floating hands, and the logo's two trails as a scarf
(reference images: `crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperReferences/`). It lies
down and becomes the recording pill while you talk, looks up while it works, hops when a dictation
lands, and shows a small mark by its head when something waits for you.

What it gives the brand that the logo does not:

- **Somebody to talk to.** "Hyper, …" is a strange thing to say to a pill and a natural thing to
  say to a small helper with a face. The character is the answer to "who is Hyper?".
- **State without words.** Listening, working, done, failed and waiting are poses. The logo can
  only say "fast".
- **Warmth where the category is cold.** See [02-field.md](02-field.md) for how the tools it is
  compared with look.
- **Daily presence.** It is the one piece of the brand the user sees hundreds of times a day, and
  the one the owner says he likes.

**Three honest cautions**, since he said he is "not sure":

1. **It resembles a famous film robot.** A white rounded body, a dark visor with glowing eyes and
   floating hands is close to EVE from Pixar's *WALL·E* (2008). As a small companion inside an app
   that is homage; as the registered face of a product it is a risk a person with legal training
   should look at before it becomes the logo. What is Hyper's own: the dot above the head, the
   violet, the capsule proportions, the smile, the scarf. A mark derived from the character should
   lean on those. (Not a legal opinion; unverified.)
2. **Helpers with faces have a history.** Microsoft's Clippy is the standing joke about an
   assistant that interrupts. Hyper does the opposite (it is still at rest and never takes
   focus), and the brand would have to keep it that way.
3. **A character can read as a toy** to the first audience, people in tech companies. Open-source
   projects are the counter-example (the Go gopher, Rust's Ferris, GitHub's Octocat, Docker's
   whale), where a mascot is a community asset. The developer reader in
   [04-critique.md](04-critique.md) was asked this directly.
