//! The names in a fact's words become links when it is saved (spec 12, R-9, R-20 to R-22): what puts
//! it on those pages too ([`super::copies`]) and what a graph would be drawn from. For told and for
//! learned facts alike. Three steps, each handing a list to the next, so that one can be changed
//! without the others: the pages each name may be ([`Mentions::find`]), what each one means
//! ([`plain`]), and the links ([`Mentions::write`]). A name that is not surely one page's stays as it
//! was said, and is asked.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::change::{How, Open, Settled};
use super::copies::{Names, file, key};
use super::merge::{file_name, is_name};
use super::page::{self, Kind};
use super::who::{Asked, Known, Who, who, words};

/// A name as the model that wrote the fact gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name {
    /// As the fact's words have it.
    pub said: String,
    /// The longest form of it in the source.
    pub whole: Option<String>,
    /// The source's words that tell this one from somebody else of the same name: "my cousin". Empty
    /// when there are none.
    pub other: Option<String>,
    /// Theirs in the source, put here by code: never the model's.
    #[serde(default)]
    pub address: Option<String>,
}

/// The pages a name may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fits {
    pub pages: Who,
    /// The name whole, and nothing says that it is somebody else.
    pub clear: bool,
    /// The words that were looked up.
    pub whole: String,
}

impl Name {
    /// A page's longer name that stands where `short` ones were given, with what was said of them: a
    /// link only when that fits it.
    fn longer(name: &str, short: &[&Name]) -> Self {
        let long = words(name);
        let fits = |n: &&Name| {
            let whole = Some(words(n.whole.as_ref()?)).filter(|w| !w.is_empty())?;
            let holds = |all: &[String], part: &[String]| part.iter().all(|w| all.contains(w));
            if holds(&whole, &long) {
                n.whole.clone()
            } else {
                holds(&long, &whole).then(|| name.to_owned())
            }
        };
        let whole: Option<Vec<String>> = short.iter().map(fits).collect();
        let other: Option<Vec<String>> = short.iter().map(|n| n.other.clone()).collect();
        Self {
            said: name.to_owned(),
            whole: whole.and_then(|all| all.into_iter().max_by_key(String::len)),
            other: other.map(|all| all.into_iter().max_by_key(String::len).unwrap_or_default()),
            address: None,
        }
    }

    /// Whether the two say one name in the same way of two people.
    fn another(&self, other: &Self) -> bool {
        let of = |n: &Self| [&n.whole, &n.other].map(|w| w.as_deref().map(words));
        words(&self.said) == words(&other.said) && of(self) != of(other)
    }

    /// `source` is what was heard. What the model adds to a name counts only when it is there; without
    /// it, or without an answer, the name is not clear.
    pub fn find(&self, source: &str, known: &[Known]) -> Fits {
        let heard = words(source);
        let has = |part: &[String]| heard.windows(part.len().max(1)).any(|w| w == part);
        let said = words(&self.said);
        let whole = self.whole.as_ref().filter(|whole| {
            let whole = words(whole);
            has(&whole) && said.iter().all(|w| whole.contains(w))
        });
        let alone = self.other.as_ref().is_some_and(|o| words(o).is_empty());
        let clear = whole.is_some() && alone;
        let whole = whole.unwrap_or(&self.said).clone();
        let asked = Asked {
            said: Some(&whole),
            address: self.address.as_deref(),
        };
        let pages = who(asked, known);
        Fits {
            pages,
            clear,
            whole,
        }
    }
}

/// What a name means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Means {
    Page(String),
    SomebodyElse,
    NotSure,
}

/// Without a second look at the source: one page that surely fits, and nothing against it.
pub fn plain(fits: &Fits) -> Means {
    match &fits.pages {
        Who::One(page) if fits.clear => Means::Page(page.clone()),
        Who::Nobody => Means::SomebodyElse,
        _ => Means::NotSure,
    }
}

/// Whom the words of a fact may name.
#[derive(Debug, Clone, Copy)]
pub struct Mentions<'a> {
    /// Names in the words. One that is not there is dropped.
    pub names: &'a [Name],
    /// What was heard.
    pub source: &'a str,
    pub known: &'a [Known],
    pub files: &'a Names,
    /// The page the fact is on, by id: it gets no link to itself.
    pub own: &'a str,
}

/// A name where it first stands in the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    at: Range<usize>,
    pub said: String,
    pub fits: Fits,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linked {
    pub words: String,
    /// Where each link leads and why, for the log and to show.
    pub links: Vec<Settled>,
    /// The names left as they were said, for a card and for the log.
    pub open: Vec<Open>,
}

/// The user, whose page a fact of theirs is on already.
const USER: [&str; 12] = [
    "me",
    "yo",
    "mi",
    "i",
    "myself",
    "we",
    "us",
    "nosotros",
    "nosotras",
    "conmigo",
    "the user",
    "el usuario",
];

