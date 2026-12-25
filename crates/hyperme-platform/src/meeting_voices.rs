//! Voice detectors on a thread of their own (specs/1293-meetings, R-53, 6.5): neither the audio
//! thread, nor the keeper of the streams, nor the recorder waits for one. Portable code, over any
//! [`VoiceDetector`]; none is chosen yet (#1384), so nothing in the app starts this.
//!
//! **The costly failure is a detector that holds up the recorder**, whose deadline closes the
//! streams, or one that falls behind and lets a call with voices close. So a piece that finds no
//! room is an error at once, and then R-53 ends for that meeting.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

use hyperme_core::call_sense::At;
use hyperme_core::meeting::Side;
use hyperme_core::meeting_voices::{ListenNo, Said, Voice, VoiceDetector, VoiceNews, Voices};
use hyperme_core::traits::{Error, ErrorKind};

/// How many pieces may wait, some 5 seconds of a call: they come every 100 ms from each side.
const WAITING: usize = 100;
/// How many threads there may be: the one that listens, and one before it that is ending. One that
/// hangs is not joined by a new one every few seconds.
const THREADS: usize = 2;

/// Makes the detector of a side. Called on the thread where it will hear, so it may take a while.
type Make = dyn Fn(Side) -> Result<Box<dyn VoiceDetector>, Error> + Send + Sync;
type Tell = dyn Fn(VoiceNews) + Send + Sync;

struct Piece {
    side: Side,
    from: At,
    pcm: Vec<i16>,
}

/// A time of listening.
struct Open {
    pieces: SyncSender<Piece>,
    stopped: Arc<AtomicBool>,
}

pub struct VoiceThread {
    make: Arc<Make>,
    tell: Arc<Tell>,
    open: Option<Open>,
    threads: Vec<JoinHandle<()>>,
}

impl fmt::Debug for VoiceThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoiceThread")
            .field("open", &self.open.is_some())
            .finish_non_exhaustive()
    }
}

fn failed(message: &str) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: message.into(),
    }
}

impl VoiceThread {
    /// `tell` is called on the detectors' thread.
    pub fn new(
        make: impl Fn(Side) -> Result<Box<dyn VoiceDetector>, Error> + Send + Sync + 'static,
        tell: impl Fn(VoiceNews) + Send + Sync + 'static,
    ) -> Self {
        VoiceThread {
            make: Arc::new(make),
            tell: Arc::new(tell),
            open: None,
            threads: Vec::new(),
        }
    }
}

impl Drop for VoiceThread {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Voices for VoiceThread {
    fn listen(&mut self, no: ListenNo, sides: &[Side]) -> Result<(), Error> {
        self.stop();
        self.threads.retain(|thread| !thread.is_finished());
        if self.threads.len() >= THREADS {
            return Err(failed("the detectors before these have not ended"));
        }
        let (to, pieces) = sync_channel(WAITING);
        let stopped = Arc::new(AtomicBool::new(false));
        let (make, tell, ends) = (self.make.clone(), self.tell.clone(), stopped.clone());
        let sides = sides.to_vec();
        let thread = std::thread::Builder::new()
            .name("hyperme-voices".into())
            .spawn(move || {
                if let Err(e) = hear_all(no, &sides, &*make, &pieces, &ends, &*tell) {
                    tracing::warn!("a voice detector failed: {e}");
                    let said = Said::Failed;
                    tell(VoiceNews { no, said });
                }
            })
            .map_err(|_| failed("no thread for the detectors"))?;
        self.threads.push(thread);
        self.open = Some(Open {
            pieces: to,
            stopped,
        });
        Ok(())
    }

    fn hear(&mut self, side: Side, from: At, pcm: &[i16]) -> Result<(), Error> {
        let Some(open) = &self.open else {
            return Err(failed("nothing listens"));
        };
        let pcm = pcm.to_vec();
        open.pieces
            .try_send(Piece { side, from, pcm })
            .map_err(|_| failed("the detectors are gone or fell behind"))
    }

