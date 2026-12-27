//! Checks on a parsed config: values in range, providers that exist and fill their role, and no
//! secrets in the file. Errors name the key, and the file and line where they can.

use super::*;

impl Config {
    pub(super) fn validate(&self, path: &Path) -> Result<(), ConfigError> {
        let invalid = |key: &str, message: String| {
            Err(ConfigError::Invalid {
                path: path.to_owned(),
                key: key.to_owned(),
                message,
            })
        };
        let range = |key: &str, value: u64, min: u64, max: u64| {
            if (min..=max).contains(&value) {
                Ok(())
            } else {
                invalid(key, format!("is {value}: it must be from {min} to {max}"))
            }
        };
        let named = |key: &str, value: &str| {
            if value.trim().is_empty() {
                invalid(key, "is empty".to_owned())
            } else {
                Ok(())
            }
        };
        let scheme = |key, value: &str, schemes: &[&str]| {
            if schemes
                .iter()
                .any(|s| value.starts_with(&format!("{s}://")))
            {
                Ok(())
            } else {
                invalid(
                    key,
                    format!(
                        "is {value:?}: it must start with {}://",
                        schemes.join(":// or ")
                    ),
                )
            }
        };

        let d = &self.dictation;
        if let Some(command) = &d.command_hotkey {
            if hotkeys_overlap(command, &d.hotkey) {
                invalid(
                    "dictation.command_hotkey",
                    "overlaps dictation.hotkey, so both would start: choose a key that shares no \
                     key with it, or leave it out"
                        .to_owned(),
                )?;
            }
            if is_system_shortcut(command) {
                invalid(
                    "dictation.command_hotkey",
                    "is a macOS or app shortcut (such as ⌘Space, ⌘Tab or ⌘C): choose another"
                        .to_owned(),
                )?;
            }
        }
        // Spec 391, AC-17: a quick-sheet shortcut the user set must share no key with the
        // dictation key or the command key, and must not be a macOS shortcut.
        if let Some(super::SheetHotkey::Key(sheet)) = &d.sheet_hotkey {
            let pressed_alone = !matches!(
                sheet,
                super::Hotkey::Chord { modifiers, .. }
                    if modifiers.iter().any(|m| matches!(
                        m,
                        super::Modifier::Cmd | super::Modifier::Ctrl | super::Modifier::Option
                    ))
            );
            if pressed_alone {
                invalid(
                    "dictation.sheet_hotkey",
                    "must be a chord with cmd, ctrl or option, such as \"ctrl+option+space\": \
                     the shortcut is pressed, so a held key or shift alone would fire while typing"
                        .to_owned(),
                )?;
            }
            if let Some(what) = d.sheet_shortcut_clash() {
                invalid(
                    "dictation.sheet_hotkey",
                    format!(
                        "overlaps the {what}, so both would start: choose a chord that shares \
                         no key with it"
                    ),
                )?;
            }
            if is_system_shortcut(sheet) || switches_input_source(sheet) {
                invalid(
                    "dictation.sheet_hotkey",
                    "is a macOS or app shortcut (such as ⌘Space, ⌘Tab, ⌘C, or ⌃⌥Space for the \
                     next input source): choose another"
                        .to_owned(),
                )?;
            }
        }
        range("dictation.min_hold_ms", d.min_hold_ms, 50, 2000)?;
        range("dictation.max_length_s", d.max_length_s, 5, 600)?;
        range("dictation.double_tap_ms", d.double_tap_ms, 100, 1000)?;
        range(
            "dictation.short_dictation_words",
            d.short_dictation_words.into(),
            0,
            50,
        )?;
        range(
            "dictation.dictionary_prompt_cap",
            d.dictionary_prompt_cap.into(),
            10,
            1000,
        )?;
        range(
            "dictation.talking_minutes_per_day",
            d.talking_minutes_per_day.into(),
            1,
            600,
        )?;

        for (id, entry) in &self.providers {
            if let Some(from) = &entry.key_from
                && (from == id || !self.providers.contains_key(from))
            {
                invalid(
                    &format!("providers.{id}.key_from"),
                    format!("is {from:?}: it must name another provider in the catalogue"),
                )?;
            }
        }

        let s = &self.speech;
        let speech = self.role_provider(Role::Speech, "speech.provider", &s.provider, path)?;
        named("speech.model", &s.model)?;
        if let Some(f) = &s.fallback {
            self.role_provider(Role::Speech, "speech.fallback", &f.provider, path)?;
            named("speech.fallback", &f.model)?;
        }
        if !s.endpoint.is_empty() {
            scheme("speech.endpoint", &s.endpoint, speech.protocol.schemes())?;
        }

        let c = &self.cleanup;
        let cleanup = self.role_provider(Role::Cleanup, "cleanup.provider", &c.provider, path)?;
        named("cleanup.model", &c.model)?;
        if let Some(f) = &c.fallback {
            self.role_provider(Role::Cleanup, "cleanup.fallback", &f.provider, path)?;
            named("cleanup.fallback", &f.model)?;
        }
        if !c.endpoint.is_empty() {
            scheme("cleanup.endpoint", &c.endpoint, cleanup.protocol.schemes())?;
        }
        named("cleanup.reasoning_effort", &c.reasoning_effort)?;
        if let Some(prompt) = &c.prompt {
            named("cleanup.prompt", prompt)?;
        }
        range("cleanup.deadline_ms", c.deadline_ms, 100, 10_000)?;

        if let Some(url) = &s.key_url {
            scheme("speech.key_url", url, &["https"])?;
        }
        if let Some(url) = &c.key_url {
            scheme("cleanup.key_url", url, &["https"])?;
        }
        let not_negative = |key, value: Option<f64>| match value {
            Some(v) if !(v.is_finite() && v >= 0.0) => {
                invalid(key, format!("is {v}: it must be 0 or more"))
            }
            _ => Ok(()),
        };
        not_negative("speech.price_per_hour_usd", s.price_per_hour_usd)?;
        not_negative("speech.free_credit_usd", s.free_credit_usd)?;
        not_negative(
            "cleanup.price_input_per_million_usd",
            c.price_input_per_million_usd,
        )?;
        not_negative(
            "cleanup.price_output_per_million_usd",
            c.price_output_per_million_usd,
        )?;
        not_negative(
            "cleanup.estimate_dictations_per_hour",
            c.estimate_dictations_per_hour,
        )?;
        not_negative("cleanup.estimate_input_tokens", c.estimate_input_tokens)?;
        not_negative("cleanup.estimate_output_tokens", c.estimate_output_tokens)?;

        let h = &self.history;
        if let Retention::Days(days) = h.retention_days {
            range("history.retention_days", days.into(), 1, 3650)?;
        }
        range("history.size_limit_mb", h.size_limit_mb, 10, 1_000_000)?;
        if let Retention::Days(days) = h.chats_retention_days {
            range("history.chats_retention_days", days.into(), 1, 3650)?;
        }

        let t = &self.tasks;
        let time_of = |key, value: &str| match clock_time(value) {
            Some(time) => Ok(time),
            None => invalid(
                key,
                format!("is {value:?}: write a time as \"HH:MM\", such as \"04:00\""),
            )
            .map(|()| Time::MIDNIGHT),
        };
        time_of("tasks.day_start", &t.day_start)?;
        let from = time_of("tasks.morning_from", &t.morning_from)?;
        let latest = time_of("tasks.morning_latest", &t.morning_latest)?;
        if latest <= from {
            invalid(
                "tasks.morning_latest",
                format!(
                    "is {:?}: it must be later than tasks.morning_from ({:?})",
                    t.morning_latest, t.morning_from
                ),
            )?;
        }
        if t.workdays.is_empty() {
            invalid(
                "tasks.workdays",
                "is empty: name at least one day".to_owned(),
            )?;
        }
        for name in &t.workdays {
            if weekday(name).is_none() {
                invalid(
                    "tasks.workdays",
                    format!("has {name:?}: write mon, tue, wed, thu, fri, sat or sun"),
                )?;
            }
        }
        range("tasks.stale_after", t.stale_after.into(), 1, 30)?;

        if let Err(message) = self.commands.day.check() {
            invalid("commands.day", message)?;
        }
        self.validate_models(path)?;
        let m = &self.commands;
        range("commands.deadline_ms", m.deadline_ms, 500, 20_000)?;
        // R-27: only a built-in tool can be switched off here, and never `just_dictation`, which
        // keeps every command one step from plain text (R-8a, R-23).
        for name in &m.off {
            if !crate::commands::tools::SWITCHABLE.contains(&name.as_str()) {
                invalid(
                    "commands.off",
                    format!(
                        "has {name:?}: the tools that can be turned off are {}",
                        crate::commands::tools::SWITCHABLE.join(", ")
                    ),
                )?;
            }
        }
        let a = &self.answers;
        range("answers.deadline_ms", a.deadline_ms, 1000, 30_000)?;
        let projects = &self.deep_runs.projects;
        if projects.len() > MOST_PROJECTS {
            invalid(
                "deep_runs.projects",
                format!("holds {}: at most {MOST_PROJECTS}", projects.len()),
            )?;
        }
        for (i, project) in projects.iter().enumerate() {
            let key = |field: &str| format!("deep_runs.projects.{i}.{field}");
            named(&key("name"), &project.name)?;
            named(&key("model"), &project.model)?;
            if projects[..i].iter().any(|other| other.name == project.name) {
                invalid(&key("name"), "is the name of another project".to_owned())?;
            }
            if project.agent != CLAUDE_CODE {
                invalid(
                    &key("agent"),
                    format!("is {:?}: only {CLAUDE_CODE:?} for now", project.agent),
                )?;
            }
            for (field, paths) in [
                ("folders", &project.folders),
                ("mcp_config", &project.mcp_config),
            ] {
                let whole = |path: &String| path.starts_with('/') || path.starts_with("~/");
                if !paths.iter().all(whole) || (field == "folders" && paths.is_empty()) {
                    invalid(
                        &key(field),
                        "must hold whole paths, from / or ~/".to_owned(),
                    )?;
                }
            }
            if !(project.budget_usd > 0.0 && project.budget_usd <= 20.0) {
                invalid(
                    &key("budget_usd"),
                    format!("is {}: more than 0 and at most 20", project.budget_usd),
                )?;
            }
            range(&key("max_turns"), project.max_turns.into(), 1, 200)?;
            range(&key("time_limit_min"), project.time_limit_min.into(), 1, 60)?;
        }
        let mut commands = HashSet::new();
        for row in &self.commands.keywords {
            let name = row.command.trim();
            if name.is_empty() {
                invalid(
                    "commands.keywords",
                    "has a row without a command".to_owned(),
                )?;
            }
            if !commands.insert(name) {
                invalid(
                    "commands.keywords",
                    format!("has the command {name:?} twice"),
                )?;
            }
            if row.words.iter().all(|w| w.trim().is_empty()) {
                invalid("commands.keywords", format!("{name:?} has no words"))?;
            }
            if row.tools.iter().all(|t| t.trim().is_empty()) {
                invalid("commands.keywords", format!("{name:?} has no tools"))?;
            }
            if row.description.trim().is_empty() {
                invalid("commands.keywords", format!("{name:?} has no description"))?;
            }
        }
        let e = &self.edit;
        range("edit.max_words", e.max_words, 1, 20_000)?;
        range("edit.deadline_ms", e.deadline_ms, 500, 60_000)?;
        range(
            "edit.deadline_ms_per_100_words",
            e.deadline_ms_per_100_words,
            0,
            60_000,
        )?;
        range(
            "edit.deadline_max_ms",
            e.deadline_max_ms,
            e.deadline_ms,
            120_000,
        )?;
        range("edit.copy_wait_ms", e.copy_wait_ms, 20, 1000)?;

        for server in &self.connectors.custom {
            if let Err(message) = server.check() {
                invalid("connectors.custom", message)?;
            }
        }
        let mut accounts = HashSet::new();
        for account in &self.connectors.accounts {
            if let Err(message) = account.check() {
                invalid("connectors.accounts", message)?;
            }
            if !accounts.insert((&account.connector, &account.label)) {
                invalid(
                    "connectors.accounts",
                    format!("has {}:{} twice", account.connector, account.label),
                )?;
            }
        }
        Ok(())
    }
}

