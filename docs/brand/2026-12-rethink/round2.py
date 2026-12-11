"""Round two of the December 2026 brand rethink: four concepts that do not start from today's
pill, violet or character, each drawn in a different style. Drawings only, as data.

Every concept has an app icon (drawn on a 1024 square, with its own tile and colours) and a
one-colour template for the menu bar (the same geometry, fitted to the 16-unit grid). `build.py`
puts them on the page and writes them under `marks/`. Nothing here is used by the product.
"""

TILE = '<rect x="102" y="102" width="820" height="820" rx="185"'


def _mask(mid, holes):
    return (f'<mask id="m-{mid}" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024">'
            f'<rect width="1024" height="1024" fill="#fff"/>{holes}</mask>')


# ---- D: the hummingbird, flat and geometric ----------------------------------------------------
# Redrawn after the critique: designed on the 16-unit grid first (a compact hovering pose, a
# thick beak, one bold wing) and scaled up for the icon.

D_WING_BACK = "M8.6 6.6C7.6 4 7.4 1.8 8 0.4C10 2 10.6 4.4 10 6.4Z"
D_WING = "M7.6 7.4C5.2 6.6 2.6 4.2 0.8 0.8C4.6 1.2 7.6 3.4 9 6.4Z"
D_BODY = "M7.2 5.2C5.8 8 5.6 11.6 6.4 15.6C9 13.6 11 10 11.3 6.2Z"
D_BEAK = "M11 4.2L15.6 3.4L15.6 4.6L11 5.9Z"
D_THROAT = "M7.6 6.6C8.8 7.6 10.4 7.4 11.2 6.4C11.2 8.2 10.4 9.8 9 10.8C7.8 9.6 7.4 8 7.6 6.6Z"


def d_icon(dark=True):
    tile, ink = ("#0F2F2B", "#F6F0E1") if dark else ("#F6F0E1", "#173B36")
    return (f'{TILE} fill="{tile}"/><g transform="translate(168 156) scale(43)">'
            f'<path d="{D_WING_BACK}" fill="#7FD9BE"/><path d="{D_BODY}" fill="#19B38A"/>'
            f'<circle cx="9.2" cy="5" r="2.2" fill="#19B38A"/><path d="{D_THROAT}" fill="#FF6B4A"/>'
            f'<path d="{D_WING}" fill="#0E8F7E"/><path d="M11 4.3L15.8 3.5L15.8 4.1L11 5.8Z" fill="{ink}"/>'
            f'<circle cx="9.8" cy="4.6" r="0.42" fill="{ink}"/></g>')


def d_template():
    mask = ('<mask id="m-d1" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16"><rect width="16" height="16" fill="#fff"/>'
            f'<path d="{D_WING}" fill="none" stroke="#000" stroke-width="0.9"/><circle cx="9.8" cy="4.6" r="0.6" fill="#000"/></mask>')
    solid = (f'<g mask="url(#m-d1)"><path d="{D_BODY}"/><circle cx="9.2" cy="5" r="2.2"/><path d="{D_BEAK}"/><path d="{D_WING}"/></g>')
    return mask, f'<g fill="currentColor">{solid}</g>'


# ---- E: the working dog, in three styles (soft 3D, flat, one line) -----------------------------

E_EAR_L = "M318 500C264 400 259 320 266 300C294 255 334 236 382 240C424 300 444 370 440 440Z"
E_FLAP_L = "M382 240C334 235 284 262 266 300C272 345 282 375 296 392C334 350 369 300 382 240Z"
E_EAR_R = "M706 500C760 400 765 320 758 300C730 255 690 236 642 240C600 300 580 370 584 440Z"
E_FLAP = "M642 240C690 235 740 262 758 300C752 345 742 375 728 392C690 350 655 300 642 240Z"
E_BLAZE = "M512 350C525 430 560 500 590 590L434 590C464 500 499 430 512 350Z"
E_NOSE = "M472 620Q512 600 552 620Q548 668 512 680Q476 668 472 620Z"
E_MOUTH = "M512 680V712M512 712Q470 750 432 716M512 712Q554 750 592 716"
E_TONGUE = "M484 730C484 790 540 790 540 730Q512 748 484 730Z"
E_FIT = "translate(-4.93 -4.11) scale(0.0251)"


