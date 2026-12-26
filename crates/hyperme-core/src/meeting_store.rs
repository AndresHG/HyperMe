//! What stays of a meeting (specs/1293-meetings, section 5): its row, the readings of its sound
//! with their turns, the steps that make them, and the notes with what the user did with them. The
//! tables also hold who was invited; the function that writes it comes with the calendar's slice.
//!
//! Every change that takes words away or replaces them raises the meeting's revision. A step
//! ([`Run`]) saves only while the revision is still the one it began with, so a step that was
//! running when the user deleted, corrected or forgot something writes nothing back.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::meeting_notes::{Answered, Guest, Line, Notes, OldQuote};
use crate::tasks::{NewTask, TaskId};
use crate::traits::Error;

/// Ten random characters, never used again; also the name of the folder with its sound.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeetingId(pub String);

impl fmt::Display for MeetingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A turn of one reading. Never used again, so a quote always finds its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TurnId(pub i64);

/// Somebody of a meeting: invited, or added later. It never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersonId(pub i64);

/// A line of the notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub i64);

/// What the user did with a line of the notes (R-37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemState {
    Proposed,
    /// It became a to-do, which may be gone since.
    Accepted,
    Removed,
}

/// A line of the notes as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub meeting: MeetingId,
    pub state: ItemState,
    /// An accepted line whose words were forgotten has no text and no words in its quotes.
    pub line: Line,
    /// The turn of each of the line's quotes, in their order, maybe of an older reading.
    pub turns: Vec<Turn>,
}

impl Item {
    /// The line as [`crate::meeting_notes::not_answered`] compares it.
    pub fn answered(&self) -> Answered {
        let quotes = self.line.quotes.iter().zip(&self.turns);
        Answered {
            kind: self.line.kind,
            text: self.line.text.clone(),
            quotes: quotes
                .filter_map(|(quote, turn)| {
                    Some(OldQuote {
                        turn: turn.clone(),
                        words: quote.words.clone()?,
                    })
                })
                .collect(),
        }
    }
}

/// How a meeting started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedBy {
    /// The card that asks when a call is seen.
    Card,
    /// By hand, for a call.
    Hand,
    /// By hand, for people in one room.
    Room,
}

impl StartedBy {
    /// The sides whose sound it should have.
    pub fn sides(self) -> &'static [TurnSide] {
        match self {
            StartedBy::Card | StartedBy::Hand => &[TurnSide::Me, TurnSide::Them],
            StartedBy::Room => &[TurnSide::Room],
        }
    }
}

/// Who cleans the text of a meeting and writes its notes (R-27), the strictest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum MeetingCleanup {
    /// Nobody, until the user asks for the notes of one meeting (R-28).
    Off,
    /// A server on this Mac.
    ThisMac,
    /// The user's cleanup provider.
    Cloud,
}

/// An outside service, or a server on this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// Its id in the catalogue.
    pub provider: String,
    pub endpoint: String,
}

/// What is known when the user says yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMeeting {
    /// Milliseconds since the Unix epoch.
    pub started_ms: i64,
    /// The time zone it was held in, as minutes east of UTC.
    pub utc_offset_min: i32,
    pub started_by: StartedBy,
    /// As in `es-ES`.
    pub language: String,
    /// The setting it was recorded with, which a later change never loosens (R-29).
    pub cleanup: MeetingCleanup,
    /// The service the card named as the one that would read the text. No other one does by itself.
    pub named: Option<Service>,
}

/// The sound of a meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Kept,
    /// Deleted; the text stays (R-43).
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    pub id: MeetingId,
    pub start: NewMeeting,
    /// `None` while it is recorded, and after a crash until somebody closes it.
    pub ended_ms: Option<i64>,
    pub title: Option<String>,
    pub sound: Sound,
    /// The number of the reading shown now.
    pub reading: Option<u32>,
    /// What that reading found on each side it should have, before anything was forgotten. Empty
    /// with no reading.
    pub sides: Vec<ReadSide>,
    /// When a side was lost while it was recorded (R-30), in order of time.
    pub gaps: Vec<Gap>,
    /// Why the last try to read its sound gave no reading. It never holds words of the meeting.
    pub not_read: Option<String>,
    /// What that try found on each side (R-30). Empty when it did not get to know, and apart from
    /// `sides`, which are of the text shown.
    pub tried: Vec<ReadSide>,
    /// The language of that try, when it heard the sound to its end.
    pub tried_language: Option<String>,
}

