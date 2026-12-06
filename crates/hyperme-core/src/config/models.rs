//! `[models]`: the default model of every task, each task's override, and the move of an older
//! file's `[commands]` and `[answers]` models into it (specs/560-provider-layer, R-20 to R-22,
//! R-32 to R-34).

use super::*;

impl Config {
    /// The provider, model, endpoint and reasoning level `task` uses (R-20 to R-21c): its
    /// override when it names a provider and model, else `[models.default]`, else the default
    /// file's.
    pub fn task(&self, task: Task) -> ResolvedTask {
        let default = self.default_model();
        let d_provider = default.provider.clone().unwrap_or_default();
        let d_model = default.model.clone().unwrap_or_default();
        let over = self.models.get(task.key());
        match over {
            Some(o) if o.provider.is_some() || o.model.is_some() => {
                // R-21a refuses one without the other; a hand-built config takes the default's.
                let provider = o.provider.clone().unwrap_or(d_provider);
                let model = o.model.clone().unwrap_or(d_model);
                // R-21b: no level of its own takes the default's where the model has it.
                let reasoning = o.reasoning.clone().or_else(|| {
                    self.fitting_level(&provider, &model, default.reasoning.as_deref())
                });
                ResolvedTask {
                    // R-21c: never the default's endpoint.
                    endpoint: self.endpoint_of(&provider, o.endpoint.as_deref()),
                    provider,
                    model,
                    reasoning,
                    section: task.section(),
                }
            }
            // An override with only a level sets the level of the default model.
            _ => {
                let own = over.and_then(|o| o.reasoning.clone());
                ResolvedTask {
                    endpoint: self.endpoint_of(&d_provider, default.endpoint.as_deref()),
                    section: if own.is_some() {
                        task.section()
                    } else {
                        format!("{MODELS}.{DEFAULT_MODEL}")
                    },
                    reasoning: own.or_else(|| default.reasoning.clone()),
                    provider: d_provider,
                    model: d_model,
                }
            }
        }
    }

    /// `task` with another model of the same provider, as Switch model picks (R-26): it keeps
    /// the level when the new model takes it, else gets the model's first.
    pub fn task_with_model(&self, task: Task, model: &str) -> ResolvedTask {
        let current = self.task(task);
        ResolvedTask {
            reasoning: self.fitting_level(&current.provider, model, current.reasoning.as_deref()),
            model: model.to_owned(),
            ..current
        }
    }

    /// The catalogue's entry for a model, when it lists the model.
    pub fn listed_model(&self, provider: &str, model: &str) -> Option<&ModelEntry> {
        self.provider(provider)?
            .models
            .iter()
            .find(|m| m.id == model)
    }

    /// `level` when the catalogue model takes it, else its first level, or none when it lists
    /// none; a model the catalogue does not list keeps `level` (R-12, R-21b, R-26).
    pub(super) fn fitting_level(
        &self,
        provider: &str,
        model: &str,
        level: Option<&str>,
    ) -> Option<String> {
        match self.listed_model(provider, model) {
            Some(m) => match level {
                Some(l) if m.reasoning.iter().any(|x| x == l) => Some(l.to_owned()),
                _ => m.reasoning.first().cloned(),
            },
            None => level.map(str::to_owned),
        }
    }

    fn endpoint_of(&self, provider: &str, set: Option<&str>) -> String {
        match set.map(str::trim).filter(|e| !e.is_empty()) {
            Some(endpoint) => endpoint.to_owned(),
            None => self
                .provider(provider)
                .map(|p| p.endpoint.clone())
                .unwrap_or_default(),
        }
    }

    fn default_model(&self) -> &TaskModel {
        self.models
            .get(DEFAULT_MODEL)
            .unwrap_or_else(|| &defaults().models[DEFAULT_MODEL])
    }

    /// The older file's model keys under `[commands]` and `[answers]`, dotted (R-32).
    pub(super) fn legacy_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for (section, old) in [
            ("commands", Legacy::commands(&self.commands)),
            ("answers", Legacy::answers(&self.answers)),
        ] {
            for (name, value) in old.fields() {
                if value.is_some() {
                    keys.push(format!("{section}.{name}"));
                }
            }
        }
        keys
    }
}

