"""The texts of round two on index.html. The same, in full, is in 05-round-two.md."""

R2_INTRO = """
<h2 id="round2">Round two: other concepts, other styles</h2>
<p class="lede">The owner read the three directions on 11 December 2026 and said they were good and should stay, but
that all three distil what HyperMe already has: the same pill, the same violet, the same flat drawing. He asked for
concepts that start somewhere else, a companion with a meaning of its own, and for styles and colours that are
really different: flatter, more 3D, more of a drawn object. These are four. Each starts from a question A, B and C
never asked: <b>if HyperMe were a companion, what would it be, and why that one?</b></p>
<p class="sub">Every picture is a vector drawing made for this page, a study and not final art. In all four the
program can stay HyperMe; what changes is who or what the user thinks they are talking to. None is in the product.</p>
"""

CONCEPTS = [
    {
        "key": "d", "mark": "d1", "title": "The hummingbird",
        "style": "Flat and geometric, four colours: emerald, teal, coral, on deep green. No violet.",
        "lede": "The smallest bird, the fastest wings, and the only one that can hold still in the air beside you. "
                "The two things HyperMe is built around are speed and lightness; a hummingbird is both, and it "
                "hovers at your shoulder without landing on your work. It never lands: it is there, and then it is gone.",
        "line_en": "Say it. Done.", "line_es": "Dilo. Ya está.",
        "pitch_en": "HyperMe is a small open-source voice copilot for the Mac. It waits at the edge of your screen "
                    "like a hummingbird beside a flower: hold a key, say what you need, and it writes the text, files "
                    "the ticket or drafts the reply. Built to be the lightest and fastest thing on your desktop.",
        "pitch_es": "HyperMe es un pequeño copiloto de voz de código abierto para el Mac. Espera en el borde de la "
                    "pantalla como un colibrí junto a una flor: mantén pulsada una tecla, di lo que necesitas y "
                    "él escribe el texto, crea el ticket o prepara la respuesta. Hecho para ser lo más ligero y "
                    "rápido de tu escritorio.",
        "name": "<p>The program stays <b>HyperMe</b>. The bird can keep the name <b>Hyper</b>. "
                "<b>Colibrí</b> was considered as a call name and is not proposed: the Spanish reader found it long "
                "and a little twee to say aloud, and English speakers do not know the word. __NAME_D__</p>",
        "says": "Light, fast, alive, beside you. Nothing in it says \"microphone\" or \"robot\".",
        "mistaken": "The old bird of a social network; the bird of a programming language; a nature or eco brand. "
                    "Before the redraw the sceptic saw a tick mark or a mosquito at 16 px.",
        "small": "Redrawn after the critique, on the 16 px grid first: a compact hovering pose, a thick beak, one bold wing. Better; not yet read by anyone fresh.",
        "role": "Today's character is replaced. The bird would have the same states the bubble has now (resting, "
                "listening, working, done) as wing positions: folded, hovering, a blur, a dip.",
        "cost": "The largest redraw of the four in the bubble (wings in motion). A bird in profile is a crowded shape among tech logos.",
    },
    {
        "key": "e", "mark": "e1", "title": "The working dog",
        "style": "Flat, black and white on sky blue. Shown below in one line and in soft 3D as well.",
        "lede": "A sheepdog works by voice. One word from the shepherd and it runs out, gathers what is scattered "
                "and brings it in; then it comes back and waits for the next word. The likeness is the working on your word: you say "
                "it, and it goes and deals with the mail, the tasks and the tickets of your day. It is loyal, it is quick, "
                "and it is plainly not a machine.",
        "line_en": "Say the word.", "line_es": "Tú mandas.",
        "pitch_en": "HyperMe is an open-source voice copilot for your workday on the Mac. Like a good sheepdog it "
                    "works on your word: hold a key, say it, and it goes and does it, the text written, the "
                    "ticket filed, the reply drafted and waiting for your yes. It never acts outside the app "
                    "without showing you first.",
        "pitch_es": "HyperMe es un copiloto de voz de código abierto para tu día de trabajo en el Mac. Como un buen "
                    "perro pastor, obedece a tu voz: mantén pulsada una tecla, dilo, y va y lo hace: el texto "
                    "escrito, el ticket creado, la respuesta preparada y esperando tu sí. Nunca actúa fuera de "
                    "la aplicación sin enseñártelo antes.",
        "name": "<p>The program stays <b>HyperMe</b>. A dog called <b>Hyper</b> needs no explaining. Two Spanish call names were "
                "tried and both fail: <b>Chispa</b> is a large dating app and also means tipsy, and <b>Rayo</b> is a "
                "football club and a cartoon car to anyone in Spain. __NAME_E__</p>",
        "says": "Loyal, quick, warm; works for you and comes back. The folded ear makes it a dog and not a cat or a bear.",
        "mistaken": "A tuxedo cat, a Boston terrier or a panda, most of all as a one-colour template; a pet shop, a vet or "
                    "a children's game. Nothing in it says voice or work. Redrawn once (both ears tipped, a longer "
                    "muzzle); it is still not plainly a collie.",
        "small": "Holds as \"an animal face\" at 16 px: ears, two eyes, a muzzle. Whether it reads as a dog there is doubtful.",
        "role": "Today's character is replaced by the dog, which has natural states: lying down (resting), ears "
                "up (listening), running (working), sitting with its tongue out (done).",
        "cost": "The warmest and the furthest from \"serious tool\": two of the three readers would drop it, and the "
                "Spanish reader would not use it in front of colleagues. It needs an illustrator and a whole body to be judged fairly.",
    },
    {
        "key": "f", "mark": "f1", "title": "The other you",
        "style": "Editorial: one letter, cream and vermilion on black. No creature at all.",
        "lede": "The name already says it and nothing in the brand uses it: Hyper<b>Me</b> is me, faster. Not a "
                "pet and not a robot, a second you that types at the speed you talk and deals with the small "
                "things while you do the work. The mark is a lowercase m that is also two figures shoulder to "
                "shoulder: you, and the taller one a step ahead.",
        "line_en": "Me, but faster.", "line_es": "Yo, pero más rápido.",
        "pitch_en": "HyperMe is the open-source voice copilot for the Mac that works the way you would if you had "
                    "more hands. Hold a key and talk: it writes what you say as you would have written it, turns "
                    "\"make a ticket for this\" into the ticket, and has the reply drafted when you get to it. "
                    "Your keys, your accounts, your Mac.",
        "pitch_es": "HyperMe es el copiloto de voz de código abierto para el Mac que trabaja como lo harías tú si "
                    "tuvieras más manos. Mantén pulsada una tecla y habla: escribe lo que dices como lo habrías "
                    "escrito tú, convierte «crea un ticket para esto» en el ticket y tiene la respuesta preparada "
                    "para cuando te pongas con ella. Tus claves de API, tus cuentas, tu Mac.",
        "name": "<p><b>HyperMe</b> stays and for the first time explains itself. The spoken name matters less "
                "here, because you are not calling somebody: commands can start with the key alone, and "
                "\"Hyper\" becomes optional. __NAME_F__</p>",
        "says": "Two of you, the second taller and in the accent colour (changed after the critique, where two equal figures read as a couple). Adult, typographic, nothing cute. The only one of the seven that is about the user.",
        "mistaken": "The \"people\" or \"contacts\" sign; a meeting or dating app; two people under a roof; a pair of "
                    "arches; a parent and a child.",
        "small": "The strongest of the four at 16 px: thick strokes, two dots, no detail to lose.",
        "role": "Today's character goes, or stays inside the app as a small helper without being the brand. The "
                "bubble could simply be the two dots.",
        "cost": "The cheapest to build and the coldest. \"A digital copy of you\" is a promise other products make "
                "loudly and it can sound like more than HyperMe does.",
    },
    {
        "key": "g", "mark": "g1", "title": "The radio",
        "style": "A drawn object with depth: cream plastic, a navy tile, one orange button.",
        "lede": "HyperMe already works like a radio: you press, you talk, you let go. People have trusted that "
                "gesture for eighty years and it needs no manual. On a radio you say your piece and the other "
                "end answers \"copy\": said, heard, done. The brand is the object itself.",
        "line_en": "Press. Talk. Over.", "line_es": "Pulsa. Habla. Cambio.",
        "pitch_en": "HyperMe is a walkie-talkie to your own Mac. Hold one key and say it, as on a radio: your words "
                    "land as clean text where the cursor is, \"make a ticket for this\" comes back as a ticket "
                    "to confirm, and a reply waits as a draft. Open source, and it runs on your own keys.",
        "pitch_es": "HyperMe es un walkie-talkie para tu Mac. Mantén pulsada una tecla y dilo, como por el walkie: "
                    "tus palabras llegan como texto limpio donde está el cursor, «crea un ticket para esto» "
                    "vuelve como un ticket por confirmar y una respuesta espera como borrador. Código abierto, "
                    "y funciona con tus propias claves de API.",
        "name": "<p>The program stays <b>HyperMe</b>. Nobody needs to be called: the key is the call. The "
                "answering word could be the radio's own, \"Copy\" in English and \"Recibido\" in Spanish. "
                "__NAME_G__</p>",
        "says": "A tool with one button, and a little nostalgia. It explains how the product works before a word is read.",
        "mistaken": "A baby monitor; an old mobile phone; a security guard's or a police radio, which says "
                    "\"someone is listening\"; a TV remote; a toy.",
        "small": "The antenna was made taller after the sceptic saw a jerry can or a soap dispenser. Reads as \"a device\" at 16 px, not surely as a radio.",
        "role": "Today's character goes, or becomes the voice at the other end. The bubble becomes the orange button.",
        "cost": "An object ages with its fashion, and this is the most crowded ground of the four. \"Cambio\" works written and sounds like a game said aloud. "
                "It describes dictation better than it describes tasks, mail or calendar.",
    },
]

