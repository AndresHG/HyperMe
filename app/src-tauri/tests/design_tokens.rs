//! The design-token lint (docs/DESIGN.md, "Checks"): pages take sizes, fonts and colours from
//! `tokens.css` through `var(--…)`, never as raw values. Every Svelte component and stylesheet in
//! `app/web/src` is held to it (spec 257, AC-3), the shared `components.css` included.

use std::path::{Path, PathBuf};

/// Properties whose lengths must be tokens (`0`, `auto` and keywords pass).
const SIZED: &[&str] = &[
    "border-radius",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-inline",
    "padding-block",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "margin-inline",
    "margin-block",
    "gap",
    "row-gap",
    "column-gap",
    "font-size",
    "font-family",
];

/// Properties that may mix lengths with a colour; only the colour must be a token.
const COLOURED: &[&str] = &[
    "color",
    "background",
    "background-color",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-color",
    "outline",
    "outline-color",
    "box-shadow",
    "fill",
    "stroke",
    "caret-color",
    "accent-color",
    "text-decoration-color",
];

const NAMED_COLOURS: &[&str] = &[
    "white",
    "black",
    "red",
    "green",
    "blue",
    "gray",
    "grey",
    "orange",
    "yellow",
    "purple",
    "violet",
    "canvas",
    "canvastext",
    "buttonface",
    "buttontext",
    "field",
    "fieldtext",
    "highlight",
    "graytext",
];

/// Where the pages' sources live.
fn web_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/src")
}

/// The one file where raw values live.
fn tokens_path() -> PathBuf {
    web_src().join("lib/ui/tokens.css")
}

/// Every Svelte component and stylesheet under `dir`, as paths.
fn web_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            web_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|e| e == "svelte" || e == "css")
        {
            found.push(path);
        }
    }
}

/// The CSS of a file: a stylesheet as is; for HTML, its `<style>` blocks and `style="…"`
/// attributes.
fn css_of(name: &str, text: &str) -> String {
    if name.ends_with(".css") {
        return text.to_owned();
    }
    let mut css = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<style") {
        let Some(open_end) = rest[start..].find('>') else {
            break;
        };
        let body = &rest[start + open_end + 1..];
        let end = body.find("</style>").unwrap_or(body.len());
        css.push_str(&body[..end]);
        css.push('\n');
        rest = &body[end..];
    }
    let mut rest = text;
    while let Some(at) = rest.find(" style=\"") {
        let body = &rest[at + 8..];
        let end = body.find('"').unwrap_or(body.len());
        css.push_str(&body[..end]);
        css.push_str(";\n");
        rest = &body[end..];
    }
    css
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn is_raw_colour(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if [
        "rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklch(",
    ]
    .iter()
    .any(|f| lower.contains(f))
    {
        return true;
    }
    let hex = lower.split('#').skip(1).any(|after| {
        let digits = after.chars().take_while(char::is_ascii_hexdigit).count();
        matches!(digits, 3 | 4 | 6 | 8)
    });
    hex || lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .any(|word| NAMED_COLOURS.contains(&word))
}

/// A sized value may hold tokens, keywords and plain numbers (as in `calc(-1 * var(--space-2))`),
/// but no length or percentage of its own.
fn is_raw_size(value: &str) -> bool {
    let mut rest = value.to_owned();
    while let Some(at) = rest.find("var(") {
        let end = rest[at..].find(')').map_or(rest.len(), |e| at + e + 1);
        rest.replace_range(at..end, " ");
    }
    let bytes = rest.as_bytes();
    (0..bytes.len()).any(|i| {
        bytes[i].is_ascii_digit()
            && ["px", "em", "rem", "pt", "%", "vh", "vw", "ch"]
                .iter()
                .any(|u| rest[i + 1..].starts_with(u))
    })
}

