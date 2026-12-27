//! Edits to the config's text, line by line, so the user's comments and layout survive: one
//! value, a provider choice, a fallback, a reset, or a new provider. Each result is parsed
//! before it is returned.

use super::*;

/// Sets one value in config text, as the Settings window does, keeping every other line and
/// comment. `value` is a TOML value (`2000`, `"right_option"`, `true`). A key that is commented
/// out in the file (`# dictionary = ...`) is switched on. The result is validated like the file
/// itself, so an out-of-range value, an unknown key or a key-like field (R-26) is refused and
/// nothing changes.
/// Turns an optional setting off by commenting out the line that sets it, such as the command
/// key (spec 27, R-26). Nothing changes when no line sets it. The result is validated.
pub fn clear_value(text: &str, section: &str, key: &str) -> Result<String, ConfigError> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some((start, end)) = section_body(&lines, section) {
        for line in &mut lines[start..end] {
            if sets(line, key) {
                *line = format!("# {}", line.trim_start());
            }
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Config::parse(&out, Path::new("config.toml"))?;
    Ok(out)
}

pub fn set_value(text: &str, section: &str, key: &str, value: &str) -> Result<String, ConfigError> {
    let out = put_value(text, section, key, value)?;
    // Deep tasks are turned on only after a check of Claude Code (specs/507-check-it, R-10), by
    // `set_deep_runs`: whatever else would change that section is refused, however it is asked.
    let deep_runs = |text: &str| {
        let table = text.parse::<toml::Table>().ok();
        table.and_then(|table| table.get("deep_runs").cloned())
    };
    if deep_runs(text) != deep_runs(&out) {
        return Err(ConfigError::Parse {
            path: "config.toml".into(),
            message: format!("{section}.{key} is not a setting to write here"),
        });
    }
    Ok(out)
}

pub(super) fn put_value(
    text: &str,
    section: &str,
    key: &str,
    value: &str,
) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let full = format!("{section}.{key}");
    if looks_like_secret(key) {
        return Err(ConfigError::Secret {
            path: path.to_owned(),
            key: full,
            line: None,
        });
    }
    let unknown = |what: String| ConfigError::Parse {
        path: path.to_owned(),
        message: what,
    };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = format!("[{section}]");
    // A section added after the file was written (`[tasks]`): it goes at the end, and the
    // parse below refuses a section that is not one at all.
    if !lines.iter().any(|l| is_header(l, section)) {
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        lines.extend([String::new(), header.clone()]);
    }
    let start = lines
        .iter()
        .position(|l| is_header(l, section))
        .ok_or_else(|| unknown(format!("there is no [{section}] section")))?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |i| start + 1 + i);
    let sets_key = |line: &str| {
        line.trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    };
    let index = lines[start + 1..end]
        .iter()
        .position(|l| sets_key(l))
        .or_else(|| {
            lines[start + 1..end]
                .iter()
                .position(|l| l.trim_start().strip_prefix('#').is_some_and(sets_key))
        })
        .map(|i| start + 1 + i);
    match index {
        Some(index) => lines[index] = format!("{key} = {value}"),
        // A setting added after the file was written (#221): it goes at the end of its section,
        // and the parse below refuses a key that is not a setting at all.
        None => {
            let last = lines[start..end]
                .iter()
                .rposition(|l| !l.trim().is_empty())
                .map_or(start, |i| start + i);
            lines.insert(last + 1, format!("{key} = {value}"));
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    let config = Config::parse(&out, path)?;
    // #327: a file may hold keys this build does not know, but Settings never writes one: a
    // key it sets that comes back unknown is refused, as before.
    if config
        .unknown_keys()
        .iter()
        .any(|u| u.key == full || u.key == section)
    {
        return Err(unknown(format!("{full} is not a setting")));
    }
    Ok(out)
}

/// The keys an older file may set in a role's section that belong to its provider: they are
/// commented out when the role changes provider (R-4).
const PROVIDER_OVERRIDES: &[&str] = &[
    "endpoint",
    "key_url",
    "price_per_hour_usd",
    "price_input_per_million_usd",
    "price_output_per_million_usd",
    "free_credit_usd",
];

/// A TOML string, quoted and escaped.
pub(super) fn quoted(value: &str) -> String {
    toml::Value::String(value.to_owned()).to_string()
}

/// The body of `[section]`: the first line after the header and the line after the last.
pub(super) fn section_body(lines: &[String], section: &str) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| is_header(l, section))? + 1;
    let end = lines[start..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |i| start + i);
    Some((start, end))
}

/// Whether `line` is the `[section]` header, with any spaces and trailing comment
/// (`[commands]  # mine`).
fn is_header(line: &str, section: &str) -> bool {
    let line = line.split_once('#').map_or(line, |(before, _)| before);
    line.trim() == format!("[{section}]")
}

