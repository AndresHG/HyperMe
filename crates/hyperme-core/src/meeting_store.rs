//! What stays of a meeting (specs/1293-meetings, section 5): its row, the readings of its sound
//! with their turns, and the steps that make them. The tables also hold people, notes and quotes;
//! their functions come with the slices that write them.
//!
//! Every change that takes words away or replaces them raises the meeting's revision. A step
//! ([`Run`]) saves only while the revision is still the one it began with, so a step that was
//! running when the user deleted, corrected or forgot something writes nothing back.

use std::fmt;

use crate::tasks::TaskId;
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

/// Who cleans the text of a meeting and writes its notes (R-27), the strictest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    pub sound: Sound,
    /// The number of the reading shown now.
    pub reading: Option<u32>,
}

/// Whose sound a turn comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    Failed,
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
}

/// The meetings in the to-dos' database, and their sound beside it.
pub trait MeetingStore: Send + Sync {
    /// Writes the meeting down, with the steps that run by themselves when it ends as waiting.
    /// [`Step::Clean`] is one only beside [`Step::Notes`], since its text goes to the same place.
    fn create(&self, meeting: &NewMeeting, by_themselves: &[Step]) -> Result<MeetingId, Error>;
    /// Writes down when it ended. A second call changes nothing.
    fn end(&self, id: &MeetingId, ended_ms: i64) -> Result<(), Error>;
    /// `None` when there is none or it was deleted.
    fn meeting(&self, id: &MeetingId) -> Result<Option<Meeting>, Error>;

    /// The switch of a step for this meeting (R-55). `false` when nothing changed: it is turned on
    /// only while the meeting is recorded and the step has not begun. Off at any time, so that a
    /// service that may no longer read by itself is never asked later. Turning [`Step::Notes`] off
    /// turns [`Step::Clean`] off, and that one is turned on only beside it.
    fn set_by_itself(&self, id: &MeetingId, step: Step, on: bool) -> Result<bool, Error>;
    /// Makes a step that runs by itself wait again. Any other stays as it is: it waits for a press.
    fn wait(&self, id: &MeetingId, step: Step) -> Result<(), Error>;
    /// Begins a step with the service and model that do it. With `by_itself` it begins only if the
    /// step still runs by itself; without it, it comes from a press, and is one from then on.
    /// `None` when it may not begin, or the meeting is still recorded or gone.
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
    fn save_reading(&self, run: &Run, language: &str, turns: &[NewTurn]) -> Result<Saved, Error>;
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
    /// overlap them on the same side, and removes the notes that quote them. Answers with the
    /// to-dos accepted from those notes, which stay. Running it twice does no harm.
    fn erase(&self, turns: &[TurnId]) -> Result<Vec<TaskId>, Error>;

    /// Deletes the sound; everything else stays (R-43).
    fn remove_sound(&self, id: &MeetingId) -> Result<(), Error>;
    /// Deletes everything of a meeting but its id and the date (R-42). Accepted to-dos stay.
    /// Running it twice does no harm.
    fn delete(&self, id: &MeetingId, now_ms: i64) -> Result<(), Error>;
}
