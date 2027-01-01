//! `[models]`: the default model of every task, each task's override, and the move of an older
//! file's `[commands]` and `[answers]` models into it (specs/560-provider-layer, R-20 to R-22,
//! R-32 to R-34).

use super::*;

impl Config {
    /// Whether `task` resolves whole to what it would use with no model of its own: that provider,
    /// model, level and endpoint (R-51).
    pub fn uses_default_model(&self, task: Task) -> bool {
        let (own, without) = (self.task(task), self.without_its_own(task));
        own.provider == without.provider
            && own.model == without.model
            && own.reasoning == without.reasoning
            && own.endpoint == without.endpoint
    }

    /// The agent's model, or `None` when Hyper may not work things out: the switch is off (spec
    /// 922, R-48), `[models.agent]` names no model, or the one it names has not passed the run at
    /// that level (R-7), calls no tools, or has no price to stop it by (R-47).
    pub fn agent(&self) -> Option<AgentModel> {
        self.agent_model().filter(|_| self.commands.work_it_out)
    }

    /// "Let Hyper work things out" is on and no model can run it: the card for words not
    /// understood names the setting (spec 922, R-7).
    pub fn agent_needs_model(&self) -> bool {
        self.commands.work_it_out && self.agent_model().is_none()
    }

    /// What Settings and Privacy say of "Let Hyper work things out" (spec 922, R-4, R-7, R-18),
    /// on or off. `scored`: the Commands model has a measured score, without which no new request
    /// reaches the agent (R-4); a chat it started still does. `key_ready`: whether a provider can
    /// be used now.
    pub fn agent_view(&self, scored: bool, key_ready: impl FnOnce(&str) -> bool) -> AgentView {
        let nothing = |why: String| AgentView {
            provider_name: String::new(),
            model: String::new(),
            on_this_mac: false,
            why_not: Some(format!("It does nothing yet: {why}")),
        };
        let Some(AgentModel { task, .. }) = self.agent_model() else {
            return nothing("no model that passed HyperMe's test is set for it.".to_owned());
        };
        let name = self
            .provider(&task.provider)
            .map_or_else(|| task.provider.clone(), |p| p.name.clone());
        if !key_ready(&task.provider) {
            return nothing(format!("HyperMe has no key for {name}."));
        }
        let why_not = (!scored).then(|| {
            let mut why = "New requests do not reach it: HyperMe has not measured your voice \
                           commands model. Pick another in Advanced."
                .to_owned();
            if self.commands.work_it_out {
                why.push_str(&format!(" Chats it already started still use {name}."));
            }
            why
        });
        AgentView {
            on_this_mac: on_this_mac(&task.endpoint),
            provider_name: name,
            model: task.model,
            why_not,
        }
    }

    /// The model `[models.agent]` names, when it is fit, whatever the switch says.
    fn agent_model(&self) -> Option<AgentModel> {
        let named = self.models.get(Task::Agent.key())?;
        named.provider.as_ref().and(named.model.as_ref())?;
        let task = self.task(Task::Agent);
        let model = self.listed_model(&task.provider, &task.model)?;
        let level = task.reasoning.as_deref().unwrap_or_default();
        let fit = model.tools && model.agent.iter().any(|fit| fit.reasoning == level);
        let prices = crate::cost::TokenPrices::of(model).filter(|_| fit)?;
        Some(AgentModel { task, prices })
    }

    /// The provider, model, endpoint and reasoning level `task` uses (R-20 to R-21c): its
    /// override when it names a provider and model, else what it takes without one.
    pub fn task(&self, task: Task) -> ResolvedTask {
        let without = self.without_its_own(task);
        match self.models.get(task.key()) {
            Some(o) if o.provider.is_some() || o.model.is_some() => {
                // R-21a refuses one without the other; a hand-built config takes the default's.
                let provider = o.provider.clone().unwrap_or(without.provider);
                ResolvedTask {
                    // R-21c: never the default's endpoint.
                    endpoint: self.endpoint_of(&provider, o.endpoint.as_deref()),
                    provider,
                    model: o.model.clone().unwrap_or(without.model),
                    // R-21b: no level of its own sends none, so the provider decides (R-11c).
                    reasoning: o.reasoning.clone(),
                    section: task.section(),
                }
            }
            // An override with only a level sets the level of the default model.
            Some(o) if o.reasoning.is_some() => ResolvedTask {
                reasoning: o.reasoning.clone(),
                section: task.section(),
                ..without
            },
            _ => without,
        }
    }

