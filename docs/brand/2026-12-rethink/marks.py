"""The marks of the December 2026 brand rethink, as data.

Every mark is drawn twice on a 16-unit grid (one unit is one pixel of the 16 px menu-bar icon):
a one-colour template (solid shapes, with holes cut by a mask) and a colour glyph for the app
icon. `build.py` turns them into `index.html` and into the files under `marks/`. Nothing here is
used by the product.
"""

# Colours, all from docs/brand/README.md and app/web/src/lib/ui/tokens.css.
VIOLET = "#7C5CFF"
TILE_LIGHT = ("#9077FF", "#6440F2")
TILE_DARK = ("#26262B", "#111113")
INK = "#15151A"  # the visor: the pill surface, --color-pill-bg, a touch lighter
EYE = "#CDBFFF"
DOT_DARK = "#8F74FF"


def palette(dark: bool) -> dict:
    """What a glyph is painted with on the light (violet) and dark tiles."""
    return {
        "body": "#FFFFFF",
        "hole": DOT_DARK if dark else TILE_LIGHT[1],
        "dot": DOT_DARK if dark else "#FFFFFF",
        "rim": DOT_DARK if dark else "none",
        "visor": "#1E1E25" if dark else INK,
    }


def eyes(cx1, cx2, cy, rx, ry, fill):
    return "".join(f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}"/>' for cx in (cx1, cx2))


def smile(x1, x2, y, dip, fill, w):
    mid = (x1 + x2) / 2
    return (f'<path d="M{x1} {y} Q{mid} {y + dip} {x2} {y}" fill="none" stroke="{fill}" '
            f'stroke-width="{w}" stroke-linecap="round"/>')


# ---- A: the character is the brand ------------------------------------------------------------

EGG = "M8 4.4C10.7 4.4 13 7.5 13 10.8C13 13.8 10.8 15.6 8 15.6C5.2 15.6 3 13.8 3 10.8C3 7.5 5.3 4.4 8 4.4Z"


def a1_template():
    # 32 px and up: the visor is cut out and the eyes stay solid inside it, as in the icon.
    solid = f'<circle cx="8" cy="1.7" r="1"/><path d="{EGG}"/>' + eyes(6.6, 9.4, 9, 0.7, 1.2, "currentColor")
    holes = '<rect x="4.4" y="6.7" width="7.2" height="4.6" rx="2.3" fill="#000"/>'
    return solid, holes, True  # True: the eyes are drawn after the mask


def a1_template_16():
    # 16 px: no room for a visor; the body, two eye holes of 2 by 3 px, a 2 px dot.
    solid = '<circle cx="8" cy="1.5" r="1"/><path d="M8 4C11 4 13.5 7.2 13.5 10.6C13.5 14 11.2 16 8 16C4.8 16 2.5 14 2.5 10.6C2.5 7.2 5 4 8 4Z"/>'
    holes = eyes(6, 10, 9.5, 1, 1.5, "#000")
    return solid, holes


def a1_glyph(p):
    return (f'<circle cx="8" cy="1.9" r="0.95" fill="{p["dot"]}"/>'
            f'<path d="{EGG}" fill="{p["body"]}"/>'
            f'<rect x="4.9" y="6.5" width="6.2" height="4.5" rx="2.25" fill="{p["visor"]}"/>'
            + eyes(6.75, 9.25, 8.3, 0.5, 0.9, EYE) + smile(7.3, 8.7, 9.85, 0.45, EYE, 0.26))


def a4_template():
    solid = '<circle cx="8" cy="2.4" r="1.2"/><rect x="1" y="6" width="14" height="8.5" rx="4.25"/>'
    holes = eyes(5.6, 10.4, 10.25, 0.95, 1.65, "#000")
    return solid, holes


def a4_glyph(p):
    return (f'<circle cx="8" cy="2.7" r="1.1" fill="{p["dot"]}"/>'
            f'<rect x="1.2" y="6.1" width="13.6" height="8.2" rx="4.1" fill="{p["body"]}"/>'
            + eyes(5.7, 10.3, 10.2, 0.85, 1.55, INK))


ARCS = "M4.5 11Q5.6 8.6 6.7 11M9.3 11Q10.4 8.6 11.5 11"


def a5_template():
    solid = '<circle cx="8" cy="2.4" r="1.2"/><rect x="1" y="6" width="14" height="8.5" rx="4.25"/>'
    holes = f'<path d="{ARCS}" fill="none" stroke="#000" stroke-width="1.1" stroke-linecap="round"/>'
    return solid, holes


