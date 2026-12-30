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

/// FNV-1a over some bytes. It tells one from another, and guards against nobody.
pub const fn fingerprint(files: &[&[u8]]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut file = 0;
    while file < files.len() {
        let mut at = 0;
        while at < files[file].len() {
            hash = (hash ^ files[file][at] as u64).wrapping_mul(0x0100_0000_01b3);
            at += 1;
        }
        file += 1;
    }
    hash
}

/// Text of the user's, or of what the run read. Its `Debug` shows none of it (R-37).
#[derive(Clone, PartialEq, Eq)]
pub struct Private<T>(pub T);

impl<T> std::fmt::Debug for Private<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(private)")
    }
}
