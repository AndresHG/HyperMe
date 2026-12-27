//! The mark macOS keeps on a file that was downloaded (R-72). HyperMe reads it and never changes it.

use std::io;
use std::path::Path;

/// The bit of the mark's flags that says the user agreed to open the file.
const AGREED: u32 = 0x40;

/// Whether macOS will ask the user before it opens this program, which waits for the answer. It
/// asks when a program answers for itself, as one a run starts does. Only the file's own mark is
/// read: for a script that is not the mark of what runs it.
pub fn macos_will_ask(program: &Path) -> io::Result<bool> {
    let program = std::fs::canonicalize(program)?;
    let Some(mark) = xattr::get(program, "com.apple.quarantine")? else {
        return Ok(false);
    };
    // `flags;when;by whom;number`, the flags in base 16. One that cannot be read is no agreement.
    let mark = String::from_utf8_lossy(&mark);
    let flags = mark.split(';').next().unwrap_or_default();
    Ok(u32::from_str_radix(flags, 16).map_or(true, |flags| flags & AGREED == 0))
}
