//! The knowledge folder on disk (spec 12, R-1, R-3, R-4, R-6, R-7): the pages, and the log in
//! `.hyperme/` that makes a change whole or absent.
//!
//! A change is written to the log and synced, then its pages are written, then it is marked done.
//! There is one writer and it finishes what is open before it starts anything, so only the log's
//! last change can be unfinished. Its edits say what each line was and what it becomes, so
//! finishing it is applying them again.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Component, Path, PathBuf};

use hyperme_core::knowledge::change::{
    ByHand, Change, Detail, NewPage, PageEdit, PagePart, Struck,
};
use hyperme_core::knowledge::copies::{self, Names, shown};
use hyperme_core::knowledge::deleted::{at_home, keep_mark};
use hyperme_core::knowledge::fact::{self, Fact, Page};
use hyperme_core::knowledge::forget::{Forgot, Mark, taken};
use hyperme_core::knowledge::merge;
use hyperme_core::knowledge::page::{self, Applied, BrokenHeader, LineEdit, Placed, Section};
use hyperme_core::safe_write;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FOLDERS: [&str; 4] = ["people", "organisations", "contexts", "meetings"];
pub(crate) const ME: &str = "me.md";
const OWN: &str = ".hyperme";
const LOG: &str = "log.jsonl";
/// Names the one Mac that writes the folder (R-6).
const WRITER: &str = "writer";

/// Why nothing, or not everything, was written. Says no word of a page.
#[derive(Debug)]
pub enum StoreError {
    /// The folder is not there or cannot be read: nothing counts as deleted (R-7).
    NoFolder,
    /// The place of the folder, by its name, has other files, so it is not made there (R-1).
    NotOurs(String),
    /// Another Mac writes this folder (R-6).
    ReadOnly,
    /// Not a page of the folder: outside it, reached by a link, or of another name (R-1).
    NotAPage(String),
    /// The page's header cannot be read, so nothing is written to it (R-4).
    BrokenHeader(String),
    /// The page is not in the folder under any name.
    Missing(String),
    /// The line or the new page's name is not as the caller last read it: read again (R-4).
    ChangedMeanwhile(String),
    /// Another page has this new page's id: it needs one of its own.
    IdTaken(String),
    /// The page's own text would hide the new line, as a block of code never closed does.
    Hidden(String),
    /// The log or `writer` cannot be read, or is not a plain file.
    BrokenLog,
    /// An earlier change is still open, and nothing of this one was taken: `recover` first.
    EarlierOpen,
    /// The disk refused, and nothing of the change was written.
    Disk(std::io::Error),
    /// The change is in the log and `recover` finishes it: it must not be made again.
    Unfinished(Box<StoreError>),
}

/// A forgotten fact that may still be read (R-128).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct NotGone {
    pub fact: String,
    /// The page. `None` when only HyperMe's own log has it.
    pub path: Option<String>,
    /// What its lines there say. None when the page cannot be read.
    pub words: Vec<String>,
    /// The page could not be read, so it only may have it.
    pub unread: bool,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFolder => write!(f, "the knowledge folder is not there"),
            // In lines that each fit a card's (about 46 characters).
            Self::NotOurs(name) => write!(
                f,
                "A folder named {name}, in capitals or not,\nalready has other files in it.\nMove or rename it, then say this again."
            ),
            Self::ReadOnly => write!(f, "another Mac writes this knowledge folder"),
            Self::NotAPage(path) => write!(f, "{path} is not a page of the knowledge folder"),
            Self::BrokenHeader(path) => write!(f, "the header of {path} cannot be read"),
            Self::Missing(path) => write!(f, "{path} is not in the knowledge folder"),
            Self::ChangedMeanwhile(path) => write!(f, "{path} changed meanwhile"),
            Self::IdTaken(path) => write!(f, "the id of {path} is another page's"),
            Self::Hidden(path) => write!(f, "a line added to {path} would be hidden there"),
            Self::BrokenLog => write!(f, "the knowledge log cannot be read"),
            Self::EarlierOpen => write!(f, "an earlier change to the knowledge is not finished"),
            Self::Disk(error) => write!(f, "the knowledge folder: {error}"),
            Self::Unfinished(why) => write!(f, "saved, but not on its page yet: {why}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// Whether an error is the page's own and will not pass by itself: locked in Finder, no right to
/// it, a name the disk does not take. A full disk is not. If it is the whole folder that refuses,
/// the log cannot be closed either, and the change stays open.
pub(crate) fn is_the_pages_own(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{
        InvalidFilename, IsADirectory, NotADirectory, NotFound, PermissionDenied,
    };
    matches!(
        error.kind(),
        PermissionDenied | InvalidFilename | NotFound | NotADirectory | IsADirectory
    )
}

/// The ways the store writes. A test puts one in between that stops after any write.
pub trait Disk {
    /// Adds `bytes` at the end and syncs them. On an error the file is as it was.
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    /// Replaces the file if `still` holds just before the swap; false when it did not.
    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool>;
    /// [`Self::replace`], with what `write` writes piece by piece.
    fn replace_with(
        &mut self,
        path: &Path,
        write: &mut dyn FnMut(&mut dyn std::io::Write) -> std::io::Result<()>,
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        let mut bytes = Vec::new();
        write(&mut bytes)?;
        self.replace(path, &bytes, still)
    }
    /// Deletes the file if `still` holds just before; false when it did not.
    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool>;
}

#[derive(Debug, Default)]
pub struct OnDisk;

impl Disk for OnDisk {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let new = !path.exists();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        if let (true, Some(folder)) = (new, path.parent()) {
            safe_write::sync_folder(folder)?;
        }
        append_whole(&mut file, bytes, std::fs::File::sync_all)
    }

    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        safe_write::replace_if(path, bytes, still)
    }

    fn replace_with(
        &mut self,
        path: &Path,
        write: &mut dyn FnMut(&mut dyn std::io::Write) -> std::io::Result<()>,
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        safe_write::replace_with(path, write, still)
    }

    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        if !still() {
            return Ok(false);
        }
        std::fs::remove_file(path)?;
        path.parent().map_or(Ok(()), safe_write::sync_folder)?;
        Ok(true)
    }
}

/// A line of the log.
pub(crate) enum Entry {
    Change(Box<Change>),
    /// The pages that a change could not write.
    Left(Vec<String>),
}

/// A hash of some bytes, to know them again.
pub(crate) type Print = [u8; 32];

pub(crate) fn print_of(bytes: &[u8]) -> Print {
    Sha256::digest(bytes).into()
}

/// The same of a whole file, a piece in memory at a time.
fn print_of_file(path: &Path) -> std::io::Result<Print> {
    let mut file = BufReader::new(std::fs::File::open(path)?);
    let mut hash = Sha256::new();
    loop {
        let some = file.fill_buf()?;
        if some.is_empty() {
            return Ok(hash.finalize().into());
        }
        hash.update(some);
        let read = some.len();
        file.consume(read);
    }
}

/// What a change did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// Pages written now. After a recovery the caller says so: a line the user deleted between the
    /// crash and the recovery cannot be told from one never written, and is written again.
    pub written: Vec<String>,
    /// Pages the change could not be written to: the user changed that line or broke the header
    /// since, deleted or locked the page, or has one of their own at a new page's name. Theirs
    /// stays, that part of the change is not saved, and the caller says so.
    pub left: Vec<String>,
    /// After an undo, the lines on its pages that were not there before what it undid, and the
    /// caller says which: see [`KnowledgeStore::stayed`]. `None` when a page cannot be read now, so
    /// that it is not taken for "nothing stayed".
    pub stayed: Option<Vec<Stayed>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stayed {
    pub path: String,
    pub line: String,
    /// It says what the undone change brought; otherwise it was written, learned or changed since.
    pub brought: bool,
}

enum Wrote {
    Now,
    Already,
    Left,
}

impl Done {
    fn note(&mut self, path: &str, wrote: Wrote) {
        let list = match wrote {
            Wrote::Now => &mut self.written,
            Wrote::Left => &mut self.left,
            Wrote::Already => return,
        };
        if !list.iter().any(|p| p == path) {
            list.push(path.to_owned());
        }
    }
}

#[derive(Debug)]
pub struct KnowledgeStore<D = OnDisk> {
    root: PathBuf,
    /// This Mac, as `writer` names it.
    mac: String,
    disk: D,
}

impl KnowledgeStore {
    pub fn new(root: impl Into<PathBuf>, mac: &str) -> Self {
        Self::with_disk(root, mac, OnDisk)
    }
}

