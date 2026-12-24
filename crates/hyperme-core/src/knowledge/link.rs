//! The names in a fact's words become links when it is saved (spec 12, R-9, R-20 to R-22): what puts
//! it on those pages too ([`super::copies`]) and what a graph would be drawn from. For told and for
//! learned facts alike. A name that is not surely one page's stays as it was said, and is asked.

use std::ops::Range;

use super::change::Open;
use super::copies::{Names, file, key};
use super::merge::{file_name, is_name};
use super::page::{self, Kind};
use super::who::{Asked, Known, PARTICLES, Who, who, words};

/// Whom the words of a fact may name.
#[derive(Debug, Clone, Copy)]
pub struct Mentions<'a> {
    /// Names in the words, as the model or the user gave them. One that is not there is dropped.
    pub names: &'a [String],
    pub known: &'a [Known],
    pub files: &'a Names,
    /// The page the fact is on, by id: it gets no link to itself.
    pub own: &'a str,
    /// Pages of who is in the meeting, as for [`who`].
    pub present: &'a [String],
    /// What the user answered before: the name as it was asked, and the page.
    pub chosen: &'a [(String, String)],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linked {
    pub words: String,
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
    /// The words with a link at the first place of each name that is clearly one page's.
    pub fn link(&self, words: &str) -> Linked {
        let tokens = tokens(words);
        let mut taken: Vec<bool> = tokens.iter().map(|t| t.linked).collect();
        let mut links: Vec<(Range<usize>, String)> = Vec::new();
        let mut done: Vec<String> = self
            .files
            .linked_in(words)
            .into_iter()
            .map(|p| p.page.clone())
            .collect();
        let mut open: Vec<Open> = Vec::new();
        let given: Vec<_> = self
            .given()
            .flat_map(|n| places(words, &tokens, n))
            .collect();
        let things = self
            .known
            .iter()
            .filter(|k| matches!(k.kind, Kind::Organisation | Kind::Context));
        let things: Vec<_> = things
            .flat_map(|k| std::iter::once(&k.name).chain(&k.aliases))
            .flat_map(|n| places(words, &tokens, n))
            .collect();
        for spots in self.spots(words, &tokens, &given) {
            let free = |spot: &Range<usize>| !taken[spot.clone()].contains(&true);
            let free: Vec<_> = spots.into_iter().filter(free).collect();
            let alone = |spot: &&Range<usize>| !in_a_longer_name(&tokens, &given, &things, spot);
            let whole = free.iter().find(alone);
            let Some(spot) = whole.or(free.first()) else {
                continue;
            };
            let at = tokens[spot.start].at.start..tokens[spot.end - 1].at.end;
            let said = &words[at.clone()];
            let chosen = self.chosen.iter().find(|(name, _)| key(name) == key(said));
            let found = match chosen {
                Some((_, page)) => Who::One(page.clone()),
                None => who(
                    Asked {
                        said: Some(said),
                        address: None,
                        present: self.present,
                    },
                    self.known,
                ),
            };
            let pages = match found {
                Who::One(page) if page == self.own || done.contains(&page) => Vec::new(),
                // The answer was of the first place. Without one, beside a word that may be more of
                // the name, it may be somebody else.
                Who::One(page) if chosen.is_some() || whole.is_some() => {
                    if let Some(link) = self.files.link_to(&page, said) {
                        links.push((at.clone(), link));
                        done.push(page);
                        Vec::new()
                    } else {
                        vec![page]
                    }
                }
                Who::One(page) => vec![page],
                Who::Ask(pages) | Who::Suggest(pages) => pages,
                Who::Nobody => Vec::new(),
            };
            if !pages.is_empty() {
                let said = said.to_owned();
                open.push(Open { said, pages });
            }
            for spot in free {
                taken[spot].fill(true);
            }
        }
        links.sort_by_key(|(at, _)| at.start);
        let mut linked = words.to_owned();
        for (at, link) in links.into_iter().rev() {
            linked.replace_range(at, &link);
        }
        Linked {
            words: linked,
            open,
        }
    }

    fn given(&self) -> impl Iterator<Item = &str> {
        let names = self.names.iter().map(String::as_str);
        names.filter(|n| !is_user(n))
    }

    /// The places of each name, the longest name first. A longer name of a known page counts where
    /// it stands over one that was given: "the Acme pilot" is not Acme.
    fn spots(
        &self,
        words: &str,
        tokens: &[Token],
        given: &[Range<usize>],
    ) -> Vec<Vec<Range<usize>>> {
        let mut all: Vec<_> = self.given().map(|n| places(words, tokens, n)).collect();
        let holds = |long: &Range<usize>, short: &Range<usize>| {
            long.len() > short.len() && long.start <= short.start && short.end <= long.end
        };
        for page in self.known {
            for name in std::iter::once(&page.name).chain(&page.aliases) {
                let mut longer = places(words, tokens, name);
                longer.retain(|long| given.iter().any(|short| holds(long, short)));
                all.push(longer);
            }
        }
        all.retain(|spots| !spots.is_empty());
        all.sort_by_key(|spots| std::cmp::Reverse(spots[0].len()));
        all
    }
}