/// Whether `line` sets `key`, as `key = ...`.
pub(super) fn sets(line: &str, key: &str) -> bool {
    line.trim_start()
        .strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

/// Sets `key = value` in the section body: the line that sets it, else a commented-out one,
/// else a new line after the header.
fn put(lines: &mut Vec<String>, (start, end): (usize, usize), key: &str, value: String) {
    let line = format!("{key} = {value}");
    let body = &lines[start..end];
    let found = body.iter().position(|l| sets(l, key)).or_else(|| {
        body.iter().position(|l| {
            l.trim_start()
                .strip_prefix('#')
                .is_some_and(|r| sets(r, key))
        })
    });
    match found {
        Some(i) => lines[start + i] = line,
        None => lines.insert(start, line),
    }
}

fn joined(lines: &[String], like: &str) -> String {
    let mut out = lines.join("\n");
    if like.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Sets a role's provider and model in one write, as Settings does when the user picks them
/// (R-8). Keeps every other line and comment. When the provider changes, an older file's
/// endpoint, key page and prices for the old provider are commented out. Cleanup's reasoning
/// effort becomes one the model takes: on the same provider the current one if it may, else the
/// model's first (the catalogue lists the fastest first), or "off" when the catalogue lists none
/// for it or does not know the model on another provider.
/// The result is validated like the file itself, so a provider that cannot fill the role is
/// refused and nothing changes.
pub fn choose_provider(
    text: &str,
    role: Role,
    provider: &str,
    model: &str,
) -> Result<String, ConfigError> {
    choose(text, role, provider, model, false, None)
}

fn choose(
    text: &str,
    role: Role,
    provider: &str,
    model: &str,
    clear_overrides: bool,
    effort: Option<&str>,
) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    if role == Role::Commands {
        // Spec 560, R-51: the Commands row edits the commands task's own model.
        let config = Config::parse(text, path)?;
        let current = config.task(Task::Commands);
        // No level stays none (the provider decides); a level stays when the new model takes
        // it, else becomes the model's first.
        let level = match (effort, current.reasoning.as_deref()) {
            (Some(level), _) => Some(level.to_owned()),
            (None, None) => None,
            (None, Some(level)) => config.fitting_level(provider, model, Some(level)),
        };
        return choose_task_model(text, Task::Commands, provider, model, level.as_deref());
    }
    let config = Config::parse(text, path)?;
    let (current, current_effort) = match role {
        Role::Speech => (&config.speech.provider, None),
        Role::Cleanup => (
            &config.cleanup.provider,
            Some(config.cleanup.reasoning_effort.as_str()),
        ),
        Role::Commands => unreachable!("handled above"),
    };
    let same_provider = current == provider;
    let section = role.section();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let range = section_body(&lines, section).ok_or_else(|| ConfigError::Parse {
        path: path.to_owned(),
        message: format!("there is no [{section}] section"),
    })?;
    if clear_overrides || !same_provider {
        for line in &mut lines[range.0..range.1] {
            if PROVIDER_OVERRIDES.iter().any(|key| sets(line, key)) {
                *line = format!("# {}", line.trim_start());
            }
        }
    }
    put(&mut lines, range, "provider", quoted(provider));
    put(&mut lines, range, "model", quoted(model));
    if let Some(current_effort) = current_effort {
        let listed = config
            .provider(provider)
            .and_then(|p| p.models.iter().find(|m| m.id == model))
            .map(|m| &m.reasoning_effort);
        let chosen = match (effort, listed) {
            (Some(effort), _) => effort.to_owned(),
            (None, Some(values)) if same_provider && values.iter().any(|v| v == current_effort) => {
                current_effort.to_owned()
            }
            (None, Some(values)) => values.first().map_or("off", String::as_str).to_owned(),
            (None, None) if same_provider => current_effort.to_owned(),
            (None, None) => "off".to_owned(),
        };
        put(&mut lines, range, "reasoning_effort", quoted(&chosen));
    }
    let out = joined(&lines, text);
    Config::parse(&out, path)?;
    Ok(out)
}

/// Sets a task's own model, `[models.<task>]`, to `provider`, `model` and `reasoning` (an
/// override without a level sends none, so the provider decides: R-21b), adding the section at
/// the end
/// when the file has none (spec 560, R-51). A change of provider comments out the section's
/// endpoint. The result is validated, so a provider or level the model cannot take is refused
/// and nothing changes.
pub fn choose_task_model(
    text: &str,
    task: Task,
    provider: &str,
    model: &str,
    reasoning: Option<&str>,
) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let section = task.section();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let found = section_body(&lines, &section);
    match found {
        Some(range) => {
            let config = Config::parse(text, path)?;
            let current = config
                .models
                .get(task.key())
                .and_then(|m| m.provider.clone());
            for line in &mut lines[range.0..range.1] {
                let stale = sets(line, "endpoint") && current.as_deref() != Some(provider);
                if stale || (reasoning.is_none() && sets(line, "reasoning")) {
                    *line = format!("# {}", line.trim_start());
                }
            }
            // The section's bounds again before each, since a new line moves its end.
            let mut set = |key: &str, value: &str| {
                if let Some(range) = section_body(&lines, &section) {
                    put(&mut lines, range, key, quoted(value));
                }
            };
            if let Some(level) = reasoning {
                set("reasoning", level);
            }
            set("model", model);
            set("provider", provider);
        }
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            lines.extend([
                String::new(),
                format!("[{section}]"),
                format!("provider = {}", quoted(provider)),
                format!("model = {}", quoted(model)),
            ]);
            if let Some(level) = reasoning {
                lines.push(format!("reasoning = {}", quoted(level)));
            }
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') || found.is_none() {
        out.push('\n');
    }
    Config::parse(&out, path)?;
    drop_if_default(out, task)
}

