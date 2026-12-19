"""Writes index.html (one page, SVG inline, no outside requests) and marks/*.svg.

Run: python3 docs/brand/2026-12-rethink/build.py
The text of the page is in page.py; the marks are in marks.py. The character's pictures are the
bubble's own approved test renders, read from the Swift package and embedded.
"""
import base64
import pathlib
import re
import sys

import marks as M
import page as P
import round2 as R
import round3 as R3
import round4 as R4
import round5 as R5
import shortlist as SL
import round6 as R6
import text6 as T6
import text2 as T
import text4 as T4
import text5 as T5

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REFS = ROOT / "crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperReferences"
GRID = 'translate(232,232) scale(35)'  # the 16-unit grid on the 1024 icon, as the menu-bar crop
TILE = '<rect x="102" y="102" width="820" height="820" rx="185"'


def template_inner(mark_id, solid, holes, eyes_after=False):
    if eyes_after:
        # The last shapes of `solid` (the eyes) sit inside the hole, so they are drawn unmasked.
        cut = solid.index("<ellipse")
        mask = (f'<mask id="m-{mark_id}" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">'
                f'<rect width="16" height="16" fill="#fff"/>{holes}</mask>')
        return mask, f'<g fill="currentColor"><g mask="url(#m-{mark_id})">{solid[:cut]}</g>{solid[cut:]}</g>'
    if not holes:
        return "", f'<g fill="currentColor">{solid}</g>'
    mask = (f'<mask id="m-{mark_id}" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">'
            f'<rect width="16" height="16" fill="#fff"/>{holes}</mask>')
    return mask, f'<g fill="currentColor" mask="url(#m-{mark_id})">{solid}</g>'


def icon_inner(mark_id, glyph, dark, prefix=""):
    c = M.TILE_DARK if dark else M.TILE_LIGHT
    d = int(dark)
    return (f'<defs><linearGradient id="{prefix}g{d}-{mark_id}" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{c[0]}"/><stop offset="1" stop-color="{c[1]}"/></linearGradient>'
            f'<clipPath id="{prefix}c{d}-{mark_id}">{TILE}/></clipPath></defs>'
            f'{TILE} fill="url(#{prefix}g{d}-{mark_id})"/>'
            f'<g clip-path="url(#{prefix}c{d}-{mark_id})"><g transform="{GRID}">{glyph}</g></g>')


# Today's mark, from docs/brand/logo/e4-speed-pill-*.svg and app/src-tauri/src/icon.rs.
def current_glyph_1024(p):
    return ('<rect x="250" y="440" width="120" height="56" rx="28" fill="#FFF" opacity=".4"/>'
            '<rect x="300" y="528" width="90" height="56" rx="28" fill="#FFF" opacity=".25"/>'
            f'<rect x="420" y="404" width="354" height="216" rx="108" fill="#FFF"/><circle cx="666" cy="512" r="48" fill="{p["hole"]}"/>')


CURRENT_TEMPLATE = ('<symbol id="t-now" viewBox="232 232 560 560"><mask id="m-now" maskUnits="userSpaceOnUse" x="232" y="232" width="560" height="560">'
                    '<rect x="232" y="232" width="560" height="560" fill="#fff"/><circle cx="666" cy="512" r="48" fill="#000"/></mask>'
                    '<g fill="currentColor"><rect x="250" y="440" width="120" height="56" rx="28" opacity=".55"/>'
                    '<rect x="300" y="528" width="90" height="56" rx="28" opacity=".35"/>'
                    '<rect x="420" y="404" width="354" height="216" rx="108" mask="url(#m-now)"/></g></symbol>')


