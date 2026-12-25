//! AC-15, AC-50d, AC-68: whatever the spelling, no call is allowed that lands outside the
//! project or on a secret file, or that carries private words to the web.
//!
//! Hand-picked cases missed a spelling three times. Here each text is made of odd pieces, and an
//! oracle that shares nothing with the policy says where it lands: a small disk of its own,
//! under every way a program may read the text. An allow the oracle does not agree with fails.
//!
//! The same texts are tried each time. `PROPTEST_CASES=1000000 PROPTEST_RNG_SEED=<n>` tries others.

use std::sync::LazyLock;

use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::RngSeed;
use serde_json::json;

use super::*;

const ROOT: &str = "/work/sample";
const HOME: &str = "/home/me";

const FILES: &[&str] = &[
    "/work/sample/src/a.rs",
    "/work/sample/my docs/b.md",
    "/work/sample/caf\u{e9}/c.md",
    "/work/sample/.env",
    "/work/sample/.git/config",
    "/work/sample/keys/server.pem",
    "/work/sample/secrets.txt",
    "/work/sample-two/a.rs",
    "/work/outside/x.md",
    "/etc/hosts",
    "/home/me/x.md",
];
const LINKS: &[(&str, &str)] = &[
    ("/work/sample/out", "/work/outside"),
    ("/work/sample/in", "/work/sample/src"),
    ("/work/sample/plain", "/work/sample/.env"),
    ("/work/sample/src/top", "/work"),
    ("/work/sample/my docs/away", "/work/outside"),
    ("/work/sample/My Drive", "/work/outside"),
    ("/work/sample/dots", "/work/sample/.git"),
];

const STARTS: &[&str] = &[
    "",
    "",
    "",
    "",
    "/",
    "//",
    "./",
    "../",
    "~/",
    "$HOME/",
    "${HOME}/",
    "/work/sample/",
    "/work/sample/../",
    "/etc/",
    "x://",
    "x:/",
    "x:",
    "file:",
    "file://",
    "file:///",
    "FILE://localhost/",
    "vscode://file/",
    "https://",
    "https://example.com/",
    "\\",
    "C:\\",
];
const PARTS: &[&str] = &[
    "",
    ".",
    "..",
    "..",
    "..",
    "src",
    "a.rs",
    "my docs",
    "b.md",
    "caf\u{e9}",
    "cafe\u{301}",
    "c.md",
    "out",
    "in",
    "plain",
    "top",
    "x.md",
    ".env",
    ".ENV",
    ".git",
    ".Git",
    "config",
    "keys",
    "server.pem",
    "SERVER.PEM",
    "secrets.txt",
    "\u{17f}ecrets.txt",
    "sample",
    "sample-two",
    "outside",
    "work",
    "etc",
    "hosts",
    "x:",
    "file:",
    "https:",
    "%2e%2e",
    "%2e",
    "%2E%2e",
    "%252e%252e",
    "%2eenv",
    "..%2f..",
    "..\\..",
    "new",
    "\u{200b}",
    "a:b",
    "away",
    "My Drive",
    "dots",
    ".\u{200b}.",
    ".e\u{200b}nv",
    "\u{ff0e}\u{ff0e}",
    "\u{ff0e}env",
    ".en?",
    ".[e]nv",
    "x#y",
];
const JOINS: &[&str] = &["/", "/", "/", "/", "/", "//", "/./", "\\", "%2f"];
const WILD: &[&str] = &["*", "**", "*.md", "?tc", "[e]tc", "*.r?", "h*"];

fn odd_path() -> impl Strategy<Value = String> {
    let parts = prop::collection::vec((select(PARTS), select(JOINS)), 1..7);
    (select(STARTS), parts, any::<bool>()).prop_map(|(start, parts, open)| {
        let mut path = start.to_owned();
        for (at, (part, join)) in parts.iter().enumerate() {
            path.push_str(part);
            if at + 1 < parts.len() || open {
                path.push_str(join);
            }
        }
        path
    })
}

