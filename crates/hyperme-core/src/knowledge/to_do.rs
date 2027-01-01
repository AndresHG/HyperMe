//! "Hyper, remember …": a to-do or a fact (specs/12-knowledge-base/remember-or-todo.md, R-132 to
//! R-137). The whole rule is [`is_to_do`], and its examples are one table in
//! `tests/kb_to_do.rs`. The owner said yes to it for now, 28 December 2026, and will look at it
//! again once he has used it: another rule is a change there and in that table.

use serde_json::{Map, Value, json};
use time::{Date, PrimitiveDateTime, Time};

use super::link::is_user;
use super::remember::{NAME, Told};
use crate::commands::dates::{Reading, resolve_as};
use crate::commands::day::folded_words as words;

/// What a sentence for HyperMe to remember starts with, and whether it is Spanish.
const OPENERS: [(&str, bool); 6] = [
    ("remember", false),
    ("don't forget", false),
    ("recuerda", true),
    ("acuérdate", true),
    ("no olvides", true),
    ("no te olvides", true),
];

/// The most words of a day said before what to do: "recuerda el viernes por la mañana llamar a Ana".
const DAY: usize = 6;

/// Said after a verb and written with it: "comprarle", "decírselo".
const WITH_VERB: [&str; 11] = [
    "me", "te", "se", "nos", "os", "lo", "la", "los", "las", "le", "les",
];

/// What the user or "we" owe, by the words it starts with. A model may read these as something else than
/// a commitment, or as one of whoever else is named.
const OWED: [&str; 32] = [
    "i have to",
    "we have to",
    "i need to",
    "we need to",
    "i ve got to",
    "we ve got to",
    "i must",
    "we must",
    "i owe",
    "we owe",
    "tengo que",
    "tenemos que",
    "hay que",
    "debo",
    "debemos",
    "le debo",
    "les debo",
    "te debo",
    "le debemos",
    "les debemos",
    "te debemos",
    "me toca",
    "nos toca",
    "i ll",
    "we ll",
    "i will",
    "we will",
    "i promised",
    "we promised",
    "he prometido",
    "hemos prometido",
    "prometi",
];

/// Guesses that start as [`OWED`] does: "I must have left the badge", "debo haberme equivocado". How the
/// words start, so "debo decirle" and "I must verify" are none.
const GUESSED: [&str; 8] = [
    "i must have",
    "we must have",
    "i must ve ",
    "we must ve ",
    "debo haber",
    "debemos haber",
    "debo de ",
    "debemos de ",
];

/// What the user or "we" did starts with one of these: "hoy he hablado con Ana", "today I had to wait".
const PAST: [&str; 7] = ["he", "hemos", "tuve", "tuvimos", "had", "was", "were"];

/// Said first, they make the day ahead no plan of the user's: what was agreed is a fact ("we agreed to
/// start on Monday"), and so is what somebody else will do ("I think Ana is back on Friday").
const NO_PLAN: [&str; 11] = [
    "agreed",
    "settled",
    "signed",
    "think",
    "believe",
    "acordamos",
    "acordado",
    "pactamos",
    "pactado",
    "creo",
    "supongo",
];

/// They end as "tengo" and "abro" do, and are no verb of the user's.
const NO_VERB: [&str; 11] = [
    "no", "lo", "como", "cuando", "todo", "eso", "esto", "solo", "luego", "pero", "dijo",
];

/// Said before a day that is a deadline: "antes del viernes tengo que mandarlo".
const BEFORE: [&str; 6] = ["antes", "de", "del", "para", "before", "by"];

pub(super) fn openers() -> Vec<String> {
    OPENERS.map(|(words, _)| words.to_owned()).to_vec()
}

/// Whether `said`, a command with the name stripped, is surely a to-do. Something to do is one by
/// its form alone, before any model is asked: `told` is `None` then, and `false` leaves it to the
/// model. `told` is a model's reading of it as a fact: what the user or "we" owe is a to-do too, by its
/// words or by that reading, and so is what they have on a day from `today` on, again by either. All the
/// rest is a fact.
pub fn is_to_do(said: &str, today: Date, told: Option<&Told>) -> bool {
    let Some((rest, spanish)) = after_opener(said) else {
        return false;
    };
    if says_what_to_do(rest, spanish, today) {
        return true;
    }
    let own = own_words(said).unwrap_or(rest);
    told.is_some_and(|told| {
        let user = told.about.as_ref().map(|name| is_user(&name.said));
        // A month alone ("2026-12") is ahead while it lasts.
        let ahead = told.fact.due.as_ref().map(|due| {
            let today = today.to_string();
            due.as_str() >= today.get(..due.len()).unwrap_or(&today)
        });
        // "Hay que mandar las actas": owed, and nobody is named.
        owes(own, today)
            || (told.fact.is_owed() && user != Some(false) && ahead != Some(false))
            || ((user == Some(true) || is_ours(own, today))
                && ahead.unwrap_or_else(|| starts_ahead(told, own, today)))
    })
}

