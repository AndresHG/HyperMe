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

/// What decides what a run may do and how it is started, as one number. The runner adds its own
/// side (R-12).
pub const FINGERPRINT: u64 = {
    let mut hash = fingerprint(&[
        include_bytes!("asks.rs"),
        include_bytes!("claude.rs"),
        include_bytes!("mod.rs"),
        include_bytes!("policy.rs"),
        include_bytes!("result.rs"),
        include_bytes!("run.rs"),
        include_bytes!("servers.rs"),
        include_bytes!("web.rs"),
        include_bytes!("../outgoing.rs"),
        include_bytes!("../registry.rs"),
    ]);
    // What each connector may read is written in its preset.
    let presets = crate::registry::BUILT_IN;
    let mut at = 0;
    while at < presets.len() {
        hash = fingerprint(&[&hash.to_le_bytes(), presets[at].1.as_bytes()]);
        at += 1;
    }
    hash
};

/// FNV-1a over the bytes of some files. It tells a change, and guards against nobody.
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

#[cfg(test)]
mod tests {
    /// AC-9: no file of this module is left out of the fingerprint.
    #[test]
    fn the_fingerprint_covers_every_file() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/deep");
        for entry in std::fs::read_dir(folder).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let listed = format!("include_bytes!(\"{name}\")");
            assert!(
                !name.ends_with(".rs") || include_str!("mod.rs").contains(&listed),
                "{name}"
            );
        }
        // What decides if a call may leave the Mac is shared with the agent, outside the folder.
        assert!(include_str!("mod.rs").contains("include_bytes!(\"../outgoing.rs\"),"));
    }
}