impl Config {
    /// `[models]` (spec 560): each section names a provider and model together (R-21a), and
    /// each task's model is one that can do tasks (R-19), calls tools for commands (spec 27,
    /// R-25), and takes the level asked (R-12, R-13).
    fn validate_models(&self, path: &Path) -> Result<(), ConfigError> {
        let invalid = |key: String, message: String| {
            Err(ConfigError::Invalid {
                path: path.to_owned(),
                key: self.key_in_file(key),
                message,
            })
        };
        for (name, section) in &self.models {
            let at = format!("{MODELS}.{name}");
            match (&section.provider, &section.model) {
                (Some(_), None) | (None, Some(_)) => invalid(
                    at.clone(),
                    "names a provider without a model or a model without a provider: name both, \
                     or neither to use the default model"
                        .to_owned(),
                )?,
                (None, None) if name == DEFAULT_MODEL => invalid(
                    at.clone(),
                    "needs a provider and a model: the model every task uses".to_owned(),
                )?,
                (None, None) if section.endpoint.is_some() => invalid(
                    format!("{at}.endpoint"),
                    "is set without a provider: name the provider and model it is for".to_owned(),
                )?,
                _ => {}
            }
            if let Some(reasoning) = &section.reasoning
                && !REASONING_LEVELS.contains(&reasoning.as_str())
            {
                invalid(
                    format!("{at}.reasoning"),
                    format!(
                        "is {reasoning:?}: write one of {}",
                        REASONING_LEVELS.join(", ")
                    ),
                )?;
            }
        }
        // The agent's only when it is set: it never takes the default (spec 922, R-45).
        let agent = self
            .models
            .contains_key(Task::Agent.key())
            .then_some(Task::Agent);
        for task in Task::ALL.into_iter().chain(agent) {
            let t = self.task(task);
            let key = |field: &str| format!("{}.{field}", t.section);
            // Commands and the agent call tools, so they need a provider that does tasks. Chat and email ask
            // in words, as `[answers]` did on any cleanup provider (the server on this Mac, one
            // added in Settings), so either role will do.
            let calls_tools = matches!(task, Task::Commands | Task::Agent);
            let fits = |entry: &ProviderEntry| {
                entry.roles.contains(&Role::Commands)
                    || (!calls_tools && entry.roles.contains(&Role::Cleanup))
            };
            let entry = match self.providers.get(&t.provider) {
                Some(entry) if fits(entry) => entry,
                found => {
                    let fitting = self
                        .providers
                        .iter()
                        .filter(|(_, e)| fits(e))
                        .map(|(id, _)| id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let why = if found.is_some() {
                        "which cannot do tasks"
                    } else {
                        "which is not in the catalogue"
                    };
                    return invalid(
                        key("provider"),
                        format!(
                            "is {:?}, {why}: providers for tasks are {fitting}",
                            t.provider
                        ),
                    );
                }
            };
            if t.model.trim().is_empty() {
                invalid(key("model"), "is empty".to_owned())?;
            }
            let schemes = entry.protocol.schemes();
            if !schemes
                .iter()
                .any(|s| t.endpoint.starts_with(&format!("{s}://")))
            {
                invalid(
                    key("endpoint"),
                    format!(
                        "is {:?}: it must start with {}://",
                        t.endpoint,
                        schemes.join(":// or ")
                    ),
                )?;
            }
            let listed = entry.models.iter().find(|m| m.id == t.model);
            // R-25: a model the catalogue lists as not calling tools cannot run commands. A model
            // it does not list is the user's to test (Settings says so).
            if calls_tools
                && let Some(model) = listed
                && !model.tools
            {
                invalid(
                    key("model"),
                    format!(
                        "is {:?}, which does not call tools: pick one that does in Settings → Advanced",
                        t.model
                    ),
                )?;
            }
            // R-13: a catalogue model takes only the levels it lists; one it does not list takes
            // any shared word (R-12).
            if let (Some(reasoning), Some(model)) = (&t.reasoning, listed)
                && !model.takes(reasoning)
            {
                let takes = if model.reasoning.is_empty() {
                    "takes no reasoning level: leave reasoning out".to_owned()
                } else {
                    format!("takes {}", model.reasoning.join(", "))
                };
                invalid(
                    key("reasoning"),
                    format!(
                        "is {reasoning:?}, which {} does not take: it {takes}",
                        t.model
                    ),
                )?;
            }
        }
        Ok(())
    }

    /// A `[models]` key as the user's file writes it: an older file's `[commands] provider`
    /// when `models` was derived from it (spec 560, R-33c).
    fn key_in_file(&self, key: String) -> String {
        if !self.legacy_models {
            return key;
        }
        let Some(rest) = key.strip_prefix(&format!("{MODELS}.")) else {
            return key;
        };
        let (section, field) = rest.split_once('.').unwrap_or((rest, ""));
        let section = match section {
            DEFAULT_MODEL => "answers",
            other => other,
        };
        let field = match field {
            "reasoning" => "reasoning_effort",
            other => other,
        };
        format!("[{section}] {field}")
    }

    /// The catalogue entry a role names, which must exist and fill that role (R-3, R-7).
    fn role_provider(
        &self,
        role: Role,
        key: &'static str,
        id: &str,
        path: &Path,
    ) -> Result<&ProviderEntry, ConfigError> {
        let invalid = |message| ConfigError::Invalid {
            path: path.to_owned(),
            key: key.to_owned(),
            message,
        };
        let fitting = || {
            self.providers_for(role)
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self.providers.get(id) {
            Some(entry) if entry.roles.contains(&role) => Ok(entry),
            Some(_) => Err(invalid(format!(
                "is {id:?}, which cannot do {}: providers that can are {}",
                role.section(),
                fitting()
            ))),
            None => Err(invalid(format!(
                "is {id:?}, which is not in the catalogue: providers for {} are {}",
                role.section(),
                fitting()
            ))),
        }
    }
}

/// Checks one catalogue entry: names, endpoint scheme for its protocol, roles its protocol can
/// fill, and prices of 0 or more. Keys name the entry, such as `providers.groq.endpoint`.
pub(super) fn validate_provider(
    id: &str,
    entry: &ProviderEntry,
    path: &Path,
) -> Result<(), ConfigError> {
    let invalid = |key: String, message: String| {
        Err(ConfigError::Invalid {
            path: path.to_owned(),
            key,
            message,
        })
    };
    let key = |field: &str| format!("providers.{id}.{field}");
    for model in &entry.models {
        for score in model
            .commands
            .iter()
            .filter(|s| s.split != super::providers::JOINED)
        {
            tracing::warn!(
                provider = id,
                model = %model.id,
                split = %score.split,
                "a command score with a split this build does not read is ignored"
            );
        }
    }
    if entry.name.trim().is_empty() {
        return invalid(key("name"), "is empty".to_owned());
    }
    let schemes = entry.protocol.schemes();
    if !schemes
        .iter()
        .any(|s| entry.endpoint.starts_with(&format!("{s}://")))
    {
        return invalid(
            key("endpoint"),
            format!(
                "is {:?}: a {} endpoint must start with {}://",
                entry.endpoint,
                entry.protocol.name(),
                schemes.join(":// or ")
            ),
        );
    }
    let secure = format!("{}://", "https");
    if let Some(url) = &entry.key_url
        && !url.starts_with(&secure)
    {
        return invalid(
            key("key_url"),
            format!("is {url:?}: it must start with {secure}"),
        );
    }
    if entry.roles.is_empty() {
        return invalid(key("roles"), "is empty: name at least one role".to_owned());
    }
    for role in &entry.roles {
        if !entry.protocol.roles().contains(role) {
            return invalid(
                key("roles"),
                format!(
                    "has {:?}, which the {} protocol cannot do",
                    role.section(),
                    entry.protocol.name()
                ),
            );
        }
    }
    let not_negative = |field: &str, value: Option<f64>| match value {
        Some(v) if !(v.is_finite() && v >= 0.0) => {
            invalid(field.to_owned(), format!("is {v}: it must be 0 or more"))
        }
        _ => Ok(()),
    };
    not_negative(&key("free_credit_usd"), entry.free_credit_usd)?;
    for model in &entry.models {
        if model.id.trim().is_empty() {
            return invalid(key("models"), "has a model with an empty id".to_owned());
        }
        let field = |name: &str| key(&format!("models.{}.{name}", model.id));
        not_negative(&field("price_per_hour_usd"), model.price_per_hour_usd)?;
        not_negative(
            &field("price_input_per_million_usd"),
            model.price_input_per_million_usd,
        )?;
        not_negative(
            &field("price_output_per_million_usd"),
            model.price_output_per_million_usd,
        )?;
        not_negative(
            &field("price_cached_per_million_usd"),
            model.price_cached_per_million_usd,
        )?;
        not_negative(
            &field("price_cache_write_per_million_usd"),
            model.price_cache_write_per_million_usd,
        )?;
    }
    Ok(())
}

/// R-26: fails on the first key-like field anywhere in the file.
pub(super) fn reject_secrets(
    table: &toml::Table,
    prefix: &str,
    text: &str,
    path: &Path,
) -> Result<(), ConfigError> {
    for (name, value) in table {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        if looks_like_secret(name) {
            return Err(ConfigError::Secret {
                path: path.to_owned(),
                key,
                line: line_of_key(text, name),
            });
        }
        if let toml::Value::Table(inner) = value {
            reject_secrets(inner, &key, text, path)?;
        }
    }
    Ok(())
}

/// The 1-based line and full name of the first key-like key set in `text`, read line by line
/// so it works on text that is not valid TOML: `api_key = ...`, `cleanup.token=...`,
/// `"secret" = ...`. Comments are skipped; section headers set the prefix.
pub(super) fn find_secret_line(text: &str) -> Option<(usize, String)> {
    let mut section = String::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_start_matches('[');
            section = header
                .split(']')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key: String = key
            .chars()
            .filter(|c| !matches!(c, '"' | '\'') && !c.is_whitespace())
            .collect();
        if key.rsplit('.').next().is_some_and(looks_like_secret) {
            let full = if section.is_empty() {
                key
            } else {
                format!("{section}.{key}")
            };
            return Some((index + 1, full));
        }
    }
    None
}

/// `api_key`, `key`, `groq_key`, `token`, `secret`, `password` and the like. Not `hotkey`.
pub(crate) fn looks_like_secret(name: &str) -> bool {
    let name = name.to_lowercase();
    ["key", "apikey", "token", "secret", "password", "passwd"]
        .iter()
        .any(|word| {
            name == *word
                || name.ends_with(&format!("_{word}"))
                || name.ends_with(&format!("-{word}"))
        })
}

/// The 1-based line where `name = ...` is set, for the error message.
fn line_of_key(text: &str, name: &str) -> Option<usize> {
    text.lines()
        .position(|line| {
            line.trim_start()
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
        .map(|index| index + 1)
}

/// Whether two hotkeys would both fire on one press (spec 27, R-26; review of PR 361): the same
/// key, a modifier key that a chord of the other holds (Fn in `fn+space`, Right Option in a chord
/// with Option), or two chords on one key where one's modifiers are all in the other's.
pub fn hotkeys_overlap(a: &super::Hotkey, b: &super::Hotkey) -> bool {
    use super::{Hotkey, Modifier};
    let holds = |chord: &Hotkey, modifier: Modifier| matches!(chord, Hotkey::Chord { modifiers, .. } if modifiers.contains(&modifier));
    match (a, b) {
        _ if a == b => true,
        (Hotkey::Fn, chord) | (chord, Hotkey::Fn) => holds(chord, Modifier::Fn),
        (Hotkey::RightOption, chord) | (chord, Hotkey::RightOption) => {
            holds(chord, Modifier::Option)
        }
        (
            Hotkey::Chord {
                modifiers: ma,
                key: ka,
            },
            Hotkey::Chord {
                modifiers: mb,
                key: kb,
            },
        ) => ka == kb && (ma.iter().all(|m| mb.contains(m)) || mb.iter().all(|m| ma.contains(m))),
    }
}

/// ⌃Space and ⌃⌥Space: macOS's previous and next input source, with two or more keyboard layouts
/// (owner, 4 December 2026, spec 391 QS-4). Refused for the quick-sheet shortcut, which is new;
/// a command key set to one before is left as it is, so its config still loads.
pub fn switches_input_source(hotkey: &super::Hotkey) -> bool {
    use super::{Hotkey, Modifier};
    matches!(hotkey, Hotkey::Chord { modifiers, key }
        if key == "space"
            && modifiers.contains(&Modifier::Ctrl)
            && modifiers.iter().all(|m| matches!(m, Modifier::Ctrl | Modifier::Option)))
}

/// Shortcuts macOS or every app already use, which a command key must not take (review of
/// PR 361): ⌘ with Space, Tab, the edit keys and the window keys, ⌃Space (the input source),
/// ⌘⇧ with the screenshot keys, ⌥⌘Esc (Force Quit) and ⌃⌘Q (lock).
pub fn is_system_shortcut(hotkey: &super::Hotkey) -> bool {
    use super::{Hotkey, Modifier};
    let Hotkey::Chord { modifiers, key } = hotkey else {
        return false;
    };
    let only = |want: &[Modifier]| {
        modifiers.len() == want.len() && want.iter().all(|m| modifiers.contains(m))
    };
    let key = key.as_str();
    (only(&[Modifier::Cmd])
        && matches!(
            key,
            "space"
                | "tab"
                | "c"
                | "v"
                | "x"
                | "z"
                | "a"
                | "s"
                | "q"
                | "w"
                | "h"
                | "m"
                | "n"
                | "t"
                | "o"
                | "p"
                | "f"
                | "comma"
        ))
        || (only(&[Modifier::Ctrl]) && key == "space")
        || (only(&[Modifier::Cmd, Modifier::Shift]) && matches!(key, "z" | "3" | "4" | "5"))
        || (only(&[Modifier::Cmd, Modifier::Option]) && matches!(key, "escape" | "esc"))
        || (only(&[Modifier::Cmd, Modifier::Ctrl]) && key == "q")
}