def e_icon(style="flat"):
    if style == "line":
        s = 'fill="none" stroke="#1E2026" stroke-width="16" stroke-linecap="round" stroke-linejoin="round"'
        return (f'{TILE} fill="#F4EEE2"/><g {s}><path d="{E_EAR_L}"/><path d="{E_EAR_R}"/><path d="M642 240C690 300 715 350 728 392"/><path d="M382 240C334 300 309 350 296 392"/>'
                '<path d="M312 440C250 620 340 805 512 805C684 805 774 620 712 440"/>'
                f'<path d="M434 590C464 500 499 430 512 350C525 430 560 500 590 590"/><path d="{E_MOUTH}"/></g>'
                f'<path d="{E_NOSE}" fill="#1E2026"/><circle cx="387" cy="540" r="18" fill="#1E2026"/><circle cx="637" cy="540" r="18" fill="#1E2026"/>')
    flat = style == "flat"
    head = "#2B2D33" if flat else "url(#e-head)"
    white = "#FFFFFF" if flat else "url(#e-white)"
    defs = "" if flat else (
        '<defs><linearGradient id="e-sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#A9DAFF"/><stop offset="1" stop-color="#58A9EC"/></linearGradient>'
        '<radialGradient id="e-head" cx="0.36" cy="0.26" r="0.85"><stop offset="0" stop-color="#5A5F6C"/><stop offset="0.55" stop-color="#2B2D34"/><stop offset="1" stop-color="#15161A"/></radialGradient>'
        '<radialGradient id="e-white" cx="0.4" cy="0.2" r="0.9"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#CBD5E1"/></radialGradient>'
        '<radialGradient id="e-eye" cx="0.4" cy="0.35" r="0.7"><stop offset="0" stop-color="#FFD36B"/><stop offset="1" stop-color="#B8690A"/></radialGradient>'
        '<linearGradient id="e-ear" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#4A4E59"/><stop offset="1" stop-color="#1A1B20"/></linearGradient></defs>')
    tile = "#8CCBFA" if flat else "url(#e-sky)"
    ear = "#1E2026" if flat else "url(#e-ear)"
    eye = "#F2B441" if flat else "url(#e-eye)"
    shade = "" if flat else (
        '<ellipse cx="512" cy="812" rx="230" ry="34" fill="#143C66" opacity="0.28"/>')
    gloss = "" if flat else (
        '<ellipse cx="420" cy="410" rx="120" ry="52" fill="#FFF" opacity="0.13" transform="rotate(-24 420 410)"/>'
        '<ellipse cx="500" cy="630" rx="15" ry="7" fill="#FFF" opacity="0.55"/>'
        '<circle cx="377" cy="530" r="8" fill="#FFF"/><circle cx="627" cy="530" r="8" fill="#FFF"/>')
    return (f'{defs}{TILE} fill="{tile}"/>{shade}'
            f'<path d="{E_EAR_L}" fill="{ear}"/><path d="{E_EAR_R}" fill="{ear}"/>'
            f'<ellipse cx="512" cy="560" rx="232" ry="235" fill="{head}"/>'
            f'<path d="{E_FLAP}" fill="#4F535F"/><path d="{E_FLAP_L}" fill="#4F535F"/>'
            f'<path d="{E_BLAZE}" fill="{white}"/><ellipse cx="512" cy="680" rx="138" ry="112" fill="{white}"/>'
            f'<circle cx="387" cy="540" r="34" fill="{eye}"/><circle cx="637" cy="540" r="34" fill="{eye}"/>'
            '<circle cx="387" cy="540" r="18" fill="#111"/><circle cx="637" cy="540" r="18" fill="#111"/>'
            f'<path d="{E_MOUTH}" fill="none" stroke="#15161A" stroke-width="11" stroke-linecap="round"/>'
            f'<path d="{E_NOSE}" fill="#15161A"/>{gloss}')


def e_template():
    holes = (f'<path d="{E_BLAZE}" fill="#000"/><ellipse cx="512" cy="680" rx="138" ry="112" fill="#000"/>'
             '<circle cx="387" cy="540" r="40" fill="#000"/><circle cx="637" cy="540" r="40" fill="#000"/>'
             f'<path d="{E_FLAP}" fill="none" stroke="#000" stroke-width="26"/><path d="{E_FLAP_L}" fill="none" stroke="#000" stroke-width="26"/>')
    solid = (f'<g mask="url(#m-e1)"><path d="{E_EAR_L}"/><path d="{E_EAR_R}"/><ellipse cx="512" cy="560" rx="232" ry="235"/></g>'
             '<path d="M462 616Q512 590 562 616Q556 676 512 692Q468 676 462 616Z"/>')
    return _mask("e1", holes), f'<g fill="currentColor" transform="{E_FIT}">{solid}</g>'


# ---- F: the other you, editorial -----------------------------------------------------------------

F_ME = "M262 770V530a125 125 0 0 1 250 0V770"
F_FAST = "M512 770V470a125 125 0 0 1 250 0V770"
F_FIT = "translate(-3.78 -2.21) scale(0.023)"


