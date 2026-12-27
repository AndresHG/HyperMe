//! The start and stop sounds on macOS (R-32): two of the system's own short sounds, played
//! softly through `NSSound`, and the warning before the maximum length (#1233), a tone made here:
//! HyperMe ships no audio files.

use std::sync::OnceLock;
use std::sync::mpsc::Sender;

use hyperme_core::audio::{CAPTURE_RATE, WARNING_HZ, WARNING_LENGTH};
use hyperme_core::traits::{Sound, Sounds};
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSSound;
use objc2_foundation::{NSData, NSString};

/// Plays "Tink" when recording starts, "Pop" when it stops and a tone ten seconds before it stops
/// by itself, at reduced volume.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemSounds;

/// The system sound for each event, from `/System/Library/Sounds`; the warning has none.
pub fn sound_name(sound: Sound) -> Option<&'static str> {
    match sound {
        Sound::Start => Some("Tink"),
        Sound::Stop => Some("Pop"),
        Sound::Ending => None,
    }
}

/// The warning's samples: one pure tone that swells and fades, so nothing of it lies outside the
/// narrow band the engine takes out of the captured audio (#1233 AC-5).
fn warning_tone() -> Vec<i16> {
    let rate = f64::from(CAPTURE_RATE);
    let length = WARNING_LENGTH.as_secs_f64();
    (0..(rate * length) as u32)
        .map(|n| {
            let t = f64::from(n) / rate;
            let swell = (std::f64::consts::PI * t / length).sin().powi(2);
            let tone = (std::f64::consts::TAU * f64::from(WARNING_HZ) * t).sin();
            (f64::from(i16::MAX) * 0.5 * swell * tone) as i16
        })
        .collect()
}

/// `sound` ready to play.
fn player(sound: Sound) -> Option<Retained<NSSound>> {
    match sound_name(sound) {
        Some(name) => NSSound::soundNamed(&NSString::from_str(name)),
        None => {
            let pcm = warning_tone();
            let mut wav = crate::wav_file::header(CAPTURE_RATE, (pcm.len() * 2) as u32).to_vec();
            wav.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
            NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(&wav))
        }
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
    play_at(sound, VOLUME);
    // Key-down timing (#441): when the sound has been handed to the system.
    crate::perf_marks::mark("sound played");
}

thread_local! {
    /// The warning's player, made once and kept: AppKit keeps the system's named sounds, but this
    /// one is ours, and `play` returns long before the sound ends.
    static WARNING: Option<Retained<NSSound>> = player(Sound::Ending);
}

/// Starts `sound`, and says whether macOS took it.
fn play_at(sound: Sound, volume: f32) -> bool {
    objc2::rc::autoreleasepool(|_| {
        let player = match sound {
            Sound::Ending => WARNING.with(Clone::clone),
            _ => player(sound),
        };
        let started = player.is_some_and(|player| {
            // A sound still playing from the last dictation is restarted.
            player.stop();
            player.setVolume(volume);
            player.play()
        });
        if !started {
            tracing::debug!("sounds: {sound:?} did not start");
        }
        started
    })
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

    /// #1233 AC-5: the tone the player makes is the one the engine's filter removes, all of it.
    #[test]
    fn the_warning_is_gone_after_the_engines_filter() {
        let tone = warning_tone();
        let mut heard = tone.clone();
        heard.resize(tone.len() + 480, 0);
        hyperme_core::audio::Notch::new(f64::from(WARNING_HZ), CAPTURE_RATE).run(&mut heard);
        let energy = |pcm: &[i16]| pcm.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
        let db = 10.0 * (energy(&heard) / energy(&tone)).log10();
        assert!(db < -30.0, "only {db:.1} dB");
    }

    /// #1233 AC-4: macOS takes the tone as a sound of the length asked for.
    #[test]
    fn the_warning_is_a_sound_macos_can_play() {
        let sound = player(Sound::Ending).expect("a sound");
        let off = (sound.duration() - WARNING_LENGTH.as_secs_f64()).abs();
        assert!(off < 0.01, "{} s", sound.duration());
    }

    /// #1233 AC-4: the warning goes on playing after the call that starts it returns, twice: the
    /// place it has reached moves on. At volume 0. (`isPlaying` cannot say when it ends: that
    /// needs a run loop, and this thread has none.) A machine with no output cannot start any
    /// sound, a system one included.
    #[test]
    fn the_warning_goes_on_playing() {
        let reached = || WARNING.with(|w| w.as_ref().map_or(0.0, |w| w.currentTime()));
        for _ in 0..2 {
            if !play_at(Sound::Ending, 0.0) {
                assert!(
                    !play_at(Sound::Start, 0.0),
                    "only the warning did not start"
                );
                return;
            }
            let from = reached();
            let moves = (0..100).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                reached() > from
            });
            assert!(moves, "it does not play");
        }
    }

    /// R-32: two different sounds, both present on every Mac.
    #[test]
    fn start_and_stop_use_different_system_sounds() {
        assert_ne!(sound_name(Sound::Start), sound_name(Sound::Stop));
        for sound in [Sound::Start, Sound::Stop] {
            let name = sound_name(sound).unwrap();
            let path = format!("/System/Library/Sounds/{name}.aiff");
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }
}
