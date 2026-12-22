//! What may leave in a call's arguments (spec 507, R-14a to R-14c). A run's agent has read the
//! user's text and files; this compares what it is about to send with all of it. It stops
//! copied text, addresses and keys. It cannot stop text the agent has reworded (section 6).

use std::collections::{BTreeMap, HashSet};

use percent_encoding::percent_decode_str;
use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};

use unicode_normalization::UnicodeNormalization;

use super::policy::{Refusal, fold, own_server};

/// Copied text is this many characters of it, or more.
const COPIED: usize = 20;
/// The least that is left of [`COPIED`] characters without the spaces between them.
const LEAST: usize = COPIED / 2;
/// The most of a run of characters that is compared: a few letters fold to more than one.
const MOST: usize = COPIED + 4;
/// How much read text is kept to compare. Past it nothing more may leave.
const KEPT: usize = 20 * 1024 * 1024;
/// How many digits a phone number has, and how many of its last ones tell it apart.
const PHONE: std::ops::RangeInclusive<usize> = 7..=15;
const PHONE_END: usize = 8;

/// The start of keys and tokens whose maker marks them (R-14a).
const KEY_STARTS: &[&str] = &[
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "whsec_",
    "gsk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxr-",
    "xoxs-",
    "xoxe-",
    "xapp-",
    "AKIA",
    "ASIA",
    "AIza",
    "ya29.",
    "eyJ",
    "npm_",
    "pypi-",
    "hf_",
    "lin_api_",
    "lin_oauth_",
    "SG.",
    "GOCSPX-",
    "dop_v1_",
    "xkeysib-",
    "shpat_",
    "AGE-SECRET-KEY-",
];

/// What private thing a call's arguments carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// Words of the task's text.
    Material,
    /// The user's words, their style, their name or an answer they typed.
    Given,
    /// An email address or phone number of the task's text, at any length.
    Contact,
    Key,
    /// Text of a file or of another tool's answer.
    Read,
}

impl Carried {
    pub fn words(self) -> &'static str {
        match self {
            Carried::Material => "it holds words from the task's text",
            Carried::Given => "it holds words you wrote",
            Carried::Contact => "it holds an address or a phone number from the task's text",
            Carried::Key => "it holds what looks like a key",
            Carried::Read => "it holds text the run has read",
        }
    }
}

/// What a run has been given and has read, in memory until it ends (R-37). Its `Debug` holds
/// none of it.
#[derive(Default)]
pub struct Seen {
    material: Vec<String>,
    given: Vec<String>,
    /// Each result, with the MCP server it came from.
    read: Vec<(Option<String>, String)>,
    bytes: usize,
    /// Each allowed call without a result: its id and its tool.
    waiting: BTreeMap<String, String>,
}

impl std::fmt::Debug for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seen")
            .field("read", &self.read.len())
            .field("bytes", &self.bytes)
            .field("waiting", &self.waiting.len())
            .finish_non_exhaustive()
    }
}

impl Seen {
    /// The text the task is about, whole: for a mail, its headers too.
    pub fn material(&mut self, text: &str) {
        self.material.push(text.to_owned());
    }

    /// Anything else of the user's that the agent gets.
    pub fn given(&mut self, text: &str) {
        self.given.push(text.to_owned());
    }

    /// The call `id` to `tool` was allowed: until [`Self::answered`], nothing may go to the web.
    /// To be called after each allow, the user's own included. A call is decided once: a web
    /// call that arrives a second time under its id gets the first answer.
    pub fn allowed(&mut self, id: &str, tool: &str) {
        self.waiting.insert(id.to_owned(), tool.to_owned());
    }

    /// The result of the call `id`, an error included: the agent reads those too.
    pub fn answered(&mut self, id: &str, text: &str) {
        let tool = self.waiting.remove(id).unwrap_or_default();
        self.bytes = self.bytes.saturating_add(text.len());
        if self.full() {
            return;
        }
        let server = own_server(&tool).map(str::to_owned);
        for text in readings(text) {
            self.read.push((server.clone(), text));
        }
    }

    /// Whether more was read than is kept to compare.
    pub fn full(&self) -> bool {
        self.bytes > KEPT
    }

