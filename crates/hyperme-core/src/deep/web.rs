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
/// How much read text is kept to compare, before the forms [`readings`] adds, a few times as
/// much at worst. Past it nothing more may leave.
const KEPT: usize = 20 * 1024 * 1024;
/// How many digits a phone number has, and how many of its last ones tell it apart.
const PHONE: std::ops::RangeInclusive<usize> = 7..=15;
const PHONE_END: usize = 8;

/// The most characters of a web call, which the card shows whole.
const SHOWN: usize = 3500;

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

/// The last part of names that lead to this Mac or a private network.
const PRIVATE: &[&str] = &[
    "localhost",
    "localdomain",
    "local",
    "internal",
    "lan",
    "home",
    "intranet",
    "corp",
    "private",
    "arpa",
    "test",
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
    /// Each result, with where it came from.
    read: Vec<(Source, String)>,
    /// What the web returned, as it came and without the escapes of JSON: where its links are.
    web: Vec<String>,
    bytes: usize,
    /// The end of what each tool answered so far: a file read a few lines at a time is one text.
    ends: BTreeMap<String, String>,
    /// Each allowed call without a result: its id and its tool.
    waiting: BTreeMap<String, String>,
}

/// Where a result came from.
#[derive(Clone, PartialEq, Eq)]
enum Source {
    /// Claude Code's own WebSearch and WebFetch, not a server's tool that looks like them.
    Web,
    Server(String),
    Other,
}

/// What a call may carry back to where it came from.
#[derive(Clone, Copy)]
pub(super) enum Own<'a> {
    Nothing,
    /// What this server answered itself, such as the id of a page it found, and the words of the
    /// material (O-6): the user's own mailbox or tracker.
    Mapped(&'a str),
    /// A link the web returned, whole ([`Seen::web_link`]).
    WebLink,
}

impl<'a> Own<'a> {
    pub(super) fn mapped(name: Option<&'a str>) -> Self {
        name.map_or(Self::Nothing, Self::Mapped)
    }

