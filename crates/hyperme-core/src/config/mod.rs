//! The config file: `config.toml` in the app's data folder (design.md, "Config").
//!
//! Provider and model names and endpoints come from this file, never from code (R-26); their
//! defaults live in `default-config.toml`, which is written on first launch. What each provider
//! is (protocol, endpoint, key page, models and prices) lives in the catalogue,
//! `default-providers.toml`, built into the app; the user's file may add or replace entries
//! (specs/96-provider-settings, R-1 to R-5). The file holds no
//! secrets: a key-like field is an error. Unknown keys are an error naming the file and line,
//! and out-of-range values name the key.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::{Time, Weekday};

use crate::connector_settings::AccountEntry;
use crate::meeting_keep::KeepSound;
use crate::meeting_store::MeetingCleanup;
use crate::registry::{CustomServer, ToolLists};
use crate::schedule::Schedule;
use crate::tasks::{DayRules, WeekdaySet};

/// A field's value, or the default file's when the user's file leaves it out.
macro_rules! or_default {
    ($self:ident, $section:ident, $field:ident) => {
        $self
            .$field
            .clone()
            .or_else(|| defaults().$section.$field.clone())
            .unwrap_or_default()
    };
}

mod commands_model;
mod deep_projects;
mod edit;
pub mod known;
mod learning;
mod length;
mod models;
mod providers;
mod sections;
mod validate;

pub use commands_model::*;
pub use deep_projects::*;
pub use edit::*;
pub use learning::*;
pub use length::{raise_max_length, with_old_max_length};
pub use models::{Migration, migrate_models};
pub use providers::*;
pub use sections::*;
pub(crate) use validate::looks_like_secret;
use validate::{find_secret_line, reject_secrets, validate_provider};

/// The file written when there is none, and the source of every default.
pub const DEFAULT_CONFIG: &str = include_str!("default-config.toml");

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Config {
    pub dictation: Dictation,
    pub speech: Speech,
    pub cleanup: Cleanup,
    pub history: History,
    pub timing: Timing,
    /// The task list and the morning card. Optional: an older file takes the defaults.
    #[serde(default = "default_tasks")]
    pub tasks: Tasks,
    /// When Hyper speaks up (specs/1291-alerts, R-62). Optional: an older file takes the defaults.
    #[serde(default)]
    pub alerts: Alerts,
    /// The retired preview switches (#497, #675): read and ignored.
    #[serde(default)]
    pub preview: Preview,
    /// Voice commands: the keyword table of stage 1 (specs/27-voice-commands, R-8). Optional:
    /// an older file takes the defaults.
    #[serde(default = "default_commands")]
    pub commands: Commands,
    /// Voice edits (specs/151-voice-edits). Optional: an older file takes the defaults.
    #[serde(default = "default_edit")]
    pub edit: Edit,
    /// Meetings. Optional: a file without it takes the default. It has no line in the default file
    /// until Settings shows it (spec 1293, slice 2-6).
    #[serde(default)]
    pub meetings: Meetings,
    /// Chat's deadline (specs/271-chat). Optional: an older file takes the defaults.
    #[serde(default = "default_answers")]
    pub answers: Answers,
    /// Deep tasks (specs/507-deep-runs-trial). Optional, and off unless the file turns it on.
    #[serde(default)]
    pub deep_runs: DeepRuns,
    /// `[models]`: the default model of every task and each task's override, by key
    /// (`default`, then [`Task::key`]; spec 560, R-20, R-21). An older file without it gets one
    /// derived from `[commands]` and `[answers]`, as the migration writes it (R-33c).
    #[serde(default)]
    pub models: BTreeMap<String, TaskModel>,
    /// Learning by itself (specs/12-knowledge-base, R-82). Optional, and off without it.
    #[serde(default)]
    pub learning: Learning,
    /// The provider catalogue: the built-in one with the user's entries over it (R-1, R-5).
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderEntry>,
    /// The user's own MCP servers (specs/97-google-connectors, R-4). Optional: an older file
    /// has none.
    #[serde(default)]
    pub connectors: Connectors,
    /// Keys and sections this build does not know, kept in the file and ignored (#327).
    #[serde(skip)]
    unknown: Vec<UnknownKey>,
    /// `models` was derived from an older file's `[commands]` and `[answers]` (spec 560, R-33c),
    /// so the config check names those keys.
    #[serde(skip)]
    legacy_models: bool,
}