/// Whether the word beside a place may be more of the name: "Ana García", "Ana de la Fuente", "María
/// Ana", "Fco. Vega". Past a "de" it is not, when both were given as names and one is a company or a
/// project: "Diego de Acme", and not "Ana de la Fuente".
///
/// A surname in small letters looks like any other word. So after a name that is no company's a word
/// that is not in [`ORDINARY`] is a doubt too, and before it when the name is itself in small
/// letters. "Saw Vega" and "juan Vega" look the same, and both are linked.
fn in_a_longer_name(
    tokens: &[Token],
    given: &[Range<usize>],
    things: &[Range<usize>],
    spot: &Range<usize>,
) -> bool {
    let two = |beside: &Range<usize>| {
        given.contains(beside) && (things.contains(beside) || things.contains(spot))
    };
    let person = !things.contains(spot);
    let low = person && !tokens[spot.start].capital;
    let after = || {
        let mut n = spot.end;
        while tokens.get(n).is_some_and(|t| t.follows && t.particle) {
            n += 1;
        }
        let own = n > spot.end && given.iter().any(|g| g.start == n && two(g));
        let more = |t: &Token| t.follows && (t.capital || (person && t.small));
        tokens.get(n).is_some_and(more) && !own
    };
    let before = || {
        let mut n = spot.start;
        while n > 0 && tokens[n].follows && tokens[n - 1].particle {
            n -= 1;
        }
        let own = n < spot.start && given.iter().any(|g| g.end == n && two(g));
        // "Fco. Vega", "fco Vega", and people called like a word we know.
        let called = |t: &Token| ["will", "ella", "les"].iter().any(|w| t.key == key(w));
        let doubt =
            |t: &Token| t.capital || t.short || tokens[n].cut || (low && (t.small || called(t)));
        n > 0 && tokens[n].follows && doubt(&tokens[n - 1]) && !own
    };
    // "Los Vega" are a family.
    let family = || person && spot.start > 0 && tokens[spot.start - 1].key == key("los");
    after() || before() || family()
}

/// First names as they are cut short, also without a dot.
const SHORT: [&str; 11] = [
    "ant", "geo", "fco", "fdo", "gmo", "wm", "jno", "jm", "rdo", "chas", "thos",
];

const ROLES: [&str; 14] = [
    "CEO", "CTO", "CFO", "COO", "CIO", "CMO", "CPO", "CISO", "VP", "PM", "PO", "HR", "RRHH", "QA",
];

