//! Who or what a name means (spec 12, R-20 to R-22): one function, for saving and for looking up.
//! It never makes a page and never links on a name that only sounds alike.

use super::page::Kind;
use crate::commands::day::folded_words;

/// A page a name can mean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub aliases: Vec<String>,
    pub email: Vec<String>,
    /// A company's mail domains.
    pub domains: Vec<String>,
    /// How often the user meant this page of late.
    pub uses: u32,
}

/// What was said or read. At least one of the first two.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked<'a> {
    pub said: Option<&'a str>,
    pub address: Option<&'a str>,
    /// Pages of who is in the meeting or on the thread.
    pub present: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    One(String),
    /// Two or more fit: ask if the user is there, else the fact waits with these (R-21).
    Ask(Vec<String>),
    /// Nothing fits, and these are close: offered on a card, never linked.
    Suggest(Vec<String>),
    Nobody,
}

/// One is "clearly the usual one" (E-3) with at least this many uses, and this many times the
/// uses of the next. A judgement: rather ask once too often than link wrongly.
const USUAL: u32 = 5;
const TIMES: u32 = 4;
/// The most names a card offers.
const OFFERED: usize = 3;

/// The order is R-20's: address, name or alias, the company of the mail domain; a tie goes to who
/// is present, then to the usual one. A name and an address that do not agree are never a link.
pub fn who(asked: Asked<'_>, known: &[Known]) -> Who {
    let said = asked.said.map(Said::read).unwrap_or_default();
    let named = by_name(&said, known);
    let Some(address) = asked.address.map(|a| a.trim().to_lowercase()) else {
        return match named {
            Named::Fit(fits) => settle(fits, asked.present),
            Named::Near(near) => offer(near),
            Named::No => close_to(&said, known),
        };
    };
    let fits = match named {
        Named::Fit(all) | Named::Near(all) => all,
        Named::No => Vec::new(),
    };
    let has = |k: &&Known| k.email.iter().any(|e| e.trim().to_lowercase() == address);
    let owners: Vec<_> = known.iter().filter(has).collect();
    if !owners.is_empty() {
        let agree = fits.is_empty() || fits.iter().any(|k| owners.contains(k));
        return if agree {
            settle(owners, asked.present)
        } else {
            offer([owners, fits].concat())
        };
    }
    let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
    let of = |k: &&Known| k.domains.iter().any(|d| within(domain, &d.to_lowercase()));
    let company: Vec<_> = known.iter().filter(of).collect();
    if let Some(one) = fits.iter().copied().find(|k| company.contains(k)) {
        return Who::One(one.id.clone());
    }
    if !fits.is_empty() {
        return offer(fits);
    }
    match (company.is_empty(), said.words.is_empty()) {
        (true, _) => close_to(&said, known),
        // Someone new at a known company: the company is all that is known, and it is not them.
        (false, false) => match close_to(&said, known) {
            Who::Nobody => offer(company),
            close => close,
        },
        (false, true) => settle(company, asked.present),
    }
}

