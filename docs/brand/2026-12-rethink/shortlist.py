"""The shortlist of 11 December 2026: four finalists side by side at their real sizes.

One new drawing, today's Hyper with a lamp to live in; everything else is a drawing from an
earlier round. Drawings and text only, as data; `build.py` puts them on the page and writes the
new drawing under `marks/`. Nothing here is used by the product.
"""
import marks as M
import round4 as R4
import round5 as R5

RIM = "#6A4FE0"


def _lamp(uid):
    return (f'<defs><linearGradient id="sl-g-{uid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFE08A"/><stop offset="0.55" stop-color="#F2A93B"/>'
            f'<stop offset="1" stop-color="#B8691C"/></linearGradient><radialGradient id="sl-b-{uid}" cx="0.4" cy="0.25" r="0.9"><stop offset="0" stop-color="#FFFFFF"/>'
            f'<stop offset="0.6" stop-color="#E6DEFF"/><stop offset="1" stop-color="#A994F5"/></radialGradient></defs>',
            f'<g transform="{R5.LAMP_FIT}"><g fill="url(#sl-g-{uid})" stroke="url(#sl-g-{uid})"><path d="{R4.J_LAMP}" stroke="none"/>{R4.J_HANDLE}'
            f'<g stroke="none">{R4.J_KNOB}</g></g></g>')


def hyper_lamp(state, uid=None):
    """Today's Hyper (the egg body, the visor with two eyes, the dot above) rising from a lamp."""
    uid = uid or state
    defs, lamp = _lamp(uid)
    skin = f'fill="url(#sl-b-{uid})" stroke="{RIM}"'
    shadow = '<ellipse cx="512" cy="850" rx="190" ry="22" fill="#000" opacity="0.16"/>'
    if state == "rest":
        return (f'{defs}<g transform="translate(0 -150)">{shadow}<path d="{R5.J_WISP}" {skin} stroke-width="10" stroke-linejoin="round"/>{lamp}'
                f'<g fill="{RIM}" font-family="system-ui, sans-serif" font-weight="700"><text x="300" y="520" font-size="70">z</text><text x="356" y="440" font-size="96">z</text></g></g>')
    tilt = ' transform="rotate(8 237 645)"' if state == "listen" else ""
    eye = M.eyes(6.75, 9.25, 8.6, 0.7, 1.2, "#B9A6FF") if state == "listen" else M.eyes(6.75, 9.25, 8.6, 0.55, 0.95, "#B9A6FF")
    head = (f'<g transform="translate(250 70) scale(34)"><circle cx="8" cy="1.9" r="0.95" fill="#B9A6FF" stroke="{RIM}" stroke-width="0.2"/>'
            f'<path d="{M.EGG}" {skin} stroke-width="0.3"/><rect x="4.9" y="6.5" width="6.2" height="4.5" rx="2.25" fill="#17131F"/>{eye}</g>')
    tail = f'<path d="M237 645C220 570 300 548 392 500L470 592C380 590 290 600 237 645Z" {skin} stroke-width="10" stroke-linejoin="round"/>'
    return f'{defs}{shadow}<g{tilt}>{tail}{head}</g>{lamp}'


def hyper_lamp_icon():
    return (f'<defs><linearGradient id="sl-tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2A2350"/><stop offset="1" stop-color="#15122B"/></linearGradient></defs>'
            f'{R4.TILE} fill="url(#sl-tile)"/><g transform="translate(512 512) scale(0.86) translate(-512 -500)">{hyper_lamp("out", "icon")}</g>')


INTRO = """
<h2 id="shortlist">The shortlist, side by side</h2>
<p class="lede">Added on 11 December 2026 after five rounds; the rocket of round six (14 December) joined it. The owner settled one thing: <b>the program stays
HyperMe</b>. What is open is the logo, and whether the character changes and what it is called aloud. These are the
finalists he has liked or that readers kept, each at its real sizes: in the menu bar, as the app icon, and in the bubble.
Hyper with a lamp was drawn for this list; the rest are from the rounds below.</p>
"""

AFTER = """
<div class="box rec"><b>The recommendation, unchanged in its core.</b> Keep the name HyperMe. Take <b>A1</b>, the
character itself, as the logo: it is the one mark that survived four outside readings in round one, and it follows
the character whatever is decided about it. Keep Hyper, and if the story of the genie appeals, give Hyper the lamp
as a home and a resting state, which changes little and adds a story. Choose the name said aloud by measuring, not
by taste (the spoken-name card). The factotum and the hummingbird stay as alternatives the owner likes. The rocket is the closest new mark to today's icon; both
its readers asked for rework, and the redrawn one is shown here.</div>
<div class="box"><b>Limits.</b> Hyper with the lamp, and the redrawn rocket and jet-pack Hyper, have not been read by anyone fresh. The hummingbird
was never drawn as a character with states. Nothing is shown moving, in the round bubble, or on a dark desktop.
No real person has seen any of these.</div>
"""

# key, title, what it is, menu-bar symbol, icon symbols, bubble symbols (or None), note
ROWS = [
    ("a1", "Hyper as it is (A1)", "Round one's recommendation: today's character, drawn flat, is the logo.",
     "a1", ("i0-a1", "i1-a1"), None, "Changes nothing about the character or its name."),
    ("lamp", "Hyper with a lamp", "New: the same Hyper, with the genie's lamp as its home. At rest only the lamp shows.",
     "j1", ("i0-hl",), ("c-hl-rest", "c-hl-listen", "c-hl-out"), "The menu bar would show the lamp, or stay with A1's Hyper."),
    ("figaro", "The factotum", "Round four and five: a new character with a hat and a moustache, called Fígaro.",
     "i1", ("i0-i1",), ("c-figaro-rest", "c-figaro-listen", "c-figaro-done"), "Replaces Hyper. Two readers against the picture; the name is crowded on GitHub."),
    ("rocket", "The rocket (round six)", "Today's pill turned into a rocket; Hyper refined, with a jet pack. Name stays Hyper.",
     "r6", ("i0-r6", "i1-r6"), ("c-r6-rest", "c-r6-listen", "c-r6-work"), "Closest to today: the same pill, white and violet, and the same Hyper."),
    ("bird", "The hummingbird", "Rounds two and three: ahead twice with readers, flat and in pixels.",
     "d1", ("i0-d1", "i0-px-bird"), None, "Replaces Hyper. Never drawn as a character with states."),
]
