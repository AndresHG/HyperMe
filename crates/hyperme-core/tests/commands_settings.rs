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

    let back = parse(&reset_to_recommended(&out).unwrap());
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