/// An older file's model for one task.
#[derive(Debug, Clone, Default)]
struct Legacy {
    provider: Option<String>,
    model: Option<String>,
    endpoint: Option<String>,
    effort: Option<String>,
}

impl Legacy {
    fn commands(c: &Commands) -> Self {
        Legacy {
            provider: c.provider.clone(),
            model: c.model.clone(),
            endpoint: c.endpoint.clone(),
            effort: c.reasoning_effort.clone(),
        }
    }

    fn answers(a: &Answers) -> Self {
        Legacy {
            provider: a.provider.clone(),
            model: a.model.clone(),
            endpoint: a.endpoint.clone(),
            effort: a.reasoning_effort.clone(),
        }
    }

    fn fields(&self) -> [(&'static str, &Option<String>); 4] {
        [
            ("provider", &self.provider),
            ("model", &self.model),
            ("endpoint", &self.endpoint),
            ("reasoning_effort", &self.effort),
        ]
    }

    fn is_set(&self) -> bool {
        self.fields().iter().any(|(_, v)| v.is_some())
    }
}

/// What an older file's models become: `[models.default]` and `[models.commands]`, each only
/// when it is needed (R-32).
#[derive(Debug, Default)]
struct Plan {
    default: Option<TaskModel>,
    commands: Option<TaskModel>,
}

/// The `[models]` of an older file that has none, in memory, by the migration's rules (R-33c):
/// a file the migration could not write still sends what it sent. `config.providers` holds only
/// the user's own entries here.
pub(super) fn derive(config: &Config) -> BTreeMap<String, TaskModel> {
    let plan = plan(
        &config.providers,
        &Legacy::commands(&config.commands),
        &Legacy::answers(&config.answers),
    );
    let mut models = BTreeMap::new();
    if let Some(default) = plan.default {
        models.insert(DEFAULT_MODEL.to_owned(), default);
    }
    if let Some(commands) = plan.commands {
        models.insert(Task::Commands.key().to_owned(), commands);
    }
    models
}

/// The rules of R-32, comparing resolved values: a key the file leaves out takes the default
/// file's, whose `[models.default]` holds what its `[commands]` and `[answers]` held.
fn plan(own: &BTreeMap<String, ProviderEntry>, commands: &Legacy, answers: &Legacy) -> Plan {
    let base = &defaults().models[DEFAULT_MODEL];
    let resolve = |old: &Legacy| {
        let provider = old
            .provider
            .clone()
            .or_else(|| base.provider.clone())
            .unwrap_or_default();
        let model = old
            .model
            .clone()
            .or_else(|| base.model.clone())
            .unwrap_or_default();
        let effort = old
            .effort
            .clone()
            .or_else(|| base.reasoning.clone())
            .unwrap_or_else(|| "off".to_owned());
        let renamed = renamed(own, &provider);
        let reasoning = reasoning_for(own, &provider, &renamed, &model, &effort);
        let endpoint = old
            .endpoint
            .clone()
            .or_else(|| entry(own, &renamed).map(|e| e.endpoint.clone()))
            .unwrap_or_default();
        let written = TaskModel {
            provider: Some(renamed),
            model: Some(model),
            endpoint: old.endpoint.clone(),
            reasoning,
        };
        (written, endpoint)
    };
    let (a, a_endpoint) = resolve(answers);
    let (c, c_endpoint) = resolve(commands);
    let same = c.provider == a.provider
        && c.model == a.model
        && c_endpoint.trim_end_matches('/') == a_endpoint.trim_end_matches('/')
        && c.reasoning == a.reasoning;
    Plan {
        // Any answers key, not only provider or model: an answers effort or endpoint of its own
        // would otherwise be lost.
        default: answers.is_set().then_some(a),
        commands: (!same).then_some(c),
    }
}

/// A catalogue entry as the user's file sees it: their own first (spec 96, R-4).
fn entry<'a>(own: &'a BTreeMap<String, ProviderEntry>, id: &str) -> Option<&'a ProviderEntry> {
    own.get(id).or_else(|| built_in_providers().get(id))
}