    fn stop(&mut self) {
        // The thread ends by itself after the piece it has: nobody waits for it.
        if let Some(open) = self.open.take() {
            open.stopped.store(true, Ordering::Relaxed);
        }
    }
}

/// Until it is stopped, or the first voice. After that the detectors are gone, and what still comes
/// is taken and dropped: a piece on its way is no failure.
fn hear_all(
    no: ListenNo,
    sides: &[Side],
    make: &Make,
    pieces: &Receiver<Piece>,
    stopped: &AtomicBool,
    tell: &Tell,
) -> Result<(), Error> {
    let mut detectors = BTreeMap::new();
    for &side in sides {
        detectors.insert(side, (make(side)?, None));
    }
    for Piece { side, from, pcm } in pieces {
        if stopped.load(Ordering::Relaxed) {
            break;
        }
        let Some((detector, last)) = detectors.get_mut(&side) else {
            continue;
        };
        let voice = detector.hear(from, &pcm)?;
        let changed = last.replace(voice) != Some(voice);
        if matches!(voice, Voice::Yes { .. }) {
            detectors.clear();
        }
        if changed {
            let said = Said::Voice(side, voice);
            tell(VoiceNews { no, said });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use super::*;

    const VOICE: i16 = 1;
    const FAILS: i16 = 2;
    const PANICS: i16 = 3;
    const HANGS: i16 = 4;
    const NO: ListenNo = ListenNo(1);

    /// Does what the piece's first sample says, and tells when it is let go.
    struct Script {
        gone: Sender<()>,
        /// Nothing is ever sent here: waiting for it lasts until the test ends.
        hang: Arc<Mutex<Receiver<()>>>,
    }

    impl VoiceDetector for Script {
        fn hear(&mut self, from: At, pcm: &[i16]) -> Result<Voice, Error> {
            match pcm[0] {
                VOICE => return Ok(Voice::Yes { until: from }),
                FAILS => return Err(failed("the test says so")),
                PANICS => panic!("the test says so"),
                HANGS => {
                    let _ = self.hang.lock().unwrap().recv();
                }
                _ => {}
            }
            Ok(Voice::No)
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = self.gone.send(());
        }
    }

    struct Rig {
        voices: VoiceThread,
        news: Receiver<VoiceNews>,
        gone: Receiver<()>,
        /// Dropped, it frees the detectors that hang.
        _free: Sender<()>,
    }

    fn rig() -> Rig {
        let (tell, news) = channel();
        let (let_go, gone) = channel();
        let (free, hang) = channel();
        let hang = Arc::new(Mutex::new(hang));
        let make = move |_| -> Result<Box<dyn VoiceDetector>, Error> {
            Ok(Box::new(Script {
                gone: let_go.clone(),
                hang: hang.clone(),
            }))
        };
        let tell = move |news| {
            let _ = tell.send(news);
        };
        Rig {
            voices: VoiceThread::new(make, tell),
            news,
            gone,
            _free: free,
        }
    }

    impl Rig {
        fn call(&mut self) {
            self.voices.listen(NO, &[Side::Me, Side::Them]).unwrap();
        }

        fn give(&mut self, side: Side, what: i16) -> Result<(), Error> {
            self.voices.hear(side, At::from_secs(1), &[what; 1_600])
        }

        fn said(&self) -> Said {
            let news = self.news.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(news.no, NO);
            news.said
        }

        fn assert_let_go(&self, detectors: usize) {
            for _ in 0..detectors {
                self.gone.recv_timeout(Duration::from_secs(10)).unwrap();
            }
        }
    }

    /// AC-37: each side has its own answer, told when it changes. The first voice lets go of the
    /// detectors of both, and a piece that comes before anybody knows is no failure.
    #[test]
    fn the_first_voice_lets_go_of_the_detectors() {
        let mut rig = rig();
        rig.call();
        for side in [Side::Me, Side::Me, Side::Them] {
            rig.give(side, 0).unwrap();
        }
        assert_eq!(rig.said(), Said::Voice(Side::Me, Voice::No));
        assert_eq!(rig.said(), Said::Voice(Side::Them, Voice::No));
        rig.give(Side::Them, VOICE).unwrap();
        let until = At::from_secs(1);
        assert_eq!(rig.said(), Said::Voice(Side::Them, Voice::Yes { until }));
        rig.assert_let_go(2);
        rig.give(Side::Me, FAILS).unwrap();
        rig.voices.stop();
        assert!(rig.give(Side::Me, 0).is_err());
        assert!(rig.news.try_recv().is_err(), "nothing after the voice");
    }

    /// AC-37 (12.1): a meeting that closes with nobody heard lets go of them too.
    #[test]
    fn stopping_lets_go_of_the_detectors() {
        let mut rig = rig();
        rig.call();
        rig.give(Side::Me, 0).unwrap();
        rig.said();
        rig.voices.stop();
        rig.assert_let_go(2);
    }

    /// 6.5: a detector that fails, or cannot be made, says so; one that dies is found at the next
    /// piece.
    #[test]
    fn a_detector_that_fails_is_told() {
        let mut broken = rig();
        broken.call();
        broken.give(Side::Me, FAILS).unwrap();
        assert_eq!(broken.said(), Said::Failed);

        let (tell, news) = channel();
        let mut none = VoiceThread::new(
            |_| Err(failed("the test says so")),
            move |news| {
                let _ = tell.send(news);
            },
        );
        none.listen(NO, &[Side::Room]).unwrap();
        let said = Said::Failed;
        let told = news.recv_timeout(Duration::from_secs(10));
        assert_eq!(told, Ok(VoiceNews { no: NO, said }));

        let mut dies = rig();
        dies.call();
        dies.give(Side::Me, PANICS).unwrap();
        dies.assert_let_go(2);
        for thread in dies.voices.threads.drain(..) {
            assert!(thread.join().is_err());
        }
        assert!(dies.give(Side::Me, 0).is_err());
    }

    /// R-16, 6.5: one that hangs holds up nobody. Its pieces find no room after some seconds, and it
    /// is tried again only once: threads that never end do not pile up.
    #[test]
    fn a_detector_that_hangs_holds_up_nobody() {
        let mut rig = rig();
        for _ in 0..THREADS {
            rig.call();
            rig.give(Side::Me, HANGS).unwrap();
            let taken = (0..=WAITING).take_while(|_| rig.give(Side::Me, 0).is_ok());
            assert!(taken.count() <= WAITING);
        }
        assert!(rig.voices.listen(NO, &[Side::Me]).is_err());
    }
}
