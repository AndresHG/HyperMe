//! Reading a side of a meeting after the call (specs/1293-meetings, R-25, R-26, section 6.2): its
//! file in pieces ([`sound`]), and Apple's recognizer on this Mac ([`macos::AppleReader`]). What
//! holds for every reader, its time limit among them, is in [`hyperme_core::meeting_reader`].
//!
//! The Swift side (SpeechReader.swift) reports [`Event`]s and decides nothing. What they mean is
//! [`listen`], which builds and is tested everywhere.

use std::io;
use std::path::Path;

use hyperme_core::meeting_reader::RATE;
use hyperme_core::meeting_steps::{Heard, Pieces};
use hyperme_core::traits::{Error, ErrorKind};
use tokio::sync::mpsc;

use crate::wav_file;

/// A second of sound in each piece.
const PIECE: usize = RATE as usize;

/// How many pieces the recognizer may have before it asks for them, so that it never waits and an
/// hour is never whole in memory.
const AHEAD: usize = 8;

/// A pause this long, in a stretch the recognizer gives as one, starts another turn: the other
/// side may have spoken in it, and turns are put in order by when they start.
const PAUSE_MS: i64 = 2_000;

/// How much less than it was given the recognizer may say it read, for rounding: under a piece.
/// **Not measured yet:** the number waits for `examples/read_sound.rs` on a Mac, with files that
/// end at .0, .3 and .9 s and one that ends in silence. Too small and good readings fail.
const SLACK_MS: i64 = 500;

/// The kept sound of one side, from its start; `None` when there is no file, or it was cut before
/// any sound could be in it. A thread reads it and ends when the pieces are let go.
pub fn sound(path: &Path) -> Result<Option<Pieces>, Error> {
    let Some(mut file) = wav_file::open(path, RATE).map_err(|e| unreadable(&e))? else {
        return Ok(None);
    };
    let (to, pieces) = mpsc::channel(1);
    std::thread::Builder::new()
        .name("hyperme-meeting-sound".into())
        .spawn(move || {
            loop {
                let piece = wav_file::next(&mut file, PIECE).map_err(|e| unreadable(&e));
                let last = match &piece {
                    Ok(piece) if piece.is_empty() => return,
                    piece => piece.is_err(),
                };
                if to.blocking_send(piece).is_err() || last {
                    return;
                }
            }
        })
        .map_err(|e| unreadable(&e))?;
    Ok(Some(pieces))
}

fn unreadable(e: &io::Error) -> Error {
    failed(&format!("its sound cannot be read ({:?})", e.kind()))
}

fn failed(what: &str) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("meeting: {what}"),
    }
}

/// What the Swift side reports. Times are from the first sample; `None` is one it did not give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The recognizer asked for the next piece.
    Taken,
    /// Some words of a stretch, with the spaces between them.
    Words {
        at: Option<(i64, i64)>,
        text: String,
    },
    /// The stretch is whole, and its words will not change.
    StretchEnd { at: Option<(i64, i64)> },
    /// It read up to here and has said all it had to say.
    Done { read_ms: i64 },
    /// It broke: the domain and the number of macOS's error, never its text.
    Failed(String),
    /// The answer to whether it can read a language ([`can_read`]).
    Looked(u8),
    /// All the words of a stretch that may still change; none when they are taken back, or when the
    /// ones that will not change follow. Only for live text.
    Changing {
        at: Option<(i64, i64)>,
        text: String,
    },
}

impl Event {
    /// The event of the C callback's fields (SpeechReader.swift); `None` for a kind this build
    /// does not know.
    pub fn from_raw(kind: u8, start_ms: i64, end_ms: i64, text: &[u8]) -> Option<Event> {
        let at = (0 <= start_ms && start_ms <= end_ms).then_some((start_ms, end_ms));
        let text = || String::from_utf8_lossy(text).into_owned();
        Some(match kind {
            1 => Event::Taken,
            2 => Event::Words { at, text: text() },
            3 => Event::StretchEnd { at },
            4 => Event::Done { read_ms: end_ms },
            5 => Event::Failed(error_name(&text())),
            6 => Event::Looked(u8::try_from(start_ms).unwrap_or(0)),
            7 => Event::Changing { at, text: text() },
            _ => return None,
        })
    }
}