impl<D: Disk> KnowledgeStore<D> {
    pub fn with_disk(root: impl Into<PathBuf>, mac: &str, disk: D) -> Self {
        Self {
            root: root.into(),
            mac: mac.to_owned(),
            disk,
        }
    }

    /// Makes the folder and its parts, for the first use only: a folder that is gone later is
    /// never made again (R-7). One with other files in it is not ours, and is left as it is: on
    /// most Macs `~/HyperMe` and `~/hyperme` are the same folder, and facts must not land in
    /// somebody's copy of a repository. `.hyperme/` marks ours, so it is made first.
    pub fn create(&mut self) -> Result<(), StoreError> {
        if !is_real_dir(&self.root.join(OWN)) && self.has_other_files()? {
            let name = self.root.file_name().unwrap_or_default();
            return Err(StoreError::NotOurs(name.to_string_lossy().into_owned()));
        }
        for folder in [&OWN].into_iter().chain(&FOLDERS) {
            std::fs::create_dir_all(self.root.join(folder)).map_err(StoreError::Disk)?;
        }
        Ok(())
    }

    /// Whether something is where the folder goes. Finder's own file does not count.
    fn has_other_files(&self) -> Result<bool, StoreError> {
        let entries = match std::fs::read_dir(&self.root) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            entries => entries.map_err(StoreError::Disk)?,
        };
        for entry in entries {
            if entry.map_err(StoreError::Disk)?.file_name() != ".DS_Store" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The pages of the folder, by path inside it. Links are not followed (R-1).
    pub fn pages(&self) -> Result<Vec<String>, StoreError> {
        // Its own part is there from the start, so an unmounted disk's empty folder is told apart.
        if !is_real_dir(&self.root.join(OWN)) {
            return Err(StoreError::NoFolder);
        }
        let mut all = Vec::new();
        if self.checked(ME).is_ok_and(|p| p.exists()) {
            all.push(ME.to_owned());
        }
        for folder in FOLDERS {
            let dir = self.root.join(folder);
            if !is_real_dir(&dir) {
                continue;
            }
            for entry in std::fs::read_dir(&dir).map_err(|_| StoreError::NoFolder)? {
                let entry = entry.map_err(|_| StoreError::NoFolder)?;
                if let Some(name) = entry.file_name().to_str() {
                    let path = format!("{folder}/{name}");
                    if self.checked(&path).is_ok() {
                        all.push(path);
                    }
                }
            }
        }
        all.sort();
        Ok(all)
    }

    /// A page's text.
    pub fn read(&self, path: &str) -> Result<String, StoreError> {
        let file = self.checked(path)?;
        match std::fs::read_to_string(file) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                Err(StoreError::BrokenHeader(path.to_owned()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(StoreError::Missing(path.to_owned()))
            }
            Err(e) => Err(StoreError::Disk(e)),
        }
    }

    /// Whether this Mac may write the folder (R-6). A log that names no writer is not ours either:
    /// a sync service may not have brought `writer` yet.
    pub fn writable(&self) -> Result<bool, StoreError> {
        match self.own_file(WRITER)? {
            Some(file) => std::fs::read_to_string(file)
                .map(|mac| mac.trim() == self.mac)
                .map_err(StoreError::Disk),
            None => Ok(self.own_file(LOG)?.is_none()),
        }
    }

    /// Makes this Mac the one that writes the folder, when the user says so in Settings: the other
    /// Mac is gone, or `writer` was lost (R-6). The other one reads only from its next use on.
    pub fn take_over(&mut self) -> Result<(), StoreError> {
        self.own_file(WRITER)?;
        let writer = self.root.join(OWN).join(WRITER);
        let mac = self.mac.as_bytes();
        let done = self.disk.replace(&writer, mac, &|| true);
        done.map(|_| ()).map_err(StoreError::Disk)
    }

    /// A file of `.hyperme/`, if it is there. A link in its place is not followed (R-1).
    fn own_file(&self, name: &str) -> Result<Option<PathBuf>, StoreError> {
        let own = self.root.join(OWN);
        if !is_real_dir(&own) {
            return Err(StoreError::NoFolder);
        }
        let file = own.join(name);
        match std::fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_file() => Ok(Some(file)),
            Ok(_) => Err(StoreError::BrokenLog),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(StoreError::Disk(e)),
        }
    }

    /// Finishes a change a crash or a full disk cut short (R-3), and says what became of it.
    /// `None` when there was none. Called when the knowledge is opened, before any `commit`.
    pub fn recover(&mut self) -> Result<Option<Done>, StoreError> {
        if !self.writable()? {
            return Ok(None);
        }
        self.sweep()?;
        let Some(change) = self.open_change()? else {
            return Ok(None);
        };
        match &change.forgot {
            Some(forgot) => self.erase(&change.id, forgot),
            None => {
                self.put_right(&change)?;
                self.write_pages(&change)
            }
        }
        .map(Some)
    }

    /// The user's line came back, or went again, while a change that says what they did was cut short:
    /// it is not so any more, and what it had done to the other pages is taken back.
    fn put_right(&mut self, change: &Change) -> Result<(), StoreError> {
        let open = |why| StoreError::Unfinished(Box::new(why));
        if change.by_hand.is_none() {
            return Ok(());
        }
        let mut so = true;
        for edit in change.edits.iter().filter(|e| at_home(e)) {
            so &= !matches!(self.is_so(Edit::Line(edit)).map_err(open)?, Wrote::Left);
        }
        let back = fact::undo(change, &change.id, &change.at);
        let others = edits(&back).filter(|edit| !matches!(edit, Edit::Line(e) if at_home(e)));
        for edit in others.filter(|_| !so) {
            self.write_edit(edit).map_err(open)?;
        }
        Ok(())
    }