/// A key or section in `config.toml` that this build does not know (#327): written by a newer
/// build, or a typo. It stays in the file, is ignored, and is shown as a warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKey {
    /// Dotted, as `dictation.sound_volume` or `answers`.
    pub key: String,
    /// The 1-based line it is on, when it can be found.
    pub line: Option<usize>,
    /// The key is known and its value cannot be read: only in `[alerts]`, whose bad value counts as
    /// its default instead of refusing the file ([`Alerts`]).
    pub bad_value: bool,
}

impl fmt::Display for UnknownKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "config.toml")?;
        if let Some(line) = self.line {
            write!(f, ", line {line}")?;
        }
        if self.bad_value {
            return write!(
                f,
                ": {} has a value HyperMe cannot read; its default is used",
                self.key
            );
        }
        write!(
            f,
            ": {} is not a setting this version knows; it is kept in the file and ignored",
            self.key
        )
    }
}

/// The keys the default config and the provider catalogue document, table by table (#327).
fn documented_keys() -> &'static known::Known {
    static KNOWN: std::sync::OnceLock<known::Known> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| {
        let mut known = known::Known::new();
        known::add_documented(&mut known, DEFAULT_CONFIG);
        known::add_documented(&mut known, DEFAULT_PROVIDERS);
        // Written by Settings (`set_fallback`), which edits a commented-out line in place and
        // removes it again, so the default file cannot show it.
        for section in ["speech", "cleanup"] {
            known
                .entry(section.to_owned())
                .or_default()
                .insert("fallback".to_owned());
        }
        // Not in the default file until Settings shows them. A misspelt one would keep sound for
        // longer than asked, or make notes that were turned off.
        known.entry("meetings".to_owned()).or_default().extend(
            [
                "ask_in_brave",
                "ask_in_chrome",
                "cleanup",
                "keep_sound",
                "make_notes",
            ]
            .map(str::to_owned),
        );
        learning::add_known(&mut known);
        known
    })
}

/// Deserializes TOML, noting the dotted path of every key no struct takes (#327).
fn from_toml_noting<T: serde::de::DeserializeOwned>(
    text: &str,
) -> Result<(T, Vec<String>), toml::de::Error> {
    let mut ignored = Vec::new();
    let value = serde_ignored::deserialize(toml::Deserializer::parse(text)?, |path| {
        ignored.push(path.to_string());
    })?;
    Ok((value, ignored))
}

/// Deserializes a file that ships inside HyperMe (the provider catalogue, connector presets),
/// where an unknown key is a mistake to fix, not a newer build's setting: it is an error.
pub(crate) fn from_toml_strict<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    let (value, ignored) = from_toml_noting(text).map_err(|e| e.to_string())?;
    match ignored.first() {
        None => Ok(value),
        Some(key) => Err(format!("unknown key {key}")),
    }
}

/// The line an unknown key is on: the header for a whole section, else the first `key =` line
/// inside the table its parent names. A numeric part of the path is the index of an array of
/// tables (`commands.keywords.1.emoji`): the key is looked for in that block. `None` when it
/// cannot be placed (an inline table).
fn unknown_line(text: &str, path: &str) -> Option<usize> {
    let parts: Vec<&str> = path.split('.').collect();
    let (key, parent) = parts.split_last()?;
    // The table's name without indices, and which block of an array of tables it is in.
    let index = parent.iter().rev().find_map(|p| p.parse::<usize>().ok());
    let table = parent
        .iter()
        .filter(|p| p.parse::<usize>().is_err())
        .copied()
        .collect::<Vec<_>>()
        .join(".");
    let mut current = String::new();
    let mut seen = 0usize;
    let mut block: Option<usize> = None;
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(header) = trimmed.strip_prefix('[') {
            let array = header.starts_with('[');
            let name = header.trim_start_matches('[').split(']').next()?.trim();
            if parent.is_empty() && name == *key {
                return Some(at + 1);
            }
            current = name.to_owned();
            block = None;
            if array && name == table {
                block = Some(seen);
                seen += 1;
            }
            continue;
        }
        let assigns = trimmed
            .split_once('=')
            .is_some_and(|(k, _)| k.trim().trim_matches('"') == *key);
        if assigns && current == table && (index.is_none() || block == index) {
            return Some(at + 1);
        }
    }
    None
}