R2_LADDER = """
<h3>How far style alone moves it</h3>
<p>The same dog three times, and the hummingbird on a light tile. Flat is the cheapest to keep consistent and the best at
small sizes. One line is the lightest and the most "open-source project". Soft 3D is the warmest and the hardest to
animate. A realistic or painted style cannot be drawn honestly as vector code on this page; if one of these concepts
is chosen, that is work for an illustrator, and the card below asks about it.</p>
"""

R2_AFTER = """
<div class="box"><b>How the four differ from A, B and C.</b> A, B and C answer "how should what we have be
presented?". These answer "what is it?": a bird (light and fast), a dog (loyal, works on your word), yourself
(the name's own meaning), a radio (the gesture). Only F keeps nothing of a creature; only G keeps nothing alive.
D and E both give "Hyper" a body.</div>
"""

R2_CRITIQUE = """
<h3>What three fresh readers said about round two</h3>
<p class="sub">Three fresh contexts, each given only this section and a sheet of the drawings: a brand designer, a
sceptic, a Spanish speaker. Their reports are unedited in <a href="critiques/round2-brand-designer.md">critiques/round2-brand-designer.md</a>,
<a href="critiques/round2-sceptic.md">round2-sceptic.md</a> and <a href="critiques/round2-spanish-speaker.md">round2-spanish-speaker.md</a>.
The drawings and words above are the version revised once from them.</p>
<table><tr><th></th><th>Brand designer</th><th>Sceptic</th><th>Spanish speaker</th></tr>
<tr><td><b>D · hummingbird</b></td><td>Take forward; strongest reason for being</td><td>Fix first; second of four</td><td>Lovely and light; best Spanish line</td></tr>
<tr><td><b>E · working dog</b></td><td>Rework: flat, a body, plainly a dog</td><td>Kill: reads as a cat, a pet shop</td><td>Discard: childish, its names are jokes</td></tr>
<tr><td><b>F · the other you</b></td><td>Rework: a wordmark device, not the lead mark</td><td>Fix first; cold and generic</td><td>Her choice: the adult one</td></tr>
<tr><td><b>G · radio</b></td><td>Drop; keep the line and the button</td><td>His first: the most honest meaning</td><td>A gimmick beyond dictation</td></tr></table>
<div class="box"><b>They agree on three things.</b> No one concept won: each reader chose a different one. The dog is
the weakest as drawn. And none of the four says "voice". The designer also said the range of styles is narrower than
it looks, because everything here is clean vector, and named what a third round should try: <b>an abstract living
shape with no animal</b> (a spark or a drop with eyes, which stretches when it is fast), <b>a hand-made texture</b>
(pixel art, ink, grain), and <b>real 3D or clay made by an illustrator</b>.</div>
<div class="box rec"><b>Where this leaves the recommendation.</b> Round two does not replace direction A; it gives it
a rival and two loans. The rival is <b>D, the hummingbird</b>: the only new concept two readers kept, and the one
whose meaning (light, fast, beside you) is the product's own. The loans are F's line <b>"Me, but faster"</b>, the
first that explains the name, and the Spanish line <b>"Dilo. Ya está."</b>, which the Spanish reader called better
than the English. So the test with five strangers should show two things side by side, Hyper the character (A1) and
the hummingbird (D), and let them say which they would keep on their screen. If the owner wants the wider styles
(pixel, ink, clay, painted), that is a third round and part of it needs an illustrator or generated pictures used
only as mood references; the cards ask.</div>
"""