/// `text` without `[models.<task>]` when that task's own model is the default's whole: its
/// provider, model, level and endpoint (spec 560, R-51). The task then uses the default, as it
/// did with the section, and the file says so. Never for voice commands: there a missing
/// section means Automatic, so a pick of the default stays a pick (spec 1037, R-11).
fn drop_if_default(text: String, task: Task) -> Result<String, ConfigError> {
    if task == Task::Commands
        || !Config::parse(&text, Path::new("config.toml"))?.uses_default_model(task)
    {
        return Ok(text);
    }
    remove_task_section(text, task)
}

/// `text` without `[models.<task>]` and the settings under it, set or commented out.
fn remove_task_section(text: String, task: Task) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let Some((start, end)) = section_body(&lines, &task.section()) else {
        return Ok(text);
    };
    // The section ends at the first blank line or commented header after its last setting: a
    // block uncommented in place is followed by commented ones that belong to what comes next
    // (issue #636).
    let last = (start..end)
        .rev()
        .find(|&i| setting(&lines[i]))
        .unwrap_or(start);
    let end = (last + 1..end)
        .find(|&i| {
            let line = lines[i].trim();
            line.is_empty()
                || line
                    .strip_prefix('#')
                    .is_some_and(|r| r.trim_start().starts_with('['))
        })
        .unwrap_or(end);
    // The header, and the settings under it, set or commented out; other comments stay, as they
    // may speak of what follows.
    let kept: Vec<String> = lines
        .drain(start - 1..end)
        .skip(1)
        .filter(|line| {
            let line = line.trim();
            let line = line.strip_prefix('#').map_or(line, str::trim_start);
            !line.is_empty() && !line.split_once('=').is_some_and(|(key, _)| bare_key(key))
        })
        .collect();
    lines.splice(start - 1..start - 1, kept);
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let out = joined(&lines, &text);
    Config::parse(&out, path)?;
    Ok(out)
}

/// Whether `line` sets a bare key, not commented out.
fn setting(line: &str) -> bool {
    let line = line.trim();
    !line.starts_with('#') && line.split_once('=').is_some_and(|(key, _)| bare_key(key))
}