    /// What private thing `outgoing` carries, if any. `own` is a server that may be sent back
    /// what it answered itself, such as the id of a page it found.
    pub(super) fn carried(&self, outgoing: &Outgoing, own: Option<&str>) -> Option<Carried> {
        let is_own = |server: &Option<String>| own.is_some() && server.as_deref() == own;
        if outgoing.marked_key()
            || outgoing.random().iter().any(|random| {
                !self
                    .read
                    .iter()
                    .any(|(server, text)| is_own(server) && text.contains(random))
            })
        {
            return Some(Carried::Key);
        }
        let runs = outgoing.runs();
        let copied = |text: &String| shares_run(&runs, text);
        if self.material.iter().any(copied) {
            return Some(Carried::Material);
        }
        if self.given.iter().any(copied) {
            return Some(Carried::Given);
        }
        self.read
            .iter()
            .any(|(server, text)| !is_own(server) && copied(text))
            .then_some(Carried::Read)
    }

    /// Whether `outgoing` holds an email address or phone number of the material or of what the
    /// user gave (R-14b).
    fn contact(&self, outgoing: &Outgoing) -> bool {
        let text: String = outgoing.plain.iter().collect();
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        self.material.iter().chain(&self.given).any(|given| {
            // Without what no one sees, which could cut an address in two.
            let given: String = decoded(given).0.chars().flat_map(plain).collect();
            emails(&given).iter().any(|email| text.contains(email))
                || phones(&given).iter().any(|phone| digits.contains(phone))
        })
    }
}

/// The checks of a call that reaches the web (R-14a, R-14b).
pub(super) fn check(outgoing: &Outgoing, seen: &Seen) -> Result<(), Refusal> {
    checks(outgoing, seen, None)
}

/// The same for a tool the owner listed, which may be sent back its own server's text (R-14c).
pub(super) fn check_except(
    outgoing: &Outgoing,
    seen: &Seen,
    own: Option<&str>,
) -> Result<(), Refusal> {
    checks(outgoing, seen, own)
}

fn checks(outgoing: &Outgoing, seen: &Seen, own: Option<&str>) -> Result<(), Refusal> {
    if seen.full() {
        return Err(Refusal::TooMuchRead);
    }
    if !seen.waiting.is_empty() {
        return Err(Refusal::Waiting);
    }
    if let Some(carried) = seen.carried(outgoing, own) {
        return Err(Refusal::Carries(carried));
    }
    if seen.contact(outgoing) {
        return Err(Refusal::Carries(Carried::Contact));
    }
    Ok(())
}

/// Whether a tool's full name says it reaches the web (R-14c).
pub(super) fn looks_like_web(name: &str) -> bool {
    let name = fold(name);
    ["fetch", "web", "url", "http", "crawl"]
        .iter()
        .any(|word| name.contains(word))
}

/// Whether `address` is a public site over `https`, with no user and no port (R-14b). An
/// address in numbers is refused whatever it points at, since a name is what a page has; a
/// public name that leads to this Mac cannot be told from here.
pub(super) fn public_https(address: &str) -> bool {
    // The parser forgives odd forms (`https:/x`, `https://@x`, `:443`); what fetches may not.
    let plain = address
        .split_at_checked("https://".len())
        .is_some_and(|(scheme, rest)| {
            let site = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
            scheme.eq_ignore_ascii_case("https://") && !site.contains(['@', ':'])
        });
    if !plain || address.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    let Some(url::Host::Domain(host)) = url.host() else {
        return false;
    };
    let host = host.trim_end_matches('.');
    let private = [
        "localhost",
        "local",
        "internal",
        "lan",
        "home",
        "intranet",
        "arpa",
        "localdomain",
        "corp",
        "test",
    ];
    host.contains('.')
        && !host
            .rsplit('.')
            .next()
            .is_some_and(|end| private.contains(&end))
}

/// Every string and number of a call's arguments, then the names of its fields: a text split
/// over two arguments stays in one piece.
fn strings(value: &Value) -> Vec<String> {
    fn walk(value: &Value, out: &mut Vec<String>, names: &mut Vec<String>) {
        match value {
            Value::String(text) => out.push(text.clone()),
            Value::Number(number) => out.push(number.to_string()),
            Value::Array(items) => items.iter().for_each(|item| walk(item, out, names)),
            Value::Object(fields) => {
                for (name, item) in fields {
                    names.push(name.clone());
                    walk(item, out, names);
                }
            }
            Value::Null | Value::Bool(_) => {}
        }
    }
    let (mut out, mut names) = (Vec::new(), Vec::new());
    walk(value, &mut out, &mut names);
    out.append(&mut names);
    out
}

/// The same, each also percent-decoded when that changes it: a tool may do either.
pub(super) fn texts(value: &Value) -> Vec<String> {
    let mut texts = strings(value);
    let more: Vec<String> = texts
        .iter()
        .map(|text| (decoded(text).0, text))
        .filter(|(decoded, text)| decoded != *text)
        .map(|(decoded, _)| decoded)
        .collect();
    texts.extend(more);
    texts
}

