# 3. Directions

Three whole brands to choose between, as revised once after the critique of 11 December 2026
([04-critique.md](04-critique.md)). The drawings, at every size and beside the character, are in
[index.html](index.html); the SVG files are in [marks/](marks/). Part of the
[brand rethink](README.md).

No direction adds a font or a colour. Interface text stays the system font (`--font-system`); the
wordmark stays "HyperMe" in Inter Display Bold (SIL Open Font Licence 1.1); the colours are the
existing tokens: Hyper violet (`--color-accent`, `#7C5CFF`, with the tile gradient `#9077FF` to
`#6440F2`), the pill's dark surface (`--color-pill-bg`) and the light violet the bubble already
uses for its eyes (`#CDBFFF`).

## A. Meet Hyper: the character is the brand

HyperMe is the app; Hyper is who lives in it. The mark and the name you say point at the same
small character. The words stay plain: what it does first, who it is second.

| | English | Español |
| --- | --- | --- |
| Line | Say it to Hyper. | Díselo a Hyper. |
| Ten seconds | HyperMe is an open-source voice helper for the Mac. Hold a key and say what you need: it types clean text where your cursor is, or prepares a ticket, a reply draft or a task and shows it to you before anything is sent. Its name is Hyper, it lives at the bottom of your screen, and it runs on your own API keys. | HyperMe es un ayudante de voz de código abierto para el Mac. Mantén pulsada una tecla y di lo que necesitas: escribe texto limpio donde tengas el cursor, o prepara un ticket, un borrador de respuesta o una tarea y te lo enseña antes de que se envíe nada. Se llama Hyper, vive en la parte inferior de la pantalla y funciona con tus propias claves de API. |

- **Name.** HyperMe stays. "Hyper" stops being half of the product's name used as a command word
  and becomes the character's name, introduced on the first screen. Public text says HyperMe;
  "Hyper" only ever appears as the character, which is also the answer to how crowded plain
  "Hyper" is. In the wordmark the violet moves from "Me" to "Hyper".
- **Marks.** A1, Hyper: the character flat, an egg-shaped body, the visor with two eyes, a small
  dot above; a second drawing for 16 px without the visor. A2, Hyper's face: the capsule with two
  tall eyes and the dot above. A3, Hyper pleased: the same with the arc eyes of the "done" pose.
- **The character.** The mark and the mascot are the same thing. The poses the bubble already has
  become the pictures for the README, release notes and empty states.
- **Tone.** Warm and short. Hyper speaks in the first person only on its own cards.
- **Risks.** It resembles a famous film robot (EVE in *WALL·E*): a person with legal training
  should look before it is the logo. It can read as a toy to people in tech companies. Nobody
  outside has seen it.
- **Cost.** The largest in assets, none in behaviour.

## B. Voice to done: the result is the brand

A tool that says what it does in the plainest words. No face on the outside.

| | English | Español |
| --- | --- | --- |
| Line | Hold a key. Say it. Done. | Pulsa. Dilo. Hecho. |
| Ten seconds | HyperMe puts your voice one key away. Hold it and speak: clean text where your cursor is, or a ticket, a reply draft, a task, each shown to you before anything is sent. Open source, on your own API keys, with its speed measured and published. | Con HyperMe, tu voz está a una tecla. Mantenla pulsada y habla: texto limpio donde tengas el cursor, o un ticket, un borrador de respuesta, una tarea, y lo ves todo antes de que se envíe nada. De código abierto, con tus propias claves de API y con su velocidad medida y publicada. |

- **Name.** HyperMe stays. The spoken name is played down: the pitch is about the key, and the
  command key starts a command with no name said. "Hyper" stays as the optional spoken way in.
- **Mark.** B1, the done pill: today's capsule with the dot turned into a tick.
- **The character.** A mark plus a mascot: Hyper stays in the bubble as a surprise inside the
  product, as Go keeps its gopher apart from its logo.
- **Tone.** Developer-plain: numbers with their method, no adjectives.
- **Risks.** The mark is the system's own switch: nothing embarrassing, nothing of its own. It
  leaves out the one asset no paid rival has. "Done" promises more than a draft that waits for
  Enter; the next sentence has to say so every time. The short Spanish line was written after the
  Spanish reading and has not been read by anyone.
- **Cost.** Small.

## C. Keep and repair: the smallest change

Keep the positioning, the names and the speed pill; bring the pitch up to 0.3 and redraw the pill
so nothing trails behind it.

| | English | Español |
| --- | --- | --- |
| Line | The open-source voice copilot for your workday. | El copiloto de voz, de código abierto, para tu día de trabajo. |
| Ten seconds | HyperMe is the open-source voice copilot for your workday. Hold a key and speak: it writes clean text in any app, runs commands like "Hyper, create a ticket for this", and keeps your tasks, mail and calendar in one small window. On your own API keys. | HyperMe es el copiloto de voz, de código abierto, para tu día de trabajo. Mantén pulsada una tecla y habla: escribe texto limpio en cualquier app, ejecuta órdenes como «Hyper, crea un ticket para esto» y reúne tus tareas, tu correo y tu calendario en una ventana pequeña. Con tus propias claves de API. |

- **Name.** Unchanged.
- **Mark.** C1, speed inside: today's pill with the trails moved inside it.
- **The character.** Unchanged and unmentioned; the gap that caused the unease stays open.
- **Risks.** It fixes the embarrassment and not the feeling that something is missing. All four
  readers ranked it last.
- **Cost.** The least.

## The spoken name, a separate decision

From [names-check.md](names-check.md): "HyperMe" is nearly clear; plain "Hyper" is crowded (among
others by HyperWhisper, an open-source dictation app for the Mac) and short for a word to call out.

| | Option | Cost | For and against |
| --- | --- | --- | --- |
| N1 | Keep "Hyper" and make it work: tell the speech provider the name and its sounds (noted in issue 607, never built); teach "Hey Hyper" and "Oye, Hyper", which the router already accepts, and the command key; introduce Hyper as a character | One engineering issue, some onboarding copy | Keeps what he likes. The word stays short and is said two ways; only a test by voice shows whether the fix is enough |
| N2 | Let each person name it, "Hyper" by default | A setting and a spec | Solves it for anyone whose accent fights the word. More to test |
| N3 | A new spoken name; HyperMe stays (candidates checked: Tikori, Lumika, Kalimo) | Every "Hyper, …" in the interface, docs and examples; the dictionary entry; the router's name | Best for recognition. Loses the link to the product's name. The Spanish reader found two toy-like and the third a joke in Spain |
| N4 | Rename the product | The repository, the bundle identifier (macOS then treats it as a new app: permissions asked again, keychain items and the data folder moved by a migration), the update feed, every document and image | The only option with one name everywhere. Throws away a name he likes and that is nearly clear |

## Cut after the critique

| Mark | Why |
| --- | --- |
| Visor (the dark visor alone) | A smiley or goggles; at 16 px two holes are left |
| Peek (Hyper rising from the tile's edge) | The sceptic read it as the rude one. The idea is kept for pictures, not for the icon |
| Dot, pill, card | A funnel; a round thing with smaller things trailing from it |
| The key | A record button, which in a menu bar says "you are being recorded" |
| Listening pill | Level bars are what three direct rivals already use |
| Echo | The "duplicate" sign; still one eye with a thing behind it |
