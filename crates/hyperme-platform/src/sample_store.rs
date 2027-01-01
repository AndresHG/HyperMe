//! The sample folder (spec 267, design.md section 3): corrected dictations in the layout of a
//! quality-harness set, so `hyperme-quality run --set` reads it as it is. Portable code: the
//! app passes the folder (`~/Library/Application Support/HyperMe/samples/` on macOS).
//!
//! ```text
//! samples/es-h412.wav    the history's WAV, byte for byte
//! samples/gold.json      {"es-h412": "the corrected text"}       harness: gold texts
//! samples/raw.json       {"es-h412": "the speech transcript"}    harness: --reuse-raw
//! samples/apps.json      {"es-h412": "Slack"}                     harness: tone per app
//! samples/samples.json   {"es-h412": {facts}}                     the app's own record
//! ```
//!
//! Every file is replaced whole (`safe_write`), the WAV first, so a reader never sees half
//! a file and a crash leaves at worst a WAV with no gold text (R-9, AC-8). One writer only.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hyperme_core::knowledge::forget::Words;
use hyperme_core::safe_write;
use hyperme_core::samples::{SampleFacts, Samples, sample_name};
use hyperme_core::traits::{DictationId, Error, ErrorKind};
use serde_json::{Map, Value, json};

use crate::holding;

pub const GOLD: &str = "gold.json";
pub const RAW: &str = "raw.json";
pub const APPS: &str = "apps.json";
pub const FACTS: &str = "samples.json";
const JSON_FILES: [&str; 4] = [GOLD, RAW, APPS, FACTS];
/// Marks that the user agreed to keep samples (R-6). It survives Delete all samples; deleting
/// the folder in Finder asks again.
const AGREED: &str = ".agreed";

/// Said for the words that nobody can read (R-127 of `forget.md`).
pub(crate) const NO_TEXT: &str = "A recording whose text is gone";
pub(crate) const NOT_WHOLE: &str = "A recording that was not written whole";

fn error(what: impl std::fmt::Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("samples: {what}"),
    }
}

/// Whether a file's name is one that [`sample_name`] gives.
fn is_sample_name(name: &str) -> bool {
    let id = name.split_once("-h").and_then(|(_, id)| id.parse().ok());
    id.is_some_and(|id| {
        ["es", "en", "xx"]
            .iter()
            .any(|l| sample_name(id, Some(l)) == name)
    })
}

/// A sample that holds the words of a fact. No `Debug`: they are the user's.
pub(crate) struct Held {
    pub name: String,
    pub dictated_ms: Option<i64>,
    pub lines: Vec<String>,
    /// What the user corrected it to.
    pub text: String,
    /// The bytes of its sound, when it is there.
    pub sound: Option<u64>,
    /// All its texts, to tell whether it is still as it was.
    pub whole: String,
}

/// The samples in one folder.
#[derive(Debug)]
pub struct SampleStore {
    dir: PathBuf,
    /// The names in `samples.json`, by history id, read at open.
    names: BTreeMap<DictationId, String>,
}