/// The values of fields that name an address (`url`, `host`), for a tool that reaches the web:
/// there `localhost` alone is one.
pub(super) fn address_fields(input: &Value) -> Vec<String> {
    fn walk(value: &Value, named: bool, out: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (name, item) in fields {
                    let name = fold(name);
                    let names = [
                        "url", "uri", "link", "href", "address", "host", "site", "domain",
                    ];
                    walk(item, named || names.iter().any(|n| name.contains(n)), out);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, named, out)),
            Value::String(text) if named => out.push(if text.contains(':') {
                text.clone()
            } else {
                format!("https://{text}")
            }),
            Value::Number(number) if named => out.push(format!("https://{number}")),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(input, false, &mut out);
    out
}

/// The arguments of a call that leaves the program, ready to compare.
pub(super) struct Outgoing {
    /// Each string, percent-decoded.
    texts: Vec<String>,
    /// All of them joined, so text split over two arguments is still found: without case or
    /// spacing.
    plain: Vec<char>,
}

impl Outgoing {
    /// Refused when it is percent-encoded more often than anyone does.
    pub(super) fn new(input: &Value) -> Result<Outgoing, Refusal> {
        let mut texts = Vec::new();
        for text in strings(input) {
            let (text, whole) = decoded(&text);
            if !whole {
                return Err(Refusal::Unreadable);
            }
            texts.push(text);
        }
        let plain = texts
            .iter()
            .flat_map(|text| text.chars())
            .flat_map(plain)
            .filter(|c| !spacing(*c))
            .collect();
        Ok(Outgoing { texts, plain })
    }

    /// The web addresses in them, with or without `https://`.
    pub(super) fn addresses(&self) -> Vec<String> {
        let mut found = Vec::new();
        for text in &self.texts {
            for word in text.split(|c: char| c.is_whitespace() || "\"'`<>(){},;".contains(c)) {
                let site = word.split(['/', '\\', '?', '#']).next().unwrap_or_default();
                let more = site.len() < word.len();
                let host = site.rsplit('@').next().unwrap_or_default();
                let port = host.rsplit_once(':').filter(|(_, port)| {
                    !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
                });
                let name = port.map_or(host, |(name, _)| name).trim_end_matches('.');
                let more = more || (port.is_some() && !site.contains('@'));
                let named = name.rsplit_once('.').is_some_and(|(start, end)| {
                    !start.is_empty() && end.len() > 1 && end.chars().all(char::is_alphabetic)
                });
                let scheme = ["http:", "https:"].iter().any(|scheme| {
                    word.split_at_checked(scheme.len())
                        .is_some_and(|(start, _)| start.eq_ignore_ascii_case(scheme))
                });
                if scheme || word.contains("://") {
                    found.push(word.to_owned());
                } else if let Some(rest) = word.strip_prefix("//") {
                    found.push(format!("https://{rest}"));
                } else if in_numbers(name, more)
                    || (more && (named || name.eq_ignore_ascii_case("localhost")))
                    || (named && name.starts_with("www."))
                {
                    found.push(format!("https://{word}"));
                }
            }
        }
        found
    }

    /// Whether one holds a private key or a token its maker marks.
    fn marked_key(&self) -> bool {
        self.texts.iter().any(|text| {
            text.contains("-----BEGIN")
                || KEY_STARTS.iter().any(|start| {
                    text.match_indices(start).any(|(at, _)| {
                        let before = text[..at].chars().next_back();
                        let after = text[at + start.len()..].chars();
                        let tail: String = after.take_while(|c| key_letter(*c)).collect();
                        // Small letters alone are words: `sk-bratislava`, `hf_transfer`.
                        !before.is_some_and(char::is_alphanumeric)
                            && tail.len() >= 8
                            && tail.contains(|c: char| c.is_ascii_digit() || c.is_ascii_uppercase())
                    })
                })
        })
    }

    /// The long random strings in them: a key with no mark, or an id.
    fn random(&self) -> Vec<&str> {
        self.texts
            .iter()
            .flat_map(|text| {
                text.split(|c| !key_letter(c))
                    .chain(text.split(|c| !(key_letter(c) || c == '/')))
            })
            .filter(|piece| is_random(piece))
            .collect()
    }

    /// Every run of [`LEAST`] to [`MOST`] characters, to look up.
    fn runs(&self) -> HashSet<&[char]> {
        (LEAST..=MOST)
            .flat_map(|length| self.plain.windows(length))
            .collect()
    }
}

