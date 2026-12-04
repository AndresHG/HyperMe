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

/// Plays `sound` through `NSSound` on the calling thread.
fn play_now(sound: Sound) {
    if let Some(player) = NSSound::soundNamed(&NSString::from_str(sound_name(sound))) {
        // A sound still playing from the last dictation is restarted.
        player.stop();
        player.setVolume(VOLUME);
        player.play();
    }
    // Key-down timing (#441): when the sound has been handed to the system.
    crate::perf_marks::mark("sound played");
}

/// A thread that runs `play` for each sound sent, in order, until the sender is dropped.
fn hand_off(play: impl Fn(Sound) + Send + 'static) -> Sender<Sound> {
    let (tx, rx) = std::sync::mpsc::channel::<Sound>();
    let spawned = std::thread::Builder::new()
        .name("hyperme-sounds".into())
        .spawn(move || {
            while let Ok(sound) = rx.recv() {
                play(sound);
            }
        });
    if let Err(e) = spawned {
        // No sound is better than a dictation that waits for one.
        tracing::warn!("sounds: no thread to play them: {e}");
    }
    tx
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
        let hold = std::time::Duration::from_secs(2);
        let sounds = hand_off(move |sound| {
            std::thread::sleep(hold);
            let _ = played_tx.send(sound);
        });
        let started = std::time::Instant::now();
        sounds.send(Sound::Start).unwrap();
        sounds.send(Sound::Stop).unwrap();
        assert!(started.elapsed() < hold / 2, "{:?}", started.elapsed());
        let wait = std::time::Duration::from_secs(10);
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Start));
        assert_eq!(played.recv_timeout(wait), Ok(Sound::Stop));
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