    /// What `task` uses when it has no override: `[models.default]`, else the default file's; for
    /// the notes of a meeting, cleanup's (spec 1293, R-27).
    pub(crate) fn without_its_own(&self, task: Task) -> ResolvedTask {
        if task == Task::MeetingNotes {
            let c = &self.cleanup;
            // Cleanup's word for no level is `off`, and a model may not take it as a level.
            let level = Some(c.reasoning_effort.clone());
            let taken = |l: &String| match self.listed_model(&c.provider, &c.model) {
                Some(model) => model.takes(l),
                None => l != "off" && REASONING_LEVELS.contains(&l.as_str()),
            };
            return ResolvedTask {
                provider: c.provider.clone(),
                model: c.model.clone(),
                endpoint: self.endpoint_of(&c.provider, Some(&c.endpoint)),
                reasoning: level.filter(taken),
                section: "cleanup".to_owned(),
            };
        }
        let default = self.default_model();
        let provider = default.provider.clone().unwrap_or_default();
        ResolvedTask {
            endpoint: self.endpoint_of(&provider, default.endpoint.as_deref()),
            provider,
            model: default.model.clone().unwrap_or_default(),
            reasoning: default.reasoning.clone(),
            section: format!("{MODELS}.{DEFAULT_MODEL}"),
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

    /// What `task` sends for reasoning on its provider's protocol (R-11 to R-11c).
    pub fn task_wire(&self, task: Task) -> ReasoningWire {
        self.wire_of(&self.task(task))
    }

    /// The same, for a task already resolved.
    pub fn wire_of(&self, t: &ResolvedTask) -> ReasoningWire {
        let protocol = self
            .provider(&t.provider)
            .map_or(Protocol::OpenaiChat, |p| p.protocol);
        reasoning_wire(
            protocol,
            self.listed_model(&t.provider, &t.model),
            t.reasoning.as_deref(),
        )
    }

    /// The catalogue's entry for a model, when it lists the model.
    pub fn listed_model(&self, provider: &str, model: &str) -> Option<&ModelEntry> {
        self.provider(provider)?
            .models
            .iter()
            .find(|m| m.id == model)
    }

    /// `level` when the catalogue model takes it, else its first level, or none when it lists
    /// none; a model the catalogue does not list keeps `level` (R-12, R-26).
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

    pub(super) fn endpoint_of(&self, provider: &str, set: Option<&str>) -> String {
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
    /// Old efforts no level of the model sends, dropped, as log lines (R-32).
    dropped: Vec<String>,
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
    let mut dropped = Vec::new();
    let mut resolve = |section: &str, old: &Legacy| {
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
        let reasoning = match reasoning_for(own, &provider, &renamed, &model, &effort) {
            Outcome::Level(level) => level,
            Outcome::Dropped => {
                dropped.push(format!(
                    "{section}.reasoning_effort dropped: {model} takes no level {effort}"
                ));
                None
            }
        };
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
    let (a, a_endpoint) = resolve("answers", answers);
    let (c, c_endpoint) = resolve("commands", commands);
    let same = c.provider == a.provider
        && c.model == a.model
        && c_endpoint.trim_end_matches('/') == a_endpoint.trim_end_matches('/')
        && c.reasoning == a.reasoning;
    // A section the file does not set reports nothing it did not hold.
    dropped.retain(|line| {
        (line.starts_with("answers.") && answers.effort.is_some())
            || (line.starts_with("commands.") && commands.effort.is_some() && !same)
    });
    Plan {
        // Any answers key, not only provider or model: an answers effort or endpoint of its own
        // would otherwise be lost.
        default: answers.is_set().then_some(a),
        commands: (!same).then_some(c),
        dropped,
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

/// The reasoning an older build sent for `effort` on `provider`, the provider's id then;
/// `None` for Claude through Anthropic's compatibility layer, which ignored it and never
/// thought.
fn old_wire(
    own: &BTreeMap<String, ProviderEntry>,
    provider: &str,
    effort: &str,
) -> Option<ReasoningWire> {
    // The protocols of the built-in entries before spec 560; a user's own entry kept its own.
    let protocol = match own.get(provider) {
        Some(e) => Some(e.protocol),
        None => match provider {
            "anthropic-messages" => Some(Protocol::AnthropicMessages),
            "openai-responses" => Some(Protocol::OpenaiResponses),
            "anthropic" => return None,
            "openai" => Some(Protocol::OpenaiChat),
            other => built_in_providers().get(other).map(|e| e.protocol),
        },
    };
    Some(match (protocol, effort) {
        (Some(Protocol::AnthropicMessages), "off") => ReasoningWire::Disabled,
        (Some(Protocol::AnthropicMessages), "between-tools") => ReasoningWire::BetweenTools,
        (Some(Protocol::AnthropicMessages), level) => ReasoningWire::Adaptive(level.to_owned()),
        (_, "off") => ReasoningWire::Omit,
        (_, word) => ReasoningWire::Effort(word.to_owned()),
    })
}

/// What an old effort becomes.
enum Outcome {
    /// This level, or none.
    Level(Option<String>),
    /// No level the model takes sends it, so the old effort goes (R-32, logged): a file that
    /// loaded before always loads.
    Dropped,
}

/// The shared word that sends what `effort` sent (R-32): the first level the model takes whose
/// request is the same ([`reasoning_wire`]); none when the old request had no field (R-11c);
/// `off` for Claude through the compatibility layer, which never thought; the word itself when
/// the model takes it; else dropped, and logged, so a file that loaded before still loads.
fn reasoning_for(
    own: &BTreeMap<String, ProviderEntry>,
    old_provider: &str,
    provider: &str,
    model: &str,
    effort: &str,
) -> Outcome {
    let old = old_wire(own, old_provider, effort);
    let Some(entry) = entry(own, provider) else {
        return Outcome::Level(Some(effort.to_owned()));
    };
    let listed = entry.models.iter().find(|m| m.id == model);
    let levels: Vec<&str> = match listed {
        Some(m) => m.reasoning.iter().map(String::as_str).collect(),
        None => REASONING_LEVELS.to_vec(),
    };
    if let Some(level) = levels
        .iter()
        .find(|level| Some(reasoning_wire(entry.protocol, listed, Some(level))) == old)
    {
        return Outcome::Level(Some((*level).to_owned()));
    }
    match old {
        Some(ReasoningWire::Omit) => Outcome::Level(None),
        None => Outcome::Level(levels.contains(&"off").then(|| "off".to_owned())),
        Some(_) if levels.contains(&effort) => Outcome::Level(Some(effort.to_owned())),
        Some(_) => Outcome::Dropped,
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
    // The file's own line ending and trailing blank lines stay as they are.
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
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
    let mut added = Vec::new();
    for (key, model, from) in [
        (DEFAULT_MODEL, &plan.default, "[answers]"),
        (Task::Commands.key(), &plan.commands, "[commands]"),
    ] {
        let Some(model) = model else { continue };
        added.push(String::new());
        added.push(format!("# Moved here from {from} by HyperMe (spec 560)."));
        added.push(format!("[{MODELS}.{key}]"));
        for (name, value) in [
            ("provider", &model.provider),
            ("model", &model.model),
            ("endpoint", &model.endpoint),
            ("reasoning", &model.reasoning),
        ] {
            if let Some(value) = value {
                added.push(format!("{name} = {}", quoted(value)));
            }
        }
    }
    if !added.is_empty() {
        // After the last line with something on it, so trailing blank lines stay last.
        let at = lines
            .iter()
            .rposition(|l| !l.trim().is_empty())
            .map_or(0, |i| i + 1);
        lines.splice(at..at, added);
    }
    let mut out = lines.join(eol);
    out.push_str(eol);
    let mut moved = moved;
    moved.extend(plan.dropped);
    // Written at start without `ConfigFile::rewrite`: a line of a string over several lines that
    // was commented out here leaves the rest of it as settings (specs/507-check-it, R-10).
    if Config::parse(&out, path)?.deep_runs != config.deep_runs {
        return Err(ConfigError::Parse {
            path: path.to_owned(),
            message: "the move to [models] would change deep tasks".to_owned(),
        });
    }
    Ok(Some(Migration { text: out, moved }))
}