def a5_glyph(p):
    return (f'<circle cx="8" cy="2.7" r="1.1" fill="{p["dot"]}"/>'
            f'<rect x="1.2" y="6.1" width="13.6" height="8.2" rx="4.1" fill="{p["body"]}"/>'
            f'<path d="{ARCS}" fill="none" stroke="{INK}" stroke-width="0.95" stroke-linecap="round"/>')


def a2_template():
    solid = '<rect x="0.5" y="3.5" width="15" height="9" rx="4.5"/>'
    holes = eyes(5.4, 10.6, 7.2, 1.1, 1.5, "#000") + smile(6.8, 9.2, 9.9, 0.9, "#000", 0.8)
    return solid, holes


def a2_glyph(p):
    rim = f' stroke="{p["rim"]}" stroke-width="0.3"' if p["rim"] != "none" else ""
    return (f'<rect x="0.8" y="3.6" width="14.4" height="8.8" rx="4.4" fill="{p["visor"]}"{rim}/>'
            + eyes(5.5, 10.5, 7.45, 0.95, 1.5, EYE) + smile(6.9, 9.1, 9.75, 0.95, EYE, 0.45))


def a3_template():
    solid = '<circle cx="8" cy="3" r="1.5"/><path d="M2 16V12.5a6 6 0 0 1 12 0V16Z"/>'
    holes = eyes(5.8, 10.2, 12, 1, 1.5, "#000")
    return solid, holes


def a3_glyph(p):
    # Rises from the bottom edge of the tile, as the bubble does from the bottom of the screen.
    return (f'<circle cx="8" cy="2.6" r="1.5" fill="{p["dot"]}"/>'
            f'<path d="M1.6 20.6V12.2a6.4 6.4 0 0 1 12.8 0V20.6Z" fill="{p["body"]}"/>'
            f'<rect x="3" y="9.1" width="10" height="6.6" rx="3.3" fill="{p["visor"]}"/>'
            + eyes(6, 10, 12, 0.8, 1.25, EYE) + smile(6.9, 9.1, 14, 0.9, EYE, 0.4))


# ---- B: voice to done -------------------------------------------------------------------------

CHECK = "9.3,8.1 10.9,9.7 13.3,6.5"


def b1_template():
    solid = '<rect x="0.5" y="3.5" width="15" height="9" rx="4.5"/>'
    holes = (f'<polyline points="{CHECK}" fill="none" stroke="#000" stroke-width="1.5" '
             'stroke-linecap="round" stroke-linejoin="round"/>')
    return solid, holes


def b1_glyph(p):
    return (f'<rect x="0.8" y="4" width="14.4" height="8" rx="4" fill="{p["body"]}"/>'
            f'<polyline points="{CHECK}" fill="none" stroke="{p["hole"]}" stroke-width="1.25" '
            'stroke-linecap="round" stroke-linejoin="round"/>')


def b2_template():
    solid = ('<rect x="1" y="0.5" width="14" height="6.5" rx="2.2"/>'
             '<rect x="4" y="8.5" width="8" height="3.5" rx="1.75"/><circle cx="8" cy="14.3" r="1.4"/>')
    return solid, ""


def b2_glyph(p):
    return (f'<rect x="1.6" y="1.2" width="12.8" height="6.2" rx="2" fill="{p["body"]}"/>'
            f'<polyline points="6.4,4.3 7.6,5.5 9.8,3" fill="none" stroke="{p["hole"]}" '
            'stroke-width="0.9" stroke-linecap="round" stroke-linejoin="round"/>'
            f'<rect x="4.2" y="8.7" width="7.6" height="3.3" rx="1.65" fill="{p["body"]}" opacity="0.72"/>'
            f'<circle cx="8" cy="14.2" r="1.25" fill="{p["dot"]}"/>')


def b3_template():
    solid = ('<rect x="1.75" y="1.75" width="12.5" height="12.5" rx="3.5" fill="none" '
             'stroke="currentColor" stroke-width="1.5"/><circle cx="8" cy="8" r="2.2"/>')
    return solid, ""


def b3_glyph(p):
    return (f'<rect x="2.2" y="3.4" width="11.6" height="11.2" rx="2.8" fill="{p["body"]}" opacity="0.38"/>'
            f'<rect x="2.9" y="2.2" width="10.2" height="10.2" rx="2.4" fill="{p["body"]}"/>'
            f'<circle cx="8" cy="7.3" r="1.9" fill="{p["hole"]}"/>')


# ---- C: keep and repair -----------------------------------------------------------------------

BARS = [(6.9, 2.4), (8.4, 4.4), (9.9, 3.0), (11.4, 4.8), (12.9, 2.0)]


def c1_template():
    solid = '<rect x="0.5" y="3.5" width="15" height="9" rx="4.5"/>'
    holes = '<circle cx="4.6" cy="8" r="1.5" fill="#000"/>' + "".join(
        f'<rect x="{x - 0.5}" y="{8 - h / 2}" width="1" height="{h}" rx="0.5" fill="#000"/>'
        for x, h in [(7.5, 3), (9.5, 5), (11.5, 3.6)])
    return solid, holes


