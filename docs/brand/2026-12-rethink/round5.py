"""Round five of the December 2026 brand rethink: two companions as the character in the bubble.

The factotum and the genie of round four, each drawn as a small character with some volume in
the four states the bubble has today: resting, listening, working, done. Redrawn once after the
critique: the states are poses and not badges (only "done" keeps its tick), the factotum's hat
is smaller and lit like the body, and the genie is lavender, larger than its lamp, with hands.
Drawings only, as data; `build.py` puts them on the page and writes them under `marks/`. Still
pictures: the real thing would move. Nothing here is used by the product.
"""
import round4 as R4

STATES = [("rest", "resting"), ("listen", "listening"), ("work", "working"), ("done", "done")]
GOLD = "#F0B63A"


def _tick(x, y):
    return (f'<circle cx="{x}" cy="{y}" r="66" fill="#2FB36B"/><path d="M{x - 30} {y + 2}L{x - 7} {y + 25}L{x + 32} {y - 21}" fill="none" '
            'stroke="#fff" stroke-width="18" stroke-linecap="round" stroke-linejoin="round"/>')


def _happy(cx, cy, w, colour):
    return f'<path d="M{cx - w} {cy + 14}Q{cx} {cy - 40} {cx + w} {cy + 14}" fill="none" stroke="{colour}" stroke-width="20" stroke-linecap="round"/>'


# ---- the factotum: the icon's hat, eyes and moustache, on a round red body ----------------------

def figaro(state):
    s = state
    defs = (f'<defs><radialGradient id="fb-{s}" cx="0.36" cy="0.3" r="0.85"><stop offset="0" stop-color="#F0604F"/><stop offset="0.6" stop-color="#C22B1F"/>'
            f'<stop offset="1" stop-color="#8E1A12"/></radialGradient><linearGradient id="fh-{s}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#4A3A34"/>'
            '<stop offset="1" stop-color="#120C0A"/></linearGradient></defs>')
    small = "translate(512 400) scale(0.72) translate(-512 -400)"
    hat_tf = {"rest": "translate(0 -34)", "listen": "translate(-30 -112) rotate(-16 512 400)", "work": "translate(0 30) rotate(9 512 400)",
              "done": "translate(150 -150) rotate(30 512 400)"}[s]
    cream = "#F6E9CF"
    eyes = {"rest": R4.I_EYES,
            "listen": '<ellipse cx="436" cy="520" rx="36" ry="56"/><ellipse cx="588" cy="520" rx="36" ry="56"/>',
            "work": '<rect x="404" y="530" width="64" height="24" rx="12"/><rect x="556" y="530" width="64" height="24" rx="12"/>',
            "done": _happy(436, 540, 32, cream) + _happy(588, 540, 32, cream)}[s]
    body_tf = {"rest": "", "listen": ' transform="translate(512 850) scale(0.96 1.07) translate(-512 -850)"',
               "work": ' transform="translate(512 850) skewX(-9) scale(1.04 0.94) translate(-512 -850)"', "done": ""}[s]
    brim_shadow = '' if s in ("listen", "done") else '<ellipse cx="512" cy="404" rx="150" ry="30" fill="#000" opacity="0.22"/>'
    tash = (f'<g fill="#D2B98C" transform="translate(0 12)">{R4._tash()}</g><g fill="{cream}">{R4._tash()}<ellipse cx="512" cy="668" rx="26" ry="30"/></g>')
    return (f'{defs}<ellipse cx="512" cy="872" rx="210" ry="26" fill="#000" opacity="0.16"/><g{body_tf}><circle cx="512" cy="600" r="255" fill="url(#fb-{s})"/>'
            f'<ellipse cx="420" cy="470" rx="90" ry="46" fill="#fff" opacity="0.14" transform="rotate(-28 420 470)"/>{brim_shadow}'
            f'<g fill="{cream}">{eyes}</g>{tash}'
            f'<g transform="{hat_tf} {small}"><g fill="url(#fh-{s})">{R4.I_HAT}</g><g fill="{GOLD}">{R4.I_BAND}</g></g></g>'
            + (_tick(790, 770) if s == "done" else ""))