/// `mail.acme.example` is of `acme.example`; `notacme.example` is not.
fn within(domain: &str, of: &str) -> bool {
    domain
        .strip_suffix(of)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// A name's words as they are compared: without case, accents or tildes on the n, which people
/// leave out.
fn words(text: &str) -> Vec<String> {
    let plain = |w: String| w.replace('ñ', "n").replace('ç', "c");
    folded_words(text).into_iter().map(plain).collect()
}

/// What was said, in order and without the words around a name.
#[derive(Debug, Default)]
struct Said {
    words: Vec<String>,
    /// "The Nightjar project" can only be a project.
    kind: Option<Kind>,
}

impl Said {
    fn read(said: &str) -> Self {
        let mut all = match said.split_once(',') {
            Some((last, first)) => words(&format!("{first} {last}")),
            None => words(said),
        };
        const BEFORE: [&str; 20] = [
            "senor", "senora", "senorita", "sr", "sra", "srta", "don", "dona", "doctor", "doctora",
            "dr", "dra", "mr", "mrs", "ms", "miss", "the", "el", "la", "los",
        ];
        while all.len() > 1 && BEFORE.contains(&all[0].as_str()) {
            all.remove(0);
        }
        let mut kind = None;
        for (word, means) in [
            ("proyecto", Kind::Context),
            ("project", Kind::Context),
            ("empresa", Kind::Organisation),
            ("company", Kind::Organisation),
        ] {
            let at = [Some(0), all.len().checked_sub(1)].into_iter().flatten();
            let found = at
                .into_iter()
                .find(|n| all.get(*n).is_some_and(|w| w == word));
            if let Some(n) = found.filter(|_| all.len() > 1) {
                all.remove(n);
                kind = Some(means);
            }
        }
        Self { words: all, kind }
    }
}

/// A person's name in its parts. With four words or more the first two are given names, as in
/// "María Elena Fonseca Ruiz"; else one is.
struct Parts {
    given: Vec<String>,
    surnames: Vec<String>,
}

impl Parts {
    fn of(name: &str) -> Self {
        let mut given = words(name);
        let surnames = given.split_off(if given.len() >= 4 {
            2
        } else {
            given.len().min(1)
        });
        Self { given, surnames }
    }
}

/// How people shorten a person's name: the first given name or both, an alias in their place, the
/// first surname or both, or a given name with either; one of the two may be an initial.
/// The second given name alone, or the second surname, may well be someone else.
fn calls(said: &[String], known: &Known) -> bool {
    let name = Parts::of(&known.name);
    let mut firsts: Vec<Vec<String>> = known.aliases.iter().map(|a| words(a)).collect();
    firsts.push(name.given.clone());
    firsts.push(name.given.iter().take(1).cloned().collect());
    let starts = |said: &[String], full: &[String]| {
        !said.is_empty() && said.len() <= full.len() && said.iter().zip(full).all(|(s, f)| s == f)
    };
    let initial = |said: &[String], full: &[String]| match (said, full) {
        ([s], [f, ..]) => s.chars().count() == 1 && f.starts_with(s.as_str()),
        _ => false,
    };
    firsts.iter().any(|f| f == said)
        || starts(said, &name.surnames)
        || (1..said.len()).any(|n| {
            let (first, last) = said.split_at(n);
            let whole = firsts.iter().any(|f| f == first);
            (whole && (starts(last, &name.surnames) || initial(last, &name.surnames)))
                || (initial(first, &name.given) && starts(last, &name.surnames))
        })
}

enum Named<'a> {
    Fit(Vec<&'a Known>),
    /// Part of a name, but not a way people shorten one: offered, never linked.
    Near(Vec<&'a Known>),
    No,
}

/// Every name a page has, as compared words.
fn names(known: &Known) -> impl Iterator<Item = Vec<String>> {
    std::iter::once(&known.name)
        .chain(&known.aliases)
        .map(|n| words(n))
}

fn by_name<'a>(said: &Said, known: &'a [Known]) -> Named<'a> {
    let words = &said.words;
    if words.is_empty() {
        return Named::No;
    }
    let may: Vec<_> = known
        .iter()
        .filter(|k| said.kind.is_none_or(|kind| k.kind == kind))
        .collect();
    let whole = |k: &Known| {
        names(k)
            .any(|n| n == *words || (n.len() == words.len() && n.iter().all(|w| words.contains(w))))
    };
    let exact: Vec<_> = may.iter().copied().filter(|k| whole(k)).collect();
    if words.len() > 1 && !exact.is_empty() {
        return Named::Fit(exact);
    }
    // One word: a person whose surname it is and a company it begins both fit.
    let short = |k: &Known| match k.kind {
        Kind::Person | Kind::Me => calls(words, k),
        Kind::Organisation => names(k).any(|n| n.starts_with(words)),
        Kind::Context | Kind::Meeting => false,
    };
    let fits: Vec<_> = may
        .iter()
        .copied()
        .filter(|k| whole(k) || short(k))
        .collect();
    if !fits.is_empty() {
        return Named::Fit(fits);
    }
    // Ordinary words are in the names of companies and projects, so one alone says little.
    let part = |k: &Known| {
        (k.kind == Kind::Person || words.len() > 1)
            && names(k).any(|n| words.iter().all(|w| n.contains(w)))
    };
    let near: Vec<_> = may.into_iter().filter(|k| part(k)).collect();
    if near.is_empty() {
        Named::No
    } else {
        Named::Near(near)
    }
}

