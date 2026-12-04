//! The start and stop sounds on macOS (R-32): two of the system's own short sounds, played
//! softly through `NSSound`, so HyperMe ships no audio files.

use std::sync::OnceLock;
use std::sync::mpsc::Sender;

use hyperme_core::traits::{Sound, Sounds};
use objc2_app_kit::NSSound;
use objc2_foundation::NSString;

/// Plays "Tink" when recording starts and "Pop" when it stops, at reduced volume.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemSounds;

/// The system sound for each event, from `/System/Library/Sounds`.
pub fn sound_name(sound: Sound) -> &'static str {
    match sound {
        Sound::Start => "Tink",
        Sound::Stop => "Pop",
    }
}

/// How long muting the output waits for the start sound (#221). "Tink" is 0.56 s long by
/// `afinfo`, but its click is over in the first quarter; the rest is a faint tail that the mute
/// may cut. Waiting the whole file would let music into the first half second of a dictation.
pub const START_SOUND: std::time::Duration = std::time::Duration::from_millis(250);

/// Soft, as the owner asked (U-5).
const VOLUME: f32 = 0.35;

impl Sounds for SystemSounds {
    /// Never waits: `NSSound` holds the calling thread for 13 ms at the median and up to 77 ms,
    /// and on the dictation's thread that delayed Recording (#441). One thread plays them all,
    /// in order; between sounds it sleeps in `recv`, so idle CPU stays at zero.
    fn play(&self, sound: Sound) {
        static PLAYER: OnceLock<Sender<Sound>> = OnceLock::new();
        let _ = PLAYER.get_or_init(|| hand_off(play_now)).send(sound);
    }
}

/// Plays `sound` through `NSSound` on the calling thread. The thread has no run loop to drain
/// autoreleased objects, so each sound gets its own pool.
fn play_now(sound: Sound) {
    objc2::rc::autoreleasepool(|_| {
        if let Some(player) = NSSound::soundNamed(&NSString::from_str(sound_name(sound))) {
            // A sound still playing from the last dictation is restarted.
            player.stop();
            player.setVolume(VOLUME);
            player.play();
        }
    });
    // Key-down timing (#441): when the sound has been handed to the system.
    crate::perf_marks::mark("sound played");
}

/// A thread that runs `play` for each sound sent, in order, until the sender is dropped. A
/// start sound with a stop already queued behind it is skipped (`still_due`).
fn hand_off(play: impl Fn(Sound) + Send + 'static) -> Sender<Sound> {
    let (tx, rx) = std::sync::mpsc::channel::<Sound>();
    let spawned = std::thread::Builder::new()
        .name("hyperme-sounds".into())
        .spawn(move || {
            while let Ok(sound) = rx.recv() {
                let queued: Vec<Sound> = std::iter::once(sound).chain(rx.try_iter()).collect();
                for sound in still_due(queued) {
                    play(sound);
                }
            }
        });
    if let Err(e) = spawned {
        // No sound is better than a dictation that waits for one.
        tracing::warn!("sounds: no thread to play them: {e}");
    }
    tx
}

/// The queued sounds worth playing: a start whose dictation has already stopped (a stop comes
/// later in the queue) is late, so it is dropped.
fn still_due(queued: Vec<Sound>) -> Vec<Sound> {
    let last_stop = queued.iter().rposition(|&s| s == Sound::Stop);
    queued
        .into_iter()
        .enumerate()
        .filter(|&(i, sound)| sound != Sound::Start || last_stop.is_none_or(|stop| i > stop))
        .map(|(_, sound)| sound)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #441: `play` hands the sound to its thread and returns at once, however long the
    /// player holds that thread (`NSSound` does for 13 ms at the median and up to 77 ms), and
    /// every sound is still played, in order.
    #[test]
    fn handing_off_never_waits_for_the_player() {
        let (played_tx, played) = std::sync::mpsc::channel();
        let (took_tx, took) = std::sync::mpsc::channel();
        let hold = std::time::Duration::from_secs(2);
        let sounds = hand_off(move |sound| {
            let _ = took_tx.send(sound);
            std::thread::sleep(hold);
            let _ = played_tx.send(sound);
        });
        let wait = std::time::Duration::from_secs(10);
        let started = std::time::Instant::now();
        sounds.send(Sound::Start).unwrap();
        assert!(started.elapsed() < hold / 2, "{:?}", started.elapsed());
        // The player has taken the start before the stop is queued: a stop queued behind a
        // start that has not played would drop it.
        assert_eq!(took.recv_timeout(wait), Ok(Sound::Start));
        let started = std::time::Instant::now();
        sounds.send(Sound::Stop).unwrap();
        assert!(started.elapsed() < hold / 2, "{:?}", started.elapsed());
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Start));
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Stop));
    }

    /// Review of #459: a start sound still queued when its dictation has already stopped is
    /// dropped, so a stalled player never plays a late "Tink" after the "Pop".
    #[test]
    fn a_queued_start_with_a_stop_behind_it_is_dropped() {
        let (played_tx, played) = std::sync::mpsc::channel();
        let (release_tx, release) = std::sync::mpsc::channel::<()>();
        let (took_tx, took) = std::sync::mpsc::channel();
        let sounds = hand_off(move |sound| {
            let _ = took_tx.send(sound);
            // The first sound holds the player until the test has queued the rest.
            let _ = release.recv();
            let _ = played_tx.send(sound);
        });
        sounds.send(Sound::Stop).unwrap();
        // The player has taken the first sound before the rest are queued behind it.
        let wait = std::time::Duration::from_secs(10);
        assert_eq!(took.recv_timeout(wait), Ok(Sound::Stop));
        sounds.send(Sound::Start).unwrap();
        sounds.send(Sound::Stop).unwrap();
        sounds.send(Sound::Start).unwrap();
        for _ in 0..3 {
            release_tx.send(()).unwrap();
        }
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Stop));
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Stop));
        // The last Start has no Stop behind it: a dictation that is still going.
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Start));
        assert!(
            played
                .recv_timeout(std::time::Duration::from_millis(200))
                .is_err()
        );
    }

    /// R-32: two different sounds, both present on every Mac.
    #[test]
    fn start_and_stop_use_different_system_sounds() {
        assert_ne!(sound_name(Sound::Start), sound_name(Sound::Stop));
        for sound in [Sound::Start, Sound::Stop] {
            let path = format!("/System/Library/Sounds/{}.aiff", sound_name(sound));
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }
}
