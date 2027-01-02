"""The long texts of index.html. The same arguments, in full, are in the four numbered documents."""

INTRO = """
<p class="sub">HyperMe brand rethink · 10 December 2026 · a proposal, nothing here is in the product</p>
<h1>Ways HyperMe could present itself</h1>
<p class="lede">The owner asked for a hard look at the pitch, at how the name works when spoken, and at the logo.
This page puts three whole directions side by side: a line and a ten-second pitch in English and Spanish, how the
name is written and said, drawn marks at menu-bar and icon sizes, and what the character does in each. Four outside
readers then went through it (a brand designer, a sceptic, a developer, a Spanish speaker); what you see is the version
revised once from what they found, with their verdicts and one recommendation at the end.</p>
<p class="lede"><b>Added on 11 December:</b> the owner asked for concepts and styles that do not start from what HyperMe already has. <a href="#round2">Round two</a> adds four: a hummingbird, a working dog, "the other you" and a radio. <a href="#round4">Round four</a> starts from stories instead of shapes: the factotum of the opera, the genie and a visitor from another planet.</p>
<nav><a href="#shortlist"><b>The shortlist, side by side</b></a><a href="#today">Today</a><a href="#field">The field</a><a href="#overview">The marks</a>
<a href="#dir-a">A · Meet Hyper</a><a href="#dir-b">B · Voice to done</a><a href="#dir-c">C · Keep and repair</a><a href="#round2">Round two: D hummingbird · E dog · F the other you · G radio</a><a href="#round3">Round three: H a living shape · pixel, ink, print</a><a href="#round4">Round four: I the factotum · J the genie · K the visitor</a><a href="#round6"><b>Round six: the rocket</b></a><a href="#round5">Round five: the factotum and the genie as the character</a>
<a href="#cut">Cut</a><a href="#names">The spoken name</a><a href="#critique">Critique</a><a href="#recommendation">Recommendation</a></nav>
"""

TODAY = """
<p>The brand was made in three layers on three dates, and they no longer agree. The <b>pitch</b> (25 November) names a
category and argues against Wispr Flow. The <b>logo</b> (26 November) says speed. The <b>character</b> (3 to 5 December)
is a small friendly helper. The character was built from the logo, and then became the part the owner sees and likes
every day. Neither the pitch nor the logo ever shows it.</p>
"""

TODAY_AFTER = """
<div class="box"><b>Why the current mark reads as a small swimming creature.</b> Three things in the drawing add up:
one dot off centre in a rounded body (an eye, so the body is a head); streaks behind it that get shorter and fainter
(a tail); and a direction of travel. At 16 px the two trails merge into one wisp. Without the trails the same pill
with one dot is a toggle switch. So the rule for every mark below: <b>no round thing with a long thing behind it,
and two eyes, not one</b>, if there is a face at all. Worth keeping: the capsule (the real shape of the product),
the violet, the dot.</div>
<div class="box"><b>What is missing from the pitch.</b> A verb and a moment (the project's own phrase "voice to done"
is not in it); the character (the most distinctive thing HyperMe has); a meaning for the name; and its own ground
(it is argued line by line against Wispr Flow, and still says "starts with dictation" after 0.2 and 0.3 shipped
commands, tasks, mail and calendar). After ten seconds a stranger would most likely repeat "an open-source Wispr Flow".</div>
<div class="box"><b>Why "Hyper" is hard to say to it.</b> It is two different words in his two languages
("HY-per" in English, "híper" or "jáiper" in Spanish). Speech engines do not hear it as a name: the code keeps a list
of what they write instead (Háiper, Hiper, Jaiper, Aiper, Hayper), and a command of his was pasted as text because
"Jaiper" was not on the list yet. Its first sound is the weakest in both languages. And nobody is ever told that Hyper
is somebody: the character has the name in the code, and no screen says so.</div>
<p class="small">In full: <a href="01-diagnosis.md">01-diagnosis.md</a>.</p>
"""

FIELD = """
<h2 id="field">The field, read on 10 December 2026</h2>
<p>Eleven voice and dictation products, ten assistants and launchers, six projects known for a character, each from
its own home page that day (marks from site icons, not from installed apps).</p>
<table><tr><th>Crowded</th><th>Open ground</th></tr>
<tr><td>Level bars or a waveform as the mark: Wispr Flow, OpenWhispr, FreeFlow</td><td><b>A character in dictation.</b> Of the eleven, only Handy has one (a gloved hand with a face)</td></tr>
<tr><td>"Speak, don't type": 6 of 11 headlines</td><td><b>A headline about work done, not text written.</b> None of the eleven has one</td></tr>
<tr><td>A speed multiple against typing ("4x faster"): 5</td><td><b>An assistant you call by name.</b> No voice product's home page shows one</td></tr>
<tr><td>"Alternative to Wispr Flow": 3, all open source</td><td>Speed as a published measurement, not a round multiple</td></tr>
<tr><td>Black-and-white marks: 9. Blue: 5. Violet: 3</td><td>The capsule: in no mark seen</td></tr></table>
<p>So the three things HyperMe already has and nobody in its category shows are <b>a character, a name you say, and a
result that is more than text</b>. In full, with every source: <a href="02-field.md">02-field.md</a>.</p>
"""