fn settle(fits: Vec<&Known>, present: &[String]) -> Who {
    let here: Vec<_> = fits
        .iter()
        .copied()
        .filter(|k| present.contains(&k.id))
        .collect();
    let fits = by_use(if here.is_empty() { fits } else { here });
    match fits.as_slice() {
        [] => Who::Nobody,
        [one] => Who::One(one.id.clone()),
        [first, next, ..] if first.uses >= USUAL && first.uses >= next.uses * TIMES => {
            Who::One(first.id.clone())
        }
        all => Who::Ask(all.iter().map(|k| k.id.clone()).collect()),
    }
}

fn offer(close: Vec<&Known>) -> Who {
    let ids = by_use(close).into_iter().map(|k| k.id.clone());
    Who::Suggest(ids.take(OFFERED).collect())
}

fn by_use(mut all: Vec<&Known>) -> Vec<&Known> {
    all.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.id.cmp(&b.id)));
    all
}

fn close_to(said: &Said, known: &[Known]) -> Who {
    let all: Vec<_> = known
        .iter()
        .filter(|k| sounds_alike(&said.words, k))
        .collect();
    if all.is_empty() {
        Who::Nobody
    } else {
        offer(all)
    }
}

/// Every word said is one of the page's or close to it, or the first and last words are a person's
/// name and surname; the words run together count too.
fn sounds_alike(said: &[String], known: &Known) -> bool {
    let (Some(first), Some(last)) = (said.first(), said.last()) else {
        return false;
    };
    let person = Parts::of(&known.name);
    let ends = known.kind == Kind::Person
        && said.len() > 1
        && person.given.first().is_some_and(|g| close(first, g))
        && person.surnames.iter().any(|s| close(last, s));
    ends || names(known).any(|name| {
        said.iter().all(|s| name.iter().any(|n| close(s, n)))
            || close(&said.concat(), &name.concat())
    })
}

/// A letter or two apart, by how the words are written or by how they sound.
fn close(a: &str, b: &str) -> bool {
    let slips = |a: &str, b: &str| match a.chars().count().min(b.chars().count()) {
        0..=3 => 0,
        4..=6 => 1,
        _ => 2,
    };
    let (x, y) = (sound(a), sound(b));
    let heard = slips(&x, &y).min(1);
    strsim::damerau_levenshtein(a, b) <= slips(a, b)
        || (x.len().min(y.len()) >= 3 && strsim::levenshtein(&x, &y) <= heard)
}

/// How a word sounds, roughly, to a Spanish or an English ear: letters that are heard alike become
/// one, a silent h goes, and a doubled letter counts once.
fn sound(word: &str) -> String {
    let mut text = word.to_owned();
    for (from, to) in [
        ("chl", "kl"),
        ("chr", "kr"),
        ("ph", "f"),
        ("sh", "x"),
        ("ch", "x"),
        ("th", "t"),
        ("ck", "k"),
        ("qu", "k"),
        ("ce", "se"),
        ("ci", "si"),
        ("ge", "je"),
        ("gi", "ji"),
    ] {
        text = text.replace(from, to);
    }
    let mut out = String::new();
    for c in text.chars() {
        let c = match c {
            'h' => continue,
            'v' => 'b',
            'z' => 's',
            'c' | 'q' => 'k',
            'y' => 'i',
            'w' => 'u',
            c => c,
        };
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}