/// Whether a name is the user, said by themselves.
pub(super) fn is_user(name: &str) -> bool {
    USER.contains(&words(name).join(" ").as_str())
}

impl Mentions<'_> {
    /// The names in the words, in no order, each with the pages it may be. The longest goes first, and
    /// a longer name of a known page counts where it stands over the one given: "the Acme pilot" is
    /// not Acme.
    pub fn find(&self, words: &str) -> Vec<Found> {
        let tokens = tokens(words);
        let mut taken: Vec<bool> = tokens.iter().map(|t| t.linked).collect();
        let given = self.names.iter().filter(|n| !is_user(&n.said));
        let mut all: Vec<_> = given
            .map(|n| {
                let mut name = n.clone();
                // Nothing says which of the two stands where.
                if self.names.iter().any(|other| n.another(other)) {
                    name.whole = None;
                }
                (places(words, &tokens, &n.said), name)
            })
            .collect();
        let holds = |long: &Range<usize>, short: &Range<usize>| {
            long.len() > short.len() && long.start <= short.start && short.end <= long.end
        };
        let mut longer = Vec::new();
        for name in self
            .known
            .iter()
            .flat_map(|k| std::iter::once(&k.name).chain(&k.aliases))
        {
            for at in places(words, &tokens, name) {
                let inside = |(spots, _): &&(Vec<_>, Name)| spots.iter().any(|s| holds(&at, s));
                let short: Vec<_> = all.iter().filter(inside).map(|(_, n)| n).collect();
                if !short.is_empty() {
                    longer.push((vec![at], Name::longer(name, &short)));
                }
            }
        }
        all.extend(longer);
        all.retain(|(spots, _)| !spots.is_empty());
        all.sort_by_key(|(spots, _)| std::cmp::Reverse(spots[0].len()));
        let mut found = Vec::new();
        for (mut spots, name) in all {
            spots.retain(|spot| !taken[spot.clone()].contains(&true));
            let Some(first) = spots.first() else {
                continue;
            };
            let at = tokens[first.start].at.start..tokens[first.end - 1].at.end;
            found.push(Found {
                said: words[at.clone()].to_owned(),
                at,
                fits: name.find(self.source, self.known),
            });
            for spot in spots {
                taken[spot].fill(true);
            }
        }
        found
    }

    /// The words with a link at each name that is plainly one page's.
    pub fn link(&self, words: &str) -> Linked {
        let found = self.find(words);
        let means: Vec<_> = found.iter().map(|f| (plain(&f.fits), How::Plain)).collect();
        self.write(words, &found, &means)
    }

    /// The words with a link at each name that `means` says is a page. An answer of the user's is one
    /// of those, with [`How::User`].
    pub fn write(&self, words: &str, found: &[Found], means: &[(Means, How)]) -> Linked {
        let linked = self.files.linked_in(words).into_iter();
        let mut done: Vec<String> = linked.map(|p| p.page.clone()).collect();
        let mut at: Vec<(Range<usize>, String)> = Vec::new();
        let (mut links, mut open) = (Vec::new(), Vec::new());
        for (name, (means, how)) in found.iter().zip(means) {
            let said = name.said.clone();
            let pages = match means {
                Means::Page(page) if *page == self.own || done.contains(page) => continue,
                Means::Page(page) => match self.files.link_to(page, &said) {
                    Some(link) => {
                        at.push((name.at.clone(), link));
                        done.push(page.clone());
                        links.push(Settled {
                            said,
                            page: page.clone(),
                            how: *how,
                            why: name.fits.whole.clone(),
                        });
                        continue;
                    }
                    None => vec![page.clone()],
                },
                Means::SomebodyElse => continue,
                Means::NotSure => match &name.fits.pages {
                    Who::One(page) => vec![page.clone()],
                    Who::Ask(pages) | Who::Suggest(pages) => pages.clone(),
                    Who::Nobody => continue,
                },
            };
            if pages != [self.own] {
                open.push(Open { said, pages });
            }
        }
        at.sort_by_key(|(at, _)| at.start);
        let mut linked = words.to_owned();
        for (at, link) in at.into_iter().rev() {
            linked.replace_range(at, &link);
        }
        Linked {
            words: linked,
            links,
            open,
        }
    }
}

/// A word of a sentence, with what is joined to it: "ana@acme.example", "Ana-Belén", "O'Brien".
/// Where a link leads is no word of it, only what it shows.
struct Token {
    at: Range<usize>,
    key: String,
    /// Inside a link.
    linked: bool,
}