/// The name of an error: one of SpeechReader.swift's own, or macOS's domain and number. Anything
/// else could be words of the meeting, and what comes of this is kept and shown (AC-20).
fn error_name(text: &str) -> String {
    let ours = ["no memory", "no model", "format", "no recognizer"].contains(&text);
    let macos = text.split_once(' ').is_some_and(|(domain, code)| {
        let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        (domain.contains('.') || domain.contains("Error"))
            && domain.chars().all(part)
            && code.parse::<i64>().is_ok()
    });
    let name = if ours || macos { text } else { "no name" };
    name.to_owned()
}

/// What the Mac said about a language: `false` when its model could be downloaded and is not here.
/// The errors are about this Mac and not about the sound, which stays and can be read elsewhere.
pub fn can_read(answer: u8) -> Result<bool, Error> {
    match answer {
        1 => Ok(true),
        2 => Ok(false),
        3 => Err(failed("this Mac's recognizer does not know the language")),
        4 => Err(failed(
            "this Mac has no recognizer: it needs macOS 26 and a Mac that Apple supports",
        )),
        _ => Err(failed("the recognizer did not say whether it is ready")),
    }
}

/// A recognizer that was opened for one side. Dropping it closes it.
pub trait Recognizer {
    fn feed(&self, piece: &[i16]);
    /// There is no more sound.
    fn end(&self);
}

/// How a recognizer ended: the sound it was given, and the last moment it says it read, -1 for
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    pub given_ms: i64,
    pub read_ms: i64,
}

impl Ended {
    /// An error when it read less than it was given.
    pub fn whole(self) -> Result<(), Error> {
        if self.read_ms + SLACK_MS < self.given_ms {
            return Err(too_soon());
        }
        Ok(())
    }
}

fn too_soon() -> Error {
    failed("the recognizer ended before the sound did")
}

/// Feeds the sound to `recognizer`, a few pieces ahead, and makes turns of what it says. Whether it
/// read all of it is for [`Ended::whole`] to say.
pub async fn listen(
    recognizer: &(impl Recognizer + Sync),
    events: &mut mpsc::UnboundedReceiver<Event>,
    mut sound: Pieces,
    on_heard: &mut (dyn FnMut(Heard) + Send),
) -> Result<Ended, Error> {
    let (mut ahead, mut samples, mut more) = (0usize, 0usize, true);
    let mut turn = Turn::default();
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Some(Event::Taken) => ahead = ahead.saturating_sub(1),
                Some(Event::Words { at, text }) => turn.add(at, &text, on_heard),
                Some(Event::StretchEnd { at }) => turn.end(at, on_heard),
                Some(Event::Done { read_ms }) => {
                    if more {
                        return Err(too_soon());
                    }
                    turn.end(None, on_heard);
                    let given_ms = samples as i64 * 1_000 / i64::from(RATE);
                    return Ok(Ended { given_ms, read_ms });
                }
                Some(Event::Failed(why)) => {
                    return Err(failed(&format!("the recognizer failed: {why}")));
                }
                Some(Event::Looked(_)) => {}
                // Whole, never split at a pause as a turn is: the next ones take its place (6.2b).
                Some(Event::Changing { at, text }) => {
                    if let Some((start_ms, end_ms)) = at {
                        on_heard(Heard {
                            start_ms,
                            end_ms,
                            words: text.trim().to_owned(),
                            settled: false,
                        });
                    }
                }
                None => return Err(failed("the recognizer is gone")),
            },
            piece = sound.recv(), if more && ahead < AHEAD => match piece {
                Some(piece) => {
                    let piece = piece?;
                    recognizer.feed(&piece);
                    samples += piece.len();
                    ahead += 1;
                }
                None => {
                    more = false;
                    recognizer.end();
                }
            },
        }
    }
}