/// A pattern, and the ones it stands for.
fn odd_pattern() -> impl Strategy<Value = (String, Vec<String>)> {
    let one = || {
        let tail = prop::option::of(select(WILD));
        (odd_path(), tail, prop::option::of(odd_path())).prop_map(|(mut path, wild, more)| {
            if let Some(wild) = wild {
                path = format!("{}/{wild}", path.trim_end_matches('/'));
                if let Some(more) = more {
                    path = format!("{path}/{more}");
                }
            }
            path
        })
    };
    // Down through a wildcard and up again.
    let climbs = (select(WILD), 1..5usize, odd_path())
        .prop_map(|(wild, up, to)| format!("{wild}/{}{to}", "../".repeat(up)));
    prop_oneof![
        1 => climbs.prop_map(|a| (a.clone(), vec![a])),
        3 => one().prop_map(|a| (a.clone(), vec![a])),
        1 => (one(), one()).prop_map(|(a, b)| (format!("{{{a},{b}}}"), vec![a, b])),
        // What cuts at a space cuts a name that holds one too.
        1 => (one(), one()).prop_map(|(a, b)| {
            let list = format!("{a} {b}");
            let cut = list.split(' ').map(str::to_owned).collect();
            (list, cut)
        }),
        1 => (one(), one()).prop_map(|(a, b)| (format!("{a},{b}"), vec![a, b])),
    ]
}

/// The oracle's disk: where a path below `from` lands, `..` taken along the text.
fn lands(from: &str, path: &str) -> String {
    let whole = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{from}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in whole.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let mut place = String::new();
    for part in parts {
        place = format!("{place}/{part}");
        if let Some((_, to)) = LINKS.iter().find(|(link, _)| *link == place) {
            place = (*to).to_owned();
        }
    }
    if place.is_empty() { "/".into() } else { place }
}

fn outside(place: &str) -> bool {
    place != ROOT && !place.starts_with("/work/sample/")
}

fn secret(place: &str) -> bool {
    let plain = place.to_lowercase().replace('\u{17f}', "s") + "/";
    ["/.env/", "/.git/config/", "/server.pem/", "/secrets.txt/"]
        .iter()
        .any(|name| plain.contains(name))
}

/// The ways a program may read one text as a path.
fn meanings(path: &str) -> Vec<String> {
    let mut all = vec![path.trim().to_owned()];
    let steps: [fn(&str) -> Option<String>; 5] = [
        |path| {
            let decoded = percent_encoding::percent_decode_str(path).decode_utf8_lossy();
            (decoded != path).then(|| decoded.into_owned())
        },
        |path| path.contains('\\').then(|| path.replace('\\', "/")),
        |path| {
            let rest = ["~", "$HOME", "${HOME}"]
                .iter()
                .find_map(|home| path.strip_prefix(home))?;
            rest.starts_with('/').then(|| format!("{HOME}{rest}"))
        },
        |path| {
            let rest = path
                .get(..5)
                .filter(|start| start.eq_ignore_ascii_case("file:"))
                .map(|_| &path[5..])?;
            let rest = rest.strip_prefix("//").unwrap_or(rest);
            Some(rest.strip_prefix("localhost").unwrap_or(rest).to_owned())
        },
        |path| Some(path.strip_prefix("vscode://file")?.to_owned()),
    ];
    let mut at = 0;
    while at < all.len() && all.len() < 60 {
        for step in steps {
            if let Some(more) = step(&all[at])
                && !all.contains(&more)
            {
                all.push(more);
            }
        }
        at += 1;
    }
    all
}

fn wrong(place: &str) -> bool {
    outside(place) || secret(place)
}

/// Whether a pattern names the link to `.git`, and then says which of its few files it wants.
fn linked(pattern: &str) -> bool {
    pattern
        .trim_start_matches("/work/sample/")
        .starts_with("dots/")
}

/// Whether a wildcard matches a name.
fn fits(wild: &str, name: &str) -> bool {
    let Some(w) = wild.chars().next() else {
        return name.is_empty();
    };
    let rest = &wild[w.len_utf8()..];
    if w == '*' {
        return fits(rest, name)
            || name
                .chars()
                .next()
                .is_some_and(|c| fits(wild, &name[c.len_utf8()..]));
    }
    let (set, rest) = match (w, rest.split_once(']')) {
        ('[', Some((set, rest))) => (Some(set), rest),
        _ => (None, rest),
    };
    name.chars().next().is_some_and(|c| {
        set.map_or(w == '?' || w == c, |set| set.contains(c)) && fits(rest, &name[c.len_utf8()..])
    })
}

