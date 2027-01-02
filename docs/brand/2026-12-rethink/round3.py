"""Round three of the December 2026 brand rethink: wilder styles, drawn by us.

Three subjects (Hyper the character, the hummingbird of round two, and a new abstract living
shape, "the spark") in three hand-made styles: pixel art, ink, and two-colour print. Drawings
only, as data; `build.py` puts them on the page and writes them under `marks/`. Nothing here is
used by the product.
"""
import marks as M
import round2 as R

TILE = R.TILE

# ---- the spark: an abstract living shape, no animal --------------------------------------------

SPARK = "M610 170C640 260 600 300 660 380C740 470 790 520 790 610C790 765 670 850 512 850C354 850 234 765 234 610C234 450 400 400 480 300C520 250 560 220 610 170Z"
SPARK_TALL = "M512 120C560 300 760 430 760 620C760 770 650 850 512 850C374 850 264 770 264 620C264 430 464 300 512 120Z"
SPARK_EYES = '<ellipse cx="440" cy="620" rx="34" ry="54"/><ellipse cx="600" cy="620" rx="34" ry="54"/>'
SPARK_EYES_WIDE = '<ellipse cx="436" cy="610" rx="42" ry="66"/><ellipse cx="596" cy="610" rx="42" ry="66"/>'
SPARK_FIT = "translate(-3.86 -3.9) scale(0.0227)"


def spark_icon(pose="rest"):
    # Redrawn after the critique: flat, no gloss; a tip that flicks to one side; listening is its own shape.
    tf = ' transform="translate(512 850) skewX(-24) scale(1.14 0.78) translate(-512 -850)"' if pose == "fast" else ""
    path, eyes = (SPARK_TALL, SPARK_EYES_WIDE) if pose == "listen" else (SPARK, SPARK_EYES)
    return (f'{TILE} fill="#2A1033"/><g{tf}><path d="{path}" fill="#FF8A3D"/>'
            f'<path d="M270 700C330 800 430 850 512 850C594 850 694 800 754 700C700 760 610 790 512 790C414 790 324 760 270 700Z" fill="#F0503C"/>'
            f'<g fill="#2A1033">{eyes}</g></g>')


def spark_template():
    mask = R._mask("s1", f'<g fill="#000">{SPARK_EYES_WIDE}</g>')
    return mask, f'<g fill="currentColor" transform="{SPARK_FIT}"><path d="{SPARK}" mask="url(#m-s1)"/></g>'


# ---- pixel art: sixteen by sixteen, which is the menu-bar icon itself ---------------------------

PIXELS = {
    "hyper": ([".......dd.......", ".......dd.......", "................", ".....bbbbbb.....",
               "....bbbbbbbb....", "...bbbbbbbbbb...", "...bvvvvvvvvb...", "...bvevvvvevb...",
               "...bvevvvvevb...", "...bvvvvvvvvb...", "...bbbbbbbbbb...", "...bbbbbbbbbb...",
               "....bbbbbbbb....", "....bbbbbbbb....", ".....bbbbbb.....", "................"],
              {"b": "#F4F0FF", "v": "#17131F", "e": "#B9A6FF", "d": "#B9A6FF"}, "#5B3FE0", "bde"),
    "bird": (["................", "w...............", "www.............", ".wwww...........",
              "..wwwww.ggg.....", "...wwwwgggggkk..", "....wwwgegggkkkk", ".....wggggg.....",
              "......gcccg.....", "......gccg......", ".....ggggg......", ".....gggg.......",
              ".....ggg........", "....ggg.........", "....gg..........", "....g..........."],
             {"w": "#0E8F7E", "g": "#19B38A", "c": "#FF6B4A", "k": "#7FD9BE", "e": "#0F2F2B"}, "#0F2F2B", "wgck"),
    "spark": (["................", "..........s.....", ".........ss.....", "........sss.....",
               ".......sssss....", ".....ssssssss...", "....sssssssss...", "...sssssssssss..",
               "...sssssssssss..", "..sssesssssess..", "..sssesssssess..", "..ssssssssssss..",
               "..ssssssssssss..", "...ssssssssss...", "....ssssssss....", "......ssss......"],
              {"s": "#FF9A4D", "e": "#2A0F2E"}, "#2A1033", "s"),
}


def _px(rows, paint):
    return "".join(f'<rect x="{x}" y="{y}" width="1.02" height="1.02" fill="{paint(c)}"/>'
                   for y, row in enumerate(rows) for x, c in enumerate(row) if paint(c))


def pixel_icon(key):
    rows, colours, tile, _solid = PIXELS[key]
    return (f'{TILE} fill="{tile}"/><g transform="translate(192 192) scale(40)" shape-rendering="crispEdges">'
            + _px(rows, lambda c: colours.get(c)) + '</g>')