/// `[connectors]`: custom MCP servers, connected accounts and the user's tool switches.
/// Presets are data files, not config. Settings writes this part of the file whole
/// (`connector_settings::write_connectors`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
// Strict, unlike the rest of config.toml (#327): a connector save rewrites the whole
// [connectors] block from these structs, so a key they do not know would be lost.
#[serde(deny_unknown_fields)]
pub struct Connectors {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom: Vec<CustomServer>,
    /// Signed-in accounts, by connector and label (R-11). Their tokens are in the keychain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<AccountEntry>,
    /// The user's tool switches per connector id, exact tool names (R-5).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tools: BTreeMap<String, ToolLists>,
}

/// The default file, for keys an older file leaves out.
fn defaults() -> &'static Config {
    static DEFAULTS: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    DEFAULTS.get_or_init(Config::default)
}

/// The keyword rows the shipped file holds, read from its text alone, since [`defaults`] is
/// itself a parse that applies them (issue 869).
fn shipped_keywords() -> &'static [crate::commands::keywords::KeywordRow] {
    #[derive(serde::Deserialize)]
    struct File {
        commands: Commands,
    }
    #[derive(serde::Deserialize)]
    struct Commands {
        keywords: Vec<crate::commands::keywords::KeywordRow>,
    }
    static ROWS: std::sync::OnceLock<Vec<crate::commands::keywords::KeywordRow>> =
        std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        toml::from_str::<File>(DEFAULT_CONFIG)
            .expect("the built-in default config is valid")
            .commands
            .keywords
    })
}