/// Words that stand beside a name and are no part of it, in English and Spanish. One that is missing
/// costs a needless question. Those that people are called too stay out ("may", "domingo"), but for a
/// few that are nearly always the word: "Ana said", "Ana will", "Ana le dijo".
const ORDINARY: [&str; 565] = [
    "a",
    "about",
    "acaba",
    "acabo",
    "accepted",
    "accepts",
    "acepta",
    "acepto",
    "ademas",
    "adora",
    "after",
    "again",
    "agreed",
    "ahi",
    "ahora",
    "al",
    "algo",
    "alli",
    "also",
    "always",
    "and",
    "anoche",
    "answered",
    "answers",
    "ante",
    "antes",
    "approved",
    "aprobo",
    "aprueba",
    "aqui",
    "are",
    "arrived",
    "arrives",
    "as",
    "asked",
    "asks",
    "at",
    "aun",
    "aunque",
    "ayer",
    "ayuda",
    "ayudara",
    "ayudo",
    "became",
    "because",
    "become",
    "before",
    "believes",
    "bought",
    "bring",
    "brings",
    "brought",
    "busca",
    "busco",
    "but",
    "buys",
    "by",
    "cada",
    "called",
    "calls",
    "cambia",
    "cambiara",
    "cambio",
    "came",
    "can",
    "cancela",
    "canceled",
    "cancelled",
    "cancelo",
    "changed",
    "changes",
    "chooses",
    "chose",
    "closed",
    "closes",
    "cobra",
    "cobro",
    "comes",
    "coming",
    "como",
    "company",
    "comparte",
    "compartio",
    "compra",
    "compro",
    "con",
    "confirma",
    "confirmed",
    "confirmo",
    "confirms",
    "conoce",
    "conocio",
    "contesta",
    "contesto",
    "conto",
    "contra",
    "coordina",
    "coordino",
    "cree",
    "creo",
    "cual",
    "cuando",
    "cumple",
    "dado",
    "de",
    "debe",
    "deberia",
    "debia",
    "decide",
    "decided",
    "decides",
    "decidio",
    "deja",
    "dejo",
    "del",
    "delivered",
    "delivers",
    "desde",
    "despues",
    "detesta",
    "dice",
    "did",
    "dijo",
    "dirige",
    "disagree",
    "disagrees",
    "does",
    "donde",
    "dos",
    "drinks",
    "durante",
    "during",
    "e",
    "each",
    "eats",
    "el",
    "ella",
    "ellos",
    "empezara",
    "empezo",
    "empieza",
    "empresa",
    "en",
    "encontro",
    "encuentra",
    "ended",
    "ends",
    "entonces",
    "entre",
    "entrega",
    "entregara",
    "entrego",
    "envia",
    "enviara",
    "envie",
    "envio",
    "equipo",
    "era",
    "es",
    "esa",
    "ese",
    "eso",
    "espera",
    "espero",
    "esta",
    "estaba",
    "estan",
    "estara",
    "este",
    "esten",
    "esto",
    "estudia",
    "estudio",
    "estuvo",
    "every",
    "expected",
    "expects",
    "explained",
    "explains",
    "explica",
    "explico",
    "feels",
    "finds",
    "finished",
    "finishes",
    "firma",
    "firmara",
    "firmaran",
    "firme",
    "firmo",
    "five",
    "flew",
    "flies",
    "for",
    "found",
    "four",
    "from",
    "fue",
    "fueron",
    "gave",
    "gestiona",
    "gets",
    "gives",
    "goes",
    "got",
    "ha",
    "habla",
    "hablara",
    "hablo",
    "hace",
    "had",
    "haga",
    "han",
    "handles",
    "has",
    "hasta",
    "hated",
    "hates",
    "have",
    "hay",
    "he",
    "hears",
    "helped",
    "helps",
    "her",
    "here",
    "his",
    "hizo",
    "hoped",
    "hopes",
    "hoy",
    "iba",
    "if",
    "in",
    "insiste",
    "insisted",
    "insistio",
    "insists",
    "into",
    "introduced",
    "introduces",
    "is",
    "it",
    "its",
    "join",
    "joined",
    "joins",
    "jueves",
    "keeps",
    "kept",
    "knows",
    "la",
    "las",
    "last",
    "le",
    "leads",
    "left",
    "les",
    "lidera",
    "likes",
    "live",
    "lived",
    "lives",
    "llama",
    "llamaba",
    "llamara",
    "llame",
    "llamo",
    "llega",
    "llegara",
    "llego",
    "lleva",
    "llevan",
    "llevara",
    "llevo",
    "lo",
    "looked",
    "looks",
    "los",
    "loses",
    "lost",
    "loves",
    "luego",
    "lunes",
    "made",
    "makes",
    "manages",
    "manana",
    "manda",
    "mandara",
    "mande",
    "mando",
    "married",
    "martes",
    "me",
    "meet",
    "meeting",
    "mentioned",
    "mentions",
    "met",
    "mi",
    "mientras",
    "miercoles",
    "might",
    "mismo",
    "moved",
    "moves",
    "must",
    "muy",
    "nacio",
    "necesita",
    "necesitaba",
    "needs",
    "never",
    "next",
    "ni",
    "no",
    "nos",
    "not",
    "now",
    "nuestra",
    "nuestro",
    "nunca",
    "o",
    "odia",
    "of",
    "offered",
    "offers",
    "office",
    "oficina",
    "ofrece",
    "ofrecio",
    "often",
    "on",
    "opened",
    "opens",
    "or",
    "organised",
    "organiza",
    "organized",
    "organizo",
    "our",
    "owns",
    "paga",
    "pagara",
    "pago",
    "pague",
    "paid",
    "para",
    "paused",
    "pays",
    "penso",
    "pero",
    "pide",
    "pidio",
    "piensa",
    "planned",
    "plans",
    "plays",
    "podra",
    "podria",
    "por",
    "porque",
    "postponed",
    "prefers",
    "prefiere",
    "pregunta",
    "pregunto",
    "prepara",
    "preparo",
    "presenta",
    "presentara",
    "presented",
    "presento",
    "presents",
    "promised",
    "promises",
    "propone",
    "proposed",
    "proposes",
    "propuso",
    "pudo",
    "puede",
    "pues",
    "put",
    "que",
    "queria",
    "quien",
    "quiere",
    "quiso",
    "reads",
    "really",
    "received",
    "receives",
    "rechaza",
    "rechazo",
    "refused",
    "refuses",
    "rejected",
    "rejects",
    "remains",
    "replied",
    "replies",
    "representa",
    "responde",
    "respondio",
    "retrasa",
    "retraso",
    "returned",
    "returns",
    "reunion",
    "reviewed",
    "reviews",
    "revisa",
    "revisara",
    "revise",
    "reviso",
    "runs",
    "sabado",
    "sabe",
    "sabia",
    "said",
    "saldra",
    "salio",
    "saw",
    "says",
    "se",
    "sea",
    "seemed",
    "seems",
    "sees",
    "send",
    "sends",
    "sent",
    "ser",
    "seria",
    "shared",
    "shares",
    "she",
    "should",
    "showed",
    "shows",
    "si",
    "siempre",
    "sign",
    "signed",
    "signs",
    "sigue",
    "siguio",
    "sin",
    "since",
    "sobre",
    "sold",
    "somos",
    "speaks",
    "spoke",
    "started",
    "starts",
    "stayed",
    "stays",
    "stopped",
    "stops",
    "studied",
    "studies",
    "sus",
    "takes",
    "tambien",
    "tampoco",
    "taught",
    "teaches",
    "team",
    "tells",
    "tendra",
    "tenga",
    "tenia",
    "termina",
    "terminara",
    "termino",
    "than",
    "that",
    "the",
    "their",
    "them",
    "then",
    "there",
    "they",
    "thinks",
    "this",
    "three",
    "tiene",
    "tienen",
    "to",
    "today",
    "todos",
    "told",
    "tomo",
    "tomorrow",
    "too",
    "took",
    "trabaja",
    "trabajo",
    "trae",
    "trajo",
    "travelled",
    "travels",
    "tres",
    "turned",
    "turns",
    "tuvo",
    "two",
    "u",
    "un",
    "una",
    "until",
    "usa",
    "uses",
    "va",
    "van",
    "vaya",
    "vende",
    "vendio",
    "vendra",
    "venga",
    "viaja",
    "viajara",
    "viajo",
    "viene",
    "viernes",
    "vino",
    "vio",
    "visited",
    "visits",
    "vive",
    "vivia",
    "vivio",
    "volvera",
    "volvio",
    "vuelva",
    "vuelve",
    "wanted",
    "wants",
    "was",
    "we",
    "were",
    "when",
    "where",
    "which",
    "while",
    "who",
    "will",
    "wins",
    "with",
    "within",
    "without",
    "work",
    "worked",
    "works",
    "would",
    "writes",
    "wrote",
    "y",
    "ya",
    "yesterday",
    "you",
    "your",
];