    fn holds(self, from: &Source) -> bool {
        match (self, from) {
            (Self::Mapped(own), Source::Server(server)) => own == server,
            (Self::WebLink, Source::Web) => true,
            _ => false,
        }
    }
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
        let known = self.waiting.entry(id.to_owned()).or_insert(tool.to_owned());
        if known != tool {
            // Whose result it will be cannot be told, so nothing in it is excused.
            known.clear();
        }
    }

    /// The result of the call `id`, an error included: the agent reads those too. `text` is that
    /// of the result's blocks, not the JSON around them.
    pub fn answered(&mut self, id: &str, text: &str) {
        let tool = self.waiting.remove(id).unwrap_or_default();
        self.bytes = self.bytes.saturating_add(text.len());
        if self.full() {
            return;
        }
        let from = match tool.as_str() {
            "WebSearch" | "WebFetch" => Source::Web,
            tool => {
                own_server(tool).map_or(Source::Other, |server| Source::Server(server.to_owned()))
            }
        };
        if from == Source::Web {
            self.web.extend(unescaped(text));
            self.web.push(text.to_owned());
        }
        for text in readings(text) {
            self.read.push((from.clone(), text));
        }
        let end = self.ends.entry(tool).or_default();
        let seam = format!("{end}\n{}", first(text));
        *end = last(&format!("{end}\n{}", last(text))).to_owned();
        for text in readings(&seam) {
            self.read.push((from.clone(), text));
        }
    }

    /// The agent read something whose words cannot be compared: the pages of a PDF, a picture.
    pub fn unreadable(&mut self) {
        self.bytes = usize::MAX;
    }

    /// Whether more was read than is kept to compare.
    pub fn full(&self) -> bool {
        self.bytes > KEPT
    }

    /// Whether the web returned `address` as a link, with nothing added or cut (O-10), but for a
    /// `#part`, which never reaches the site.
    ///
    /// A closing bracket ends a link even where the link goes on past it, and an opening one or a
    /// comma starts one, as Markdown and lists have them; what is cut there is the web's own text.
    fn web_link(&self, address: &str) -> bool {
        let count = |mark: char| address.matches(mark).count();
        if [('(', ')'), ('[', ']'), ('{', '}')]
            .iter()
            .any(|(open, close)| count(*open) > count(*close))
        {
            return false;
        }
        let goes_on = |c: char| c.is_alphanumeric() || "-_~/?@$&+=%".contains(c);
        let part = |c: char| {
            goes_on(c)
                || "([{|\\\u{2026}".contains(c)
                || (!c.is_whitespace() && !c.is_control() && plain(c).next().is_none())
        };
        // Whether what ends here with no break may be a link, which holds what follows. So may
        // one too long to look through.
        let inside = |before: &str| {
            before
                .char_indices()
                .rev()
                .take_while(|(_, c)| !c.is_whitespace() && !"\"'<>()[]{}|,".contains(*c))
                .enumerate()
                .any(|(seen, (at, _))| seen > 500 || before[at..].starts_with("://"))
        };
        self.web.iter().any(|text| {
            text.match_indices(address).any(|(at, _)| {
                // Past the marks that may end a sentence, or go on inside a link.
                let rest = &text[at + address.len()..];
                let after = rest.trim_start_matches(|c| ".,:;!?*".contains(c));
                let after = after.strip_prefix('\'').unwrap_or(after);
                !inside(&text[..at]) && !rest.starts_with("..") && !after.starts_with(part)
            })
        })
    }

    /// What private thing `outgoing` carries, if any, but for what `own` excuses.
    pub(super) fn carried(&self, outgoing: &Outgoing, own: Own) -> Option<Carried> {
        if outgoing.marked_key()
            || outgoing.random().iter().any(|random| {
                !self.read.iter().any(|(from, text)| {
                    !matches!(own, Own::WebLink) && own.holds(from) && text.contains(random)
                })
            })
        {
            return Some(Carried::Key);
        }
        // Twice: as written, since a table or a password has few letters, and by letters and digits
        // alone, since any mark may stand between words in an address (`the-first-words`).
        let written: fn(char) -> bool = |c| !spacing(c);
        [written, char::is_alphanumeric]
            .into_iter()
            .find_map(|compared| self.copied(outgoing, own, compared))
    }

    /// Where a copy in `outgoing` comes from, when only the characters `compared` count.
    fn copied(&self, outgoing: &Outgoing, own: Own, compared: fn(char) -> bool) -> Option<Carried> {
        let sent = outgoing.plain.iter().copied();
        let sent: Vec<char> = sent.filter(|c| compared(*c)).collect();
        let mut runs = runs(&sent);
        if matches!(own, Own::Mapped(_)) {
            // Its words may go, wherever else they stand; what goes on past them may not.
            for text in &self.material {
                let text: Vec<char> = decoded(text).0.chars().flat_map(plain).collect();
                let text: Vec<char> = text.into_iter().filter(|c| compared(*c)).collect();
                for words in (LEAST..=MOST).flat_map(|length| text.windows(length)) {
                    runs.remove(words);
                }
            }
        }
        let copied = |text: &String| shares_run(&runs, text, compared);
        if self.material.iter().any(copied) {
            return Some(Carried::Material);
        }
        if self.given.iter().any(copied) {
            return Some(Carried::Given);
        }
        self.read
            .iter()
            .any(|(from, text)| !own.holds(from) && copied(text))
            .then_some(Carried::Read)
    }

    /// Whether `outgoing` holds an email address or phone number of the material or of what the
    /// user gave (R-14b): as it is written, or as whole words with other marks between them
    /// (`ana@acme,com`). A fetch may open the site that is a whole address with a dot for its `@`
    /// (`help.stripe.com`, `help@stripe.com`): only that address's own site learns it. A longer
    /// one is a copy already ([`COPIED`]).
    fn contact(&self, outgoing: &Outgoing) -> bool {
        let text: String = outgoing.plain.iter().collect();
        let words: Vec<String> = outgoing
            .texts
            .iter()
            .flat_map(|text| self::words(text))
            .collect();
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        self.material.iter().chain(&self.given).any(|given| {
            // Without what no one sees, which could cut an address in two.
            let written = decoded(given).0;
            let given: String = written.chars().flat_map(plain).collect();
            // With its accents: `ácme.com` is not `acme.com`.
            let written = written.to_lowercase();
            emails(&given).iter().any(|email| {
                let letters: String = email.chars().filter(|c| c.is_alphanumeric()).collect();
                let name = email.split('@').next().unwrap_or_default();
                // After `https` and the site's own words.
                let from = if is_site(&written, name, &outgoing.site) {
                    1 + self::words(&outgoing.site).len()
                } else {
                    0
                };
                text.contains(email) || spells(words.get(from..).unwrap_or_default(), &letters)
            }) || phones(&given).iter().any(|phone| digits.contains(phone))
        })
    }
}