/// Why the config could not be loaded. Every variant names the file.
#[derive(Debug)]
pub enum ConfigError {
    /// The file could not be read or written.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Not valid TOML, an unknown or missing key, or a wrong type. The message has the line.
    Parse { path: PathBuf, message: String },
    /// A value out of range or not allowed.
    Invalid {
        path: PathBuf,
        key: String,
        message: String,
    },
    /// A key-like field: the config file holds no secrets (R-26). Never carries the value.
    Secret {
        path: PathBuf,
        key: String,
        line: Option<usize>,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            ConfigError::Parse { path, message } => write!(f, "{}: {message}", path.display()),
            ConfigError::Invalid { path, key, message } => {
                write!(f, "{}: {key} {message}", path.display())
            }
            ConfigError::Secret { path, key, line } => {
                write!(f, "{}", path.display())?;
                if let Some(line) = line {
                    write!(f, ", line {line}")?;
                }
                write!(
                    f,
                    ": {key} looks like a key. The config file holds no secrets: remove it and \
                     enter the key in Settings, which keeps it in the macOS keychain"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::parse(DEFAULT_CONFIG, Path::new("default-config.toml"))
            .expect("the built-in default config is valid")
    }
}

impl Config {
    /// Reads the config at `path`, or writes the default file there (creating its folder) and
    /// returns the defaults when there is no file.
    pub fn load_or_create(path: &Path) -> Result<Config, ConfigError> {
        let io = |source| ConfigError::Io {
            path: path.to_owned(),
            source,
        };
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text, path),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(io)?;
                }
                // create_new: never overwrite a file that appeared in the meantime.
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .map_err(io)?;
                file.write_all(DEFAULT_CONFIG.as_bytes()).map_err(io)?;
                Ok(Config::default())
            }
            Err(err) => Err(io(err)),
        }
    }

    /// The rules days are counted by, with the hour of a day that has none (specs/1291-alerts, R-62).
    pub fn day_rules(&self) -> DayRules {
        DayRules {
            no_hour: self.alerts.no_hour,
            ..self.tasks.day_rules()
        }
    }

    /// Parses and validates config text. `path` is only used in error messages.
    pub fn parse(text: &str, path: &Path) -> Result<Config, ConfigError> {
        let parse_error = |err: toml::de::Error| ConfigError::Parse {
            path: path.to_owned(),
            message: err.to_string().trim_end().to_owned(),
        };
        // Secrets first, so a key-like field gets its own message rather than "unknown field",
        // and line by line before TOML parsing, so a syntax error never echoes a key's line.
        if let Some((line, key)) = find_secret_line(text) {
            return Err(ConfigError::Secret {
                path: path.to_owned(),
                key,
                line: Some(line),
            });
        }
        let table: toml::Table = toml::from_str(text).map_err(parse_error)?;
        reject_secrets(&table, "", text, path)?;
        // #327: unknown keys load, noted for a warning, so a newer build's file still opens.
        let (mut config, ignored): (Config, _) = from_toml_noting(text).map_err(parse_error)?;
        // Review of PR 333: a key one or two letters from a known one is a probable typo, which
        // would quietly fall back to its default (Keep chats on, the cloud endpoint instead of
        // this Mac's): it still refuses the file. Only a file with unknown keys pays for this.
        if !ignored.is_empty() {
            let mut known = documented_keys().clone();
            known::add_present(&mut known, &table, &ignored);
            for key in &ignored {
                // Not in `[alerts]`, nor for its own name: a file that is not read turns daily
                // tasks off, and a slip there must not silence every alert. It is a warning.
                let like = known::near_miss(key, &known)
                    .filter(|like| !key.starts_with("alerts.") && like != "alerts");
                if let Some(like) = like {
                    let line = unknown_line(text, key)
                        .map_or_else(String::new, |line| format!(" (line {line})"));
                    return Err(ConfigError::Invalid {
                        path: path.to_owned(),
                        key: key.clone(),
                        message: format!(
                            "is not a setting{line}: did you mean `{like}`? A misspelt setting \
                             would quietly fall back to its default, so the file is not read"
                        ),
                    });
                }
            }
        }
        config.unknown = ignored
            .into_iter()
            .map(|key| UnknownKey {
                line: unknown_line(text, &key),
                key,
                bad_value: false,
            })
            .collect();
        let alerts = table.get("alerts").and_then(toml::Value::as_table);
        for key in alerts.into_iter().flat_map(Alerts::unread) {
            let key = format!("alerts.{key}");
            config.unknown.push(UnknownKey {
                line: unknown_line(text, &key),
                key,
                bad_value: true,
            });
        }
        // Spec 560: `[models]`, or one derived from an older file's keys (R-33c); with both,
        // `[models]` wins and the old keys are unknown (R-33b).
        let legacy = config.legacy_keys();
        if table.contains_key(MODELS) {
            for key in legacy {
                config.unknown.push(UnknownKey {
                    line: unknown_line(text, &key),
                    key,
                    bad_value: false,
                });
            }
        } else if !legacy.is_empty() {
            config.models = models::derive(&config);
            config.legacy_models = true;
        }
        for name in config.models.keys() {
            if name != DEFAULT_MODEL
                && name != Task::Agent.key()
                && !Task::ALL.iter().any(|t| t.key() == name)
            {
                let key = format!("{MODELS}.{name}");
                config.unknown.push(UnknownKey {
                    line: unknown_line(text, &key),
                    key,
                    bad_value: false,
                });
            }
        }
        // P2-2: `prompt = "v4"` with no level is the old default line, not a choice.
        let cleanup = table.get("cleanup").and_then(toml::Value::as_table);
        if cleanup.is_some_and(|c| !c.contains_key("level"))
            && config.cleanup.prompt.as_deref() == Some("v4")
        {
            config.cleanup.prompt = None;
        }
        for (id, entry) in &config.providers {
            validate_provider(id, entry, path)?;
        }
        let mine = std::mem::take(&mut config.providers);
        config.providers = built_in_providers().clone();
        config.providers.extend(mine);
        // Issue 869: an older file's keyword rows get what has shipped since.
        config.commands.keywords = crate::commands::keywords::with_shipped(
            std::mem::take(&mut config.commands.keywords),
            shipped_keywords(),
        );
        config.validate(path)?;
        config.resolve_from_catalogue();
        Ok(config)
    }

    /// Keys and sections in the file this build does not know (#327), for the Setup check and
    /// the log. They stay in the file, and a setting saved from Settings keeps them.
    pub fn unknown_keys(&self) -> &[UnknownKey] {
        &self.unknown
    }

    /// The cleanup section for the fallback, when one is set (R-24): the main one's prompt,
    /// level and deadline, with the fallback's provider, model and endpoint, and the fastest
    /// reasoning effort the catalogue lists for the model ("off" when it lists none).
    pub fn cleanup_fallback(&self) -> Option<Cleanup> {
        let f = self.cleanup.fallback.as_ref()?;
        let entry = self.provider(&f.provider)?;
        let model = self.catalogue_model(&f.provider, &f.model);
        Some(Cleanup {
            provider: f.provider.clone(),
            model: f.model.clone(),
            endpoint: entry.endpoint.clone(),
            reasoning_effort: model
                .reasoning_effort
                .first()
                .map_or_else(|| "off".to_owned(), Clone::clone),
            key_url: entry.key_url.clone(),
            price_input_per_million_usd: None,
            price_output_per_million_usd: None,
            fallback: None,
            ..self.cleanup.clone()
        })
    }

    /// The speech section for the fallback, when one is set (R-25): its provider, model and
    /// catalogue endpoint.
    pub fn speech_fallback(&self) -> Option<Speech> {
        let f = self.speech.fallback.as_ref()?;
        let entry = self.provider(&f.provider)?;
        Some(Speech {
            provider: f.provider.clone(),
            model: f.model.clone(),
            endpoint: entry.endpoint.clone(),
            key_url: entry.key_url.clone(),
            price_per_hour_usd: None,
            free_credit_usd: entry.free_credit_usd,
            fallback: None,
            // One preference for both: a Speechmatics fallback expects the same languages.
            english_and_spanish_only: self.speech.english_and_spanish_only,
        })
    }

    /// Every provider dictation can send to, fallbacks included, in the order the Privacy
    /// section lists them (R-29). `commands` is the model that runs voice commands, the held
    /// [`CommandsChoice`]'s task (spec 1037, R-12a): core reads no key.
    pub fn destinations(&self, commands: &ResolvedTask) -> Vec<Destination> {
        let name = |id: &str| {
            self.provider(id)
                .map_or_else(|| id.to_owned(), |p| p.name.clone())
        };
        let mut out = Vec::new();
        let roles = [
            (
                Role::Speech,
                &self.speech.provider,
                &self.speech.model,
                &self.speech.endpoint,
                self.speech_fallback()
                    .map(|s| (s.provider, s.model, s.endpoint)),
            ),
            (
                Role::Cleanup,
                &self.cleanup.provider,
                &self.cleanup.model,
                &self.cleanup.endpoint,
                self.cleanup_fallback()
                    .map(|c| (c.provider, c.model, c.endpoint)),
            ),
        ];
        // Spec 27 (R-30): commands send to their own model too; a failing one falls back to the
        // cleanup fallback, listed above.
        let commands = Some((
            Role::Commands,
            &commands.provider,
            &commands.model,
            &commands.endpoint,
            None,
        ));
        for (role, provider, model, endpoint, fallback) in roles.into_iter().chain(commands) {
            out.push(Destination {
                role,
                name: name(provider),
                model: model.clone(),
                fallback_for: None,
                on_this_mac: on_this_mac(endpoint),
            });
            if let Some((f_provider, f_model, f_endpoint)) = fallback {
                out.push(Destination {
                    role,
                    name: name(&f_provider),
                    model: f_model,
                    fallback_for: Some(name(provider)),
                    on_this_mac: on_this_mac(&f_endpoint),
                });
            }
        }
        out
    }

    /// A provider in the catalogue.
    pub fn provider(&self, id: &str) -> Option<&ProviderEntry> {
        self.providers.get(id)
    }

    /// The keychain entry that holds `provider`'s key: its own, or the one it shares (D-2).
    pub fn key_account<'a>(&'a self, provider: &'a str) -> &'a str {
        self.provider(provider)
            .and_then(|p| p.key_from.as_deref())
            .unwrap_or(provider)
    }

    /// The providers that can fill `role`, in menu order: the recommended one first, then by
    /// each entry's `order`, then by name (R-7).
    pub fn providers_for(&self, role: Role) -> impl Iterator<Item = (&str, &ProviderEntry)> {
        let recommended = Config::recommended(role).0;
        let mut fitting: Vec<(&str, &ProviderEntry)> = self
            .providers
            .iter()
            .filter(|(_, entry)| entry.roles.contains(&role))
            .map(|(id, entry)| (id.as_str(), entry))
            .collect();
        fitting.sort_by_key(|(id, entry)| (*id != recommended, entry.order, *id));
        fitting.into_iter()
    }

    /// The recommended provider and model for `role`: the default file's (R-6, R-10).
    pub fn recommended(role: Role) -> (&'static str, &'static str) {
        let d = defaults();
        match role {
            Role::Speech => (&d.speech.provider, &d.speech.model),
            Role::Cleanup => (&d.cleanup.provider, &d.cleanup.model),
            Role::Commands => {
                let m = &d.models[DEFAULT_MODEL];
                (
                    m.provider.as_deref().unwrap_or_default(),
                    m.model.as_deref().unwrap_or_default(),
                )
            }
        }
    }

    /// The speech model in use: the catalogue's entry, or a bare one for a model typed by hand,
    /// with an older file's price over it (R-4).
    pub fn speech_model(&self) -> ModelEntry {
        let mut model = self.catalogue_model(&self.speech.provider, &self.speech.model);
        if let Some(price) = self.speech.price_per_hour_usd {
            model.price_per_hour_usd = Some(price);
        }
        model
    }

    /// The cleanup model in use, like [`Config::speech_model`].
    pub fn cleanup_model(&self) -> ModelEntry {
        let c = &self.cleanup;
        let mut model = self.catalogue_model(&c.provider, &c.model);
        if let Some(price) = c.price_input_per_million_usd {
            model.price_input_per_million_usd = Some(price);
        }
        if let Some(price) = c.price_output_per_million_usd {
            model.price_output_per_million_usd = Some(price);
        }
        model
    }

    /// The joined command score of `model` at reasoning `level`, when one was measured
    /// (spec 1037, R-13, AC-2). A score applies only at the level it was measured at.
    pub fn command_score(&self, provider: &str, model: &str, level: &str) -> Option<&CommandScore> {
        self.provider(provider)?
            .models
            .iter()
            .find(|m| m.id == model)?
            .commands
            .iter()
            .find(|s| s.split == providers::JOINED && s.reasoning == level)
    }

    pub(super) fn catalogue_model(&self, provider: &str, model: &str) -> ModelEntry {
        self.provider(provider)
            .and_then(|entry| entry.models.iter().find(|m| m.id == model))
            .cloned()
            .unwrap_or_else(|| ModelEntry::named(model))
    }

    /// Fills each role's endpoint, key page and credit from its catalogue entry where the file
    /// does not set them (R-4). Runs after validation, so every role's provider exists.
    fn resolve_from_catalogue(&mut self) {
        if let Some(entry) = self.providers.get(&self.speech.provider) {
            let s = &mut self.speech;
            if s.endpoint.is_empty() {
                s.endpoint.clone_from(&entry.endpoint);
            }
            if s.key_url.is_none() {
                s.key_url.clone_from(&entry.key_url);
            }
            if s.free_credit_usd.is_none() {
                s.free_credit_usd = entry.free_credit_usd;
            }
        }
        if let Some(entry) = self.providers.get(&self.cleanup.provider) {
            let c = &mut self.cleanup;
            if c.endpoint.is_empty() {
                c.endpoint.clone_from(&entry.endpoint);
            }
            if c.key_url.is_none() {
                c.key_url.clone_from(&entry.key_url);
            }
        }
    }
}

