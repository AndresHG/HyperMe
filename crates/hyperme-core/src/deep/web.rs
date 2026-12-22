//! What may leave in a call's arguments (spec 507, R-14a to R-14c). A run's agent has read the
//! user's mail and files; this compares what it is about to send with all of it. It stops
//! copied text, addresses and keys. It cannot stop text the agent has reworded (section 6).

use std::collections::{BTreeSet, HashSet};

use percent_encoding::percent_decode_str;
use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};

use super::policy::{Refusal, fold, mcp_name};

/// Copied text is this many characters of it, or more.
const COPIED: usize = 20;
/// The least that is left of [`COPIED`] characters without the spaces between them.
const LEAST: usize = COPIED / 2;
/// The most of a run of characters that is compared: a few letters fold to more than one.
const MOST: usize = COPIED + 4;
/// How much read text is kept to compare. Past it nothing more may leave.
const KEPT: usize = 20 * 1024 * 1024;
/// Digits that can be a phone number, and how many of its last ones tell it apart.
const PHONE: usize = 7;
const PHONE_END: usize = 8;

/// The start of keys and tokens whose maker marks them (R-14a).
const KEY_STARTS: &[&str] = &[
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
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
    "shpat_",
    "AGE-SECRET-KEY-",
];

/// What private thing a call's arguments carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    Mail,
    /// The user's words, their style, their name or an answer they typed.
    Given,
    /// An email address or phone number of the mail, at any length.
    Contact,
    Key,
    /// Text of a file or of another tool's answer.
    Read,
}

impl Carried {
    pub fn words(self) -> &'static str {
        match self {
            Carried::Mail => "it holds words from the mail",
            Carried::Given => "it holds words you wrote",
            Carried::Contact => "it holds an address or a phone number from the mail",
            Carried::Key => "it holds what looks like a key",
            Carried::Read => "it holds text the run has read",
        }
    }
}

/// What a run has been given and has read, in memory until it ends (R-37). Its `Debug` holds
/// none of it.
#[derive(Default)]
pub struct Seen {
    mail: Vec<String>,
    given: Vec<String>,
    /// Each result, with the MCP server it came from.
    read: Vec<(Option<String>, String)>,
    bytes: usize,
    waiting: BTreeSet<String>,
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
    /// The mail the task is about, its headers included.
    pub fn mail(&mut self, text: &str) {
        self.mail.push(text.to_owned());
    }

    /// Anything else of the user's that the agent gets.
    pub fn given(&mut self, text: &str) {
        self.given.push(text.to_owned());
    }

    /// A call was allowed: until [`Self::answered`], nothing may go to the web.
    pub fn allowed(&mut self, id: &str) {
        self.waiting.insert(id.to_owned());
    }

    /// The result of a call to `tool`, an error included: the agent reads those too.
    pub fn answered(&mut self, id: &str, tool: &str, text: &str) {
        self.waiting.remove(id);
        self.bytes = self.bytes.saturating_add(text.len());
        if !self.full() {
            let server = mcp_name(tool).map(|(server, _)| server.to_owned());
            self.read.push((server, text.to_owned()));
        }
    }

    /// Whether more was read than is kept to compare.
    pub fn full(&self) -> bool {
        self.bytes > KEPT
    }

    /// What private thing `outgoing` carries, if any. `own` is a server that may be sent back
    /// what it answered itself, such as the id of a page it found.
    pub fn carried(&self, outgoing: &Outgoing, own: Option<&str>) -> Option<Carried> {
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
        if self.mail.iter().any(copied) {
            return Some(Carried::Mail);
        }
        if self.given.iter().any(copied) {
            return Some(Carried::Given);
        }
        self.read
            .iter()
            .any(|(server, text)| !is_own(server) && copied(text))
            .then_some(Carried::Read)
    }

    /// Whether `outgoing` holds an email address or phone number of the mail or of what the
    /// user gave (R-14b).
    fn contact(&self, outgoing: &Outgoing) -> bool {
        let text: String = outgoing.plain.iter().collect();
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        self.mail.iter().chain(&self.given).any(|given| {
            emails(given).iter().any(|email| text.contains(email))
                || phones(given).iter().any(|phone| digits.contains(phone))
        })
    }
}

/// The checks of a call that reaches the web (R-14a, R-14b).
pub(super) fn check(outgoing: &Outgoing, seen: &Seen) -> Result<(), Refusal> {
    checks(outgoing, seen, None)
}

/// The same for a tool the owner listed, which may be sent back its own server's text (R-14c).
pub(super) fn check_except(outgoing: &Outgoing, seen: &Seen, own: &str) -> Result<(), Refusal> {
    checks(outgoing, seen, Some(own))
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
    let Ok(url) = url::Url::parse(address.trim()) else {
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
    ];
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && host.contains('.')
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
        .map(|text| (decoded(text), text))
        .filter(|(decoded, text)| decoded != *text)
        .map(|(decoded, _)| decoded)
        .collect();
    texts.extend(more);
    texts
}

