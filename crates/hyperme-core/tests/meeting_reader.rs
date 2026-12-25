//! Spec 1293, AC-16: what holds for every reader of a meeting's sound, with one that
//! follows a script. All words are invented.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hyperme_core::meeting_reader::{RATE, Side, read_side, ready};
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
use hyperme_core::traits::{Error, ErrorKind};
use tokio::sync::mpsc;
use tokio::time::Instant;

const WORDS: &str = "the blue report";

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Takes all the sound, says [`WORDS`] and ends.
    Whole,
    /// Takes all the sound, and this long after it, and then does as [`Way::Whole`].
    Slow(Duration),
    /// Hears nobody.
    Nobody,
    /// Ends well after this many pieces.
    Stops(usize),
    /// Lets go of the sound after this many pieces, and never ends.
    LetsGo(usize),
    /// Takes this many pieces and then does nothing more.
    HangsAfter(usize),
    /// Takes all the sound and never ends.
    NeverEnds,
    /// Ends with words it could still change.
    Unsettled,
}

struct Script {
    way: Way,
    /// Set when a reading is let go, however it ended.
    gone: Arc<AtomicBool>,
}

struct Gone(Arc<AtomicBool>);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn script(way: Way) -> Script {
    Script {
        way,
        gone: Arc::default(),
    }
}

fn heard(settled: bool) -> Heard {
    Heard {
        start_ms: 0,
        end_ms: 1_000,
        words: WORDS.into(),
        settled,
    }
}

impl MeetingReader for Script {
    fn provider(&self) -> &str {
        "fake"
    }

    fn model(&self) -> &str {
        "fake"
    }

    async fn ready(&self, _: &str) -> Result<bool, Error> {
        if self.way == Way::NeverEnds {
            std::future::pending::<()>().await;
        }
        Ok(true)
    }

    async fn read(
        &self,
        _: &str,
        mut sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        let _gone = Gone(self.gone.clone());
        let mut taken = 0;
        loop {
            match self.way {
                Way::Stops(n) if n == taken => {
                    on_heard(heard(true));
                    return Ok(());
                }
                Way::LetsGo(n) if n == taken => {
                    drop(sound);
                    return std::future::pending().await;
                }
                Way::HangsAfter(n) if n == taken => return std::future::pending().await,
                _ => {}
            }
            let Some(piece) = sound.recv().await else {
                break;
            };
            piece?;
            taken += 1;
        }
        if let Way::Slow(time) = self.way {
            tokio::time::sleep(time).await;
        }
        match self.way {
            Way::Nobody => {}
            Way::NeverEnds => std::future::pending().await,
            Way::Unsettled => on_heard(heard(false)),
            _ => {
                on_heard(heard(false));
                on_heard(heard(true));
            }
        }
        Ok(())
    }
}

/// `seconds` of sound at one level, a second in each piece.
fn sound(seconds: usize, level: i16) -> Pieces {
    let (to, pieces) = mpsc::channel(seconds.max(1));
    for _ in 0..seconds {
        to.try_send(Ok(vec![level; RATE as usize])).unwrap();
    }
    pieces
}

async fn read(way: Way, sound: Pieces) -> (Result<Side, Error>, Vec<Heard>) {
    let mut all = vec![];
    let mut keep = |heard: Heard| all.push(heard);
    let side = read_side(&script(way), "en-US", sound, &mut keep).await;
    (side, all)
}

/// AC-16: a reader that ends, lets go or leaves words open before the end of the sound did not
/// read it whole.
#[tokio::test(start_paused = true)]
async fn a_reading_that_is_not_whole_is_an_error() {
    let ways = [Way::Stops(0), Way::Stops(3), Way::LetsGo(3), Way::Unsettled];
    for (n, way) in ways.into_iter().enumerate() {
        let (side, _) = read(way, sound(20, 2_000)).await;
        let Err(error) = side else {
            panic!("way {n} passed for a whole reading");
        };
        assert_eq!(error.kind, ErrorKind::Device);
    }
    let (side, all) = read(Way::Whole, sound(20, 2_000)).await;
    let whole = Side {
        any: true,
        words: true,
        sounds: true,
    };
    assert_eq!(side, Ok(whole));
    assert_eq!(all, [heard(false), heard(true)]);
}