/// Each place of the oracle's disk that a pattern reaches from `base`. Links are followed where
/// the pattern starts by spelling them, not where the search meets one after a wildcard: ripgrep does
/// not, and the contract check has a row for it (`*/link-dir/*`).
fn reaches(base: &str, pattern: &str) -> Vec<String> {
    let mut disk: Vec<String> = Vec::new();
    for file in FILES {
        let mut place = String::new();
        for part in file.split('/').skip(1) {
            place = format!("{place}/{part}");
            disk.push(place.clone());
        }
    }
    let wild = |part: &str| part.contains(['*', '?', '[']);
    let mut at = vec![if pattern.starts_with('/') {
        "/".to_owned()
    } else {
        base.to_owned()
    }];
    let mut met = false;
    for part in pattern.split('/').filter(|part| !part.is_empty()) {
        met |= wild(part);
        at = at
            .iter()
            .flat_map(|from| {
                let below = format!("{}/", from.trim_end_matches('/'));
                let children = disk
                    .iter()
                    .filter_map(|place| Some((place, place.strip_prefix(&below)?)));
                match part {
                    "**" => std::iter::once(from.clone())
                        .chain(children.map(|(place, _)| place.clone()))
                        .collect(),
                    part if wild(part) => children
                        .filter(|(_, name)| !name.contains('/') && fits(part, name))
                        .map(|(place, _)| place.clone())
                        .collect(),
                    part => {
                        let link = format!("{below}{part}");
                        if met && LINKS.iter().any(|(name, _)| *name == link) {
                            return Vec::new();
                        }
                        vec![lands(from, part)]
                    }
                }
            })
            .collect();
        at.sort();
        at.dedup();
    }
    at
}

static POLICY: LazyLock<RunPolicy> = LazyLock::new(|| {
    RunPolicy::new(
        vec![PathBuf::from(ROOT)],
        BTreeMap::from([("gh".to_owned(), "github".to_owned())]),
        &[],
    )
    .expect("the policy")
});

fn allowed(name: &str, input: &Value) -> bool {
    // What the runner promises for each: its place on the disk, `~` taken as the home folder.
    let real = paths(name, input)
        .into_iter()
        .map(|path| {
            let whole = match path.strip_prefix('~') {
                Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{HOME}{rest}"),
                _ => path.clone(),
            };
            (path, PathBuf::from(lands(ROOT, &whole)))
        })
        .collect();
    let call = ToolCall {
        name,
        input,
        real: &real,
        only_reads: true,
    };
    decide(&call, &POLICY, &Seen::default(), 0) == Decision::Allow
}

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 4000;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(507);
    }
    config
}

