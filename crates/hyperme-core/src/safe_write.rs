//! One way to replace a file so that a crash, a power cut or a second writer never leaves half of
//! it (spec 12, R-3): the new text goes to a file with a random name beside it, reaches the disk,
//! takes the old one's place in one step, and the folder is synced last. The random name is
//! created new, so a link someone planted under a guessable name is never written through.

use std::io::{BufWriter, Result, Write};
use std::path::Path;

/// Replaces `path` with `bytes`. The folder must exist. A file that was there keeps its
/// permissions and its extended attributes (a Finder tag). On an error no temporary file stays,
/// and the old file is whole; only when syncing the folder is what failed is the new one there.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    replace_if(path, bytes, &|| true).map(|_| ())
}

/// [`replace`], if `still` holds once the new file is ready and only the swap is left: writing
/// and syncing take tens of milliseconds, in which an editor may save. False when it did not
/// hold, and then nothing changed.
pub fn replace_if(path: &Path, bytes: &[u8], still: &dyn Fn() -> bool) -> Result<bool> {
    replace_with(path, &mut |to| to.write_all(bytes), still)
}

/// [`replace_if`], with what `write` writes, which need not be in memory at once. On an error of its own
/// nothing changed.
pub fn replace_with(
    path: &Path,
    write: &mut dyn FnMut(&mut dyn Write) -> Result<()>,
    still: &dyn Fn() -> bool,
) -> Result<bool> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let folder = folder_of(path);
    let mut temp = temporary(folder, &name)?;
    write_all_of(temp.as_file_mut(), write)?;
    if let Ok(old) = std::fs::metadata(path) {
        // Best effort: some belong to the system and cannot be set, and some disks have none.
        #[cfg(unix)]
        for name in xattr::list(path).into_iter().flatten() {
            if let Ok(Some(value)) = xattr::get(path, &name) {
                let _ = xattr::set(temp.path(), &name, &value);
            }
        }
        // Last: a file that may not be written takes no attributes either.
        temp.as_file().set_permissions(old.permissions())?;
    }
    temp.as_file().sync_all()?;
    if !still() {
        return Ok(false);
    }
    temp.persist(path)?;
    sync_folder(folder)?;
    Ok(true)
}