/// PR 548's entries, merged into `openai` and `anthropic` (R-30). A user's own entry of that
/// name keeps its references (R-34).
const RENAMED: [(&str, &str); 2] = [
    ("openai-responses", "openai"),
    ("anthropic-messages", "anthropic"),
];

fn renamed(own: &BTreeMap<String, ProviderEntry>, provider: &str) -> String {
    RENAMED
        .iter()
        .find(|(old, _)| *old == provider && !own.contains_key(*old))
        .map_or(provider, |(_, new)| new)
        .to_owned()
}

/// What a request carried for reasoning, whatever the field is called, so an old request and a
/// new one can be compared across a change of protocol (R-32: "where the level means the
/// same").
#[derive(Debug, PartialEq, Eq)]
enum Wire {
    /// No reasoning field: the provider's default.
    Omit,
    /// OpenAI's word, as `reasoning_effort` or `reasoning.effort`.
    Effort(String),
    /// Anthropic's `thinking: {type: "disabled"}`.
    Disabled,
    /// Anthropic's `thinking: {type: "between_tools"}`.
    BetweenTools,
    /// Anthropic's adaptive thinking at this effort.
    Adaptive(String),
    /// Anthropic's OpenAI compatibility layer, which ignored the effort: no thinking.
    NoThinking,
}

/// The reasoning an older build sent for `effort` on `provider`, the provider's id then.
fn old_wire(own: &BTreeMap<String, ProviderEntry>, provider: &str, effort: &str) -> Wire {
    // The protocols of the built-in entries before spec 560; a user's own entry kept its own.
    let protocol = match own.get(provider) {
        Some(e) => Some(e.protocol),
        None => match provider {
            "anthropic-messages" => Some(Protocol::AnthropicMessages),
            "openai-responses" => Some(Protocol::OpenaiResponses),
            "anthropic" => return Wire::NoThinking,
            "openai" => Some(Protocol::OpenaiChat),
            other => built_in_providers().get(other).map(|e| e.protocol),
        },
    };
    match (protocol, effort) {
        (Some(Protocol::AnthropicMessages), "off") => Wire::Disabled,
        (Some(Protocol::AnthropicMessages), "between-tools") => Wire::BetweenTools,
        (Some(Protocol::AnthropicMessages), level) => Wire::Adaptive(level.to_owned()),
        (_, "off") => Wire::Omit,
        (_, word) => Wire::Effort(word.to_owned()),
    }
}

/// What a task sends for the shared word `level` on `protocol` with this model (R-11 to
/// R-11b).
fn new_wire(protocol: Protocol, model: Option<&ModelEntry>, level: &str) -> Wire {
    let off = model.and_then(|m| m.reasoning_off.as_deref());
    match (protocol, level) {
        (Protocol::AnthropicMessages, "off") if off == Some("between_tools") => Wire::BetweenTools,
        (Protocol::AnthropicMessages, "off") => Wire::Disabled,
        (Protocol::AnthropicMessages, level) => Wire::Adaptive(level.to_owned()),
        (Protocol::OpenaiResponses, "off") if off == Some("none") => Wire::Effort("none".into()),
        (Protocol::OpenaiResponses | Protocol::OpenaiChat, "off") => {
            off.map_or(Wire::Omit, |v| Wire::Effort(v.to_owned()))
        }
        (Protocol::OpenaiResponses | Protocol::OpenaiChat, level) => Wire::Effort(level.to_owned()),
        _ => Wire::Omit,
    }
}