_TYPE_COMMON = """<p>No new fonts and no new colours in any direction. Interface text stays the system font
(<code>--font-system</code>). The wordmark stays "Hyper" plus a violet "Me" in Inter Display Bold (SIL Open Font
Licence 1.1, already recorded in <code>docs/brand/README.md</code>; rendered into images only, never shipped). On this
page the wordmark is shown in the system font, since the page loads nothing from outside."""

DIRECTIONS = [
    {
        "key": "a", "marks": ["a1", "a4", "a5"], "wordmark": "<b>Hyper</b>Me", "title": "Meet Hyper: the character is the brand",
        "lede": "HyperMe is the app; Hyper is who lives in it. The helper the owner already likes becomes the face of the product: the mark and the name you say point at the same small character. The words stay plain: what it does first, who it is second.",
        "line_en": "Say it to Hyper.",
        "pitch_en": "HyperMe is an open-source voice helper for the Mac. Hold a key and say what you need: it types clean text where your cursor is, or prepares a ticket, a reply draft or a task and shows it to you before anything is sent. Its name is Hyper, it lives at the bottom of your screen, and it runs on your own API keys.",
        "line_es": "Díselo a Hyper.",
        "pitch_es": "HyperMe es un ayudante de voz de código abierto para el Mac. Mantén pulsada una tecla y di lo que necesitas: escribe texto limpio donde tengas el cursor, o prepara un ticket, un borrador de respuesta o una tarea y te lo enseña antes de que se envíe nada. Se llama Hyper, vive en la parte inferior de la pantalla y funciona con tus propias claves de API.",
        "name": """<p><b>HyperMe</b> stays the product. <b>Hyper</b> stops being half of the product's name used as a command word
and becomes somebody's name, as Duolingo's owl is Duo. The first screen introduces it ("This is Hyper"), and the name
you say is the name of the thing you see. This is also the direction that answers the crowding of plain "Hyper":
public text says HyperMe, and "Hyper" only ever appears as the character.</p>
<p>In the wordmark the violet moves from "Me" to "Hyper", since Hyper is now the one being shown (the designer's point).</p>
<p class="small">Changed after the critique: the first line was "Say it to Hyper. Done." The sceptic's objection stands:
nothing outside the app is done until you press Enter, and mail is only ever a draft. The Spanish reader found "Díselo a
Hyper" the one line that sounds written in Spanish. The developer would not click on a line that names a helper before
saying what the thing is, so the pitch now says what it is first.</p>
<p>The cleanest form of this direction would be <b>one new name</b> for both the app and the character. It is costed
under <a href="#names">The spoken name</a>, and not recommended.</p>""",
        "type": _TYPE_COMMON + """ Colours: the tile is Hyper violet (<code>--color-accent</code>, #7C5CFF, gradient #9077FF to
#6440F2 as today); the visor is the pill's own dark surface (<code>--color-pill-bg</code>); the eyes are the light violet
the bubble already uses (#CDBFFF in <code>Hyper.swift</code>). Tone of voice: warm and short. Hyper speaks in the first
person only on its own cards, never in settings or errors.</p>""",
        "character": """<p><b>The mark and the mascot are the same thing.</b> The app icon is Hyper; the menu-bar icon is Hyper's
silhouette; the README's first image is Hyper; the poses the bubble already has (listening, working, done, waiting)
become the pictures for release notes and empty states. For an open-source project this is also the sticker.</p>""",
        "risk": """<ul><li><b>It resembles a famous film robot</b> (a white rounded body, a dark visor with glowing eyes, floating
hands: EVE in <i>WALL·E</i>). Fine for a companion inside an app; a person with legal training should look before it is
the logo. The marks here lean on what is Hyper's own: the dot above the head, the violet, the smile, and no hands.</li>
<li><b>It can read as a toy</b> to people in tech companies, and a helper with a face recalls Clippy. The counter-examples
are Bun, Duolingo, the Go gopher and Handy; the rule that Hyper never interrupts has to hold.</li>
<li><b>Nobody outside has seen it.</b> Every "could be mistaken for" on this page is a guess by the people who made or
reviewed it, which is how the current logo got through. Five strangers and the question "what is this?" come first.</li>
<li><b>Cost:</b> the largest of the three in assets (icon, menu-bar drawing, README, social images, onboarding), none in
behaviour. The bubble itself does not change.</li></ul>""",
    },
    {
        "key": "b", "marks": ["b1"], "title": "Voice to done: the result is the brand",
        "lede": "HyperMe is a tool, and it says what the tool does in the plainest words: you speak, and the thing is done. No face on the outside. The line nobody else in the category uses.",
        "line_en": "Hold a key. Say it. Done.",
        "pitch_en": "HyperMe puts your voice one key away. Hold it and speak: clean text where your cursor is, or a ticket, a reply draft, a task, each shown to you before anything is sent. Open source, on your own API keys, with its speed measured and published.",
        "line_es": "Pulsa. Dilo. Hecho.",
        "pitch_es": "Con HyperMe, tu voz está a una tecla. Mantenla pulsada y habla: texto limpio donde tengas el cursor, o un ticket, un borrador de respuesta, una tarea, y lo ves todo antes de que se envíe nada. De código abierto, con tus propias claves de API y con su velocidad medida y publicada.",
        "name": """<p><b>HyperMe</b> stays. The spoken name is played down: the pitch is about the key, and the product already has a
command key that starts a command with no name said at all. "Hyper" stays as the optional spoken way in. The name
"HyperMe" gets its meaning from the line: me, faster.</p>
<p class="small">Changed after the critique: "One key" became "Hold a key" (there is also a command key); "under a second"
and "light" are out until they are measured on the installed app (the ledger's 429 ms median is from the command-line
test of 25 November). The Spanish pitch is the Spanish reader's own rewrite; the short line "Pulsa. Dilo. Hecho." was
written afterwards and no Spanish reader has seen it. The sceptic's objection to "Done" applies here too; here the
next sentence says that everything is shown first.</p>""",
        "type": _TYPE_COMMON + """ Colours as today: white capsule on Hyper violet, the green of <code>--color-done</code> is
<i>not</i> used in the mark, so it stays one colour. Tone of voice: developer-plain, numbers with their method, no
adjectives.</p>""",
        "character": """<p><b>A mark plus a mascot.</b> Hyper stays exactly where it is, in the bubble, as a pleasant surprise inside
the product. It is not in the icon, the README headline or the pitch. This is how Go treats its gopher and GitHub its
Mona: the logo is one thing, the character another.</p>""",
        "risk": """<ul><li><b>The mark is nobody's.</b> A capsule with a tick is the system's own switch. Both the designer and the sceptic call it
zero embarrassment and zero distinctiveness; the developer would keep it in the menu bar for exactly that reason.</li>
<li><b>It leaves the thing the owner likes out of the brand</b>, and leaves unused the one asset no paid rival has.</li>
<li><b>Cost:</b> small. A new icon and menu-bar drawing, a rewritten pitch and README opening.</li></ul>""",
    },
    {
        "key": "c", "marks": ["c2"], "title": "Keep and repair: the smallest change",
        "lede": "Keep the positioning, the names and the speed pill, and fix only what is wrong: bring the pitch up to what 0.3 does, and redraw the pill so that nothing trails behind it.",
        "line_en": "The open-source voice copilot for your workday.",
        "pitch_en": "HyperMe is the open-source voice copilot for your workday. Hold a key and speak: it writes clean text in any app, runs commands like \"Hyper, create a ticket for this\", and keeps your tasks, mail and calendar in one small window. On your own API keys.",
        "line_es": "El copiloto de voz, de código abierto, para tu día de trabajo.",
        "pitch_es": "HyperMe es el copiloto de voz, de código abierto, para tu día de trabajo. Mantén pulsada una tecla y habla: escribe texto limpio en cualquier app, ejecuta órdenes como «Hyper, crea un ticket para esto» y reúne tus tareas, tu correo y tu calendario en una ventana pequeña. Con tus propias claves de API.",
        "name": """<p>Nothing changes: <b>HyperMe</b> written, <b>"Hyper"</b> spoken. Only the engineering fix is made (the speech
provider is told the name, see <a href="#names">The spoken name</a>).</p>""",
        "type": _TYPE_COMMON + """ Colours exactly as today.</p>""",
        "character": """<p><b>Unchanged and unmentioned.</b> Hyper stays in the bubble; the brand does not speak of it. The gap that
caused the unease (the thing he likes is in neither the logo nor the pitch) stays open.</p>""",
        "risk": """<ul><li><b>It fixes the embarrassment and not the feeling that something is missing.</b> The headline is still four
category words.</li>
<li><b>All four readers ranked it last.</b> The developer would scroll past the headline; the sceptic called the direction
a strawman, and its one surviving mark still has one eye.</li>
<li><b>Cost:</b> the least. One redrawn icon, one page of pitch.</li></ul>""",
    },
]