    /// Removes the temporary files a crash left: they hold the user's words.
    fn sweep(&self) -> Result<(), StoreError> {
        for path in self.leftovers()? {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }

    /// The temporary files of ours that are still there.
    pub(crate) fn leftovers(&self) -> Result<Vec<PathBuf>, StoreError> {
        let mut dirs = vec![self.root.clone()];
        dirs.extend(FOLDERS.iter().chain([&OWN]).map(|f| self.root.join(f)));
        let mut all = Vec::new();
        for dir in dirs.iter().filter(|d| is_real_dir(d)) {
            for entry in std::fs::read_dir(dir).map_err(StoreError::Disk)?.flatten() {
                let name = entry.file_name();
                let Some(of) = name.to_str().and_then(safe_write::leftover_of) else {
                    continue;
                };
                // The folder itself holds one file of ours; the rest there is the user's.
                if *dir != self.root || of == ME {
                    all.push(entry.path());
                }
            }
        }
        Ok(all)
    }

    /// The log's last change, when it is not marked done.
    fn open_change(&self) -> Result<Option<Change>, StoreError> {
        let Some(mut last) = self.last_logged()? else {
            return Ok(None);
        };
        if last.get("done").is_some() {
            return Ok(None);
        }
        serde_json::from_value(last["change"].take())
            .map(Some)
            .map_err(|_| StoreError::BrokenLog)
    }

    /// A change by its id, for the one undo that Commands and Learned share (R-14).
    pub fn change(&self, id: &str) -> Result<Option<Change>, StoreError> {
        let mut found = None;
        self.each_change(|change| {
            if change.id == id {
                found = Some(change);
            }
        })?;
        Ok(found)
    }

    /// What the user struck, which is not learned again of the same page (R-14, K-13).
    /// What was struck on a page is struck on the one it was merged into.
    pub fn struck(&self) -> Result<HashSet<Struck>, StoreError> {
        let (mut all, mut deleted) = (Vec::new(), HashSet::new());
        self.each_made(|_, change, left| {
            // A line that was there after all: nothing was wrong, and nothing came back.
            if change.was_not_so(left) {
                return;
            }
            if change.by_hand == Some(ByHand::Deleted) {
                deleted.insert(change.id.clone());
            }
            // One that could not be put back is as deleted as before.
            let of_deleted = change
                .undoes
                .as_ref()
                .is_some_and(|id| deleted.contains(id));
            if of_deleted
                && change
                    .edits
                    .iter()
                    .any(|e| at_home(e) && left.contains(&e.path))
            {
                return;
            }
            let merged = change.gone_pages.first();
            let merged = merged.and_then(|gone| {
                let kept = edits(&change).next()?.page().to_owned();
                Some((page::header(&gone.text).ok()?.id, kept))
            });
            if change.undoes.is_some() || !change.struck.is_empty() || merged.is_some() {
                all.push((change.id, change.undoes, change.struck, merged));
            }
        })?;
        // The last first: an undo that was itself undone takes nothing back.
        let (mut struck, mut undone) = (HashSet::new(), HashSet::new());
        let mut into: HashMap<String, String> = HashMap::new();
        for (id, undoes, words, merged) in all.into_iter().rev() {
            if undone.contains(&id) {
                continue;
            }
            undone.extend(undoes);
            for wrong in words {
                let kept = into.get(&wrong.page).cloned();
                struck.extend(kept.map(|page| Struck {
                    page,
                    words: wrong.words.clone(),
                }));
                struck.insert(wrong);
            }
            if let Some((gone, kept)) = merged {
                let last = into.get(&kept).cloned().unwrap_or(kept);
                into.insert(gone, last);
            }
        }
        Ok(struck)
    }

    /// Every change in the log, oldest first, one line in memory at a time.
    pub(crate) fn each_change(&self, mut each: impl FnMut(Change)) -> Result<(), StoreError> {
        self.each_logged(|_, mut entry| {
            if entry.get("change").is_some() {
                each(serde_json::from_value(entry["change"].take())?);
            }
            Ok(())
        })
    }

    /// The same, with the hash of all that was read: two looks read one log only when it is the same.
    pub(crate) fn each_change_printed(
        &self,
        mut each: impl FnMut(Change),
    ) -> Result<Print, StoreError> {
        self.each_entry_printed(|entry| {
            if let Entry::Change(change) = entry {
                each(*change);
            }
        })
    }

    /// The same, with the lines that say which pages could not be written.
    pub(crate) fn each_entry_printed(
        &self,
        mut each: impl FnMut(Entry),
    ) -> Result<Print, StoreError> {
        let mut hash = Sha256::new();
        self.each_line(
            |line| hash.update(line),
            |_, mut entry| {
                if entry.get("change").is_some() {
                    each(Entry::Change(serde_json::from_value(
                        entry["change"].take(),
                    )?));
                } else if let Some(left) = entry.get_mut("left") {
                    each(Entry::Left(
                        serde_json::from_value(left.take()).unwrap_or_default(),
                    ));
                }
                Ok(())
            },
        )?;
        Ok(hash.finalize().into())
    }

    /// The same, each with the place where its line starts, for [`Self::changes_at`], and with the
    /// pages it left as they were.
    pub(crate) fn each_made(
        &self,
        mut each: impl FnMut(u64, Change, &[String]),
    ) -> Result<(), StoreError> {
        let mut last: Option<(u64, Change)> = None;
        self.each_logged(|at, mut entry| {
            if entry.get("done").is_some() {
                let left: Vec<String> = match entry.get_mut("left") {
                    Some(left) => serde_json::from_value(left.take())?,
                    None => Vec::new(),
                };
                if let Some((at, change)) = last.take() {
                    each(at, change, &left);
                }
            } else if entry.get("change").is_some() {
                let next = serde_json::from_value(entry["change"].take())?;
                if let Some((at, change)) = last.replace((at, next)) {
                    each(at, change, &[]);
                }
            }
            Ok(())
        })?;
        if let Some((at, change)) = last {
            each(at, change, &[]);
        }
        Ok(())
    }

    /// The changes at these places. `false` when one of them has none: the log is not as it was.
    pub(crate) fn changes_at(
        &self,
        places: &[u64],
        mut each: impl FnMut(Change),
    ) -> Result<bool, StoreError> {
        let Some(path) = self.own_file(LOG)? else {
            return Ok(places.is_empty());
        };
        let file = std::fs::File::open(path).map_err(StoreError::Disk)?;
        let (mut file, mut line) = (BufReader::new(file), Vec::new());
        for at in places {
            line.clear();
            file.seek(SeekFrom::Start(*at))
                .and_then(|_| file.read_until(b'\n', &mut line))
                .map_err(StoreError::Disk)?;
            let entry = serde_json::from_slice::<Value>(&line).ok();
            let change = entry.and_then(|mut entry| entry.get_mut("change").map(Value::take));
            let Some(Ok(change)) = change.map(serde_json::from_value) else {
                return Ok(false);
            };
            each(change);
        }
        Ok(true)
    }

    /// Each line of the log, with the place where it starts. An error of `each` says that it cannot be
    /// read.
    fn each_logged(
        &self,
        each: impl FnMut(u64, Value) -> serde_json::Result<()>,
    ) -> Result<(), StoreError> {
        self.each_line(|_| (), each)
    }

    /// The same. `seen` has every byte that was read, a line at a time.
    fn each_line(
        &self,
        mut seen: impl FnMut(&[u8]),
        mut each: impl FnMut(u64, Value) -> serde_json::Result<()>,
    ) -> Result<(), StoreError> {
        let Some(path) = self.own_file(LOG)? else {
            return Ok(());
        };
        let file = std::fs::File::open(path).map_err(StoreError::Disk)?;
        let (mut file, mut line) = (BufReader::new(file), Vec::new());
        let (mut next, mut cut) = (0, false);
        loop {
            line.clear();
            let read = file
                .read_until(b'\n', &mut line)
                .map_err(StoreError::Disk)?;
            if read == 0 {
                return Ok(());
            }
            seen(&line);
            let at = next;
            next += read as u64;
            if line.trim_ascii().is_empty() {
                continue;
            }
            // Only the last line may be cut short: that is what a crash leaves.
            if cut {
                return Err(StoreError::BrokenLog);
            }
            let Ok(entry) = serde_json::from_slice::<Value>(&line) else {
                cut = true;
                continue;
            };
            each(at, entry).map_err(|_| StoreError::BrokenLog)?;
        }
    }

    /// The names a link can have, one page in memory at a time.
    pub fn names(&self) -> Result<Names, StoreError> {
        let mut names = Names::default();
        for path in self.pages()? {
            let text = self.read(&path).ok();
            names.add(&path, text.as_deref());
        }
        Ok(names)
    }

    /// Gives a folder from before facts showed on every page they concern those lines, as one
    /// change that can be undone (R-17). Once: `None` when it was done, undone since or not.
    pub fn add_copies(&mut self, at: &str) -> Result<Option<Done>, StoreError> {
        if self.change(copies::FIRST)?.is_some() {
            return Ok(None);
        }
        let mut all = Vec::new();
        for path in self.pages()? {
            // One that cannot be read still has its name, and a header nobody sees.
            let text = self.read(&path).unwrap_or_else(|_| "---".into());
            let id = page::header(&text).map_or_else(|_| String::new(), |h| h.id);
            all.push((id, path, text));
        }
        let pages: Vec<_> = all
            .iter()
            .map(|(id, path, text)| Page { id, path, text })
            .collect();
        self.commit(&copies::first(&pages, at)).map(Some)
    }

    /// Undoes a change (R-14), its facts' lines on other pages included, also those that came after
    /// it. It reads every page, one at a time. A page where the fact still stands is in `left`, and so
    /// is one that cannot be read, which may have it. `None` when there is no such change.
    pub fn undo(&mut self, change: &str, id: &str, at: &str) -> Result<Option<Done>, StoreError> {
        let (mut found, mut marked) = (None, Vec::new());
        self.each_change(|next| {
            marked.extend_from_slice(&next.marked);
            if next.id == change {
                found = Some(next);
                marked.clear();
            }
        })?;
        // What was forgotten does not come back (R-18), and neither does its fingerprint go.
        let Some(change) = found.filter(|c| c.forgot.is_none()) else {
            return Ok(None);
        };
        // A line put back goes where it was, and not where the user had taken it off before.
        let more = change.by_hand.is_none();
        let mut back = fact::undo(&change, id, at);
        if !more {
            keep_mark(&mut back, &marked);
        }
        self.take_back(back, more).map(Some)
    }

    /// The same for one of the facts a change brought, with the one it ended: the others stay (R-14).
    /// `None` when that change did not bring it.
    pub fn undo_fact(
        &mut self,
        change: &str,
        fact: &str,
        id: &str,
        at: &str,
    ) -> Result<Option<Done>, StoreError> {
        let (mut part, mut ended, mut later) = (None, Vec::new(), Vec::new());
        self.each_made(|_, one, left| {
            if one.was_not_so(left) {
                return;
            }
            // The user's key on "Replaces: …" is a change of its own, after the fact came in.
            let ends = |d: &Detail| d.fact == fact && d.said.is_empty() && d.against.is_some();
            if one.id == change {
                part = fact::only(&one, fact);
            } else if one.details.iter().any(ends) {
                ended.extend(one.edits);
            } else if part.is_some() {
                let of_it = |e: &PageEdit| e.edit.fact == fact;
                let stayed = |e: &PageEdit| of_it(e) && left.contains(&e.path);
                // What its own page did not take went to no other.
                if !one.edits.iter().any(|e| at_home(e) && stayed(e)) {
                    let wrote = |e: &PageEdit| of_it(e) && !stayed(e);
                    later.extend(one.edits.into_iter().filter(wrote));
                }
            }
        })?;
        let Some(mut part) = part else {
            return Ok(None);
        };
        fact::follow(&mut part, fact, &later);
        part.edits.extend(ended);
        let back = Change {
            // The rest of that change stands.
            undoes: None,
            ..fact::undo(&part, id, at)
        };
        self.take_back(back, true).map(Some)
    }

    /// Forgets a fact (R-18): `change` says which, by ids and marks. The pages that still have it are
    /// in `left`; while it is at home on one the log has it all, so it can be done again.
    pub(crate) fn forget(&mut self, change: &Change, forgot: &Forgot) -> Result<Done, StoreError> {
        if !self.writable()? {
            return Err(StoreError::ReadOnly);
        }
        if self.open_change()?.is_some() {
            return Err(StoreError::EarlierOpen);
        }
        self.log(&json!({ "change": change }))
            .map_err(StoreError::Disk)?;
        self.erase(&change.id, forgot)
    }

    /// Does what the log says was forgotten, and marks it done.
    fn erase(&mut self, change: &str, forgot: &Forgot) -> Result<Done, StoreError> {
        let open = |why| StoreError::Unfinished(Box::new(why));
        let mut done = Done::default();
        // The line at home last, and only when no other page has the fact: without it the fact is
        // not in Learned, and what stayed elsewhere could never be forgotten.
        for home in [false, true] {
            for path in self.pages().map_err(open)? {
                let wrote = self.take_lines(&path, forgot, home).map_err(open)?;
                done.note(&path, wrote);
            }
            if !done.left.is_empty() {
                break;
            }
        }
        // With no home left, as when a line came back during a stop, the user could not ask for it
        // again: the log is cut now, and the page is said.
        if done.left.is_empty() || !self.may_be_at_home(&forgot.fact).map_err(open)? {
            self.cut_log(forgot).map_err(open)?;
        }
        self.log(&json!({ "done": change, "left": done.left }))
            .map_err(|e| open(StoreError::Disk(e)))?;
        Ok(done)
    }

    /// What was forgotten and may still be read here (R-128). When no page has a fact any more and
    /// all can be read, as after the user took its last line away by hand, the log is cut now.
    pub(crate) fn not_gone(&mut self) -> Result<Vec<NotGone>, StoreError> {
        // Each Forget, with the pages it left and what is found of it.
        let mut forgets = Vec::<(String, Forgot, Vec<String>, Vec<NotGone>)>::new();
        self.each_logged(|_, mut entry| {
            if let Some(id) = entry["done"].as_str()
                && let Some((_, _, left, _)) =
                    forgets.iter_mut().find(|(change, _, _, _)| change == id)
            {
                *left = serde_json::from_value(entry["left"].take()).unwrap_or_default();
            }
            if entry.get("change").is_some() {
                let change: Change = serde_json::from_value(entry["change"].take())?;
                let forgot = change.forgot;
                forgets.extend(forgot.map(|forgot| (change.id, forgot, Vec::new(), Vec::new())));
            }
            Ok(())
        })?;
        if forgets.is_empty() {
            return Ok(Vec::new());
        }
        let mut unread = Vec::new();
        for path in self.pages()? {
            let Ok(text) = self.read(&path) else {
                unread.push(path);
                continue;
            };
            for (_, forgot, _, there) in &mut forgets {
                let has = |id: &String| text.contains(id.as_str()) && page::names_fact(&text, id);
                if has(&forgot.fact) || forgot.before.iter().any(has) {
                    let known = page::known(&text).into_iter();
                    let lines = known.filter(|(id, _)| forgot.has(id));
                    let words = lines.map(|(_, placed)| {
                        Fact::read(&placed.line).map_or(placed.line, |fact| fact.words)
                    });
                    let read = |words: String| shown(&words).trim_matches('~').to_owned();
                    there.push(NotGone {
                        fact: forgot.fact.clone(),
                        path: Some(path.clone()),
                        words: words.map(read).collect(),
                        unread: false,
                    });
                }
            }
        }
        // Of those that are on no page, the ones the log still has words of.
        let mut worded = HashSet::new();
        let only_log = |(_, _, left, there): &&(_, _, Vec<String>, Vec<_>)| {
            there.is_empty() && !left.iter().any(|path| unread.contains(path))
        };
        let looked: Vec<&Forgot> = forgets.iter().filter(only_log).map(|one| &one.1).collect();
        if !looked.is_empty() {
            self.each_change(|change| {
                let of = |fact: &str| looked.iter().any(|forgot| forgot.has(fact));
                let edits = change.edits.into_iter().map(|edit| edit.edit);
                let edits = edits.filter(|edit| edit.from.is_some() || edit.to.is_some());
                let details = change.details.into_iter().map(|detail| detail.fact);
                let facts = edits.map(|edit| edit.fact).chain(details);
                worded.extend(facts.filter(|fact| of(fact)));
            })?;
        }
        let mut all = Vec::new();
        for (_, forgot, left, mut there) in forgets {
            for path in left.into_iter().filter(|path| unread.contains(path)) {
                there.push(NotGone {
                    fact: forgot.fact.clone(),
                    path: Some(path),
                    words: Vec::new(),
                    unread: true,
                });
            }
            if there.is_empty() && worded.iter().any(|id: &String| forgot.has(id)) {
                let cut = unread.is_empty() && self.writable()? && self.cut_log(&forgot).is_ok();
                if !cut {
                    there.push(NotGone {
                        fact: forgot.fact,
                        path: None,
                        words: Vec::new(),
                        unread: false,
                    });
                }
            }
            all.extend(there);
        }
        // One may have been forgotten twice.
        let mut seen = HashSet::new();
        all.retain(|one| seen.insert((one.fact.clone(), one.path.clone())));
        Ok(all)
    }

    /// What is in the folder and is no page of it, by name, so that nobody has looked in it.
    pub(crate) fn others(&self) -> Result<Vec<String>, StoreError> {
        let pages = self.pages()?;
        let mut all = Vec::new();
        let ours = FOLDERS.map(|folder| (format!("{folder}/"), self.root.join(folder)));
        for (inside, dir) in [(String::new(), self.root.clone())].iter().chain(&ours) {
            if !is_real_dir(dir) {
                continue;
            }
            for entry in std::fs::read_dir(dir).map_err(|_| StoreError::NoFolder)? {
                let entry = entry.map_err(|_| StoreError::NoFolder)?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = format!("{inside}{name}");
                let ours = inside.is_empty()
                    && (name == OWN || FOLDERS.contains(&&*name) && is_real_dir(&entry.path()));
                // What Finder leaves in any folder holds nobody's words.
                if !ours && name != ".DS_Store" && !pages.contains(&path) {
                    all.push(path);
                }
            }
        }
        all.sort();
        Ok(all)
    }

    /// Whether some page is this fact's home, or cannot be read and may be it.
    fn may_be_at_home(&self, fact: &str) -> Result<bool, StoreError> {
        let is = |text: String| page::facts(&text).iter().any(|(id, _)| id == fact);
        Ok(self
            .pages()?
            .iter()
            .any(|path| self.read(path).map_or(true, is)))
    }

    /// Takes the marked lines off one page: those of its own facts, or those from other pages. The
    /// page is `Left` when it still has the fact, or cannot be read and may have it.
    fn take_lines(&mut self, path: &str, forgot: &Forgot, home: bool) -> Result<Wrote, StoreError> {
        loop {
            let text = match self.read(path) {
                Ok(text) => text,
                Err(StoreError::Disk(e)) if !is_the_pages_own(&e) => {
                    return Err(StoreError::Disk(e));
                }
                Err(_) => return Ok(Wrote::Left),
            };
            let Ok(header) = page::header(&text) else {
                let has = page::names_fact(&text, &forgot.fact);
                return Ok(if has { Wrote::Left } else { Wrote::Already });
            };
            let (mut new, mut at_home) = (text.clone(), Vec::new());
            for (fact, placed) in page::known(&text) {
                if fact != forgot.fact {
                    continue;
                }
                if (placed.section != Section::Others) != home {
                    at_home.push(taken(fact, placed));
                } else if forgot.lines.contains(&Mark::of(&header.id, &placed))
                    && !page::has_notes(&text, &placed)
                    && let Ok(Applied::Changed(cut)) = page::apply(&new, &taken(fact, placed))
                {
                    new = cut;
                }
            }
            // What is still to go in the second round does not count in the first.
            let mut rest = new.clone();
            for edit in at_home.iter().filter(|_| !home) {
                if let Ok(Applied::Changed(cut)) = page::apply(&rest, edit) {
                    rest = cut;
                }
            }
            let left = page::names_fact(&rest, &forgot.fact);
            if new != text {
                let Ok(file) = self.checked(path) else {
                    return Ok(Wrote::Left);
                };
                let same = || std::fs::read(&file).is_ok_and(|now| now == text.as_bytes());
                match self.disk.replace(&file, new.as_bytes(), &same) {
                    Ok(true) => {}
                    // Saved in an editor since it was read: read it again (R-4).
                    Ok(false) => continue,
                    Err(e) if is_the_pages_own(&e) => return Ok(Wrote::Left),
                    Err(e) => return Err(StoreError::Disk(e)),
                }
            }
            return Ok(match (left, new != text) {
                (true, _) => Wrote::Left,
                (false, true) => Wrote::Now,
                (false, false) => Wrote::Already,
            });
        }
    }

    /// Writes the log anew without what was forgotten, whole and swapped at once, with one line of it in
    /// memory at a time. When no line has anything of it nothing is written, not even beside it: finishing
    /// after a full disk must not need room for a second log.
    fn cut_log(&mut self, forgot: &Forgot) -> Result<(), StoreError> {
        let path = self.own_file(LOG)?.ok_or(StoreError::BrokenLog)?;
        let file = std::fs::File::open(&path).map_err(StoreError::Disk)?;
        let (mut log, mut line) = (BufReader::new(file), Vec::new());
        // Up to the first line that changes.
        let (mut hash, mut same) = (Sha256::new(), 0);
        let first = loop {
            line.clear();
            let read = log.read_until(b'\n', &mut line);
            if read.map_err(StoreError::Disk)? == 0 {
                return Ok(());
            }
            if let Some(cut) = cut_line(&line, forgot)? {
                break cut;
            }
            hash.update(&line);
            same += line.len() as u64;
        };
        let was = hash.finalize();

        let (read, mut wrong) = (Cell::new(None), None);
        let mut write = |to: &mut dyn std::io::Write| {
            let mut hash = Sha256::new();
            log.rewind()?;
            let mut left = same;
            while left > 0 {
                let some = log.fill_buf()?;
                let some = &some[..some.len().min(usize::try_from(left).unwrap_or(usize::MAX))];
                if some.is_empty() {
                    break;
                }
                hash.update(some);
                to.write_all(some)?;
                let read = some.len();
                left -= read as u64;
                log.consume(read);
            }
            line.clear();
            log.read_until(b'\n', &mut line)?;
            // Not what was looked at a moment ago.
            if hash.clone().finalize() != was
                || !matches!(cut_line(&line, forgot), Ok(Some(cut)) if cut == first)
            {
                wrong = Some(StoreError::ChangedMeanwhile(LOG.to_owned()));
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            while !line.is_empty() {
                hash.update(&line);
                match cut_line(&line, forgot) {
                    Ok(Some(cut)) => to.write_all(&cut)?,
                    Ok(None) => to.write_all(&line)?,
                    Err(why) => {
                        wrong = Some(why);
                        return Err(std::io::ErrorKind::InvalidData.into());
                    }
                }
                line.clear();
                log.read_until(b'\n', &mut line)?;
            }
            read.set(Some(Print::from(hash.finalize())));
            Ok(())
        };
        let same = || print_of_file(&path).ok() == read.get();
        let done = self.disk.replace_with(&path, &mut write, &same);
        match done {
            Ok(true) => Ok(()),
            Ok(false) => Err(StoreError::ChangedMeanwhile(LOG.to_owned())),
            Err(e) => Err(wrong.unwrap_or(StoreError::Disk(e))),
        }
    }

    /// With `more`, its facts also go to pages that they name and that have no line of them.
    fn take_back(&mut self, mut back: Change, more: bool) -> Result<Done, StoreError> {
        let mut left: Vec<String> = Vec::new();
        // A merge moves facts whole, with the page they were on.
        if back.new_pages.is_empty() && back.gone_pages.is_empty() {
            let (mut names, mut with) = (Names::default(), Vec::new());
            for path in self.pages()? {
                let text = self.read(&path).ok();
                names.add(&path, text.as_deref());
                let Some(text) = text else {
                    left.push(path);
                    continue;
                };
                let has = |e: &PageEdit| page::names_fact(&text, &e.edit.fact);
                if back.edits.iter().any(has) {
                    let id = page::header(&text).map_or_else(|_| String::new(), |h| h.id);
                    with.push((id, path, text));
                }
            }
            let pages: Vec<_> = with
                .iter()
                .map(|(id, path, text)| Page { id, path, text })
                .collect();
            let whole: Vec<_> = pages.iter().filter(|p| !p.id.is_empty()).copied().collect();
            if !more {
                // Words of the user's on another page are no reason to refuse what they ask for here.
                let theirs = |e: &PageEdit, p: &Page<'_>| {
                    p.id == e.page && page::apply(p.text, &e.edit) == Ok(Applied::Theirs)
                };
                back.edits
                    .retain(|e| at_home(e) || !pages.iter().any(|p| theirs(e, p)));
            }
            let own = back.edits.len();
            copies::spread(&mut back, &whole, &names);
            if !more {
                let spread = back.edits.split_off(own);
                let there = spread.into_iter().filter(|e| e.edit.from.is_some());
                back.edits.extend(there);
            }
            // Its own page first: what that one does not take goes to no other.
            back.edits.sort_by_key(|edit| !at_home(edit));
            left.extend(copies::behind(&back, &pages).into_iter().map(str::to_owned));
        }
        let mut done = self.commit(&back)?;
        for path in &left {
            done.note(path, Wrote::Left);
        }
        Ok(done)
    }

    /// Makes one change (R-3, R-4). Nothing is written unless every page can take it, but for a
    /// line from another page: the fact is saved at home all the same, and that page is in `left`.
    pub fn commit(&mut self, change: &Change) -> Result<Done, StoreError> {
        if !self.writable()? {
            return Err(StoreError::ReadOnly);
        }
        if self.open_change()?.is_some() {
            return Err(StoreError::EarlierOpen);
        }
        for (n, new) in change.new_pages.iter().enumerate() {
            // Two names that differ only in case are one file on most Macs.
            let same = |other: &NewPage| other.path.to_lowercase() == new.path.to_lowercase();
            if change.new_pages[..n].iter().any(same) {
                return Err(StoreError::ChangedMeanwhile(new.path.clone()));
            }
            let id = |new: &NewPage| page::header(&new.text).map(|h| h.id);
            let own = id(new).map_err(|_| StoreError::BrokenHeader(new.path.clone()))?;
            // Two pages with one id would be taken for one, and the second never written.
            let twice = change.new_pages[..n]
                .iter()
                .any(|other| id(other).as_ref() == Ok(&own));
            if twice || self.by_id(&own)?.is_some() {
                return Err(StoreError::IdTaken(new.path.clone()));
            }
            if self.checked(&new.path)?.exists() {
                return Err(StoreError::ChangedMeanwhile(new.path.clone()));
            }
        }
        // A page is taken away only as the user saw it.
        for gone in &change.gone_pages {
            let id = page::header(&gone.text).map(|h| h.id);
            let id = id.map_err(|_| StoreError::BrokenHeader(gone.path.clone()))?;
            let (path, text) = self.find(&id, &gone.path)?;
            if text != gone.text {
                return Err(StoreError::ChangedMeanwhile(gone.path.clone()));
            }
            // A copy of the file would still hold it all, and its undo would be refused.
            if let Some((copy, _)) = self.by_id_but(&id, Some(&path))? {
                return Err(StoreError::IdTaken(copy));
            }
        }
        // Each page as all its edits leave it, so two edits of one page are checked in order.
        let mut texts: Vec<(String, String)> = Vec::new();
        // What is logged: without the lines a page cannot take, and with the headings made for them.
        let mut change = change.clone();
        let (mut passed, mut kept, mut made) = (Vec::new(), Vec::new(), Vec::new());
        for edit in edits(&change) {
            let path = || edit.path().to_owned();
            let copy = edit.is_copy();
            let mut pass = || {
                passed.push(path());
                kept.push(false);
            };
            let new = change.new_pages.iter().find(|n| n.path == edit.path());
            // Known by its file: one duplicated by hand has the same id.
            let (file, text) = match new {
                Some(new) => (new.path.clone(), new.text.clone()),
                None => match self.find(edit.page(), edit.path()) {
                    Ok(found) => found,
                    Err(StoreError::Missing(_) | StoreError::BrokenHeader(_)) if copy => {
                        pass();
                        continue;
                    }
                    Err(StoreError::Disk(e)) if copy && is_the_pages_own(&e) => {
                        pass();
                        continue;
                    }
                    Err(e) => return Err(e),
                },
            };
            let at = match texts.iter().position(|(known, _)| *known == file) {
                Some(at) => at,
                None => {
                    texts.push((file, text));
                    texts.len() - 1
                }
            };
            if let Edit::Line(line) = edit
                && copy
                && cannot_take(&texts[at].1, &line.edit)
            {
                pass();
                continue;
            }
            match edit.apply(&texts[at].1) {
                // What the user did is not done for them.
                Ok(Applied::Changed(_)) if change.by_hand.is_some() && !copy => {
                    return Err(StoreError::ChangedMeanwhile(path()));
                }
                Ok(Applied::Changed(text)) => {
                    if let Edit::Line(line) = edit
                        && copy
                        && let Some(heading) = page::made_heading(&texts[at].1, &line.edit)
                    {
                        made.push(PagePart {
                            page: line.page.clone(),
                            path: line.path.clone(),
                            edit: heading,
                        });
                    }
                    texts[at].1 = text;
                }
                Ok(Applied::Already) => {}
                Ok(Applied::Theirs) => return Err(StoreError::ChangedMeanwhile(path())),
                Ok(Applied::Hidden) | Err(_) if copy => {
                    pass();
                    continue;
                }
                Ok(Applied::Hidden) => return Err(StoreError::Hidden(path())),
                Err(_) => return Err(StoreError::BrokenHeader(path())),
            }
            kept.push(true);
        }
        // The edits of facts come first in `kept`; the parts after them are never passed over.
        let mut keep = kept.into_iter();
        change.edits.retain(|_| keep.next() != Some(false));
        made.retain(|m| !change.parts.contains(m));
        change.parts.extend(made);
        if self.own_file(WRITER)?.is_none() {
            self.take_over()?;
        }
        self.log(&json!({ "change": change }))
            .map_err(StoreError::Disk)?;
        let mut done = self.write_pages(&change)?;
        for path in &passed {
            done.note(path, Wrote::Left);
        }
        Ok(done)
    }

    /// Writes a change that is in the log, and marks it done.
    fn write_pages(&mut self, change: &Change) -> Result<Done, StoreError> {
        let open = |why| StoreError::Unfinished(Box::new(why));
        let mut done = Done::default();
        for new in &change.new_pages {
            let wrote = self.write_new(new).map_err(open)?;
            done.note(&new.path, wrote);
        }
        // Without the page an undo brings back, its facts stay on the page they are on.
        let homeless = change.undoes.is_some() && !done.left.is_empty();
        // A fact that its own page did not take goes to no other.
        let mut not_home: HashSet<&str> = HashSet::new();
        let mut still: Vec<&str> = Vec::new();
        for edit in edits(change) {
            if let Edit::Line(line) = edit
                && edit.is_copy()
                && not_home.contains(line.edit.fact.as_str())
            {
                // Where it was, it still is.
                if line.edit.from.is_some() {
                    still.push(&line.path);
                }
                continue;
            }
            let wrote = if homeless {
                Wrote::Left
            } else if change.by_hand.is_some() && !edit.is_copy() {
                self.is_so(edit).map_err(open)?
            } else {
                self.write_edit(edit).map_err(open)?
            };
            if let (Edit::Line(line), Wrote::Left, false, false) =
                (edit, &wrote, edit.is_copy(), homeless)
            {
                not_home.insert(&line.edit.fact);
            }
            done.note(edit.path(), wrote);
        }
        // Last: what could not be written elsewhere is still on the page.
        let whole = done.left.is_empty();
        for gone in &change.gone_pages {
            let wrote = if whole {
                self.take_away(gone).map_err(open)?
            } else {
                Wrote::Left
            };
            done.note(&gone.path, wrote);
        }
        self.log(&json!({ "done": change.id, "left": done.left }))
            .map_err(|e| open(StoreError::Disk(e)))?;
        // For the user only: in the log it would put in doubt the other facts of that page.
        for path in still {
            done.note(path, Wrote::Left);
        }
        done.stayed = self.stayed(change).ok();
        Ok(done)
    }

    /// What an undo leaves on the pages it took something from. It only reads them, so it can be
    /// asked again at any time, as after a stop. Nothing stayed on a page that is gone.
    pub fn stayed(&self, undo: &Change) -> Result<Vec<Stayed>, StoreError> {
        let mut pages: Vec<(&str, &str)> = Vec::new();
        for edit in edits(undo).filter(|edit| edit.takes_away()) {
            if !pages.iter().any(|(id, _)| *id == edit.page()) {
                pages.push((edit.page(), edit.path()));
            }
        }
        let mut all = Vec::new();
        for (id, at) in pages {
            let (path, text) = match self.find(id, at) {
                Ok(found) => found,
                Err(StoreError::Missing(_)) => continue,
                Err(e) => return Err(e),
            };
            all.extend(merge::stayed(undo, &text).iter().map(|left| Stayed {
                path: path.clone(),
                line: left.line.to_owned(),
                brought: left.brought,
            }));
        }
        Ok(all)
    }

    fn write_new(&mut self, new: &NewPage) -> Result<Wrote, StoreError> {
        let id = page::header(&new.text)
            .map_err(|_| StoreError::BrokenLog)?
            .id;
        // Made before the crash, and perhaps renamed since: one page, never two with one id.
        if self.by_id(&id)?.is_some() {
            return Ok(Wrote::Already);
        }
        let Ok(file) = self.checked(&new.path) else {
            return Ok(Wrote::Left);
        };
        match self
            .disk
            .replace(&file, new.text.as_bytes(), &|| !file.exists())
        {
            Ok(true) => Ok(Wrote::Now),
            Ok(false) => Ok(Wrote::Left),
            Err(e) if is_the_pages_own(&e) => Ok(Wrote::Left),
            Err(e) => Err(StoreError::Disk(e)),
        }
    }

    fn take_away(&mut self, gone: &NewPage) -> Result<Wrote, StoreError> {
        let id = page::header(&gone.text)
            .map_err(|_| StoreError::BrokenLog)?
            .id;
        let (path, text) = match self.find(&id, &gone.path) {
            Ok(found) => found,
            Err(StoreError::Missing(_)) => return Ok(Wrote::Already),
            Err(StoreError::BrokenHeader(_)) => return Ok(Wrote::Left),
            Err(e) => return Err(e),
        };
        let Ok(file) = self.checked(&path) else {
            return Ok(Wrote::Left);
        };
        // Edited since: theirs stays.
        let same = || std::fs::read(&file).is_ok_and(|now| now == gone.text.as_bytes());
        if text != gone.text {
            return Ok(Wrote::Left);
        }
        match self.disk.remove(&file, &same) {
            Ok(true) => Ok(Wrote::Now),
            Ok(false) => Ok(Wrote::Left),
            Err(e) if is_the_pages_own(&e) => Ok(Wrote::Left),
            Err(e) => Err(StoreError::Disk(e)),
        }
    }

    /// Whether a page says already what an edit would make it say. Nothing is written.
    fn is_so(&self, edit: Edit<'_>) -> Result<Wrote, StoreError> {
        let text = match self.find(edit.page(), edit.path()) {
            Ok((_, text)) => text,
            Err(StoreError::Disk(e)) if !is_the_pages_own(&e) => return Err(StoreError::Disk(e)),
            Err(StoreError::NoFolder) => return Err(StoreError::NoFolder),
            Err(_) => return Ok(Wrote::Left),
        };
        Ok(match edit.apply(&text) {
            Ok(Applied::Already) => Wrote::Already,
            _ => Wrote::Left,
        })
    }

    fn write_edit(&mut self, edit: Edit<'_>) -> Result<Wrote, StoreError> {
        loop {
            let (path, text) = match self.find(edit.page(), edit.path()) {
                Ok(found) => found,
                Err(StoreError::Missing(_) | StoreError::BrokenHeader(_)) => {
                    return Ok(Wrote::Left);
                }
                Err(StoreError::Disk(e)) if is_the_pages_own(&e) => return Ok(Wrote::Left),
                Err(e) => return Err(e),
            };
            let new = match edit.apply(&text) {
                Ok(Applied::Changed(new)) => new,
                Ok(Applied::Already) => return Ok(Wrote::Already),
                Ok(Applied::Theirs | Applied::Hidden) | Err(_) => return Ok(Wrote::Left),
            };
            let Ok(file) = self.checked(&path) else {
                return Ok(Wrote::Left);
            };
            // Saved in an editor since it was read: read it again (R-4).
            let same = || std::fs::read(&file).is_ok_and(|now| now == text.as_bytes());
            match self.disk.replace(&file, new.as_bytes(), &same) {
                Ok(true) => return Ok(Wrote::Now),
                Ok(false) => {}
                Err(e) if is_the_pages_own(&e) => return Ok(Wrote::Left),
                Err(e) => return Err(StoreError::Disk(e)),
            }
        }
    }

    /// A page where it is now, with its text: by the path it was last seen at, and when that is not
    /// it any more, by the id in its header (R-7).
    fn find(&self, id: &str, at: &str) -> Result<(String, String), StoreError> {
        let mut broken = false;
        match self.read(at) {
            Ok(text) => match page::header(&text) {
                Ok(header) if header.id == id => {
                    return Ok((at.to_owned(), text));
                }
                Ok(_) => {}
                Err(_) => broken = true,
            },
            // Its folder may be gone too, with the page now in another.
            Err(StoreError::Missing(_) | StoreError::NotAPage(_)) => {}
            Err(StoreError::BrokenHeader(_)) => broken = true,
            Err(e) => return Err(e),
        }
        if let Some(found) = self.by_id(id)? {
            return Ok(found);
        }
        Err(if broken {
            StoreError::BrokenHeader(at.to_owned())
        } else {
            StoreError::Missing(at.to_owned())
        })
    }

    /// The page with this id in its header, and its text.
    fn by_id(&self, id: &str) -> Result<Option<(String, String)>, StoreError> {
        self.by_id_but(id, None)
    }

    /// The same, passing over the page at `but`.
    fn by_id_but(
        &self,
        id: &str,
        but: Option<&str>,
    ) -> Result<Option<(String, String)>, StoreError> {
        for path in self.pages()? {
            if Some(path.as_str()) != but
                && let Ok(text) = self.read(&path)
                && page::header(&text).is_ok_and(|h| h.id == id)
            {
                return Ok(Some((path, text)));
            }
        }
        Ok(None)
    }

    /// Where a page is on disk: `me.md`, or one Markdown file directly in one of the four folders,
    /// with no link on the way (R-1).
    fn checked(&self, path: &str) -> Result<PathBuf, StoreError> {
        let no = || StoreError::NotAPage(path.to_owned());
        let mut parts = Path::new(path).components();
        let (folder, name) = match (parts.next(), parts.next(), parts.next()) {
            (Some(Component::Normal(me)), None, None) if me == ME => (None, me),
            (Some(Component::Normal(folder)), Some(Component::Normal(name)), None)
                if FOLDERS.iter().any(|f| folder == *f) =>
            {
                (Some(folder), name)
            }
            _ => return Err(no()),
        };
        let name = name.to_str().ok_or_else(no)?;
        if name.starts_with('.') || !name.ends_with(".md") {
            return Err(no());
        }
        let mut file = self.root.clone();
        if let Some(folder) = folder {
            file.push(folder);
            if !is_real_dir(&file) {
                return Err(no());
            }
        }
        file.push(name);
        match std::fs::symlink_metadata(&file) {
            Ok(meta) if !meta.is_file() => Err(no()),
            _ => Ok(file),
        }
    }

    fn log(&mut self, line: &Value) -> std::io::Result<()> {
        let path = self.root.join(OWN).join(LOG);
        self.disk.append(&path, format!("{line}\n").as_bytes())
    }

    /// The log's last whole line, read from its end. What a crash left after it is cut off: it was
    /// never on disk whole, so no page was written for it. Empty lines are passed over.
    fn last_logged(&self) -> Result<Option<Value>, StoreError> {
        let Some(path) = self.own_file(LOG)? else {
            return Ok(None);
        };
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(StoreError::Disk)?;
        let len = file.metadata().map_err(StoreError::Disk)?.len();
        let mut size = 64 * 1024;
        loop {
            let from = len.saturating_sub(size);
            let mut end = Vec::new();
            file.seek(SeekFrom::Start(from))
                .and_then(|_| file.read_to_end(&mut end))
                .map_err(StoreError::Disk)?;
            let whole = end.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
            let lines = end[..whole].trim_ascii_end();
            let start = lines.iter().rposition(|b| *b == b'\n').map(|n| n + 1);
            if start.is_none() && from > 0 {
                size *= 4;
                continue;
            }
            if whole < end.len() {
                file.set_len(from + whole as u64)
                    .and_then(|()| file.sync_all())
                    .map_err(StoreError::Disk)?;
            }
            let line = &lines[start.unwrap_or(0)..];
            if line.is_empty() {
                return Ok(None);
            }
            return serde_json::from_slice(line)
                .map(Some)
                .map_err(|_| StoreError::BrokenLog);
        }
    }
}

/// A line of the log without what was forgotten. `None` when it stays as it is.
fn cut_line(line: &[u8], forgot: &Forgot) -> Result<Option<Vec<u8>>, StoreError> {
    let entry = serde_json::from_slice::<Value>(line).ok();
    let change = entry.and_then(|mut e| e.get_mut("change").map(Value::take));
    let change = change.map(serde_json::from_value::<Change>);
    let change = change.transpose().map_err(|_| StoreError::BrokenLog)?;
    let cut = change.and_then(|change| forgot.cut(&change));
    Ok(cut.map(|cut| format!("{}\n", json!({ "change": cut })).into_bytes()))
}

/// The pairs that do not agree and that the user keeps, each in the order of their ids (R-108), from every
/// change of the log in its order.
#[derive(Default)]
pub(crate) struct Both(Vec<(String, Option<String>, Option<[String; 2]>)>);

impl Both {
    pub(crate) fn take(&mut self, change: &Change) {
        if change.undoes.is_some() || change.both.is_some() {
            let (undoes, both) = (change.undoes.clone(), change.both.clone());
            self.0.push((change.id.clone(), undoes, both));
        }
    }