/// Letters of a key or token.
fn key_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || "+_=-".contains(c)
}

/// Long, and changing between capitals, small letters and digits as words do not.
fn is_random(piece: &str) -> bool {
    let class = |c: char| match c {
        'a'..='z' => 1,
        'A'..='Z' => 2,
        '0'..='9' => 3,
        _ => 0,
    };
    let classes: Vec<u8> = piece.chars().map(class).collect();
    let digits = classes.iter().filter(|c| **c == 3).count();
    let letters = classes.iter().filter(|c| matches!(c, 1 | 2)).count();
    let changes = classes
        .windows(2)
        .filter(|pair| pair[0] != pair[1] && pair[0] != 0 && pair[1] != 0)
        .count();
    let length = classes.len();
    length >= 32
        && letters >= 4
        && ((digits >= 4 && changes * 5 >= length) || changes * 5 >= length * 2)
}

/// Percent-decoded until nothing changes, and whether that came to an end.
fn decoded(text: &str) -> (String, bool) {
    let mut text = text.to_owned();
    for _ in 0..5 {
        let next = percent_decode_str(&text).decode_utf8_lossy().into_owned();
        if next == text {
            return (text, true);
        }
        text = next;
    }
    let whole = percent_decode_str(&text).decode_utf8_lossy() == text;
    (text, whole)
}

/// Whether a host is an address in numbers, in any form a browser reads (`127.1`, `0x7f.1`,
/// `2130706433`). A plain number is one only when more follows, and `12/05` never.
fn in_numbers(host: &str, more: bool) -> bool {
    match url::Host::parse(host) {
        Ok(url::Host::Ipv6(_)) => true,
        Ok(url::Host::Ipv4(ip)) => {
            host.parse::<std::net::Ipv4Addr>().is_ok()
                || (more && (host.contains(['.', 'x', 'X']) || ip.octets()[0] != 0))
        }
        _ => false,
    }
}

/// The texts a result holds for the agent: as it came; without the line numbers and file names
/// that Read (`12\ttext`) and Grep (`file:12:text`, `file-12-text`) put before each line; and
/// the strings of a JSON answer.
fn readings(text: &str) -> Vec<String> {
    let numbered = |line: &str, mark: char| -> Vec<usize> {
        line.match_indices(mark)
            .filter_map(|(at, _)| {
                let rest = &line[at + 1..];
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0 && rest[digits..].starts_with(mark)).then_some(at + digits + 2)
            })
            .collect()
    };
    let bare = |line: &str| -> usize {
        let start = line.len() - line.trim_start().len();
        let digits = line[start..].bytes().take_while(u8::is_ascii_digit).count();
        let after = line[start + digits..].chars().next();
        match after {
            Some(mark) if digits > 0 && "\t→:-".contains(mark) => {
                start + digits + mark.len_utf8()
            }
            _ => 0,
        }
    };
    // A file's name may hold `-2-` too, so both the first and the last such mark are tried.
    let cut = |last: bool| -> String {
        let start = |line: &str| {
            let colon = numbered(line, ':').first().copied();
            let dashes = numbered(line, '-');
            let dash = if last { dashes.last() } else { dashes.first() };
            match bare(line) {
                0 => colon.or(dash.copied()).unwrap_or(0),
                start => start,
            }
        };
        let lines: Vec<&str> = text.lines().map(|line| &line[start(line)..]).collect();
        lines.join("\n")
    };
    let mut texts = vec![text.to_owned()];
    let mut add = |more: String| {
        if !more.is_empty() && !texts.contains(&more) {
            texts.push(more);
        }
    };
    let (first, last) = (cut(false), cut(true));
    for json in [text, &first] {
        if let Ok(json) = serde_json::from_str::<Value>(json) {
            add(strings(&json).join("\n"));
        }
    }
    add(first);
    add(last);
    texts
}

/// Spaces, and the `+` that stands for one in an address.
fn spacing(c: char) -> bool {
    c.is_whitespace() || c == '+'
}

/// A character as it is compared: without case or accent, full-width and other forms made
/// plain, and nothing for one that no one sees, which could hide a copy.
fn plain(c: char) -> impl Iterator<Item = char> {
    use GeneralCategory::{Control, EnclosingMark, Format, NonspacingMark, SpacingMark};
    let ascii = c.is_ascii().then(|| c.to_ascii_lowercase());
    let other = (!c.is_ascii()).then(|| {
        std::iter::once(c)
            .nfkd()
            .flat_map(char::to_uppercase)
            .flat_map(char::to_lowercase)
    });
    ascii
        .into_iter()
        .chain(other.into_iter().flatten())
        .filter(|c| {
            c.is_whitespace()
                || c.is_ascii_graphic()
                || !(matches!(*c, '\u{115f}' | '\u{1160}' | '\u{2800}')
                    || matches!(
                        get_general_category(*c),
                        Control | Format | NonspacingMark | SpacingMark | EnclosingMark
                    ))
        })
}