def symbols():
    out = [CURRENT_TEMPLATE]
    for dark in (False, True):
        c = M.TILE_DARK if dark else M.TILE_LIGHT
        d = int(dark)
        out.append(f'<symbol id="i{d}-now" viewBox="100 100 824 824"><defs><linearGradient id="g{d}-now" x1="0" y1="0" x2="0" y2="1">'
                   f'<stop offset="0" stop-color="{c[0]}"/><stop offset="1" stop-color="{c[1]}"/></linearGradient></defs>'
                   f'{TILE} fill="url(#g{d}-now)"/>{current_glyph_1024(M.palette(dark))}</symbol>')
    for mark_id, _name, _idea, template, glyph in M.MARKS:
        mask, body = template_inner(mark_id, *template())
        out.append(f'<symbol id="t-{mark_id}" viewBox="0 0 16 16">{mask}{body}</symbol>')
        small = M.SMALL.get(mark_id)
        if small:
            mask, body = template_inner(mark_id + "s", *small())
            out.append(f'<symbol id="t16-{mark_id}" viewBox="0 0 16 16">{mask}{body}</symbol>')
        else:
            out.append(f'<symbol id="t16-{mark_id}" viewBox="0 0 16 16">{body}</symbol>')
        for dark in (False, True):
            out.append(f'<symbol id="i{int(dark)}-{mark_id}" viewBox="100 100 824 824">'
                       f'{icon_inner(mark_id, glyph(M.palette(dark)), dark)}</symbol>')
    for mark_id, _name, _style, icon, template in R.MARKS + R4.MARKS:
        mask, body = template()
        tpl = f'<symbol id="{{}}-{mark_id}" viewBox="0 0 16 16">{mask}{body}</symbol>'
        out += [tpl.format("t"), f'<symbol id="t16-{mark_id}" viewBox="0 0 16 16">{body}</symbol>',
                f'<symbol id="i0-{mark_id}" viewBox="100 100 824 824">{icon()}</symbol>']
    for sym, _label, icon in R.LADDER:
        if sym != "e1":
            out.append(f'<symbol id="i0-{sym}" viewBox="100 100 824 824">{icon()}</symbol>')
    for key, _label, icon in R4.SKETCHES:
        out.append(f'<symbol id="i0-{key}" viewBox="100 100 824 824">{icon()}</symbol>')
    for key, _name, fn in R5.CHARACTERS:
        for state, _label in R5.STATES:
            out.append(f'<symbol id="c-{key}-{state}" viewBox="100 100 824 824">{fn(state)}</symbol>')
    mask, body = R6.rocket_template()
    out += [f'<symbol id="t-r6" viewBox="0 0 16 16">{mask}{body}</symbol>', f'<symbol id="t16-r6" viewBox="0 0 16 16">{mask}{body}</symbol>',
            f'<symbol id="i0-r6" viewBox="100 100 824 824">{R6.rocket_icon()}</symbol>', f'<symbol id="i1-r6" viewBox="100 100 824 824">{R6.rocket_icon(True)}</symbol>']
    for state, _label in R6.STATES:
        out.append(f'<symbol id="c-r6-{state}" viewBox="100 100 824 824">{R6.robot(state)}</symbol>')
    out.append(f'<symbol id="i0-hl" viewBox="100 100 824 824">{SL.hyper_lamp_icon()}</symbol>')
    for state in ("rest", "listen", "out"):
        out.append(f'<symbol id="c-hl-{state}" viewBox="100 100 824 824">{SL.hyper_lamp(state)}</symbol>')
    mask, body = R3.spark_template()
    out += [f'<symbol id="t-s1" viewBox="0 0 16 16">{mask}{body}</symbol>', f'<symbol id="t16-s1" viewBox="0 0 16 16">{body}</symbol>']
    for pose, _label in R3.POSES:
        out.append(f'<symbol id="i0-s1-{pose}" viewBox="100 100 824 824">'
                   + R3.spark_icon(pose).replace("s-tile", "s-tile-" + pose).replace("s-body", "s-body-" + pose) + '</symbol>')
    for key, _label in R3.SUBJECTS:
        out.append(f'<symbol id="t16-px-{key}" viewBox="0 0 16 16">{R3.pixel_template(key)[1]}</symbol>')
        for style, _sl, icon in R3.STYLES:
            if key not in R3.KEPT[style]:
                continue
            out.append(f'<symbol id="i0-{style}-{key}" viewBox="100 100 824 824">{icon(key)}</symbol>')
    return "".join(out)


