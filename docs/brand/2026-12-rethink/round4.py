"""Round four of the December 2026 brand rethink: characters that come with a story.

Three companions taken from old stories, not from a shape: the factotum of the opera (I), the
genie of the lamp (J) and a visitor from another planet (K), and one small sketch for the
messenger. Drawings only, as data; `build.py` puts them on the page and writes
them under `marks/`. Nothing here is used by the product.
"""
import round2 as R

TILE = R.TILE
FIT = "translate(-1.99 -1.99) scale(0.01942)"  # the 1024 drawing onto the 16-unit grid
MIRROR = 'transform="translate(1024 0) scale(-1 1)"'


def _template(mid, solid, holes=""):
    if not holes:
        return "", f'<g fill="currentColor" transform="{FIT}">{solid}</g>'
    return R._mask(mid, f'<g fill="#000">{holes}</g>'), f'<g fill="currentColor" transform="{FIT}" mask="url(#m-{mid})">{solid}</g>'


# ---- I: the factotum, as an opera poster --------------------------------------------------------

I_HAT = ('<g transform="rotate(-9 512 400)"><rect x="362" y="218" width="300" height="190" rx="30"/>'
         '<ellipse cx="512" cy="408" rx="330" ry="58"/></g>')
I_BAND = '<g transform="rotate(-9 512 400)"><rect x="362" y="330" width="300" height="34"/></g>'
I_TASH = ("M512 640C470 596 392 590 340 640C306 672 262 668 236 628C238 690 290 730 350 716"
          "C420 700 470 690 512 700Z")
I_EYES = '<ellipse cx="436" cy="540" rx="27" ry="40"/><ellipse cx="588" cy="540" rx="27" ry="40"/>'


def _tash():
    return f'<path d="{I_TASH}"/><path d="{I_TASH}" {MIRROR}/>'


def i_icon():
    return (f'{TILE} fill="#C22B1F"/><g fill="#17100E">{I_HAT}</g><g fill="#F0B63A">{I_BAND}</g>'
            f'<g fill="#F6E9CF">{I_EYES}{_tash()}</g>')


def i_template():
    return _template("i1", I_HAT + _tash() + I_EYES)


# ---- J: the genie, soft and lit, gold on a night sky ---------------------------------------------

J_LAMP = ("M300 722C300 668 410 644 530 644C640 644 708 672 708 722C708 772 624 800 504 800C384 800 300 772 300 722Z"
          "M346 708C262 700 206 664 168 606C232 626 300 644 372 660Z"
          "M462 648C462 598 578 598 578 648ZM420 796L590 796L628 856L382 856Z")
J_HANDLE = '<circle cx="742" cy="704" r="52" fill="none" stroke-width="30"/>'
J_KNOB = '<circle cx="520" cy="590" r="20"/>'
# Redrawn after the critique: a smaller head, and a tail that visibly leaves the spout.
J_SMOKE = "M168 606C150 520 250 500 330 470C320 440 316 400 320 370C330 270 410 210 500 210C600 210 670 280 670 370C670 460 600 530 500 530C450 530 410 515 380 492C310 520 220 540 168 606Z"
J_EYES = '<ellipse cx="455" cy="365" rx="22" ry="36"/><ellipse cx="545" cy="365" rx="22" ry="36"/>'


def j_icon():
    defs = ('<defs><linearGradient id="j-sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#151A4A"/><stop offset="1" stop-color="#3A1B6B"/></linearGradient>'
            '<linearGradient id="j-gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFE08A"/><stop offset="0.55" stop-color="#F2A93B"/><stop offset="1" stop-color="#B8691C"/></linearGradient>'
            '<radialGradient id="j-smoke" cx="0.45" cy="0.3" r="0.8"><stop offset="0" stop-color="#E9FBFF"/><stop offset="0.6" stop-color="#8FDDF5"/><stop offset="1" stop-color="#6E8BEA"/></radialGradient></defs>')
    stars = "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#FFF3C4" opacity="0.8"/>' for x, y, r in ((210, 250, 7), (820, 210, 9), (840, 520, 6), (250, 830, 6), (170, 420, 4)))
    return (f'{defs}{TILE} fill="url(#j-sky)"/>{stars}<path d="{J_SMOKE}" fill="url(#j-smoke)"/>'
            f'<ellipse cx="450" cy="275" rx="56" ry="28" fill="#fff" opacity="0.35"/><g fill="#1B1E55">{J_EYES}</g>'
            f'<g fill="url(#j-gold)" stroke="url(#j-gold)"><path d="{J_LAMP}" stroke="none"/>{J_HANDLE}<g stroke="none">{J_KNOB}</g></g>'
            f'<path d="M340 700C400 676 520 670 640 690" fill="none" stroke="#FFF3C4" stroke-width="12" stroke-linecap="round" opacity="0.6"/>')


