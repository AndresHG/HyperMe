//! The record that a program passed the contract check (R-12). HyperMe runs no other.

use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use hyperme_core::deep::{FINGERPRINT, fingerprint};
use serde_json::{Value, json};

/// HyperMe's side of the check: the policy and the adapter, the runner, and the check itself. A
/// change to any of them voids the record, so nobody has to remember to.
pub const OURS: u64 = fingerprint(&[
    &FINGERPRINT.to_le_bytes(),
    include_bytes!("../agent.rs"),
    include_bytes!("checked.rs"),
    include_bytes!("group.rs"),
    include_bytes!("let_go.rs"),
    include_bytes!("mark.rs"),
    include_bytes!("../whole_file.rs"),
    include_bytes!("../../../hyperme-deep-check/src/contract.rs"),
    include_bytes!("../../../hyperme-deep-check/src/judged.rs"),
    include_bytes!("../../../hyperme-deep-check/src/mcp_program.rs"),
    include_bytes!("../../../hyperme-deep-check/src/model.rs"),
]);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub version: String,
    /// Links resolved: an update puts another file behind the same link.
    pub program: PathBuf,
    size: u64,
    modified: u64,
    /// [`OURS`] when it was checked.
    ours: u64,
}

impl Checked {
    /// The program as it is on disk now.
    pub fn of(program: &Path, version: &str, ours: u64) -> io::Result<Checked> {
        let program = std::fs::canonicalize(program)?;
        let file = std::fs::metadata(&program)?;
        let modified = file.modified()?.duration_since(UNIX_EPOCH);
        Ok(Checked {
            version: version.to_owned(),
            program,
            size: file.len(),
            modified: modified.map_err(io::Error::other)?.as_nanos() as u64,
            ours,
        })
    }

    pub fn write(&self, file: &Path) -> io::Result<()> {
        let record = json!({
            "version": self.version,
            "program": self.program.to_str(),
            "size": self.size,
            "modified": self.modified,
            "ours": self.ours,
        });
        crate::whole_file::write_atomically(file, &record.to_string())
    }

    /// The version to run, when `program` is still the one that passed and so is HyperMe's side.
    pub fn version_of(file: &Path, program: &Path, ours: u64) -> Option<String> {
        let record: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let version = record["version"]
            .as_str()
            .filter(|version| !version.is_empty())?;
        let now = Checked::of(program, version, ours).ok()?;
        let same = record["program"].as_str() == now.program.to_str()
            && record["size"] == now.size
            && record["modified"] == now.modified
            && record["ours"] == now.ours;
        same.then_some(now.version)
    }
}
