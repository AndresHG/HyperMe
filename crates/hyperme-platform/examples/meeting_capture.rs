//! Spec 1293, 1c-2b: opens the real streams of a meeting for some seconds and prints counts and
//! levels, nothing of what was said, and keeps no sound. By hand, and only on purpose:
//!
//!   cargo run --release -p hyperme-platform --example meeting_capture -- \
//!       --open-the-microphone [--and-system-sound] [--wait-for-a-late-answer] [seconds]
//!
//! `--made-up-sound` instead of `--open-the-microphone` runs all of it on a tone made here: the
//! same threads, queues and lines, and nothing of macOS's sound is touched, so nothing is asked.
//!
//! **With no flag it does nothing.** The first time, macOS asks whether the terminal may use the
//! microphone, and with the second flag whether it may record system sound; it is the terminal
//! that gets the permission, not HyperMe. A terminal that does not say why it wants system sound
//! may be refused with no question, which here is a side whose level is 0. `spikes/localmeet/streams.sh`
//! puts it in a small app that says why, and that is how it is run on the owner's Mac.
//!
//! `--wait-for-a-late-answer` stays for two minutes after the end, to answer the question about
//! system sound then: whatever opens has to close at once, with no sound.
//!
//! The seconds count from the first sound of every side, so an answer that takes its time costs none
//! of them; after 90 seconds with no answer it ends.
//!
//! "sound" next to "time" shows whether the rate is right: they should be as long as each other.

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::{Duration, Instant};

    use hyperme_core::meeting::{Do, Event, Hearing, Kind, Meeting, Side};
    use hyperme_core::meeting_recorder::{MeetingCapture, News, What, length_of};
    use hyperme_platform::call_sense::macos::now;
    use hyperme_platform::meeting_capture::{Capture, Dictating, macos};

    /// What came of one side since the last line.
    #[derive(Default)]
    struct Heard {
        pieces: usize,
        samples: u64,
        peak: u16,
        squares: f64,
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let made_up = has("--made-up-sound");
    if !made_up && !has("--open-the-microphone") {
        println!("Nothing was opened. It takes --open-the-microphone to open the microphone.");
        return Ok(());
    }
    let mut sides = vec![Side::Me];
    if has("--and-system-sound") {
        sides.push(Side::Them);
    }
    let seconds: u32 = args.iter().find_map(|arg| arg.parse().ok()).unwrap_or(10);

    // The yes: the flag. There is no other way to a session than the rules of a meeting.
    let mut meeting = Meeting::new(Hearing::Nothing);
    let asked = meeting.handle(now(), Event::Ask { app: None });
    let card = asked.into_iter().find_map(|order| match order {
        Do::Show(card) => Some(card.id),
        _ => None,
    });
    let yes = Event::Yes {
        card: card.ok_or("no card")?,
        kind: Kind::Call,
    };
    let orders = meeting.handle(now(), yes);
    let consent = orders.into_iter().find_map(|order| match order {
        Do::Open(consent) => Some(consent),
        _ => None,
    });
    let session = consent.ok_or("no consent")?.into_session();

    let (tell, news) = channel();
    let tell = move |heard: News| {
        let _ = tell.send(heard);
    };
    let mut capture: Box<dyn MeetingCapture + Send> = if made_up {
        println!("made-up sound: no microphone, no system sound");
        Box::new(Capture::new(made_up::Tone, Dictating::default(), tell))
    } else {
        macos::capture(Dictating::default(), tell).ok_or("meetings need macOS 26")?
    };

    // As long as macOS holds a start that waits for an answer.
    const ANSWER: u32 = 90;
    let start = now();
    let mut to_open = sides.clone();
    let mut begun = BTreeSet::new();
    let (mut second, mut left, mut refused) = (0, seconds, false);
    while left > 0 && !refused {
        second += 1;
        capture.keep_open(&session);
        for side in to_open.drain(..) {
            capture.open(&session, side);
        }
        let mut heard: BTreeMap<Side, Heard> = BTreeMap::new();
        let next = Instant::now() + Duration::from_secs(1);
        loop {
            match news.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(said) => match said.what {
                    What::Sound { from, pcm } => {
                        begun.insert(said.side);
                        let side = heard.entry(said.side).or_default();
                        if side.pieces == 0 {
                            let from = from.saturating_sub(start);
                            println!("{:?}: from {} ms on", said.side, from.as_millis());
                        }
                        side.pieces += 1;
                        side.samples += pcm.len() as u64;
                        for sample in pcm {
                            side.peak = side.peak.max(sample.unsigned_abs());
                            side.squares += f64::from(sample).powi(2);
                        }
                    }
                    What::Dictated { .. } => {}
                    What::Lost => {
                        println!("{:?}: lost, asked for again", said.side);
                        to_open.push(said.side);
                    }
                    What::Refused => {
                        println!("{:?}: macOS refuses it", said.side);
                        refused = true;
                    }
                },
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Err("the capture went".into()),
            }
        }
        println!("time: {second} s, open: {}", capture.is_open());
        for side in &sides {
            match heard.get(side) {
                Some(h) => println!(
                    "{side:?}: sound {} ms in {} pieces, peak {}, level {:.0}",
                    length_of(h.samples).as_millis(),
                    h.pieces,
                    h.peak,
                    (h.squares / h.samples as f64).sqrt(),
                ),
                None => println!("{side:?}: no frames"),
            }
        }
        if begun.len() == sides.len() {
            left -= 1;
        } else if second == ANSWER {
            println!("no answer in {ANSWER} s");
            break;
        }
    }

    let closing = Instant::now();
    capture.close(session);
    while capture.is_open() && closing.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "closed after {} ms, open: {}",
        closing.elapsed().as_millis(),
        capture.is_open()
    );
    if has("--wait-for-a-late-answer") {
        // macOS lets go of a start after 90 seconds, with or without an answer.
        const LATE: Duration = Duration::from_secs(120);
        println!("answer macOS's question now; this looks for {LATE:?}");
        let mut was_open = capture.is_open();
        while closing.elapsed() < LATE {
            let since = closing.elapsed().as_millis();
            for said in news.try_iter() {
                match said.what {
                    What::Sound { .. } => println!("{since} ms: WRONG, sound of {:?}", said.side),
                    what => println!("{since} ms: {:?}: {what:?}", said.side),
                }
            }
            if capture.is_open() != was_open {
                was_open = !was_open;
                println!("{since} ms: open: {was_open}");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        println!("at the end, open: {}", capture.is_open());
    }
    Ok(())
}

/// Streams of a tone, one thread each, for `--made-up-sound`.
#[cfg(target_os = "macos")]
mod made_up {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use hyperme_core::call_sense::At;
    use hyperme_core::meeting::Side;
    use hyperme_platform::call_sense::macos::now;
    use hyperme_platform::meeting_capture::{Access, Devices, Ear, Flow, IsOver, NoStream, queue};

    const RATE: u32 = 48_000;
    const BLOCK: Duration = Duration::from_millis(10);
    const FRAMES: usize = 480;

    pub struct Tone;

    pub struct Stream {
        ended: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl Devices for Tone {
        type Stream = Stream;

        fn now(&self) -> At {
            now()
        }

        fn access(&self, _: Side) -> Access {
            Access::Allowed
        }

        fn start(&self, side: Side, flow: &Flow) -> Result<(Stream, Ear), NoStream> {
            let (feed, ear) = queue(RATE, flow);
            let ended = Arc::new(AtomicBool::new(false));
            let stop = Arc::clone(&ended);
            // Two levels, so that the sides can be told apart in what is printed.
            let loud = if side == Side::Them { 0.1 } else { 0.2 };
            let thread = std::thread::spawn(move || {
                let start = Instant::now();
                let mut blocks = 0;
                while !stop.load(Ordering::SeqCst) {
                    blocks += 1;
                    let due = BLOCK * blocks;
                    std::thread::sleep(due.saturating_sub(start.elapsed()));
                    // 500 Hz: a whole number of turns in a block.
                    let turn = |i: usize| i as f32 / RATE as f32 * 500.0 * std::f32::consts::TAU;
                    let sound: Vec<f32> = (0..FRAMES).map(|i| loud * turn(i).sin()).collect();
                    let now = now();
                    feed.put(now, now.checked_sub(BLOCK), &sound, 1);
                }
            });
            let thread = Some(thread);
            Ok((Stream { ended, thread }, ear))
        }

        fn close(&self, stream: &mut Stream) -> bool {
            stream.ended.store(true, Ordering::SeqCst);
            stream
                .thread
                .take()
                .is_none_or(|thread| thread.join().is_ok())
        }

        fn let_go(&self, stream: Stream) -> IsOver {
            stream.ended.store(true, Ordering::SeqCst);
            IsOver(Box::new(|| true))
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only for now");
}
