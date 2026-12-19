"""The words and the style of index.html. build.py puts the drawings in."""

CSS = """
:root{color-scheme:light dark;--violet:#7c5cff;--violet-text:#5b3fe0;--bg:#fff;--card:#fafafb;--label:rgba(0,0,0,.85);--label2:rgba(0,0,0,.55);--sep:rgba(0,0,0,.1)}
@media(prefers-color-scheme:dark){:root{--bg:#1e1e1e;--card:#262629;--label:rgba(255,255,255,.85);--label2:rgba(255,255,255,.55);--sep:rgba(255,255,255,.12);--violet-text:#a994ff}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--label);font:15px/1.5 -apple-system,BlinkMacSystemFont,"Helvetica Neue",sans-serif}
main{max-width:1080px;margin:0 auto;padding:24px 16px 80px}
h1{font-size:28px;line-height:1.2;margin:8px 0}
h2{font-size:22px;margin:56px 0 8px;padding-top:16px;border-top:1px solid var(--sep)}
h3{font-size:16px;margin:28px 0 8px}
h4{font-size:15px;margin:0}
h5{font-size:11px;text-transform:uppercase;letter-spacing:.06em;color:var(--label2);margin:0 0 4px}
p{margin:8px 0}
a{color:var(--violet-text)}
.sub,.idea,figcaption,.small{color:var(--label2);font-size:13px}
.tag{display:inline-block;background:var(--violet);color:#fff;border-radius:6px;padding:0 8px;font-size:16px}
.lede{font-size:17px}
.box{background:var(--card);border:1px solid var(--sep);border-radius:12px;padding:14px 16px;margin:12px 0}
.rec{border-color:var(--violet);box-shadow:0 0 0 1px var(--violet)}
.pitch{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.pitch>div{background:var(--card);border:1px solid var(--sep);border-radius:12px;padding:12px 14px}
.line{font-size:20px;font-weight:700;line-height:1.25;margin:2px 0 6px}
.lockup{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin:16px 0;padding:16px;border-radius:12px;background:var(--card);border:1px solid var(--sep)}
.wm{font-size:34px;font-weight:700;letter-spacing:-.02em}
.wm b{color:var(--violet-text)}
.tagline{color:var(--label2)}
.marks{display:grid;grid-template-columns:repeat(auto-fit,minmax(310px,1fr));gap:12px}
.mark{background:var(--card);border:1px solid var(--sep);border-radius:12px;padding:12px;min-width:0}
.row{display:grid;gap:4px;margin:8px 0}
.bar{display:flex;align-items:center;gap:10px;height:24px;padding:0 8px;border-radius:5px;background:#e9e9ec;color:rgba(0,0,0,.85);font-size:12px;overflow:hidden}
.bar.dark{background:#28282b;color:rgba(255,255,255,.9)}
.bar .sp{flex:1}
.bar i{display:block;background:currentColor;opacity:.8}
.bar .f1{width:15px;height:10px;border-radius:2px}
.bar .f2{width:11px;height:11px;border-radius:50%}
.bar .f3{width:16px;height:8px;border-radius:2.5px;opacity:.55}
.bar .apple{width:11px;height:13px;border-radius:5px 5px 6px 6px;background:currentColor}
.bar .clock{white-space:nowrap}
.sizes{display:flex;flex-wrap:wrap;gap:8px;align-items:flex-end}
figure{margin:0;display:flex;flex-wrap:wrap;gap:8px;align-items:center;padding:8px;border-radius:8px}
figcaption{flex-basis:100%;font-size:11px}
.tpl.light{background:#f1f1f3;color:#000}.tpl.dark{background:#232326;color:#fff}
.tpl.dark figcaption{color:rgba(255,255,255,.6)}.tpl.light figcaption{color:rgba(0,0,0,.55)}
svg.m{display:block;flex:none}
.with{background:#e8e8ee}.with figcaption{color:rgba(0,0,0,.55)}
.now .with{background:#d9d9e2}
details{margin:8px 0}summary{cursor:pointer;color:var(--violet-text);font-size:13px}
.big{overflow:auto}.big svg{max-width:100%;height:auto;margin:8px 0}
dl{display:grid;grid-template-columns:auto 1fr;gap:2px 10px;font-size:13px;margin:8px 0 0}
dt{color:var(--label2)}dd{margin:0}
table{border-collapse:collapse;width:100%;font-size:13.5px;margin:8px 0;display:block;overflow-x:auto}
th,td{border:1px solid var(--sep);padding:6px 8px;text-align:left;vertical-align:top}
th{background:var(--card)}
.cut td{vertical-align:middle}.tplc{background:#f1f1f3;color:#000}
.overview{display:grid;grid-template-columns:repeat(auto-fill,minmax(96px,1fr));gap:8px}
.overview a{display:flex;flex-direction:column;align-items:center;gap:4px;text-decoration:none;color:var(--label2);font-size:11px;text-align:center}
nav{display:flex;flex-wrap:wrap;gap:6px 14px;font-size:13px;margin:12px 0}
blockquote{margin:8px 0;padding:2px 12px;border-left:3px solid var(--violet);color:var(--label)}
.overview.r2{grid-template-columns:repeat(auto-fill,minmax(130px,1fr))}
.ladder figure{flex-direction:column}
@media(max-width:640px){.pitch{grid-template-columns:1fr}.wm{font-size:28px}h1{font-size:23px}}
"""