/// A meeting under this is offered for deletion (R-42).
const SHORT_MS: i64 = 20_000;

impl Meeting {
    /// Whether it is known to have lasted so little that nothing in it means nothing was lost. One
    /// that ends where it starts is not: that is how a crash with no sound on disk is closed, and
    /// the call may have lasted an hour.
    pub fn is_short(&self) -> bool {
        self.ended_ms
            .is_some_and(|end| (1..SHORT_MS).contains(&(end - self.start.started_ms)))
    }
}

/// One side of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadSide {
    pub side: TurnSide,
    pub had: Had,
}

/// What a reading found on one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Had {
    Words,
    Silence,
    /// Sound that is not silence, and nobody heard: noise, music or another language.
    SoundNoWords,
    /// Its sound is not there: no file, or one where nothing was recorded.
    NoFile,
}

/// A stretch with no sound of one side, from the start of the meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub side: TurnSide,
    pub from_ms: i64,
    pub to_ms: i64,
}

/// Whose sound a turn comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TurnSide {
    Me,
    Them,
    Room,
}

/// A turn as the reader heard it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTurn {
    pub side: TurnSide,
    /// From the start of the meeting.
    pub start_ms: i64,
    pub end_ms: i64,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: TurnId,
    pub side: TurnSide,
    pub start_ms: i64,
    pub end_ms: i64,
    /// As heard.
    pub raw: String,
    pub cleaned: Option<String>,
    /// As the user wrote them.
    pub corrected: Option<String>,
    /// Forgotten: its words are gone, and not because nobody spoke.
    pub erased: bool,
}

/// Which words of a turn a quote comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordsFrom {
    Raw,
    Cleaned,
    Corrected,
}

impl Turn {
    /// The words to show and to send: the user's own, else the cleaned ones, else the raw ones.
    pub fn words(&self) -> &str {
        self.words_from().0
    }

    /// [`Turn::words`], and which they are.
    pub fn words_from(&self) -> (&str, WordsFrom) {
        match (&self.corrected, &self.cleaned) {
            (Some(words), _) => (words, WordsFrom::Corrected),
            (None, Some(words)) => (words, WordsFrom::Cleaned),
            (None, None) => (&self.raw, WordsFrom::Raw),
        }
    }
}

/// What is done with a meeting after it closes (R-25). `Facts` is the knowledge base's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Read,
    Clean,
    Notes,
    Facts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Waiting,
    Running,
    Done,
    /// It ran and there was nothing to write.
    Empty,
    /// The notes were saved without the lines whose quotes are not in the text, since the request that
    /// asks for those quotes again failed or was not sent (R-33): made again they may have them.
    Unmended,
    Failed,
    /// It failed because the text of now is more than the model takes in one request (issue #1618).
    /// It is [`StepState::Failed`] once the text changes.
    TooLong,
    /// HyperMe ended while it ran.
    CutOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepLine {
    pub step: Step,
    pub state: StepState,
    pub service: String,
    pub model: String,
    /// Made from words that have changed since: a correction, or a new reading.
    pub from_older_words: bool,
    /// Lines of the notes left out because the text does not hold them, or could not be asked for
    /// again ([`StepState::Unmended`]). While it is not 0, no page may say that nothing was found.
    pub left_out: u32,
    /// Asked for by the yes or by the meeting's switch (R-55). Only such a step may start by
    /// itself; one that came from a press never does.
    pub by_itself: bool,
}

/// A step that has begun. Only the last one begun may save, and only while nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a step that has begun is saved or ended"]
pub struct Run {
    pub meeting: MeetingId,
    pub step: Step,
    /// Which run of this step it is.
    pub number: u32,
    /// The meeting's revision when it began.
    pub revision: u32,
    /// The reading whose words it uses; for [`Step::Read`], the one shown until now.
    pub reading: Option<u32>,
    /// The service and model of the run before this one.
    pub before: Option<(String, String)>,
}

