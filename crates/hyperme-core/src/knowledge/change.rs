//! What one change does to the pages, as the log keeps it before any page is written (spec 12, R-3).

use serde::{Deserialize, Serialize};

use super::forget::Forgot;
use super::page::{LineEdit, PartEdit};

/// One change, whole or absent after a crash. The caller gives the id and the time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: String,
    /// RFC 3339.
    pub at: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_pages: Vec<NewPage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<PageEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PagePart>,
    /// Pages taken away, as they were: only a merge does it, and its undo makes them again (R-22).
    /// One goes last, and only when all the rest of the change is on its pages.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone_pages: Vec<NewPage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<Detail>,
    /// Facts the user said are wrong: the same words are not learned again of that page (R-14).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub struck: Vec<Struck>,
    /// The change this one takes back, with what that one struck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<String>,
    /// The lines the kept page had before a merge, as marks of their words: what is there after its
    /// undo and is not among them came with the merge or since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub had: Option<Vec<String>>,
    /// Two facts that do not agree and that the user keeps, by id: nobody asks about them again (R-108).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both: Option<[String; 2]>,
    /// What the user forgot, by ids and marks: such a change has no edits and no undo (R-18).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot: Option<Forgot>,
    /// It says what the user did in the files, so its edit of the fact's own page is there already and
    /// is never written (R-141, R-146).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_hand: Option<ByHand>,
    /// The facts that the user marked `#private` in the files, seen there since HyperMe last wrote their
    /// lines: the line that comes back after one is deleted has the mark too (R-26).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ByHand {
    /// The line was deleted.
    Deleted,
    /// It is there again. `undoes` has the change that saw it deleted.
    Back,
}

/// Words that are wrong of whom one page is about, and of nobody else (K-13).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Struck {
    /// The page's id.
    pub page: String,
    /// Their fingerprint.
    pub words: String,
}

/// What the log knows of a new fact and its line does not say (R-9). When it was learned is the
/// change's `at`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detail {
    pub fact: String,
    /// The source's exact words.
    pub said: String,
    /// Words to find it by in the other language (R-36).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub search: Vec<String>,
    /// The names its words have and that are no link yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<Open>,
    /// Where each of its links leads and why: not to be known again from the words alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Settled>,
    /// Where it was read. `None` when the user told it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<From>,
    /// A fact that stays beside this one and does not agree with it, or may be replaced by it: Learned
    /// shows the two together (R-11, R-12). Without `said`, one that the user ended with this one (R-13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<String>,
}

/// Where a learned fact comes from (R-68).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct From {
    /// The one request it came back from: undone together (R-75).
    pub read: String,
    pub kind: SourceKind,
    /// The source's own id, and that of the piece.
    pub id: String,
    pub piece: String,
    pub title: String,
    /// The day of the piece.
    pub day: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Mail,
    Question,
    Task,
    Meeting,
}

/// A name that became a link (R-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    /// As the fact's words have it.
    pub said: String,
    /// The page, by id.
    pub page: String,
    pub how: How,
    /// The words that settled it.
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// The one page that surely fits.
    Plain,
    User,
}

/// A name that is not surely one page's: a card asks whose it is (R-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Open {
    /// As the fact's words have it.
    pub said: String,
    /// The pages it may be, by id; one that cannot be read, by its path.
    pub pages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPage {
    /// Inside the folder: `people/Alex Example.md`.
    pub path: String,
    pub text: String,
}

/// A [`PartEdit`] and its page, named as in [`PageEdit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagePart {
    pub page: String,
    pub path: String,
    #[serde(flatten)]
    pub edit: PartEdit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageEdit {
    /// The page's id in its header; the path is only where it was last seen (R-7).
    pub page: String,
    pub path: String,
    #[serde(flatten)]
    pub edit: LineEdit,
}