def use(sym, size, extra=""):
    return f'<svg class="m" width="{size}" height="{size}" {extra}aria-hidden="true"><use href="#{sym}"/></svg>'


def data_uri(name):
    return "data:image/png;base64," + base64.b64encode((REFS / name).read_bytes()).decode()


def hyper_img(name, size=96, alt="Hyper, the character in the bubble"):
    return f'<img src="{data_uri(name)}" width="{size}" height="{size}" alt="{alt}">'


def menubar(mark_id, dark):
    cls = "bar dark" if dark else "bar"
    filler = '<i class="f1"></i><i class="f2"></i>'
    return (f'<div class="{cls}"><span class="apple"></span><span class="sp"></span>{filler}'
            f'{use("t16-" + mark_id, 16)}<i class="f3"></i><span class="clock">Thu 10 Dec 19:41</span></div>')


def mark_card(mark_id, name, idea):
    notes = P.MARK_NOTES[mark_id]
    return f'''<article class="mark" id="{mark_id}">
<h4>{name}</h4><p class="idea">{idea}</p>
<div class="row">{menubar(mark_id, False)}{menubar(mark_id, True)}</div>
<div class="sizes">
 <figure class="tpl light">{use("t16-" + mark_id, 16)}{use("t-" + mark_id, 32)}{use("t-" + mark_id, 64)}<figcaption>template 16, 32, 64</figcaption></figure>
 <figure class="tpl dark">{use("t16-" + mark_id, 16)}{use("t-" + mark_id, 32)}{use("t-" + mark_id, 64)}<figcaption>template 16, 32, 64</figcaption></figure>
 <figure>{use("i0-" + mark_id, 32)}{use("i0-" + mark_id, 128)}<figcaption>icon, light: 32, 128</figcaption></figure>
 <figure>{use("i1-" + mark_id, 32)}{use("i1-" + mark_id, 128)}<figcaption>icon, dark: 32, 128</figcaption></figure>
 <figure class="with">{use("i0-" + mark_id, 96)}{hyper_img("hyper-rest-96-light.png")}<figcaption>beside the real character</figcaption></figure>
</div>
<details><summary>Show at 1024 px, light and dark</summary><div class="big">{use("i0-" + mark_id, 1024, 'viewBox="0 0 1024 1024" ')}{use("i1-" + mark_id, 1024, 'viewBox="0 0 1024 1024" ')}</div></details>
<dl><dt>Says</dt><dd>{notes["says"]}</dd><dt>Could be mistaken for</dt><dd>{notes["mistaken"]}</dd><dt>At 16 px</dt><dd>{notes["small"]}</dd></dl>
</article>'''


def direction(d):
    cards = "".join(mark_card(i, n, idea) for i, n, idea, _t, _g in M.MARKS if i in d["marks"])
    return f'''<section class="direction" id="dir-{d["key"]}">
<h2><span class="tag">{d["key"].upper()}</span> {d["title"]}</h2>
<p class="lede">{d["lede"]}</p>
<div class="pitch"><div><h5>English</h5><p class="line">{d["line_en"]}</p><p>{d["pitch_en"]}</p></div>
<div lang="es"><h5>Español</h5><p class="line">{d["line_es"]}</p><p>{d["pitch_es"]}</p></div></div>
<div class="lockup">{use("i0-" + d["marks"][0], 56)}<span class="wm">{d.get("wordmark", "Hyper<b>Me</b>")}</span><span class="tagline">{d["line_en"]}</span></div>
<h3>The name, written and spoken</h3>{d["name"]}
<h3>The marks</h3><div class="marks">{cards}</div>
<h3>Type and colour</h3>{d["type"]}
<h3>The character's role</h3>{d["character"]}
<h3>What it costs and what could go wrong</h3>{d["risk"]}
</section>'''


