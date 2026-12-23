//! The knowledge folder on disk (spec 12, R-1, R-3, R-4, R-6, R-7): the pages, and the log in
//! `.hyperme/` that makes a change whole or absent.
//!
//! A change is written to the log and synced, then its pages are written, then it is marked done.
//! There is one writer and it finishes what is open before it starts anything, so only the log's
//! last change can be unfinished. Its edits say what each line was and what it becomes, so
//! finishing it is applying them again.

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Component, Path, PathBuf};

use hyperme_core::knowledge::change::{Change, PageEdit};
use hyperme_core::knowledge::page::{self, Applied};
use hyperme_core::safe_write;
use serde_json::{Value, json};

const FOLDERS: [&str; 4] = ["people", "organisations", "contexts", "meetings"];
const ME: &str = "me.md";
const OWN: &str = ".hyperme";
const LOG: &str = "log.jsonl";
/// Names the one Mac that writes the folder (R-6).
const WRITER: &str = "writer";

/// Why nothing, or not everything, was written. Says no word of a page.
#[derive(Debug)]
pub enum StoreError {
    /// The folder is not there or cannot be read: nothing counts as deleted (R-7).
    NoFolder,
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
    /// The log's last change cannot be read, though it was written whole.
    BrokenLog,
    /// The disk refused. Before the log has the change, nothing was written; after, the next use
    /// finishes it.
    Disk { logged: bool, error: std::io::Error },
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFolder => write!(f, "the knowledge folder is not there"),
            Self::ReadOnly => write!(f, "another Mac writes this knowledge folder"),
            Self::NotAPage(path) => write!(f, "{path} is not a page of the knowledge folder"),
            Self::BrokenHeader(path) => write!(f, "the header of {path} cannot be read"),
            Self::Missing(path) => write!(f, "{path} is not in the knowledge folder"),
            Self::ChangedMeanwhile(path) => write!(f, "{path} changed meanwhile"),
            Self::BrokenLog => write!(f, "the knowledge log cannot be read"),
            Self::Disk { error, .. } => write!(f, "the knowledge folder: {error}"),
        }
    }
}

impl std::error::Error for StoreError {}

fn before_log(error: std::io::Error) -> StoreError {
    StoreError::Disk {
        logged: false,
        error,
    }
}

fn after_log(error: std::io::Error) -> StoreError {
    StoreError::Disk {
        logged: true,
        error,
    }
}

/// The two ways the store writes. A test puts one in between that stops after any write.
pub trait Disk {
    /// Adds `bytes` at the end and syncs them. On an error the file is as it was.
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    fn replace(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
}

#[derive(Debug, Default)]
pub struct OnDisk;

impl Disk for OnDisk {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        let was = file.metadata()?.len();
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        if written.is_err() {
            let _ = file.set_len(was);
        }
        written
    }

    fn replace(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        safe_write::replace(path, bytes)
    }
}