/// How much of two answers is put together where they meet, in characters.
const SEAM: usize = 1024;

/// The first [`SEAM`] characters of a text.
fn first(text: &str) -> &str {
    let end = text.char_indices().nth(SEAM);
    end.map_or(text, |(at, _)| &text[..at])
}

/// The last ones.
fn last(text: &str) -> &str {
    let start = text.char_indices().rev().nth(SEAM - 1);
    start.map_or(text, |(at, _)| &text[at..])
}

/// The checks of a fetch: a link the web itself returned may be opened (R-14a).
pub(super) fn check_link(address: &str, seen: &Seen) -> Result<(), Refusal> {
    let own = if seen.web_link(address) {
        Own::WebLink
    } else {
        Own::Nothing
    };
    let mut outgoing = Outgoing::new(&Value::from(address))?;
    let site = address.get("https://".len()..).unwrap_or_default();
    let site = site.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    outgoing.site = site.trim_end_matches('.').to_ascii_lowercase();
    check(&outgoing, seen, own)
}

/// The checks of a call that reaches the web (R-14a, R-14b).
pub(super) fn check(outgoing: &Outgoing, seen: &Seen, own: Own) -> Result<(), Refusal> {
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

/// Whether the card shows a web call as it leaves (R-19): one short line, each space a single one.
pub(super) fn shows(input: &Value) -> Result<(), Refusal> {
    let texts = strings(input);
    let as_shown = |text: &String| {
        !text.contains("  ")
            && text.trim() == text
            && !text.chars().any(|c| c.is_whitespace() && c != ' ')
    };
    let length: usize = texts.iter().map(|text| text.chars().count() + 2).sum();
    if length > SHOWN || !texts.iter().all(as_shown) {
        return Err(Refusal::Hidden);
    }
    Outgoing::new(input)?.seen_whole()
}

/// Whether nobody sees a character, or sees only a gap: what Unicode says a screen may ignore
/// (Default_Ignorable_Code_Point), the empty Braille pattern, the mark of an object, and by kind every
/// format, control, private or unassigned one, which fonts draw as nothing or not. Text can be
/// written in them. Spaces and line breaks are not among them.
pub fn unseen(c: char) -> bool {
    matches!(c,
        '\u{34F}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}'
        | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FFA0}' | '\u{FFFC}'
        | '\u{E0000}'..='\u{E0FFF}')
        || (!c.is_whitespace()
            && matches!(
                get_general_category(c),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::PrivateUse
                    | GeneralCategory::Unassigned
            ))
}

/// Whether text holds what the user may not see on a card, each accent joined to its letter first.
/// By what is known to show, not by what is known to hide: a review found over fifty characters
/// that pile up on one place and are no marks to Unicode.
fn hides(text: &str) -> bool {
    text.nfc().any(|c| unseen(c) || !shows_by_itself(c))
}