MARK_NOTES = {
    "a4": {
        "says": "Hyper's face on the capsule, which is the real shape of the product. The dot above keeps it from being a plain smiley.",
        "mistaken": "A pig's snout or a wall socket (two upright ovals in an oval); a robot vacuum; goggles. Not yet shown to anyone who does not know the product.",
        "small": "Holds: eyes of 2 by 3 px, a dot of 2 px. Fills the menu bar's width better than A1.",
    },
    "a5": {
        "says": "Hyper when something is done. The arc eyes are the character's own expression, and the least like anybody else's robot.",
        "mistaken": "A sleeping or laughing emoticon; two circumflex accents; a moustache if the dot is missed.",
        "small": "The arcs are 1 px thick: they hold on a 2x screen and thin out on a 1x one.",
    },
    "a1": {
        "says": "This is Hyper. The mark and the helper on screen are the same thing.",
        "mistaken": "A generic support-chat robot; the robot EVE from <i>WALL·E</i>; another site's round-headed alien mascot; an egg with eyes. As a template: a cartoon bomb with its fuse, a ladybird.",
        "small": "Two drawings: at 32 px and up the visor is cut out with the eyes inside it; at 16 px the visor is dropped and two eye holes remain. The sceptic's condition (the same creature at every size) is met from 32 px, not at 16.",
    },
    "a2": {
        "says": "The pill has a face. Closest to today's icon: the same capsule on the same tile, with a second eye and no tail.",
        "mistaken": "A smiley; a \"happy pill\"; ski or VR goggles. If the smile fills in at 16 px on a 1x screen: a pig's snout, a wall socket, a button with two holes.",
        "small": "The weakest of the three at 16 px: the smile that makes it a face is under 1 px thick.",
    },
    "a3": {
        "says": "Hyper is always there at the bottom of your screen, and comes up when you need it.",
        "mistaken": "A ghost from an arcade game; the \"person\" glyph; a gravestone with a dot over it.",
        "small": "Holds: the flat bottom anchors it on the menu bar's baseline.",
    },
    "b1": {
        "says": "You said it, it is done. Today's pill, with the dot turned into a tick.",
        "mistaken": "The system's own switch in the on position; a \"verified\" badge; a capsule of medicine. Nothing rude, and nothing of its own.",
        "small": "Holds well: the tick is 1.5 px thick.",
    },
    "b2": {
        "says": "One shape that grows from a dot into a pill into a card with the result, as the product does on screen.",
        "mistaken": "A funnel or filter; the Wi-Fi sign upside down; a spinning top; a fat exclamation mark.",
        "small": "Three separate blobs; the idea needs the explanation.",
    },
    "b3": {
        "says": "One key. Hold it and speak.",
        "mistaken": "A record button; a screen recorder; a radio button; a camera.",
        "small": "Holds, but as the record sign, which a hundred apps use.",
    },
    "c1": {
        "says": "The pill exactly as you see it while you talk.",
        "mistaken": "A voice memo; a voice note in a chat app; a music scan code; a battery.",
        "small": "The bars are 1 px wide: they hold on a 2x screen and blur on a 1x one.",
    },
    "c2": {
        "says": "Speed, as today, with nothing trailing behind.",
        "mistaken": "A toggle switch; an old game controller; a fish head; a face in profile. Still one eye, and the speed lines are still there.",
        "small": "Holds.",
    },
    "c3": {
        "says": "Speed, as one clean echo.",
        "mistaken": "The \"copy\" or \"duplicate\" sign; two chat bubbles; two capsules of medicine; a toggle.",
        "small": "The outline behind is 1 px and gets lost.",
    },
}

from text import *  # noqa: E402,F401,F403  (the long texts: intro, directions, names, critique)

PAGE = """<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>HyperMe brand rethink, December 2026</title>
<meta name="claude:search" content="A brand study for HyperMe, an open-source voice copilot for the Mac. It compares three brand directions side by side: a pitch line in English and Spanish, how the name is said, and drawn logo marks shown at menu-bar and app-icon sizes in light and dark, next to the product's robot-like character. It ends with four critiques and one recommendation. A logo and naming exploration board."><style>{css}</style></head><body>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>{symbols}</defs></svg>
<main>
__INTRO__
{shortlist}
<h2 id="today">Today, and why it sits uneasily</h2>
__TODAY__
{now}
__TODAY_AFTER__
__FIELD__
<h2 id="overview">The marks that survived the critique</h2>
<p class="sub">Eleven were drawn; six were cut after four outside readings, and the reasons are <a href="#cut">further down</a>. Tap one to jump to it. Every mark is a vector drawing made for this page on a 16-unit grid; none is final art.</p>
<div class="overview">{overview}</div>
{directions}
{round2}
{round3}
{round4}
{round5}
{round6}
<h2 id="cut">Cut after the critique</h2>
<p class="sub">Drawn in the first round and dropped. Kept here so that nobody draws them again.</p>
<table class="cut">{cut}</table>
__NAMES__
__CRITIQUE__
__RECOMMENDATION__
__SOURCES__
</main></body></html>
"""

for _k, _v in (("__INTRO__", INTRO), ("__TODAY__", TODAY), ("__TODAY_AFTER__", TODAY_AFTER), ("__FIELD__", FIELD),
               ("__NAMES__", NAMES), ("__CRITIQUE__", CRITIQUE), ("__RECOMMENDATION__", RECOMMENDATION), ("__SOURCES__", SOURCES)):
    PAGE = PAGE.replace(_k, _v.replace("{", "{{").replace("}", "}}"))
