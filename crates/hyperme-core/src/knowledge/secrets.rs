//! What no model needs and no text may bring to it (spec 12, R-76): passwords and codes, keys, card
//! and account numbers, and all of a link but its site. By shape, on the Mac. A number too many cut
//! costs a detail; one too few may cost the user an account.

use crate::commands::day::folded_words;

/// In place of what was cut.
pub const CUT: &str = "[removed]";

/// Nobody writes a word this long: a key, or a file in letters.
const LONGEST: usize = 60;

/// Letters and digits in one word this long were made by a machine.
const MADE: usize = 20;

/// A phone has at most twelve digits with its country; a card has more.
const DIGITS: usize = 13;

/// One that begins as "NL91" does has fewer in some countries.
const ACCOUNT_DIGITS: usize = 12;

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

/// A line with one of these is cut whole: which of its words is the password cannot be told.
const PASSWORD: [&str; 8] = [
    "password",
    "passwd",
    "passcode",
    "passphrase",
    "pwd",
    "pw",
    "passwort",
    "contrasena",
];

/// These are ordinary words too: only what is given after a colon is cut, and what looks like a code.
const CODE: [&str; 11] = [
    "code", "codigo", "pin", "otp", "clave", "token", "secret", "pass", "key", "cvv", "cvc",
];
/// Of those, the ones that say little: "key customers", "the date pass 2027". Only a value right
/// beside them counts, one with letters and digits, or a long number written in one piece.
const WEAK: [&str; 2] = ["key", "pass"];
const ACCOUNT: [&str; 6] = ["account", "acct", "cuenta", "card", "tarjeta", "ssn"];

/// The text without its secrets.
pub fn cut(text: &str) -> String {
    let mut out = Vec::new();
    // A line that ends in "password is" or "code:": it is in the next one that says something.
    let (mut whole, mut code, mut account) = (false, false, false);
    let mut key = false;
    // First, since a card may go on in the next line.
    for line in numbers(text).lines() {
        if line.contains("-----BEGIN") || key {
            key = !line.contains("-----END");
            out.push(CUT.to_owned());
            continue;
        }
        if line.trim().is_empty() {
            out.push(line.to_owned());
            continue;
        }
        let sign = line.trim_end().ends_with([':', '=']);
        let last = folded_words(line).pop().unwrap_or_default();
        let is = matches!(last.as_str(), "is" | "es");
        // "userPassword" too.
        let of_password = has(line, &PASSWORD) || folded_words(line).iter().any(|w| joined_to(w));
        if of_password || whole {
            whole = of_password && (sign || is || is_one(&last, &PASSWORD));
            (code, account) = (false, false);
            out.push(CUT.to_owned());
            continue;
        }
        let of_code = has(line, &CODE);
        let of_account = has(line, &ACCOUNT);
        out.push(words(&without_code(
            line,
            of_code || code,
            code,
            of_account || account,
        )));
        account = of_account;
        whole = of_code && sign;
        code = of_code && (is || is_one(&last, &CODE));
    }
    out.join("\n")
}

/// Whether one of the words is one of the names, or more than one of it.
fn has(text: &str, names: &[&str]) -> bool {
    folded_words(text).iter().any(|w| is_one(w, names))
}

/// "userPassword", "wifiPwd".
fn joined_to(word: &str) -> bool {
    let word = word.replace('ñ', "n");
    ["password", "contrasena", "pwd"]
        .iter()
        .any(|name| word.contains(name))
}

fn is_one(word: &str, names: &[&str]) -> bool {
    let word = word.replace('ñ', "n");
    let one = word.strip_suffix('s').is_some_and(|w| names.contains(&w));
    names.contains(&word.as_str()) || one
}

fn digits(word: &str) -> usize {
    word.chars().filter(char::is_ascii_digit).count()
}