def j_template():
    # After the critique the menu-bar drawing is the lamp alone.
    return _template("j1", f'<path d="{J_LAMP}"/><g stroke="currentColor">{J_HANDLE}</g>{J_KNOB}')


# ---- K: the visitor, retro and flat, with a thick outline ----------------------------------------
# Redrawn after the critique: no letter in the beam, a short beam, a tilted craft so it is not a
# hat, a pilot you can see, and off the violet and yellow.

K_TILT = 'transform="rotate(-9 512 500)"'
K_SAUCER = '<ellipse cx="512" cy="520" rx="330" ry="92"/>'
K_DOME = "M332 500C332 190 692 190 692 500Z"
K_PILOT = '<ellipse cx="512" cy="410" rx="118" ry="112"/>'
K_EYES = '<ellipse cx="468" cy="392" rx="27" ry="42"/><ellipse cx="556" cy="392" rx="27" ry="42"/>'
K_BEAM = "M440 600L584 600L650 800L374 800Z"


def k_icon():
    line = "#0B1B2B"
    lights = "".join(f'<circle cx="{x}" cy="{y}" r="17" fill="#FF6B4A"/>' for x, y in ((300, 536), (406, 566), (512, 576), (618, 566), (724, 536)))
    stars = "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#F7F1DE"/>' for x, y, r in ((200, 230, 8), (810, 250, 10), (790, 700, 6), (220, 760, 6), (700, 170, 5)))
    return (f'{TILE} fill="#12324A"/>{stars}<g {K_TILT}><path d="{K_BEAM}" fill="#BFF3E0" opacity="0.6"/>'
            f'<g stroke="{line}" stroke-width="16"><path d="{K_DOME}" fill="#8CF0C2"/><g fill="#F4F0FF">{K_PILOT}</g><g fill="#F7F1DE">{K_SAUCER}</g></g>'
            f'<g fill="{line}">{K_EYES}</g>{lights}</g>')


def k_template():
    solid = f'<g {K_TILT}><path d="{K_DOME}"/>{K_SAUCER}<path d="{K_BEAM}" opacity="0.5"/></g>'
    return _template("k1", solid, f'<g {K_TILT}>{K_EYES}</g>')


# ---- a sketch for the family of names the owner likes: the messenger's wing ---------------------
# (A bow tie for the butler was drawn and cut after the critique.)

def messenger_icon():
    # Redrawn after the critique: three clean feathers from one root, all pointing the same way.
    feathers = ("M250 720Q400 330 810 280Q610 520 250 720Z", "M250 720Q500 450 790 470Q570 650 250 720Z",
                "M250 720Q470 590 700 640Q490 760 250 720Z")
    return f'{TILE} fill="#1E4FD6"/><g fill="#FFD25A">' + "".join(f'<path d="{d}"/>' for d in feathers) + '</g>'


# id, name, style, icon(), template()
MARKS = [
    ("i1", "I · The factotum", "an opera poster: black, cream and gold on red", i_icon, i_template),
    ("j1", "J · The genie", "soft and lit: gold and pale blue on a night sky", j_icon, j_template),
    ("k1", "K · The visitor", "retro and flat, thick outline, on violet-blue", k_icon, k_template),
]
SKETCHES = [("messenger", "The messenger: a wing", messenger_icon)]
