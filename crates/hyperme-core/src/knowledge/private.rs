//! The words that make a fact private on their own, on the Mac and with no model (spec 12, R-26):
//! health, a person's money, beliefs and private life, in Spanish and in English. A mark too many hides a
//! fact from drafts, one too few may show it to someone.

use super::who::words;

/// Beginnings of words, as they are compared: lower case and without accents.
const BEGINS: [&str; 60] = [
    // Health
    "enferm",
    "embaraz",
    "pregnan",
    "cancer",
    "tumor",
    "depres",
    "ansiedad",
    "anxiety",
    "psicolog",
    "psiquiat",
    "psycholog",
    "psychiat",
    "therap",
    "terapia",
    "cirug",
    "surger",
    "hospitaliz",
    "diagnosticad",
    "medicac",
    "medicat",
    "alerg",
    "allerg",
    "diabet",
    "discapaci",
    "burnout",
    "quimio",
    "chemo",
    "infart",
    "miscarr",
    "illness",
    "disease",
    "rehab",
    "alcohol",
    "adicc",
    "addict",
    "suicid",
    "autis",
    "tdah",
    "adhd",
    "migran",
    "ictus",
    // A person's money
    "sueldo",
    "salari",
    "salary",
    "payslip",
    "hipotec",
    "mortgage",
    "embargad",
    "deudas",
    // Beliefs
    "religi",
    "catolic",
    "cathol",
    "musulm",
    "muslim",
    "jewish",
    "sindica",
    // Private life
    "divorci",
    "divorc",
    "homosex",
    "transexual",
];

/// Words and expressions that mean it only whole.
const WHOLE: [&str; 77] = [
    // Health
    "baja medica",
    "esta de baja",
    "sigue de baja",
    "estara de baja",
    "estuvo de baja",
    "de baja hasta",
    "sick leave",
    "off sick",
    "medical leave",
    "is sick",
    "is ill",
    "esta malo",
    "esta mala",
    "is disabled",
    "disability",
    "diagnosed with",
    "en el hospital",
    "in hospital",
    "in the hospital",
    "le operan",
    "le operaron",
    "la operan",
    "la operaron",
    "lo operan",
    "lo operaron",
    "se opera de",
    "stroke",
    "heart attack",
    "back problems",
    "problemas de espalda",
    "sida",
    "hiv",
    "vih",
    // A person's money
    "nomina",
    "nominas",
    "embargo",
    "problemas de dinero",
    "money problems",
    "in debt",
    // Beliefs
    "judio",
    "judia",
    "judios",
    "opus dei",
    "votes for",
    "votes labour",
    "votes conservative",
    "vota a",
    "trade union",
    // Private life
    "maternity leave",
    "paternity leave",
    "parental leave",
    "baja maternal",
    "baja paternal",
    "permiso de maternidad",
    "permiso de paternidad",
    "trying for a baby",
    "gay",
    "lesbian",
    "lesbiana",
    "bisexual",
    "trans",
    "broke up",
    "se ha separado",
    "se han separado",
    "separation",
    "ex husband",
    "ex wife",
    "ex marido",
    "ex mujer",
    "exmarido",
    "exmujer",
    "perdido a su madre",
    "perdido a su padre",
    "lost her mother",
    "lost his mother",
    "lost her father",
    "lost his father",
];
/// What contains one of them and means something else.
const NOT: [&str; 1] = ["sin embargo"];
/// "Cobra 60.000" is a salary; "cobra a los clientes" is not.
const EARNS: [&str; 3] = ["cobra", "earns", "earning"];

/// Whether the user wrote `#private` in a line, wherever they put it.
pub fn is_marked(text: &str) -> bool {
    text.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '#');
        w.eq_ignore_ascii_case("#private")
    })
}

/// The text without the mark a user wrote in it.
pub fn unmarked(text: &str) -> String {
    let words = text.split_whitespace().filter(|word| !is_marked(word));
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a word of the list is in the text. It sets the mark on what is told, behind the model;
/// for a line typed by hand it only suggests it, in Learned (owner, 24 December 2026, K-11). It
/// finds few of the private things people write, so nothing may promise that it protects them.
pub fn is_sensitive(text: &str) -> bool {
    let words = words(text);
    let mut spaced = format!(" {} ", words.join(" "));
    for not in NOT {
        spaced = spaced.replace(&format!(" {not} "), " ");
    }
    let number = |w: &String| w.starts_with(|c: char| c.is_ascii_digit());
    words
        .iter()
        .any(|w| BEGINS.iter().any(|b| w.starts_with(b)))
        || WHOLE.iter().any(|w| spaced.contains(&format!(" {w} ")))
        || words
            .windows(2)
            .any(|w| EARNS.contains(&w[0].as_str()) && number(&w[1]))
}