def pixel_template(key):
    rows, _colours, _tile, solid = PIXELS[key]
    return "", '<g shape-rendering="crispEdges">' + _px(rows, lambda c: "currentColor" if c in solid else None) + '</g>'


# ---- the three subjects as plain shapes, for the ink and print styles ---------------------------

def _hyper(body, visor, eye, dot):
    return (f'<g transform="translate(144 150) scale(46)"><circle cx="8" cy="1.9" r="0.95" fill="{dot}"/>'
            f'<path d="{M.EGG}" fill="{body}"/><rect x="4.9" y="6.5" width="6.2" height="4.5" rx="2.25" fill="{visor}"/>'
            + M.eyes(6.75, 9.25, 8.6, 0.55, 0.95, eye) + '</g>')


def _bird(body, wing, back, throat, beak):
    return ('<g transform="translate(168 156) scale(43)">'
            f'<path d="{R.D_WING_BACK}" fill="{back}"/><path d="{R.D_BODY}" fill="{body}"/><circle cx="9.2" cy="5" r="2.2" fill="{body}"/>'
            f'<path d="{R.D_THROAT}" fill="{throat}"/><path d="{R.D_WING}" fill="{wing}"/><path d="{R.D_BEAK}" fill="{beak}"/></g>')


def _spark(body, eye):
    return f'<path d="{SPARK}" fill="{body}"/><g fill="{eye}">{SPARK_EYES}</g>'


# ---- ink: black on paper, rough edges, a grey wash, one red seal --------------------------------

def ink_icon(key):
    f = (f'<defs><filter id="ink-{key}" x="-10%" y="-10%" width="120%" height="120%"><feTurbulence type="fractalNoise" baseFrequency="0.018" numOctaves="3" seed="7"/>'
         f'<feDisplacementMap in="SourceGraphic" scale="34"/></filter>'
         f'<filter id="wash-{key}" x="-20%" y="-20%" width="140%" height="140%"><feTurbulence type="fractalNoise" baseFrequency="0.012" numOctaves="2" seed="3"/>'
         f'<feDisplacementMap in="SourceGraphic" scale="70"/><feGaussianBlur stdDeviation="9"/></filter></defs>')
    ink, paper = "#1B1A18", "#EFE7D6"
    shape = {"hyper": _hyper(ink, paper, ink, ink), "bird": _bird(ink, ink, "#8E8A82", paper, ink), "spark": _spark(ink, paper)}[key]
    wash = {"hyper": _hyper("#1B1A18", "none", "none", "none"), "bird": _bird(ink, ink, ink, ink, "none"), "spark": _spark(ink, "none")}[key]
    return (f'{f}{TILE} fill="{paper}"/><g opacity="0.16" transform="translate(26 30)" filter="url(#wash-{key})">{wash}</g>'
            f'<g filter="url(#ink-{key})">{shape}</g>'
)


# ---- print: two inks that do not quite line up, and grain ---------------------------------------

def print_icon(key):
    pink, blue = "#FF4FA8", "#1B6FD1"
    f = (f'<defs><filter id="gr-{key}"><feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves="2" seed="11" result="n"/>'
         '<feColorMatrix in="n" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  4 0 0 0 -2.5" result="s"/>'
         '<feComposite in="SourceGraphic" in2="s" operator="out"/></filter></defs>')
    first = {"hyper": _hyper(pink, "none", "none", pink), "bird": _bird(pink, "none", pink, "none", "none"), "spark": _spark(pink, "none")}[key]
    second = {"hyper": _hyper("none", blue, "#F3EEE4", "none"), "bird": _bird("none", blue, "none", blue, blue), "spark": _spark("none", blue)}[key]
    outline = {"hyper": f'<g transform="translate(144 150) scale(46)"><path d="{M.EGG}" fill="none" stroke="{blue}" stroke-width="0.22"/></g>',
               "bird": "", "spark": f'<path d="{SPARK}" fill="none" stroke="{blue}" stroke-width="10"/>'}[key]
    return (f'{f}{TILE} fill="#F3EEE4"/><g filter="url(#gr-{key})"><g>{first}</g>'
            f'<g transform="translate(16 12)" style="mix-blend-mode:multiply">{second}{outline}</g></g>')


SUBJECTS = [("hyper", "Hyper, today's character"), ("bird", "The hummingbird"), ("spark", "The living shape")]
STYLES = [("px", "Pixel art", pixel_icon), ("ink", "Ink", ink_icon), ("print", "Two-colour print", print_icon)]
# After the critique: ink and print are kept for the hummingbird only, and only for pictures.
KEPT = {"px": ("hyper", "bird", "spark"), "ink": ("bird",), "print": ("bird",)}
POSES = [("rest", "resting"), ("listen", "listening"), ("fast", "working, fast")]