# What the name check of 11 December 2026 found, per concept (names-check.md, "Round two").
NAME_NOTES = {
    "__NAME_D__": "Read on 11 December 2026: both words are taken close by. Colibri.ai is an AI meeting-notes product "
                  "(its listing looks inactive) and a Mac assistant called Hummingbird AI is listed on a software "
                  "directory; Kolibri is a learning platform. So the bird is safer as a picture than as a name.",
    "__NAME_E__": "Read on 11 December 2026: Chispa is a large dating app for Latino singles, which rules it out; "
                  "for Rayo only a very small accessibility app turned up. Two small Mac dictation apps already use a "
                  "dog (WhisperWoof, DictationDoggy), so a dog is not untouched ground, though no large assistant has one.",
    "__NAME_F__": "Read on 11 December 2026: no product was found using \"me, but faster\". The idea of an \"AI self\" "
                  "is claimed by others (Second Me, an open-source project, says \"train your AI self\"), so the line "
                  "must stay about speed and never about a copy of you. The mark was not checked against registered marks.",
    "__NAME_G__": "The word \"Roger\" was looked at and dropped: read on 11 December 2026, it is a funded voice-AI "
                  "company in healthcare, an older walkie-talkie messaging app and at least two other AI products. "
                  "Push-to-talk with orange is Zello's look (its brand page names the orange) and the Rabbit r1 device's; "
                  "a few small Mac dictation apps already call themselves walkie-talkies. This is the most crowded of the four.",
}
for _c in CONCEPTS:
    for _k, _v in NAME_NOTES.items():
        _c["name"] = _c["name"].replace(_k, _v)


