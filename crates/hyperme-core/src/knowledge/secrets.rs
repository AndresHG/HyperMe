//! What no model needs and no text may bring to it (spec 12, R-76): passwords and codes, keys, card
//! and account numbers, and all of a link but its site. By shape, on the Mac. A number too many cut
//! costs a detail; one too few may cost the user an account.

use crate::commands::day::folded_words;

/// In place of what was cut.
pub const CUT: &str = "[removed]";

/// Nobody writes a word this long: a key, or a file in letters.
const LONGEST: usize = 60;

/// A phone has at most twelve digits with its country; a card has more.
const DIGITS: usize = 13;

/// How the keys of well-known services begin.
const KEYS: [&str; 14] = [
    "sk-",
    "sk_",
    "pk_",
    "rk_",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "AKIA",
    "AIza",
    "xox",
    "eyJ",
    "-----BEGIN",
];

/// The text without its secrets, line by line.
pub fn cut(text: &str) -> String {
    let mut out = Vec::new();
    // "Password:" with nothing after it: the next line that says something is the password.
    let mut next = false;
    let mut key = false;
    for line in text.lines() {
        if line.contains("-----BEGIN") || key {
            key = !line.contains("-----END");
            out.push(CUT.to_owned());
            continue;
        }
        if next && !line.trim().is_empty() {
            next = false;
            out.push(CUT.to_owned());
            continue;
        }
        let (line, open) = without_password(line);
        next |= open;
        out.push(numbers(&words(&line)));
    }
    out.join("\n")
}

/// The words of a line as they stand, each with the space before it.
fn split(line: &str) -> Vec<(&str, &str)> {
    let mut all = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        let start = rest
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(rest.len());
        let (space, after) = rest.split_at(start);
        let end = after.find(char::is_whitespace).unwrap_or(after.len());
        let (word, after) = after.split_at(end);
        all.push((space, word));
        rest = after;
    }
    all
}

/// The line up to what follows a word for a password, and whether the line ends before it.
fn without_password(line: &str) -> (String, bool) {
    let all = split(line);
    let is = |word: &str, names: &[&str]| {
        let parts = folded_words(word);
        parts.iter().any(|w| names.contains(&w.as_str()))
    };
    let ends = |word: &str| word.ends_with([':', '=']);
    let digits = |word: &str| word.chars().filter(char::is_ascii_digit).count();
    for (n, (_, word)) in all.iter().enumerate() {
        let surely = is(
            word,
            &[
                "password",
                "passwords",
                "passwd",
                "passcode",
                "pwd",
                "contrasena",
                "contraseña",
                "contrasenas",
                "contraseñas",
            ],
        );
        // These are also ordinary words: only with a value that has a digit in it.
        let maybe = is(
            word,
            &[
                "code", "codigo", "pin", "otp", "clave", "token", "secret", "pass",
            ],
        );
        if !surely && !maybe {
            continue;
        }
        let keep = |upto: usize| {
            all[..upto]
                .iter()
                .map(|(s, w)| format!("{s}{w}"))
                .collect::<String>()
        };
        // "contraseña=x" in one word.
        if let Some((name, value)) = word
            .split_once([':', '='])
            .filter(|(_, value)| !value.is_empty())
            && !value.starts_with("//")
        {
            let sure = surely || value.contains(|c: char| c.is_ascii_digit());
            if sure {
                let space = all[n].0;
                return (format!("{}{space}{name}: {CUT}", keep(n)), false);
            }
        }
        // "la contraseña nueva es: x", "password is x".
        let says = |w: &str| ends(w) || matches!(w, "is" | "es" | "son" | "are" | "=" | "-" | "→");
        let Some(at) = (n..all.len().min(n + 5)).find(|at| says(all[*at].1)) else {
            // "Password Hunter22", "PIN 4821".
            let value = all.get(n + 1).map_or(0, |(_, value)| digits(value));
            if value > 3 || surely && value > 0 {
                return (format!("{} {CUT}", keep(n + 1)), false);
            }
            // "483920 is your verification code".
            let before = n.saturating_sub(6)..n.saturating_sub(1);
            let code = |at: &usize| digits(all[*at].1) > 3 && matches!(all[at + 1].1, "is" | "es");
            if let Some(at) = before.rev().find(code) {
                let rest: String = all[at + 1..]
                    .iter()
                    .map(|(s, w)| format!("{s}{w}"))
                    .collect();
                return (format!("{}{}{CUT}{rest}", keep(at), all[at].0), false);
            }
            continue;
        };
        let Some((_, value)) = all.get(at + 1) else {
            if surely || maybe && ends(all[at].1) {
                return (line.to_owned(), true);
            }
            continue;
        };
        if surely || value.contains(|c: char| c.is_ascii_digit()) {
            return (format!("{} {CUT}", keep(at + 1)), false);
        }
    }
    (line.to_owned(), false)
}