/// What came of saving a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Saved {
    Yes,
    /// The meeting changed since the step began. Nothing was written, and the step waits again.
    WaitsAgain,
    /// The meeting was deleted, or the step was begun again after this run, or the meeting
    /// changed under a step that came from a press, which has failed. Nothing was written.
    No,
    /// Only of notes: there are some of the same text, and these left out more lines, or as many
    /// and are [`Notes::unmended`]. Those stay, as they were.
    Kept,
}

/// The meetings in the to-dos' database, and their sound beside it.
pub trait MeetingStore: Send + Sync {
    /// Writes the meeting down, with the steps that run by themselves when it ends as waiting.
    /// [`Step::Clean`] is one only beside [`Step::Notes`], since its text goes to the same place.
    fn create(&self, meeting: &NewMeeting, by_themselves: &[Step]) -> Result<MeetingId, Error>;
    /// Writes down when it ended, and when a side was lost. A second call changes nothing.
    fn end(&self, id: &MeetingId, ended_ms: i64, gaps: &[Gap]) -> Result<(), Error>;
    /// `None` when there is none or it was deleted.
    fn meeting(&self, id: &MeetingId) -> Result<Option<Meeting>, Error>;
    /// Every meeting, the newest first.
    fn all(&self) -> Result<Vec<MeetingId>, Error>;
    /// The meetings with no end: the one that is recorded, and those a crash cut.
    fn left_open(&self) -> Result<Vec<MeetingId>, Error>;
    /// The closed meetings with a step that runs by itself and has not ended, the newest first. One
    /// that is running counts, since its run may have been dropped: who runs it knows.
    fn left_to_do(&self) -> Result<Vec<MeetingId>, Error>;

    /// The switch of a step for this meeting (R-55). `false` when nothing changed: it is turned on
    /// only while the meeting is recorded and the step has not begun. Off at any time, so that a
    /// service that may no longer read by itself is never asked later. Turning [`Step::Notes`] off
    /// turns [`Step::Clean`] off, and that one is turned on only beside it.
    fn set_by_itself(&self, id: &MeetingId, step: Step, on: bool) -> Result<bool, Error>;
    /// Changes the language the sound is read in from now on (R-19), and the reading waits for it.
    /// The text and the notes of before stay until the new ones. `false`, and nothing changes,
    /// while the meeting is recorded or read, or when its sound or the meeting is gone.
    fn set_language(&self, id: &MeetingId, language: &str) -> Result<bool, Error>;
    /// Makes a step that runs by itself wait again. Any other stays as it is: it waits for a press.
    fn wait(&self, id: &MeetingId, step: Step) -> Result<(), Error>;
    /// Begins a step with the service and model that do it. With `by_itself` it begins only if the
    /// step still runs by itself; without it, it comes from a press, and is one from then on.
    /// `None` when it may not begin, the meeting is still recorded or gone, or it is a
    /// [`Step::Read`] and the sound is gone.
    fn begin(
        &self,
        id: &MeetingId,
        step: Step,
        service: &str,
        model: &str,
        by_itself: bool,
        now_ms: i64,
    ) -> Result<Option<Run>, Error>;
    /// The steps written down, in the order they run.
    fn steps(&self, id: &MeetingId) -> Result<Vec<StepLine>, Error>;
    /// Ends a [`Step::Read`] with a new reading, which becomes the one shown. What was forgotten
    /// before is blank in it too. The turns of the readings before stay, unseen.
    fn save_reading(
        &self,
        run: &Run,
        language: &str,
        sides: &[ReadSide],
        turns: &[NewTurn],
    ) -> Result<Saved, Error>;
    /// Ends a [`Step::Read`] that heard the sound and has no reading to show: it failed, and `why`
    /// and what each side had are kept ([`Meeting::not_read`], [`Meeting::tried`]) until another
    /// begins. The reading before stays as it is, and the meeting has its language again. `why`
    /// must hold no words of the meeting.
    fn save_not_read(&self, run: &Run, sides: &[ReadSide], why: &str) -> Result<Saved, Error>;
    /// Keeps why its sound could not be read ([`Meeting::not_read`]), until a reading begins, when
    /// nothing is known of the sides: what a try before found is dropped. It changes nothing once
    /// the sound is gone. `why` must hold no words of the meeting.
    fn say_not_read(&self, id: &MeetingId, why: &str) -> Result<(), Error>;
    /// Ends a [`Step::Clean`] with the cleaned words of the turns that changed.
    fn save_cleaned(&self, run: &Run, words: &[(TurnId, String)]) -> Result<Saved, Error>;
    /// Ends a step with nothing to save.
    fn end_step(&self, run: &Run, state: StepState) -> Result<Saved, Error>;

