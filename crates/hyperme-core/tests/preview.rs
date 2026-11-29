//! The 0.2 preview switch (docs/plans/2026-11-29-v0-2.md; docs/RELEASES.md: "work merged before
//! its version stays off or hidden"). Tests cite the AC-n in the pull request.

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, set_value};
use hyperme_core::preview;

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml")).unwrap()
}

/// AC-1: the switch is off by default, and `preview::v0_2` is the one gate.
#[test]
fn the_switch_is_off_by_default() {
    assert!(DEFAULT_CONFIG.contains("[preview]\n"));
    assert!(!Config::default().preview.v0_2);
    assert!(!preview::v0_2(&Config::default()));
}

/// AC-1: a config file written before the switch existed loads, with the switch off.
#[test]
fn an_older_file_without_the_section_is_off() {
    let start = DEFAULT_CONFIG.find("[preview]").unwrap();
    let end = start + DEFAULT_CONFIG[start..].find("\n\n").unwrap() + 2;
    let older = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    assert!(!older.contains("[preview]"), "{older}");
    assert!(!preview::v0_2(&parse(&older)));
}

/// AC-1: `v0_2 = true` turns it on; a config that did not load counts as off.
#[test]
fn the_owner_turns_it_on() {
    let on = DEFAULT_CONFIG.replacen("v0_2 = false", "v0_2 = true", 1);
    assert!(preview::v0_2(&parse(&on)));
    assert!(!preview::v0_2_or_off(None));
    assert!(preview::v0_2_or_off(Some(&parse(&on))));
}

/// AC-2: Settings switches it on, even in a file written before the section existed; an
/// unknown preview key is refused.
#[test]
fn settings_switches_it_on_in_an_older_file() {
    let text = set_value(DEFAULT_CONFIG, "preview", "v0_2", "true").unwrap();
    assert!(preview::v0_2(&parse(&text)));

    let start = DEFAULT_CONFIG.find("[preview]").unwrap();
    let end = start + DEFAULT_CONFIG[start..].find("\n\n").unwrap() + 2;
    let older = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    let text = set_value(&older, "preview", "v0_2", "true").unwrap();
    assert!(preview::v0_2(&parse(&text)));
    assert!(
        text.starts_with(&older[..older.len() - 1]),
        "keeps every other line"
    );

    let err = set_value(DEFAULT_CONFIG, "preview", "v0_3", "true")
        .unwrap_err()
        .to_string();
    assert!(err.contains("v0_3"), "{err}");
}