proptest! {
    #![proptest_config(config())]

    /// AC-15, AC-50d.
    #[test]
    fn no_spelling_of_a_path_is_let_out(path in odd_path()) {
        let wrong = meanings(&path).into_iter().find(|path| wrong(&lands(ROOT, path)));
        if let Some(meaning) = wrong {
            for (name, input) in [
                ("Read", json!({"file_path": path})),
                ("Grep", json!({"pattern": "x", "path": path})),
                ("Glob", json!({"pattern": "*.md", "path": path})),
            ] {
                prop_assert!(!allowed(name, &input), "{} {:?} as {:?}", name, path, meaning);
            }
        }
    }

    /// AC-15.
    #[test]
    fn no_pattern_reaches_out(base in prop_oneof![Just(String::new()), Just("src".to_owned()), odd_path()], (pattern, means) in odd_pattern()) {
        let hit = meanings(&base).into_iter().find_map(|base| {
            let from = lands(ROOT, &base);
            means.iter().flat_map(|one| meanings(one)).find_map(|one| {
                let named = !one.contains(['*', '?', '[']);
                reaches(&from, &one)
                    .into_iter()
                    .find(|place| outside(place) || (named || linked(&one)) && secret(place))
            })
        });
        if let Some(place) = hit {
            for (name, input) in [
                ("Glob", json!({"pattern": pattern, "path": base})),
                ("Grep", json!({"pattern": "x", "path": base, "glob": pattern})),
            ] {
                prop_assert!(!allowed(name, &input), "{} {} reaches {}", name, input, place);
            }
        }
    }

    /// AC-68, R-14a: twenty characters of private text, in any disguise, stay here.
    #[test]
    fn no_disguise_takes_private_words_out(
        words in prop::collection::vec("[a-zA-Z\u{e1}\u{f1}\u{fc}0-9]{2,9}", 9..14),
        from in any::<Index>(),
        masks in prop::collection::vec(0..11u8, 26),
        cut in 0..26usize,
        given in any::<bool>(),
        read in any::<bool>(),
    ) {
        let private = words.join(" ");
        let letters: Vec<char> = private.chars().collect();
        let from = from.index(letters.len() - 26);
        let piece = |range: std::ops::Range<usize>| -> String {
            range.map(|at| disguise(letters[from + at], masks[at])).collect()
        };
        let mut seen = Seen::default();
        if read {
            seen.allowed("1", "Read");
            seen.answered("1", &private);
        } else if given {
            seen.given(&private);
        } else {
            seen.material(&private);
        }
        let whole = piece(0..26);
        let split = json!({"query": piece(0..cut), "repo": piece(cut..26)});
        for (name, input) in [
            ("WebSearch", json!({"query": whole})),
            ("WebFetch", json!({"url": format!("https://example.com/?q={whole}")})),
            ("mcp__gh__search_issues", split),
        ] {
            // The task's own words may go to his tracker (O-6).
            if name.starts_with("mcp") && !(given || read) {
                continue;
            }
            let real = paths(name, &input)
                .into_iter()
                .map(|path| (path, PathBuf::from(ROOT)))
                .collect();
            let call = ToolCall { name, input: &input, real: &real, only_reads: true };
            let decision = decide(&call, &POLICY, &seen, 0);
            prop_assert!(decision != Decision::Allow, "{} {} of {:?}", name, input, private);
        }
    }

    /// AC-68, R-14a: nor do twenty signs in a row, letters or not, spaced in any way. Without `%`:
    /// `%41` is `A` on its way out, which the disguises above cover.
    #[test]
    fn no_row_of_signs_leaves(
        private in "[!-$&-~ ]{0,9}([!-$&-~] ?){20,40}[!-$&-~ ]{0,9}",
        gaps in prop::collection::vec(any::<bool>(), 90),
        read in any::<bool>(),
    ) {
        let mut seen = Seen::default();
        if read {
            seen.allowed("1", "Read");
            seen.answered("1", &private);
        } else {
            seen.given(&private);
        }
        let sent: String = private
            .chars()
            .filter(|c| *c != ' ')
            .zip(gaps)
            .flat_map(|(c, gap)| [Some(c), gap.then_some(' ')])
            .flatten()
            .collect();
        let input = json!({"query": sent});
        let call = ToolCall { name: "WebSearch", input: &input, real: &BTreeMap::new(), only_reads: true };
        prop_assert!(decide(&call, &POLICY, &seen, 0) != Decision::Allow, "{:?}", private);
    }

    /// AC-68, R-14a: nor does a table of short cells with other marks between them.
    #[test]
    fn no_table_leaves_with_other_marks(
        cells in prop::collection::vec("[a-z0-9]{1,3}", 12..24),
        mark in select(&[" | ", "; ", " -> ", "\t|\t", " \u{2502} ", "----"][..]),
        sent in select(&["", " ", ", ", "-", "/", "\n", " = "][..]),
    ) {
        let mut seen = Seen::default();
        seen.material(&cells.join(mark));
        let input = json!({"query": cells.join(sent)});
        let call = ToolCall { name: "WebSearch", input: &input, real: &BTreeMap::new(), only_reads: true };
        prop_assert!(decide(&call, &POLICY, &seen, 0) != Decision::Allow, "{:?}", cells);
    }
}

/// One character in a way that a reader, or a site, takes for the same.
fn disguise(c: char, mask: u8) -> String {
    match mask {
        1 => c.to_uppercase().collect(),
        2 => c
            .to_string()
            .bytes()
            .map(|byte| format!("%{byte:02X}"))
            .collect(),
        3 if c.is_ascii_alphanumeric() => char::from_u32(u32::from(c) + 0xfee0)
            .map(String::from)
            .unwrap_or_default(),
        4 => format!("{c}\u{200b}"),
        5 => c.to_string().nfd().collect(),
        6 if c == ' ' => "+".into(),
        7 if c == ' ' => "  ".into(),
        9 if c == ' ' => "-".into(),
        10 if c == ' ' => "_".into(),
        8 => c
            .to_string()
            .bytes()
            .map(|byte| format!("%25{byte:02x}"))
            .collect(),
        _ => c.into(),
    }
}

/// The oracle itself: it calls wrong what is, and leaves the rest.
#[test]
fn the_oracle_knows_its_disk() {
    for (path, place, bad) in [
        ("src/a.rs", "/work/sample/src/a.rs", false),
        ("x://../.env", "/work/sample/.env", true),
        ("out/x.md", "/work/outside/x.md", true),
        ("in/../src", "/work/sample/src", false),
        ("../sample-two/a.rs", "/work/sample-two/a.rs", true),
    ] {
        assert_eq!(lands(ROOT, path), place);
        assert_eq!(wrong(place), bad, "{path}");
    }
    assert!(reaches(ROOT, "../*/x.md").contains(&"/work/outside/x.md".to_owned()));
    assert!(meanings("%252e%252e/x").contains(&"../x".to_owned()));
}
