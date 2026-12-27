//! What may leave in a call's arguments (spec 507, R-14a to R-14c). A run's agent has read the
//! user's text and files; this compares what it is about to send with all of it. It stops
//! copied text, addresses and keys. It cannot stop text the agent has reworded (section 6). The
//! comparison itself is [`crate::outgoing`]'s.

use std::collections::BTreeMap;

use serde_json::Value;

use super::policy::{Refusal, fold, own_server};
#[cfg(test)]
use crate::outgoing::KEPT;
pub use crate::outgoing::unseen;
use crate::outgoing::{
    Kept, Outgoing, decoded, emails, phones, plain, readings, strings, unescaped,
};

/// The most characters of a web call, which the card shows whole.
const SHOWN: usize = 3500;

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
    read: Kept<Source>,
    /// What the web returned, as it came and without the escapes of JSON: where its links are.
    web: Vec<String>,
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
            .field("read", &self.read.texts.len())
            .field("bytes", &self.read.bytes)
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
        let from = match tool.as_str() {
            "WebSearch" | "WebFetch" => Source::Web,
            tool => {
                own_server(tool).map_or(Source::Other, |server| Source::Server(server.to_owned()))
            }
        };
        self.read.add(&from, tool, text, readings);
        if from == Source::Web && !self.full() {
            self.web.extend(unescaped(text));
            self.web.push(text.to_owned());
        }
    }

    /// The agent read something whose words cannot be compared: the pages of a PDF, a picture.
    pub fn unreadable(&mut self) {
        self.read.bytes = usize::MAX;
    }

    /// Whether more was read than is kept to compare.
    pub fn full(&self) -> bool {
        self.read.full()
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
        if !outgoing.marked_keys().is_empty()
            || outgoing.random().iter().any(|random| {
                !self.read.texts.iter().any(|(from, text)| {
                    !matches!(own, Own::WebLink) && own.holds(from) && text.contains(random)
                })
            })
        {
            return Some(Carried::Key);
        }
        let material = self.material.iter().map(|text| (Carried::Material, text));
        let given = self.given.iter().map(|text| (Carried::Given, text));
        let read = self.read.texts.iter();
        let read = read.filter(move |(from, _)| !own.holds(from));
        let read = read.map(|(_, text)| (Carried::Read, text));
        // The mail's own words may go to the user's own mailbox or tracker.
        let excused: &[String] = match own {
            Own::Mapped(_) => &self.material,
            _ => &[],
        };
        outgoing.copied(material.chain(given).chain(read), excused)
    }

    /// Whether `outgoing` holds an email address or phone number of the material or of what the
    /// user gave (R-14b): as it is written, or as whole words with other marks between them
    /// (`ana@acme,com`). A fetch may open the site that is a whole address with a dot for its `@`
    /// (`help.stripe.com`, `help@stripe.com`): only that address's own site learns it. A longer
    /// one is a copy already (twenty characters).
    pub(super) fn contact(&self, outgoing: &Outgoing) -> bool {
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

/// A call's arguments, ready to compare. Refused when they are percent-encoded more often than
/// anyone does.
pub(super) fn outgoing(input: &Value) -> Result<Outgoing, Refusal> {
    Outgoing::new(input).map_err(|_| Refusal::Unreadable)
}

/// The checks of a fetch: a link the web itself returned may be opened (R-14a).
pub(super) fn check_link(address: &str, seen: &Seen) -> Result<(), Refusal> {
    let own = if seen.web_link(address) {
        Own::WebLink
    } else {
        Own::Nothing
    };
    let mut outgoing = self::outgoing(&Value::from(address))?;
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
    outgoing(input)?.seen_whole()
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

/// Whether a text looks like a key or a token, or holds one. One encoded so often that it can't be read
/// counts as one.
pub fn looks_like_key(word: &str) -> bool {
    !Outgoing::new(&Value::from(word))
        .is_ok_and(|word| word.marked_keys().is_empty() && word.random().is_empty())
}

impl Outgoing {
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

#[cfg(test)]
mod tests;