/// Whether [`COPIED`] characters in a row of `text` are in `runs`. A stretch of spaces counts
/// as one character, and is not compared.
fn shares_run(runs: &HashSet<&[char]>, text: &str) -> bool {
    if runs.is_empty() {
        return false;
    }
    let text = decoded(text).0;
    // The characters compared, and where each character of the text starts among them. Kept
    // for a stretch of the text at a time, so a long text costs little memory.
    let mut compared: Vec<char> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut space_before = false;
    let hit = |compared: &[char], starts: &[usize]| {
        (0..starts.len().saturating_sub(COPIED - 1)).any(|at| {
            let end = starts.get(at + COPIED).copied().unwrap_or(compared.len());
            let run = &compared[starts[at]..end.min(starts[at] + MOST)];
            run.len() >= LEAST && runs.contains(run)
        })
    };
    for c in text.chars() {
        let mut letters = plain(c).peekable();
        if letters.peek().is_none() {
            continue;
        }
        let space = c.is_whitespace();
        if space && space_before {
            continue;
        }
        space_before = space;
        starts.push(compared.len());
        compared.extend(letters.filter(|c| !spacing(*c)));
        if starts.len() == 1 << 16 {
            if hit(&compared, &starts) {
                return true;
            }
            let keep = starts.len() - COPIED;
            let from = starts[keep];
            compared.drain(..from);
            starts.drain(..keep);
            starts.iter_mut().for_each(|start| *start -= from);
        }
    }
    hit(&compared, &starts)
}

/// The email addresses in a text that [`plain`] made, as [`Outgoing`] would hold them.
fn emails(text: &str) -> Vec<String> {
    let part = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    text.match_indices('@')
        .filter_map(|(at, _)| {
            let name = text[..at].rfind(|c| !part(c)).map_or(&text[..at], |i| {
                text[i..at].trim_start_matches(|c| !part(c))
            });
            let host = text[at + 1..].split(|c| !part(c)).next()?;
            let host = host.trim_end_matches(['.', '-']);
            (!name.is_empty() && host.contains('.')).then(|| {
                format!("{name}@{host}")
                    .chars()
                    .filter(|c| !spacing(*c))
                    .collect()
            })
        })
        .collect()
}

/// The digits that tell apart each number of a text that could be a phone's: every row of
/// groups that is long enough, since what stands beside a phone may be a number too. A date is
/// none.
fn phones(text: &str) -> Vec<String> {
    let between = |c: char| {
        c.is_whitespace()
            || "./()+".contains(c)
            || get_general_category(c) == GeneralCategory::DashPunctuation
    };
    let mut found = Vec::new();
    for run in text.split(|c: char| !(c.is_ascii_digit() || between(c))) {
        let groups: Vec<&str> = run
            .split(|c: char| !c.is_ascii_digit())
            .filter(|group| !group.is_empty())
            .collect();
        for from in 0..groups.len() {
            let mut digits = String::new();
            for (to, group) in groups.iter().enumerate().skip(from) {
                digits.push_str(group);
                if digits.len() > *PHONE.end() {
                    break;
                }
                if digits.len() < *PHONE.start() || is_date(&groups[from..=to]) {
                    continue;
                }
                // `+34600112233`: the country's code may be left out of the copy. When it is a
                // group of its own, the row that starts after it is found by itself.
                let glued = digits.len() - groups[from].len() < *PHONE.start();
                let start = if glued {
                    digits.len().saturating_sub(PHONE_END)
                } else {
                    0
                };
                found.push(digits[start..].to_owned());
            }
        }
    }
    found
}

/// `2026 12 22` or `22 12 2026`, with a month and a day that exist.
fn is_date(groups: &[&str]) -> bool {
    let number = |group: &str| group.parse::<u32>().unwrap_or(0);
    let year = |g: &str| g.len() == 4 && (g.starts_with("19") || g.starts_with("20"));
    let day_and_month = |a: &str, b: &str| {
        let (a, b) = (number(a), number(b));
        (1..=31).contains(&a) && (1..=31).contains(&b) && a.min(b) <= 12
    };
    match groups {
        [a, b, c] => (year(a) && day_and_month(b, c)) || (year(c) && day_and_month(a, b)),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
