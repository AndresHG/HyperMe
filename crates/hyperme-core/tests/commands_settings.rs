//! Slice 5a of specs/27-voice-commands (#280): the Commands row in AI models. Tests cite AC-12
//! (R-25): it offers only providers and models that call tools, defaults to the cleanup pair
//! (Groq `openai/gpt-oss-20b`, the owner's choice of 29 November 2026), and a choice writes the
//! commands task's `[models.commands]` the next command reads (spec 560, R-51).

use std::path::Path;

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, Role, Task, choose_provider, choose_task_model, reset_to_recommended,
    set_task_reasoning,
};

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("config.toml")).unwrap()
}

/// AC-12: the Commands row lists only providers whose chat endpoint takes tools, and each of
/// their models it offers is marked as calling tools; speech providers and the server on this
/// Mac are not offered.
#[test]
fn ac12_the_row_offers_only_tool_calling_models() {
    let config = Config::default();
    let ids: Vec<&str> = config
        .providers_for(Role::Commands)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(
        ids.first(),
        Some(&"groq"),
        "the recommended provider first: {ids:?}"
    );
    for id in ["groq", "openai", "anthropic"] {
        assert!(ids.contains(&id), "{id} missing: {ids:?}");
    }
    for id in ["speechmatics", "openai-speech", "local"] {
        assert!(!ids.contains(&id), "{id} offered: {ids:?}");
    }
    for (id, entry) in config.providers_for(Role::Commands) {
        assert!(
            entry.models.iter().any(|m| m.tools),
            "{id} has no model that calls tools"
        );
    }
    let luna = config
        .provider("openai")
        .and_then(|p| p.models.iter().find(|m| m.id == "gpt-6-luna"))
        .unwrap();
    assert!(luna.tools);
}

/// AC-12: the row defaults to the cleanup pair, Groq's gpt-oss-20b.
#[test]
fn ac12_the_default_is_the_cleanup_pair() {
    assert_eq!(
        Config::recommended(Role::Commands),
        Config::recommended(Role::Cleanup)
    );
    assert_eq!(
        Config::recommended(Role::Commands),
        ("groq", "openai/gpt-oss-20b")
    );
    let task = Config::default().task(Task::Commands);
    assert_eq!(
        (task.provider.as_str(), task.model.as_str()),
        ("groq", "openai/gpt-oss-20b")
    );
}

/// AC-12, as amended by spec 560 (R-51): a choice writes `[models.commands]` (provider, model, a
/// level the model takes) and leaves `[cleanup]` and the other tasks alone; the next command
/// reads it. Reset puts the recommended pair back.
#[test]
fn ac12_a_choice_writes_the_commands_section() {
    let out = choose_provider(DEFAULT_CONFIG, Role::Commands, "openai", "gpt-6-luna").unwrap();
    let config = parse(&out);
    let task = config.task(Task::Commands);
    assert_eq!(
        (task.provider.as_str(), task.model.as_str()),
        ("openai", "gpt-6-luna")
    );
    assert_eq!(task.endpoint, "https://api.openai.com/v1");
    // Spec 560 (R-51): the current level, low, which Luna takes.
    assert_eq!(task.reasoning.as_deref(), Some("low"));
    assert_eq!(config.task(Task::Chat).provider, "groq");
    assert_eq!(
        (
            config.cleanup.provider.as_str(),
            config.cleanup.model.as_str()
        ),
        ("groq", "openai/gpt-oss-20b")
    );
    // The keyword rows after `[commands]` are untouched.
    assert_eq!(
        config.commands.keywords,
        Config::default().commands.keywords
    );

    let back = parse(&reset_to_recommended(&out).unwrap()).task(Task::Commands);
    assert_eq!(
        (back.provider.as_str(), back.model.as_str()),
        ("groq", "openai/gpt-oss-20b")
    );
}

