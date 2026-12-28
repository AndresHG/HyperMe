//! The check of the installed Claude Code (specs/507-check-it, R-25): does it keep the rules of deep
//! tasks? It runs the real program in an empty home against a model and a tool server of its own, both
//! on this Mac. A crate of its own, so that the app has the check without the test stand-ins of
//! `hyperme-standin`.

#[cfg(unix)]
pub mod contract;
#[cfg(unix)]
pub mod judged;
#[cfg(unix)]
pub mod mcp_program;
#[cfg(unix)]
pub mod model;
#[cfg(unix)]
pub mod running;
#[cfg(all(unix, feature = "trace"))]
pub mod trace;
/// The app has no trace: what was said in a check is written nowhere.
#[cfg(all(unix, not(feature = "trace")))]
mod trace {
    use serde_json::Value;

    pub(crate) fn line(_: &str, _: &Value) {}
    pub(crate) fn asked(_: impl FnOnce() -> Value, _: &[&str]) {}
}