def concept(c):
    m = c["mark"]
    return f'''<section class="direction" id="dir-{c["key"]}">
<h2><span class="tag">{c["key"].upper()}</span> {c["title"]}</h2>
<p class="lede">{c["lede"]}</p>
<div class="pitch"><div><h5>English</h5><p class="line">{c["line_en"]}</p><p>{c["pitch_en"]}</p></div>
<div lang="es"><h5>Español</h5><p class="line">{c["line_es"]}</p><p>{c["pitch_es"]}</p></div></div>
<div class="lockup">{use("i0-" + m, 56)}<span class="wm">HyperMe</span><span class="tagline">{c["line_en"]}</span></div>
<article class="mark" id="{m}"><p class="idea">Style: {c["style"]}</p>
<div class="row">{menubar(m, False)}{menubar(m, True)}</div>
<div class="sizes">
 <figure class="tpl light">{use("t16-" + m, 16)}{use("t-" + m, 32)}{use("t-" + m, 64)}<figcaption>template 16, 32, 64</figcaption></figure>
 <figure class="tpl dark">{use("t16-" + m, 16)}{use("t-" + m, 32)}{use("t-" + m, 64)}<figcaption>template 16, 32, 64</figcaption></figure>
 <figure>{use("i0-" + m, 32)}{use("i0-" + m, 64)}{use("i0-" + m, 160)}<figcaption>icon: 32, 64, 160</figcaption></figure>
 <figure class="with">{use("i0-" + m, 96)}{hyper_img("hyper-rest-96-light.png")}<figcaption>beside today's character</figcaption></figure>
</div>
<details><summary>Show at 1024 px</summary><div class="big">{use("i0-" + m, 1024, 'viewBox="0 0 1024 1024" ')}</div></details>
<dl><dt>Says</dt><dd>{c["says"]}</dd><dt>Could be mistaken for</dt><dd>{c["mistaken"]}</dd><dt>At 16 px</dt><dd>{c["small"]}</dd></dl></article>
<h3>The name, written and spoken</h3>{c["name"]}
<h3>Today's character</h3><p>{c["role"]}</p>
<h3>What it costs and what could go wrong</h3><p>{c["cost"]}</p>
</section>'''


def round2():
    over = "".join(f'<a href="#dir-{c["key"]}" title="{c["title"]}">{use("i0-" + c["mark"], 120)}<span>{c["key"].upper()} · {c["title"]}</span></a>' for c in T.CONCEPTS)
    ladder = "".join(f'<figure>{use("i0-" + s, 150)}<figcaption>{label}</figcaption></figure>' for s, label, _i in R.LADDER)
    return (T.R2_INTRO + f'<div class="overview r2">{over}</div>' + "".join(concept(c) for c in T.CONCEPTS)
            + T.R2_LADDER + f'<div class="sizes ladder">{ladder}</div>' + T.R2_AFTER + T.R2_CRITIQUE)