/// The line without the codes and account numbers it names. `begins`: the line before ended by naming
/// a code, so this one may begin with it.
fn without_code(line: &str, code: bool, begins: bool, account: bool) -> String {
    let all = split(line);
    // "Clave de acceso: tulipan", "token=x".
    for (n, (space, word)) in all.iter().enumerate() {
        let near = &all[n.saturating_sub(3)..=n];
        let Some((name, value)) = word.split_once([':', '=']) else {
            continue;
        };
        // Not "10:30".
        let named = name.is_empty() || name.contains(char::is_alphabetic);
        let more = named && (!value.is_empty() || n + 1 < all.len());
        // "Code:" says it itself; "Clave de acceso: tulipan" does with one word after it, and "Code
        // freeze: Monday 9 March" does not.
        let one = usize::from(!value.is_empty()) + all.len() - n - 1 == 1;
        let says = has(name, &CODE) || one && near.iter().any(|(_, w)| has(w, &CODE));
        if more && !value.starts_with("//") && says {
            let before = all[..n].iter().flat_map(|(s, w)| [*s, *w]);
            let sign = &word[name.len()..=name.len()];
            let before = without_code(&before.collect::<String>(), true, begins, account);
            return format!("{before}{space}{name}{sign} {CUT}");
        }
    }
    if !code && !account {
        return line.to_owned();
    }
    // "123-456" and "483 920", and not "10:30" or a day.
    let number = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        digits(word) > 0
            && !word.contains([':', '='])
            && !word.contains(char::is_alphabetic)
            && !ordinary(word)
    };
    let strong = CODE.iter().any(|c| !WEAK.contains(c) && has(line, &[c])) || !has(line, &CODE);
    joined(&all, |n, word| {
        let near = |w: &&(&str, &str)| number(w.1);
        // A comma ends one: "in 2025, 1500 more".
        let ends = |w: &(&str, &str)| w.1.ends_with(',');
        let before = all[..n].iter().rev().take_while(|w| near(w) && !ends(w));
        let phone = before
            .clone()
            .chain([&all[n]])
            .any(|w| w.1.starts_with('+'));
        let run: usize = before.map(|(_, w)| digits(w)).sum();
        let last = all[n..]
            .iter()
            .position(ends)
            .map_or(all.len(), |at| n + at + 1);
        let after = all[n..last].iter().take_while(near);
        let run = run + after.map(|(_, w)| digits(w)).sum::<usize>();
        let long = digits(word) > 7 && !ordinary(word);
        if account && !phone && (long || number(word) && run > 7) {
            return true;
        }
        if !code {
            return false;
        }
        // "The pass is Luna9", "PIN 482".
        let is = |at: usize| all.get(at).is_some_and(|w| matches!(w.1, "is" | "es"));
        // "We pass 12500 units" gives none.
        let named = |w: &str| has(w, &CODE) && (n + 1 == all.len() || !has(w, &WEAK));
        let letters = word.contains(char::is_alphabetic);
        let given = n > 0 && (is(n - 1) || named(all[n - 1].1))
            || digits(word) > 3 && is(n + 1)
            || begins && n == 0 && (letters || digits(word) > 2);
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let year = bare.len() == 4 && (bare.starts_with("19") || bare.starts_with("20"));
        let alone = strong && !phone && !year;
        let time = word.contains(':');
        // "K7P2" is one, and "4th" is none.
        let capital = strong && bare.len() > 3 && bare.contains(char::is_uppercase);
        let mixed = letters && (word.len() > 5 || capital);
        let whole = bare.len() > 5 && bare.chars().all(|c| c.is_ascii_digit()) && !phone;
        digits(word) > 0
            && !ordinary(word)
            && !time
            && (given || mixed || whole || alone && digits(word) > 3)
            || alone && number(word) && run > 3
    })
}

fn joined(all: &[(&str, &str)], secret: impl Fn(usize, &str) -> bool) -> String {
    let words = all.iter().enumerate().map(|(n, (space, word))| {
        let word = if secret(n, word) { CUT } else { word };
        format!("{space}{word}")
    });
    words.collect()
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
    // A link without its beginning: "acme.test/reset/8f7a6b5c4d", "localhost:3000/r/8f7a".
    let bare = inside.trim_start_matches('/');
    if let Some((site, path)) = bare.split_once(['/', '?', '#']) {
        // "link:acme.test:8443/…"
        let host = match site.rsplit_once(':') {
            Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
            _ => site,
        };
        let last = host.rsplit('.').next().unwrap_or(host);
        let named =
            host.contains('.') && last.len() > 1 && last.chars().all(|c| c.is_ascii_alphabetic());
        let numbered = host.parse::<std::net::Ipv4Addr>().is_ok();
        if !path.is_empty() && !host.contains('@') && (named || numbered || host == "localhost") {
            return link(bare, "");
        }
    }
    // "mailto:ana@acme.test?body=…"
    if let Some((address, _)) = inside.split_once('?')
        && address.contains('@')
    {
        return format!("{before}{address}{after}");
    }
    let key = inside.split([':', '=']).any(|part| {
        let part = part.trim_matches(edge);
        let known = |k: &&str| part.starts_with(*k) && part.len() > k.len() + 8;
        let made = part.len() >= MADE
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && digits(part) > 0
            && part.contains(|c: char| c.is_ascii_alphabetic());
        // With signs in it, as many keys have.
        let signs = part.len() >= MADE
            && (part.chars())
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '+' | '_' | '-'))
            && digits(part) > 0
            && part.contains(|c: char| c.is_ascii_lowercase())
            && part.contains(|c: char| c.is_ascii_uppercase())
            && part.contains(['/', '+']);
        made || signs || KEYS.iter().any(known)
    });
    if key || inside.chars().count() > LONGEST {
        return format!("{before}{CUT}{after}");
    }
    word.to_owned()
}

/// "IBAN:ES91…" is a label and a number.
fn label<'a>((space, word): (&'a str, &'a str)) -> Vec<(&'a str, &'a str)> {
    let (name, number) = word.split_at(word.rfind([':', '=']).map_or(0, |at| at + 1));
    if number.is_empty() || !name.contains(char::is_alphabetic) {
        return vec![(space, word)];
    }
    vec![(space, name), ("", number)]
}

/// The text without its card and account numbers, however they are spaced. Days, years and amounts
/// in a row are not one number.
fn numbers(line: &str) -> String {
    let all: Vec<_> = split(line).into_iter().flat_map(label).collect();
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
        // "PIN" after an account says what comes next.
        let names = has(word, &PASSWORD) || has(word, &CODE) || has(word, &ACCOUNT);
        !names
            && (1..=4).contains(&word.len())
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
        if first && count >= if iban { ACCOUNT_DIGITS } else { DIGITS } {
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
    // "77-31-90" is none.
    let day = day
        && parts
            .iter()
            .any(|p| p.len() < 3 && p.parse::<u8>().is_ok_and(|n| n < 13));
    let amount =
        parts.len() > 1 && word.contains('.') && lens[0] <= 3 && lens[1..].iter().all(|l| *l == 3);
    day || amount
}