/// The words of a turn that is not whole yet.
#[derive(Debug, Default)]
struct Turn {
    at: Option<(i64, i64)>,
    words: String,
}

impl Turn {
    /// Words with no time go with the ones before them: a time that is missing loses no words.
    fn add(
        &mut self,
        at: Option<(i64, i64)>,
        text: &str,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) {
        if let (Some((start, _)), Some((_, last))) = (at, self.at)
            && start - last >= PAUSE_MS
        {
            self.end(None, on_heard);
        }
        if let Some((start, end)) = at {
            let (from, to) = self.at.unwrap_or((start, end));
            self.at = Some((from.min(start), to.max(end)));
        }
        self.words.push_str(text);
    }

    /// `at` is the time of the whole stretch, for words that had none.
    fn end(&mut self, at: Option<(i64, i64)>, on_heard: &mut (dyn FnMut(Heard) + Send)) {
        let Turn { at: own, words } = std::mem::take(self);
        let (start_ms, end_ms) = own.or(at).unwrap_or_default();
        let words = words.trim();
        if !words.is_empty() {
            on_heard(Heard {
                start_ms,
                end_ms,
                words: words.to_owned(),
                settled: true,
            });
        }
    }
}

#[cfg(target_os = "macos")]
pub mod macos {
    //! Apple's `SpeechTranscriber`, with its default option, the most accurate (section 6.2), or the
    //! fast one for live text. It uses no network and asks for no permission, and never downloads a language's model.
    #![allow(unsafe_code)]

    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, PoisonError};

    use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
    use hyperme_core::traits::Error;
    use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

    use super::{Ended, Event, Recognizer, can_read, failed, listen};

    /// The reading's number, a kind byte, two times in ms (-1 for none) and UTF-8 with its length.
    /// It is called on any thread, and the bytes are valid only during the call.
    type EventFn = extern "C" fn(u64, u8, i64, i64, *const u8, usize);

    unsafe extern "C" {
        fn hm_reader_look(id: u64, language: *const u8, len: usize, event: Option<EventFn>);
        fn hm_reader_open(
            id: u64,
            language: *const u8,
            len: usize,
            live: bool,
            event: Option<EventFn>,
        );
        fn hm_reader_feed(id: u64, samples: *const i16, count: usize);
        fn hm_reader_end(id: u64);
        fn hm_reader_close(id: u64);
    }

    /// Who listens to each reading. By number, so an event that comes after a reading was let go
    /// finds nobody instead of freed memory.
    static LISTENERS: Mutex<BTreeMap<u64, UnboundedSender<Event>>> = Mutex::new(BTreeMap::new());
    static NEXT: AtomicU64 = AtomicU64::new(1);

    extern "C" fn on_event(id: u64, kind: u8, start: i64, end: i64, bytes: *const u8, len: usize) {
        let text = if bytes.is_null() || len == 0 {
            &[][..]
        } else {
            // SAFETY: Swift passes its buffer and its length, valid for the call.
            unsafe { std::slice::from_raw_parts(bytes, len) }
        };
        let listeners = LISTENERS.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(to), Some(event)) =
            (listeners.get(&id), Event::from_raw(kind, start, end, text))
        {
            // The reading may be ending: then nobody needs it.
            let _ = to.send(event);
        }
    }

    /// One question or one reading on the Swift side, closed when it is dropped.
    struct Opened(u64);

    impl Opened {
        fn new() -> (Opened, UnboundedReceiver<Event>) {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let (to, events) = unbounded_channel();
            let mut listeners = LISTENERS.lock().unwrap_or_else(PoisonError::into_inner);
            listeners.insert(id, to);
            (Opened(id), events)
        }
    }

    impl Drop for Opened {
        fn drop(&mut self) {
            LISTENERS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&self.0);
            // SAFETY: a number; one that Swift does not know, or no longer, is ignored.
            unsafe { hm_reader_close(self.0) }
        }
    }

    impl Recognizer for Opened {
        fn feed(&self, piece: &[i16]) {
            // SAFETY: Swift copies the samples before it returns.
            unsafe { hm_reader_feed(self.0, piece.as_ptr(), piece.len()) }
        }

        fn end(&self) {
            // SAFETY: a number, as in `drop`.
            unsafe { hm_reader_end(self.0) }
        }
    }

    /// Apple's recognizer on this Mac: by default as the text that stays is read.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct AppleReader {
        live: bool,
    }

    impl AppleReader {
        /// For live text (6.2b): fast, and with the words that may still change.
        pub fn live() -> Self {
            AppleReader { live: true }
        }

        /// Reads a side and says how it ended, for `examples/read_sound.rs` to measure.
        pub async fn hear(
            &self,
            language: &str,
            sound: Pieces,
            on_heard: &mut (dyn FnMut(Heard) + Send),
        ) -> Result<Ended, Error> {
            let (opened, mut events) = Opened::new();
            // SAFETY: Swift copies the bytes before it returns; the callback is a plain function.
            unsafe {
                hm_reader_open(
                    opened.0,
                    language.as_ptr(),
                    language.len(),
                    self.live,
                    Some(on_event),
                );
            }
            listen(&opened, &mut events, sound, on_heard).await
        }
    }

    impl MeetingReader for AppleReader {
        fn provider(&self) -> &str {
            "apple"
        }

        fn model(&self) -> &str {
            "speech-transcriber"
        }

        async fn ready(&self, language: &str) -> Result<bool, Error> {
            let (opened, mut events) = Opened::new();
            // SAFETY: Swift copies the bytes before it returns; the callback is a plain function.
            unsafe {
                hm_reader_look(opened.0, language.as_ptr(), language.len(), Some(on_event));
            }
            match events.recv().await {
                Some(Event::Looked(answer)) => can_read(answer),
                Some(Event::Failed(why)) => Err(failed(&format!("the recognizer failed: {why}"))),
                _ => Err(failed("the recognizer did not say whether it is ready")),
            }
        }

        async fn read(
            &self,
            language: &str,
            sound: Pieces,
            on_heard: &mut (dyn FnMut(Heard) + Send),
        ) -> Result<(), Error> {
            self.hear(language, sound, on_heard).await?.whole()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::*;

    fn at(start: i64, end: i64) -> Option<(i64, i64)> {
        Some((start, end))
    }

    fn words(at: Option<(i64, i64)>, text: &str) -> Event {
        let text = text.into();
        Event::Words { at, text }
    }

    fn changing(at: Option<(i64, i64)>, text: &str) -> Event {
        let text = text.into();
        Event::Changing { at, text }
    }

    fn turn(start_ms: i64, end_ms: i64, words: &str) -> Heard {
        Heard {
            start_ms,
            end_ms,
            words: words.into(),
            settled: true,
        }
    }

    /// Takes each piece at once, unless it is stuck, and says its script at the end of the sound.
    struct Script {
        to: mpsc::UnboundedSender<Event>,
        stuck: bool,
        fed: Mutex<Vec<i16>>,
        says: Mutex<Vec<Event>>,
    }

    impl Recognizer for Script {
        fn feed(&self, piece: &[i16]) {
            self.fed.lock().unwrap().extend(piece);
            if !self.stuck {
                self.to.send(Event::Taken).unwrap();
            }
        }

        fn end(&self) {
            for event in self.says.lock().unwrap().drain(..) {
                self.to.send(event).unwrap();
            }
        }
    }

    fn script(stuck: bool, says: Vec<Event>) -> (Script, mpsc::UnboundedReceiver<Event>) {
        let (to, events) = mpsc::unbounded_channel();
        let script = Script {
            to,
            stuck,
            fed: Mutex::default(),
            says: Mutex::new(says),
        };
        (script, events)
    }

    fn seconds(count: usize) -> Pieces {
        let (to, pieces) = mpsc::channel(count.max(1));
        for n in 0..count {
            to.try_send(Ok(vec![n as i16; PIECE])).unwrap();
        }
        pieces
    }

    /// What was heard in 20 seconds of sound.
    async fn hear(says: Vec<Event>) -> (Result<(), Error>, Vec<Heard>) {
        let (script, mut events) = script(false, says);
        let mut heard = vec![];
        let mut keep = |one: Heard| heard.push(one);
        let end = listen(&script, &mut events, seconds(20), &mut keep).await;
        let end = end.and_then(Ended::whole);
        assert_eq!(script.fed.lock().unwrap().len(), 20 * PIECE);
        (end, heard)
    }

    /// AC-16: the words of a stretch are one turn, with their time; a pause in it starts another;
    /// and words with no time are kept.
    #[tokio::test]
    async fn words_become_turns() {
        let done = Event::Done { read_ms: 20_000 };
        let (end, heard) = hear(vec![
            words(at(500, 900), "The"),
            words(None, " "),
            words(at(950, 1_400), "report"),
            words(at(1_400 + PAUSE_MS, 4_000), " is ready"),
            words(at(4_500, 4_800), " now"),
            Event::StretchEnd { at: at(500, 4_800) },
            words(None, "Thank you"),
            Event::StretchEnd {
                at: at(6_000, 7_000),
            },
            words(None, " "),
            Event::StretchEnd {
                at: at(8_000, 9_000),
            },
            words(at(9_500, 9_900), "Bye"),
            done,
        ])
        .await;
        assert_eq!(end, Ok(()));
        assert_eq!(
            heard,
            [
                turn(500, 1_400, "The report"),
                turn(1_400 + PAUSE_MS, 4_800, "is ready now"),
                turn(6_000, 7_000, "Thank you"),
                turn(9_500, 9_900, "Bye"),
            ]
        );
    }

    /// AC-30 (6.2b, L-7): words that may still change come whole each time, a pause in them or not, and
    /// also when they are taken back; and those that stay come as ever.
    #[tokio::test]
    async fn words_that_may_change_are_never_split_nor_settled() {
        let (end, heard) = hear(vec![
            changing(at(500, 5_000), " We start  on Monday"),
            changing(at(500, 5_200), ""),
            changing(None, "with no time"),
            words(at(500, 900), "We start"),
            words(at(900 + PAUSE_MS, 5_200), " on Tuesday"),
            Event::StretchEnd { at: at(500, 5_200) },
            Event::Done { read_ms: 20_000 },
        ])
        .await;
        assert_eq!(end, Ok(()));
        let unsettled = |start_ms, end_ms, words| Heard {
            settled: false,
            ..turn(start_ms, end_ms, words)
        };
        assert_eq!(
            heard,
            [
                unsettled(500, 5_000, "We start  on Monday"),
                unsettled(500, 5_200, ""),
                turn(500, 900, "We start"),
                turn(900 + PAUSE_MS, 5_200, "on Tuesday"),
            ]
        );
    }

    /// AC-16: a recognizer that says it read less than it was given, or that breaks, did not read
    /// the side.
    #[tokio::test]
    async fn an_end_before_the_sounds_is_an_error() {
        for last in [
            Event::Done { read_ms: 12_000 },
            Event::Done { read_ms: -1 },
            Event::Failed("SFSpeechErrorDomain 1".into()),
        ] {
            assert!(hear(vec![last.clone()]).await.0.is_err(), "{last:?}");
        }
        let nearly = Event::Done { read_ms: 19_990 };
        assert_eq!(hear(vec![nearly]).await.0, Ok(()));
    }

    /// AC-16: one that takes nothing gets a few pieces and no more, so an hour is never whole in
    /// memory.
    #[tokio::test(start_paused = true)]
    async fn the_sound_waits_for_the_recognizer() {
        let (script, mut events) = script(true, vec![]);
        let mut keep = |_: Heard| {};
        let reading = listen(&script, &mut events, seconds(20), &mut keep);
        let minute = std::time::Duration::from_secs(60);
        assert!(tokio::time::timeout(minute, reading).await.is_err());
        assert_eq!(script.fed.lock().unwrap().len(), AHEAD * PIECE);
    }

    /// AC-16: a language that is not here waits, and a Mac that cannot read is said as that. The
    /// fields of the callback are the ones SpeechReader.swift sends.
    #[test]
    fn what_the_mac_answers() {
        assert_eq!(can_read(1), Ok(true));
        assert_eq!(can_read(2), Ok(false));
        assert!(can_read(3).unwrap_err().message.contains("language"));
        assert!(can_read(4).unwrap_err().message.contains("macOS 26"));
        assert!(can_read(0).is_err());

        let raw = |kind, start, end| Event::from_raw(kind, start, end, b"hi");
        assert_eq!(raw(1, -1, -1), Some(Event::Taken));
        assert_eq!(raw(2, 3, 4), Some(words(at(3, 4), "hi")));
        assert_eq!(raw(2, -1, 4), Some(words(None, "hi")));
        assert_eq!(raw(3, 3, 4), Some(Event::StretchEnd { at: at(3, 4) }));
        assert_eq!(raw(4, -1, 9), Some(Event::Done { read_ms: 9 }));
        for name in ["SFSpeechErrorDomain 1", "Speech.Failure -3", "no model"] {
            let failed = Event::from_raw(5, -1, -1, name.as_bytes());
            assert_eq!(failed, Some(Event::Failed(name.into())));
        }
        assert_eq!(raw(6, 2, -1), Some(Event::Looked(2)));
        assert_eq!(raw(7, 3, 4), Some(changing(at(3, 4), "hi")));
        assert_eq!(raw(8, 0, 0), None);
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let name = format!("hyperme-reader-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn all(path: &Path) -> Result<Vec<i16>, Error> {
        let mut pieces = sound(path)?.expect("there is a file");
        let mut samples = vec![];
        while let Some(piece) = pieces.recv().await {
            samples.extend(piece?);
        }
        Ok(samples)
    }

    /// AC-16: a side's file is given whole, closed or not; with no file there is no side; and a
    /// file that lost its end, or is something else, is an error and not a shorter call.
    #[tokio::test]
    async fn a_file_is_read_whole_or_not_at_all() {
        let folder = Folder::new("file");
        let path = folder.0.join("me.wav");
        assert!(sound(&path).unwrap().is_none());

        let samples: Vec<i16> = (0..2 * PIECE + 10).map(|n| (n % 30_000) as i16).collect();
        let mut file = wav_file::create(&path, RATE).unwrap();
        assert_eq!(all(&path).await, Ok(vec![]));
        wav_file::append(&mut file, &samples).unwrap();
        assert_eq!(all(&path).await, Ok(samples.clone()));
        wav_file::close(&mut file, RATE).unwrap();
        assert_eq!(all(&path).await, Ok(samples));
        // A path that cannot be opened is not a sound that is missing.
        assert!(sound(&path.join("x")).is_err());

        // One sample less than its header says.
        let len = file.metadata().unwrap().len();
        file.set_len(len - 2).unwrap();
        assert!(all(&path).await.is_err());
        file.set_len(1_000).unwrap();
        assert!(all(&path).await.is_err());
        wav_file::create(&path, 48_000).unwrap();
        assert!(all(&path).await.is_err());
        std::fs::write(&path, b"RI").unwrap();
        assert!(sound(&path).unwrap().is_none());
    }
}
