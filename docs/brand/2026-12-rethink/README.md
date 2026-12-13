# Brand rethink, December 2026

A proposal. Nothing here is in the product: no icon, string, asset or behaviour was changed.

The owner asked on 10 December 2026 for a hard look at HyperMe's pitch, at how the name works
when spoken, and at the logo, which he finds ugly. He likes the name HyperMe and the character in
the bubble. This folder is the answer: a diagnosis, the field, three directions with drawn marks,
four outside critiques, and one recommendation.

**Open [index.html](index.html)**: one page with everything, the drawings inline, no build step
and no outside requests.

| Part | File |
| --- | --- |
| 1. Diagnosis: what the brand is today and why it sits uneasily | [01-diagnosis.md](01-diagnosis.md) |
| 2. The field: how the products around it present themselves | [02-field.md](02-field.md), and the name check: [names-check.md](names-check.md) |
| 3. Directions: three whole brands to choose between | [03-directions.md](03-directions.md), drawn in [index.html](index.html) |
| 5. Round two (11 December): four concepts that do not start from what HyperMe has, in other styles | [05-round-two.md](05-round-two.md), with three reports in [critiques/](critiques/) (`round2-*.md`) |
| 6. Round three (11 December): one more concept and three hand-made styles (pixel, ink, print) | [06-round-three.md](06-round-three.md), with two reports in [critiques/](critiques/) (`round3-*.md`) |
| 7. Round four (11 December): three companions taken from old stories (the factotum, the genie, the visitor) | [07-round-four.md](07-round-four.md), with two reports in [critiques/](critiques/) (`round4-*.md`) |
| 8. Round five (11 December): the factotum and the genie as the character in the bubble, in four states; names said aloud | [08-round-five.md](08-round-five.md), with two reports in [critiques/](critiques/) (`round5-*.md`) |
| 9. Round six (14 December): the rocket, built from today's pill, and Hyper with a jet pack | [09-round-six.md](09-round-six.md), with two reports in [critiques/](critiques/) (`round6-*.md`) |
| 4. Critique and recommendation | [04-critique.md](04-critique.md), with the four reports unedited in [critiques/](critiques/) |

The recommendation in one line: **make the character the brand (direction A, mark A1), say it in
plain words, and adopt nothing until strangers have read the mark, the name has passed a test by
voice, and someone with legal training has looked at it.**

## The files

- `marks.py` holds every mark as data, on a 16-unit grid (one unit is one pixel of the menu-bar
  icon). `text.py` and `page.py` hold the page's words and style. `python3 build.py` writes
  `index.html` and the SVG files in `marks/`; `python3 sheet.py out.html` writes a contact sheet.
  Python 3 only, no packages.
- `marks/`: each mark as a one-colour menu-bar template and as an app icon, light and dark. Six of
  the eleven were cut after the critique; they stay as a record (`CUT` in `marks.py` says why).
  File names keep the order of drawing, so they differ from the page's labels: `a1` is A1, `a4`
  is A2 (Hyper's face), `a5` is A3 (pleased), `b1` is B1, `c2` is C1 (speed inside); `a2`, `a3`,
  `b2`, `b3`, `c1` and `c3` are the cut ones.
- `round2.py` and `text2.py` hold round two: the hummingbird (`d1`), the working dog (`e1`), the other
  you (`f1`) and the radio (`g1`), each as `marks/<id>-icon.svg` and `marks/<id>-menubar.svg`.
- `round3.py` holds round three: the living shape (`marks/s1-*`) and the pixel, ink and print
  studies (`marks/r3-*`).
- `round4.py` and `text4.py` hold round four: the factotum (`i1`), the genie (`j1`), the visitor
  (`k1`) and the wing sketch (`marks/r4-messenger.svg`).
- `round5.py` and `text5.py` hold round five: the two characters in four states (`marks/r5-*`).
- `round6.py` and `text6.py` hold round six: the rocket (`marks/r6-icon-*`, `r6-menubar.svg`) and Hyper
  with a jet pack (`marks/r6-hyper-*`).
- `shortlist.py` holds the shortlist at the top of the page: four finalists at real sizes, and one
  new drawing, Hyper with a lamp (`marks/shortlist-hyper-lamp-icon.svg`).
- The character's pictures on the page are the bubble's own approved test renders, embedded.
- No font is added. The wordmark stays Inter Display Bold (SIL Open Font Licence 1.1), as
  `docs/brand/README.md` already records; the page itself uses the system font.

## Limits

- Every mark is a vector drawing made for this study. None is final art.
- The field and the names were read on 10 December 2026 (round two's on 11 December); what could not be verified is listed in
  each document. **No legal trademark search was done.**
- No person outside the project has seen any of this. The critiques are four readings by fresh
  contexts of the same model that drew the marks, each given only the page and a role. They are
  a filter, not evidence of how people will read the marks.
