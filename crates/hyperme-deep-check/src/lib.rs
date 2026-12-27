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
pub mod trace;
