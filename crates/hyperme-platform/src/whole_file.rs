//! Small JSON files that are replaced whole.

use std::io;
use std::path::Path;

/// Writes `text` to `path` atomically: a temporary file beside it, renamed over it, so a crash
/// never leaves half a file. One writer of a file at a time.
pub fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review of PR 456: the file is replaced whole, through a temporary file that does not stay.
    #[test]
    fn a_file_is_written_atomically() {
        let dir = std::env::temp_dir().join(format!("hyperme-whole-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("one.json");
        write_atomically(&path, "{\"a\":1}").unwrap();
        write_atomically(&path, "{}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