def c1_glyph(p):
    return (f'<rect x="0.8" y="4" width="14.4" height="8" rx="4" fill="{p["body"]}"/>'
            f'<circle cx="4.5" cy="8" r="1.4" fill="{p["hole"]}"/>' + "".join(
                f'<rect x="{x - 0.38}" y="{8 - h / 2}" width="0.76" height="{h}" rx="0.38" fill="{p["hole"]}" opacity="0.85"/>'
                for x, h in BARS))


def c2_template():
    solid = '<rect x="0.5" y="3.5" width="15" height="9" rx="4.5"/>'
    holes = ('<circle cx="11" cy="8" r="1.7" fill="#000"/>'
             '<rect x="2.6" y="5.9" width="4" height="1.2" rx="0.6" fill="#000"/>'
             '<rect x="3.8" y="8.9" width="3" height="1.2" rx="0.6" fill="#000"/>')
    return solid, holes


def c2_glyph(p):
    return (f'<rect x="0.8" y="4" width="14.4" height="8" rx="4" fill="{p["body"]}"/>'
            f'<circle cx="10.9" cy="8" r="1.5" fill="{p["hole"]}"/>'
            f'<rect x="2.7" y="6.1" width="3.8" height="1" rx="0.5" fill="{p["hole"]}" opacity="0.5"/>'
            f'<rect x="3.9" y="8.9" width="2.8" height="1" rx="0.5" fill="{p["hole"]}" opacity="0.32"/>')


def c3_template():
    solid = ('<rect x="1" y="2.5" width="11" height="6.5" rx="3.25" fill="none" stroke="currentColor" stroke-width="1"/>'
             '<rect x="3.75" y="6.75" width="11.75" height="6.5" rx="3.25"/>')
    holes = '<circle cx="12.2" cy="10" r="1.4" fill="#000"/>'
    return solid, holes


def c3_glyph(p):
    return (f'<rect x="0.9" y="3.2" width="11.4" height="6.4" rx="3.2" fill="{p["body"]}" opacity="0.38"/>'
            f'<rect x="3.7" y="6.6" width="11.4" height="6.4" rx="3.2" fill="{p["body"]}"/>'
            f'<circle cx="11.9" cy="9.8" r="1.25" fill="{p["hole"]}"/>')


# id, name, one line on the idea, template(), glyph()
MARKS = [
    ("a1", "A1 · Hyper", "The character itself, flat: the body, the visor with two eyes, the small dot above. Redrawn after the critique.", a1_template, a1_glyph),
    ("a4", "A2 · Hyper's face", "The capsule with two tall eyes and the dot above it. Added after the critique.", a4_template, a4_glyph),
    ("a5", "A3 · Hyper, pleased", "The same face with the arc eyes of the character's \"done\" pose.", a5_template, a5_glyph),
    ("b1", "B1 · Done pill", "Today's pill with the dot turned into a tick: said, done.", b1_template, b1_glyph),
    ("c2", "C1 · Speed inside", "Today's pill with the trails moved inside it, so nothing hangs behind.", c2_template, c2_glyph),
    ("a2", "Visor", "Only the face: the dark visor as the pill.", a2_template, a2_glyph),
    ("a3", "Peek", "Hyper rising from the bottom edge of the tile.", a3_template, a3_glyph),
    ("b2", "Dot, pill, card", "One shape growing into a card with the result.", b2_template, b2_glyph),
    ("b3", "The key", "One key with the record dot on it.", b3_template, b3_glyph),
    ("c1", "Listening pill", "The pill while you talk: the dot and the level bars.", c1_template, c1_glyph),
    ("c3", "Echo", "Today's pill with one echo behind it.", c3_template, c3_glyph),
]

# A separate drawing for the 16 px size, where the larger one would not hold.
SMALL = {"a1": a1_template_16}

# Cut after the critique of 11 December 2026, with the reason. Kept as a record.
CUT = {
    "a2": "Without the dot it is a smiley or goggles, and close to another chat app's face; at 16 px the smile goes and two holes are left.",
    "a3": "A round-topped white shape rising from the edge with a drop above it: the sceptic read it as the rude one. The idea of Hyper at the bottom edge is kept for pictures, not for the icon.",
    "b2": "A funnel. A big round thing with smaller things trailing from it breaks this page's own rule.",
    "b3": "A record button: in a menu bar that says \"you are being recorded\".",
    "c1": "Level bars are the motif three direct rivals already use.",
    "c3": "The \"duplicate\" sign, and still one eye with a thing behind it.",
}