/// AC-16: a sound that breaks off gives its own error, not an end.
#[tokio::test(start_paused = true)]
async fn a_sound_that_breaks_off_is_an_error() {
    let broken = Error {
        kind: ErrorKind::Other,
        message: "gone".into(),
    };
    let (to, pieces) = mpsc::channel(2);
    to.try_send(Ok(vec![0; 10])).unwrap();
    to.try_send(Err(broken.clone())).unwrap();
    drop(to);
    assert_eq!(read(Way::Whole, pieces).await.0, Err(broken));
}

/// AC-16: a long silence, a quiet room's hiss too, is a whole reading with nobody in it, and a side
/// with no sound at all, or only empty pieces, does not even need a reader. Sound with no words says
/// that it is not silence.
#[tokio::test(start_paused = true)]
async fn silence_is_not_a_failure() {
    let silence = Side {
        any: true,
        ..Side::default()
    };
    assert_eq!(read(Way::Nobody, sound(600, 200)).await.0, Ok(silence));
    assert_eq!(
        read(Way::NeverEnds, sound(0, 0)).await.0,
        Ok(Side::default())
    );
    let (to, empty) = mpsc::channel(2);
    to.try_send(Ok(vec![])).unwrap();
    to.try_send(Ok(vec![])).unwrap();
    drop(to);
    assert_eq!(read(Way::NeverEnds, empty).await.0, Ok(Side::default()));
    let noise = Side {
        any: true,
        words: false,
        sounds: true,
    };
    assert_eq!(read(Way::Nobody, sound(20, 2_000)).await.0, Ok(noise));
}

/// AC-16: one that hangs, in the middle or at the end, is given up and let go, and so is one that
/// never says whether it is ready.
#[tokio::test(start_paused = true)]
async fn a_reader_that_hangs_is_given_up() {
    let most = Duration::from_secs(6 * 60);
    for way in [Way::HangsAfter(3), Way::NeverEnds] {
        let reader = script(way);
        let began = Instant::now();
        let side = read_side(&reader, "en-US", sound(60, 0), &mut |_| {}).await;
        assert!(side.is_err());
        assert!(began.elapsed() < most, "{:?}", began.elapsed());
        assert!(reader.gone.load(Ordering::SeqCst));
    }
    assert!(ready(&script(Way::NeverEnds), "en-US").await.is_err());
    assert_eq!(ready(&script(Way::Whole), "en-US").await, Ok(true));
}

/// AC-16: a long call gives its reader more time than a short one, so a slow Mac still reads it.
#[tokio::test(start_paused = true)]
async fn a_long_call_may_take_longer() {
    let slow = Way::Slow(Duration::from_secs(6 * 60));
    assert!(read(slow, sound(20 * 60, 0)).await.0.is_ok());
}

/// AC-16: the time that a call takes to give its sound does not count for the limit, and a reading
/// that is dropped lets its reader go.
#[tokio::test(start_paused = true)]
async fn a_slow_sound_is_not_a_slow_reader() {
    let (to, pieces) = mpsc::channel(1);
    let reader = script(Way::Whole);
    let mut keep = |_: Heard| {};
    let reading = read_side(&reader, "en-US", pieces, &mut keep);
    let call = async {
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_secs(60)).await;
            to.send(Ok(vec![0; RATE as usize])).await.unwrap();
        }
        drop(to);
    };
    let (side, ()) = tokio::join!(reading, call);
    assert!(side.is_ok());

    let reader = script(Way::NeverEnds);
    let mut keep = |_: Heard| {};
    let reading = read_side(&reader, "en-US", sound(3, 0), &mut keep);
    let cut = tokio::time::timeout(Duration::from_secs(1), reading).await;
    assert!(cut.is_err(), "it was still reading");
    assert!(reader.gone.load(Ordering::SeqCst));
}
