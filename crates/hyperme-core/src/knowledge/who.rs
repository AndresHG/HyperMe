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
/// A longer text is no name: those of mail and calendars come from strangers.
const LONGEST: usize = 100;
/// The most names a card offers.
const OFFERED: usize = 3;

/// The order is R-20's: address, name or alias, the company of the mail domain; a tie goes to who
/// is present, then to the usual one. A name and an address that do not agree are never a link.
/// The address is a bare one, as `Mailbox` has it. A meeting's page is never who a name means.
pub fn who(asked: Asked<'_>, known: &[Known]) -> Who {
    if asked.said.is_some_and(|s| s.chars().count() > LONGEST) {
        return Who::Nobody;
    }
    let known: Vec<_> = known.iter().filter(|k| k.kind != Kind::Meeting).collect();
    let said = asked.said.map(Said::read).unwrap_or_default();
    let named = by_name(&said, &known);
    let address = asked.address.map(|a| a.trim().to_lowercase());
    let Some(address) = address.filter(|a| !a.is_empty()) else {
        return match named {
            Named::Fit(fits) => sure(&said, fits, asked.present),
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
        // "Van" is a name too, though it is not one to look for.
        let first = said.words.first().or(said.all.first());
        let alike = |k: &&Known| first.is_none_or(|first| is_called(first, k));
        let alike: Vec<_> = owners.iter().copied().filter(alike).collect();
        // The first name and the address agree, or there is no name: however the rest is written.
        let by_address = both.is_empty() && fits.is_empty();
        let meant = if by_address { alike } else { both };
        return if meant.is_empty() {
            offer([by_use(owners), by_use(fits)].concat())
        } else if by_address || (owners.len() == 1 && !meant.iter().any(|k| led(&said, k))) {
            settle(meant, asked.present)
        } else {
            sure(&said, meant, asked.present)
        };
    }
    let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
    let of = |k: &&Known| k.domains.iter().any(|d| within(domain, &d.to_lowercase()));
    let company: Vec<_> = known.iter().copied().filter(of).collect();
    let there: Vec<_> = fits
        .iter()
        .copied()
        .filter(|k| company.contains(k))
        .collect();
    // Half the name of a company is a guess, and with a person who fits it may be them.
    let whole = |k: &&Known| names(k).any(|n| n == said.words || n == said.all);
    let person = fits
        .iter()
        .any(|k| k.kind != Kind::Organisation && k.kind != Kind::Context);
    if !person {
        let named: Vec<_> = there.iter().copied().filter(whole).collect();
        if !named.is_empty() {
            return settle(named, asked.present);
        }
        if there.len() > 1 {
            return ask(there);
        }
    }
    if !fits.is_empty() {
        return offer(by_use(fits));
    }
    match (company.is_empty(), said.all.is_empty()) {
        (true, _) => close_to(&said, &known),
        // Someone new at a known company: the company is all that is known, and it is not them.
        (false, false) => match close_to(&said, &known) {
            Who::Nobody => offer(company),
            close => close,
        },
        (false, true) => settle(company, asked.present),
    }
}

/// Who it is among those that fit, unless what was said may well be someone else (see [`unsure`]):
/// then it is asked about, or suggested when nobody else fits.
fn sure(said: &Said, fits: Vec<&Known>, present: &[String]) -> Who {
    match settle(fits.clone(), present) {
        Who::One(id) if fits.iter().any(|k| k.id == id && unsure(said, k)) => match fits.len() {
            1 => offer(fits),
            _ => ask(fits),
        },
        found => found,
    }
}

fn ask(fits: Vec<&Known>) -> Who {
    Who::Ask(by_use(fits).into_iter().map(|k| k.id.clone()).collect())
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
    // "O'Brien" is one word, and its O no initial; "Alex's" is two.
    let (mut joined_up, mut letters) = (String::new(), 0);
    for c in text.chars().filter(joined) {
        if letters == 1 && matches!(c, '\'' | '\u{2019}') {
            continue;
        }
        letters = if c.is_alphanumeric() { letters + 1 } else { 0 };
        joined_up.push(c);
    }
    let text = joined_up;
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
    /// "Don Pedro", but not "Don Example": that may be someone called Don.
    don: bool,
    /// "Los Vega" are several people.
    family: bool,
    /// Every word, those in brackets too, when there are any.
    full: Vec<String>,
    /// Something in brackets was all that followed the first name: "Alex (Sample)".
    cut: bool,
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
pub(super) const PARTICLES: [&str; 9] =
    ["de", "del", "la", "las", "los", "da", "van", "von", "der"];

impl Said {
    fn read(said: &str) -> Self {
        // "Alex's", and "Alex Example (Acme)" as mail names have it.
        let said = said.replace('\u{2019}', "'");
        let full = words(&said);
        let (said, brackets) = without_brackets(&said);
        let said = said.trim();
        let text = said.strip_suffix("'s").unwrap_or(said);
        let all = match text.split_once(',') {
            Some((last, first)) => words(&format!("{first} {last}")),
            None => words(text),
        };
        let mut said = Self {
            words: all.clone(),
            all,
            full: if brackets { full } else { Vec::new() },
            ..Self::default()
        };
        while said.words.len() > 1 && BEFORE.contains(&said.words[0].as_str()) {
            let before = said.words.remove(0);
            said.don |= matches!(before.as_str(), "don" | "dona");
            said.family |= before == "los";
        }
        // "De la Fuente (Juan)" and "Grantham-Hale (Juan)" too.
        let before = said.all.len() - said.words.len();
        let tokens = text.split_whitespace().map(words).filter(|w| !w.is_empty());
        let tokens = tokens
            .skip(before)
            .filter(|w| !without_particles(w).is_empty());
        said.cut = brackets && tokens.count() <= 1;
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

/// A text without what is in brackets, and whether there was any: a firm or a nickname in the names
/// of mail, "Alex Example (Acme)" or "Robert (Bob) Example".
fn without_brackets(text: &str) -> (String, bool) {
    let mut out = String::new();
    let mut depth = 0_usize;
    let mut any = false;
    for c in text.chars() {
        match c {
            '(' => {
                (depth, any) = (depth + 1, true);
                out.push(' ');
            }
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    (out, any)
}

/// A person's name in its parts, without particles. With four words or more the first two are
/// given names, as in "María Elena Fonseca Ruiz". With three, the second may be either, and
/// nothing here says which: see [`unsure`].
struct Parts {
    /// The first given name whole: "Jean-Paul".
    first: Vec<String>,
    given: Vec<String>,
    surnames: Vec<String>,
}

impl Parts {
    fn of(name: &str) -> Self {
        let mut given = parts(name);
        let surnames = given.split_off(if given.len() > 3 {
            2
        } else {
            given.len().min(1)
        });
        Self {
            first: given.first().cloned().unwrap_or_default(),
            given: given.concat(),
            surnames: surnames.concat(),
        }
    }
}

/// The parts of a name without particles, titles and what is in brackets, each with its words: what
/// a hyphen joins is one, as "Grantham-Hale" and "Jean-Paul" are.
fn parts(name: &str) -> Vec<Vec<String>> {
    let (name, _) = without_brackets(name);
    let all = name.split_whitespace().map(words);
    let mut all: Vec<_> = all.filter(|w| !w.is_empty()).collect();
    // Don is a first name too, so only before a name that is long without it.
    let title = |all: &[Vec<String>]| match all {
        [first, _, ..] if first.len() == 1 && BEFORE.contains(&first[0].as_str()) => {
            !matches!(first[0].as_str(), "don" | "dona") || all.len() > 3
        }
        _ => false,
    };
    while title(&all) {
        all.remove(0);
    }
    let all = all.into_iter().enumerate();
    all.filter(|(n, w)| *n == 0 || !without_particles(w).is_empty())
        .map(|(_, w)| w)
        .collect()
}

/// A page's name without particles, but with its first word: Van Nguyen is called Van.
fn core(name: &[String]) -> Vec<String> {
    let Some((first, rest)) = name.split_first() else {
        return Vec::new();
    };
    [vec![first.clone()], without_particles(rest)].concat()
}

fn without_particles(words: &[String]) -> Vec<String> {
    let kept = words.iter().filter(|w| !PARTICLES.contains(&w.as_str()));
    kept.cloned().collect()
}

/// How people shorten a person's name: the first given name or both, an alias in their place, the
/// first surname or both, or a given name with either; one of the two may be an initial.
/// The second given name alone, or the second surname, may well be someone else.
fn calls(said: &[String], known: &Known) -> bool {
    let name = Parts::of(&known.name);
    // "De la Rosa" is a surname, and Rosa no surname of Rosa Vidal; Van Nguyen is called Van.
    let surname = without_particles(said);
    let said = core(said);
    if surname.is_empty() {
        return false;
    }
    let mut firsts: Vec<Vec<String>> = known.aliases.iter().map(|a| words(a)).collect();
    firsts.push(name.given.clone());
    firsts.push(name.first);
    // "Jean" is what a Jean-Paul may be called, but Jean Martin is not Jean-Paul Martin.
    let half = said.len() == 1 && name.given.first() == said.first();
    let starts = |said: &[String], full: &[String]| {
        !said.is_empty() && said.len() <= full.len() && said.iter().zip(full).all(|(s, f)| s == f)
    };
    let initial = |said: &[String], full: &[String]| match (said, full) {
        ([s], [f, ..]) => s.chars().count() == 1 && f.starts_with(s.as_str()),
        _ => false,
    };
    half || firsts.contains(&said)
        || starts(&surname, &name.surnames)
        || (1..said.len()).any(|n| {
            let (first, last) = said.split_at(n);
            let whole = firsts.iter().any(|f| f == first);
            (whole && (starts(last, &name.surnames) || initial(last, &name.surnames)))
                || (initial(first, &name.given) && starts(last, &name.surnames))
        })
}

/// Whether what was said starts with another word than the person's name and aliases do: a surname
/// alone, or a second given name.
fn starts_elsewhere(said: &Said, known: &Known) -> bool {
    let Some(first) = said.words.first() else {
        return false;
    };
    let same =
        |name: &String| name == first || (first.chars().count() == 1 && name.starts_with(first));
    matches!(known.kind, Kind::Person | Kind::Me)
        && !names(known).any(|n| n == said.all || turned(&n, &said.words))
        && !names(known).any(|n| n.first().is_some_and(same))
}

/// Whether a person who fits what was said may well not be the one meant.
///
/// With three words in the name, a surname and a second given name have the same shape: "García" of
/// Juan García Pinto and "Amaro" of José Amaro Pinto. The second may be someone else, so neither is
/// a link. In a name of two words the last is the surname, and one who fits is linked (E-3).
fn unsure(said: &Said, known: &Known) -> bool {
    if !matches!(known.kind, Kind::Person | Kind::Me) {
        return false;
    }
    if said.cut {
        return !in_full(said, known);
    }
    if names(known).any(|n| n == said.all || turned(&n, &said.words)) {
        return false;
    }
    led(said, known)
        || !calls(&said.words, known)
        || (starts_elsewhere(said, known) && parts(&known.name).len() == 3)
}

/// Whether the word before a surname may be somebody's first name, or makes it a family's: "Don
/// Example", "Van Example", "los Vega".
fn led(said: &Said, known: &Known) -> bool {
    let first = said.words.first();
    let particle = first.is_some_and(|w| PARTICLES.contains(&w.as_str()))
        && !names(known).any(|n| n.windows(said.words.len()).any(|part| part == said.words));
    // "Vega (Alex)" may be Alex.
    said.family || ((said.don || particle || said.cut) && starts_elsewhere(said, known))
}

/// Whether this is the name with what is in its brackets: "Acme (Iberia)" and not "Acme (Labs)".
fn in_full(said: &Said, known: &Known) -> bool {
    let mut names = std::iter::once(&known.name).chain(&known.aliases);
    !said.full.is_empty() && names.any(|n| words(n) == said.full)
}

/// A name as lists have it, the surnames first. With two words only, that may be someone else:
/// Martín Alonso and Alonso Martín.
fn turned(name: &[String], said: &[String]) -> bool {
    core(name).len() > 2 && (1..name.len()).any(|at| [&name[at..], &name[..at]].concat() == said)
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
    let full = find(&|k| in_full(said, k));
    if !full.is_empty() {
        return Named::Fit(full);
    }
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
    let exact = find(&|k| may(k) && names(k).any(|n| n == *words));
    if words.len() > 1 && !exact.is_empty() {
        return Named::Fit(exact);
    }
    let person = |k: &Known| matches!(k.kind, Kind::Person | Kind::Me);
    let whole = |k: &Known| exact.iter().any(|e| e.id == k.id);
    // In another order it is only one more way of calling somebody.
    let around = |k: &Known| may(k) && names(k).any(|n| turned(&n, words));
    let mut fits = find(&|k| whole(k) || around(k) || (may(k) && person(k) && calls(words, k)));
    // A company by its first words: with a person of that name it is a tie, alone only a guess,
    // since "the workshop" is any workshop.
    let begins = |k: &Known| {
        may(k) && k.kind == Kind::Organisation && names(k).any(|n| n.starts_with(words))
    };
    // Ordinary words are in the names of companies and projects, so one alone says little.
    let part = |k: &Known| {
        may(k)
            && (person(k) || words.len() > 1)
            && names(k).any(|n| words.iter().all(|w| n.contains(w)))
    };
    if !fits.is_empty() {
        // A surname alone can also be the last word of a name of three, the second given name out.
        let elsewhere = fits.iter().all(|k| starts_elsewhere(said, k));
        // Of a name of three words the middle one is often left out, a given name as it may be:
        // "Juan Pérez" is Juan Carlos Pérez as well as Juan Pérez Gil. And "Sr. Alonso" is Juan
        // Carlos Alonso before he is Alonso Vega.
        let short = core(words);
        let surname = without_particles(words);
        let is = |said: &[String], name: &[String]| {
            said == name
                || matches!((said, name), ([s], [n, ..])
                    if s.chars().count() == 1 && n.starts_with(s.as_str()))
        };
        let middle_out = |k: &Known| {
            let name = parts(&k.name);
            let [whole, _, last] = name.as_slice() else {
                return false;
            };
            surname == *last
                || (1..short.len()).any(|n| {
                    let first = &short[..n];
                    let called = names(k).any(|n| is(first, &n[..n.len().min(1)]));
                    (called || first == whole) && is(&short[n..], last)
                })
        };
        let more = |k: &Known| {
            (exact.is_empty() && begins(k))
                || (person(k) && (middle_out(k) || (elsewhere && part(k))))
        };
        let more = find(&|k| more(k) && !fits.iter().any(|f| f.id == k.id));
        fits.extend(more);
        return Named::Fit(fits);
    }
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
        // Never a company: people are what a name on its own most often means. Nor the user, whose
        // own page is used the most by nature.
        [first, next, ..]
            if !matches!(first.kind, Kind::Organisation | Kind::Me)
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

/// Whether an address's owner can be called by this first name: the same, or heard the same. A
/// letter apart is another person: Luis and Luisa share an address more often than not.
fn is_called(first: &str, known: &Known) -> bool {
    names(known).any(|name| name.first().is_some_and(|n| sound(n) == sound(first)))
}

/// Every word said is one of the page's or close to it, or more of a name than the page has, or the
/// first and last words are a person's name and surname; the words run together count too.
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
            // One word of a company or a project is in many other names.
            || ((name.len() > 1 || known.kind == Kind::Person) && said.starts_with(&name))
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
        ("ee", "i"),
        ("oo", "u"),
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