#[cfg(test)]
mod cost {
    use super::*;

    /// #327: what noting unknown keys adds to reading the file, against a plain parse of the
    /// same text. `Config::parse` runs at launch and when the file changes. Ignored by default:
    ///   cargo test --release -p hyperme-core --lib -- --ignored --nocapture noting_cost
    #[test]
    #[ignore = "a measurement: run with --release -- --ignored --nocapture"]
    fn noting_cost() {
        const RUNS: u32 = 2000;
        let text = format!("{DEFAULT_CONFIG}\n[gardening]\nmodel = \"x\"\n");
        let time = |f: &dyn Fn()| {
            for _ in 0..100 {
                f();
            }
            let start = std::time::Instant::now();
            for _ in 0..RUNS {
                f();
            }
            start.elapsed().as_nanos() as f64 / f64::from(RUNS) / 1000.0
        };
        let noting = time(&|| {
            let _: (Config, Vec<String>) = from_toml_noting(&text).unwrap();
        });
        let plain = time(&|| {
            let _: Config = toml::from_str(&text).unwrap();
        });
        let full = time(&|| {
            Config::parse(&text, Path::new("config.toml")).unwrap();
        });
        println!(
            "deserialize with noting {noting:.1} µs, plain {plain:.1} µs; whole Config::parse {full:.1} µs"
        );
    }
}