/// What a change did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// Pages whose line the user had changed between a crash and the recovery, or whose header
    /// they broke, or that they deleted: theirs stays, and the caller says so.
    pub left: Vec<String>,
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
    /// never made again (R-7).
    pub fn create(&mut self) -> Result<(), StoreError> {
        for folder in FOLDERS.iter().chain([&OWN]) {
            std::fs::create_dir_all(self.root.join(folder)).map_err(before_log)?;
        }
        Ok(())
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
            Err(e) => Err(before_log(e)),
        }
    }

    /// Whether this Mac may write the folder (R-6).
    pub fn writable(&self) -> Result<bool, StoreError> {
        match std::fs::read_to_string(self.root.join(OWN).join(WRITER)) {
            Ok(mac) => Ok(mac.trim() == self.mac),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(before_log(e)),
        }
    }

    /// Finishes a change a crash cut short (R-3). `None` when there was none.
    pub fn recover(&mut self) -> Result<Option<Done>, StoreError> {
        if !is_real_dir(&self.root.join(OWN)) {
            return Err(StoreError::NoFolder);
        }
        if !self.writable()? {
            return Ok(None);
        }
        let Some(last) = self.last_logged()? else {
            return Ok(None);
        };
        if last.get("done").is_some() {
            return Ok(None);
        }
        let change = last.get("change").cloned().ok_or(StoreError::BrokenLog)?;
        let change: Change = serde_json::from_value(change).map_err(|_| StoreError::BrokenLog)?;
        self.write_pages(&change).map(Some)
    }

    /// Makes one change (R-3, R-4). Nothing is written unless every page can take it.
    pub fn commit(&mut self, change: &Change) -> Result<Done, StoreError> {
        self.recover()?;
        if !self.writable()? {
            return Err(StoreError::ReadOnly);
        }
        for new in &change.new_pages {
            page::header(&new.text).map_err(|_| StoreError::BrokenHeader(new.path.clone()))?;
            if self.checked(&new.path)?.exists() {
                return Err(StoreError::ChangedMeanwhile(new.path.clone()));
            }
        }
        // Each page as all its edits leave it, so two edits of one page are checked in order.
        let mut texts: Vec<(&str, String)> = Vec::new();
        for edit in &change.edits {
            let new = change.new_pages.iter().find(|n| n.path == edit.path);
            let at = match texts.iter().position(|(page, _)| *page == edit.page) {
                Some(at) => at,
                None => {
                    let text = match new {
                        Some(new) => new.text.clone(),
                        None => self.find(edit)?.1,
                    };
                    texts.push((&edit.page, text));
                    texts.len() - 1
                }
            };
            match page::apply(&texts[at].1, &edit.edit) {
                Ok(Applied::Changed(text)) => texts[at].1 = text,
                Ok(Applied::Already) => {}
                Ok(Applied::Theirs) => {
                    return Err(StoreError::ChangedMeanwhile(edit.path.clone()));
                }
                Err(_) => return Err(StoreError::BrokenHeader(edit.path.clone())),
            }
        }
        let own = self.root.join(OWN);
        if !own.join(WRITER).exists() {
            self.disk
                .replace(&own.join(WRITER), self.mac.as_bytes())
                .map_err(before_log)?;
        }
        self.log(&json!({ "change": change })).map_err(before_log)?;
        self.write_pages(change)
    }

    fn write_pages(&mut self, change: &Change) -> Result<Done, StoreError> {
        let mut done = Done::default();
        for new in &change.new_pages {
            let file = self.checked(&new.path)?;
            // There already: this change made it before the crash, or the user has their own.
            if !file.exists() {
                self.disk
                    .replace(&file, new.text.as_bytes())
                    .map_err(after_log)?;
            }
        }
        for edit in &change.edits {
            if !self.write_line(edit)? {
                done.left.push(edit.path.clone());
            }
        }
        self.log(&json!({ "done": change.id, "left": done.left }))
            .map_err(after_log)?;
        Ok(done)
    }

    /// False when the page keeps what the user did to it.
    fn write_line(&mut self, edit: &PageEdit) -> Result<bool, StoreError> {
        loop {
            let (path, text) = match self.find(edit) {
                Ok(found) => found,
                Err(StoreError::Missing(_) | StoreError::BrokenHeader(_)) => return Ok(false),
                Err(e) => return Err(e),
            };
            match page::apply(&text, &edit.edit) {
                Ok(Applied::Changed(new)) => {
                    // Saved in an editor since it was read a moment ago: read it again (R-4).
                    if self.read(&path)? != text {
                        continue;
                    }
                    let file = self.checked(&path)?;
                    self.disk
                        .replace(&file, new.as_bytes())
                        .map_err(after_log)?;
                    return Ok(true);
                }
                Ok(Applied::Already) => return Ok(true),
                Ok(Applied::Theirs) | Err(_) => return Ok(false),
            }
        }
    }

    /// The page an edit is for, where it is now, with its text: by its path, and when that is not
    /// it any more, by the id in its header (R-7).
    fn find(&self, edit: &PageEdit) -> Result<(String, String), StoreError> {
        let mut broken = false;
        match self.read(&edit.path) {
            Ok(text) => match page::header(&text) {
                Ok(header) if header.id == edit.page => return Ok((edit.path.clone(), text)),
                Ok(_) => {}
                Err(_) => broken = true,
            },
            Err(StoreError::Missing(_)) => {}
            Err(e) => return Err(e),
        }
        for path in self.pages()? {
            if let Ok(text) = self.read(&path)
                && page::header(&text).is_ok_and(|h| h.id == edit.page)
            {
                return Ok((path, text));
            }
        }
        Err(if broken {
            StoreError::BrokenHeader(edit.path.clone())
        } else {
            StoreError::Missing(edit.path.clone())
        })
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
    /// never on disk whole, so no page was written for it.
    fn last_logged(&self) -> Result<Option<Value>, StoreError> {
        let path = self.root.join(OWN).join(LOG);
        let mut file = match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(before_log(e)),
        };
        let len = file.metadata().map_err(before_log)?.len();
        let mut size = 64 * 1024;
        loop {
            let from = len.saturating_sub(size);
            let mut end = Vec::new();
            file.seek(SeekFrom::Start(from))
                .and_then(|_| file.read_to_end(&mut end))
                .map_err(before_log)?;
            let whole = end.iter().rposition(|b| *b == b'\n').map(|n| n + 1);
            let start = whole.and_then(|w| end[..w - 1].iter().rposition(|b| *b == b'\n'));
            match (whole, start) {
                (Some(whole), start) if start.is_some() || from == 0 => {
                    if whole < end.len() {
                        file.set_len(from + whole as u64)
                            .and_then(|()| file.sync_all())
                            .map_err(before_log)?;
                    }
                    let line = &end[start.map_or(0, |s| s + 1)..whole];
                    return serde_json::from_slice(line)
                        .map(Some)
                        .map_err(|_| StoreError::BrokenLog);
                }
                (None, _) if from == 0 => {
                    file.set_len(0).map_err(before_log)?;
                    return Ok(None);
                }
                _ => size *= 4,
            }
        }
    }
}

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}