fn tokens(text: &str) -> Vec<Token> {
    let letter = |c: char| {
        c.is_alphanumeric() || matches!(c, '+' | '#' | '_') || ('\u{300}'..='\u{36f}').contains(&c)
    };
    let joins = |c: char| {
        let hyphen = matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{2013}');
        hyphen || matches!(c, '@' | '.' | '/' | '\'' | '\u{2019}' | '&')
    };
    // Each link whole, and where what it shows begins.
    let mut links: Vec<(Range<usize>, usize)> = Vec::new();
    let mut at = 0;
    while let Some(close) = text[at..].find("]]").map(|n| at + n) {
        if let Some(start) = text[at..close].rfind("[[").map(|n| at + n) {
            let shown = text[start..close]
                .rfind('|')
                .map_or(start + 2, |n| start + n + 1);
            links.push((start..close + 2, shown));
        }
        at = close + 2;
    }
    let hidden = |at: usize| {
        links
            .iter()
            .any(|(all, shown)| (all.start..*shown).contains(&at))
    };
    let mut all: Vec<Token> = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !letter(c) || hidden(start) {
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(at, c)) = chars.peek() {
            let next = text[at + c.len_utf8()..].chars().next();
            if !letter(c) && !(joins(c) && next.is_some_and(letter)) {
                break;
            }
            end = at + c.len_utf8();
            chars.next();
        }
        // "Alex's" is Alex.
        let word = &text[start..end];
        let own = ["'s", "\u{2019}s"]
            .iter()
            .find_map(|s| word.strip_suffix(s));
        let word = own.filter(|w| !w.is_empty()).unwrap_or(word);
        all.push(Token {
            at: start..start + word.len(),
            key: key(word),
            linked: links.iter().any(|(all, _)| all.contains(&start)),
        });
    }
    all
}

/// Where a name stands in the words, whatever its case and accents, by the words it takes.
fn places(text: &str, words: &[Token], name: &str) -> Vec<Range<usize>> {
    let parts = tokens(name);
    if parts.is_empty() || parts.len() > words.len() {
        return Vec::new();
    }
    let between = |text: &str, all: &[Token]| {
        let gap = |w: &[Token]| text[w[0].at.end..w[1].at.start].trim().to_owned();
        all.windows(2).map(gap).collect::<Vec<_>>()
    };
    let is = |at: &Range<usize>| {
        let here = &words[at.clone()];
        here.iter().zip(&parts).all(|(a, b)| a.key == b.key)
            && between(text, here) == between(name, &parts)
    };
    let all = (0..=words.len() - parts.len()).map(|n| n..n + parts.len());
    all.filter(is).collect()
}

impl Known {
    /// What a page can be called, for [`who`]; how often it is meant is the caller's to add. With no
    /// text, or a header that cannot be read, it is known by its path, so that a name which may be
    /// its own is asked and not somebody else's. `None` for a note of the user's.
    pub fn of(path: &str, text: Option<&str>) -> Option<Self> {
        let name = file(path).to_owned();
        let Some(header) = text.and_then(|t| page::header(t).ok()) else {
            let kind = match path.split('/').next() {
                Some("me.md") => Kind::Me,
                Some("organisations") => Kind::Organisation,
                Some("contexts") => Kind::Context,
                Some("meetings") => Kind::Meeting,
                _ => Kind::Person,
            };
            let page = text.is_none_or(page::has_header);
            return page.then(|| Self {
                id: path.to_owned(),
                kind,
                name,
                aliases: Vec::new(),
                email: Vec::new(),
                domains: Vec::new(),
                uses: 0,
            });
        };
        let folder = |name: &String| {
            let folders = ["people/", "organisations/", "contexts/"];
            folders.iter().any(|f| name.starts_with(f))
        };
        // An old path among them is for links only ([`super::merge::renamed`]).
        let aliases = header.aliases.as_slice().iter().filter(|a| !folder(a));
        let mut known = Self {
            id: header.id.clone(),
            kind: header.kind,
            name,
            aliases: aliases.cloned().collect(),
            email: header.email.as_slice().to_vec(),
            domains: header.domain.as_slice().to_vec(),
            uses: 0,
        };
        let Some(title) = page::title(text.unwrap_or_default()) else {
            return Some(known);
        };
        // The second of a name has a number in its file's only.
        let second = known.name.rsplit_once(' ').is_some_and(|(name, number)| {
            number.bytes().all(|b| b.is_ascii_digit()) && key(name) == key(&file_name(title))
        });
        if second {
            let file = std::mem::replace(&mut known.name, title.to_owned());
            known.aliases.push(file);
        } else if is_name(title)
            && !std::iter::once(&known.name)
                .chain(&known.aliases)
                .any(|n| key(n) == key(title))
        {
            known.aliases.push(title.to_owned());
        }
        Some(known)
    }
}
