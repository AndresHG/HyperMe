"""Round six of the December 2026 brand rethink: the rocket.

The owner's idea of 14 December 2026: keep HyperMe, turn today's speed pill into a rocket, and
make the character a more refined robot that belongs with the rocket. Redrawn once after two
critiques: the rocket is built from today's capsule at its own proportions, lifted 18 degrees,
with a short nose and two stubby fins, the trail on its axis and an orange exhaust; the menu bar
has its own 16 px drawing; the robot is flatter, has no arms or smile, and each state has one
clear signal. Drawings only, as data; `build.py` puts them on the page and writes them under
`marks/`. Nothing here is used by the product.
"""
import marks as M

TILE = '<rect x="102" y="102" width="820" height="820" rx="185"'
TILT = "rotate(-18 560 512)"
FLAME = "#FF8A3D"

# ---- the mark: today's capsule (x 420 to 774, y 404 to 620, round end r 108) with a nose -----

BODY = ("M528 404L720 404C780 404 828 460 852 512C828 564 780 620 720 620L528 620"
        "C468 620 420 572 420 512C420 452 468 404 528 404Z")
FIN_TOP = "M450 452L410 352L500 352L590 410Z"
FIN_BOT = "M450 572L410 672L500 672L590 614Z"
PORT = (666, 512, 48)
EXHAUST = "M424 478C380 486 344 500 318 512C344 524 380 538 424 546Z"
TRAILS = ('<rect x="190" y="482" width="110" height="20" rx="10"/>', '<rect x="230" y="522" width="70" height="20" rx="10"/>')


def rocket_icon(dark=False):
    tile = ("#26262B", "#111113") if dark else M.TILE_LIGHT
    hole = "#1A1A1F" if dark else M.TILE_LIGHT[1]
    cx, cy, r = PORT
    return (f'<defs><linearGradient id="r6t{int(dark)}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{tile[0]}"/>'
            f'<stop offset="1" stop-color="{tile[1]}"/></linearGradient></defs>{TILE} fill="url(#r6t{int(dark)})"/>'
            f'<g transform="translate(-18 0) {TILT}"><g fill="#FFF" opacity=".4">{TRAILS[0]}{TRAILS[1]}</g><path d="{EXHAUST}" fill="{FLAME}"/>'
            f'<g fill="#FFF"><path d="{FIN_TOP}"/><path d="{FIN_BOT}"/><path d="{BODY}"/></g>'
            f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{hole}"/></g>')


def rocket_template():
    """The menu-bar drawing, made for 16 px: no trail, no exhaust, a porthole at least 3 px wide."""
    cx, cy, _r = PORT
    mask = ('<mask id="m-r6" maskUnits="userSpaceOnUse" x="-4" y="-4" width="24" height="24">'
            f'<rect x="-4" y="-4" width="24" height="24" fill="#fff"/><g transform="translate(-9.7 -7.36) scale(0.0302) {TILT}">'
            f'<circle cx="{cx}" cy="{cy}" r="58" fill="#000"/></g></mask>')
    body = (f'<g fill="currentColor" mask="url(#m-r6)"><g transform="translate(-9.7 -7.36) scale(0.0302) {TILT}">'
            f'<path d="{FIN_TOP}"/><path d="{FIN_BOT}"/><path d="{BODY}"/></g></g>')
    return mask, body


# ---- the character: Hyper as a flatter robot with a small jet pack ------------------------------

RIM, INK, GLOW, SHELL, SHADE = "#5B3FE0", "#17131F", "#B9A6FF", "#F6F3FF", "#DCD3FF"


def _flame(x, y, length):
    return (f'<path d="M{x - 26} {y}C{x - 26} {y + length * 0.55} {x} {y + length} {x} {y + length}C{x} {y + length} {x + 26} {y + length * 0.55} {x + 26} {y}Z" fill="{FLAME}"/>'
            f'<path d="M{x - 11} {y}C{x - 11} {y + length * 0.4} {x} {y + length * 0.6} {x} {y + length * 0.6}C{x} {y + length * 0.6} {x + 11} {y + length * 0.4} {x + 11} {y}Z" fill="#FFE08A"/>')


def robot(state):
    s = state
    lift = {"rest": 70, "listen": 30, "work": 0, "done": -40}[s]
    shadow_w = {"rest": 220, "listen": 200, "work": 170, "done": 140}[s]
    shadow = f'<ellipse cx="512" cy="872" rx="{shadow_w}" ry="24" fill="#000" opacity="0.16"/>'
    pack = (f'<g fill="#8E79F0" stroke="{RIM}" stroke-width="10"><rect x="300" y="540" width="56" height="160" rx="26"/>'
            f'<rect x="668" y="540" width="56" height="160" rx="26"/></g>')
    flame_len = {"rest": 0, "listen": 0, "work": 170, "done": 70}[s]
    flames = (_flame(328, 702, flame_len) + _flame(696, 702, flame_len)) if flame_len else ""
    eye = {"rest": f'<rect x="6.05" y="8.75" width="1.4" height="0.42" rx="0.21" fill="{GLOW}"/><rect x="8.55" y="8.75" width="1.4" height="0.42" rx="0.21" fill="{GLOW}"/>',
           "listen": M.eyes(6.75, 9.25, 8.6, 0.78, 1.3, GLOW),
           "work": M.eyes(6.75, 9.25, 8.8, 0.6, 0.6, GLOW),
           "done": (f'<path d="M6.15 9.1Q6.75 8.3 7.35 9.1M8.65 9.1Q9.25 8.3 9.85 9.1" fill="none" stroke="{GLOW}" stroke-width="0.32" stroke-linecap="round"/>')}[s]
    ear_fill = FLAME if s == "listen" else "#8E79F0"
    antenna = FLAME if s in ("listen", "work") else GLOW
    lean = ' transform="rotate(-16 512 700)"' if s == "work" else ""
    head = (f'<g transform="translate(192 120) scale(40)"><line x1="8" y1="2.8" x2="8" y2="4.6" stroke="{RIM}" stroke-width="0.25"/>'
            f'<circle cx="8" cy="2.3" r="0.75" fill="{antenna}" stroke="{RIM}" stroke-width="0.25"/>'
            f'<path d="{M.EGG}" fill="{SHELL}" stroke="{RIM}" stroke-width="0.25"/>'
            f'<path d="M3.6 12.2C4.6 14.6 6.4 15.4 8 15.4C9.6 15.4 11.4 14.6 12.4 12.2C11.2 13.6 9.6 14.2 8 14.2C6.4 14.2 4.8 13.6 3.6 12.2Z" fill="{SHADE}"/>'
            f'<rect x="4.7" y="6.4" width="6.6" height="4.7" rx="2.35" fill="{INK}"/>'
            f'<path d="M5.5 7.1C6.4 6.85 7.3 6.85 8.2 7" fill="none" stroke="#fff" stroke-width="0.22" stroke-linecap="round" opacity="0.35"/>{eye}</g>')
    ears = f'<g fill="{ear_fill}" stroke="{RIM}" stroke-width="10"><circle cx="318" cy="470" r="34"/><circle cx="706" cy="470" r="34"/></g>'
    return f'{shadow}<g transform="translate(0 {lift})"><g{lean}>{flames}{pack}{ears}{head}</g></g>'


STATES = [("rest", "resting: on the ground, eyes low"), ("listen", "listening: still, eyes wide, ears lit"),
          ("work", "working: jets full, leaning in"), ("done", "done: up, a short burst")]
