//! The 0.3 preview switch (docs/plans/2026-12-01-v0-3.md; docs/RELEASES.md: "work merged before
//! its version stays off or hidden"), and the 0.2 one it replaced being retired on
//! 4 December 2026. Tests cite the AC-n in their pull requests; the 0.3 ones are marked
//! "0.3 AC-n".

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG, set_value};
use hyperme_core::connector_settings as cs;
use hyperme_core::{preview, sync};

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml")).unwrap()
}

/// The 0.2 switch is gone: a file that still has `v0_2 = true` or `v0_2 = false` loads with no
/// unknown-key note (it is one letter from `v0_3`, which would otherwise refuse the file), and
/// the line changes nothing.
#[test]
fn a_retired_v0_2_line_still_loads_and_is_ignored() {
    assert!(!DEFAULT_CONFIG.contains("v0_2"));
    for value in ["true", "false"] {
        let text =
            DEFAULT_CONFIG.replacen("[preview]\n", &format!("[preview]\nv0_2 = {value}\n"), 1);
        assert!(text.contains(&format!("v0_2 = {value}")), "{text}");
        let config = parse(&text);
        assert!(
            config.unknown_keys().is_empty(),
            "{:?}",
            config.unknown_keys()
        );
        assert!(!preview::v0_3(&config));
    }
}

/// Security review of PR 505: a 0.1 file with the 0.2 switch off and a stale `v0_3 = true` keeps
/// 0.3 off after the upgrade, as it was before, so no mail pull or Linear starts by surprise.
/// `v0_2 = true` (the owner's copy) leaves 0.3 to its own switch. Turning 0.3 on in Settings
/// takes the old line out, so the choice counts.
#[test]
fn a_0_1_file_with_0_2_off_keeps_0_3_off() {
    let stale = |v0_2: &str| {
        DEFAULT_CONFIG
            .replacen("v0_3 = false", "v0_3 = true", 1)
            .replacen("[preview]\n", &format!("[preview]\nv0_2 = {v0_2}\n"), 1)
    };
    let off = parse(&stale("false"));
    assert!(off.preview.v0_3);
    assert!(!preview::v0_3(&off));
    assert!(!preview::v0_3_or_off(Some(&off)));
    let calendar_only = ["sync:google-calendar"];
    let with_google = |text: &str| {
        parse(&format!(
            "{text}\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n"
        ))
    };
    assert_eq!(job_names(&with_google(&stale("false"))), calendar_only);
    assert!(preview::v0_3(&parse(&stale("true"))));

    let chosen = preview::set_v0_3(&stale("false"), true).unwrap();
    assert!(
        !chosen.lines().any(|l| l.trim_start().starts_with("v0_2")),
        "{chosen}"
    );
    assert!(preview::v0_3(&parse(&chosen)));
    let off_again = preview::set_v0_3(&chosen, false).unwrap();
    assert!(!preview::v0_3(&parse(&off_again)));
}

fn with(v0_3: bool) -> Config {
    let text = DEFAULT_CONFIG.replacen("v0_3 = false", &format!("v0_3 = {v0_3}"), 1);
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

/// 0.3 AC-1: one test per state; a config that did not load counts as off.
#[test]
fn the_0_3_switch_turns_on_alone() {
    assert!(!preview::v0_3(&with(false)));
    assert!(preview::v0_3(&with(true)));
    assert!(preview::v0_3_or_off(Some(&with(true))));
    assert!(!preview::v0_3_or_off(None));
}

/// 0.3 AC-2: Settings switches it on, even in a file written before the key existed; an
/// unknown preview key is refused.
#[test]
fn settings_switches_0_3_on() {
    let older = DEFAULT_CONFIG.replacen("v0_3 = false\n", "", 1);
    let text = set_value(&older, "preview", "v0_3", "true").unwrap();
    assert!(preview::v0_3(&parse(&text)));

    let err = set_value(DEFAULT_CONFIG, "preview", "v0_9", "true")
        .unwrap_err()
        .to_string();
    assert!(err.contains("v0_9"), "{err}");
}

fn job_names(config: &Config) -> Vec<String> {
    let registry = cs::registry(None, &config.connectors).unwrap();
    sync::sync_jobs(&preview::gate_pulls(registry, config), &config.connectors)
        .into_iter()
        .map(|j| j.name)
        .collect()
}

/// 0.3 AC-3, AC-5: mail is pulled (and so Reply tasks made) only with 0.3 on; the calendar is
/// pulled the same in every state.
#[test]
fn mail_is_pulled_only_with_0_3_on() {
    let calendar_only = ["sync:google-calendar"];
    let both = ["sync:google-calendar", "sync:google-gmail"];
    assert_eq!(job_names(&with(false)), calendar_only);
    assert_eq!(job_names(&with(true)), both);

    let config = with(false);
    let gated = preview::gate_pulls(cs::registry(None, &config.connectors).unwrap(), &config);
    let google = gated.get("google").unwrap();
    assert!(google.pulls.iter().all(|p| p.into != "mail"));
    assert!(google.pulls.iter().any(|p| p.into == "events"));
    assert!(
        google.server("gmail").is_some(),
        "the server stays, only its pull goes"
    );
}
