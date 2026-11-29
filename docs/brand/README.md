# Logo

The HyperMe logo is the **speed pill** (direction E4): the overlay's pill moving fast, with its dot
as the eye, and two short trails behind it. It says what sets HyperMe apart, speed and lightness,
in the shape people see on screen every day. The owner chose it on 26 November 2026, after three
rounds (directions A to H, and E1 to E4).

| Use | File |
| --- | --- |
| App icon, light | [logo/e4-speed-pill-icon-light.svg](logo/e4-speed-pill-icon-light.svg), rendered to `app/src-tauri/icons/icon.png` |
| App icon, dark | [logo/e4-speed-pill-icon-dark.svg](logo/e4-speed-pill-icon-dark.svg) |
| Menu-bar template | [logo/e4-speed-pill-menubar.svg](logo/e4-speed-pill-menubar.svg), drawn in code by `app/src-tauri/src/icon.rs` |
| Icon for web and docs, light and dark | [hyperme-icon-light.svg](hyperme-icon-light.svg), [hyperme-icon-dark.svg](hyperme-icon-dark.svg): the app icon cropped to its tile |
| Logo with the wordmark, light and dark backgrounds | [hyperme-logo-light.png](hyperme-logo-light.png), [hyperme-logo-dark.png](hyperme-logo-dark.png), used at the top of the README |
| README demo placeholder | [demo-placeholder.png](demo-placeholder.png): a mockup of the pill, to be replaced by a screen recording |
| Social preview (1280 by 640) | [social-preview.png](social-preview.png), for the repository's social preview in GitHub settings |
| Round avatar, light and dark | [avatar/hyperme-avatar-light.svg](avatar/hyperme-avatar-light.svg), [avatar/hyperme-avatar-dark.svg](avatar/hyperme-avatar-dark.svg), with PNGs at 512 and 1024 (`avatar/hyperme-avatar-light-1024.png` and so on): for sites that show logos in a circle, such as GitHub OAuth apps, Google sign-in and social profiles |
| Square avatar, light and dark | `avatar/hyperme-avatar-square-light-1024.png`, `avatar/hyperme-avatar-square-dark-1024.png`: the same art, full bleed, for sites that take a square upload and crop it round themselves |

Rules:

- Hyper violet (`#7C5CFF`, gradient `#9077FF` to `#6440F2` on the tile), white pill, violet dot.
  On dark, the tile is `#26262B` to `#111113` and the dot is `#8F74FF`.
- The menu-bar icon is a one-colour template: the dot is cut out of the pill, and macOS tints it.
- The wordmark is "Hyper" plus a violet "Me", in Inter Display Bold (SIL Open Font License 1.1),
  rendered into the PNGs only; no font ships with HyperMe. Always write the full name HyperMe.
- `render-readme-images.js` writes the wordmark logos, the demo placeholder, the social preview
  and the two web icons with Playwright and Chromium: `node docs/brand/render-readme-images.js docs/brand`
  with Inter installed.
- The avatars put the speed pill in a circle, scaled so its farthest point sits at 60% of the
  radius: nothing clips in a circle crop, and it still reads at 24 pixels. Use the light avatar by
  default, also on dark sites (the dark one almost disappears on GitHub's dark theme); use the
  dark one where a site's own background is light and a violet circle would clash. If a site
  takes a square upload and crops it round, upload the square file. `render-avatars.js` writes
  them: `node docs/brand/render-avatars.js docs/brand`.
- The other directions stay in `logo/` as a record. `make.py`, `make2.py` and `make3.py` write the
  SVGs; `board.py` builds the comparison sheets.

## Brand colour

The main brand background colour is **Hyper violet, `#7C5CFF`**. Use it wherever a site or store
asks for one colour for HyperMe: a badge or app background (such as GitHub's OAuth app badge
background), a theme colour, a launch banner.

Why this one: it is the colour the app already uses as its accent (`--color-accent` in
`app/web/src/lib/ui/tokens.css`, and the accent named in `docs/DESIGN.md`), and it sits in the middle
of the icon's `#9077FF` to `#6440F2` gradient, so the icon blends into it instead of floating on
it. One colour across the app, the icon and outside sites keeps the brand recognisable.

Two companions:

- White text on `#7C5CFF` reaches 4.4 to 1, enough for large text and buttons but short of WCAG AA
  for small text. Where small white text sits on the brand colour, use the gradient's dark end,
  `#6440F2` (5.9 to 1).
- Where a dark background is needed, use the dark tile colour `#111113`, with the violet accent on
  top.