def round3():
    poses = "".join(f'<figure>{use("i0-s1-" + p, 150)}<figcaption>{label}</figcaption></figure>' for p, label in R3.POSES)
    spark = (f'<article class="mark" id="s1"><p class="idea">Style: flat, orange and coral on plum.</p>'
             f'<div class="row">{menubar("s1", False)}{menubar("s1", True)}</div><div class="sizes ladder">{poses}'
             f'<figure class="tpl light">{use("t16-s1", 16)}{use("t-s1", 32)}{use("t-s1", 64)}<figcaption>template 16, 32, 64</figcaption></figure>'
             f'<figure class="tpl dark">{use("t16-s1", 16)}{use("t-s1", 32)}{use("t-s1", 64)}<figcaption>template 16, 32, 64</figcaption></figure>'
             f'<figure class="with">{use("i0-s1-rest", 96)}{hyper_img("hyper-rest-96-light.png")}<figcaption>beside today\'s character</figcaption></figure></div>')
    rows = ""
    for style, sl, _icon in R3.STYLES:
        cells = "".join(f'<figure>{use(f"i0-{style}-{k}", 150)}{use(f"i0-{style}-{k}", 32)}<figcaption>{label}</figcaption></figure>' for k, label in R3.SUBJECTS if k in R3.KEPT[style])
        rows += f'<h4>{sl}</h4><div class="sizes ladder">{cells}</div>'
    bars = "".join(f'<div class="row">{menubar("px-" + k, False)}{menubar("px-" + k, True)}</div>' for k, _l in R3.SUBJECTS)
    return (T.R3_INTRO + spark + T.R3_SPARK_NOTES + T.R3_STYLES + rows
            + '<h4>The pixel drawings in the menu bar, at their own size</h4>' + bars + T.R3_AFTER + T.R3_CRITIQUE)


def round4():
    over = "".join(f'<a href="#dir-{c["key"]}" title="{c["title"]}">{use("i0-" + c["mark"], 120)}<span>{c["key"].upper()} · {c["title"]}</span></a>' for c in T4.CONCEPTS)
    family = "".join(f'<figure>{use("i0-" + k, 150)}{use("i0-" + k, 32)}<figcaption>{label}</figcaption></figure>' for k, label, _i in R4.SKETCHES)
    return (T4.R4_INTRO + f'<div class="overview r2">{over}</div>' + "".join(concept(c) for c in T4.CONCEPTS)
            + T4.R4_FAMILY + f'<div class="sizes ladder">{family}</div>' + T4.R4_AFTER + T4.R4_CRITIQUE)


def round5():
    rows = ""
    for key, name, _fn in R5.CHARACTERS:
        cells = "".join(f'<figure class="with">{use(f"c-{key}-{s}", 170)}<figcaption>{label}</figcaption></figure>' for s, label in R5.STATES)
        small = "".join(use(f"c-{key}-{s}", 64) for s, _l in R5.STATES)
        rows += (f'<article class="mark" id="c-{key}">{T5.R5_NOTES[key]}<div class="sizes ladder">{cells}</div>'
                 f'<div class="sizes"><figure class="with">{small}{hyper_img("hyper-rest-96-light.png", 64)}'
                 f'<figcaption>at the size of the bubble, beside today\'s character</figcaption></figure></div></article>')
    return T5.R5_INTRO + rows + T5.R5_NAMES + T5.R5_AFTER


def shortlist():
    cards = ""
    for key, title, what, bar, icons, bubble, note in SL.ROWS:
        ic = "".join(use(i, 32) + use(i, 128) for i in icons)
        if bubble:
            bub = "".join(use(b, 96) for b in bubble)
        else:
            bub = hyper_img("hyper-rest-96-light.png") + hyper_img("hyper-working-96-light.png", alt="Hyper working") if key == "a1" else ""
        bubfig = (f'<figure class="with">{bub}<figcaption>in the bubble, 96 px</figcaption></figure>' if bub
                  else '<figure><figcaption>in the bubble: not drawn</figcaption></figure>')
        cards += (f'<article class="mark" id="sl-{key}"><h4>{title}</h4><p class="idea">{what}</p>'
                  f'<div class="row">{menubar(bar, False)}{menubar(bar, True)}</div>'
                  f'<div class="sizes"><figure>{ic}<figcaption>app icon: 32, 128</figcaption></figure>{bubfig}</div>'
                  f'<p class="sub">{note}</p></article>')
    return SL.INTRO + f'<div class="marks">{cards}</div>' + SL.AFTER


