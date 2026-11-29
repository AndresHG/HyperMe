//! Voice edits in the harness (specs/151-voice-edits, AC-9): a set of instructions over
//! selections, run through the app's own edit path (the cleanup provider and its fallback, the
//! `edit-v1` prompt, [`hyperme_core::edit::fit`]), with the checks a program can make: the
//! language the result is in, and whether line breaks and list markers survived. Whether each
//! edit is right is the owner's call, in the report's last column.
//!
//! A set is a folder with `edits.json`:
//!
//! ```json
//! [{"id": "en-shorten-1", "instruction": "make this shorter", "selection": "…",
//!   "language": "es", "keeps_shape": true}]
//! ```
//!
//! `language` is the language the result must be in, for a translation; without it the result
//! must keep the selection's. `keeps_shape` (default true) says the line breaks and list markers
//! must stay; set it false for "turn this into a list" and the like.

use std::path::Path;
use std::time::{Duration, Instant};

use hyperme_core::edit::{Answer, fit};
use hyperme_core::traits::TextEditor;
use serde_json::Value;

use crate::set::Lang;

/// One edit to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSample {
    pub id: String,
    pub instruction: String,
    pub selection: String,
    /// The language the result must be in, when the instruction names one.
    pub language: Option<Lang>,
    pub keeps_shape: bool,
}

/// Reads `edits.json` from a set folder.
pub fn load(dir: &Path, only: &[String]) -> Result<Vec<EditSample>, String> {
    let path = dir.join("edits.json");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    parse(&text, only).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parses the text of `edits.json`, keeping only the ids in `only` when it is not empty.
pub fn parse(text: &str, only: &[String]) -> Result<Vec<EditSample>, String> {
    let items: Vec<Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let field = |item: &Value, name: &str| {
        item[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("an edit has no {name:?}: {item}"))
    };
    let mut samples = Vec::new();
    for item in &items {
        let id = field(item, "id")?;
        if !only.is_empty() && !only.contains(&id) {
            continue;
        }
        let language = match item["language"].as_str() {
            None => None,
            Some("en") => Some(Lang::En),
            Some("es") => Some(Lang::Es),
            Some(other) => return Err(format!("{id}: language is en or es, not {other:?}")),
        };
        samples.push(EditSample {
            instruction: field(item, "instruction")?,
            selection: field(item, "selection")?,
            language,
            keeps_shape: item["keeps_shape"].as_bool().unwrap_or(true),
            id,
        });
    }
    Ok(samples)
}

/// What one edit gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    pub sample: EditSample,
    /// The fitted answer, or the error message.
    pub answer: Result<Answer, String>,
    /// From the request to the first piece of text, and to the end.
    pub first_ms: Option<u64>,
    pub total_ms: u64,
    /// The fallback provider that answered, if one did.
    pub via: Option<String>,
}

impl Edited {
    /// The result is in the language it should be: the asked one, else the selection's. `None`
    /// when either side is too short to tell, or there is no text.
    pub fn language_ok(&self) -> Option<bool> {
        let Ok(Answer::Text(text)) = &self.answer else {
            return None;
        };
        let want = self
            .sample
            .language
            .or_else(|| language(&self.sample.selection))?;
        Some(language(text)? == want)
    }

    /// Line breaks and list markers kept, when the sample says they must be. `None` when the
    /// sample changes the shape, or there is no text.
    pub fn shape_ok(&self) -> Option<bool> {
        let Ok(Answer::Text(text)) = &self.answer else {
            return None;
        };
        self.sample
            .keeps_shape
            .then(|| shape(text) == shape(&self.sample.selection))
    }
}

/// Runs each edit in turn through `editor`.
pub async fn run<E: TextEditor + hyperme_core::traits::CleanupProvider>(
    editor: &E,
    samples: &[EditSample],
    app: Option<&str>,
    mut each: impl FnMut(&Edited),
) -> Vec<Edited> {
    let mut out = Vec::new();
    for sample in samples {
        let start = Instant::now();
        let mut first: Option<Duration> = None;
        let mut text = String::new();
        let result = editor
            .edit(&sample.instruction, &sample.selection, app, &mut |piece| {
                if first.is_none() && !piece.is_empty() {
                    first = Some(start.elapsed());
                }
                text.push_str(piece);
            })
            .await;
        let total = start.elapsed();
        let edited = Edited {
            answer: result
                .map(|()| fit(&text, &sample.selection))
                .map_err(|e| e.message),
            first_ms: first.map(|d| d.as_millis() as u64),
            total_ms: total.as_millis() as u64,
            via: editor.fallback_used().map(|v| v.name),
            sample: sample.clone(),
        };
        each(&edited);
        out.push(edited);
    }
    out
}