/// R-25: a provider that cannot do commands is refused for the row, naming its key.
#[test]
fn a_provider_without_tools_is_refused_for_commands() {
    let error = choose_provider(DEFAULT_CONFIG, Role::Commands, "local", "llama3")
        .unwrap_err()
        .to_string();
    assert!(error.contains("models.commands.provider"), "{error}");
}

/// R-30 (Privacy): the Commands provider is listed where data goes.
#[test]
fn privacy_lists_the_commands_provider() {
    let config = Config::default();
    let commands: Vec<_> = config
        .destinations(&hyperme_core::config::automatic_commands(&config, &|_| false).task)
        .into_iter()
        .filter(|d| d.role == Role::Commands)
        .collect();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].model, "openai/gpt-oss-20b");
}

/// AC-12: a file from before voice commands (no `[commands]` section) can still choose the
/// Commands model; the section is added and its other keys take the defaults.
#[test]
fn ac12_an_older_file_gains_the_section() {
    let older = include_str!("fixtures/config-before-96.toml");
    assert!(!older.lines().any(|l| l.trim() == "[commands]"));
    let out = choose_provider(older, Role::Commands, "openai", "gpt-6-luna").unwrap();
    let config = parse(&out);
    assert_eq!(config.task(Task::Commands).model, "gpt-6-luna");
    assert_eq!(
        config.commands.deadline_ms,
        Config::default().commands.deadline_ms
    );
    assert_eq!(
        config.commands.keywords,
        Config::default().commands.keywords
    );
    assert!(reset_to_recommended(older).is_ok());
}

/// Review of PR 360 (R-25): a catalogue model marked as not calling tools is refused for
/// commands, by a choice or by hand; a model the catalogue doesn't list loads, for the user to
/// test.
#[test]
fn a_catalogue_model_without_tools_is_refused() {
    let without_tools = r#"
[providers.plain]
name = "Plain"
protocol = "openai-chat"
endpoint = "https://plain.example.com/v1"
roles = ["cleanup", "tasks"]

[[providers.plain.models]]
id = "words-only"
prices_checked = "2026-11-29"
"#;
    let text = format!("{DEFAULT_CONFIG}{without_tools}");
    let error = choose_provider(&text, Role::Commands, "plain", "words-only")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("models.commands.model") && error.contains("does not call tools"),
        "{error}"
    );
    let by_hand = choose_provider(&text, Role::Commands, "openai", "gpt-unlisted-1").unwrap();
    assert_eq!(parse(&by_hand).task(Task::Commands).model, "gpt-unlisted-1");
}

/// R-26 (5b): the optional command key is set and turned off again; turning it off comments the
/// line out, and a file without it stays as it is.
#[test]
fn the_command_key_is_set_and_cleared() {
    use hyperme_core::config::{Hotkey, clear_value, set_value};
    let set = set_value(
        DEFAULT_CONFIG,
        "dictation",
        "command_hotkey",
        "\"right_option\"",
    )
    .unwrap();
    assert_eq!(
        parse(&set).dictation.command_hotkey,
        Some(Hotkey::RightOption)
    );
    let cleared = clear_value(&set, "dictation", "command_hotkey").unwrap();
    assert_eq!(parse(&cleared).dictation.command_hotkey, None);
    assert_eq!(
        clear_value(DEFAULT_CONFIG, "dictation", "command_hotkey").unwrap(),
        DEFAULT_CONFIG
    );
}

