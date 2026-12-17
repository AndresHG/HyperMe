//! Speech-only scores (`--speech-json`, then `--score-speech`): how well a speech provider hears,
//! before any cleanup. Theme A, thread 2 (17 December 2026).
//!
//! Each run writes one JSON line per sample: the raw transcript, the languages the provider
//! reported, and the times. The lines hold speech, so they stay in the samples folder. Scoring
//! reads them with the folder's `gold.json` and `names.txt` (the dictionary format) and prints
//! numbers only:
//!
//! - **WER:** word error rate after lower-casing, dropping punctuation and fillers on both sides,
//!   so it measures recognition only.
//! - **Edits/100:** character edits to the gold text per 100 of its characters, case and
//!   punctuation included (as the quality harness's "speech edits per 100").
//! - **Names right:** each occurrence of a dictionary term in the gold text that the transcript
//!   has too (whole words, case-insensitive). **Wrong names:** occurrences in the transcript
//!   beyond those in the gold text.
//! - **Hyper kept:** gold texts with "Hyper" in their first three words whose transcript also has
//!   it there (the router's cue).
//! - **Wrong language:** the provider reported languages and none is the one spoken; and,
//!   apart, the transcript's text reads as the other language.
//! - **Time:** key release to final transcript, median and 90th percentile.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::lang::{Lang, detect};
use crate::pipeline::SampleResult;
use crate::quality::{edit_distance, normalise};
use crate::stats::{median, percentile};
use crate::vocab;

/// Appends one line per result to `path`.
pub fn write_lines(path: &Path, results: &[SampleResult]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    for r in results {
        let mut line = json!({
            "sample": r.sample, "pipeline": r.pipeline.label(), "run": r.run,
            "audio_ms": r.audio_ms,
        });
        match &r.outcome {
            Ok(m) => {
                line["raw"] = json!(m.raw);
                line["languages"] = json!(m.provider_languages);
                line["stt_ms"] = json!(m.stt_ms);
                line["open_ms"] = json!(m.open_ms);
            }
            Err(err) => line["error"] = json!(err),
        }
        writeln!(file, "{line}")?;
    }
    Ok(())
}

/// Lower case, punctuation dropped, fillers dropped.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| crate::quality::fillers(w) == 0)
        .collect()
}

