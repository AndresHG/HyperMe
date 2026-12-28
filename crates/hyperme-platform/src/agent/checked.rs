//! One program as it is on disk, to tell whether it is still the file that passed the contract check
//! (specs/507-check-it, R-12, R-13). Kept in memory only: nothing here is written or read.

use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub version: String,
    /// Links resolved: an update puts another file behind the same link.
    pub program: PathBuf,
    size: u64,
    modified: u64,
}

impl Checked {
    /// The program as it is on disk now.
    pub fn of(program: &Path, version: &str) -> io::Result<Checked> {
        let program = std::fs::canonicalize(program)?;
        let file = std::fs::metadata(&program)?;
        let modified = file.modified()?.duration_since(UNIX_EPOCH);
        Ok(Checked {
            version: version.to_owned(),
            program,
            size: file.len(),
            modified: modified.map_err(io::Error::other)?.as_nanos() as u64,
        })
    }
}
