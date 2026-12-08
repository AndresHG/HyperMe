//! The retired preview switches (#497, #675): 0.2 and then 0.3 are the default, and a
//! `config.toml` written while a switch existed still loads, its lines ignored. Tests cite the
//! AC-n of #675.

use std::path::Path;

use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::connector_settings as cs;
use hyperme_core::sync;

fn parse(text: &str) -> Config {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml")).unwrap()
}

const GOOGLE: &str = "\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n";

fn job_names(config: &Config) -> Vec<String> {
    let registry = cs::registry(None, &config.connectors).unwrap();
    sync::sync_jobs(&registry, &config.connectors)
        .into_iter()
        .map(|j| j.name)
        .collect()
}

/// AC-2: a file that still has `[preview]` with `v0_3 = true`, `v0_3 = false` or the retired
/// `v0_2 = false` (the 0.1 rule that kept 0.3 off) loads with no unknown-key note, and the lines
/// change nothing: mail and the calendar are pulled as with no line at all. The default config
/// has no `[preview]` section, so Settings never writes one again.
#[test]
fn stale_preview_lines_load_and_change_nothing() {
    assert!(!DEFAULT_CONFIG.contains("[preview]"));
    assert!(!DEFAULT_CONFIG.contains("v0_3") && !DEFAULT_CONFIG.contains("v0_2"));
    let both = ["sync:google-calendar", "sync:google-gmail"];
    assert_eq!(
        job_names(&parse(&format!("{DEFAULT_CONFIG}{GOOGLE}"))),
        both
    );
    for lines in [
        "v0_3 = true",
        "v0_3 = false",
        "v0_2 = false",
        "v0_2 = false\nv0_3 = true",
        "v0_2 = true\nv0_3 = false",
    ] {
        let config = parse(&format!("{DEFAULT_CONFIG}\n[preview]\n{lines}\n{GOOGLE}"));
        assert!(
            config.unknown_keys().is_empty(),
            "{lines}: {:?}",
            config.unknown_keys()
        );
        assert_eq!(job_names(&config), both, "{lines}");
    }
}

/// Review of PR 696: an account connected for the calendar only (as every 0.2 account was) gets
/// no mail job, so the morning card and "what's on today" show no empty mail part; an account
/// that is switched off gets no job at all.
#[test]
fn a_calendar_only_account_gets_no_mail_job() {
    let calendar = format!("{GOOGLE}features = [\"calendar\"]\n");
    assert_eq!(
        job_names(&parse(&format!("{DEFAULT_CONFIG}{calendar}"))),
        ["sync:google-calendar"]
    );
    let off = format!("{GOOGLE}enabled = false\n");
    assert!(job_names(&parse(&format!("{DEFAULT_CONFIG}{off}"))).is_empty());
}