fn word_distance(a: &[String], b: &[String]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, wa) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, wb) in b.iter().enumerate() {
            let sub = previous[j] + usize::from(wa != wb);
            current[j + 1] = sub.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Occurrences of `term` (one or more words) in `text`, whole words, case-insensitive.
fn count_term(text: &str, term: &str) -> usize {
    let text: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let term: Vec<String> = term
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if term.is_empty() {
        return 0;
    }
    text.windows(term.len())
        .filter(|w| *w == term.as_slice())
        .count()
}

/// "Hyper" (or "HyperMe") in the first three words.
fn opens_with_hyper(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(3)
        .any(|w| w.eq_ignore_ascii_case("hyper") || w.eq_ignore_ascii_case("hyperme"))
}

#[derive(Default)]
struct Tally {
    samples: usize,
    failed: usize,
    word_errors: usize,
    gold_words: usize,
    edits: usize,
    gold_chars: usize,
    names_expected: usize,
    names_right: usize,
    names_wrong: usize,
    hyper_expected: usize,
    hyper_kept: usize,
    reported: usize,
    wrong_reported: usize,
    wrong_text: usize,
    stt_ms: Vec<u64>,
}

impl Tally {
    fn row(&self, label: &str) -> String {
        let pct = |a: usize, b: usize| {
            if b == 0 {
                "–".to_owned()
            } else {
                format!("{:.1}%", 100.0 * a as f64 / b as f64)
            }
        };
        let per100 = if self.gold_chars == 0 {
            "–".to_owned()
        } else {
            format!("{:.1}", 100.0 * self.edits as f64 / self.gold_chars as f64)
        };
        let ms = |p: Option<u64>| p.map_or("–".to_owned(), |v| v.to_string());
        format!(
            "| {label} | {}/{} | {} | {per100} | {}/{} | {} | {}/{} | {} | {} | {} | {} / {} |",
            self.samples - self.failed,
            self.samples,
            pct(self.word_errors, self.gold_words),
            self.names_right,
            self.names_expected,
            self.names_wrong,
            self.hyper_kept,
            self.hyper_expected,
            if self.reported == 0 {
                "not reported".to_owned()
            } else {
                format!("{}/{}", self.wrong_reported, self.reported)
            },
            self.wrong_text,
            pct(
                self.samples - self.failed - self.wrong_text,
                self.samples - self.failed
            )
            .replace('%', "% right"),
            ms(median(&self.stt_ms)),
            ms(percentile(&self.stt_ms, 90)),
        )
    }
}

const HEADER: &str = "| Run, language | Done | WER | Edits/100 | Names right | Wrong names | Hyper kept \
| Provider said other language | Text in other language | Text language | Final text ms p50 / p90 |\n\
|---|---|---|---|---|---|---|---|---|---|---|\n";

fn score_line(t: &mut Tally, line: &Value, gold: &str, lang: Lang, names: &[vocab::Term]) {
    t.samples += 1;
    let Some(raw) = line["raw"].as_str() else {
        t.failed += 1;
        return;
    };
    let (g, r) = (words(gold), words(raw));
    t.word_errors += word_distance(&r, &g);
    t.gold_words += g.len();
    let (ng, nr) = (normalise(gold), normalise(raw));
    t.edits += edit_distance(&nr, &ng);
    t.gold_chars += ng.chars().count();
    for term in names {
        let expected = count_term(gold, &term.written);
        let got = count_term(raw, &term.written);
        t.names_expected += expected;
        t.names_right += got.min(expected);
        t.names_wrong += got.saturating_sub(expected);
    }
    if opens_with_hyper(gold) {
        t.hyper_expected += 1;
        t.hyper_kept += usize::from(opens_with_hyper(raw));
    }
    let reported: Vec<&str> = line["languages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !reported.is_empty() {
        t.reported += 1;
        if !reported
            .iter()
            .any(|code| code.get(..2) == Some(lang.code()))
        {
            t.wrong_reported += 1;
        }
    }
    if detect(raw).is_some_and(|l| l != lang) {
        t.wrong_text += 1;
    }
    if let Some(ms) = line["stt_ms"].as_u64() {
        t.stt_ms.push(ms);
    }
}

/// Scores each file and prints one table; writes it to `out` too.
pub fn run(
    files: &[std::path::PathBuf],
    dir: &Path,
    out: Option<&Path>,
    per_clip: Option<&Path>,
) -> Result<()> {
    let mut clips = String::new();
    let gold: BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(dir.join("gold.json")).context("reading gold.json")?,
    )?;
    let names = match std::fs::read_to_string(dir.join("names.txt")) {
        Ok(text) => vocab::parse(&text),
        Err(_) => Vec::new(),
    };
    // Optional: which set each sample comes from, for the per-set edits.
    let sets: BTreeMap<String, String> = std::fs::read_to_string(dir.join("sets.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut table = String::from(HEADER);
    let mut by_set = String::from(
        "| Run | Set | Done | WER | Edits/100 | Names right | Wrong names | Hyper kept |\n\
             |---|---|---|---|---|---|---|---|\n",
    );
    for file in files {
        let label = file.file_stem().and_then(|s| s.to_str()).unwrap_or("run");
        let text =
            std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
        let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
        let mut set_tallies: BTreeMap<String, Tally> = BTreeMap::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let line: Value = serde_json::from_str(line)?;
            let sample = line["sample"].as_str().unwrap_or_default();
            let (Some(gold), Some(lang)) =
                (gold.get(sample), sample.get(..2).and_then(Lang::from_code))
            else {
                continue;
            };
            score_line(
                tallies.entry(lang.code()).or_default(),
                &line,
                gold,
                lang,
                &names,
            );
            score_line(tallies.entry("all").or_default(), &line, gold, lang, &names);
            let mut one = Tally::default();
            score_line(&mut one, &line, gold, lang, &names);
            let _ = writeln!(
                clips,
                "{}",
                serde_json::json!({
                    "run": label, "sample": sample, "failed": one.failed,
                    "word_errors": one.word_errors, "gold_words": one.gold_words,
                    "edits": one.edits, "gold_chars": one.gold_chars,
                    "names_expected": one.names_expected, "names_right": one.names_right,
                    "names_wrong": one.names_wrong, "hyper_expected": one.hyper_expected,
                    "hyper_kept": one.hyper_kept, "stt_ms": one.stt_ms.first(),
                })
            );
            if let Some(set) = sets.get(sample) {
                score_line(
                    set_tallies.entry(set.clone()).or_default(),
                    &line,
                    gold,
                    lang,
                    &names,
                );
            }
        }
        for key in ["es", "en", "all"] {
            if let Some(t) = tallies.get(key) {
                table.push_str(&t.row(&format!("{label}, {key}")));
                table.push('\n');
            }
        }
        for (set, t) in &set_tallies {
            let pct = 100.0 * t.word_errors as f64 / t.gold_words.max(1) as f64;
            let per100 = 100.0 * t.edits as f64 / t.gold_chars.max(1) as f64;
            let _ = writeln!(
                by_set,
                "| {label} | {set} | {}/{} | {pct:.1}% | {per100:.1} | {}/{} | {} | {}/{} |",
                t.samples - t.failed,
                t.samples,
                t.names_right,
                t.names_expected,
                t.names_wrong,
                t.hyper_kept,
                t.hyper_expected
            );
        }
    }
    let report = format!("{table}\n{by_set}");
    print!("{report}");
    write_clips(per_clip, &clips)?;
    if let Some(out) = out {
        std::fs::write(out, &report).with_context(|| format!("writing {}", out.display()))?;
    }
    Ok(())
}

/// Sentence ends: full stops, question and exclamation marks (an ellipsis counts once).
fn stops(text: &str) -> usize {
    text.replace("...", ".")
        .replace('…', ".")
        .chars()
        .filter(|c| matches!(c, '.' | '?' | '!'))
        .count()
}

/// Line breaks between paragraphs: runs of blank or new lines count once.
fn breaks(text: &str) -> usize {
    text.trim()
        .split('\n')
        .filter(|l| !l.trim().is_empty())
        .count()
        .saturating_sub(1)
}

/// A pasted text far longer than the gold text: the model answered the dictation, or ran on,
/// instead of cleaning it. Cleanup only removes and punctuates, so more than half again the
/// gold's length, and 40 characters over, is never a cleanup.
fn ran_off(text: &str, gold: &str) -> bool {
    let (t, g) = (text.chars().count(), gold.chars().count());
    t * 2 > g * 3 && t > g + 40
}

#[derive(Default)]
struct CleanTally {
    samples: usize,
    zero: usize,
    edits_sum: f64,
    edits: Vec<f64>,
    ran_off: usize,
    extra_stops: usize,
    missing_stops: usize,
    gold_breaks: usize,
    breaks_kept: usize,
    extra_breaks: usize,
    fillers: usize,
}

/// Scores pasted texts (`hyperme-quality run --pasted FILE`) against the samples folder's
/// gold.json: zero-edit, edits per 100 characters, sentence ends added or lost against the gold
/// text (a pause read as a full stop shows as an added one), and paragraph breaks kept.
pub fn run_cleanup(
    files: &[std::path::PathBuf],
    dir: &Path,
    out: Option<&Path>,
    per_clip: Option<&Path>,
) -> Result<()> {
    let mut clips = String::new();
    let gold: BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(dir.join("gold.json")).context("reading gold.json")?,
    )?;
    let mut table = String::from(
        "| Run, language | Scored | Zero-edit | Edits/100 mean / median | Answered or ran on \
         | Full stops added | Full stops lost | Paragraph breaks kept | Breaks added \
         | Fillers left |\n\
         |---|---|---|---|---|---|---|---|---|---|\n",
    );
    for file in files {
        let label = file.file_stem().and_then(|s| s.to_str()).unwrap_or("run");
        let pasted: BTreeMap<String, String> = serde_json::from_str(
            &std::fs::read_to_string(file)
                .with_context(|| format!("reading {}", file.display()))?,
        )?;
        let mut tallies: BTreeMap<&str, CleanTally> = BTreeMap::new();
        for (sample, text) in &pasted {
            let (Some(g), Some(lang)) =
                (gold.get(sample), sample.get(..2).and_then(Lang::from_code))
            else {
                continue;
            };
            let against = crate::quality::against_gold(text, g);
            let _ = writeln!(
                clips,
                "{}",
                serde_json::json!({
                    "run": label, "sample": sample, "edits_per_100": against.edits_per_100,
                    "zero_edit": against.zero_edit, "ran_off": ran_off(text, g),
                })
            );
            for key in [lang.code(), "all"] {
                let t = tallies.entry(key).or_default();
                t.samples += 1;
                t.zero += usize::from(against.zero_edit);
                t.edits_sum += against.edits_per_100;
                t.edits.push(against.edits_per_100);
                t.ran_off += usize::from(ran_off(text, g));
                let (so, sg) = (stops(text), stops(g));
                t.extra_stops += so.saturating_sub(sg);
                t.missing_stops += sg.saturating_sub(so);
                let (bo, bg) = (breaks(text), breaks(g));
                t.gold_breaks += bg;
                t.breaks_kept += bo.min(bg);
                t.extra_breaks += bo.saturating_sub(bg);
                t.fillers += crate::quality::fillers(text);
            }
        }
        for key in ["es", "en", "all"] {
            if let Some(t) = tallies.get_mut(key) {
                t.edits.sort_by(f64::total_cmp);
                let median = t.edits.get(t.edits.len() / 2).copied().unwrap_or_default();
                let _ = writeln!(
                    table,
                    "| {label}, {key} | {} | {}/{} | {:.1} / {:.1} | {} | {} | {} | {}/{} | {} | {} |",
                    t.samples,
                    t.zero,
                    t.samples,
                    t.edits_sum / t.samples.max(1) as f64,
                    median,
                    t.ran_off,
                    t.extra_stops,
                    t.missing_stops,
                    t.breaks_kept,
                    t.gold_breaks,
                    t.extra_breaks,
                    t.fillers
                );
            }
        }
    }
    print!("{table}");
    if let Some(out) = out {
        std::fs::write(out, &table).with_context(|| format!("writing {}", out.display()))?;
    }
    write_clips(per_clip, &clips)
}

