# HyperMe design system (macOS)

Required reading before any UI work. HyperMe must look and behave like a native Mac app, not a web
page in a window. The rules below come from Apple's Human Interface Guidelines (HIG), the values
AppKit itself reports on macOS 26, and the write-ups listed under "Sources"; where a value is our
own convention rather than Apple's, it says so. The values live in one file, `app/web/src/lib/ui/tokens.css`;
every other style in `app/web/src` uses them through `var(--…)`, and a test enforces it (see
"Checks").

Owner decision, 27 November 2026: stay on Rust and Tauri, and adopt a strict macOS design system.
The "awkward on Mac" look and the square corners came from faking window chrome in CSS (a
transparent window with a painted card and shadow). This page exists so that does not happen again.

## Windows

- **Every normal window uses native chrome.** Decorations on, the native shadow on, and an overlay
  title bar with a hidden title (`TitleBarStyle::Overlay` and `hidden_title(true)` in Tauri's
  window builder), so macOS draws the rounded corners, the shadow and the traffic lights, and the
  window shows its key and inactive states itself (the HIG asks custom chrome to reproduce them).
  The page leaves `--title-bar-height` free at the top for the traffic lights and marks a drag
  region with `data-tauri-drag-region`, which needs the `core:window:allow-start-dragging`
  permission and covers only the element that carries it, not its children.
- **Only the pill may be transparent.** It is an `NSPanel` with no decorations; its shape is the
  capsule drawn by the page. Its shadow is macOS's own (`has_shadow` and `invalidateShadow` after each
  resize), so it follows the capsule and the card; the 14-point bead has none, because macOS draws
  its outline in steps (docs/results/2026-11-28-pill-shadow.md). *Amended by spec 1364:* so may the
  black dictation pill's own window, "Dictation pill", which Swift draws over Hyper; its shadow is
  macOS's too, taken again once the pill is all there.
- **A page never draws window corners or a window shadow.** A sheet, popover or dialog is drawn
  inside a native window's content, never as its own transparent window. A transparent window gets
  no correct system shadow (the shadow follows the window's shape only when `invalidateShadow` is
  called after it is drawn), and macOS drew a square one around ours: the corner bug, hit twice in
  November 2026. A child web view inside a rounded transparent window has the same problem (Tauri
  issue 14165, open).
- **Sheets** follow the HIG: a card with rounded corners over the dimmed window it belongs to, one
  at a time, with a sensible default size, closed by its button or Esc. Settings is such a sheet,
  inside the Home window's page.
- **No vibrancy in CSS.** Translucent materials come only from native materials
  (`NSVisualEffectView`), never `backdrop-filter`.
- A window opens where the user left it, at a sensible minimum size, and frees its web view when
  it closes (memory budgets in `CLAUDE.md`).

## Type

- Font: the system font only, `--font-system` (`-apple-system, BlinkMacSystemFont`, which is SF
  Pro). No web fonts, no `ui-rounded`, no SF Pro Rounded.
- Sizes are the macOS text styles. Use the name for its role, not the size you want.

| Token | Size / line | Weight | Use |
| --- | --- | --- | --- |
| `--text-large-title` | 26 / 32 | bold | The one title of a page (Home's section titles) |
| `--text-title1` | 22 / 26 | regular or bold | Onboarding step titles |
| `--text-title2` | 17 / 22 | regular or semibold | Sheet and card titles |
| `--text-title3` | 15 / 20 | regular or semibold | Group titles inside a page |
| `--text-headline` | 13 / 16 | bold | Emphasised body, row titles |
| `--text-body` | 13 / 16 | regular | Default text, controls |
| `--text-callout` | 12 / 15 | regular | Secondary text beside controls |
| `--text-subheadline` | 11 / 14 | regular | Meta lines, section labels |
| `--text-footnote` | 10 / 13 | regular | Footnotes |
| `--text-caption` | 10 / 13 | regular (Caption 1) or medium (Caption 2) | Captions, small badges |

Weights are `--weight-regular`, `--weight-medium`, `--weight-semibold` and `--weight-bold`.

## Spacing and size

- **4-point grid only** (a house rule: Apple publishes no spacing grid or window margin for
  macOS): `--space-1` 4, `--space-2` 8, `--space-3` 12, `--space-4` 16, `--space-5`
  20, `--space-6` 24, `--space-8` 32. Padding, margin and gap use these and `0`, nothing else.
- **Radii:** `--radius-small` 5 (small controls, tags), `--radius-control` 6 (buttons, fields,
  rows), `--radius-card` 10 (cards, popovers, menus), `--radius-sheet` 12 (sheets, the pill's
  cards), `--radius-capsule` 999 (the pill, the dot, toggles, badges). Apple gives no figure for
  control or sheet radii; these are ours, chosen to sit inside macOS 26's window corners (about 16
  for a window with a title bar only, larger with a toolbar; unofficial, see Sources).