/// What `write` writes, to the last byte.
fn write_all_of(to: impl Write, write: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()> {
    let mut to = BufWriter::new(to);
    write(&mut to)?;
    // What is still in memory too: a disk that fills up here is an error, not a shorter file.
    to.flush()
}

/// A new name in a folder is on disk only once the folder is; Windows has no such step.
pub fn sync_folder(folder: &Path) -> Result<()> {
    #[cfg(unix)]
    std::fs::File::open(folder)?.sync_all()?;
    let _ = folder;
    Ok(())
}

/// The file a temporary file of [`replace`] was for, by its name: `.page.md.<random>.tmp`, left by
/// a crash, was for `page.md` (its first 200 bytes). `None` for any other name.
pub fn leftover_of(file: &str) -> Option<&str> {
    let (of, random) = file
        .strip_prefix('.')?
        .strip_suffix(".tmp")?
        .rsplit_once('.')?;
    let ours = random.len() == RANDOM && random.chars().all(|c| c.is_ascii_alphanumeric());
    (ours && !of.is_empty()).then_some(of)
}

/// Random characters in a temporary file's name.
const RANDOM: usize = 10;

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

fn temporary(folder: &Path, name: &str) -> Result<tempfile::NamedTempFile> {
    // A long name is cut, so that the temporary one is not too long for the disk.
    let end = (0..=name.len().min(200)).rfind(|n| name.is_char_boundary(*n));
    let name = &name[..end.unwrap_or(0)];
    let (prefix, suffix) = (format!(".{name}."), ".tmp");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix).suffix(suffix).rand_bytes(RANDOM);
    // As any new file, less the user's umask; tempfile's own default is the user alone.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    builder.tempfile_in(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hyperme-safe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Spec 12, R-3: a new file and one already there both end whole, and nothing else stays.
    #[test]
    fn a_file_is_replaced_whole() {
        let dir = dir("whole");
        let path = dir.join("page.md");
        replace(&path, b"one, and longer").unwrap();
        replace(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(names(&dir), ["page.md"]);
    }

    /// Spec 12, R-3: a write that cannot finish leaves what was there, and no temporary file.
    #[test]
    fn a_failed_write_leaves_what_was_there() {
        let dir = dir("failed");
        // A folder stands where the file should go, so the last step fails.
        let path = dir.join("page.md");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        assert!(replace(&path, b"two").is_err());
        assert!(path.join("inside").is_dir());
        assert_eq!(names(&dir), ["page.md"]);
    }

    /// Spec 12, R-18: a disk that is full only when what is still in memory reaches it is an error, or a
    /// shorter file would take the place of the whole one.
    #[test]
    fn the_last_of_a_write_can_fail_too() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> Result<usize> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> Result<()> {
                Ok(())
            }
        }
        let done = write_all_of(Full, &mut |to| to.write_all(b"less than the buffer"));
        assert_eq!(done.unwrap_err().kind(), std::io::ErrorKind::StorageFull);
    }

    /// Spec 12, R-18: a write that fails halfway leaves what was there and no temporary file.
    #[test]
    fn a_write_in_pieces_is_whole_or_not_at_all() {
        let dir = dir("pieces");
        let path = dir.join("log");
        replace(&path, b"one").unwrap();
        let halfway = replace_with(
            &path,
            &mut |to| {
                to.write_all(&[b'x'; 100_000])?;
                Err(std::io::ErrorKind::StorageFull.into())
            },
            &|| true,
        );
        assert!(halfway.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        assert_eq!(names(&dir), ["log"]);
        // More than the buffer, and a little that is still in it at the end.
        let write = &mut |to: &mut dyn Write| {
            to.write_all(&[b'x'; 100_000])?;
            to.write_all(b"end")
        };
        assert!(replace_with(&path, write, &|| true).unwrap());
        let now = std::fs::read(&path).unwrap();
        assert!(now.len() == 100_003 && now.ends_with(b"xend"));
    }

    /// A file only the user may read stays so; a new one is made as any other file is.
    #[cfg(unix)]
    #[test]
    fn permissions_stay() {
        use std::os::unix::fs::PermissionsExt;
        let dir = dir("permissions");
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let (path, plain, new) = (dir.join("a"), dir.join("b"), dir.join("c"));
        std::fs::write(&path, "one").unwrap();
        std::fs::set_permissions(&path, PermissionsExt::from_mode(0o600)).unwrap();
        replace(&path, b"two").unwrap();
        assert_eq!(mode(&path), 0o600);
        std::fs::write(&plain, "").unwrap();
        replace(&new, b"").unwrap();
        assert_eq!(mode(&new), mode(&plain));
    }

    /// Spec 12 (slice 0, ai-memory): a link planted under a name that could be guessed is not
    /// followed.
    #[cfg(unix)]
    #[test]
    fn a_planted_link_is_not_followed() {
        let dir = dir("planted");
        let victim = dir.join("victim");
        std::fs::write(&victim, "untouched").unwrap();
        for guess in ["page.md.tmp", ".page.md.tmp", "page.md.new"] {
            std::os::unix::fs::symlink(&victim, dir.join(guess)).unwrap();
        }
        replace(&dir.join("page.md"), b"two").unwrap();
        assert_eq!(std::fs::read(&victim).unwrap(), b"untouched");
    }

    /// Spec 12, R-4: the check runs when the new file is ready, and a no leaves everything as it was.
    #[test]
    fn a_change_before_the_swap_stops_it() {
        let dir = dir("still");
        let path = dir.join("page.md");
        std::fs::write(&path, "one").unwrap();
        let ready = || {
            let temp = names(&dir).into_iter().find(|n| leftover_of(n).is_some());
            std::fs::read(dir.join(temp.unwrap())).unwrap() == b"two"
        };
        assert!(!replace_if(&path, b"two", &|| !ready()).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        assert_eq!(names(&dir), ["page.md"]);
        assert!(replace_if(&path, b"two", &ready).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
    }

    /// A Finder tag is an extended attribute, and a name may be as long as the disk allows.
    #[cfg(unix)]
    #[test]
    fn a_long_name_and_a_tag_stay() {
        let dir = dir("tag");
        let path = dir.join(format!("{}.md", "ñ".repeat(120)));
        std::fs::write(&path, "one").unwrap();
        let tagged = xattr::set(&path, "user.hyperme.tag", b"red").is_ok();
        let read_only = std::os::unix::fs::PermissionsExt::from_mode(0o444);
        std::fs::set_permissions(&path, read_only).unwrap();
        replace(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let tag = xattr::get(&path, "user.hyperme.tag").ok().flatten();
        assert_eq!(tag.is_some_and(|t| t == b"red"), tagged);
    }

    /// What a crash leaves is known by its name; a file of the user's own is not taken for one.
    #[test]
    fn a_leftover_is_known_by_its_name() {
        let made = temporary(&dir("leftover"), "gold.json").unwrap();
        let name = made.path().file_name().unwrap().to_str().unwrap();
        assert_eq!(leftover_of(name), Some("gold.json"), "{name}");
        for own in [
            "gold.json",
            "gold.json.tmp",
            ".gold.json.tmp",
            ".gold.json.notes.tmp",
        ] {
            assert_eq!(leftover_of(own), None, "{own}");
        }
    }
}
