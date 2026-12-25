//! Whether the words of a command refer to the selected text (#1567; spec 27 R-17, R-30). Only
//! then does the selection leave the Mac. A plain word rule, English and Spanish, a few
//! microseconds long; it reads questions too, for Chat (#1570). In doubt the text stays:
//! [`Refers::Unsure`] sends nothing, and the command's card says so.

/// What the words say about the selected text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refers {
    /// They mean it: "this", "esto", "this paragraph", "lo seleccionado".
    Yes,
    /// They may mean it ("that", "it", "this meeting", "here"): it is not sent.
    Unsure,
    /// They do not: "call the bank", "this week".
    No,
}

/// Nouns for a piece of text: "this paragraph", "ese párrafo".
const TEXT: &[&str] = &[
    "text",
    "paragraph",
    "paragraphs",
    "sentence",
    "sentences",
    "phrase",
    "phrases",
    "word",
    "words",
    "line",
    "lines",
    "quote",
    "passage",
    "excerpt",
    "snippet",
    "part",
    "bit",
    "code",
    "error",
    "selection",
    "texto",
    "textos",
    "párrafo",
    "párrafos",
    "frase",
    "frases",
    "palabra",
    "palabras",
    "línea",
    "líneas",
    "cita",
    "fragmento",
    "trozo",
    "parte",
    "código",
    "selección",
];

/// Things made of text: the selected one after "this", perhaps another one after "that".
const NEAR_TEXT: &[&str] = &[
    "message",
    "messages",
    "email",
    "emails",
    "mail",
    "note",
    "notes",
    "comment",
    "comments",
    "term",
    "thread",
    "post",
    "article",
    "document",
    "contract",
    "clause",
    "invitation",
    "offer",
    "proposal",
    "request",
    "question",
    "answer",
    "review",
    "table",
    "link",
    "address",
    "name",
    "number",
    "numbers",
    "figure",
    "figures",
    "date",
    "dates",
    "step",
    "steps",
    "points",
    "acronym",
    "function",
    "formula",
    "recipe",
    "description",
    "summary",
    "mensaje",
    "mensajes",
    "correo",
    "correos",
    "nota",
    "notas",
    "comentario",
    "comentarios",
    "término",
    "hilo",
    "artículo",
    "documento",
    "contrato",
    "cláusula",
    "invitación",
    "oferta",
    "propuesta",
    "petición",
    "pregunta",
    "respuesta",
    "reseña",
    "tabla",
    "enlace",
    "dirección",
    "nombre",
    "número",
    "números",
    "cifra",
    "cifras",
    "fecha",
    "fechas",
    "paso",
    "pasos",
    "puntos",
    "sigla",
    "siglas",
    "función",
    "fórmula",
    "receta",
    "descripción",
    "resumen",
];

/// Words that may come between "this" and its noun: "these two lines", "este mismo párrafo".
const BETWEEN: &[&str] = &[
    "whole", "entire", "last", "first", "two", "three", "same", "mismo", "misma", "último",
    "última", "primer", "primera", "dos", "tres",
];

/// Nouns of time after "this" or "este": never the selected text.
const TIME: &[&str] = &[
    "week",
    "weekend",
    "month",
    "quarter",
    "year",
    "morning",
    "afternoon",
    "evening",
    "time",
    "minute",
    "days",
    "weeks",
    "months",
    "semana",
    "semanas",
    "fin",
    "finde",
    "mes",
    "meses",
    "trimestre",
    "año",
    "mañana",
    "tarde",
    "noche",
    "días",
    "vez",
    "momento",
];