- **Controls** follow the frame heights AppKit gives push buttons and pop-up buttons on macOS 26
  (measured with `fittingSize` on 27 November 2026; the HIG gives no macOS heights): regular
  `--control-height` 24, small `--control-height-small` 20, mini `--control-height-mini` 16, large
  `--control-height-large` 28. Text fields are 24 regular. Horizontal padding is
  `--control-padding-x` 8 (12 for large). List rows are `--row-height` 28, the sidebar
  `--sidebar-width` 208. Older macOS versions drew regular controls at 22; we follow macOS 26.

## Colour

- Use the semantic tokens, never a raw colour. Their values are what AppKit's `NSColor` reports on
  macOS 26 (the HIG lists the names, not values; the system colours changed on 9 June 2025): `--color-label`, `--color-label-secondary`,
  `--color-label-tertiary`, `--color-label-quaternary`, `--color-separator`, `--color-window-bg`,
  `--color-content-bg`, `--color-sidebar-bg`, `--color-card-bg`, `--color-control-bg`,
  `--color-control-border`, `--color-hover`, `--color-pressed`, `--color-selected`, `--color-fill`,
  `--color-scrim`, the system colours (`--color-red`, `--color-orange`, `--color-green`,
  `--color-yellow`, `--color-blue`, each with a `-text` variant that meets contrast on the content background;
  `--color-blue-soft`, `--color-green-soft` and `--color-orange-soft` are their soft fills, for a
  tag's tint under its `-text` colour; `--color-teal-text` and `--color-teal-soft` mark Linear in a
  task row, teal so its tint never reads as the selected row (owner, #1048, 17 December 2026)) and
  the shadows `--shadow-card`, `--shadow-popover`, `--shadow-sheet`.
- The accent is Hyper violet: `--color-accent` (focus rings, selection, the main button),
  `--color-accent-text` (violet text), `--color-accent-soft` and `--color-accent-selected`
  (selected rows), `--color-on-accent` (text on the accent; at small sizes on
  `--color-accent-strong`, where it reaches 5.4:1). `--color-accent-selected-solid` is the selected
  fill already laid on the content background, one opaque colour for a block that must hide what
  is under it: WebKit sometimes painted a background colour over a tint layered on it (#1130).
- A second account's events are blue: `--color-blue-strong` (white text on it reaches 4.7:1) and,
  past, `--color-blue-selected-solid` under `--color-blue-text` (#1363).
- Light and dark come from `prefers-color-scheme`; every token has both values in `tokens.css`.
- The pill and its cards stay dark in both appearances: `--color-pill-*`, with the state colours
  `--color-recording`, `--color-done` and `--color-raw` (docs/UX.md, "Visual language").
- Colour is never the only signal: a state also has an icon or a word. Text meets WCAG AA.
- Honour `prefers-reduced-transparency` (the scrim and hovers turn opaque; `tokens.css` does it)
  and `prefers-reduced-motion` (all durations become 0; motion uses `--duration` and `--easing`).
  The native quick panel keeps a 100 ms fade instead (spec 1049, 5.1).

## Behaviour

- **Cursor:** the default arrow everywhere, buttons included. The hand only for a link that opens
  the browser (Evil Martians; Raycast does the same).
- **Selection:** interface text is not selectable (`user-select: none` on the body). Content is:
  transcripts, history items, dictionary entries, anything the user may want to copy.
- **Context menus** where a Mac app has them (rows of a list: copy, delete).
- **Hover is minimal** (Evil Martians): a faint `--color-hover` fill on rows and borderless buttons, nothing that
  moves. One exception, the owner's (#1048, 17 December 2026): a task row in Today grows on hover
  or keyboard focus to show its actions on a line under its text, and the rows below move down;
  nothing on the row itself moves and no button ever covers its text. A mail row and an open to-do
  in the native quick panel do the same (spec 1049, 5.6; spec 1291, R-20). **Pressed** (`--color-pressed`) and **selected** (`--color-accent-selected`, or
  `--color-selected` when the window is not key) are always clear.
- **Disabled:** a disabled control shows its label in `--color-label-tertiary`, has no accent fill
  (a disabled primary button looks like a disabled default button) and shows no hover or pressed change.
- **Primary buttons:** a page never sets the fill of a primary button itself; the shared button
  (`Button`, `ui-button primary`, `button.main` under `ui-native`) owns it in every state, pressed
  included (`--color-accent-strong`).
- **Scrolling:** the page itself never bounces or scrolls (`overscroll-behavior: none`, `overflow:
  hidden` on the body); only content areas scroll.
- **Focus:** keyboard focus shows a ring in the accent (`--focus-ring-width` of
  `--color-focus-ring`), only for keyboard focus (`:focus-visible`). A sheet that has the focus itself,
  because the control that had it was turned off, shows no ring: Space and Enter press nothing there.
- **Keyboard:** everything is reachable by Tab; Enter confirms the default button, Esc closes a
  sheet, popover or card; arrows move in lists and segmented controls; `⌘,` opens Settings.
- **Motion:** short, from the element's own position, never decorative.

## Components

Built only from tokens, in one shared CSS file, the same on every page: button (default, primary,
borderless), field, toggle, segmented control, list row, card, menu. A page adds layout, never its
own look for a control. The file is `app/web/src/lib/ui/components.css`; every page's `main.ts`
imports `tokens.css`, then `components.css`. Its classes carry a `ui-` prefix (`ui-button primary`, `ui-field`,
`ui-switch`, `ui-segmented`, `ui-row`, `ui-card`, `ui-menu`), and it holds the behaviour every page
shares (arrow cursor, non-selectable interface text, focus ring, no page bounce).

Pages written in Svelte (spec 257) use the same controls as components in `app/web/src/lib/ui/`:
`Button`, `Field`, `Select`, `Switch`, `Segmented`, `Row`, `Card` with `CardRow`, `Menu` and
`Sheet`, each with its own styles from the tokens. `app/web/gallery.html` shows every one in its
states; the screenshot checks build it (`HYPERME_GALLERY=1`), the app never does.

## Other platforms (later)

Linux gets `tokens-linux.css` from the GNOME HIG (Adwaita) and Windows `tokens-windows.css` from
Fluent 2, with the same token names. Components and pages stay the same; only the tokens file
changes. Window rules follow each platform's own chrome.

## Sources

Read on 27 November 2026.

- Apple HIG: [Typography](https://developer.apple.com/design/human-interface-guidelines/typography)
  (macOS text styles, sizes, line heights and weights),
  [Color](https://developer.apple.com/design/human-interface-guidelines/color) (semantic colour
  names; updated system colours, 9 June 2025),
  [Layout](https://developer.apple.com/design/human-interface-guidelines/layout) (no macOS grid or
  margin given), [Windows](https://developer.apple.com/design/human-interface-guidelines/windows),
  [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets),
  [Materials](https://developer.apple.com/design/human-interface-guidelines/materials),
  [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons) (no macOS
  heights or radius given).
- Colour values and control heights: read from AppKit (`NSColor`, `NSButton.fittingSize`,
  `NSPopUpButton`, `NSTextField`) on macOS 26.6 by `scripts/macos-system-values.swift`, 27 November
  2026. Run it again on a new macOS and update `tokens.css`.
- [NSWindow invalidateShadow()](https://developer.apple.com/documentation/appkit/nswindow/invalidateshadow()):
  the shadow is recomputed from the window's current shape when asked.
- Tauri 2: [Window customization](https://v2.tauri.app/learn/window-customization/) (drag regions,
  window permissions), the `TitleBarStyle` and `WebviewWindowBuilder` API on docs.rs,
  [issue 14165](https://github.com/tauri-apps/tauri/issues/14165) (child web view in a rounded
  transparent window draws square corners; open).
- [window-vibrancy](https://docs.rs/window-vibrancy) 0.8: `apply_vibrancy` with an
  `NSVisualEffectMaterial` and a corner radius, and `apply_liquid_glass` on macOS 26.
- Evil Martians, [How to make absolutely any app look like a macOS app](https://evilmartians.com/chronicles/how-to-make-absolutely-any-app-look-like-a-macos-app)
  (16 June 2022): default cursor, non-selectable interface text, no hover on controls, sparing
  accent colour, context menus.
- Raycast, [A technical deep dive into the new Raycast](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
  (14 May 2026): web views on a native window background, native windows for popovers and
  tooltips, Settings as its own native window, no pointer cursor, little hover.
- macOS 26 window corners vary by window type, about 16 pt with a title bar only (unofficial:
  [Mozilla bug 2053333](https://bugzilla.mozilla.org/show_bug.cgi?id=2053333),
  [Michael Tsai, 16 October 2025](https://mjtsai.com/blog/2025/10/16/tahoe-window-corners/)).

## Checks

- `cargo test -p hyperme-app --test design_tokens`: every Svelte component and stylesheet in
  `app/web/src` (all but `tokens.css` itself) uses tokens for `border-radius`, `padding`,
  `margin`, `gap`, `font-size`, `font-family`, `font`, colours and shadows; only `0`, `auto` and
  CSS-wide keywords pass raw.
- `app/ui-tests` (Playwright): builds the pages (`app/web`), then shows every page in WebKit (the
  engine of macOS's web view) at a fixed size, light and dark, with fixture data from
  `mock-tauri.js` in place of Tauri's API. Each page gets a layout check (no text runs past its
  box unless an ellipsis cuts it, and no two pieces of text overlap) and an image compared with
  the approved one in `app/ui-tests/approved/`.
- The images are compared on a pinned Mac runner, `macos-26`, by the "Look" workflow
  (`.github/workflows/pages-look.yml`) on every pull request that can change a page, with
  Playwright's `ssim-cie94` comparator at 0 differing pixels: a card's corner radius moved by 2
  points fails. The approved images are made on that runner, never on a developer's Mac, whose
  system draws a few pixels differently (spec 671, R-25). The bubble's offscreen renders are held
  the same way, in the same workflow. Each run keeps a side-by-side sheet as an artifact. What it
  does not see: a colour that moves by about one just-noticeable step (ΔE94 ≤ 1), and pixels the
  comparator takes for anti-aliasing; a check that matters for those reads the computed style.
  The job also fails when an approved image is compared by no test (`scripts/look-shots.sh`).
- After a change you mean to make: add the label "approve images" to the pull request (or run the
  "Approve images" workflow on the branch), read its sheet, download its images
  (`gh run download <run> -n approved-images-pages`) into the checkout, and commit them with the
  change. On a pull request the images are made from its merge with `master`, as the comparison
  runs. `npm run update` on a Mac stays for looking at a change; its images are not committed.
- Locally and on Linux: `npm run test:behaviour` runs every check but the images (Playwright's
  `--ignore-snapshots`); CI's `pages` job runs the same. `PORT=4183 npm run test:behaviour`
  serves the pages on another port when another worktree is already using 4173.
- A page that needs new data adds it to `mock-tauri.js`: synthetic data only, never a real
  dictation.