/// Whether a character always takes a place of its own: the letters of Latin, Greek, Cyrillic,
/// Chinese, Japanese and Korean, figures, signs and emoji, and no mark that goes on another.
/// The other scripts are written with such marks, and are left out.
fn shows_by_itself(c: char) -> bool {
    let known = matches!(c,
        '\0'..='\u{24F}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}'
        | '\u{2010}'..='\u{205E}' | '\u{2070}'..='\u{20CF}' | '\u{2100}'..='\u{27BF}'
        | '\u{2900}'..='\u{2BFF}' | '\u{3001}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}'
        | '\u{AC00}'..='\u{D7A3}' | '\u{FF01}'..='\u{FF60}' | '\u{FFFD}' | '\u{1F000}'..='\u{1FAFF}'
        | '\u{20000}'..='\u{323AF}');
    let mark = matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::EnclosingMark
            | GeneralCategory::SpacingMark
    );
    c.is_whitespace() || (known && !mark)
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
            scheme.eq_ignore_ascii_case("https://")
                && !site.is_empty()
                && !site.contains(['@', ':'])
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
    url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && host.contains('.')
        && !host
            .rsplit('.')
            .next()
            .is_some_and(|end| PRIVATE.contains(&end))
}

/// Whether a word looks like a key or a token.
pub fn looks_like_key(word: &str) -> bool {
    Outgoing::new(&Value::from(word))
        .is_ok_and(|word| word.marked_key() || !word.random().is_empty())
}

/// Every string and number of a call's arguments, then the names of its fields: a text split
/// over two arguments stays in one piece, if their names stand in its order.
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

/// The same, each also percent-decoded when that changes it, since a tool may do so.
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

/// The arguments of a call that leaves the program, ready to compare.
pub(super) struct Outgoing {
    /// Each string, percent-decoded.
    texts: Vec<String>,
    /// The site a fetch opens, or nothing.
    site: String,
    /// All of them joined, so text split over two arguments in this order is still found: without case or
    /// spacing.
    plain: Vec<char>,
    /// It [`hides`] something, as written or decoded.
    hidden: bool,
}

impl Outgoing {
    /// Refused when it is percent-encoded more often than anyone does.
    pub(super) fn new(input: &Value) -> Result<Outgoing, Refusal> {
        let mut texts = Vec::new();
        let mut hidden = false;
        for text in strings(input) {
            hidden |= hides(&text);
            let (text, whole) = decoded(&text);
            hidden |= hides(&text);
            if !whole {
                return Err(Refusal::Unreadable);
            }
            texts.push(text);
        }
        let plain: Vec<char> = texts
            .iter()
            .flat_map(|text| text.chars())
            .flat_map(plain)
            .filter(|c| !spacing(*c))
            .collect();
        Ok(Outgoing {
            texts,
            site: String::new(),
            plain,
            hidden,
        })
    }

    /// Refused when it holds what the user would not see.
    pub(super) fn seen_whole(&self) -> Result<(), Refusal> {
        if self.hidden {
            return Err(Refusal::Hidden);
        }
        Ok(())
    }

