//! Deep runs (specs/507-deep-runs-trial): one task handed to the user's own coding agent,
//! read-only. This module is the pure part: it decides, reads lines of text and answers with
//! lines of text, and starts, reads and sends nothing itself.

pub mod asks;
pub mod claude;
pub mod policy;
pub mod result;
pub mod run;
pub mod servers;
pub mod web;

/// Text of the user's, or of what the run read. Its `Debug` shows none of it (R-37).
#[derive(Clone, PartialEq, Eq)]
pub struct Private<T>(pub T);

impl<T> std::fmt::Debug for Private<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(private)")
    }
}
