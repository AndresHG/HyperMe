//! The 0.2 and 0.3 preview switches (docs/plans/2026-11-29-v0-2.md, docs/plans/2026-12-01-v0-3.md;
//! docs/RELEASES.md: "work merged before its version stays off or hidden"). Tests cite the AC-n
//! in their pull requests; the 0.3 ones are marked "0.3 AC-n".

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, set_value};
use hyperme_core::connector_settings as cs;
use hyperme_core::{preview, sync};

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

    let err = set_value(DEFAULT_CONFIG, "preview", "v0_9", "true")
        .unwrap_err()
        .to_string();
    assert!(err.contains("v0_9"), "{err}");
}

fn with(v0_2: bool, v0_3: bool) -> Config {
    let text = DEFAULT_CONFIG
        .replacen("v0_2 = false", &format!("v0_2 = {v0_2}"), 1)
        .replacen("v0_3 = false", &format!("v0_3 = {v0_3}"), 1);
    parse(&format!(
        "{text}\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n"
    ))
}

/// 0.3 AC-1: `[preview] v0_3` is off by default, also in a file written before it existed.
#[test]
fn the_0_3_switch_is_off_by_default() {
    assert!(DEFAULT_CONFIG.contains("\nv0_3 = false\n"));
    assert!(!Config::default().preview.v0_3);
    assert!(!preview::v0_3(&Config::default()));
    let older = DEFAULT_CONFIG.replacen("v0_3 = false\n", "", 1);
    assert!(!older.contains("v0_3"));
    assert!(!preview::v0_3(&parse(&older)));
}

/// 0.3 AC-1: one test per state. 0.3 builds on 0.2: it is on only with both switches on, and a
/// config that did not load counts as off.
#[test]
fn the_0_3_switch_needs_the_0_2_one() {
    // Both off.
    assert!(!preview::v0_2(&with(false, false)));
    assert!(!preview::v0_3(&with(false, false)));
    // 0.2 only.
    assert!(preview::v0_2(&with(true, false)));
    assert!(!preview::v0_3(&with(true, false)));
    // Both on.
    assert!(preview::v0_3(&with(true, true)));
    assert!(preview::v0_3_or_off(Some(&with(true, true))));
    // 0.3 on with 0.2 off is off.
    assert!(!preview::v0_2(&with(false, true)));
    assert!(!preview::v0_3(&with(false, true)));
    assert!(!preview::v0_3_or_off(Some(&with(false, true))));
    assert!(!preview::v0_3_or_off(None));
}

/// 0.3 AC-2: Settings switches it on, even in a file written before the key existed.
#[test]
fn settings_switches_0_3_on() {
    let older =
        DEFAULT_CONFIG
            .replacen("v0_3 = false\n", "", 1)
            .replacen("v0_2 = false", "v0_2 = true", 1);
    let text = set_value(&older, "preview", "v0_3", "true").unwrap();
    assert!(preview::v0_3(&parse(&text)));
}

fn job_names(config: &Config) -> Vec<String> {
    let registry = cs::registry(None, &config.connectors).unwrap();
    sync::sync_jobs(&preview::gate_pulls(registry, config), &config.connectors)
        .into_iter()
        .map(|j| j.name)
        .collect()
}

/// 0.3 AC-3, AC-5: mail is pulled (and so Reply tasks made) only with 0.3 on; the calendar is
/// pulled the same in every state. Both off: the scheduler does not run at all (0.2 AC-3), but
/// the gate still keeps mail out.
#[test]
fn mail_is_pulled_only_with_0_3_on() {
    let calendar_only = ["sync:google-calendar"];
    let both = ["sync:google-calendar", "sync:google-gmail"];
    assert_eq!(job_names(&with(false, false)), calendar_only);
    assert_eq!(job_names(&with(true, false)), calendar_only);
    assert_eq!(job_names(&with(true, true)), both);
    assert_eq!(job_names(&with(false, true)), calendar_only);

    let config = with(true, false);
    let gated = preview::gate_pulls(cs::registry(None, &config.connectors).unwrap(), &config);
    let google = gated.get("google").unwrap();
    assert!(google.pulls.iter().all(|p| p.into != "mail"));
    assert!(google.pulls.iter().any(|p| p.into == "events"));
    assert!(
        google.server("gmail").is_some(),
        "the server stays, only its pull goes"
    );
}
