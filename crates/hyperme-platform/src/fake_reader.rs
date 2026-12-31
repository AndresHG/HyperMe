//! The recognizer of a meeting, made up (specs/1293-meetings, section 9): a [`MeetingReader`] that
//! gives a phrase's words only where the sound it reads holds the value that stands for it
//! ([`crate::fake_capture::Act::Says`]). So words can reach the text only if their sound was kept,
//! and one sample left of a phrase is enough to show all its words.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hyperme_core::meeting_reader::RATE;
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
use hyperme_core::traits::{Error, ErrorKind};

/// The value of the first phrase, and how far the next is from it: all of them loud, none near
/// the quiet of a side that says nothing.
const FIRST: i16 = 1_000;
const APART: i16 = 100;

/// How it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reads {
    #[default]
    Well,
    /// Every reading ends in an error.
    Fails,
    /// The language's model is not on this Mac.
    NoModel,
}

#[derive(Debug, Default)]
struct Script {
    /// The value of each phrase, with its words.
    phrases: Vec<(i16, String)>,
    reads: Reads,
    readings: usize,
}

/// Clones share the same script: one goes to the steps, the other is told what to do.
#[derive(Debug, Clone, Default)]
pub struct FakeReader {
    script: Arc<Mutex<Script>>,
    live: bool,
}

impl FakeReader {
    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same for live text (6.2b): a phrase is `hearing: …` while its sound goes on and `live: …`
    /// after it, so any of its words that were kept are known from those of the text that stays.
    pub fn live(&self) -> Self {
        FakeReader {
            live: true,
            ..self.clone()
        }
    }

    /// The value that stands for these words from now on; `None` when there are too many phrases.
    pub fn learn(&self, words: &str) -> Option<i16> {
        let mut script = self.script();
        let value = match script.phrases.last() {
            Some((last, _)) => last.checked_add(APART)?,
            None => FIRST,
        };
        script.phrases.push((value, words.to_owned()));
        Some(value)
    }

    pub fn reads(&self, reads: Reads) {
        self.script().reads = reads;
    }

    /// How many times a side was given to it, but for live text.
    pub fn readings(&self) -> usize {
        self.script().readings
    }

    fn words(&self, value: i16) -> Option<String> {
        let script = self.script();
        let phrase = script.phrases.iter().find(|(known, _)| *known == value);
        phrase.map(|(_, words)| words.clone())
    }
}

/// The time of this sample.
fn ms(sample: i64) -> i64 {
    sample * 1_000 / i64::from(RATE)
}

impl MeetingReader for FakeReader {
    fn provider(&self) -> &str {
        "rig"
    }

    fn model(&self) -> &str {
        "scripted"
    }

    async fn ready(&self, _: &str) -> Result<bool, Error> {
        Ok(self.script().reads != Reads::NoModel)
    }

    async fn read(
        &self,
        _: &str,
        mut sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        let fails = {
            let mut script = self.script();
            script.readings += usize::from(!self.live);
            script.reads == Reads::Fails
        };
        if fails {
            return Err(Error {
                kind: ErrorKind::Device,
                message: "meeting: the made-up recognizer fails".into(),
            });
        }
        // The value of the samples just read, and where they began.
        let (mut now, mut since, mut at) = (0_i16, 0_i64, 0_i64);
        let mut say = |value: i16, from: i64, to: i64, settled: bool| {
            if let Some(words) = self.words(value) {
                let words = match (self.live, settled) {
                    (false, _) => words,
                    (true, false) => format!("hearing: {words}"),
                    (true, true) => format!("live: {words}"),
                };
                on_heard(Heard {
                    start_ms: ms(from),
                    end_ms: ms(to),
                    words,
                    settled,
                });
            }
        };
        while let Some(piece) = sound.recv().await {
            for sample in piece? {
                if sample != now {
                    say(now, since, at, true);
                    (now, since) = (sample, at);
                }
                at += 1;
            }
            if self.live {
                say(now, since, at, false);
            }
        }
        say(now, since, at, true);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::meeting_reader::{Side, read_side, ready};
    use tokio::sync::mpsc;

    use super::*;

    /// Reads these samples as a side of a meeting is read, in pieces of a second.
    async fn read(reader: &FakeReader, sound: &[i16]) -> (Result<Side, Error>, Vec<Heard>) {
        let (give, pieces) = mpsc::channel(sound.len() / RATE as usize + 1);
        for piece in sound.chunks(RATE as usize) {
            give.try_send(Ok(piece.to_vec())).unwrap();
        }
        drop(give);
        let mut heard = vec![];
        let side = read_side(reader, "en-US", pieces, &mut |words| heard.push(words)).await;
        (side, heard)
    }

    /// Spec 1293, section 9: the words are those whose sound is in the file, each at its time and
    /// also when only its last sample is left. A phrase that is not there is not said.
    #[tokio::test]
    async fn it_says_only_what_is_in_the_sound() {
        let reader = FakeReader::default();
        let first = reader.learn("We start on Monday").unwrap();
        let cut = reader.learn("I will write to them").unwrap();
        let _gone = reader.learn("This was said later").unwrap();
        let mut sound = vec![1; 24_000];
        sound.extend(vec![first; 16_000]);
        sound.extend(vec![1; 8_000]);
        sound.push(cut);
        let (side, heard) = read(&reader, &sound).await;
        assert!(side.unwrap().words);
        let turn = |start_ms, end_ms, words: &str| Heard {
            start_ms,
            end_ms,
            words: words.into(),
            settled: true,
        };
        assert_eq!(
            heard,
            [
                turn(1_500, 2_500, "We start on Monday"),
                turn(3_000, 3_000, "I will write to them"),
            ]
        );
        assert_eq!(reader.readings(), 1);
    }

    /// Spec 1293, section 9: told to fail it fails and says nothing; with no model it is not
    /// ready; and it can do well again.
    #[tokio::test]
    async fn it_fails_when_told_to() {
        let reader = FakeReader::default();
        let sound = vec![reader.learn("Hello").unwrap(); 16_000];
        reader.reads(Reads::Fails);
        assert!(ready(&reader, "en-US").await.unwrap());
        let (side, heard) = read(&reader, &sound).await;
        assert!(side.is_err() && heard.is_empty());
        reader.reads(Reads::NoModel);
        assert!(!ready(&reader, "en-US").await.unwrap());
        reader.reads(Reads::Well);
        let (side, heard) = read(&reader, &sound).await;
        assert!(side.unwrap().words);
        assert_eq!(heard.len(), 1);
    }
}