    pub(crate) fn settled(self) -> HashSet<[String; 2]> {
        // The last first: an undo that was itself undone takes nothing back.
        let (mut both, mut undone) = (HashSet::new(), HashSet::new());
        for (id, undoes, pair) in self.0.into_iter().rev() {
            if !undone.contains(&id) {
                undone.extend(undoes);
                both.extend(pair);
            }
        }
        both
    }
}

/// An edit of a fact's line, or of another part of a page.
#[derive(Clone, Copy)]
enum Edit<'a> {
    Line(&'a PageEdit),
    Part(&'a PagePart),
}

/// Whether a line from another page has to stay as it is on this one: it is where no fact is read,
/// or taking it away would leave the user's notes under another fact.
fn cannot_take(text: &str, edit: &LineEdit) -> bool {
    let read = page::known(text).iter().any(|(id, _)| *id == edit.fact);
    // With words typed after its id it is not read as the fact's, but it is there as given.
    let from = |(_, line): &(_, Placed)| edit.from.as_ref() == Some(line);
    let hidden =
        !read && page::names_fact(text, &edit.fact) && !page::copies(text).iter().any(from);
    let away = edit.from.as_ref().filter(|_| edit.to.is_none());
    hidden || away.is_some_and(|line| page::has_notes(text, line))
}

/// All the edits of a change, in the order they are made.
fn edits(change: &Change) -> impl Iterator<Item = Edit<'_>> {
    let lines = change.edits.iter().map(Edit::Line);
    lines.chain(change.parts.iter().map(Edit::Part))
}

impl<'a> Edit<'a> {
    fn page(self) -> &'a str {
        match self {
            Self::Line(edit) => &edit.page,
            Self::Part(edit) => &edit.page,
        }
    }