/// Writes one JSON line of counts per clip and run (no text), for paired statistics.
fn write_clips(path: Option<&Path>, clips: &str) -> Result<()> {
    match path {
        Some(path) => {
            std::fs::write(path, clips).with_context(|| format!("writing {}", path.display()))
        }
        None => Ok(()),
    }
}

/// How a transcript routes, as the app would after its dictionary: pasted, or a command with
/// stage 1's first tool (or "stage 2" when no single keyword row decides).
fn routed(
    text: &str,
    dict: &hyperme_core::dictionary::Dictionary,
    world: &crate::commands::World,
) -> Option<String> {
    use hyperme_core::commands::keywords::Stage1;
    use hyperme_core::commands::route::{Route, route};
    let (applied, _) = dict.apply(text);
    match route(&applied, false, false) {
        Route::Command { text } => Some(match world.table.stage1(&world.registry, &text) {
            Stage1::Hit { tools, .. } => tools.first().cloned().unwrap_or_default(),
            Stage1::Miss { .. } => "stage 2".to_owned(),
        }),
        _ => None,
    }
}

#[derive(Default)]
struct RouteTally {
    commands: usize,
    done: usize,
    as_command: usize,
    same_stage1: usize,
    pasted: usize,
}

/// Command routing (spec 27): for every clip whose gold text routes as a command, does the
/// transcript route as a command, and does stage 1 pick what it picks for the gold text?
pub fn run_routing(files: &[std::path::PathBuf], dir: &Path, out: Option<&Path>) -> Result<()> {
    let gold: BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(dir.join("gold.json")).context("reading gold.json")?,
    )?;
    let stored = std::fs::read_to_string(dir.join("names.txt")).unwrap_or_default();
    let dict =
        hyperme_core::dictionary::live(&hyperme_core::dictionary::Dictionary::parse(&stored));
    let world = crate::commands::World::new()?;
    let expected: BTreeMap<&String, String> = gold
        .iter()
        .filter_map(|(k, g)| routed(g, &dict, &world).map(|r| (k, r)))
        .collect();
    let mut table = String::from(
        "| Run, language | Commands | Transcribed | Routed as a command | Same stage 1 as gold \
         | Pasted as dictation |\n|---|---|---|---|---|---|\n",
    );
    for file in files {
        let label = file.file_stem().and_then(|s| s.to_str()).unwrap_or("run");
        let text =
            std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let line: Value = serde_json::from_str(line)?;
            if let (Some(s), Some(r)) = (line["sample"].as_str(), line["raw"].as_str()) {
                seen.insert(s.to_owned(), r.to_owned());
            }
        }
        let mut tallies: BTreeMap<&str, RouteTally> = BTreeMap::new();
        for (sample, want) in &expected {
            let lang = sample.get(..2).unwrap_or("??");
            for key in [lang, "all"] {
                let t = tallies
                    .entry(if key == "all" { "all" } else { lang_key(key) })
                    .or_default();
                t.commands += 1;
                let Some(raw) = seen.get(sample.as_str()) else {
                    continue;
                };
                t.done += 1;
                match routed(raw, &dict, &world) {
                    Some(got) => {
                        t.as_command += 1;
                        t.same_stage1 += usize::from(&got == want);
                    }
                    None => t.pasted += 1,
                }
            }
        }
        for key in ["es", "en", "all"] {
            if let Some(t) = tallies.get(key) {
                let _ = writeln!(
                    table,
                    "| {label}, {key} | {} | {} | {} | {} | {} |",
                    t.commands, t.done, t.as_command, t.same_stage1, t.pasted
                );
            }
        }
    }
    print!("{table}");
    if let Some(out) = out {
        std::fs::write(out, &table).with_context(|| format!("writing {}", out.display()))?;
    }
    Ok(())
}