/// The line with each link as its site only, and no key.
fn words(line: &str) -> String {
    split(line)
        .into_iter()
        .map(|(space, word)| format!("{space}{}", plain(word)))
        .collect()
}

fn plain(word: &str) -> String {
    let edge = |c: char| {
        matches!(
            c,
            '(' | ')'
                | '<'
                | '>'
                | '['
                | ']'
                | '{'
                | '}'
                | '"'
                | '\''
                | '`'
                | ','
                | ';'
                | '«'
                | '»'
        )
    };
    let inside = word.trim_matches(edge);
    let start = word.find(inside).unwrap_or(0);
    let (before, after) = (&word[..start], &word[start + inside.len()..]);
    let link = |at: &str, whole: &str| {
        let site = at.split(['/', '?', '#']).next().unwrap_or(at);
        let site = site.rsplit('@').next().unwrap_or(site);
        format!("{before}{whole}[link {site}]{after}")
    };
    if let Some((scheme, rest)) = inside.split_once("://") {
        // "see:https://…" keeps its first word.
        let name = scheme.trim_end_matches(|c: char| c.is_ascii_alphanumeric());
        return link(rest, name);
    }
    if inside.to_lowercase().starts_with("www.") {
        return link(inside, "");
    }
    // A link without its beginning: "acme.test/reset/8f7a6b5c4d".
    if let Some((site, path)) = inside.split_once(['/', '?'])
        && path.chars().count() >= 12
        && site.contains('.')
        && !site.contains('@')
        && site
            .rsplit('.')
            .next()
            .is_some_and(|end| end.len() > 1 && end.chars().all(|c| c.is_ascii_alphabetic()))
    {
        return link(inside, "");
    }
    let key = inside.split([':', '=']).any(|part| {
        let part = part.trim_matches(edge);
        KEYS.iter()
            .any(|k| part.starts_with(k) && part.len() > k.len() + 8)
    });
    if key || inside.chars().count() > LONGEST {
        return format!("{before}{CUT}{after}");
    }
    word.to_owned()
}

/// "IBAN:ES91…" is a label and a number.
fn label<'a>((space, word): (&'a str, &'a str)) -> Vec<(&'a str, &'a str)> {
    let (name, number) = word.split_at(word.rfind([':', '=']).map_or(0, |at| at + 1));
    if number.is_empty() || !name.starts_with(char::is_alphabetic) {
        return vec![(space, word)];
    }
    vec![(space, name), ("", number)]
}

/// The line without its card and account numbers, however they are spaced. Days, years and amounts
/// in a row are not one number.
fn numbers(line: &str) -> String {
    let all: Vec<_> = split(line).into_iter().flat_map(label).collect();
    let digits = |word: &str| word.chars().filter(char::is_ascii_digit).count();
    let edge = |c: char| !c.is_alphanumeric();
    // "ES91" begins an account, and what follows may have letters.
    let account = |word: &str| {
        let word = word.trim_matches(edge);
        let mut chars = word.chars();
        let head: Vec<_> = chars.by_ref().take(4).collect();
        head.len() == 4
            && head[..2].iter().all(char::is_ascii_alphabetic)
            && head[2..].iter().all(char::is_ascii_digit)
            && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let part = |word: &str| {
        digits(word) > 0
            && word
                .trim_matches(edge)
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '/' | '\u{2013}'))
    };
    let block = |word: &str| {
        let word = word.trim_matches(edge);
        (1..=4).contains(&word.len())
            && word
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
    };
    let mut out = String::new();
    let mut at = 0;
    while at < all.len() {
        let iban = account(all[at].1);
        let more = |(_, w): &&(&str, &str)| {
            if iban {
                block(w)
            } else {
                part(w) && !ordinary(w)
            }
        };
        let first = iban || (part(all[at].1) && !ordinary(all[at].1));
        let len = if first {
            1 + all[at + 1..].iter().take_while(more).count()
        } else {
            1
        };
        let run = &all[at..at + len];
        let count: usize = run.iter().map(|(_, w)| digits(w)).sum();
        if first && count >= DIGITS {
            out += &format!("{}{CUT}", run[0].0);
        } else {
            out.extend(run.iter().flat_map(|(space, word)| [*space, *word]));
        }
        at += len;
    }
    out
}

/// A day or an amount: 2026-03-03, 3/3/2026, 1.250.000.
fn ordinary(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_ascii_digit());
    let parts: Vec<_> = word.split(['-', '/', '.', '\u{2013}']).collect();
    let lens: Vec<_> = parts.iter().map(|p| p.len()).collect();
    let day = matches!(lens[..], [4, 1 | 2, 1 | 2] | [1 | 2, 1 | 2, 2 | 4]);
    let amount =
        parts.len() > 1 && word.contains('.') && lens[0] <= 3 && lens[1..].iter().all(|l| *l == 3);
    day || amount
}