/// The arguments of a call that leaves the program, ready to compare.
#[derive(Debug)]
pub struct Outgoing {
    /// Each string, percent-decoded.
    texts: Vec<String>,
    /// All of them joined, so text split over two arguments is still found: without case or
    /// spacing.
    plain: Vec<char>,
}

impl Outgoing {
    pub fn new(input: &Value) -> Outgoing {
        let texts: Vec<String> = strings(input).iter().map(|text| decoded(text)).collect();
        let plain = texts
            .iter()
            .flat_map(|text| text.chars())
            .filter(|c| !unseen(*c) && !spacing(*c))
            .flat_map(folded)
            .collect();
        Outgoing { texts, plain }
    }

    /// The web addresses in them, with or without `https://`.
    pub(super) fn addresses(&self) -> Vec<String> {
        let mut found = Vec::new();
        for text in &self.texts {
            for word in text.split(|c: char| c.is_whitespace() || "\"'`<>()[]{},;".contains(c)) {
                let host = word.split(['/', '?', '#']).next().unwrap_or_default();
                let name = host.split(':').next().unwrap_or_default();
                let more = name.len() < word.len();
                let named = name.rsplit_once('.').is_some_and(|(start, end)| {
                    !start.is_empty() && end.len() > 1 && end.chars().all(char::is_alphabetic)
                });
                let here = name.eq_ignore_ascii_case("localhost")
                    || name.parse::<std::net::Ipv4Addr>().is_ok();
                if word.contains("://") {
                    found.push(word.to_owned());
                } else if let Some(rest) = word.strip_prefix("//") {
                    found.push(format!("https://{rest}"));
                } else if (more && (named || here)) || (named && name.starts_with("www.")) {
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
                        !before.is_some_and(char::is_alphanumeric)
                            && after.take_while(|c| key_letter(*c)).count() >= 8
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

/// Percent-decoded until nothing changes, a few times at most.
fn decoded(text: &str) -> String {
    let mut text = text.to_owned();
    for _ in 0..5 {
        let next = percent_decode_str(&text).decode_utf8_lossy().into_owned();
        if next == text {
            break;
        }
        text = next;
    }
    text
}

/// Characters no one sees, which could be put between letters to hide a copy.
fn unseen(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::Format | GeneralCategory::Control
    ) && !c.is_whitespace()
}

/// Spaces, and the `+` that stands for one in an address.
fn spacing(c: char) -> bool {
    c.is_whitespace() || c == '+'
}

fn folded(c: char) -> impl Iterator<Item = char> {
    c.to_uppercase().flat_map(char::to_lowercase)
}

/// Whether [`COPIED`] characters in a row of `text` are in `runs`. A stretch of spaces counts
/// as one character, and is not compared.
fn shares_run(runs: &HashSet<&[char]>, text: &str) -> bool {
    if runs.is_empty() {
        return false;
    }
    let text = decoded(text);
    // The characters compared, and where each character of the text starts among them. Kept
    // for a stretch of the text at a time, so a long text costs little memory.
    let mut plain: Vec<char> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut space_before = false;
    let hit = |plain: &[char], starts: &[usize]| {
        (0..starts.len().saturating_sub(COPIED - 1)).any(|at| {
            let end = starts.get(at + COPIED).copied().unwrap_or(plain.len());
            let run = &plain[starts[at]..end.min(starts[at] + MOST)];
            run.len() >= LEAST && runs.contains(run)
        })
    };
    for c in text.chars().filter(|c| !unseen(*c)) {
        let space = c.is_whitespace();
        if space && space_before {
            continue;
        }
        space_before = space;
        starts.push(plain.len());
        if !spacing(c) {
            plain.extend(folded(c));
        }
        if starts.len() == 1 << 16 {
            if hit(&plain, &starts) {
                return true;
            }
            let keep = starts.len() - COPIED;
            let from = starts[keep];
            plain.drain(..from);
            starts.drain(..keep);
            starts.iter_mut().for_each(|start| *start -= from);
        }
    }
    hit(&plain, &starts)
}

/// The email addresses in a text, as [`Outgoing`] would hold them.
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
                    .flat_map(folded)
                    .collect()
            })
        })
        .collect()
}

/// The last digits of each number in a text that could be a phone's. Dates are left out.
fn phones(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for run in text.split(|c: char| !(c.is_ascii_digit() || " \u{a0}-./()+".contains(c))) {
        let mut groups: Vec<&str> = run
            .split(|c: char| !c.is_ascii_digit())
            .filter(|group| !group.is_empty())
            .collect();
        while let Some(at) = groups.windows(3).position(is_date) {
            groups.drain(at..at + 3);
        }
        let digits = groups.concat();
        if digits.len() >= PHONE {
            found.push(digits[digits.len().saturating_sub(PHONE_END)..].to_owned());
        }
    }
    found
}

/// `2026 12 22` or `22 12 2026`.
fn is_date(groups: &[&str]) -> bool {
    let year = |g: &str| g.len() == 4 && (g.starts_with("19") || g.starts_with("20"));
    let small = |g: &str| g.len() <= 2;
    match groups {
        [a, b, c] => (year(a) && small(b) && small(c)) || (small(a) && small(b) && year(c)),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