NAMES = """
<h2 id="names">The spoken name: a separate decision</h2>
<p>Whichever direction is chosen, what to call out is its own question. Checked on 10 December 2026
(<a href="names-check.md">names-check.md</a>; not a legal search):</p>
<ul><li><b>"HyperMe" is nearly clear</b>: no app, package or live US trademark by that exact name. The .com, .ai and .io
domains are taken; .app and .dev look free.</li>
<li><b>Plain "Hyper" is crowded</b>, as CLAUDE.md already says, and more than it knew: besides the terminal and the Rust
crate there is <b>HyperWhisper, an open-source dictation app for the Mac</b>, HyperVoice (dictation, Windows), and
several live US marks for HYPER in software classes.</li>
<li><b>As a word to call out it is short</b>: two syllables, four sounds. One vendor's guidance asks for six sounds, another
for four syllables and one pronunciation. "Hey Hyper" has six sounds, "OK Hyper" eight.</li>
<li><b>In Spanish, "Oye, Hyper" works best</b> (the Spanish reader): it is the pattern people know, and it gives the foreign
word a run-up. The router already accepts it.</li>
<li><b>In an office, people want silence</b> (the developer): a key and no name at all, with the name for when you are alone.</li></ul>
<table><tr><th></th><th>Option</th><th>What changes</th><th>Cost</th><th>For and against</th></tr>
<tr><td>N1</td><td><b>Keep "Hyper", and make it work</b></td><td>Tell the speech provider the name and its sounds, so it writes "Hyper" in the first place (noted in issue 607, never built). Teach "Hey Hyper" and "Oye Hyper", which the router already accepts, and the command key. Introduce Hyper as a character</td><td>One engineering issue, some onboarding copy</td><td>Keeps what he likes. Does not change that the word is short and said two ways; a test by voice would show whether the fix is enough</td></tr>
<tr><td>N2</td><td><b>Let each person name it</b></td><td>"Hyper" by default; a setting to call it something else. The dictionary already stores heard forms per name</td><td>A setting, a spec</td><td>Solves it for anyone whose accent fights the word. The brand keeps one name in public. More to test</td></tr>
<tr><td>N3</td><td><b>A new spoken name, HyperMe stays</b></td><td>The character and the word you say get a new name built for both languages. Three invented candidates with no assistant found under them: Tikori, Lumika, Kalimo. The Spanish reader found the first two toy-like and the third a joke in Spain (it sounds like a wine-and-cola drink)</td><td>Every "Hyper, …" in the interface, docs and examples; the dictionary entry; the router's name; the few people already using it relearn it</td><td>Best for recognition. Loses the link between the name you say and the product, which is the part he likes</td></tr>
<tr><td>N4</td><td><b>Rename the product</b></td><td>One new name for the app and the character</td><td>The repository (GitHub redirects the old address), the bundle identifier (macOS then treats it as a new app: permissions asked again, keychain items and the data folder moved by a migration), the update feed, every document and image, the name people already know</td><td>The only option with one name everywhere. It throws away a name he likes and that is nearly clear, to solve a problem N1 or N2 may solve</td></tr></table>
"""