R3_INTRO = """
<h2 id="round3">Round three: wilder styles</h2>
<p class="lede">The designer who read round two said its styles were narrower than they looked, because everything
was clean vector drawing. The owner asked on 11 December 2026 for a third round. It does two things: it adds one
more concept, <b>a living shape that is no animal and no robot</b>, and it tries three hand-made styles on the
subjects so far: <b>pixel art</b>, <b>ink</b> and <b>two-colour print</b>. Two fresh readers then went through it;
this is the version revised once from what they found.</p>
<p class="sub">Still vector code, written to look hand-made. Real clay or 3D, and anything painted, is not here:
that is an illustrator's work. Nothing is shown moving, though the companion is an animation. Studies, not final
art; none is in the product.</p>
<section class="direction" id="dir-h"><h2><span class="tag">H</span> A living shape</h2>
<p class="lede">Not a bird, not a dog, not a robot: a small warm thing that is alive. It leans the way it is going,
stands tall when it listens and stretches flat when it is fast. The idea is the acting, not the shape, and the
acting only truly exists in motion.</p>
<div class="pitch"><div><h5>English</h5><p class="line">Say it. Done.</p><p>HyperMe is a small open-source voice
copilot for the Mac. Something small and alive sits at the edge of your screen; hold a key and talk, and it is off:
the text written, the ticket filed, the reply drafted for you to confirm.</p></div>
<div lang="es"><h5>Español</h5><p class="line">Dilo. Ya está.</p><p>HyperMe es un pequeño copiloto de voz de código
abierto para el Mac. Algo pequeño y vivo espera en el borde de la pantalla; mantén pulsada una tecla, habla, y sale
disparado: el texto escrito, el ticket creado, la respuesta preparada para que la confirmes.</p></div></div>
"""

