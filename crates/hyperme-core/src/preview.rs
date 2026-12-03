//! The preview switches: the one gate for every 0.2 surface (docs/plans/2026-11-29-v0-2.md) and
//! every 0.3 one (docs/plans/2026-12-01-v0-3.md).
//!
//! Work merged before its version stays off or hidden (docs/RELEASES.md). Every 0.2 slice asks
//! [`v0_2`] (the web pages ask `lib/preview.ts`, which reads the same value) before it starts a
//! job, shows a page or hint, or changes the dictation path; with the switch off, HyperMe
//! behaves as 0.1. The switch is `[preview] v0_2` in `config.toml`, off by default, and a row in
//! Settings → Advanced. It takes effect after a restart.

//!
//! The 0.3 switch, `[preview] v0_3`, works the same way for email (0.3). 0.3 builds on 0.2, so
//! [`v0_3`] is true only with both switches on.

use crate::config::Config;
use crate::registry::Registry;

/// Voice commands and the to-do list (0.2) are on.
pub fn v0_2(config: &Config) -> bool {
    config.preview.v0_2
}

/// [`v0_2`] for a config that may not have loaded: a config error counts as off.
pub fn v0_2_or_off(config: Option<&Config>) -> bool {
    config.is_some_and(v0_2)
}

/// Email (0.3) is on: its own switch and the 0.2 one, which it builds on.
pub fn v0_3(config: &Config) -> bool {
    v0_2(config) && config.preview.v0_3
}

/// [`v0_3`] for a config that may not have loaded: a config error counts as off.
pub fn v0_3_or_off(config: Option<&Config>) -> bool {
    config.is_some_and(v0_3)
}

/// The registry tickets, jobs, close offers and pulls run from, with the 0.3 switch asked:
/// mail pulls (and so the mail cache, its count and Reply tasks) only with 0.3 on (owner,
/// 1 December 2026), and 0.3 presets such as Linear shown only with 0.3 on, so an account of
/// theirs left in the config is inert (spec 382 R-1). Everything else stays.
pub fn gate_pulls(registry: Registry, config: &Config) -> Registry {
    if v0_3(config) {
        registry.with_v0_3(true)
    } else {
        registry.with_v0_3(false).without_pulls_into("mail")
    }
}
