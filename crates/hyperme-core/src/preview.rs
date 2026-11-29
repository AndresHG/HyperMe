//! The 0.2 preview switch: the one gate for every 0.2 surface (docs/plans/2026-11-29-v0-2.md).
//!
//! Work merged before its version stays off or hidden (docs/RELEASES.md). Every 0.2 slice asks
//! [`v0_2`] (the web pages ask `lib/preview.ts`, which reads the same value) before it starts a
//! job, shows a page or hint, or changes the dictation path; with the switch off, HyperMe
//! behaves as 0.1. The switch is `[preview] v0_2` in `config.toml`, off by default, and a row in
//! Settings → Advanced. It takes effect after a restart.

use crate::config::Config;

/// Voice commands and the to-do list (0.2) are on.
pub fn v0_2(config: &Config) -> bool {
    config.preview.v0_2
}

/// [`v0_2`] for a config that may not have loaded: a config error counts as off.
pub fn v0_2_or_off(config: Option<&Config>) -> bool {
    config.is_some_and(v0_2)
}
