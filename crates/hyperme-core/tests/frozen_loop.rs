//! Issue #1485: the recording loop held inside a write to History, as a disk that does not answer
//! holds it, while the sound and the keys wait in its queue. On the real clock and two threads, as
//! in the app: on the fake clock the queue is always empty before a timer fires.

mod common;

use common::*;
use hyperme_core::dictation::{Event, Settings, Status};
use hyperme_core::traits::ErrorKind;

const WORDS: &str = "every word of it";

/// An engine whose dictation is held for 1.5 s by its first block's write; the blocks after it are
/// sent at once, so they wait however slow the machine is.
fn frozen(log: &Log, speech: FakeSpeech, settings: Settings) -> (Harness, FakeHistory) {
    let mut history = FakeHistory::new(log);
    history.append_blocks.0 = ms(1500);
    start(log, speech, settings, history)
}

fn start(
    log: &Log,
    speech: FakeSpeech,
    mut settings: Settings,
    history: FakeHistory,
) -> (Harness, FakeHistory) {
    // No cleanup: these tests are about the sound.
    settings.short_words = usize::MAX;
    let cleanup = FakeCleanup::new(log, "Never.");
    let focus = FakeFocus::textedit();
    let h = Harness::start_full(log, speech, cleanup, settings, focus, history.clone());
    (h, history)
}

/// Blocks `from` to `to` as a microphone gives them, one every 20 ms.
async fn talk(h: &Harness, from: i16, to: i16) {
    for i in from..to {
        h.frames(i, 1).await;
        tokio::time::sleep(ms(20)).await;
    }
}

/// The blocks kept for Retry, by the number each starts with.
fn kept(history: &FakeHistory) -> Vec<i16> {
    let audio = history.audio.lock().unwrap();
    let blocks = audio.get(&1).map_or(&[][..], |pcm| pcm.as_slice());
    blocks.chunks(480).map(|block| block[0]).collect()
}

/// The samples the speech session took.
fn sent(log: &Log) -> usize {
    let entries = log.entries();
    let audio = entries.iter().filter_map(|e| e.strip_prefix("audio "));
    audio
        .map(|e| e.split(' ').next().unwrap().parse::<usize>().unwrap())
        .sum()
}

fn mic_stops(log: &Log) -> usize {
    log.entries().iter().filter(|e| *e == "mic stop").count()
}

fn done() -> Status {
    Status::Done {
        raw: false,
        via: None,
    }
}

/// AC-2: the longest length passes while the loop is held: what was said is all kept and sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sound_that_waits_at_the_longest_length_is_kept_and_sent() {
    let log = Log::new();
    let mut settings = settings();
    settings.max_length = ms(300);
    let (mut h, history) = frozen(&log, FakeSpeech::new(&log, WORDS), settings);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.frames(0, 25).await;
    h.until(&done()).await;
    assert_eq!(kept(&history), (0..25).collect::<Vec<_>>());
    assert_eq!(sent(&log), 25 * 480);
    assert_eq!(log.pasted(), ["Every word of it."]);
    assert_eq!(mic_stops(&log), 1);
}

/// AC-1: a release or Esc given while the loop is held is acted on after the sound that came before
/// it and before the sound that came after, though the longest length passed meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_key_that_waits_keeps_its_place_in_the_sound() {
    for key in [Event::KeyUp, Event::Esc] {
        let log = Log::new();
        let mut settings = settings();
        settings.max_length = ms(300);
        let (mut h, history) = frozen(&log, FakeSpeech::new(&log, WORDS), settings);
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        h.frames(0, 20).await;
        h.send(key.clone()).await;
        h.frames(20, 5).await;
        if key == Event::Esc {
            // #1486 AC-1: the longest length ended the recording, so Esc keeps it for Undo.
            h.until(&Status::CancelledKept { id: 1 }).await;
            h.until(&Status::Idle).await;
            assert!(!log.has("finalize") && log.pasted().is_empty());
            assert_eq!(kept(&history), (0..20).collect::<Vec<_>>());
        } else {
            h.until(&done()).await;
            assert_eq!(kept(&history), (0..20).collect::<Vec<_>>());
            assert_eq!(sent(&log), 20 * 480);
        }
        assert_eq!(mic_stops(&log), 1);
    }
}

/// #1486 AC-1: an Esc that waited until after the longest length keeps the dictation for Undo, also
/// when the loop finds the sound and Esc in its queue before the runtime says that time is over. On
/// one thread, where the held loop holds the runtime's timers too, that is every time.
#[tokio::test]
async fn an_esc_after_the_longest_length_is_kept_though_no_timer_fired() {
    let log = Log::new();
    let mut settings = settings();
    settings.max_length = ms(300);
    let (mut h, history) = frozen(&log, FakeSpeech::new(&log, WORDS), settings);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.frames(0, 20).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::CancelledKept { id: 1 }), "{seen:?}");
    assert_eq!(kept(&history), (0..20).collect::<Vec<_>>());
    assert_eq!(mic_stops(&log), 1);
}