def round6():
    mark = (f'<article class="mark" id="r6"><p class="idea">Style: today\'s pill, white on violet, turned into a rocket.</p>'
            f'<div class="row">{menubar("r6", False)}{menubar("r6", True)}</div><div class="sizes">'
            f'<figure class="tpl light">{use("t16-r6", 16)}{use("t-r6", 32)}{use("t-r6", 64)}<figcaption>template 16, 32, 64</figcaption></figure>'
            f'<figure class="tpl dark">{use("t16-r6", 16)}{use("t-r6", 32)}{use("t-r6", 64)}<figcaption>template 16, 32, 64</figcaption></figure>'
            f'<figure>{use("i0-r6", 32)}{use("i0-r6", 128)}{use("i1-r6", 128)}<figcaption>icon 32, 128, light and dark</figcaption></figure>'
            f'<figure>{use("i0-now", 32)}{use("i0-now", 128)}<figcaption>today\'s icon, for comparison</figcaption></figure></div></article>')
    robot = "".join(f'<figure class="with">{use(f"c-r6-{s}", 170)}<figcaption>{label}</figcaption></figure>' for s, label in R6.STATES)
    small = "".join(use(f"c-r6-{s}", 64) for s, _l in R6.STATES)
    robot = (f'<article class="mark" id="c-r6"><div class="sizes ladder">{robot}</div><div class="sizes"><figure class="with">{small}'
             f'{hyper_img("hyper-rest-96-light.png", 64)}<figcaption>at the size of the bubble, beside today\'s character</figcaption></figure></div></article>')
    return T6.R6_INTRO + T6.R6_MARK + mark + T6.R6_ROBOT + robot + T6.R6_NAME + T6.R6_AFTER