def f_icon():
    return (f'{TILE} fill="#16120F"/><g transform="translate(51 70) scale(0.9)" fill="none" stroke-width="112">'
            f'<path d="{F_FAST}" stroke="#FF4A2B"/><path d="{F_ME}" stroke="#FFF7EC"/>'
            '<circle cx="387" cy="250" r="72" fill="#FFF7EC" stroke="none"/><circle cx="637" cy="190" r="72" fill="#FF4A2B" stroke="none"/></g>')


def f_template():
    solid = (f'<path d="{F_ME}{F_FAST}" fill="none" stroke="currentColor" stroke-width="112"/>'
             '<circle cx="387" cy="250" r="72"/><circle cx="637" cy="190" r="72"/>')
    return "", f'<g fill="currentColor" transform="{F_FIT}">{solid}</g>'


# ---- G: the radio, a drawn object with depth -----------------------------------------------------

G_FIT = "translate(-1.51 -1.05) scale(0.01925)"


def g_icon():
    defs = ('<defs><linearGradient id="g-tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2D3A60"/><stop offset="1" stop-color="#141A2E"/></linearGradient>'
            '<linearGradient id="g-body" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFF8EA"/><stop offset="1" stop-color="#E2CFAE"/></linearGradient>'
            '<linearGradient id="g-dark" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#4A4F5C"/><stop offset="1" stop-color="#1B1D24"/></linearGradient>'
            '<radialGradient id="g-btn" cx="0.38" cy="0.3" r="0.8"><stop offset="0" stop-color="#FF9A6B"/><stop offset="0.6" stop-color="#F0501F"/><stop offset="1" stop-color="#B8320F"/></radialGradient></defs>')
    slots = "".join(f'<path d="M418 {y}H606" stroke="#0E0F13" stroke-width="14" stroke-linecap="round"/>' for y in (428, 462, 496, 530))
    return (f'{defs}{TILE} fill="url(#g-tile)"/>'
            '<ellipse cx="520" cy="880" rx="200" ry="22" fill="#000" opacity="0.35"/>'
            '<rect x="388" y="150" width="56" height="240" rx="28" fill="url(#g-dark)"/>'
            '<rect x="590" y="282" width="70" height="70" rx="14" fill="url(#g-dark)"/>'
            '<rect x="304" y="470" width="44" height="150" rx="16" fill="#F0501F"/>'
            '<rect x="332" y="330" width="360" height="540" rx="64" fill="url(#g-body)"/>'
            '<rect x="340" y="338" width="344" height="524" rx="56" fill="none" stroke="#FFF" stroke-width="6" opacity="0.6"/>'
            '<rect x="382" y="390" width="260" height="180" rx="30" fill="#2A2D36"/>' + slots +
            '<circle cx="420" cy="632" r="13" fill="#3BE07A"/><circle cx="420" cy="632" r="24" fill="#3BE07A" opacity="0.25"/>'
            '<circle cx="512" cy="742" r="78" fill="#C9B691"/><circle cx="512" cy="738" r="70" fill="url(#g-btn)"/>'
            '<ellipse cx="490" cy="708" rx="28" ry="14" fill="#FFF" opacity="0.35" transform="rotate(-20 490 708)"/>')


def g_template():
    holes = ('<rect x="382" y="400" width="260" height="47" rx="20" fill="#000"/><rect x="382" y="494" width="260" height="47" rx="20" fill="#000"/>'
             '<circle cx="512" cy="738" r="64" fill="#000"/>')
    solid = ('<rect x="376" y="70" width="80" height="320" rx="34"/><rect x="590" y="282" width="70" height="70" rx="14"/>'
             '<rect x="296" y="470" width="50" height="150" rx="16"/>'
             '<rect x="332" y="330" width="360" height="540" rx="64" mask="url(#m-g1)"/>')
    return _mask("g1", holes), f'<g fill="currentColor" transform="{G_FIT}">{solid}</g>'


# id, name, style, icon(), template()
MARKS = [
    ("d1", "D · The hummingbird", "flat, geometric, four colours", d_icon, d_template),
    ("e1", "E · The working dog", "flat here; also shown in one line and in soft 3D", e_icon, e_template),
    ("f1", "F · The other you", "editorial: one letter, two colours", f_icon, f_template),
    ("g1", "G · The radio", "a drawn object with depth", g_icon, g_template),
]

# The same subject in three styles, to show how far style alone moves it.
LADDER = [("e1", "Flat", e_icon), ("e1-line", "One line", lambda: e_icon("line")),
          ("e1-3d", "Soft 3D", lambda: e_icon("3d")), ("d1-light", "The hummingbird by day", lambda: d_icon(False))]