CRITIQUE = """
<h2 id="critique">What four outside readers said</h2>
<p>Each read only the first version of this page, in a context of its own, with one role. Their reports are kept
unedited in <a href="critiques/brand-designer.md">critiques/</a>. In short:</p>
<table><tr><th>Reader</th><th>Would choose</th><th>Sharpest point</th></tr>
<tr><td><b>Brand designer</b></td><td>A, built on A1, redrawn</td><td>"No mark is ready to ship as drawn." A is the only coherent whole; B has the best line and the worst marks; C is a patch. Do not approve any mark until you have seen it at 16 px in your own menu bar</td></tr>
<tr><td><b>Sceptic</b></td><td>A's idea with A1, B's plain words; B1 as the fallback. Verdict: <b>fix first</b></td><td>Every "could be mistaken for" is the author's own guess, "which is how the current logo got through". Show the marks cold to five people first. The Peek mark was the rude one and the page had not said so. Making "Hyper" the public face before a test by voice is backwards</td></tr>
<tr><td><b>Developer</b></td><td>B, with B1, and Hyper as a mascot inside the app</td><td>"I star tools and I mute mascots." Would not say "Hyper, …" aloud in an office: wants a key and silence. All three pitches lack a measured number, the providers, what leaves the machine, and the cost</td></tr>
<tr><td><b>Spanish speaker</b></td><td>A's Spanish</td><td>"Díselo a Hyper" is the only line that sounds written in Spanish. "Mantén una tecla" was wrong (it is "mantén pulsada"), "claves" alone reads as passwords. Say "Oye, Hyper". Never use the word for a doodle in copy; "ayudante" is the word</td></tr></table>
<p><b>What changed on this page because of them.</b> A1 was redrawn (an egg, a small dot, a smaller visor, one family
between icon and template). Two marks were added: the face on the capsule with the dot above, which the designer named
as the obvious one missing, and its pleased version. Six marks were cut. "Done" left A's line; "under a second", "light"
and "native" left every pitch; the Spanish was corrected; the wordmark of A colours "Hyper".</p>
<p><b>Where they disagree, and it is a real disagreement.</b> The designer and the Spanish reader want the character as the
brand. The developer, who is the first audience, likes the character inside the app and does not want it as the logo.
The sceptic accepts the character only if strangers read the mark correctly. Nobody argued for C.</p>
"""