impl SampleStore {
    /// Opens the folder, which need not exist yet: it is made at the first save.
    pub fn open(dir: &Path) -> Result<Self, Error> {
        let mut store = SampleStore {
            dir: dir.to_owned(),
            names: BTreeMap::new(),
        };
        for (name, facts) in store.read(FACTS)? {
            if let Some(id) = facts.get("history_id").and_then(Value::as_i64) {
                store.names.insert(id, name);
            }
        }
        Ok(store)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn name_of(&self, id: DictationId) -> Option<String> {
        self.names.get(&id).cloned()
    }

    fn read(&self, file: &str) -> Result<Map<String, Value>, Error> {
        let path = self.dir.join(file);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                // Never serde's own words: they can quote the file, which holds dictated text.
                serde_json::from_str(&text).map_err(|e| {
                    error(format!(
                        "{}: {:?} error at line {} column {}",
                        path.display(),
                        e.classify(),
                        e.line(),
                        e.column()
                    ))
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
            Err(e) => Err(error(format!("{}: {e}", path.display()))),
        }
    }

    /// Replaces `file` with `bytes`, whole.
    fn replace(&self, file: &str, bytes: &[u8]) -> Result<(), Error> {
        let path = self.dir.join(file);
        safe_write::replace(&path, bytes)
            .map_err(|e| error(format!("writing {}: {e}", path.display())))
    }

    /// Sets (`Some`) or removes (`None`) `name` in one JSON file.
    fn update(&self, file: &str, name: &str, value: Option<Value>) -> Result<(), Error> {
        let mut map = self.read(file)?;
        let changed = match value {
            Some(value) => map.insert(name.to_owned(), value.clone()) != Some(value),
            None => map.remove(name).is_some(),
        };
        if !changed {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&map).map_err(error)? + "\n";
        self.replace(file, text.as_bytes())
    }

    /// The samples whose texts hold `words`, and those that a stop left without their text, since what
    /// they say is not known. Then the lines of what was left half written, which is no sample (spec
    /// 12, R-19).
    pub(crate) fn with(&self, words: &Words) -> Result<(Vec<Held>, Vec<String>), Error> {
        // By name in every file, so that one a stop deleted in part is found.
        let mut samples: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        for file in JSON_FILES {
            for (name, value) in self.read(file)? {
                let sample = samples.entry(name).or_default();
                sample.insert(file.to_owned(), value);
            }
        }
        let mut left = Vec::new();
        for path in self.files()? {
            let file = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or_default();
            if let Some(name) = file
                .strip_suffix(".wav")
                .filter(|name| is_sample_name(name))
            {
                samples.entry(name.to_owned()).or_default();
            } else if safe_write::leftover_of(file)
                .or_else(|| file.strip_suffix(".tmp"))
                .is_some_and(|of| of.ends_with(".wav"))
            {
                left.push(NOT_WHOLE.to_owned());
            } else if file.ends_with(".tmp") && path.is_file() {
                let text =
                    std::fs::read(&path).map_err(|e| error(format!("{}: {e}", path.display())))?;
                // Cut short, so it cannot be read as JSON: only the ends of its lines are.
                let mut text = String::from_utf8_lossy(&text).into_owned();
                for end in ["\\n", "\\r", "\\t"] {
                    text = text.replace(end, "\n");
                }
                left.extend(words.lines(&text));
            }
        }
        let mut held = Vec::new();
        for (name, sample) in samples {
            let dictated_ms = sample
                .get(FACTS)
                .and_then(|facts| facts.get("dictated_ms")?.as_i64());
            let has_text = sample.contains_key(GOLD);
            let text = sample.get(GOLD).and_then(Value::as_str);
            let text = text.unwrap_or_default().to_owned();
            let sound = std::fs::metadata(self.dir.join(format!("{name}.wav")));
            let sample = Value::Object(sample);
            let mut lines = holding::once(words.lines_of(&sample));
            if lines.is_empty() && !has_text {
                lines.push(NO_TEXT.to_owned());
            }
            if !lines.is_empty() {
                held.push(Held {
                    name,
                    dictated_ms,
                    lines,
                    text,
                    sound: sound.ok().map(|file| file.len()),
                    whole: sample.to_string(),
                });
            }
        }
        Ok((held, left))
    }

    /// Deletes what there is of the sample with this name.
    pub(crate) fn delete_named(&mut self, name: &str) -> Result<(), Error> {
        // Its text goes first, so that no reader finds it without its sound (R-9), and its record
        // last: after a stop it is still a sample, and can be deleted again.
        self.update(GOLD, name, None)?;
        self.remove_wav(name)?;
        for file in [RAW, APPS, FACTS] {
            self.update(file, name, None)?;
        }
        self.names.retain(|_, own| own != name);
        Ok(())
    }

    fn remove_wav(&self, name: &str) -> Result<(), Error> {
        match std::fs::remove_file(self.dir.join(format!("{name}.wav"))) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(error(format!("deleting {name}.wav: {e}"))),
        }
    }

    fn files(&self) -> Result<Vec<PathBuf>, Error> {
        match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries.map(|e| Ok(e.map_err(error)?.path())).collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(error(format!("{}: {e}", self.dir.display()))),
        }
    }