def write_mark_files():
    out = HERE / "marks"
    out.mkdir(exist_ok=True)
    head = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="{w}" height="{w}">'
    for mark_id, name, style, icon, template in R.MARKS + R4.MARKS:
        mask, body = template()
        (out / f"{mark_id}-menubar.svg").write_text(
            f'<!-- {name}. One-colour template, 16-unit grid. -->\n' + head.format(vb="0 0 16 16", w=16) + f'<defs>{mask}</defs>{body}</svg>\n')
        (out / f"{mark_id}-icon.svg").write_text(
            f'<!-- {name}: {style}. A study, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + icon() + '</svg>\n')
    for key, label, icon in R4.SKETCHES:
        (out / f"r4-{key}.svg").write_text(f'<!-- {label}. A sketch, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + icon() + '</svg>\n')
    for key, name, fn in R5.CHARACTERS:
        for state, label in R5.STATES:
            (out / f"r5-{key}-{state}.svg").write_text(f'<!-- {name} as the character, {label}. A study, not final art. -->\n' + head.format(vb="100 100 824 824", w=824) + fn(state) + '</svg>\n')
    mask, body = R6.rocket_template()
    (out / "r6-menubar.svg").write_text('<!-- The rocket. One-colour template, 16-unit grid. -->\n' + head.format(vb="0 0 16 16", w=16) + f'<defs>{mask}</defs>{body}</svg>\n')
    for dark in (False, True):
        (out / f"r6-icon-{'dark' if dark else 'light'}.svg").write_text('<!-- The rocket. A study, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + R6.rocket_icon(dark) + '</svg>\n')
    for state, label in R6.STATES:
        (out / f"r6-hyper-{state}.svg").write_text(f'<!-- Hyper with a jet pack, {label}. A study, not final art. -->\n' + head.format(vb="100 100 824 824", w=824) + R6.robot(state) + '</svg>\n')
    (out / "shortlist-hyper-lamp-icon.svg").write_text('<!-- Hyper with a lamp. A study, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + SL.hyper_lamp_icon() + '</svg>\n')
    mask, body = R3.spark_template()
    (out / "s1-menubar.svg").write_text('<!-- H, the spark. One-colour template, 16-unit grid. -->\n' + head.format(vb="0 0 16 16", w=16) + f'<defs>{mask}</defs>{body}</svg>\n')
    (out / "s1-icon.svg").write_text('<!-- H, the spark, resting. A study, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + R3.spark_icon() + '</svg>\n')
    for key, label in R3.SUBJECTS:
        for style, sl, icon in R3.STYLES:
            if key not in R3.KEPT[style]:
                continue
            (out / f"r3-{style}-{key}.svg").write_text(f'<!-- {label}, {sl.lower()}. A study, not final art. -->\n' + head.format(vb="0 0 1024 1024", w=1024) + icon(key) + '</svg>\n')
    for mark_id, name, idea, template, glyph in M.MARKS:
        mask, body = template_inner(mark_id, *template())
        small = M.SMALL.get(mark_id)
        if small:
            smask, sbody = template_inner(mark_id + "s", *small())
            (out / f"{mark_id}-menubar-16.svg").write_text(
                f'<!-- {name}: the drawing for 16 px. -->\n' + head.format(vb="0 0 16 16", w=16) + f'<defs>{smask}</defs>{sbody}</svg>\n')
        (out / f"{mark_id}-menubar.svg").write_text(
            f'<!-- {name}: {idea} One-colour template, 16-unit grid. -->\n'
            + head.format(vb="0 0 16 16", w=16) + f'<defs>{mask}</defs>{body}</svg>\n')
        for dark in (False, True):
            (out / f"{mark_id}-icon-{'dark' if dark else 'light'}.svg").write_text(
                f'<!-- {name}: {idea} -->\n' + head.format(vb="0 0 1024 1024", w=1024)
                + icon_inner(mark_id, glyph(M.palette(dark)), dark) + '</svg>\n')


def main():
    now = (f'<div class="sizes now"><figure class="tpl light">{use("t-now", 16)}{use("t-now", 32)}<figcaption>menu bar 16, 32</figcaption></figure>'
           f'<figure class="tpl dark">{use("t-now", 16)}{use("t-now", 32)}<figcaption>menu bar 16, 32</figcaption></figure>'
           f'<figure>{use("i0-now", 32)}{use("i0-now", 128)}{use("i1-now", 128)}<figcaption>icon 32, 128, light and dark</figcaption></figure>'
           f'<figure class="with">{hyper_img("hyper-rest-96-light.png")}{hyper_img("hyper-dictating-96-dark.png", alt="Hyper lying down as the recording pill")}'
           f'{hyper_img("hyper-working-96-light.png", alt="Hyper working")}{hyper_img("hyper-waiting-done-96-dark.png", alt="Hyper with a done mark")}'
           f'<figcaption>the character today: at rest, listening, working, something done (the bubble\'s own test renders)</figcaption></figure></div>')
    html = P.PAGE.format(
        css=P.CSS, symbols=symbols(), now=now, round2=round2(), round3=round3(), round4=round4(), round5=round5(), shortlist=shortlist(), round6=round6(),
        directions="".join(direction(d) for d in P.DIRECTIONS),
        overview="".join(
            f'<a href="#{i}" title="{n}">{use("i0-" + i, 72)}<span>{n}</span></a>' for i, n, *_ in M.MARKS if i not in M.CUT),
        cut="".join(
            f'<tr><td class="tplc">{use("t16-" + i, 16)}</td><td>{use("i0-" + i, 48)}</td><td><b>{n}</b></td><td>{M.CUT[i]}</td></tr>'
            for i, n, *_ in M.MARKS if i in M.CUT))
    (HERE / "index.html").write_text(html)
    if len(sys.argv) == 3:
        # A copy for publishing away from the repository: links to the documents become full
        # addresses. python3 build.py <base address of this folder> <output file>
        pathlib.Path(sys.argv[2]).write_text(re.sub(r'href="((?:critiques/)?[\w-]+\.md)"', rf'href="{sys.argv[1]}/\1"', html))
    write_mark_files()
    print("index.html", len(html) // 1024, "KB")


if __name__ == "__main__":
    main()