/// Words that follow a "this" that stands alone: "a ticket for this in GitHub", "apunta esto para
/// mañana". Any other word may be its noun ("this meeting") or what the user dictates next.
const AFTER_ALONE: &[&str] = &[
    "mean", "means", "say", "says", "is", "are", "was", "a", "an", "the", "sound", "sounds",
    "look", "looks", "seem", "seems", "come", "comes", "make", "makes", "work", "works", "happen",
    "happens", "refer", "in", "into", "to", "for", "on", "with", "from", "by", "as", "at", "about",
    "and", "or", "please", "today", "tomorrow", "tonight", "later", "now", "next", "before",
    "after", "until", "when", "if", "saying", "again", "right", "true", "correct", "wrong", "ok",
    "because", "so", "en", "para", "al", "por", "con", "como", "y", "o", "hoy", "mañana", "ahora",
    "luego", "antes", "después", "cuando", "si", "esta", "este", "el",
];

/// Words that make "that paragraph" a thing and not a clause: "for that paragraph", but "saying that
/// words are lost".
const LINKS: &[&str] = &[
    "for", "from", "with", "about", "of", "in", "into", "on", "to", "para", "con", "de", "sobre",
    "en", "a",
];

/// Words that aim a "this" at something there, so a pause after it announces nothing: "a ticket for
/// this, high priority", but "add this, buy milk".
const AIMED: &[&str] = &["for", "from", "with", "to", "into", "con", "para", "a"];

/// Words that open a clause: what follows says something new ("and this is urgent").
const OPENERS: &[&str] = &[
    "that", "que", "and", "y", "because", "porque", "so", "when", "cuando", "if", "si", "where",
    "donde", "but", "pero", "while", "mientras",
];

/// Words that open a clause anywhere before a "this": it then may mean what was just named ("…for
/// the login bug and assign this to Ana").
const CLAUSES: &[&str] = &["since", "as", "before", "saying", "diciendo"];

/// Verbs that make a "this" the subject of a sentence of its own ("call Ana this is urgent").
const VERBS: &[&str] = &[
    "mean", "means", "say", "says", "is", "are", "was", "sound", "sounds", "look", "looks", "seem",
    "seems", "come", "comes", "make", "makes", "work", "works", "happen", "happens",
];

/// Words that may follow a pause without being what the user dictates.
const POLITE: &[&str] = &[
    "please", "thanks", "thank", "por", "favor", "gracias", "porfa",
];

/// Words before an "it" that may be the selected text: "a ticket for it", "add it to my list".
const OBJECT_OF: &[&str] = &[
    "for", "file", "add", "log", "put", "note", "save", "about", "with", "turn", "make", "of",
    "in", "from", "on", "answer", "book",
];

/// Spanish words with their "it" inside.
const LO: &[&str] = &[
    "ello",
    "añádelo",
    "añadelo",
    "apúntalo",
    "apuntalo",
    "apúntamelo",
    "apuntamelo",
    "anótalo",
    "anotalo",
    "créalo",
    "crealo",
    "guárdalo",
    "guardalo",
    "recuérdamelo",
    "recuerdamelo",
    "ponlo",
    "mételo",
    "metelo",
    "explícamelo",
    "resúmelo",
];

/// Words beside a "here" that is the selected text: "qué pone aquí", "what it says here".
const HERE: &[&str] = &["say", "says", "written", "pone", "dice", "escrito"];

/// The marks that end or pause a sentence.
const PAUSES: &[char] = &[',', '.', ';', ':', '?', '!', '…', '—'];

/// A word as said, lower case, and the pause right after it, if any.
struct Word {
    text: String,
    pause: Option<char>,
}

/// Lower case with the accents kept: "está" (is) is not "esta" (this).
fn words(said: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut open = false;
    for c in said.chars() {
        if c.is_alphanumeric() || (open && matches!(c, '\'' | '’')) {
            if !open {
                words.push(Word {
                    text: String::new(),
                    pause: None,
                });
                open = true;
            }
            if let Some(word) = words.last_mut() {
                word.text.extend(c.to_lowercase());
            }
        } else {
            open = false;
            if PAUSES.contains(&c)
                && let Some(word) = words.last_mut()
            {
                word.pause.get_or_insert(c);
            }
        }
    }
    words
}

