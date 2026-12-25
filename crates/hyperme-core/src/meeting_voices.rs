//! Whether somebody speaks in a meeting, with no words (specs/1293-meetings, R-53, 6.5, 12.1): what
//! the recorder asks for until the first voice, and what it is answered. Which detector does it is
//! a choice still to be made (docs/research/2026-12-25-who-hears-a-voice.md, #1384).
//!
//! **The costly failure is a real meeting that closes because soft voices were not heard.** So a
//! detector that is not sure says [`Voice::Perhaps`] and not [`Voice::No`], and one that cannot
//! keep up fails, which closes nothing.

use crate::call_sense::At;
use crate::meeting::Side;
use crate::traits::Error;

/// What a side's sound has had so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    /// Nothing up to the end of this piece is a voice, nor may turn out to be one.
    No,
    /// Something that began at `from` may be a voice, or a stretch that began there is not decided
    /// yet. It holds back the end of a start with nobody for 2 minutes at most.
    Perhaps { from: At },
    /// Somebody spoke, until this moment. One is enough for the whole meeting.
    Yes { until: At },
}

/// Hears one side, on a thread where it may take its time. It lets go of all it holds when dropped.
pub trait VoiceDetector {
    /// Takes the next piece, mono at [`crate::meeting_reader::RATE`], whose first sample was made
    /// at `from`. Pieces come in order, and there may be a hole between two: what was dictated
    /// (R-23) and what is held after the end (R-13) is never given.
    fn hear(&mut self, from: At, pcm: &[i16]) -> Result<Voice, Error>;
}

/// One time of listening. What was said in another one counts for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListenNo(pub u64);

/// What the recorder has to listen with. No call waits: the answers come as [`VoiceNews`].
pub trait Voices {
    /// Begins to listen to these sides, with new detectors.
    fn listen(&mut self, no: ListenNo, sides: &[Side]) -> Result<(), Error>;
    /// Hands on a piece of a side. Each piece gets its answer, in order, up to the first voice: the
    /// end of a start with nobody waits for the answers to what was said before it. After an error
    /// it was not taken, and the listening has failed. Live text (12.1, step 7) goes on after the
    /// first voice: this promise changes with it.
    fn hear(&mut self, side: Side, from: At, pcm: &[i16]) -> Result<(), Error>;
    /// Stops, and lets go of the detectors and of the sound that waits for them.
    fn stop(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceNews {
    pub no: ListenNo,
    pub said: Said,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The answer to one piece of a side.
    Voice(Side, Voice),
    /// A detector failed, and nothing more comes of this time of listening.
    Failed,
}
