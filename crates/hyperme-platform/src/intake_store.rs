//! What learning has read and what waits for the user's yes (spec 12, `intake.md`, R-60, R-61, R-65
//! and R-75), in a file of its own: `knowledge.sqlite3`. Nothing joins it to the rest, and it holds the
//! most private words there are, so what is deleted from it is overwritten.
//!
//! An answer is stored whole before any page is written ([`IntakeStore::keep`]). [`IntakeStore::finish`]
//! then puts on the pages what can be saved, and after a stop it is the same call that goes on: a change
//! that is in the folder's log already is not made again.

use std::collections::HashSet;
use std::path::Path;

use hyperme_core::knowledge::change::{Change, PageEdit, SourceKind, Struck};
use hyperme_core::knowledge::copies::{Names, spread};
use hyperme_core::knowledge::fact::{self, Page};
use hyperme_core::knowledge::intake::{Ask, Base, Checked, Why, plan};
use hyperme_core::knowledge::page::{self, Placed, Section};
use hyperme_core::knowledge::who::Known;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::deleted;
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};

/// One entry per schema version: entry n takes `user_version` from n to n + 1.
const MIGRATIONS: &[&str] = &[
    // 1: ids of what was read, and the facts on their way to a page.
    "CREATE TABLE read (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL,
        source TEXT NOT NULL,
        at TEXT NOT NULL,
        ended TEXT NOT NULL
    );
    CREATE INDEX read_source ON read(kind, source);
    CREATE TABLE piece (
        kind TEXT NOT NULL,
        source TEXT NOT NULL,
        piece TEXT NOT NULL,
        PRIMARY KEY (kind, source, piece)
    ) WITHOUT ROWID;
    -- `change` is the change that saves it; without one it waits.
    CREATE TABLE fact (
        id TEXT PRIMARY KEY,
        read TEXT NOT NULL,
        change TEXT,
        body TEXT NOT NULL
    );
    -- The changes that saved facts of a read, to undo them together.
    CREATE TABLE saved (
        read TEXT NOT NULL,
        change TEXT NOT NULL,
        PRIMARY KEY (read, change)
    ) WITHOUT ROWID;
    -- Every request made, and what it cost in millionths of a dollar: the most it could until known.
    CREATE TABLE call (
        id INTEGER PRIMARY KEY,
        read TEXT NOT NULL,
        at TEXT NOT NULL,
        cost INTEGER NOT NULL,
        tries INTEGER NOT NULL DEFAULT 1
    );",
    // 2: what the user discarded, as marks: whom it was about and its words (L-4).
    "CREATE TABLE discarded (
        page TEXT NOT NULL,
        words TEXT NOT NULL,
        PRIMARY KEY (page, words)
    ) WITHOUT ROWID;",
];

/// How a read ended (R-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Facts,
    Nothing,
    /// The model answered in another form, or not at all.
    Failed,
    /// Its answer stopped halfway.
    CutOff,
}

impl Ended {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Facts, "facts"),
        (Self::Nothing, "nothing"),
        (Self::Failed, "failed"),
        (Self::CutOff, "cut off"),
    ];

    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(e, _)| *e == self)
            .map_or("", |(_, name)| name)
    }
}

/// Says no word of a fact.
#[derive(Debug)]
pub enum IntakeError {
    Store(rusqlite::Error),
    /// Its file is from a newer HyperMe, or a row of it cannot be read.
    Unreadable,
    Folder(StoreError),
}

impl std::fmt::Display for IntakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(e) => write!(f, "what waits to be learned: {e}"),
            Self::Unreadable => write!(f, "what waits to be learned cannot be read"),
            Self::Folder(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for IntakeError {}

impl From<rusqlite::Error> for IntakeError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Store(e)
    }
}

impl From<StoreError> for IntakeError {
    fn from(e: StoreError) -> Self {
        Self::Folder(e)
    }
}

/// What an undo of a read did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Undone {
    /// Facts whose line the user changed since: they stay, and are listed.
    pub stay: Vec<String>,
    /// Pages the undo could not be written to.
    pub left: Vec<String>,
}

#[derive(Debug)]
pub struct IntakeStore {
    db: Connection,
}