# ---- the genie: asleep in the lamp, then out of it ----------------------------------------------

LAMP_FIT = "translate(512 800) scale(0.8) translate(-512 -800)"   # the spout tip lands on 237, 645
J_BODY = ("M237 645C215 540 300 520 372 486C345 450 330 405 330 360C330 250 415 170 520 170C625 170 710 250 710 360"
          "C710 470 625 550 520 550C480 550 443 538 412 518C340 550 280 580 237 645Z")
J_WISP = "M237 645C214 608 258 592 254 552C282 584 272 620 237 645Z"


def genie(state):
    s = state
    rim, ink = "#6A4FE0", "#1F1650"
    defs = (f'<defs><linearGradient id="gg-{s}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFE08A"/><stop offset="0.55" stop-color="#F2A93B"/>'
            f'<stop offset="1" stop-color="#B8691C"/></linearGradient><radialGradient id="gs-{s}" cx="0.4" cy="0.28" r="0.9"><stop offset="0" stop-color="#FFFFFF"/>'
            '<stop offset="0.55" stop-color="#D5C8FF"/><stop offset="1" stop-color="#8E73EE"/></radialGradient></defs>')
    lamp = (f'<g transform="{LAMP_FIT}"><g fill="url(#gg-{s})" stroke="url(#gg-{s})"><path d="{R4.J_LAMP}" stroke="none"/>{R4.J_HANDLE}<g stroke="none">{R4.J_KNOB}</g></g></g>')
    shadow = '<ellipse cx="512" cy="850" rx="190" ry="22" fill="#000" opacity="0.16"/>'
    skin = f'fill="url(#gs-{s})" stroke="{rim}" stroke-width="10" stroke-linejoin="round"'
    if s == "rest":
        return (f'{defs}<g transform="translate(0 -150)">{shadow}<path d="{J_WISP}" {skin}/>{lamp}'
                f'<g fill="{rim}" font-family="system-ui, sans-serif" font-weight="700"><text x="300" y="520" font-size="70">z</text><text x="356" y="440" font-size="96">z</text></g></g>')
    hand = lambda x, y, r=0: f'<ellipse cx="{x}" cy="{y}" rx="40" ry="52" transform="rotate({r} {x} {y})" {skin}/>'
    eyes = {"listen": '<ellipse cx="480" cy="350" rx="30" ry="48"/><ellipse cx="590" cy="350" rx="30" ry="48"/>',
            "work": '<ellipse cx="452" cy="400" rx="26" ry="30"/><ellipse cx="552" cy="400" rx="26" ry="30"/>',
            "done": _happy(470, 360, 34, ink) + _happy(572, 360, 34, ink)}[s]
    eyes = f'<g fill="{ink}">{eyes}</g>'
    if s == "listen":   # leaning in, one hand cupped at the side of the head
        pose = f'<g transform="rotate(9 237 645)"><path d="{J_BODY}" {skin}/>{eyes}{hand(742, 330, 18)}</g>'
    elif s == "work":   # bent low over the lamp, both hands down at it
        pose = (f'<g transform="translate(237 645) scale(1 0.8) skewX(-16) translate(-237 -645)"><path d="{J_BODY}" {skin}/>{eyes}</g>'
                + hand(560, 640, -30) + hand(690, 610, 30))
    else:               # both hands up
        pose = f'<path d="{J_BODY}" {skin}/>{eyes}{hand(286, 310, -24)}{hand(756, 310, 24)}'
    return f'{defs}{shadow}{pose}{lamp}' + (_tick(800, 520) if s == "done" else "")


CHARACTERS = [("figaro", "The factotum", figaro), ("genie", "The genie", genie)]