/// A word of a sentence, with what is joined to it: "ana@acme.example", "Ana-Belén", "O'Brien".
/// Where a link leads is no word of it, only what it shows.
struct Token {
    at: Range<usize>,
    key: String,
    /// Inside a link.
    linked: bool,
    /// It may be part of a name: "García" and "GIL", and not "CEO".
    capital: bool,
    /// "Mª" and "fco".
    short: bool,
    /// Not in capitals, and not a word we know: "garcía", and also "paid".
    small: bool,
    /// Only a dot is before it: that of a short form or an initial, and also the end of a sentence.
    cut: bool,
    /// "de la", "van": between the parts of a name.
    particle: bool,
    /// Nothing but spaces, brackets, quotes and the dot of a short form is between it and the word before.
    follows: bool,
}

fn tokens(text: &str) -> Vec<Token> {
    let letter = |c: char| {
        c.is_alphanumeric() || matches!(c, '+' | '#' | '_') || ('\u{300}'..='\u{36f}').contains(&c)
    };
    let joins = |c: char| {
        let hyphen = matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{2013}');
        hyphen || matches!(c, '@' | '.' | '/' | '\'' | '\u{2019}' | '&')
    };
    let open = |c: char| {
        c.is_whitespace() || "[]()*'\"\u{2018}\u{2019}\u{201c}\u{201d}\u{ab}\u{bb}".contains(c)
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
        let last = all.last().map_or(0, |t| t.at.end);
        let mut gap = text[last..start].char_indices();
        // "Á. Vega", "J.M. Vega" and "guill. Vega"; and "Ana e. Vega", whose "e" is no word.
        let cut = !all.is_empty() && text[last..start].trim() == ".";
        if let Some(t) = all.last_mut().filter(|t| cut && t.at.len() == 1) {
            t.small = true;
        }
        let low = word.to_lowercase();
        all.push(Token {
            at: start..start + word.len(),
            key: key(word),
            linked: links.iter().any(|(all, _)| all.contains(&start)),
            // "d'Angelo" and "al-Farsi" too.
            capital: !ROLES.contains(&word)
                && word
                    .split(['-', '\'', '\u{2019}'])
                    .any(|part| part.starts_with(char::is_uppercase)),
            short: word.ends_with(['ª', 'º']) || SHORT.contains(&low.as_str()),
            small: word.starts_with(|c: char| c.is_alphabetic() && !c.is_uppercase())
                && !ORDINARY.contains(&words(word).concat().as_str()),
            particle: PARTICLES.contains(&low.as_str())
                || matches!(
                    low.as_str(),
                    "di" | "do" | "dos" | "du" | "el" | "ten" | "ter" | "bin" | "ibn" | "ben"
                ),
            cut,
            follows: cut || !all.is_empty() && gap.all(|(n, c)| open(c) || hidden(last + n)),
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