/// AC-2: on a disk slower than the sound the queue never empties while the microphone is open; the
/// longest length still closes it on time, and everything said by then is kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disk_slower_than_the_sound_does_not_hold_the_microphone_open() {
    let log = Log::new();
    let mut settings = settings();
    settings.max_length = ms(600);
    let mut history = FakeHistory::new(&log);
    history.append_blocks = (ms(40), ms(40));
    let (mut h, history) = start(&log, FakeSpeech::new(&log, WORDS), settings, history);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    let mut said = 0;
    while !log.has("mic stop") && said < 200 {
        talk(&h, said, said + 1).await;
        said += 1;
    }
    let taken = *history.appended.lock().unwrap() / 480;
    let stopped = log.at("mic stop").expect("the microphone is still open");
    assert!(stopped >= 600, "stopped at {stopped} ms");
    // On time, counted in sound, as a hosted Mac's 40 ms can be 150: closed before 600 ms of sound
    // (30 blocks) were taken, while more waited, long before the 200 blocks this test would say.
    assert!(taken < 30, "{taken} blocks were taken first");
    assert!(taken < said as usize, "no sound waited: {taken} of {said}");
    assert!(said < 100, "{said} blocks were said first");
    h.until(&done()).await;
    assert_eq!(kept(&history), (0..said).collect::<Vec<_>>());
    assert_eq!(sent(&log), said as usize * 480);
}

/// AC-2: a session that fails while the loop is held leaves all that was said for Retry.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_that_fails_meanwhile_keeps_the_sound_that_waits() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, WORDS);
    speech.open_delay = ms(100);
    speech.open_error = Some(err(ErrorKind::Network, "the connection dropped"));
    let (mut h, history) = frozen(&log, speech, settings());
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.frames(0, 25).await;
    let seen = h.until(&Status::Idle).await;
    let retry = |s: &Status| matches!(s, Status::Failed { retry: true, .. });
    assert!(seen.iter().any(retry), "{seen:?}");
    assert_eq!(kept(&history), (0..25).collect::<Vec<_>>());
    assert_eq!(mic_stops(&log), 1);
}

/// Spec 25, R-5: a tap let go in time is a tap however late the held loop reads its release:
/// it is never transcribed, pasted or kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tap_read_late_is_still_a_tap() {
    let log = Log::new();
    let (mut h, history) = frozen(&log, FakeSpeech::new(&log, WORDS), settings());
    // Told and not slept, so a slow machine cannot make the tap a hold.
    let pressed = std::time::Instant::now();
    h.send(Event::KeyDown).await;
    h.send(Event::PressedAt(pressed)).await;
    h.until(&Status::Recording).await;
    h.frames(0, 5).await;
    h.send(Event::KeyUpAt(pressed + ms(100))).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle]);
    assert!(!log.has("finalize") && log.pasted().is_empty());
    assert!(kept(&history).is_empty());
    assert_eq!(mic_stops(&log), 1);
}

/// AC-1: the second press of a double tap, given in time while the loop is held past the time for
/// it, still makes the dictation hands-free.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_press_that_waits_still_locks() {
    let log = Log::new();
    let mut settings = settings();
    settings.min_hold = ms(400);
    settings.double_tap = ms(300);
    let (mut h, history) = frozen(&log, FakeSpeech::new(&log, WORDS), settings);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.send(Event::KeyUpAt(std::time::Instant::now())).await;
    h.frames(0, 8).await;
    h.send(Event::KeyDown).await;
    h.until(&Status::Locked).await;
    h.frames(8, 4).await;
    h.send(Event::KeyDown).await;
    h.until(&done()).await;
    assert_eq!(kept(&history), (0..12).collect::<Vec<_>>());
}

/// AC-1: a press that came too late for the tap before it does not lock, though both were read
/// late: the tap is cancelled first, and that press starts a dictation of its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_press_that_waits_does_not_lock() {
    let log = Log::new();
    let mut settings = settings();
    settings.min_hold = ms(400);
    settings.double_tap = ms(300);
    let (mut h, _) = frozen(&log, FakeSpeech::new(&log, WORDS), settings);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.send(Event::KeyUp).await;
    // One second of sound between the tap and the press.
    h.frames(0, 50).await;
    h.send(Event::KeyDown).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle]);
    h.until(&Status::Recording).await;
}

/// On a disk slower than the sound a tap with no second press still ends, and is not pasted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tap_ends_on_a_disk_slower_than_the_sound() {
    let log = Log::new();
    let mut settings = settings();
    settings.min_hold = ms(400);
    // Its window ends in the middle of a block, as with any time that is not a multiple of 20 ms.
    settings.double_tap = ms(310);
    let mut history = FakeHistory::new(&log);
    history.append_blocks = (ms(30), ms(30));
    let (mut h, history) = start(&log, FakeSpeech::new(&log, WORDS), settings, history);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.send(Event::KeyUp).await;
    // 4 s of sound, all waiting: far more than the tap's window.
    h.frames(0, 200).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle]);
    assert_eq!(mic_stops(&log), 1);
    // Its window and the slack are 26 blocks. Counted in sound: a hosted Mac's 30 ms can be 130.
    let taken = *history.appended.lock().unwrap() / 480;
    assert!((26..40).contains(&taken), "{taken} of the 200 blocks taken");
    assert!(log.pasted().is_empty());
}

/// The level meter gets each block as it was said, and one that reads nothing holds nothing back.
#[tokio::test(start_paused = true)]
async fn a_stuck_level_meter_does_not_hold_the_dictation() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, history) = start(&log, FakeSpeech::new(&log, WORDS), settings(), history);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    talk(&h, 0, 25).await;
    h.send(Event::KeyUp).await;
    h.until(&done()).await;
    assert_eq!(kept(&history), (0..25).collect::<Vec<_>>());
    let told: Vec<i16> = std::iter::from_fn(|| h.sound.try_recv().ok())
        .map(|block| block[0])
        .collect();
    assert_eq!(told, [0, 1, 2, 3]);
}