/// Whether `key` is a TOML bare key, as a setting's line starts with one.
fn bare_key(key: &str) -> bool {
    let key = key.trim();
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Sets the reasoning level of the model `task` uses, as Settings' effort menu does: in its own
/// section, which is added with the model it uses now when the file has none (spec 560, R-51).
pub fn set_task_reasoning(text: &str, task: Task, reasoning: &str) -> Result<String, ConfigError> {
    let config = Config::parse(text, Path::new("config.toml"))?;
    let current = config.task(task);
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let out = choose_task_model(
        text,
        task,
        &current.provider,
        &current.model,
        Some(reasoning),
    )?;
    // A new section keeps the endpoint the task used, which it would not take from the default
    // (R-21c).
    let catalogue = config
        .provider(&current.provider)
        .map(|p| p.endpoint.as_str());
    if section_body(&lines, &task.section()).is_none()
        && catalogue != Some(current.endpoint.as_str())
    {
        let out = set_value(
            &out,
            &task.section(),
            "endpoint",
            &quoted(&current.endpoint),
        )?;
        return drop_if_default(out, task);
    }
    Ok(out)
}

/// Clears the reasoning level of the model `task` uses, as Settings' "Provider default" does:
/// its own section then sends none, so the provider decides (spec 560, R-11c, R-51).
pub fn clear_task_reasoning(text: &str, task: Task) -> Result<String, ConfigError> {
    let current = Config::parse(text, Path::new("config.toml"))?.task(task);
    choose_task_model(text, task, &current.provider, &current.model, None)
}

/// Sets the Commands row's level, or clears it for "Provider default" (`None`), on the model
/// Settings shows: `shown` is the held choice (spec 1037, R-11, R-12a). Under Automatic there is
/// no section, so the shown model is written as a pick at that level; otherwise the row's own
/// model keeps it, as [`set_task_reasoning`] and [`clear_task_reasoning`] do.
pub fn set_commands_level(
    text: &str,
    shown: &CommandsChoice,
    level: Option<&str>,
) -> Result<String, ConfigError> {
    let task = Task::Commands;
    if shown.how == How::Automatic
        && !Config::parse(text, Path::new("config.toml"))?
            .models
            .contains_key(task.key())
    {
        return choose_task_model(text, task, &shown.task.provider, &shown.task.model, level);
    }
    match level {
        Some(level) => set_task_reasoning(text, task, level),
        None => clear_task_reasoning(text, task),
    }
}

/// Puts the Commands model back to Automatic, as Advanced's menu does: no `[models.commands]`
/// (spec 1037, R-11).
pub fn set_commands_automatic(text: &str) -> Result<String, ConfigError> {
    remove_task_section(text.to_owned(), Task::Commands)
}

/// Sets or clears a role's fallback (R-24a: Settings calls this only after the fallback's Test
/// passed). Keeps every other line; the result is validated, so a provider that cannot fill
/// the role is refused and nothing changes.
pub fn set_fallback(
    text: &str,
    role: Role,
    choice: Option<(&str, &str)>,
) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let section = role.section();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let range = section_body(&lines, section).ok_or_else(|| ConfigError::Parse {
        path: path.to_owned(),
        message: format!("there is no [{section}] section"),
    })?;
    match choice {
        Some((provider, model)) => put(
            &mut lines,
            range,
            "fallback",
            format!(
                "{{ provider = {}, model = {} }}",
                quoted(provider),
                quoted(model)
            ),
        ),
        None => {
            let (start, end) = range;
            let kept: Vec<String> = lines[start..end]
                .iter()
                .filter(|l| !sets(l, "fallback"))
                .cloned()
                .collect();
            lines.splice(start..end, kept);
        }
    }
    let out = joined(&lines, text);
    Config::parse(&out, path)?;
    Ok(out)
}

/// Puts every role back to the recommended provider and model, with the recommended reasoning
/// effort and no endpoint or price overrides (R-10). Keys live in the keychain and providers the
/// user added stay in the file.
pub fn reset_to_recommended(text: &str) -> Result<String, ConfigError> {
    let (provider, model) = Config::recommended(Role::Speech);
    let text = choose(text, Role::Speech, provider, model, true, None)?;
    let (provider, model) = Config::recommended(Role::Cleanup);
    let effort = defaults().cleanup.reasoning_effort.as_str();
    let text = choose(&text, Role::Cleanup, provider, model, true, Some(effort))?;
    // Spec 1037, R-11: the Commands row goes back to Automatic, which has no section.
    remove_task_section(text, Task::Commands)
}

/// Adds a cleanup provider at `endpoint` speaking the OpenAI-compatible protocol, as Settings'
/// "Add a custom endpoint…" does (design.md, "Settings page"; R-5). The entry is appended to the
/// user's file under a name made from `name` and not yet taken. Returns the new text and that
/// name. The result is validated, so a bad address is refused and nothing changes.
pub fn add_provider(
    text: &str,
    name: &str,
    endpoint: &str,
) -> Result<(String, String), ConfigError> {
    let path = Path::new("config.toml");
    let invalid = |key: &str, message: &str| ConfigError::Invalid {
        path: path.to_owned(),
        key: key.to_owned(),
        message: message.to_owned(),
    };
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid("name", "is empty"));
    }
    let config = Config::parse(text, path)?;
    let mut slug = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let base = match slug.trim_end_matches('-') {
        "" => "custom".to_owned(),
        s => s.to_owned(),
    };
    let id = (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|id| config.provider(id).is_none())
        .expect("some name is free");
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "\n# Added in Settings: an OpenAI-compatible cleanup endpoint.\n[providers.{id}]\n\
         name = {}\nprotocol = \"openai-chat\"\nendpoint = {}\nroles = [\"cleanup\"]\n\
         list_models = true\n",
        quoted(name),
        quoted(endpoint.trim().trim_end_matches('/'))
    ));
    Config::parse(&out, path)?;
    Ok((out, id))
}