/// The shared word that sends what `effort` sent (R-32): the first level the model takes whose
/// request is the same; none when the old request had no field (R-11c); `off` for Claude
/// through the compatibility layer, which never thought; else the word kept, when the model
/// takes it.
fn reasoning_for(
    own: &BTreeMap<String, ProviderEntry>,
    old_provider: &str,
    provider: &str,
    model: &str,
    effort: &str,
) -> Option<String> {
    let old = old_wire(own, old_provider, effort);
    let entry = entry(own, provider)?;
    let listed = entry.models.iter().find(|m| m.id == model);
    let levels: Vec<&str> = match listed {
        Some(m) => m.reasoning.iter().map(String::as_str).collect(),
        None => REASONING_LEVELS.to_vec(),
    };
    if let Some(level) = levels
        .iter()
        .find(|level| new_wire(entry.protocol, listed, level) == old)
    {
        return Some((*level).to_owned());
    }
    match old {
        Wire::Omit => None,
        Wire::NoThinking => levels.contains(&"off").then(|| "off".to_owned()),
        _ => levels.contains(&effort).then(|| effort.to_owned()),
    }
}

/// The result of [`migrate_models`]: the new text, and the dotted keys it moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    pub text: String,
    pub moved: Vec<String>,
}

/// Moves an older `config.toml`'s models from `[commands]` and `[answers]` to `[models]`
/// (R-32 to R-34), as a text edit that keeps every comment and line: the old keys are commented
/// out under a line saying where they went, and `[models.default]` and `[models.commands]` are
/// added at the end when needed. `Ok(None)` when there is nothing to move: no old keys, or
/// `[models]` already there (R-33a, R-33b). An error, and nothing to write, when the file
/// cannot be read as a config (R-33c). The result is checked like the file itself.
pub fn migrate_models(text: &str) -> Result<Option<Migration>, ConfigError> {
    let path = Path::new("config.toml");
    let config = Config::parse(text, path)?;
    let table: toml::Table = toml::from_str(text).map_err(|e| ConfigError::Parse {
        path: path.to_owned(),
        message: e.to_string(),
    })?;
    let moved = config.legacy_keys();
    if table.contains_key(MODELS) || moved.is_empty() {
        return Ok(None);
    }
    let own: BTreeMap<String, ProviderEntry> = table
        .get("providers")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|t| t.keys())
        .filter_map(|id| Some((id.clone(), config.provider(id)?.clone())))
        .collect();
    let plan = plan(
        &own,
        &Legacy::commands(&config.commands),
        &Legacy::answers(&config.answers),
    );
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let notes = [
        (
            "answers",
            if plan.default.is_some() {
                "# Moved to [models.default] by HyperMe (spec 560)."
            } else {
                "# Moved by HyperMe (spec 560): questions use the default model in [models]."
            },
        ),
        (
            "commands",
            if plan.commands.is_some() {
                "# Moved to [models.commands] by HyperMe (spec 560)."
            } else {
                "# Moved by HyperMe (spec 560): commands use the default model in [models]."
            },
        ),
    ];
    for (section, note) in notes {
        let Some((start, end)) = section_body(&lines, section) else {
            continue;
        };
        let mut first = None;
        for (at, line) in lines.iter_mut().enumerate().take(end).skip(start) {
            if ["provider", "model", "endpoint", "reasoning_effort"]
                .iter()
                .any(|key| sets(line, key))
            {
                *line = format!("# {}", line.trim_start());
                first.get_or_insert(at);
            }
        }
        if let Some(at) = first {
            lines.insert(at, note.to_owned());
        }
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    for (key, model, from) in [
        (DEFAULT_MODEL, &plan.default, "[answers]"),
        (Task::Commands.key(), &plan.commands, "[commands]"),
    ] {
        let Some(model) = model else { continue };
        lines.push(String::new());
        lines.push(format!("# Moved here from {from} by HyperMe (spec 560)."));
        lines.push(format!("[{MODELS}.{key}]"));
        for (name, value) in [
            ("provider", &model.provider),
            ("model", &model.model),
            ("endpoint", &model.endpoint),
            ("reasoning", &model.reasoning),
        ] {
            if let Some(value) = value {
                lines.push(format!("{name} = {}", quoted(value)));
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    Config::parse(&out, path)?;
    Ok(Some(Migration { text: out, moved }))
}