RECOMMENDATION = """
<h2 id="recommendation">Recommendation</h2>
<div class="box rec">
<p class="line">Direction A, drawn as A1, written in B's plain voice, and not adopted until three checks pass.</p>
<p><b>Why A.</b> It is the only direction where the mark, the name you say and the thing on screen are one thing, and it
uses the three things the field leaves open: a character, a name, and a result that is more than text. It also answers
each of the owner's four remarks at once: the pitch gets its missing piece (somebody), "Hyper" becomes a name and not a
command word, the logo stops being a creature by accident and becomes one on purpose, and the character he likes is
finally in the brand.</p>
<p><b>Why in B's voice.</b> The developer is right about the first audience. So the words say what it does before who it
is, carry no adjective that is not measured, and offer the command key as the quiet way in. Hyper is introduced in the
second sentence and on the first screen, never as a mascot that talks in headlines.</p>
<p><b>Why not yet.</b> The sceptic is right that nothing here has been seen by a stranger. Three checks first:</p>
<ol><li><b>Five people who do not know HyperMe</b> are shown A1 at 16 px in a real menu bar and as an icon, and asked "what is
this?". The same for B1. If A1 draws one embarrassing answer, or mostly "a chatbot", the fallback is B1 as the mark with
Hyper kept inside the app.</li>
<li><b>A test by voice</b>: "Hyper", "Hey Hyper" and "Oye, Hyper", in both languages, through HyperMe's own speech provider,
with the provider told the name. If the name still fails more than now and then, option N2 (let each person name it).</li>
<li><b>A look by someone with legal training</b> at the resemblance to the film robot, and at the HYPER marks, before the
character is the registered face.</li></ol>
<p><b>What it would cost to adopt</b> (for a later thread; nothing is changed now): the app icon and the menu-bar drawing
(<code>app/src-tauri/icons/icon.png</code>, <code>app/src-tauri/src/icon.rs</code> and its test), every file in
<code>docs/brand/</code> (logo, avatars, social preview, the two render scripts), the first screen of the walkthrough,
which today shows a third mark (<code>Welcome.svelte</code>, <code>--brand-mark</code>) and its approved test images, the README's
opening and status block, <code>docs/PITCH.md</code>, the positioning line in <code>CLAUDE.md</code>, the menu-bar section of
<code>docs/UX.md</code>, the repository's description and preview image, and the avatars uploaded to sign-in providers. Not
touched: the product's name, the repository, the bundle identifier, the bubble. The full list is in
<a href="04-critique.md">04-critique.md</a>.</p>
</div>
"""

SOURCES = """
<h2 id="sources">Sources and limits</h2>
<ul class="small"><li>The four documents beside this page: <a href="01-diagnosis.md">diagnosis</a>, <a href="02-field.md">field</a>,
<a href="03-directions.md">directions</a>, <a href="04-critique.md">critique and recommendation</a>; and <a href="names-check.md">the name check</a>.</li>
<li>The field and the names were read on 10 December 2026 from each product's own pages; what could not be verified is listed in those documents. No legal trademark search was done.</li>
<li>The character's pictures are the bubble's own approved test renders (<code>crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperReferences/</code>).</li>
<li>Every mark is a vector drawing made for this page (<code>marks.py</code>, files in <code>marks/</code>). None is final art, and none is in the product.</li></ul>
"""