    /// The turns of the reading shown now, in order of time.
    fn turns(&self, id: &MeetingId) -> Result<Vec<Turn>, Error>;
    /// The user's own words for a turn of the reading shown now; `None` takes them away. `false`
    /// when there is no such turn or it was forgotten.
    fn correct(&self, turn: TurnId, words: Option<&str>) -> Result<bool, Error>;
    /// Forgets these turns: blanks their words, and those of the turns of every other reading that
    /// overlap them on the same side, and removes the notes that quote them, with the whole
    /// summary and the title the notes gave. Every other line keeps only what its own turn holds:
    /// its quote for a text, and the day and the name if they are there. Answers with the to-dos
    /// accepted from the notes that quote those turns, which stay. Running it twice does no harm.
    fn erase(&self, turns: &[TurnId]) -> Result<Vec<TaskId>, Error>;

    /// Who was invited, by name, the user left out.
    fn guests(&self, id: &MeetingId) -> Result<Vec<Guest>, Error>;
    /// Ends a [`Step::Notes`]. The lines nobody answered give way to the new ones; those the user
    /// accepted, removed or made his stay, and a new line that is the same as one of them is not
    /// added (R-37). They do not take the place of better ones of the same text ([`Saved::Kept`],
    /// R-33). The words must have been read after the step began. The title counts while the user or the calendar gave none.
    fn save_notes(&self, run: &Run, notes: &Notes) -> Result<Saved, Error>;
    /// Every line of the notes, whatever its state, in the order they were made. Notes made again
    /// give a line that nobody answered a new id.
    fn items(&self, id: &MeetingId) -> Result<Vec<Item>, Error>;
    /// The user's own open items that wait for his answer, of the newest meeting first (R-36).
    fn waiting_items(&self) -> Result<Vec<Item>, Error>;
    /// Adds this to-do and marks the line as accepted, both or none. `None`, and no to-do, when
    /// the line is not one of his that wait: also when notes made again took its place, so a page
    /// that has it open must say so.
    fn accept(&self, item: ItemId, task: &NewTask) -> Result<Option<TaskId>, Error>;
    /// Takes away a line that waits. `false` when it does not wait, or is of the summary, which
    /// has no quote to know it by when the notes are made again.
    fn remove_item(&self, item: ItemId) -> Result<bool, Error>;
    /// Undoes [`MeetingStore::remove_item`]. `false` when the line was not removed.
    fn put_back(&self, item: ItemId) -> Result<bool, Error>;
    /// Makes an open item that waits the user's own (R-38). `false` when it does not wait.
    fn make_mine(&self, item: ItemId) -> Result<bool, Error>;

    /// Every meeting whose sound is kept, the oldest first.
    fn with_sound(&self) -> Result<Vec<MeetingId>, Error>;
    /// Deletes the sound; everything else stays (R-43). `false`, and nothing is deleted, while the
    /// meeting is recorded or read, or when it is gone. A reading that waited has failed, which
    /// [`Meeting::not_read`] says, and so has every step that waited for it when there is no other
    /// reading.
    ///
    /// The meeting is marked first, so that nobody reads half of it. After an error its files may
    /// still be there: [`MeetingStore::finish_deletions`] tries again.
    fn remove_sound(&self, id: &MeetingId) -> Result<bool, Error>;
    /// Tries again to delete the sound that should be gone and is still on the disk, also that of
    /// deleted meetings; no other is touched. Answers with those whose sound went now. One that
    /// fails does not stop the others.
    fn finish_deletions(&self) -> Result<Vec<MeetingId>, Error>;
    /// Deletes everything of a meeting but its id and the date (R-42). Accepted to-dos stay.
    /// Running it twice does no harm. The wish is kept before anything goes: after an error the
    /// meeting is no longer read, shown or worked on, and the next launch deletes the rest. Only
    /// when the wish itself cannot be written does the meeting stay as it was.
    fn delete(&self, id: &MeetingId, now_ms: i64) -> Result<(), Error>;
}