R3_SPARK_NOTES = """
<dl><dt>Says</dt><dd>Alive, warm, quick. Redrawn after the critique: flat instead of glossy, a tip that flicks to
one side, and its own taller shape when listening.</dd>
<dt>Could be mistaken for</dt><dd>A video-game slime; a flame, which is a dating app's sign; a drop of water or oil;
an onion or a sweet; a "blob" mascot like many others. Both readers called the shape generic: a drop with two eyes
has nothing of its own. Not checked against other products' logos.</dd>
<dt>At 16 px</dt><dd>The shape holds; the character may not. The eyes were enlarged after the sceptic saw a plain
drop, and nobody fresh has read the result.</dd>
<dt>The name</dt><dd>The program stays HyperMe and the shape is Hyper. It was first called "the spark" and that word
was dropped: it is a well-known Mac mail app and close to the sparkle every AI product uses.</dd></dl></section>
"""

R3_STYLES = """
<h3>Three hand-made styles</h3>
<p><b>Pixel art</b> is drawn on sixteen by sixteen squares, which is the menu-bar icon itself: the small size is
the original and the large one is the copy. Both readers called it the only real direction of the three, and the
pixel hummingbird the best picture of the round. <b>Ink</b> and <b>two-colour print</b> were tried on all three
subjects and survive only for the hummingbird, and only for pictures (the site, the README, stickers), never as the
icon: on the robot, ink read as a bearded head and print as a pig's snout.</p>
"""

R3_AFTER = """
<div class="box"><b>What two fresh readers said.</b> Reports, unedited:
<a href="critiques/round3-brand-designer.md">critiques/round3-brand-designer.md</a> and
<a href="critiques/round3-sceptic.md">round3-sceptic.md</a>. The designer: take pixel art forward, with the
hummingbird as the subject; rework the living shape or give its three states to the bird; drop ink; keep print for
illustrations. The sceptic: keep the pixel hummingbird; fix the living shape first; ink for illustration only;
kill print. Both said plainly that two of the three "hand-made" styles were textures laid over the same drawings,
and that nothing at 16 px has been recognised by a person yet.</div>
<div class="box rec"><b>Where three rounds leave it.</b> The hummingbird has now come out ahead twice with readers
who never saw each other's reports: as the concept two of three kept in round two, and as the best picture of round
three. Today's character, Hyper, is still the recommendation of round one and the thing the owner likes. So the
question for real people is narrower than it was: <b>Hyper (A1), the flat hummingbird (D) and the pixel hummingbird</b>,
shown with no explanation and the question "what is this, and would you keep it on your screen?". Everything else
on this page is a record of what was tried.</div>
"""

R3_CRITIQUE = ""