fn lang_key(code: &str) -> &'static str {
    match code {
        "es" => "es",
        "en" => "en",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stops_and_breaks_are_counted_as_the_complaints_need() {
        assert_eq!(stops("Hola. ¿Vienes? Sí... vale!"), 4);
        assert_eq!(breaks("Uno.\n\nDos.\nTres."), 2);
        assert_eq!(breaks("Uno. Dos."), 0);
    }

    #[test]
    fn a_misheard_name_is_pasted_and_a_heard_form_still_routes() {
        let dict = hyperme_core::dictionary::live(&hyperme_core::dictionary::Dictionary::parse(""));
        let world = crate::commands::World::new().unwrap();
        let gold = routed("Hyper, add a task to check the mark today", &dict, &world);
        assert_eq!(gold.as_deref(), Some("add_tasks"));
        assert_eq!(
            routed("Cyber, add a task to check the mark today", &dict, &world),
            None
        );
        assert_eq!(
            routed("Jaiper, add a task to check the mark today", &dict, &world),
            gold
        );
    }

    #[test]
    fn an_answer_instead_of_a_cleanup_is_counted_apart() {
        let gold = "Send yourself a message.";
        assert!(!ran_off("Send yourself, um, a message please.", gold));
        assert!(ran_off(
            "I can't send messages, but here is the cleaned version: Send yourself a message.",
            gold
        ));
    }

    use super::*;

    #[test]
    fn wer_ignores_case_punctuation_and_fillers() {
        let gold = words("Hola, Marta. Nos vemos mañana.");
        let raw = words("hola eh marta nos vemos mañana");
        assert_eq!(word_distance(&raw, &gold), 0);
        let raw = words("hola marta no vemos mañana");
        assert_eq!(word_distance(&raw, &gold), 1);
    }

    #[test]
    fn names_count_whole_words_case_insensitive_and_wrong_ones_apart() {
        let names = vocab::parse("GitHub\nJosé Luis\n");
        let mut t = Tally::default();
        let line =
            json!({"raw": "abre github y llama a José Luis, github otra vez", "stt_ms": 100});
        score_line(
            &mut t,
            &line,
            "Abre GitHub y llama a José Luis.",
            Lang::Es,
            &names,
        );
        assert_eq!((t.names_expected, t.names_right, t.names_wrong), (2, 2, 1));
        assert_eq!(count_term("githubs", "GitHub"), 0, "whole words only");
    }

    #[test]
    fn hyper_counts_only_in_the_first_three_words() {
        assert!(opens_with_hyper("Oye Hyper, ¿qué tengo hoy?"));
        assert!(!opens_with_hyper("Le dije a Ana que Hyper funciona"));
        let mut t = Tally::default();
        let line = json!({"raw": "Oye, Haiper, qué tengo hoy", "languages": ["es"]});
        score_line(&mut t, &line, "Oye Hyper, ¿qué tengo hoy?", Lang::Es, &[]);
        assert_eq!((t.hyper_expected, t.hyper_kept), (1, 0));
    }

    #[test]
    fn a_reported_language_other_than_the_spoken_one_is_counted() {
        let mut t = Tally::default();
        let line =
            json!({"raw": "I'll send it tomorrow morning to the whole team", "languages": ["en"]});
        score_line(
            &mut t,
            &line,
            "Lo mando mañana por la mañana a todo el equipo",
            Lang::Es,
            &[],
        );
        assert_eq!((t.reported, t.wrong_reported), (1, 1));
        assert_eq!(t.wrong_text, 1);
        let failed = json!({"error": "socket closed"});
        score_line(&mut t, &failed, "x", Lang::Es, &[]);
        assert_eq!((t.samples, t.failed), (2, 1));
    }
}
