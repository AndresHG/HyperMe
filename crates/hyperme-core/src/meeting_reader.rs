//! What holds for every [`MeetingReader`] that reads a side of a meeting, Apple's or a fake
//! (specs/1293-meetings, R-25, R-26).
//!
//! **The costly failures are a part of the call missing with nobody told, and a reader that hangs
//! and blocks every meeting left to read.** So a reading counts as whole only when the reader took
//! all the sound, ended by itself after it and left no words unfinished; and it has a time limit.

use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::meeting_steps::{Heard, MeetingReader, Pieces};
use crate::traits::{Error, ErrorKind};

/// The rate of a meeting's sound, in samples a second.
pub const RATE: u32 = 16_000;

/// How long a reader may take in all, for a sound of no length, and what each part of the sound
/// adds: a tenth of its time. Apple's reads an hour in under a minute.
const LEAST: Duration = Duration::from_secs(5 * 60);
const SHARE: u32 = 10;

/// How long it may take to say whether it has a language.
const LONGEST_LOOK: Duration = Duration::from_secs(30);

/// The level of a sound is taken over a tenth of a second.
const BLOCK: u32 = RATE / 10;
/// -40 dB of full scale, squared. Speech is over it, and so are keys and music.
const LOUD: u64 = 328 * 328;
/// Ten seconds of it.
const LOUD_BLOCKS: u32 = 100;

/// What a side that was read to its end had.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Side {
    /// It has sound at all, silence included.
    pub any: bool,
    /// Somebody was heard.
    pub words: bool,
    /// It has sound that is not silence. The level cannot tell speech from keys or music
    /// (docs/results/2026-12-24-meetings-slice-0.md, T-12), so alone it proves nothing.
    pub sounds: bool,
}

/// [`MeetingReader::ready`], with a time limit.
pub async fn ready<R: MeetingReader>(reader: &R, language: &str) -> Result<bool, Error> {
    tokio::time::timeout(LONGEST_LOOK, reader.ready(language))
        .await
        .unwrap_or_else(|_| Err(failed("did not say in time whether it has the language")))
}

/// Reads one side to its end. After an error, what `on_heard` got is not the whole side.
///
/// Dropping it drops the reader's own future, which is what stops a reader.
pub async fn read_side<R: MeetingReader>(
    reader: &R,
    language: &str,
    sound: Pieces,
    on_heard: &mut (dyn FnMut(Heard) + Send),
) -> Result<Side, Error> {
    let (mut words, mut unfinished) = (false, false);
    let mut meter = Meter::default();
    {
        let mut hear = |heard: Heard| {
            let blank = heard.words.trim().is_empty();
            unfinished = !heard.settled && !blank;
            if blank {
                return;
            }
            words |= heard.settled;
            on_heard(heard);
        };
        // One piece at a time, so that a long call is never whole in memory.
        let (give, given) = mpsc::channel(1);
        let reading = reader.read(language, given, &mut hear);
        hand_over(reading, give, sound, &mut meter).await?;
    }
    if unfinished {
        return Err(failed("ended with words it had not settled"));
    }
    Ok(Side {
        any: meter.samples > 0,
        words,
        sounds: meter.loud >= LOUD_BLOCKS,
    })
}

/// Gives the sound to `reading`, piece by piece, and waits for its end. Only the time spent
/// waiting for the reader counts for the limit: a call that goes on gives its sound slowly.
async fn hand_over(
    reading: impl Future<Output = Result<(), Error>>,
    give: mpsc::Sender<Result<Vec<i16>, Error>>,
    mut sound: Pieces,
    meter: &mut Meter,
) -> Result<(), Error> {
    // A side with no sound at all is not worth a recognizer, and Apple's may not end on it.
    let mut piece = loop {
        match sound.recv().await {
            Some(Ok(piece)) if piece.is_empty() => {}
            Some(piece) => break piece?,
            None => return Ok(()),
        }
    };
    let mut reading = pin!(reading);
    let mut waited = Duration::ZERO;
    loop {
        meter.add(&piece);
        let asked = Instant::now();
        tokio::select! {
            biased;
            ended = &mut reading => return Err(too_soon(ended)),
            taken = give.send(Ok(piece)) => if taken.is_err() {
                return Err(too_soon(Ok(())));
            },
            () = tokio::time::sleep(meter.limit().saturating_sub(waited)) => return Err(hangs()),
        }
        waited += asked.elapsed();
        let next = tokio::select! {
            biased;
            ended = &mut reading => return Err(too_soon(ended)),
            next = sound.recv() => next,
        };
        match next {
            Some(next) => piece = next?,
            None => break,
        }
    }
    drop(give);
    tokio::time::timeout(meter.limit().saturating_sub(waited), reading)
        .await
        .unwrap_or_else(|_| Err(hangs()))
}

/// How much sound there was, and how much of it is not silence.
#[derive(Debug, Default)]
struct Meter {
    samples: u64,
    /// Of the block that is not full yet: its samples and the sum of their squares.
    filled: u32,
    squares: u64,
    loud: u32,
}

impl Meter {
    fn add(&mut self, piece: &[i16]) {
        self.samples += piece.len() as u64;
        for sample in piece {
            self.squares += u64::from(sample.unsigned_abs()).pow(2);
            self.filled += 1;
            if self.filled == BLOCK {
                self.loud += u32::from(self.squares >= LOUD * u64::from(BLOCK));
                (self.filled, self.squares) = (0, 0);
            }
        }
    }

    fn limit(&self) -> Duration {
        LEAST + Duration::from_millis(self.samples * 1_000 / u64::from(RATE)) / SHARE
    }
}

/// The reader ended, or stopped taking sound, while there was more.
fn too_soon(ended: Result<(), Error>) -> Error {
    ended
        .err()
        .unwrap_or_else(|| failed("ended before the sound did"))
}

fn hangs() -> Error {
    failed("did not end in time")
}

fn failed(what: &str) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("meeting: the recognizer {what}"),
    }
}
