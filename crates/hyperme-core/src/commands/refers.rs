//! Whether the words of a command or a question refer to the selected text (#1567; spec 27 R-17,
//! R-30; spec 271 R-14). Only then does the selection leave the Mac. A plain word rule, English
//! and Spanish, a few microseconds long. In doubt the text stays: [`Refers::Unsure`] sends
//! nothing, and the command's card says so.

/// What the words say about the selected text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refers {
    /// They mean it: "this", "esto", "this paragraph", "lo seleccionado".
    Yes,
    /// They may mean it ("that", "this meeting", "here"): it is not sent.
    Unsure,
    /// They do not: "what's on today", "this week".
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
    "page",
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
    "list",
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
    "point",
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
    "página",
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
    "lista",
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
    "punto",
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

/// Nouns of time, and things that are not text, after "this" or "este": "this week", "esta
/// reunión". Never the selected text.
const OTHER: &[&str] = &[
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
    "meeting",
    "call",
    "app",
    "project",
    "sprint",
    "event",
    "task",
    "mac",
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
    "reunión",
    "llamada",
    "aplicación",
    "proyecto",
    "evento",
    "tarea",
    "ordenador",
];

/// Words that follow a "this" that stands alone: "what does this mean", "a ticket for this in
/// GitHub", "is this right". Any other word may be its noun ("this meeting").
const AFTER_ALONE: &[&str] = &[
    "mean", "means", "say", "says", "is", "are", "was", "a", "an", "the", "sound", "sounds",
    "look", "looks", "seem", "seems", "come", "comes", "make", "makes", "work", "works", "happen",
    "happens", "refer", "in", "into", "to", "for", "on", "with", "from", "by", "as", "at", "about",
    "and", "or", "please", "today", "tomorrow", "tonight", "later", "now", "next", "before",
    "after", "until", "when", "if", "saying", "again", "right", "true", "correct", "wrong", "ok",
    "because", "so",
];

/// A word as said, lower case, and the mark right after it, if any.
struct Word {
    text: String,
    mark: Option<char>,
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
                    mark: None,
                });
                open = true;
            }
            if let Some(word) = words.last_mut() {
                word.text.extend(c.to_lowercase());
            }
        } else {
            open = false;
            if !c.is_whitespace()
                && let Some(word) = words.last_mut()
                && word.mark.is_none()
            {
                word.mark = Some(c);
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
        match one(&words, at, asks) {
            Refers::Yes => return Refers::Yes,
            Refers::Unsure => found = Refers::Unsure,
            Refers::No => {}
        }
    }
    found
}

/// What the word at `at` says about the selected text.
fn one(words: &[Word], at: usize, asks: bool) -> Refers {
    let word = words[at].text.as_str();
    let has = |list: &[&str], word: &str| list.contains(&word);
    let next = |n: usize| {
        // Nothing past a mark belongs to the word before it.
        (at..at + n)
            .all(|i| words.get(i).is_some_and(|w| w.mark.is_none()))
            .then(|| words.get(at + n))
            .flatten()
            .map(|w| w.text.as_str())
    };
    // The noun of a "this": the next word, or the one after a number or an adjective.
    let noun = match next(1) {
        Some(w) if has(BETWEEN, w) => next(2),
        w => w,
    };
    let is_text = noun.is_some_and(|w| has(TEXT, w));
    let is_near = noun.is_some_and(|w| has(NEAR_TEXT, w));
    let is_other = noun.is_some_and(|w| has(OTHER, w) || super::dates::is_weekday(w));
    // "Add this for Monday: buy milk": "this" is what comes next.
    let announces = words[at..].iter().any(|w| w.mark == Some(':'));
    // "This is urgent, call Ana", but not "is this a scam?" or "¿esto es un timo?".
    let opens = at == 0 && !asks;
    let beside = |list: &[&str]| {
        next(1).is_some_and(|w| has(list, w))
            || at
                .checked_sub(1)
                .is_some_and(|i| words[i].mark.is_none() && has(list, &words[i].text))
    };
    match word {
        "this" | "these" | "este" | "esta" | "estos" | "estas" if is_text || is_near => Refers::Yes,
        "this" | "these" | "este" | "esta" | "estos" | "estas" if is_other => Refers::No,
        // Unaccented speech writes "está" as "esta": alone or before any other word it is no
        // sign of the selection, only of doubt.
        "este" | "esta" | "estos" | "estas" => Refers::Unsure,
        "this" | "these" => match next(1) {
            _ if announces => Refers::Unsure,
            Some(_) if opens => Refers::Unsure,
            None => Refers::Yes,
            Some(w) if has(AFTER_ALONE, w) => Refers::Yes,
            Some(_) => Refers::Unsure,
        },
        "esto" if announces || (opens && next(1) == Some("es")) => Refers::Unsure,
        "esto" => Refers::Yes,
        "that" | "those" | "ese" | "esa" | "esos" | "esas" if is_text => Refers::Yes,
        "that" | "those" => match next(1) {
            None => Refers::Unsure,
            _ if is_near => Refers::Unsure,
            Some("the" | "a" | "an" | "when" | "if") => Refers::No,
            Some(w) if has(AFTER_ALONE, w) => Refers::Unsure,
            // "Remind me that I have to call", "that meeting".
            Some(_) => Refers::No,
        },
        "eso" => Refers::Unsure,
        "ese" | "esa" | "esos" | "esas" if is_near => Refers::Unsure,
        // "What does it mean?", "¿qué significa?", "¿qué pone aquí?"
        "it" if matches!(next(1), Some("mean" | "say")) => Refers::Unsure,
        "here" | "aquí" if beside(&["say", "says", "written", "pone", "dice", "escrito"]) => {
            Refers::Yes
        }
        "significa" | "here" | "above" | "aquí" | "ahí" | "arriba" => Refers::Unsure,
        "selected" | "highlighted" => {
            let before = at.checked_sub(1).map(|i| words[i].text.as_str());
            match before {
                Some("i" | "i've" | "i’ve" | "have" | "is" | "what's" | "what’s") => {
                    Refers::Yes
                }
                Some("the") if next(1).is_none() || is_text || is_near => Refers::Yes,
                _ => Refers::No,
            }
        }
        "seleccionado" | "seleccionada" | "seleccionados" | "seleccionadas" => {
            let before = at.checked_sub(1).map(|i| words[i].text.as_str());
            match before {
                Some("lo" | "he" | "tengo" | "está") => Refers::Yes,
                Some(w) if has(TEXT, w) || has(NEAR_TEXT, w) => Refers::Yes,
                _ => Refers::No,
            }
        }
        "seleccioné" => Refers::Yes,
        // "The selection"; "la selección" is also the national team.
        "selection" | "selección" => {
            let before = at.checked_sub(1).map(|i| words[i].text.as_str());
            match before {
                Some("the" | "my") if next(1).is_none() => Refers::Yes,
                Some("mi") => Refers::Yes,
                Some("la") if next(1).is_none() => Refers::Unsure,
                _ => Refers::No,
            }
        }
        _ => Refers::No,
    }
}