/// Whether the day a fact is true from is ahead. A fact with no day has today's, so today counts only
/// when it was said, and not of something plainly past. What is left may be past ("today I signed"):
/// a to-do too many costs less than one lost.
fn starts_ahead(told: &Told, own: &str, today: Date) -> bool {
    let day = today.to_string();
    let from = told.fact.dates.as_deref().unwrap_or_default();
    let says_today = || words(own).iter().any(|w| w == "hoy" || w == "today");
    from > day.as_str() || (from == day && says_today() && !is_past(own, today))
}

/// "Hoy le he dicho que sí", "I had to wait today": by the first word that is no pronoun.
fn is_past(own: &str, today: Date) -> bool {
    after_a_day(own, today).any(|rest| {
        let said = words(&rest.join(" "));
        let pronoun = |w: &&String| {
            WITH_VERB.contains(&w.as_str()) || matches!(w.as_str(), "yo" | "i" | "we")
        };
        let mut verbs = said.iter().skip_while(pronoun).map(String::as_str);
        // "He quedado con Ana", "he de llamar": still to come.
        verbs.next().is_some_and(|verb| PAST.contains(&verb))
            && !matches!(verbs.next(), Some("quedado" | "comprometido" | "de"))
    })
}

/// "Our quote is due on Monday", "el jueves nos reunimos con Acme": the user's or "ours" by its first
/// words, whoever a model says it is about, and not one of [`NO_PLAN`]. "My" says nothing: "my sister
/// arrives on Monday" is what somebody else will do.
fn is_ours(own: &str, today: Date) -> bool {
    after_a_day(own, today).any(|rest| {
        let said = words(&rest.join(" "));
        let first = said.first().map_or("", String::as_str);
        if said.iter().take(3).any(|w| NO_PLAN.contains(&w.as_str())) {
            return false;
        }
        if matches!(
            first,
            "i" | "we"
                | "our"
                | "yo"
                | "nosotros"
                | "nosotras"
                | "nuestro"
                | "nuestra"
                | "nuestros"
                | "nuestras"
        ) {
            return true;
        }
        let pronoun = WITH_VERB.contains(&first);
        // As it was said: "pidió" is somebody else's, "pido" the user's.
        let Some(verb) = rest.get(usize::from(pronoun)) else {
            return false;
        };
        if verb.starts_with(char::is_uppercase) {
            return false;
        }
        // "Entregamos", "nos reunimos"; "abro", "me reúno", and not "la foto".
        let one = !pronoun || matches!(first, "me" | "te" | "le" | "les" | "lo");
        verb.ends_with("mos")
            || (one && verb.ends_with('o') && !NO_VERB.contains(verb))
            || matches!(*verb, "voy" | "doy" | "estoy")
            || matches!(&rest[..], ["he", "quedado" | "de", ..])
    })
}

/// "I have to renew the insurance", "mañana me toca abrir".
fn owes(own: &str, today: Date) -> bool {
    after_a_day(own, today).any(|rest| {
        let said = words(&rest.join(" ")).join(" ") + " ";
        OWED.iter().any(|w| said.starts_with(&format!("{w} ")))
            && !GUESSED.iter().any(|w| said.starts_with(w))
    })
}

/// "to send the invoice", "llamar a Ana", "mañana reservar la sala".
fn says_what_to_do(rest: &str, spanish: bool, today: Date) -> bool {
    after_a_day(rest, today).any(|rest| match (spanish, &rest[..]) {
        // "Acuérdate de llamar".
        (true, ["de", verb, ..] | [verb, ..]) => is_infinitive(verb),
        (false, [to, _, ..]) => to.eq_ignore_ascii_case("to"),
        _ => false,
    })
}

/// The words of `text`, and those left after each day or deadline it may start with.
fn after_a_day(text: &str, today: Date) -> impl Iterator<Item = Vec<&str>> {
    let now = PrimitiveDateTime::new(today, Time::MIDNIGHT);
    let all: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    (0..all.len().min(DAY + 1)).filter_map(move |n| {
        let day = all[..n].iter().copied();
        let day: Vec<&str> = day
            .skip_while(|w| BEFORE.contains(&w.to_lowercase().as_str()))
            .collect();
        let day = day.join(" ");
        (n == 0 || resolve_as(&day, now, Reading::Reminder).is_some()).then(|| all[n..].to_vec())
    })
}