    /// The folder's own files: samples and the JSON files, nothing else a user put there.
    fn own_files(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let file = p.file_name().and_then(|f| f.to_str()).unwrap_or_default();
                let wav = p.extension().is_some_and(|x| x == "wav")
                    && self.names.values().any(|n| file == format!("{n}.wav"));
                // What a crash left holds dictated words or audio too, so Delete all takes it;
                // `<name>.tmp` is how versions up to 0.3.4 named theirs.
                let left = safe_write::leftover_of(file);
                wav || left.is_some_and(|of| of.ends_with(".wav") || JSON_FILES.contains(&of))
                    || JSON_FILES
                        .iter()
                        .any(|j| file == *j || file == format!("{j}.tmp"))
            })
            .collect()
    }
}

impl Samples for SampleStore {
    fn save(
        &mut self,
        facts: &SampleFacts,
        audio_wav: &[u8],
        corrected: &str,
    ) -> Result<(), Error> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| error(format!("creating {}: {e}", self.dir.display())))?;
        let name = sample_name(facts.history_id, facts.language.as_deref());
        // A sample whose language changed keeps one name: the old one goes.
        if self
            .name_of(facts.history_id)
            .is_some_and(|old| old != name)
        {
            self.delete(facts.history_id)?;
        }
        self.replace(&format!("{name}.wav"), audio_wav)?;
        self.update(GOLD, &name, Some(Value::String(corrected.to_owned())))?;
        let transcript = facts.transcript.as_deref().filter(|t| !t.trim().is_empty());
        self.update(RAW, &name, transcript.map(|t| Value::String(t.to_owned())))?;
        self.update(APPS, &name, facts.app.clone().map(Value::String))?;
        let mut record = json!({
            "history_id": facts.history_id,
            "saved_ms": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
            "dictated_ms": facts.dictated_ms,
        });
        for (key, value) in [
            ("language", &facts.language),
            ("cleanup_level", &facts.cleanup_level),
            ("speech", &facts.speech),
            ("cleanup", &facts.cleanup),
            ("first_text", &facts.first_text),
        ] {
            if let Some(value) = value {
                record[key] = Value::String(value.clone());
            }
        }
        self.update(FACTS, &name, Some(record))?;
        self.names.insert(facts.history_id, name);
        Ok(())
    }

    fn delete(&mut self, history_id: DictationId) -> Result<(), Error> {
        let Some(name) = self.name_of(history_id) else {
            return Ok(());
        };
        self.delete_named(&name)
    }

    fn delete_all(&mut self) -> Result<(), Error> {
        for path in self.own_files() {
            std::fs::remove_file(&path)
                .map_err(|e| error(format!("deleting {}: {e}", path.display())))?;
        }
        self.names.clear();
        Ok(())
    }

    fn has(&self, history_id: DictationId) -> bool {
        self.name_of(history_id).is_some()
    }

    fn summary(&self) -> Result<(usize, u64), Error> {
        let bytes = self
            .own_files()
            .iter()
            .filter_map(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .sum();
        Ok((self.names.len(), bytes))
    }

    fn agreed(&self) -> bool {
        self.dir.join(AGREED).is_file()
    }

    fn agree(&mut self) -> Result<(), Error> {
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(self.dir.join(AGREED), ""))
            .map_err(|e| error(format!("creating {}: {e}", self.dir.display())))
    }
}
