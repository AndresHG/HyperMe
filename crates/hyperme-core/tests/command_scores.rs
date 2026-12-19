//! Spec 1037, slice 1: command scores in the provider catalogue (R-13). Tests cite the spec's
//! requirements and acceptance criteria.

use std::path::Path;

use hyperme_core::config::{Config, ConfigError, DEFAULT_CONFIG};

fn parse(text: &str) -> Result<Config, ConfigError> {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml"))
}

/// R-13: the built-in catalogue gives Claude Haiku 5.5 its joined score at the level it was
/// measured at, with the numbers of the research note's bigger set.
#[test]
fn haiku_has_its_joined_score_at_low() {
    let config = Config::default();
    let score = config
        .command_score("anthropic", "claude-haiku-5-5", "low")
        .expect("Haiku's joined score at low");
    assert_eq!(score.split, "joined");
    assert_eq!((score.right, score.answers), (1241, 1323));
    assert_eq!((score.p50_ms, score.p90_ms), (1270, 2028));
    assert!((score.usd_per_command - 0.00038).abs() < 1e-9);
    assert!(
        score.source.starts_with("docs/results/"),
        "{}",
        score.source
    );
}

/// AC-2: a score applies only at the reasoning level it was measured at.
#[test]
fn a_score_applies_only_at_its_level() {
    let config = Config::default();
    for level in ["off", "medium", "high"] {
        assert!(
            config
                .command_score("anthropic", "claude-haiku-5-5", level)
                .is_none(),
            "{level}"
        );
    }
}

/// R-13, Q-1: no other built-in model has a command score yet.
#[test]
fn only_haiku_is_scored() {
    let config = Config::default();
    let scored: Vec<_> = config
        .providers
        .iter()
        .flat_map(|(p, e)| {
            e.models
                .iter()
                .filter(|m| !m.commands.is_empty())
                .map(move |m| (p.as_str(), m.id.as_str()))
        })
        .collect();
    assert_eq!(scored, [("anthropic", "claude-haiku-5-5")]);
}

/// A hand-added provider for the tests below: one model with one score.
fn hand_added(split: &str) -> String {
    format!(
        r#"
[providers.myserver]
name = "My server"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:9999/v1"
roles = ["cleanup", "commands"]
key_required = false

[[providers.myserver.models]]
id = "tiny"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off"]

[[providers.myserver.models.commands]]
split = "{split}"
reasoning = "off"
answers = 10
right = 9
p50_ms = 300
p90_ms = 500
usd_per_command = 0.0
measured = "2026-12-18"
source = "docs/results/2026-12-18-command-split.md"
"#
    )
}

/// R-13: a score with a split this build does not know is ignored, and the file still loads.
#[test]
fn an_unknown_split_is_ignored_and_the_file_loads() {
    let config = parse(&format!("{DEFAULT_CONFIG}\n{}", hand_added("separate"))).unwrap();
    assert!(config.command_score("myserver", "tiny", "off").is_none());
}

/// R-13: scores are read from the user's own provider file too, so a stand-in can be scored.
#[test]
fn a_hand_added_score_is_read() {
    let config = parse(&format!("{DEFAULT_CONFIG}\n{}", hand_added("joined"))).unwrap();
    let score = config.command_score("myserver", "tiny", "off").unwrap();
    assert_eq!((score.right, score.answers), (9, 10));
}

/// R-13: a user's entry for a built-in provider replaces it whole, scores included.
#[test]
fn a_hand_written_entry_replaces_the_built_in_scores() {
    let mine = r#"
[providers.anthropic]
name = "Anthropic"
protocol = "anthropic-messages"
endpoint = "https://proxy.example.com/v1"
roles = ["cleanup", "tasks"]

[[providers.anthropic.models]]
id = "claude-haiku-5-5"
tools = true
price_input_per_million_usd = 0.10
price_output_per_million_usd = 0.50
reasoning = ["off", "low"]
"#;
    let config = parse(&format!("{DEFAULT_CONFIG}\n{mine}")).unwrap();
    assert!(
        config
            .command_score("anthropic", "claude-haiku-5-5", "low")
            .is_none()
    );
}

/// R-13: a score with a key a newer build added still loads, and the key is noted (#327), so a
/// newer provider file never stops an older build.
#[test]
fn a_score_with_a_newer_key_still_loads() {
    let file = hand_added("joined").replace("p90_ms = 500\n", "p90_ms = 500\nover_4s = 0\n");
    let config = parse(&format!("{DEFAULT_CONFIG}\n{file}")).unwrap();
    assert!(config.command_score("myserver", "tiny", "off").is_some());
    assert!(
        config
            .unknown_keys()
            .iter()
            .any(|k| k.key.ends_with("over_4s")),
        "{:?}",
        config.unknown_keys()
    );
}