/// `property: value` declarations that use a raw value where a token belongs.
fn violations(css: &str) -> Vec<String> {
    let css = strip_comments(css).replace(['{', '}'], ";");
    let mut found = Vec::new();
    for decl in css.split(';') {
        let Some((name, value)) = decl.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().trim_end_matches("!important").trim();
        if value.is_empty() {
            continue;
        }
        let raw = if name == "font" {
            // `font: inherit` passes; any other shorthand must name a token for size and family.
            value != "inherit" && !(value.contains("var(--text") && value.contains("var(--font"))
        } else if name == "font-family" {
            !value.contains("var(--font") && value != "inherit"
        } else if SIZED.contains(&name.as_str()) {
            is_raw_size(value)
        } else if COLOURED.contains(&name.as_str()) || name.starts_with("--") {
            is_raw_colour(value)
        } else {
            false
        };
        if raw {
            found.push(format!("{name}: {value}"));
        }
    }
    found
}

#[test]
fn migrated_pages_use_the_tokens() {
    let mut files = Vec::new();
    web_files(&web_src(), &mut files);
    files.retain(|path| *path != tokens_path());
    assert!(
        files.iter().any(|p| p.ends_with("lib/ui/components.css")),
        "components.css is held to the tokens"
    );
    assert!(
        files
            .iter()
            .any(|p| p.extension().is_some_and(|e| e == "svelte")),
        "no Svelte component found in app/web/src"
    );
    let mut report = Vec::new();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        for v in violations(&css_of(&name, &text)) {
            report.push(format!("{name}: {v}"));
        }
    }
    assert!(
        report.is_empty(),
        "raw values where a token belongs (docs/DESIGN.md):\n{}",
        report.join("\n")
    );
}

/// Spec 577 AC-2 (the style coordinator's answer 10): the draft panel is held to the tokens,
/// sizes and heights included, and its 20 pt text line is the named leading token.
#[test]
fn the_draft_panel_uses_only_tokens() {
    let path = web_src().join("pill/DraftPanel.svelte");
    let text = std::fs::read_to_string(&path).expect("pill/DraftPanel.svelte");
    let css = css_of("DraftPanel.svelte", &text);
    assert!(violations(&css).is_empty(), "{:?}", violations(&css));
    let css = strip_comments(&css).replace(['{', '}'], ";");
    let mut leading = 0;
    for decl in css.split(';') {
        let Some((name, value)) = decl.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if ["line-height", "height", "min-height", "max-height", "width"].contains(&name) {
            assert!(!is_raw_size(value), "{name}: {value}");
        }
        if name == "line-height" {
            assert!(value.starts_with("var(--leading-"), "line-height: {value}");
            leading += usize::from(value == "var(--leading-line)");
        }
    }
    assert!(leading > 0, "the text's 20 pt line is var(--leading-line)");
}

/// The lint itself: it must catch each kind of raw value and pass tokens and keywords.
#[test]
fn the_lint_catches_raw_values() {
    let bad = "a { padding: 7px 10px; border-radius: 8px; font-size: 13px; gap: 3px; \
               font-family: ui-rounded; color: #111; background: rgba(0,0,0,.1); \
               border: 1px solid white; box-shadow: 0 1px 2px black; --local: #fff; \
               font: 700 15px -apple-system; }";
    assert_eq!(violations(bad).len(), 11, "{:?}", violations(bad));
    let good = "/* padding: 3px */ a:hover { padding: var(--space-1) var(--space-2); margin: 0 auto; \
                border-radius: var(--radius-control); font: inherit; color: var(--color-label); \
                margin: calc(-1 * var(--space-2)) 0 0; \
                border: var(--border-width) solid var(--color-separator); gap: var(--space-2); \
                background: transparent; font-family: var(--font-system); \
                font: var(--weight-bold) var(--text-title3) var(--font-system); }";
    assert!(violations(good).is_empty(), "{:?}", violations(good));
    let html = "<style>a { gap: 5px }</style><b style=\"color: red\">x</b>";
    assert_eq!(violations(&css_of("x.html", html)).len(), 2);
}

