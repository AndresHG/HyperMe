//! The words that make a fact private on their own, on the Mac and with no model (spec 12, R-26):
//! health, a person's money, beliefs and private life, in Spanish and in English. It only adds the
//! mark: a mark too many hides a fact from drafts, one too few may show it to someone.

use crate::commands::day::folded_words;

/// Beginnings of words, as they are compared: lower case and without accents.
const BEGINS: [&str; 61] = [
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
    "hospital",
    "cirug",
    "surger",
    "diagnos",
    "medicac",
    "medicat",
    "alerg",
    "allerg",
    "diabet",
    "discapaci",
    "disab",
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
    // A person's money
    "sueldo",
    "salari",
    "nomina",
    "salary",
    "payslip",
    "hipotec",
    "mortgage",
    "embarg",
    "deudas",
    // Beliefs
    "religi",
    "catolic",
    "cathol",
    "musulm",
    "muslim",
    "judi",
    "jewish",
    "sindica",
    // Private life
    "divorci",
    "divorc",
    "homosex",
    "transexual",
];

/// Words and expressions that mean it only whole.
const WHOLE: [&str; 33] = [
    "baja medica",
    "esta de baja",
    "sigue de baja",
    "estara de baja",
    "estuvo de baja",
    "de baja hasta",
    "le operan",
    "le operaron",
    "se opera",
    "sick leave",
    "medical leave",
    "maternity leave",
    "paternity leave",
    "parental leave",
    "baja maternal",
    "baja paternal",
    "is sick",
    "is ill",
    "esta malo",
    "esta mala",
    "gay",
    "lesbian",
    "lesbiana",
    "bisexual",
    "trans",
    "sida",
    "hiv",
    "vih",
    "votes for",
    "vota a",
    "trade union",
    "broke up",
    "his ex",
];

pub fn is_sensitive(text: &str) -> bool {
    let words = folded_words(text);
    let spaced = format!(" {} ", words.join(" "));
    words
        .iter()
        .any(|w| BEGINS.iter().any(|b| w.starts_with(b)))
        || WHOLE.iter().any(|w| spaced.contains(&format!(" {w} ")))
}