/// Whether `said`, a command or a question with the name stripped, refers to the selected text.
pub fn refers(said: &str) -> Refers {
    let words = words(said);
    let asks = said.contains('?');
    let mut found = Refers::No;
    for at in 0..words.len() {
        match (Said {
            words: &words,
            asks,
            at,
        })
        .refers()
        {
            Refers::Yes => return Refers::Yes,
            Refers::Unsure => found = Refers::Unsure,
            Refers::No => {}
        }
    }
    found
}

/// The word at `at`, among the others.
struct Said<'a> {
    words: &'a [Word],
    asks: bool,
    at: usize,
}

impl Said<'_> {
    /// The `n`th word after this one, with no pause between.
    fn next(&self, n: usize) -> Option<&str> {
        let between = self.words.get(self.at..self.at + n)?;
        let word = self.words.get(self.at + n)?;
        between
            .iter()
            .all(|w| w.pause.is_none())
            .then_some(word.text.as_str())
    }

    /// The `n`th word before this one, with no pause between.
    fn before(&self, n: usize) -> Option<&str> {
        let from = self.at.checked_sub(n)?;
        let between = &self.words[from..self.at];
        between
            .iter()
            .all(|w| w.pause.is_none())
            .then_some(self.words[from].text.as_str())
    }

    /// Whether the word `n` before this one opens a clause of its own. A question's first word
    /// does not: "is this a scam?", "¿esto es un timo?".
    fn opens_clause(&self, n: usize) -> bool {
        self.before(n + 1).is_none_or(|w| OPENERS.contains(&w)) && !(self.at == n && self.asks)
    }

    /// Whether a clause ended or began anywhere before this word, so the command may have named
    /// something else it speaks of. The first word does not count, nor a pause after "please".
    fn later_clause(&self) -> bool {
        !self.asks
            && self.words[..self.at].iter().skip(1).any(|w| {
                let word = w.text.as_str();
                OPENERS.contains(&word)
                    || CLAUSES.contains(&word)
                    || (w.pause.is_some() && !POLITE.contains(&word))
            })
    }

    /// Whether the user goes on after a pause, as in "add this, buy milk": "this" is what comes.
    fn announces(&self) -> bool {
        let rest = &self.words[self.at..];
        if rest.iter().any(|w| w.pause == Some(':')) {
            return true;
        }
        let after = rest.iter().position(|w| w.pause.is_some());
        let goes_on = after
            .and_then(|i| rest.get(i + 1))
            .is_some_and(|w| !POLITE.contains(&w.text.as_str()));
        let aimed = self.before(1).is_some_and(|w| AIMED.contains(&w));
        goes_on && !aimed && !self.asks
    }

    fn refers(&self) -> Refers {
        let word = self.words[self.at].text.as_str();
        let has = |list: &[&str], word: Option<&str>| word.is_some_and(|w| list.contains(&w));
        let (before, next) = (self.before(1), self.next(1));
        // The noun of a "this": the next word, or the one after a number or an adjective.
        let noun = if has(BETWEEN, next) {
            self.next(2)
        } else {
            next
        };
        let is_text = has(TEXT, noun);
        let is_near = has(NEAR_TEXT, noun);
        let sure = |yes: bool| if yes { Refers::Yes } else { Refers::Unsure };
        match word {
            "this" | "these" | "este" | "esta" | "estos" | "estas"
                if has(TIME, noun) || noun.is_some_and(super::dates::is_weekday) =>
            {
                Refers::No
            }
            // "Remind me to call Ana, this is urgent"; "apunta esto, comprar leche".
            "this" | "these" | "este" | "esta" | "estos" | "estas" | "esto"
                if self.opens_clause(0) || self.later_clause() || self.announces() =>
            {
                Refers::Unsure
            }
            "this" | "these" | "este" | "esta" | "estos" | "estas" if is_text || is_near => {
                Refers::Yes
            }
            // Unaccented speech writes "está" as "esta": alone it is a sign of doubt only.
            "este" | "esta" | "estos" | "estas" => Refers::Unsure,
            // "Mark this as urgent" speaks of the ticket.
            "this" | "these" | "esto"
                if has(&["mark", "make", "set", "marca", "pon"], before)
                    && has(&["as", "a", "como"], next) =>
            {
                Refers::Unsure
            }
            // "Remind me what this means" asks about it.
            "this" | "these"
                if !self.asks && has(VERBS, next) && !has(&["what", "does"], before) =>
            {
                Refers::Unsure
            }
            "esto" if self.asks => Refers::Yes,
            "this" | "these" | "esto" => sure(next.is_none() || has(AFTER_ALONE, next)),
            "ese" | "esa" | "esos" | "esas" if is_text => Refers::Yes,
            "that" | "those" if is_text => {
                sure(has(LINKS, before) || has(&["does", "is", "are", "do"], before))
            }
            "that" | "those" | "ese" | "esa" | "esos" | "esas" if is_near => Refers::Unsure,
            // "Remind me that the rent is due", "that meeting".
            "that" | "those" if has(&["the", "a", "an", "when", "if"], next) => Refers::No,
            "that" | "those" if next.is_none() || has(AFTER_ALONE, next) => Refers::Unsure,
            "it" | "them" if has(&["mean", "say"], next) || has(OBJECT_OF, before) => {
                Refers::Unsure
            }
            "here" | "aquí" if has(HERE, next) || has(HERE, before) => Refers::Yes,
            "eso" | "significa" | "here" | "above" | "aquí" | "ahí" | "arriba" => Refers::Unsure,
            "the" | "el" | "la" | "los" | "las" if has(TEXT, next) => Refers::Unsure,
            // "What I selected", "what I've selected", "what is selected".
            "selected" | "highlighted"
                if has(&["what's", "what’s"], before)
                    || (has(&["i", "i've", "i’ve", "is"], before)
                        && self.before(2) == Some("what"))
                    || (before == Some("have")
                        && self.before(2) == Some("i")
                        && self.before(3) == Some("what")) =>
            {
                Refers::Yes
            }
            "selected" | "highlighted" => match before {
                Some("i've" | "i’ve") => sure(!self.later_clause()),
                Some("have") if self.before(2) == Some("i") => sure(!self.later_clause()),
                Some("i") if has(&["that", "text"], self.before(2)) => sure(!self.later_clause()),
                // "The selected text is lost on paste" is a bug, not the text.
                Some("the") => sure(
                    (next.is_none() || is_text || is_near)
                        && !self.opens_clause(1)
                        && !self.later_clause(),
                ),
                _ => Refers::No,
            },
            "seleccionado" | "seleccionada" | "seleccionados" | "seleccionadas" | "marcado"
            | "resaltado" | "subrayado" => match before {
                // "Lo que he seleccionado", but "ya he marcado la cita".
                Some("he" | "tengo") => sure(
                    self.before(2) == Some("que")
                        && self.before(3).is_some_and(|w| {
                            w == "lo" || TEXT.contains(&w) || NEAR_TEXT.contains(&w)
                        }),
                ),
                Some("está") if self.before(2) == Some("que") && self.before(3) == Some("lo") => {
                    Refers::Yes
                }
                Some("lo") => sure(!self.opens_clause(1) && !self.later_clause()),
                Some(w) if TEXT.contains(&w) || NEAR_TEXT.contains(&w) => {
                    sure(!self.opens_clause(2) && !self.later_clause())
                }
                _ => Refers::No,
            },
            "seleccioné" => Refers::Yes,
            "selection" | "selección" if !self.opens_clause(1) => match before {
                Some("my" | "mi") => sure(!self.later_clause()),
                Some("the") if next.is_none() => sure(!self.later_clause()),
                _ => Refers::No,
            },
            _ if LO.contains(&word) => Refers::Unsure,
            _ => Refers::No,
        }
    }
}
