//! `config.toml` as one shared service: read and parsed once, then again only when the file
//! changes on disk (its size or modified time), and rewritten whole through one function that
//! keeps the cache in step. The app holds one of these instead of reading the file in every
//! command.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use crate::config::{Config, ConfigError};

/// What tells one version of the file from the next without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

#[derive(Debug)]
struct Cached {
    stamp: Stamp,
    text: Arc<str>,
    config: Arc<Config>,
}

/// #327: logs each unknown key of the config once per run, as a warning. Only a newly read or
/// written file is checked, so the cost is a set lookup per unknown key, on those reads only.
fn warn_unknown_once(config: &Config) {
    static SEEN: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    if config.unknown_keys().is_empty() {
        return;
    }
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let seen = seen.get_or_insert_with(Default::default);
    for unknown in config.unknown_keys() {
        if seen.insert(unknown.key.clone()) {
            tracing::warn!("{unknown}");
        }
    }
}

/// The config file at one path, cached.
#[derive(Debug)]
pub struct ConfigFile {
    path: PathBuf,
    cache: Mutex<Option<Cached>>,
}

impl ConfigFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            cache: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The config, created with the defaults if the file is missing.
    pub fn load(&self) -> Result<Arc<Config>, ConfigError> {
        self.load_with_text().map(|(_, config)| config)
    }

    /// The file's text as it was parsed, with the config.
    pub fn load_with_text(&self) -> Result<(Arc<str>, Arc<Config>), ConfigError> {
        self.load_locked(&mut self.lock())
    }

    fn load_locked(
        &self,
        cache: &mut Option<Cached>,
    ) -> Result<(Arc<str>, Arc<Config>), ConfigError> {
        let stamp = match self.stamp() {
            Some(stamp) => stamp,
            None => {
                // Missing: write the defaults, then read them back like any other file.
                Config::load_or_create(&self.path)?;
                self.stamp()
                    .ok_or_else(|| self.io(std::io::ErrorKind::NotFound.into()))?
            }
        };
        if let Some(cached) = cache.as_ref().filter(|c| c.stamp == stamp) {
            return Ok((cached.text.clone(), cached.config.clone()));
        }
        let text = std::fs::read_to_string(&self.path).map_err(|e| self.io(e))?;
        let config = Arc::new(Config::parse(&text, &self.path)?);
        warn_unknown_once(&config);
        let text: Arc<str> = text.into();
        *cache = Some(Cached {
            stamp,
            text: text.clone(),
            config: config.clone(),
        });
        Ok((text, config))
    }

    /// Rewrites the file with `change`, which gets the current text and returns the new one. The
    /// result must parse, or nothing is written. Writes beside the file, then renames, so a crash
    /// never leaves half a config.
    ///
    /// Deep tasks are turned on only after a check of Claude Code, and their folders are judged
    /// one by one (specs/507-check-it, R-8, R-10): a change of `[deep_runs]` is refused here,
    /// whatever edit it came from, and has its own way, [`ConfigFile::rewrite_deep_runs`].
    pub fn rewrite(
        &self,
        change: impl FnOnce(&str) -> Result<String, ConfigError>,
    ) -> Result<Arc<Config>, ConfigError> {
        self.rewrite_checked(change, |before, after| {
            if before.deep_runs == after.deep_runs {
                return Ok(());
            }
            Err(ConfigError::Parse {
                path: self.path.clone(),
                message: "deep tasks are not changed by this setting".to_owned(),
            })
        })
    }

    /// As [`ConfigFile::rewrite`], for `add_deep_folder`, `remove_deep_project` and
    /// `set_deep_runs` only.
    pub fn rewrite_deep_runs(
        &self,
        change: impl FnOnce(&str) -> Result<String, ConfigError>,
    ) -> Result<Arc<Config>, ConfigError> {
        self.rewrite_checked(change, |_, _| Ok(()))
    }

    fn rewrite_checked(
        &self,
        change: impl FnOnce(&str) -> Result<String, ConfigError>,
        allowed: impl FnOnce(&Config, &Config) -> Result<(), ConfigError>,
    ) -> Result<Arc<Config>, ConfigError> {
        // Held from the read to the write, so two rewrites never lose each other's change.
        let mut cache = self.lock();
        let (text, before) = self.load_locked(&mut cache)?;
        // Spec 560 (R-33c): a file the start-up move could not write is moved now, so the edit
        // lands on `[models]` and the default derived from `[answers]` stays.
        let text: Arc<str> = match crate::config::migrate_models(&text) {
            Ok(Some(migration)) => {
                // As at start-up: no move, and so no edit, without the original kept.
                let backup = self.path.with_extension("toml.before-models");
                keep_original(&self.path, &text).map_err(|source| ConfigError::Io {
                    path: backup,
                    source,
                })?;
                tracing::info!(
                    "config.toml: moved {} to [models] (spec 560)",
                    migration.moved.join(", ")
                );
                migration.text.into()
            }
            _ => text,
        };
        let updated = change(&text)?;
        let config = Arc::new(Config::parse(&updated, &self.path)?);
        allowed(&before, &config)?;
        warn_unknown_once(&config);
        let temp = self.path.with_extension("toml.new");
        std::fs::write(&temp, &updated).map_err(|source| ConfigError::Io {
            path: temp.clone(),
            source,
        })?;
        std::fs::rename(&temp, &self.path).map_err(|e| self.io(e))?;
        *cache = self.stamp().map(|stamp| Cached {
            stamp,
            text: updated.into(),
            config: config.clone(),
        });
        Ok(config)
    }

    fn stamp(&self) -> Option<Stamp> {
        let meta = std::fs::metadata(&self.path).ok()?;
        Some(Stamp {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Option<Cached>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn io(&self, source: std::io::Error) -> ConfigError {
        ConfigError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

/// What starting with a config file did about spec 560's `[models]` (R-32 to R-33c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migrated {
    /// Nothing to move, or a file that cannot be read or parsed (its error comes when it loads).
    Nothing,
    /// The keys moved, now commented out in the file.
    Moved(Vec<String>),
    /// The new file could not be written: the models apply in memory this run (`Config::parse`
    /// derives them the same way), and the next start tries again.
    NotWritten(String),
}

/// Moves an older `config.toml`'s models from `[commands]` and `[answers]` to `[models]`, once,
/// at start (spec 560, R-32, R-33): the old text is kept beside it as
/// `config.toml.before-models` and the new text replaces it. [`Migrated::log`] writes the one
/// line naming the keys moved.
pub fn migrate_models_at(path: &Path) -> Migrated {
    migrate_models_with(path, &|path, text| {
        let temp = path.with_extension("toml.new");
        std::fs::write(&temp, text)?;
        std::fs::rename(&temp, path)
    })
}

/// [`migrate_models_at`] with the writer of the new `config.toml` given, so a test can make the
/// write fail.
pub fn migrate_models_with(
    path: &Path,
    write: &dyn Fn(&Path, &str) -> std::io::Result<()>,
) -> Migrated {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Migrated::Nothing;
    };
    let migration = match crate::config::migrate_models(&text) {
        Ok(Some(migration)) => migration,
        // R-33c: a file that cannot be parsed is not touched; its error comes when it loads.
        Ok(None) | Err(_) => return Migrated::Nothing,
    };
    match keep_original(path, &text).and_then(|()| write(path, &migration.text)) {
        Ok(()) => Migrated::Moved(migration.moved),
        Err(error) => Migrated::NotWritten(format!(
            "config.toml: could not write the move of {} to [models] ({error}); using it in \
             memory this run, and trying again at the next start",
            migration.moved.join(", ")
        )),
    }
}

/// Raises the maximum length HyperMe wrote into an older `config.toml`, once, at start (#1233
/// AC-7). A file that cannot be written keeps its limit and is tried again at the next start.
/// True when it was raised.
pub fn raise_max_length_at(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Some(raised) = crate::config::raise_max_length(&text) else {
        return false;
    };
    let temp = path.with_extension("toml.new");
    std::fs::write(&temp, raised)
        .and_then(|()| std::fs::rename(&temp, path))
        .is_ok()
}

/// Keeps the file as it was before `[models]` beside it, as `config.toml.before-models`, only
/// when there is no such copy yet: a later run never replaces the original (spec 560, R-33).
fn keep_original(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let backup = path.with_extension("toml.before-models");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
    {
        Ok(mut file) => file.write_all(text.as_bytes()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

impl Migrated {
    /// The one log line (R-33), once the app's log is installed.
    pub fn log(&self) {
        match self {
            Migrated::Nothing => {}
            Migrated::Moved(keys) => tracing::info!(
                "config.toml: moved {} to [models] (spec 560); the old file is kept as \
                 config.toml.before-models",
                keys.join(", ")
            ),
            Migrated::NotWritten(why) => tracing::warn!("{why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, DEFAULT_CONFIG};

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hyperme-config-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    /// A missing file is created with the defaults, as `Config::load_or_create` does.
    #[test]
    fn a_missing_file_gets_the_defaults() {
        let path = temp("missing");
        let file = ConfigFile::new(&path);
        assert_eq!(*file.load().unwrap(), Config::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
    }

    /// The file is parsed once while it is unchanged: the same `Arc` comes back.
    #[test]
    fn an_unchanged_file_is_read_once() {
        let path = temp("once");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let file = ConfigFile::new(&path);
        let first = file.load().unwrap();
        assert!(Arc::ptr_eq(&first, &file.load().unwrap()));
    }

    /// An edit made outside the app (a different size) is seen on the next load.
    #[test]
    fn an_edit_on_disk_is_seen() {
        let path = temp("edit");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let file = ConfigFile::new(&path);
        let before = file.load().unwrap();
        let edited =
            config::set_value(DEFAULT_CONFIG, "cleanup", "model", "\"edited-model\"").unwrap();
        std::fs::write(&path, &edited).unwrap();
        let after = file.load().unwrap();
        assert!(!Arc::ptr_eq(&before, &after));
        assert_eq!(after.cleanup.model, "edited-model");
    }

    /// A rewrite saves the file and the next load returns it without reading the disk again.
    #[test]
    fn a_rewrite_saves_and_refreshes() {
        let path = temp("rewrite");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let file = ConfigFile::new(&path);
        let saved = file
            .rewrite(|text| config::set_value(text, "cleanup", "model", "\"saved-model\""))
            .unwrap();
        assert_eq!(saved.cleanup.model, "saved-model");
        assert!(Arc::ptr_eq(&saved, &file.load().unwrap()));
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("saved-model")
        );
        assert!(!path.with_extension("toml.new").exists());
    }

    /// A change whose result does not parse writes nothing.
    #[test]
    fn a_bad_rewrite_writes_nothing() {
        let path = temp("bad");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let file = ConfigFile::new(&path);
        assert!(file.rewrite(|_| Ok("not = [valid".to_string())).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
    }

    /// Two rewrites at once both land: neither works from text the other is replacing.
    #[test]
    fn concurrent_rewrites_keep_both_changes() {
        let path = temp("concurrent");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let file = ConfigFile::new(&path);
        std::thread::scope(|s| {
            s.spawn(|| {
                file.rewrite(|t| config::set_value(t, "cleanup", "model", "\"a\""))
                    .unwrap()
            });
            s.spawn(|| {
                file.rewrite(|t| config::set_value(t, "speech", "model", "\"b\""))
                    .unwrap()
            });
        });
        let config = file.load().unwrap();
        assert_eq!(
            (config.cleanup.model.as_str(), config.speech.model.as_str()),
            ("a", "b")
        );
    }

    /// Spec 560, AC-1 (R-33): an older file is moved to `[models]` once at start, the old text
    /// kept beside it as `config.toml.before-models`; a second start changes nothing.
    #[test]
    fn ac1_an_older_file_is_moved_once_and_the_old_one_kept() {
        let path = temp("migrate");
        let before = include_str!("../tests/fixtures/config-before-560.toml");
        std::fs::write(&path, before).unwrap();
        let Migrated::Moved(keys) = migrate_models_at(&path) else {
            panic!("nothing moved")
        };
        assert!(keys.contains(&"commands.provider".to_owned()), "{keys:?}");
        let backup = path.with_extension("toml.before-models");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), before);
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("[models.default]"), "{after}");
        assert_eq!(migrate_models_at(&path), Migrated::Nothing);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), after);
    }

    /// #1233 AC-7: a file with a limit someone set (120 included) or with none is left as it is,
    /// to the byte, and so is one that cannot be replaced.
    #[test]
    fn a_limit_hyperme_did_not_write_is_left_alone() {
        let old = include_str!("../tests/fixtures/config-v0.3.0.toml");
        let line = "max_length_s = 120\n";
        assert_eq!(old.matches(line).count(), 1);
        let raised = crate::config::raise_max_length(old).unwrap();
        for text in [
            raised.replace("max_length_s = 300\n", line),
            old.replace(line, "max_length_s = 90\n"),
            old.replace(line, ""),
        ] {
            let path = temp("length-kept");
            std::fs::write(&path, &text).unwrap();
            assert!(!raise_max_length_at(&path));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        }
        // The new file cannot be written: the old one stays whole.
        let path = temp("length-unwritable");
        std::fs::write(&path, old).unwrap();
        std::fs::create_dir_all(path.with_extension("toml.new")).unwrap();
        assert!(!raise_max_length_at(&path));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    }

    /// #1233 AC-7: an installed copy's file is raised on disk once.
    #[test]
    fn an_older_files_limit_is_raised_once() {
        let path = temp("length");
        std::fs::write(&path, include_str!("../tests/fixtures/config-v0.3.0.toml")).unwrap();
        assert!(raise_max_length_at(&path));
        let limit = ConfigFile::new(&path)
            .load()
            .unwrap()
            .dictation
            .max_length_s;
        assert_eq!(limit, 300);
        assert!(!raise_max_length_at(&path));
    }

    /// Spec 560, AC-2 (R-33c): a file that cannot be written keeps its text, the log line says
    /// so, and the models apply in memory: the old file reads as the migrated one would.
    #[test]
    fn ac2_an_unwritable_file_is_migrated_in_memory() {
        let path = temp("unwritable");
        let before = include_str!("../tests/fixtures/config-before-560.toml").replacen(
            "provider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n# Optional: another endpoint for this provider.\n# endpoint = \"https://api.groq.com/openai/v1\"\n# Sent as reasoning_effort; \"off\" leaves the field out of the request.\nreasoning_effort = \"low\"\n# From key release to the card",
            "provider = \"anthropic-messages\"\nmodel = \"claude-haiku-5-5\"\nreasoning_effort = \"low\"\n# From key release to the card",
            1,
        );
        assert!(before.contains("anthropic-messages"));
        std::fs::write(&path, &before).unwrap();
        let refused = |_: &Path, _: &str| -> std::io::Result<()> {
            Err(std::io::ErrorKind::PermissionDenied.into())
        };
        let Migrated::NotWritten(why) = migrate_models_with(&path, &refused) else {
            panic!("the write did not fail")
        };
        assert!(
            why.contains("could not write") && why.contains("in memory"),
            "{why}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let in_memory = ConfigFile::new(&path).load().unwrap();
        let migrated = config::migrate_models(&before).unwrap().unwrap();
        let written = Config::parse(&migrated.text, &path).unwrap();
        for task in config::Task::ALL {
            assert_eq!(in_memory.task(task), written.task(task), "{task:?}");
        }
        let commands = in_memory.task(config::Task::Commands);
        assert_eq!(
            (commands.provider.as_str(), commands.reasoning.as_deref()),
            ("anthropic", Some("low"))
        );
    }

    /// Spec 560, AC-1 (R-33): a copy already beside the file is the original, and is never
    /// replaced.
    #[test]
    fn ac1_an_existing_backup_is_never_replaced() {
        let path = temp("backup-kept");
        let before = include_str!("../tests/fixtures/config-before-560.toml");
        std::fs::write(&path, before).unwrap();
        let backup = path.with_extension("toml.before-models");
        std::fs::write(&backup, "the original").unwrap();
        assert!(matches!(migrate_models_at(&path), Migrated::Moved(_)));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "the original");
    }

    /// Spec 560, AC-2 (R-33c): when the start-up move could not be written, a Settings edit
    /// moves the file first and lands on `[models]`, so `[answers]`'s model stays the default.
    #[test]
    fn ac2_an_edit_moves_an_unmoved_file_first() {
        let path = temp("edit-moves");
        let before = include_str!("../tests/fixtures/config-before-560.toml").replacen(
            "[answers]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"",
            "[answers]\nprovider = \"openai\"\nmodel = \"gpt-6-luna\"",
            1,
        );
        assert!(before.contains("gpt-6-luna"));
        std::fs::write(&path, &before).unwrap();
        let file = ConfigFile::new(&path);
        let saved = file
            .rewrite(|text| {
                config::choose_task_model(
                    text,
                    config::Task::Commands,
                    "anthropic",
                    "claude-haiku-5-5",
                    Some("low"),
                )
            })
            .unwrap();
        assert_eq!(saved.task(config::Task::Chat).model, "gpt-6-luna");
        assert_eq!(saved.task(config::Task::Commands).provider, "anthropic");
        assert!(
            saved.unknown_keys().is_empty(),
            "{:?}",
            saved.unknown_keys()
        );
        assert_eq!(
            std::fs::read_to_string(path.with_extension("toml.before-models")).unwrap(),
            before
        );
    }

    /// Spec 560, AC-2 (R-33): a Settings edit that would move the file but cannot keep its
    /// original copy is refused, as at start-up, and the file stays as it was.
    #[test]
    fn ac2_an_edit_that_cannot_keep_the_original_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp("no-backup");
        let before = include_str!("../tests/fixtures/config-before-560.toml");
        std::fs::write(&path, before).unwrap();
        let file = ConfigFile::new(&path);
        file.load().unwrap();
        let dir = path.parent().unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = file.rewrite(|text| config::set_value(text, "cleanup", "model", "\"x\""));
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = result.unwrap_err().to_string();
        assert!(error.contains("before-models"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    }
}