    /// The web addresses in them, with or without `https://`.
    pub(super) fn addresses(&self) -> Vec<String> {
        let mut found = Vec::new();
        for text in &self.texts {
            for word in text.split(|c: char| c.is_whitespace() || "\"'`<>(){},;=|".contains(c)) {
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
}

/// Every run of [`LEAST`] to [`MOST`] characters, to look up.
fn runs(sent: &[char]) -> HashSet<&[char]> {
    (LEAST..=MOST)
        .flat_map(|length| sent.windows(length))
        .collect()
}

/// Whether a text holds a key its maker marks, or a long random string.
pub(super) fn holds_key(text: &str) -> bool {
    // What cannot be decoded whole may hide one.
    Outgoing::new(&Value::from(text))
        .is_err_or(|outgoing| outgoing.marked_key() || !outgoing.random().is_empty())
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

/// The forms of a result's text that a copy of it may take: as it came; without what Read
/// (`12\ttext`) and Grep (`file:12:text`, `file-12-text`, `12:text`) put before each line; and
/// each of them without the escapes of JSON (`\n`, `\u00f1`).
fn readings(text: &str) -> Vec<String> {
    /// Where the text after each `<mark><number><mark>` starts, and where the mark is.
    fn marks(line: &str, mark: char) -> Vec<(usize, usize)> {
        line.match_indices(mark)
            .filter_map(|(at, _)| {
                let rest = &line[at + 1..];
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0 && rest[digits..].starts_with(mark)).then_some((at, at + digits + 2))
            })
            .collect()
    }
    /// The start of the text after a number that opens the line, when one of `ends` follows it.
    fn number(line: &str, ends: &str) -> Option<usize> {
        let rest = line.trim_start();
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let end = after.chars().next().filter(|c| ends.contains(*c))?;
        (after.len() < rest.len()).then(|| line.len() - after.len() + end.len_utf8())
    }
    // A name may hold `-2-` and a text `10:20:30`, so no one rule finds every start.
    let rules: [fn(&str) -> Option<usize>; 5] = [
        |line| number(line, "\t→"),
        |line| number(line, ":-"),
        |line| {
            let mut all = marks(line, ':');
            all.extend(marks(line, '-'));
            all.into_iter().min().map(|(_, start)| start)
        },
        |line| {
            let colon = marks(line, ':').first().copied();
            colon
                .or(marks(line, '-').last().copied())
                .map(|(_, start)| start)
        },
        |line| {
            let colon = line.find(':').unwrap_or(line.len());
            let dash = marks(line, '-').into_iter().rfind(|(at, _)| *at < colon);
            dash.or(marks(line, ':').first().copied())
                .map(|(_, start)| start)
        },
    ];
    let mut texts = vec![text.to_owned()];
    for rule in rules {
        let lines: Vec<&str> = text
            .lines()
            .map(|line| &line[rule(line).unwrap_or(0)..])
            .collect();
        let more = lines.join("\n");
        if more.len() + 1 < text.len() && !texts.contains(&more) {
            texts.push(more);
        }
    }
    let plain: Vec<String> = texts.iter().filter_map(|text| unescaped(text)).collect();
    texts.extend(plain);
    texts
}

/// Without the escapes of JSON, also of JSON in a string of JSON. None when there are none.
fn unescaped(text: &str) -> Option<String> {
    let once = |text: &str| {
        let mut out = String::with_capacity(text.len());
        let mut units: Vec<u16> = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find('\\') {
            if at > 0 {
                out.push_str(&String::from_utf16_lossy(&std::mem::take(&mut units)));
            }
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let unit = after
                .strip_prefix('u')
                .and_then(|hex| u16::from_str_radix(hex.get(..4)?, 16).ok());
            if let Some(unit) = unit {
                units.push(unit);
                rest = &after[5..];
                continue;
            }
            out.push_str(&String::from_utf16_lossy(&std::mem::take(&mut units)));
            let Some(c) = after.chars().next() else {
                out.push('\\');
                rest = "";
                break;
            };
            match c {
                'n' | 'r' | 't' | 'b' | 'f' => out.push('\n'),
                '"' | '/' | '\\' => out.push(c),
                c => out.extend(['\\', c]),
            }
            rest = &after[c.len_utf8()..];
        }
        out.push_str(&String::from_utf16_lossy(&units));
        out.push_str(rest);
        out
    };
    let mut plain = text.contains('\\').then(|| once(text))?;
    for _ in 0..2 {
        if plain.contains('\\') {
            plain = once(&plain);
        }
    }
    (plain != text).then_some(plain)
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
            .map(ascii_digit)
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

/// `٣` as `3`: every script has its ten digits in a row.
fn ascii_digit(c: char) -> char {
    let is_digit = |c| get_general_category(c) == GeneralCategory::DecimalNumber;
    if c.is_ascii() || !is_digit(c) {
        return c;
    }
    let before =
        (1..10).take_while(|back| char::from_u32(u32::from(c) - back).is_some_and(is_digit));
    char::from_digit(before.count() as u32, 10).unwrap_or(c)
}

/// Whether [`COPIED`] characters in a row of `text` are in `runs`. A stretch of spaces counts
/// as one character, and is not compared.
fn shares_run(runs: &HashSet<&[char]>, text: &str, compared: fn(char) -> bool) -> bool {
    if runs.is_empty() {
        return false;
    }
    let text = decoded(text).0;
    // The characters compared, and where each character of the text starts among them. Kept
    // for a stretch of the text at a time, so a long text costs little memory.
    let mut run: Vec<char> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut space_before = false;
    let hit = |letters: &[char], starts: &[usize]| {
        (0..starts.len().saturating_sub(COPIED - 1)).any(|at| {
            // Further on where few of them are compared, as in a table of figures.
            let enough = starts.partition_point(|start| *start < starts[at] + LEAST);
            let end = enough.max(at + COPIED);
            let end = starts.get(end).copied().unwrap_or(letters.len());
            let run = &letters[starts[at]..end.min(starts[at] + MOST)];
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
        starts.push(run.len());
        run.extend(letters.filter(|c| compared(*c)));
        if starts.len() == 1 << 16 {
            if hit(&run, &starts) {
                return true;
            }
            // What a run that starts here may still need.
            let last = run.len().saturating_sub(MOST);
            let keep = starts.partition_point(|start| *start < last);
            let keep = keep.min(starts.len() - COPIED);
            let from = starts[keep];
            run.drain(..from);
            starts.drain(..keep);
            starts.iter_mut().for_each(|start| *start -= from);
        }
    }
    hit(&run, &starts)
}

/// The email addresses in a text that [`plain`] made, as [`Outgoing`] would hold them: up to the
/// second part of the host, which every longer copy holds too (`bo@x.io.Thanks`).
fn emails(text: &str) -> Vec<String> {
    let part = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    text.match_indices('@')
        .filter_map(|(at, _)| {
            let before = &text[..at];
            let name = before
                .rfind(|c| !part(c))
                .map_or(before, |i| before[i..].trim_start_matches(|c| !part(c)))
                .trim_start_matches(|c: char| !c.is_alphanumeric());
            let mut host = text[at + 1..].split(|c: char| !(c.is_alphanumeric() || c == '-'));
            let (site, end) = (host.next()?, host.next()?);
            let dot = text[at + 1 + site.len()..].starts_with('.');
            (dot && !name.is_empty() && !site.is_empty() && !end.is_empty()).then(|| {
                // `ana+oss@` reaches Ana without its tag too.
                let short = name.split('+').next().unwrap_or_default();
                [name, short].map(|name| {
                    format!("{name}@{site}.{end}")
                        .chars()
                        .filter(|c| !spacing(*c))
                        .collect()
                })
            })
        })
        .flatten()
        .collect()
}

/// The words of a text, as [`plain`] compares them.
fn words(text: &str) -> Vec<String> {
    let text: String = text.chars().flat_map(plain).collect();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `site` is `name.host` of an address `name@host` that stands whole in `text`.
fn is_site(text: &str, name: &str, site: &str) -> bool {
    let host = site
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('.'));
    host.filter(|host| !host.is_empty()).is_some_and(|host| {
        let address = format!("{name}@{host}");
        text.match_indices(&address).any(|(at, _)| {
            // The end of a sentence is not more of the host.
            let mut rest = text[at + address.len()..].chars();
            let next = rest.next().filter(|c| *c != '.').or_else(|| rest.next());
            next.is_none_or(|c| {
                c.is_whitespace() || c.is_ascii() && !c.is_ascii_alphanumeric() && c != '-'
            })
        })
    })
}

/// Whether some of `words` in a row, whole, spell `letters`.
fn spells(words: &[String], letters: &str) -> bool {
    (0..words.len()).any(|from| {
        let mut rest = letters;
        words[from..].iter().any(|word| {
            // Nothing is left to match once a word does not fit.
            rest = rest.strip_prefix(word.as_str()).unwrap_or("\0");
            rest.is_empty()
        })
    })
}

/// The digits that tell apart each number of a text that could be a phone's: every row of
/// groups that is long enough, since what stands beside a phone may be a number too. A date is
/// none.
fn phones(text: &str) -> Vec<String> {
    let between = |c: char| {
        c.is_whitespace()
            || "./()+,·\u{2212}".contains(c)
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