/// R-27 (5b): built-in tools can be switched off, never `just_dictation`; a switched-off tool
/// leaves the registry commands use.
#[test]
fn tools_are_switched_off_but_never_just_dictation() {
    use hyperme_core::commands::tools::ToolRegistry;
    use hyperme_core::config::set_value;
    let off = set_value(
        DEFAULT_CONFIG,
        "commands",
        "off",
        "[\"update_task\", \"today\"]",
    )
    .unwrap();
    let config = parse(&off);
    assert_eq!(config.commands.off, ["update_task", "today"]);
    let registry = ToolRegistry::built_in().without(&config.commands.off);
    assert!(registry.get("update_task").is_none());
    assert!(registry.get("today").is_none());
    assert!(registry.get("add_tasks").is_some());
    assert!(registry.get("just_dictation").is_some());

    for bad in ["just_dictation", "delete_everything"] {
        let error = set_value(DEFAULT_CONFIG, "commands", "off", &format!("[\"{bad}\"]"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("commands.off"), "{bad}: {error}");
    }
}

/// Review of PR 361 (R-26): a command key that overlaps the dictation key, so both would start,
/// or that is a macOS or app shortcut, is refused; one that shares nothing loads.
#[test]
fn a_command_key_that_clashes_is_refused() {
    use hyperme_core::config::set_value;
    let with_keys = |hotkey: &str, command: &str| {
        let text = DEFAULT_CONFIG.replace("hotkey = \"fn\"", &format!("hotkey = \"{hotkey}\""));
        set_value(
            &text,
            "dictation",
            "command_hotkey",
            &format!("\"{command}\""),
        )
    };
    for (hotkey, command) in [
        ("fn", "fn"),
        ("fn", "fn+space"),
        ("right_option", "option+h"),
        ("ctrl+option+space", "ctrl+space"),
        ("ctrl+space", "ctrl+option+space"),
        ("fn", "cmd+space"),
        ("fn", "cmd+c"),
        ("fn", "ctrl+space"),
        ("fn", "cmd+shift+4"),
    ] {
        let error = with_keys(hotkey, command).unwrap_err().to_string();
        assert!(
            error.contains("dictation.command_hotkey"),
            "{hotkey} / {command}: {error}"
        );
    }
    for (hotkey, command) in [
        ("fn", "right_option"),
        ("fn", "ctrl+option+h"),
        ("right_option", "fn"),
    ] {
        assert!(with_keys(hotkey, command).is_ok(), "{hotkey} / {command}");
    }
}

/// Spec 560 (R-51, R-11c): picking a model keeps "Provider default" (no level) when that is the
/// current one, keeps a level the new model takes, and otherwise takes the model's first.
#[test]
fn a_model_choice_keeps_no_level_or_a_level_the_model_takes() {
    let none = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n"
    );
    let out = choose_provider(&none, Role::Commands, "openai", "gpt-6-luna").unwrap();
    assert_eq!(parse(&out).task(Task::Commands).reasoning, None);

    let high = format!("{none}reasoning = \"high\"\n");
    let out = choose_provider(&high, Role::Commands, "anthropic", "claude-sonnet-5-5").unwrap();
    assert_eq!(
        parse(&out).task(Task::Commands).reasoning.as_deref(),
        Some("high")
    );
    let out = choose_provider(&high, Role::Commands, "groq", "openai/gpt-oss-20b").unwrap();
    assert_eq!(
        parse(&out).task(Task::Commands).reasoning.as_deref(),
        Some("high")
    );
    let lows = format!("{none}reasoning = \"off\"\n");
    let out = choose_provider(&lows, Role::Commands, "groq", "openai/gpt-oss-20b").unwrap();
    assert_eq!(
        parse(&out).task(Task::Commands).reasoning.as_deref(),
        Some("low")
    );
}