fn kind_name(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Mail => "mail",
        SourceKind::Question => "question",
        SourceKind::Task => "task",
        SourceKind::Meeting => "meeting",
    }
}

fn body(fact: &Checked) -> Result<String, IntakeError> {
    serde_json::to_string(fact).map_err(|_| IntakeError::Unreadable)
}

/// The facts that can be read. One that cannot stays where it is, and takes no other with it.
fn facts(rows: Vec<(String, String)>) -> Vec<(String, Checked)> {
    let fact = |(id, body): (String, String)| Some((id, serde_json::from_str(&body).ok()?));
    rows.into_iter().filter_map(fact).collect()
}

/// A waiting fact as it was, to put it back where it stood.
#[derive(Clone)]
pub(crate) struct Was {
    place: i64,
    /// The change that is to save it, when it has the user's yes.
    pub(crate) change: Option<String>,
    pub(crate) id: String,
    pub(crate) fact: Checked,
}

/// The folder as it is now, one copy of each page.
pub(crate) struct Folder {
    pages: Vec<(String, String, String)>,
    /// The paths of those that cannot be read. Among them, the ones with no text, and those with no
    /// header at all.
    unread: Vec<String>,
    no_text: Vec<String>,
    notes: Vec<String>,
    known: Vec<Known>,
    files: Names,
}

impl Folder {
    pub(crate) fn read<D: Disk>(store: &KnowledgeStore<D>) -> Result<Self, StoreError> {
        Self::read_some(store, |_, _, _| true)
    }

    /// Every name, and the text of those pages that `keep` says, by id, path and text: of the others one
    /// at a time is in memory.
    pub(crate) fn read_some<D: Disk>(
        store: &KnowledgeStore<D>,
        mut keep: impl FnMut(&str, &str, &str) -> bool,
    ) -> Result<Self, StoreError> {
        let mut folder = Self {
            pages: Vec::new(),
            unread: Vec::new(),
            no_text: Vec::new(),
            notes: Vec::new(),
            known: Vec::new(),
            files: Names::default(),
        };
        for path in store.pages()? {
            let text = store.read(&path).ok();
            folder.files.add(&path, text.as_deref());
            folder.known.extend(Known::of(&path, text.as_deref()));
            match &text {
                None => folder.no_text.push(path.clone()),
                Some(text) if !page::has_header(text) => folder.notes.push(path.clone()),
                Some(_) => {}
            }
            match text.and_then(|t| page::header(&t).ok().map(|h| (t, h))) {
                Some((text, header)) => {
                    if keep(&header.id, &path, &text) {
                        folder.pages.push((header.id, path, text));
                    }
                }
                None => folder.unread.push(path),
            }
        }
        Ok(folder)
    }

    /// What `with` makes of the folder as it is.
    pub(crate) fn with<T>(
        &self,
        struck: &HashSet<Struck>,
        waiting: &[Checked],
        with: impl FnOnce(&Base<'_>) -> T,
    ) -> T {
        with(&Base {
            pages: &self.pages(),
            known: &self.known,
            files: &self.files,
            struck,
            waiting,
        })
    }

    /// The paths of the pages that cannot be read.
    pub(crate) fn unread(&self) -> &[String] {
        &self.unread
    }

    pub(crate) fn known(&self) -> &[Known] {
        &self.known
    }

    pub(crate) fn files(&self) -> &Names {
        &self.files
    }

    /// A page that [`Self::read_some`] did not keep.
    pub(crate) fn put(&mut self, id: &str, path: &str, text: String) {
        self.pages.push((id.to_owned(), path.to_owned(), text));
    }

    /// The names stay.
    pub(crate) fn drop_texts(&mut self) {
        self.pages.clear();
    }

    /// Those of which not even the text can: nothing counts as deleted meanwhile (R-143).
    pub(crate) fn no_text(&self) -> &[String] {
        &self.no_text
    }

    /// Those with a text and no header at all: notes of the user's own.
    pub(crate) fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Whether some page is this fact's home.
    pub(crate) fn has(&self, fact: &str) -> bool {
        let there = |text: &str| page::facts(text).iter().any(|(id, _)| id == fact);
        self.pages.iter().any(|(_, _, text)| there(text))
    }

    fn pages(&self) -> Vec<Page<'_>> {
        let all = self.pages.iter();
        all.map(|(id, path, text)| Page { id, path, text })
            .collect()
    }
}