    fn path(self) -> &'a str {
        match self {
            Self::Line(edit) => &edit.path,
            Self::Part(edit) => &edit.path,
        }
    }

    /// Whether it is only of a line from another page.
    fn is_copy(self) -> bool {
        let Self::Line(edit) = self else {
            return false;
        };
        let places = edit.edit.from.iter().chain(&edit.edit.to);
        places.into_iter().all(|p| p.section == Section::Others)
    }

    fn takes_away(self) -> bool {
        match self {
            Self::Line(edit) => edit.edit.to.is_none(),
            Self::Part(edit) => edit.edit.to.is_none(),
        }
    }

    fn apply(self, text: &str) -> Result<Applied, BrokenHeader> {
        match self {
            Self::Line(edit) => page::apply(text, &edit.edit),
            Self::Part(edit) => page::apply_part(text, &edit.edit),
        }
    }
}

/// All of it on the disk, or none of it in the file: what was not saved is not finished later.
fn append_whole(
    file: &mut std::fs::File,
    bytes: &[u8],
    sync: impl Fn(&std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let was = file.metadata()?.len();
    let written = file.write_all(bytes).and_then(|()| sync(file));
    if written.is_err() {
        let _ = file.set_len(was);
    }
    written
}

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

#[cfg(test)]
mod before;

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, log: &str) -> KnowledgeStore {
        let root = std::env::temp_dir().join(format!("hyperme-kb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut store = KnowledgeStore::new(root, "this-mac");
        store.create().unwrap();
        std::fs::write(store.root.join(OWN).join(LOG), log).unwrap();
        store
    }

    fn forgot() -> Forgot {
        Forgot {
            fact: "f1".to_owned(),
            ..Forgot::default()
        }
    }

    fn logged(fact: &str, id: &str) -> String {
        let to = json!({ "section": "now", "line": format!("- says ñ and \\u00e9 (2026-03-03) ^{fact}") });
        let edit =
            json!({ "page": "p", "path": "people/P.md", "fact": fact, "from": null, "to": to });
        format!(
            "{}\n",
            json!({ "change": { "id": id, "at": "2026", "edits": [edit] } })
        )
    }

    /// AC-8b, R-18: the lines that have it lose it, and every other stays byte for byte, with every kind of
    /// line in it and whatever the last one is.
    #[test]
    fn a_cut_log_is_the_same_bytes() {
        let odd = "\n  \r\n{ \"done\" : \"c0\" }\r\n{\"other\":1}\n";
        let (ours, other) = (logged("f1", "c1"), logged("f2", "c2"));
        // As somebody else would write it: HyperMe's own way is not put on it.
        let spaced = other.replace(':', " : ");
        let mut emptied: Value = serde_json::from_str(&ours).unwrap();
        let mut change: Change = serde_json::from_value(emptied["change"].take()).unwrap();
        change.edits[0].edit.to = None;
        let emptied = format!("{}\n", json!({ "change": change }));
        for start in ["", odd, &other] {
            for end in [
                "",
                &*other,
                &spaced,
                &ours,
                ours.trim_end(),
                other.trim_end(),
                "{\"change\":{\"id",
            ] {
                let log = format!("{start}{ours}{odd}{spaced}{ours}{end}");
                let mut store = folder("cut", &log);
                store.cut_log(&forgot()).unwrap();
                let end = if end == ours.trim_end() { &ours } else { end };
                assert_eq!(
                    std::fs::read_to_string(store.root.join(OWN).join(LOG)).unwrap(),
                    format!("{start}{ours}{odd}{spaced}{ours}{end}").replace(&ours, &emptied)
                );
            }
        }
    }

    /// R-18: with nothing of it in the log no file is made, so that finishing needs no room for a second
    /// log. A change that cannot be read stops it, wherever it is, and the log is as it was.
    #[test]
    fn a_log_with_nothing_to_cut_or_a_broken_line() {
        struct Full;
        impl Disk for Full {
            fn append(&mut self, _: &Path, _: &[u8]) -> std::io::Result<()> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn replace(
                &mut self,
                _: &Path,
                _: &[u8],
                _: &dyn Fn() -> bool,
            ) -> std::io::Result<bool> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn remove(&mut self, _: &Path, _: &dyn Fn() -> bool) -> std::io::Result<bool> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
        }
        let root = folder("nothing", &logged("f2", "c2")).root;
        let mut full = KnowledgeStore::with_disk(root, "this-mac", Full);
        full.cut_log(&forgot()).unwrap();

        let (ours, broken) = (logged("f1", "c1"), "{\"change\":{\"id\":1}}\n");
        for log in [format!("{broken}{ours}"), format!("{ours}{broken}{ours}")] {
            let mut store = folder("broken", &log);
            let error = store.cut_log(&forgot()).unwrap_err();
            assert!(matches!(error, StoreError::BrokenLog), "{error}");
            let own = store.root.join(OWN);
            assert_eq!(std::fs::read_to_string(own.join(LOG)).unwrap(), log);
            assert_eq!(
                std::fs::read_dir(own).unwrap().count(),
                1,
                "nothing stays beside it"
            );
        }
    }

    /// Somebody else writes in the log while it is cut: all of it before it is read again, or a line after.
    struct Meanwhile {
        before: Option<String>,
        after: &'static [u8],
    }

    impl Disk for Meanwhile {
        fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            OnDisk.append(path, bytes)
        }
        fn replace(
            &mut self,
            path: &Path,
            bytes: &[u8],
            still: &dyn Fn() -> bool,
        ) -> std::io::Result<bool> {
            OnDisk.replace(path, bytes, still)
        }
        fn replace_with(
            &mut self,
            path: &Path,
            write: &mut dyn FnMut(&mut dyn std::io::Write) -> std::io::Result<()>,
            still: &dyn Fn() -> bool,
        ) -> std::io::Result<bool> {
            if let Some(log) = &self.before {
                std::fs::write(path, log)?;
            }
            let after = self.after;
            let mut and_then = |to: &mut dyn std::io::Write| {
                write(to)?;
                OnDisk.append(path, after)
            };
            OnDisk.replace_with(path, &mut and_then, still)
        }
        fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
            OnDisk.remove(path, still)
        }
    }

    /// The cut is refused, and the log is as the other left it.
    fn refused(name: &str, log: &str, meanwhile: Meanwhile, now: &str) {
        let root = folder(name, log).root;
        let mut store = KnowledgeStore::with_disk(root, "this-mac", meanwhile);
        let error = store.cut_log(&forgot()).unwrap_err();
        assert!(matches!(error, StoreError::ChangedMeanwhile(_)), "{error}");
        let log = std::fs::read_to_string(store.root.join(OWN).join(LOG)).unwrap();
        assert_eq!(log, now);
    }

    /// R-18: a line that is added to the log while it is written anew is not lost.
    #[test]
    fn a_log_written_to_meanwhile_stays() {
        let log = logged("f1", "c1");
        let meanwhile = Meanwhile {
            before: None,
            after: b"{}\n",
        };
        refused("after", &log, meanwhile, &format!("{log}{{}}\n"));
    }

    /// R-18: a log that is another when it is read again is not cut, when only what is before the first line
    /// to cut has changed and when only that line has. In the first, what came has the fact too, and would
    /// stay as it is.
    #[test]
    fn a_log_changed_before_it_is_read_again_stays() {
        let log = logged("f2", "c2") + &logged("f1", "c1");
        for now in [
            logged("f1", "c2") + &logged("f1", "c1"),
            logged("f2", "c2") + &logged("f1", "c3"),
        ] {
            assert_eq!(now.len(), log.len());
            let before = Some(now.clone());
            refused("before", &log, Meanwhile { before, after: b"" }, &now);
        }
    }

    /// AC-1, R-3: a log line the disk did not take is not in the log, so nothing finishes it later.
    #[test]
    fn a_line_not_synced_is_not_there() {
        let path = std::env::temp_dir().join(format!("hyperme-kb-log-{}", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        append_whole(&mut file, b"one\n", |_| Ok(())).unwrap();
        let full = |_: &std::fs::File| Err(std::io::ErrorKind::StorageFull.into());
        append_whole(&mut file, b"two\n", full).unwrap_err();
        assert_eq!(std::fs::read(&path).unwrap(), b"one\n");
        std::fs::remove_file(&path).unwrap();
    }
}
