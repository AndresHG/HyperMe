//! The preview switch: the one gate for every 0.3 surface (docs/plans/2026-12-01-v0-3.md).
//!
//! Work merged before its version stays off or hidden (docs/RELEASES.md). The 0.3 switch is
//! `[preview] v0_3` in `config.toml`, off by default, and a row in Settings → Advanced. It takes
//! effect after a restart.
//!
//! The 0.2 switch, `[preview] v0_2`, was removed on 4 December 2026, after 0.1 shipped: 0.2 is
//! the default behaviour (owner: "the default code should be 0.2"). A `v0_2` line left in an
//! existing `config.toml` still loads; `v0_2 = false` keeps 0.3 off, as it did before, so a stale
//! `v0_3 = true` never starts mail pulls or Linear after the upgrade. Turning 0.3 on in Settings
//! ([`set_v0_3`]) takes the old line out.

use crate::config::{Config, ConfigError, clear_value, set_value};
use crate::registry::Registry;

/// Email (0.3) is on: its switch, unless a file from before 4 December 2026 still has the 0.2
/// switch off, which kept 0.3 off then and still does.
pub fn v0_3(config: &Config) -> bool {
    config.preview.v0_3 && config.preview.retired_v0_2 != Some(false)
}

/// `text` with `[preview] v0_3` set to `on`, as Settings → Advanced writes it. A retired
/// `v0_2` line goes too (commented out), so the row's choice is the one that counts.
pub fn set_v0_3(text: &str, on: bool) -> Result<String, ConfigError> {
    set_value(
        &clear_value(text, "preview", "v0_2")?,
        "preview",
        "v0_3",
        &on.to_string(),
    )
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