/// By its ending. A name is no verb ("Omar"), nor is "ayer".
fn is_infinitive(word: &str) -> bool {
    if word.starts_with(char::is_uppercase) {
        return false;
    }
    let ends = |w: &str| ["ar", "er", "ir"].iter().any(|end| w.ends_with(end));
    let folded = words(word).concat();
    let mut verb = folded.as_str();
    for _ in 0..3 {
        if ends(verb) {
            return folded != "ayer";
        }
        let shorter = WITH_VERB.iter().find_map(|w| verb.strip_suffix(w));
        let Some(shorter) = shorter.filter(|w| w.len() > 1) else {
            return false;
        };
        verb = shorter;
    }
    false
}

/// Whether `said` asks HyperMe to remember something. "Remind me" and "recuérdame" do not (R-137).
pub fn asks_to_remember(said: &str) -> bool {
    after_opener(said).is_some()
}

/// The user's own words for it: what comes after "remember that".
pub fn own_words(said: &str) -> Option<&str> {
    let (rest, spanish) = after_opener(said)?;
    let de = strip(rest, "de").filter(|_| spanish).unwrap_or(rest);
    let that = strip(de, if spanish { "que" } else { "that" });
    let own = that
        .unwrap_or(de)
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    (!own.is_empty()).then_some(own)
}

/// What stands after the words `said` starts with, and whether they are Spanish.
fn after_opener(said: &str) -> Option<(&str, bool)> {
    OPENERS
        .iter()
        .find_map(|(opener, spanish)| Some((strip(said, opener)?, *spanish)))
}

/// `text` without `start`, whole words, whatever their case, accents and punctuation.
fn strip<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let mut rest = text;
    for wanted in words(start) {
        let from = rest.find(char::is_alphanumeric)?;
        let word = &rest[from..];
        let end = word
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(word.len());
        if words(&word[..end]) != [wanted] {
            return None;
        }
        rest = &word[end..];
    }
    // "That's Ana's" does not start with "that".
    if rest.starts_with(['\'', '’']) {
        return None;
    }
    Some(rest.trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '"' | '“' | '«')))
}

/// The arguments of `add_tasks` for a sentence that `tool` answered with `arguments`, when they are
/// not the ones it has: a fact that is a to-do (R-134), and one to-do with all the words for a
/// sentence that holds more than what to do.
pub fn instead(said: &str, today: Date, tool: &str, arguments: &Value) -> Option<Value> {
    if tool == NAME {
        let now = PrimitiveDateTime::new(today, Time::MIDNIGHT);
        let told = Told::read(arguments, said, now)?;
        if !is_to_do(said, today, Some(&told)) {
            return None;
        }
        let mut arguments = arguments.clone();
        if told.fact.due.is_none() && starts_ahead(&told, own_words(said).unwrap_or(said), today) {
            arguments["due"] = arguments["date"].take();
            arguments["due_iso"] = arguments["date_iso"].take();
        }
        return one_to_do(said, &arguments);
    }
    if tool != "add_tasks" || is_to_do(said, today, None) {
        return None;
    }
    many_words(said)?;
    one_to_do(said, arguments)
}

/// [`own_words`], unless they only point at the selected text ("remember this"): then only the model
/// has the words.
fn many_words(said: &str) -> Option<&str> {
    own_words(said).filter(|own| own.split_whitespace().nth(1).is_some())
}

/// One to-do with all the user's words and the times in `arguments`, those of either tool.
pub fn one_to_do(said: &str, arguments: &Value) -> Option<Value> {
    let first = &arguments["tasks"][0]["title"];
    let title = many_words(said)
        .or(arguments["sentence"].as_str())
        .or(first.as_str())?;
    let mut task = Map::from_iter([("title".to_owned(), json!(title))]);
    // A time goes in once, its words and its reading together.
    let mut put = |key: &str, words: &Value, iso: &Value| {
        if words.is_string() && !task.contains_key(key) {
            task.insert(key.to_owned(), words.clone());
            if iso.is_string() {
                task.insert(format!("{key}_iso"), iso.clone());
            }
        }
    };
    for item in arguments["tasks"].as_array().into_iter().flatten() {
        for key in ["day", "due", "remind"] {
            put(key, &item[key], &item[format!("{key}_iso")]);
        }
    }
    // A month alone is no day.
    let iso = &arguments["due_iso"];
    let day = iso.as_str().filter(|day| day.len() == 10);
    put("day", &arguments["due"], &json!(day));
    Some(json!({"tasks": [task]}))
}