/// Line breaks and the list marker of each line: what R-14 keeps.
fn shape(text: &str) -> Vec<&'static str> {
    text.trim()
        .lines()
        .map(|line| {
            let line = line.trim_start();
            if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("• ") {
                "bullet"
            } else if line
                .split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            {
                "number"
            } else {
                "line"
            }
        })
        .collect()
}

/// Common words that tell Spanish from English. Only these two languages are in scope
/// (CLAUDE.md, "Dictation is in Spanish and English"), so a word list is enough for a check in
/// the harness; it never runs in the app.
const ES: &[&str] = &[
    "el", "la", "los", "las", "de", "del", "que", "y", "en", "un", "una", "es", "por", "para",
    "con", "no", "se", "lo", "su", "al", "como", "más", "pero", "muy", "está", "hay", "mañana",
    "nos", "te", "me", "este", "esta", "eso", "también", "porque", "hoy",
];
const EN: &[&str] = &[
    "the", "and", "of", "to", "a", "in", "is", "it", "that", "for", "on", "with", "as", "was",
    "be", "this", "are", "not", "you", "we", "at", "but", "have", "will", "can", "our", "your",
    "please", "today", "tomorrow", "there", "they", "from", "by",
];

/// The language of a text, `None` when it has too few telling words.
pub fn language(text: &str) -> Option<Lang> {
    let (mut es, mut en) = (0, 0);
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let word = word.to_lowercase();
        es += usize::from(ES.contains(&word.as_str()));
        en += usize::from(EN.contains(&word.as_str()));
    }
    match (es, en) {
        (es, en) if es + en < 2 => None,
        (es, en) if es > en => Some(Lang::Es),
        (es, en) if en > es => Some(Lang::En),
        _ => None,
    }
}

/// The report: a summary, then each edit with the owner's verdict left blank.
pub fn markdown(results: &[Edited], heading: &str) -> String {
    let n = results.len();
    let texts = results
        .iter()
        .filter(|r| matches!(r.answer, Ok(Answer::Text(_))))
        .count();
    let not_edits = results
        .iter()
        .filter(|r| matches!(r.answer, Ok(Answer::NotAnEdit)))
        .count();
    let errors = results.iter().filter(|r| r.answer.is_err()).count();
    let rate = |f: fn(&Edited) -> Option<bool>| {
        let judged: Vec<bool> = results.iter().filter_map(f).collect();
        let ok = judged.iter().filter(|&&b| b).count();
        format!("{ok} of {}", judged.len())
    };
    let mut totals: Vec<u64> = results.iter().map(|r| r.total_ms).collect();
    totals.sort_unstable();
    let mut firsts: Vec<u64> = results.iter().filter_map(|r| r.first_ms).collect();
    firsts.sort_unstable();
    let pct = |v: &[u64], p: usize| {
        if v.is_empty() {
            "-".to_owned()
        } else {
            v[((v.len() - 1) * p).div_ceil(100)].to_string()
        }
    };
    let mut out = format!(
        "{heading}\n\n| Edits | Text | Not an edit | Errors | Language kept or asked | Shape kept | \
         First token p50 / p90 ms | Total p50 / p90 ms |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n\
         | {n} | {texts} | {not_edits} | {errors} | {} | {} | {} / {} | {} / {} |\n\n\
         | Id | Instruction | Language | Shape | Total ms | Right? (owner) |\n\
         | --- | --- | --- | --- | --- | --- |\n",
        rate(Edited::language_ok),
        rate(Edited::shape_ok),
        pct(&firsts, 50),
        pct(&firsts, 90),
        pct(&totals, 50),
        pct(&totals, 90),
    );
    let mark = |b: Option<bool>| match b {
        Some(true) => "ok",
        Some(false) => "**no**",
        None => "-",
    };
    for r in results {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |  |\n",
            r.sample.id,
            r.sample.instruction.replace('|', "\\|"),
            mark(r.language_ok()),
            mark(r.shape_ok()),
            r.total_ms,
        ));
    }
    out
}

/// Each edit's selection and result in full, for the owner to judge. Private when the set is.
pub fn texts(results: &[Edited]) -> String {
    let mut out = String::new();
    for r in results {
        let result = match &r.answer {
            Ok(Answer::Text(t)) => t.clone(),
            Ok(Answer::NotAnEdit) => "(not an edit)".to_owned(),
            Ok(Answer::Empty) => "(empty)".to_owned(),
            Err(e) => format!("(error: {e})"),
        };
        out.push_str(&format!(
            "## {}\n\n**Instruction:** {}\n\n**Selection:**\n\n```text\n{}\n```\n\n**Result:**\n\n```text\n{}\n```\n\n",
            r.sample.id, r.sample.instruction, r.sample.selection, result
        ));
    }
    out
}