impl IntakeStore {
    /// Opens or creates the file. One written by a newer HyperMe is refused rather than changed.
    pub fn open(path: &Path) -> Result<Self, IntakeError> {
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "secure_delete", "ON")?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let version = usize::try_from(version).unwrap_or(usize::MAX);
        if version > MIGRATIONS.len() {
            return Err(IntakeError::Unreadable);
        }
        for (n, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = db.transaction()?;
            tx.execute_batch(migration)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", n + 1))?;
            tx.commit()?;
        }
        Ok(Self { db })
    }

    /// The pieces of a source that were read, by id: they are not read again (R-60).
    pub fn pieces(&self, kind: SourceKind, source: &str) -> Result<HashSet<String>, IntakeError> {
        let mut all = self
            .db
            .prepare("SELECT piece FROM piece WHERE kind = ?1 AND source = ?2")?;
        let all = all.query_map([kind_name(kind), source], |r| r.get(0))?;
        Ok(all.collect::<Result<_, _>>()?)
    }

    /// Keeps an answer whole, before any page is written (R-61). `facts` have the ids they will have
    /// on their pages; those that wait for nothing are to be saved by `change`. The same read kept
    /// twice is kept once: `false`.
    pub fn keep(
        &mut self,
        ask: &Ask,
        facts: &[(String, Checked)],
        change: &str,
        at: &str,
    ) -> Result<bool, IntakeError> {
        let ended = if facts.is_empty() {
            Ended::Nothing
        } else {
            Ended::Facts
        };
        let tx = self.db.transaction()?;
        if !Self::note(&tx, ask, ended, at)? {
            return Ok(false);
        }
        for piece in &ask.new {
            tx.execute(
                "INSERT OR IGNORE INTO piece (kind, source, piece) VALUES (?1, ?2, ?3)",
                params![kind_name(ask.kind()), ask.source_id(), piece],
            )?;
        }
        for (id, fact) in facts {
            let change = fact.waits.is_empty().then_some(change);
            tx.execute(
                "INSERT INTO fact (id, read, change, body) VALUES (?1, ?2, ?3, ?4)",
                params![id, ask.read, change, body(fact)?],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    /// A read that gave nothing to keep, for the user to see. Its pieces are still to be read.
    pub fn ended_badly(&mut self, ask: &Ask, ended: Ended, at: &str) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        Self::note(&tx, ask, ended, at)?;
        Ok(tx.commit()?)
    }

    /// Notes how a read ended, over one that ended badly. `false` when it had ended well.
    fn note(tx: &Transaction<'_>, ask: &Ask, ended: Ended, at: &str) -> Result<bool, IntakeError> {
        let done = tx.execute(
            "INSERT INTO read (id, kind, source, at, ended) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET at = ?4, ended = ?5 WHERE ended IN ('failed', 'cut off')",
            params![ask.read, kind_name(ask.kind()), ask.source_id(), at, ended.name()],
        )?;
        Ok(done == 1)
    }

    /// How a read ended, `None` when it was never made.
    pub fn ended(&self, read: &str) -> Result<Option<Ended>, IntakeError> {
        let name = self
            .db
            .query_row("SELECT ended FROM read WHERE id = ?1", [read], |r| {
                r.get::<_, String>(0)
            });
        let name = name.optional()?;
        Ok(name.and_then(|name| Ended::ALL.iter().find(|(_, n)| *n == name).map(|(e, _)| *e)))
    }

    /// How often a read was tried.
    pub(crate) fn tries(&self, read: &str) -> Result<u32, IntakeError> {
        let count = "SELECT coalesce(sum(tries), 0) FROM call WHERE read = ?1";
        Ok(self.db.query_row(count, [read], |r| r.get(0))?)
    }

    /// What the requests of this month cost, in millionths of a dollar, and how many this day had.
    /// `at` is now, in RFC 3339.
    pub fn spent(&self, at: &str) -> Result<(i64, u32), IntakeError> {
        let sums =
            "SELECT coalesce(sum(cost), 0), coalesce(sum(substr(at, 1, 10) = substr(?1, 1, 10)), 0)
             FROM call WHERE substr(at, 1, 7) = substr(?1, 1, 7)";
        Ok(self
            .db
            .query_row(sums, [at], |r| Ok((r.get(0)?, r.get(1)?)))?)
    }

    /// Counts a request about to be made, at the most it can cost.
    pub(crate) fn call(&mut self, read: &str, most: i64, at: &str) -> Result<i64, IntakeError> {
        let call = "INSERT INTO call (read, at, cost) VALUES (?1, ?2, ?3)";
        self.db.execute(call, params![read, at, most])?;
        Ok(self.db.last_insert_rowid())
    }

    /// What it did cost, and as how many tries it counts.
    pub(crate) fn settle(&mut self, call: i64, cost: i64, tries: u32) -> Result<(), IntakeError> {
        let set = "UPDATE call SET cost = ?2, tries = ?3 WHERE id = ?1";
        self.db.execute(set, params![call, cost, tries])?;
        Ok(())
    }

    /// What waits for the user, with its id, oldest first.
    pub fn waiting(&self) -> Result<Vec<(String, Checked)>, IntakeError> {
        let mut all = Vec::new();
        self.each_waiting(|id, fact| {
            all.push((id, fact));
            Ok::<_, IntakeError>(())
        })?;
        Ok(all)
    }

    /// The same, one in memory at a time. One that cannot be read is passed over.
    pub(crate) fn each_waiting<E: From<IntakeError>>(
        &self,
        mut each: impl FnMut(String, Checked) -> Result<(), E>,
    ) -> Result<(), E> {
        let store = |e| E::from(IntakeError::Store(e));
        let all = "SELECT id, body FROM fact WHERE change IS NULL ORDER BY rowid";
        let mut all = self.db.prepare(all).map_err(store)?;
        let mut rows = all.query([]).map_err(store)?;
        while let Some(row) = rows.next().map_err(store)? {
            let body: String = row.get(1).map_err(store)?;
            if let Ok(fact) = serde_json::from_str(&body) {
                each(row.get(0).map_err(store)?, fact)?;
            }
        }
        Ok(())
    }

    /// What has the user's yes and is not on its page yet, oldest first.
    pub fn kept(&self) -> Result<Vec<(String, Checked)>, IntakeError> {
        let mut all = self
            .db
            .prepare("SELECT id, body FROM fact WHERE change IS NOT NULL ORDER BY rowid")?;
        let rows = all.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(facts(rows.collect::<Result<_, _>>()?))
    }

    /// A fact that waits, or has a yes and is not on its page, as it is.
    pub(crate) fn was(&self, id: &str) -> Result<Option<Was>, IntakeError> {
        let row = "SELECT rowid, change, body FROM fact WHERE id = ?1";
        let row = self.db.query_row(row, [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))
        });
        let Some((place, change, body)) = row.optional()? else {
            return Ok(None);
        };
        Ok(Some(Was {
            place,
            change,
            id: id.to_owned(),
            fact: serde_json::from_str(&body).map_err(|_| IntakeError::Unreadable)?,
        }))
    }

    /// Puts facts back as they were, to wait again. With `all_of_them` also one that is not there any
    /// more or has a yes; without it, those got an answer of their own and keep it.
    pub(crate) fn put_back(&mut self, all: &[Was], all_of_them: bool) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        for was in all {
            let body = body(&was.fact)?;
            let there = tx.execute(
                "UPDATE fact SET body = ?2, change = NULL WHERE id = ?1 AND (change IS NULL OR ?3)",
                params![was.id, body, all_of_them],
            )?;
            if there == 0 && all_of_them {
                tx.execute(
                    "INSERT INTO fact (rowid, id, read, change, body)
                     VALUES ((SELECT ?1 WHERE NOT EXISTS (SELECT 1 FROM fact WHERE rowid = ?1)), ?2, ?3, NULL, ?4)",
                    params![was.place, was.id, was.fact.from.read, body],
                )?;
            }
        }
        Ok(tx.commit()?)
    }

    /// The user's no to one, its yes included when it is not on its page yet. Its words are not asked
    /// again: only their mark is kept.
    pub(crate) fn discard(&mut self, was: &Was) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM fact WHERE id = ?1", [&was.id])?;
        if let Some(mark) = was.fact.mark() {
            tx.execute(
                "INSERT OR IGNORE INTO discarded (page, words) VALUES (?1, ?2)",
                [mark.page, mark.words],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Takes the user's no back.
    pub(crate) fn not_discarded(&mut self, was: &Was) -> Result<(), IntakeError> {
        if let Some(mark) = was.fact.mark() {
            self.db.execute(
                "DELETE FROM discarded WHERE page = ?1 AND words = ?2",
                [mark.page, mark.words],
            )?;
        }
        self.put_back(std::slice::from_ref(was), true)
    }

    /// The marks of what the user discarded.
    pub fn discarded(&self) -> Result<HashSet<Struck>, IntakeError> {
        let mut all = self.db.prepare("SELECT page, words FROM discarded")?;
        let all = all.query_map([], |r| {
            Ok(Struck {
                page: r.get(0)?,
                words: r.get(1)?,
            })
        })?;
        Ok(all.collect::<Result<_, _>>()?)
    }

    /// Takes away what still waits from the sources of a kind that are no longer `there`, and the marks of
    /// what was read of them (R-90). A fact the user said yes to stays.
    pub fn drop_gone(
        &mut self,
        kind: SourceKind,
        there: impl Fn(&str) -> bool,
    ) -> Result<(), IntakeError> {
        let kind = kind_name(kind);
        let sources: Vec<String> = {
            let mut all = self
                .db
                .prepare("SELECT DISTINCT source FROM read WHERE kind = ?1")?;
            all.query_map([kind], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        let tx = self.db.transaction()?;
        for source in sources.iter().filter(|source| !there(source)) {
            tx.execute(
                "DELETE FROM fact WHERE change IS NULL
                 AND read IN (SELECT id FROM read WHERE kind = ?1 AND source = ?2)",
                [kind, source],
            )?;
            tx.execute(
                "DELETE FROM read WHERE kind = ?1 AND source = ?2
                 AND id NOT IN (SELECT read FROM fact)",
                [kind, source],
            )?;
            // With a read that stays, its marks stay: it is not made again.
            tx.execute(
                "DELETE FROM piece WHERE kind = ?1 AND source = ?2
                 AND NOT EXISTS (SELECT 1 FROM read WHERE kind = ?1 AND source = ?2)",
                [kind, source],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// How many facts of the file cannot be read, for the user to know.
    pub fn unreadable(&self) -> Result<usize, IntakeError> {
        let mut all = self.db.prepare("SELECT body FROM fact")?;
        let (mut rows, mut count) = (all.query([])?, 0);
        while let Some(row) = rows.next()? {
            let body: String = row.get(0)?;
            count += usize::from(serde_json::from_str::<Checked>(&body).is_err());
        }
        Ok(count)
    }

    /// The facts that a change is to save.
    fn to_save(&self, change: &str) -> Result<Vec<(String, Checked)>, IntakeError> {
        let mut all = self
            .db
            .prepare("SELECT id, body FROM fact WHERE change = ?1 ORDER BY rowid")?;
        let rows = all.query_map([change], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(facts(rows.collect::<Result<_, _>>()?))
    }

    /// The user's yes: these facts, as the answer left them, are to be saved by `change`; one that
    /// still waits for something else goes on waiting. All of one read, so that it can be undone.
    pub fn accept(
        &mut self,
        accepted: &[(String, Checked)],
        change: &str,
    ) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        for (id, fact) in accepted {
            let change = fact
                .waits
                .is_empty()
                .then(|| format!("{change}-{}", fact.from.read));
            tx.execute(
                "UPDATE fact SET change = ?2, body = ?3 WHERE id = ?1 AND change IS NULL",
                params![id, change, body(fact)?],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// The user's no.
    pub fn refuse(&mut self, ids: &[String]) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM fact WHERE id = ?1 AND change IS NULL", [id])?;
        }
        Ok(tx.commit()?)
    }

    /// Forget (R-18): takes away the facts of `gone`, and leaves those of `cut` as they are given,
    /// without the forgotten words. Only of what waits.
    pub(crate) fn forget(
        &mut self,
        gone: &[String],
        cut: &[(String, Checked)],
    ) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        for id in gone {
            tx.execute("DELETE FROM fact WHERE id = ?1 AND change IS NULL", [id])?;
        }
        for (id, fact) in cut {
            tx.execute(
                "UPDATE fact SET body = ?2 WHERE id = ?1 AND change IS NULL",
                params![id, body(fact)?],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Puts on their pages all the facts that wait for nothing, one change for each read, and gives
    /// back how many were saved. Called after [`Self::keep`] and [`Self::accept`], and when the
    /// knowledge is opened: what a stop left is finished, and nothing is saved twice.
    pub fn finish<D: Disk>(
        &mut self,
        folder: &mut KnowledgeStore<D>,
        at: &str,
    ) -> Result<usize, IntakeError> {
        deleted::look(folder, at)?;
        let changes: Vec<String> = {
            let mut all = self.db.prepare("SELECT change FROM fact WHERE change IS NOT NULL GROUP BY change ORDER BY min(rowid)")?;
            all.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?
        };
        let mut count = 0;
        for change in changes {
            count += self.save(folder, &change, at)?;
        }
        Ok(count)
    }

    fn save<D: Disk>(
        &mut self,
        folder: &mut KnowledgeStore<D>,
        id: &str,
        at: &str,
    ) -> Result<usize, IntakeError> {
        let mut again = true;
        while folder.change(id)?.is_none() {
            let facts = self.to_save(id)?;
            if facts.is_empty() {
                return Ok(0);
            }
            let now = Folder::read(folder)?;
            let pages = now.pages();
            let planned = now.with(&HashSet::new(), &[], |base| plan(&facts, base, id, at));
            if !planned.left.is_empty() {
                self.no_page(&planned.left)?;
                continue;
            }
            match folder.commit(&planned.change) {
                Ok(_) => break,
                // The user wrote on that page just now.
                Err(StoreError::ChangedMeanwhile(_)) if again => again = false,
                // One page that cannot take its facts does not hold back the others.
                Err(
                    StoreError::ChangedMeanwhile(path)
                    | StoreError::Hidden(path)
                    | StoreError::BrokenHeader(path)
                    | StoreError::Missing(path)
                    | StoreError::NotAPage(path),
                ) => {
                    let page = pages.iter().find(|p| p.path == path).map(|p| p.id);
                    let there = facts.iter().filter(|(_, f)| f.home.as_deref() == page);
                    let there: Vec<_> = there.map(|(id, _)| id.clone()).collect();
                    if page.is_none() || there.is_empty() {
                        return Err(StoreError::ChangedMeanwhile(path).into());
                    }
                    self.no_page(&there)?;
                }
                Err(e) => return Err(e.into()),
            }
        }
        // It is in the log, but a page that is locked took nothing: what is not on its page waits.
        let now = Folder::read(folder)?;
        let facts = self.to_save(id)?;
        let (there, not): (Vec<_>, Vec<_>) = facts.into_iter().partition(|(id, _)| now.has(id));
        let not: Vec<_> = not.into_iter().map(|(id, _)| id).collect();
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO saved (read, change) SELECT read, change FROM fact WHERE change = ?1",
            [id],
        )?;
        for (id, _) in &there {
            tx.execute("DELETE FROM fact WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        self.no_page(&not)?;
        Ok(there.len())
    }

    /// Their page cannot take them now: they wait, and say so.
    fn no_page(&mut self, ids: &[String]) -> Result<(), IntakeError> {
        let tx = self.db.transaction()?;
        for id in ids {
            let text: String =
                tx.query_row("SELECT body FROM fact WHERE id = ?1", [id], |r| r.get(0))?;
            let mut fact: Checked =
                serde_json::from_str(&text).map_err(|_| IntakeError::Unreadable)?;
            fact.waits.push(Why::NoPage);
            tx.execute(
                "UPDATE fact SET change = NULL, body = ?2 WHERE id = ?1",
                params![id, body(&fact)?],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Takes back all that came of a read (R-75): what still waits, and every fact saved from it, one
    /// accepted later included. Lines edited since stay. Its pieces are not read again. After a stop,
    /// or when a page in `left` can be written again, the same call goes on.
    pub fn undo_read<D: Disk>(
        &mut self,
        folder: &mut KnowledgeStore<D>,
        read: &str,
        at: &str,
    ) -> Result<Undone, IntakeError> {
        // What a stop left on its way goes to its page first, so that it is known what to take back.
        self.finish(folder, at)?;
        self.db
            .execute("DELETE FROM fact WHERE read = ?1", [read])?;
        let changes: Vec<String> = {
            let mut all = self
                .db
                .prepare("SELECT change FROM saved WHERE read = ?1")?;
            all.query_map([read], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        let mut undone = Undone::default();
        for id in changes.iter().rev() {
            let left = match folder.change(id)? {
                Some(change) => Self::undo_change(folder, change, at, &mut undone.stay)?,
                None => Vec::new(),
            };
            if left.is_empty() {
                self.db.execute(
                    "DELETE FROM saved WHERE read = ?1 AND change = ?2",
                    [read, id],
                )?;
            }
            undone.left.extend(left);
        }
        undone.stay.sort();
        undone.stay.dedup();
        undone.left.sort();
        undone.left.dedup();
        Ok(undone)
    }

    /// Undoes what still stands of a change, and gives back the pages it could not do it on.
    fn undo_change<D: Disk>(
        folder: &mut KnowledgeStore<D>,
        mut change: Change,
        at: &str,
        stay: &mut Vec<String>,
    ) -> Result<Vec<String>, IntakeError> {
        // Of a forgotten fact only its place is there, and there is nothing to take back.
        let says = |e: &PageEdit| e.edit.from.is_some() || e.edit.to.is_some();
        change.edits.retain(says);
        let now = Folder::read(folder)?;
        let pages = now.pages();
        let page = |id: &str| pages.iter().find(|p| p.id == id);
        // The lines on other pages follow their fact, wherever they are by now.
        let at_home = |e: &PageEdit| {
            let placed = e.edit.from.iter().chain(&e.edit.to);
            placed.into_iter().all(|p| p.section != Section::Others)
        };
        let mut left: Vec<String> = change.edits.iter().map(|e| e.path.clone()).collect();
        left.retain(|path| now.unread.contains(path));
        let (mut home, mut copies): (Vec<_>, Vec<_>) = change.edits.into_iter().partition(at_home);
        // On another page since, as after a merge.
        for edit in home.iter_mut().filter(|e| page(&e.page).is_none()) {
            let there = pages.iter().find(|p| {
                let known = page::known(p.text);
                let at_home = |(id, placed): &(String, Placed)| {
                    *id == edit.edit.fact && placed.section != Section::Others
                };
                known.iter().any(at_home)
            });
            if let Some(there) = there {
                there.id.clone_into(&mut edit.page);
                there.path.clone_into(&mut edit.path);
            }
        }
        // But when its page is gone, a fact cannot be followed. A page that cannot be read may be it.
        let gone: Vec<_> = home.iter().filter(|e| page(&e.page).is_none()).collect();
        if !now.unread.is_empty() {
            left.extend(gone.iter().map(|e| e.path.clone()));
        }
        let alone = |e: &PageEdit| gone.iter().any(|g| g.edit.fact == e.edit.fact);
        copies.retain(|e| now.unread.is_empty() && alone(e));
        change.edits = home;
        change.parts.retain(|part| page(&part.page).is_some());
        let copies = Change {
            edits: copies,
            ..Change::default()
        };

        let mut id = format!("undo-{}", change.id);
        let mut tried = 1;
        while folder.change(&id)?.is_some() {
            tried += 1;
            id = format!("undo-{}-{tried}", change.id);
        }
        let (mut back, _) = fact::undo_what_stands(&change, &pages, &id, at);
        spread(&mut back, &pages, &now.files);
        let (copies, _) = fact::undo_what_stands(&copies, &pages, &id, at);
        back.edits.extend(copies.edits);
        left.extend(folder.commit(&back)?.left);
        if left.is_empty() {
            let now = Folder::read(folder)?;
            let facts = change.details.iter().map(|d| &d.fact);
            stay.extend(facts.filter(|fact| now.has(fact)).cloned());
        }
        Ok(left)
    }
}
