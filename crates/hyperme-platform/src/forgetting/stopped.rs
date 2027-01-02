//! Why a fact was not forgotten, or not all of it (spec 12, `forget.md`, R-127 and R-129).

use super::everywhere::Found;
use crate::intake_store::IntakeError;
use crate::knowledge_store::StoreError;
use crate::remembering::{Why, file};

/// Up to [`Self::Other`] nothing was erased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// Not all is as it was shown.
    Changed,
    /// It changed while it was looked at.
    Changing,
    /// The fact is not on its page any more.
    Gone,
    /// This page, by its path in the folder, is in the way.
    Page(String, Way),
    /// This place cannot be read, and may have the words.
    Unread(&'static str),
    Other(Why),
    /// Something could not be deleted, or changed at the last moment. The fact is still there.
    Halfway {
        gone: Vec<Found>,
        left: Vec<Found>,
        /// Nothing of `gone` is left in HyperMe's files.
        emptied: bool,
    },
    /// The log has the yes, and HyperMe goes on when the knowledge is opened. All the rest is gone.
    Later,
}

/// What it is about a page that keeps a fact from being taken off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Unread,
    Header,
    Notes,
    Hidden,
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Changed => write!(
                f,
                "Something changed since this was shown, so nothing was forgotten"
            ),
            Self::Changing => write!(
                f,
                "Your knowledge is changing right now. Try again in a moment."
            ),
            Self::Gone => write!(f, "This is not there any more as it was shown"),
            Self::Page(path, way) => {
                let way = match way {
                    Way::Unread => "cannot be read",
                    Way::Header => "has it, and cannot be written: its header is broken",
                    Way::Notes => "has notes of yours under it",
                    Way::Hidden => "has it where HyperMe does not read facts",
                };
                write!(f, "Not forgotten: {} {way}", file(path))
            }
            Self::Unread(place) => write!(f, "Not forgotten: {place} cannot be read"),
            Self::Other(why) => write!(f, "{why}"),
            Self::Halfway { emptied: false, .. } => write!(
                f,
                "Not finished: old copies of what was deleted are still in HyperMe's own files. Look again to finish"
            ),
            Self::Halfway { .. } => write!(
                f,
                "Not finished: something could not be deleted, so the fact is still there"
            ),
            Self::Later => write!(
                f,
                "Not finished: HyperMe goes on the next time it opens your knowledge"
            ),
        }
    }
}

impl From<Why> for Stop {
    fn from(why: Why) -> Self {
        Self::Other(why)
    }
}

impl From<StoreError> for Stop {
    fn from(error: StoreError) -> Self {
        Self::Other(error.into())
    }
}

impl From<IntakeError> for Stop {
    fn from(error: IntakeError) -> Self {
        Self::Other(error.into())
    }
}
