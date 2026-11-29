//! Slice 5a of specs/27-voice-commands (#280): the Commands row in AI models. Tests cite AC-12
//! (R-25): it offers only providers and models that call tools, defaults to the cleanup pair
//! (Groq `openai/gpt-oss-20b`, the owner's choice of 29 November 2026), and a choice writes the
//! `[commands]` section the next command reads.

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, Role, choose_provider, reset_to_recommended};

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("config.toml")).unwrap()
}

fn preview_on() -> String {
    DEFAULT_CONFIG.replace("v0_2 = false", "v0_2 = true")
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
    let config = Config::default();
    assert_eq!(
        (
            config.commands.provider.as_str(),
            config.commands.model.as_str()
        ),
        ("groq", "openai/gpt-oss-20b")
    );
}

/// AC-12: a choice writes `[commands]` (provider, model, an effort the model takes) and leaves
/// `[cleanup]` alone; the next command reads it. Reset puts the recommended pair back.
#[test]
fn ac12_a_choice_writes_the_commands_section() {
    let out = choose_provider(DEFAULT_CONFIG, Role::Commands, "openai", "gpt-6-luna").unwrap();
    let config = parse(&out);
    assert_eq!(
        (
            config.commands.provider.as_str(),
            config.commands.model.as_str()
        ),
        ("openai", "gpt-6-luna")
    );
    assert_eq!(config.commands.endpoint, "https://api.openai.com/v1");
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

    let back = parse(&reset_to_recommended(&out.replace("v0_2 = false", "v0_2 = true")).unwrap());
    assert_eq!(
        (
            back.commands.provider.as_str(),
            back.commands.model.as_str()
        ),
        ("groq", "openai/gpt-oss-20b")
    );
}

/// R-25: a provider that cannot do commands is refused for the row, naming its key.
#[test]
fn a_provider_without_tools_is_refused_for_commands() {
    let error = choose_provider(DEFAULT_CONFIG, Role::Commands, "local", "llama3")
        .unwrap_err()
        .to_string();
    assert!(error.contains("commands.provider"), "{error}");
}

/// R-30 (Privacy): with the 0.2 preview on, the Commands provider is listed where data goes;
/// with it off, it is not.
#[test]
fn privacy_lists_the_commands_provider_only_with_the_preview() {
    let off = Config::default();
    assert!(!off.destinations().iter().any(|d| d.role == Role::Commands));
    let on = parse(&preview_on());
    let commands: Vec<_> = on
        .destinations()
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
    assert_eq!(config.commands.model, "gpt-6-luna");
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

/// Review of PR 360: with the preview off, Reset to recommended writes exactly what it did in
/// 0.1: it never touches `[commands]`, nor adds the section to an older file.
#[test]
fn reset_with_the_preview_off_leaves_commands_alone() {
    let chosen = choose_provider(DEFAULT_CONFIG, Role::Commands, "openai", "gpt-6-luna").unwrap();
    let reset = reset_to_recommended(&chosen).unwrap();
    assert_eq!(
        parse(&reset).commands.model,
        "gpt-6-luna",
        "untouched with the preview off"
    );
    let older = include_str!("fixtures/config-before-96.toml");
    let reset = reset_to_recommended(older).unwrap();
    assert!(!reset.lines().any(|l| l.trim() == "[commands]"), "{reset}");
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
roles = ["cleanup", "commands"]

[[providers.plain.models]]
id = "words-only"
prices_checked = "2026-11-29"
"#;
    let text = format!("{DEFAULT_CONFIG}{without_tools}");
    let error = choose_provider(&text, Role::Commands, "plain", "words-only")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("commands.model") && error.contains("does not call tools"),
        "{error}"
    );
    let by_hand = choose_provider(&text, Role::Commands, "openai", "gpt-unlisted-1").unwrap();
    assert_eq!(parse(&by_hand).commands.model, "gpt-unlisted-1");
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
