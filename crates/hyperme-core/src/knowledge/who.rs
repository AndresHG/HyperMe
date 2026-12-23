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
/// The address is a bare one, as `Mailbox` has it. A meeting's page is never who a name means.
pub fn who(asked: Asked<'_>, known: &[Known]) -> Who {
    let known: Vec<_> = known.iter().filter(|k| k.kind != Kind::Meeting).collect();
    let said = asked.said.map(Said::read).unwrap_or_default();
    let named = by_name(&said, &known);
    let address = asked.address.map(|a| a.trim().to_lowercase());
    let Some(address) = address.filter(|a| !a.is_empty()) else {
        return match named {
            Named::Fit(fits) => match settle(fits.clone(), asked.present) {
                Who::One(id)
                    if fits
                        .iter()
                        .any(|k| k.id == id && starts_elsewhere(&said, k)) =>
                {
                    if fits.len() > 1 {
                        Who::Ask(by_use(fits).into_iter().map(|k| k.id.clone()).collect())
                    } else {
                        offer(fits)
                    }
                }
                found => found,
            },
            Named::Near(near) => offer(by_use(near)),
            Named::No => close_to(&said, &known),
        };
    };
    let fits = match named {
        Named::Fit(all) | Named::Near(all) => all,
        Named::No => Vec::new(),
    };
    let has = |k: &&Known| k.email.iter().any(|e| e.trim().to_lowercase() == address);
    let owners: Vec<_> = known.iter().copied().filter(has).collect();
    if !owners.is_empty() {
        // Two people may share an address: the name says which.
        let both: Vec<_> = owners
            .iter()
            .copied()
            .filter(|k| fits.contains(k))
            .collect();
        if !both.is_empty() {
            return settle(both, asked.present);
        }
        let alike = |k: &&Known| said.words.is_empty() || shares_a_word(&said.words[..1], k);
        return if fits.is_empty() && owners.iter().any(alike) {
            settle(owners, asked.present)
        } else {
            offer([by_use(owners), by_use(fits)].concat())
        };
    }
    let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
    let of = |k: &&Known| k.domains.iter().any(|d| within(domain, &d.to_lowercase()));
    let company: Vec<_> = known.iter().copied().filter(of).collect();
    if let Some(one) = fits.iter().find(|k| company.contains(k)) {
        return Who::One(one.id.clone());
    }
    if !fits.is_empty() {
        return offer(by_use(fits));
    }
    match (company.is_empty(), said.words.is_empty()) {
        (true, _) => close_to(&said, &known),
        // Someone new at a known company: the company is all that is known, and it is not them.
        (false, false) => match close_to(&said, &known) {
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
pub(super) fn words(text: &str) -> Vec<String> {
    // An accent may be a character of its own after its letter, as in names of files on a Mac.
    let joined = |c: &char| !('\u{300}'..='\u{36f}').contains(c);
    let text: String = text.chars().filter(joined).collect();
    let plain = |w: String| w.replace('ñ', "n").replace('ç', "c");
    folded_words(&text).into_iter().map(plain).collect()
}

/// What was said, in order and without the words around a name.
#[derive(Debug, Default)]
struct Said {
    /// Every word, for names that begin with one of those: "La Rosa", "Proyecto Apolo".
    all: Vec<String>,
    words: Vec<String>,
    /// "The Nightjar project" can only be a project.
    project: bool,
}

/// Said or written before a name.
const BEFORE: [&str; 23] = [
    "senor",
    "senora",
    "senorita",
    "sr",
    "sra",
    "srta",
    "don",
    "dona",
    "doctor",
    "doctora",
    "dr",
    "dra",
    "prof",
    "profesor",
    "profesora",
    "mr",
    "mrs",
    "ms",
    "miss",
    "the",
    "el",
    "la",
    "los",
];
const PROJECT: [&str; 2] = ["proyecto", "project"];
/// Inside a surname, and left out as often as not: "de la Fuente".
const PARTICLES: [&str; 9] = ["de", "del", "la", "las", "los", "da", "van", "von", "der"];

impl Said {
    fn read(said: &str) -> Self {
        // "Alex's", and "Alex Example (Acme)" as mail names have it.
        let said = said.replace('\u{2019}', "'");
        let said = said.split(" (").next().unwrap_or_default().trim();
        let said = said.strip_suffix("'s").unwrap_or(said);
        let all = match said.split_once(',') {
            Some((last, first)) => words(&format!("{first} {last}")),
            None => words(said),
        };
        let mut said = Self {
            words: all.clone(),
            all,
            project: false,
        };
        while said.words.len() > 1 && BEFORE.contains(&said.words[0].as_str()) {
            said.words.remove(0);
        }
        let is = |w: Option<&String>| w.is_some_and(|w| PROJECT.contains(&w.as_str()));
        if said.words.len() > 1 && is(said.words.first()) {
            said.words.remove(0);
            said.project = true;
        } else if said.words.len() > 1 && is(said.words.last()) {
            said.words.pop();
            said.project = true;
        }
        // "De la" is no name.
        if without_particles(&said.words).is_empty() {
            said.words.clear();
        }
        said
    }
}

/// A person's name in its parts, without particles. With four words or more the first two are
/// given names, as in "María Elena Fonseca Ruiz". With three, the second may be either, and
/// nothing here says which: see [`starts_elsewhere`].
struct Parts {
    given: Vec<String>,
    surnames: Vec<String>,
}

impl Parts {
    fn of(name: &str) -> Self {
        let mut given = without_particles(&words(name));
        let surnames = given.split_off(if given.len() > 3 {
            2
        } else {
            given.len().min(1)
        });
        Self { given, surnames }
    }
}

fn without_particles(words: &[String]) -> Vec<String> {
    let kept = words.iter().filter(|w| !PARTICLES.contains(&w.as_str()));
    kept.cloned().collect()
}

/// How people shorten a person's name: the first given name or both, an alias in their place, the
/// first surname or both, or a given name with either; one of the two may be an initial.
/// The second given name alone, or the second surname, may well be someone else.
fn calls(said: &[String], known: &Known) -> bool {
    let said = without_particles(said);
    if said.is_empty() {
        return false;
    }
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
    firsts.contains(&said)
        || starts(&said, &name.surnames)
        || (1..said.len()).any(|n| {
            let (first, last) = said.split_at(n);
            let whole = firsts.iter().any(|f| f == first);
            (whole && (starts(last, &name.surnames) || initial(last, &name.surnames)))
                || (initial(first, &name.given) && starts(last, &name.surnames))
        })
}

/// Whether what was said starts with another word than the person's name and aliases do: a surname
/// alone, or a second given name. By their shape the two are the same, "Soto" for Tina Soto and
/// "Amaro Pinto" for José Amaro Pinto, and the second may be someone else, so neither is a link.
fn starts_elsewhere(said: &Said, known: &Known) -> bool {
    let first = |words: &[String]| without_particles(words).into_iter().next();
    let Some(said_first) = first(&said.words) else {
        return false;
    };
    let same = |name: String| {
        name == said_first || (said_first.chars().count() == 1 && name.starts_with(&said_first))
    };
    known.kind == Kind::Person
        && !names(known).any(|n| n == said.all || turned(&n, &said.words))
        && !names(known).filter_map(|n| first(&n)).any(same)
}

/// A name as lists have it, the surnames first. With two words only, that may be someone else:
/// Martín Alonso and Alonso Martín.
fn turned(name: &[String], said: &[String]) -> bool {
    name.len() > 2 && (1..name.len()).any(|at| [&name[at..], &name[..at]].concat() == said)
}

enum Named<'a> {
    Fit(Vec<&'a Known>),
    /// Part of a name, but not a way people shorten one: offered, never linked.
    Near(Vec<&'a Known>),
    No,
}

/// Every name a page has, as compared words; "Proyecto Apolo" is also called Apolo, and "El Corte
/// Azul" Corte Azul.
fn names(known: &Known) -> impl Iterator<Item = Vec<String>> {
    let all = std::iter::once(&known.name).chain(&known.aliases);
    all.flat_map(|name| {
        let name = Said::read(name);
        let short = (name.words.len() > 1 || name.project) && name.words != name.all;
        [Some(name.all), short.then_some(name.words)]
    })
    .flatten()
}

fn by_name<'a>(said: &Said, known: &[&'a Known]) -> Named<'a> {
    let find = |fits: &dyn Fn(&Known) -> bool| -> Vec<&'a Known> {
        known.iter().copied().filter(|k| fits(k)).collect()
    };
    let words = &said.words;
    if words.is_empty() {
        return Named::No;
    }
    if said.all != *words {
        let whole = find(&|k| names(k).any(|n| n == said.all));
        if !whole.is_empty() {
            return Named::Fit(whole);
        }
    }
    let may = |k: &Known| !said.project || k.kind == Kind::Context;
    let whole = |k: &Known| may(k) && names(k).any(|n| n == *words || turned(&n, words));
    let exact = find(&whole);
    if words.len() > 1 && !exact.is_empty() {
        return Named::Fit(exact);
    }
    let person = |k: &Known| matches!(k.kind, Kind::Person | Kind::Me);
    let mut fits = find(&|k| whole(k) || (may(k) && person(k) && calls(words, k)));
    // A company by its first words: with a person of that name it is a tie, alone only a guess,
    // since "the bank" is any bank.
    let begins = |k: &Known| {
        may(k) && k.kind == Kind::Organisation && names(k).any(|n| n.starts_with(words))
    };
    if !fits.is_empty() {
        let more = find(&|k| begins(k) && !whole(k));
        fits.extend(more);
        return Named::Fit(fits);
    }
    // Ordinary words are in the names of companies and projects, so one alone says little.
    let part = |k: &Known| {
        may(k)
            && (person(k) || words.len() > 1)
            && names(k).any(|n| words.iter().all(|w| n.contains(w)))
    };
    let near = find(&|k| begins(k) || part(k));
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
        // The user is in every meeting, which says nothing of a namesake.
        .filter(|k| k.kind != Kind::Me && present.contains(&k.id))
        .collect();
    let fits = by_use(if here.is_empty() { fits } else { here });
    match fits.as_slice() {
        [] => Who::Nobody,
        [one] => Who::One(one.id.clone()),
        // Never a company: people are what a name on its own most often means.
        [first, next, ..]
            if first.kind != Kind::Organisation
                && first.uses >= USUAL
                && first.uses >= next.uses * TIMES =>
        {
            Who::One(first.id.clone())
        }
        all => Who::Ask(all.iter().map(|k| k.id.clone()).collect()),
    }
}

fn offer(close: Vec<&Known>) -> Who {
    let ids = close.into_iter().map(|k| k.id.clone());
    Who::Suggest(ids.take(OFFERED).collect())
}

fn by_use(mut all: Vec<&Known>) -> Vec<&Known> {
    all.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.id.cmp(&b.id)));
    all
}

fn close_to(said: &Said, known: &[&Known]) -> Who {
    let all = known.iter().copied();
    let all: Vec<_> = all.filter(|k| sounds_alike(&said.words, k)).collect();
    if all.is_empty() {
        Who::Nobody
    } else {
        offer(by_use(all))
    }
}

/// Whether the first word of a name can be that of an address's owner, however it is written.
fn shares_a_word(said: &[String], known: &Known) -> bool {
    names(known).any(|name| said.iter().any(|s| name.iter().any(|n| close(s, n))))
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