/// The tokens file holds the whole scale, both appearances and the accessibility media queries,
/// and only the system font.
#[test]
fn the_tokens_hold_the_scale() {
    let tokens = std::fs::read_to_string(tokens_path()).unwrap();
    for token in [
        "--font-system: -apple-system, BlinkMacSystemFont",
        "--text-large-title: 26px",
        "--text-body: 13px",
        "--text-caption: 10px",
        "--space-1: 4px",
        "--space-8: 32px",
        "--radius-small: 5px",
        "--radius-control: 6px",
        "--radius-card: 10px",
        "--radius-sheet: 12px",
        "--radius-capsule: 999px",
        "--control-height: 24px",
        "--leading-line: 20px",
        "@media (prefers-color-scheme: dark)",
        "@media (prefers-reduced-motion: reduce)",
        "@media (prefers-reduced-transparency: reduce)",
    ] {
        assert!(tokens.contains(token), "tokens.css lacks {token}");
    }
    assert!(!tokens.contains("ui-rounded") && !tokens.contains("@import"));
    // Spacing is the 4-point grid only.
    for line in tokens
        .lines()
        .filter(|l| l.trim_start().starts_with("--space-"))
    {
        let px: u32 = line
            .split(':')
            .nth(1)
            .unwrap()
            .trim()
            .trim_end_matches(';')
            .trim_end_matches("px")
            .parse()
            .unwrap();
        assert_eq!(px % 4, 0, "{line}");
    }
}

/// The declarations of the first block that `selector` opens in `css`, after `from`.
fn block_after(css: &str, from: &str, selector: &str) -> Vec<String> {
    let start = css
        .find(from)
        .unwrap_or_else(|| panic!("tokens.css lacks {from}"));
    let rest = &css[start..];
    let open = rest
        .find(selector)
        .unwrap_or_else(|| panic!("no {selector} after {from}"))
        + selector.len();
    let body = &rest[open..];
    let body = &body[body.find('{').unwrap() + 1..];
    let body = &body[..body.find('}').unwrap()];
    let mut out: Vec<String> = strip_comments(body)
        .split(';')
        .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|d| !d.is_empty())
        .collect();
    out.sort();
    out
}

/// Spec 391, R-15: the quick sheet is dark in both appearances and draws Home's own pieces, so
/// `.scheme-dark` gives a subtree the dark values; it must hold exactly the dark block's
/// declarations, so the two never drift.
#[test]
fn the_dark_scope_matches_the_dark_appearance() {
    let tokens = std::fs::read_to_string(tokens_path()).unwrap();
    let dark = block_after(&tokens, "@media (prefers-color-scheme: dark)", ":root");
    let scoped = block_after(&tokens, "/* The dark scope", ".scheme-dark");
    assert!(!dark.is_empty());
    assert_eq!(scoped, dark);
}

/// PR 265 regression: `State.svelte` beside `state.svelte.ts` built on Linux, but on macOS, whose
/// file names ignore case, `import … from './state.svelte'` found the component and the build
/// failed. No two files in a folder of `app/web/src` may share a name, or the name an import uses
/// (without `.ts` or `.js`), when case is ignored.
#[test]
fn no_two_web_files_differ_only_in_case() {
    fn walk(dir: &Path, clashes: &mut Vec<String>) {
        let mut seen = std::collections::HashMap::<String, String>::new();
        for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, clashes);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let import = lower
                .strip_suffix(".ts")
                .or_else(|| lower.strip_suffix(".js"))
                .map(str::to_owned);
            for key in std::iter::once(lower.clone()).chain(import) {
                if let Some(other) = seen.insert(key, name.clone()) {
                    clashes.push(format!("{}: {other} and {name}", dir.display()));
                }
            }
        }
    }
    let mut clashes = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/src"),
        &mut clashes,
    );
    assert!(
        clashes.is_empty(),
        "names that clash on macOS:\n{}",
        clashes.join("\n")
    );
}