/// Spec 560, AC-23 (R-51), now for Chat: spec 1037 (R-11) keeps a Commands pick of the default
/// as a pick, so the removal is checked on the chat task. Set to the default's provider, model
/// and level, by its model or by its level, `[models.chat]` goes whole and every other line stays
/// as it was; a level of its own keeps the section.
#[test]
fn ac23_the_row_set_to_the_default_removes_the_task_section() {
    let own = format!(
        "{DEFAULT_CONFIG}\n[models.chat]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n\
         reasoning = \"low\"\n"
    );
    let by_model =
        choose_task_model(&own, Task::Chat, "groq", "openai/gpt-oss-20b", Some("low")).unwrap();
    assert_eq!(by_model.trim_end(), DEFAULT_CONFIG.trim_end(), "{by_model}");
    assert!(!parse(&by_model).models.contains_key("chat"));

    let high = format!(
        "{DEFAULT_CONFIG}\n[models.chat]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"high\"\n"
    );
    let by_level = set_task_reasoning(&high, Task::Chat, "low").unwrap();
    assert_eq!(by_level.trim_end(), DEFAULT_CONFIG.trim_end(), "{by_level}");

    let kept = set_task_reasoning(&high, Task::Chat, "medium").unwrap();
    assert_eq!(
        parse(&kept).task(Task::Chat).reasoning.as_deref(),
        Some("medium")
    );
    assert!(parse(&kept).models.contains_key("chat"));
}

/// Issue #636, i1 (spec 560, R-51; spec 1037, R-11): the shipped `# [models.commands]` block,
/// uncommented in place, is removed alone when the row goes back to Automatic ("Reset to
/// recommended"). The commented `[models.chat]` and `[models.email]` lines, the blank line and
/// the commented connector examples below it stay.
#[test]
fn i1_the_shipped_block_uncommented_in_place_is_removed_alone() {
    let block = "# [models.commands]\n# provider = \"anthropic\"\n# model = \"claude-haiku-5-5\"\n\
                 # reasoning = \"low\"\n";
    assert!(DEFAULT_CONFIG.contains(block), "the template changed");
    let uncommented = DEFAULT_CONFIG.replace(
        block,
        "[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n\
         reasoning = \"low\"\n",
    );
    assert_eq!(
        parse(&uncommented).task(Task::Commands).provider,
        "anthropic"
    );
    let out = reset_to_recommended(&uncommented).unwrap();
    assert_eq!(out, DEFAULT_CONFIG.replace(block, ""), "{out}");
}

/// Issue #636, i7 (R-51; spec 1037, R-11): a comment inside the removed section that is not a
/// setting stays, where it was; the section's settings, set or commented out, go.
#[test]
fn i7_other_comments_in_a_removed_section_stay() {
    let own = format!(
        "{DEFAULT_CONFIG}\n[models.commands]\n# Mine, for the demo.\nprovider = \"anthropic\"\n\
         # endpoint = \"https://example.com/v1\"\nmodel = \"claude-haiku-5-5\"\nreasoning = \"low\"\n"
    );
    let out = reset_to_recommended(&own).unwrap();
    assert_eq!(
        out,
        format!("{DEFAULT_CONFIG}\n# Mine, for the demo.\n"),
        "{out}"
    );
}

/// Issue #636, i7 (R-51, R-21c): `uses_default_model` compares endpoints. With a default on its
/// own endpoint, an override on the same provider, model and level but without an endpoint
/// resolves to the catalogue's endpoint: not the default, so its section stays.
#[test]
fn i7_an_override_on_another_endpoint_is_not_the_default() {
    let own_endpoint = DEFAULT_CONFIG.replace(
        "# endpoint = \"https://api.groq.com/openai/v1\"",
        "endpoint = \"https://groq.example.com/openai/v1\"",
    );
    assert_ne!(own_endpoint, DEFAULT_CONFIG, "the template changed");
    let with = format!(
        "{own_endpoint}\n[models.commands]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n\
         reasoning = \"low\"\n"
    );
    let config = parse(&with);
    assert!(!config.uses_default_model(Task::Commands));
    assert_eq!(
        config.task(Task::Commands).endpoint,
        "https://api.groq.com/openai/v1"
    );
    let out = set_task_reasoning(&with, Task::Commands, "low").unwrap();
    assert!(parse(&out).models.contains_key("commands"), "{out}");

    let same = format!("{with}endpoint = \"https://groq.example.com/openai/v1\"\n");
    assert!(parse(&same).uses_default_model(Task::Commands));
}
